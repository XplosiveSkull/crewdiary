//! Hash-chained verdict ledger + fail-closed approval expiry.
//!
//! Pattern adapted from Aegis (MIT) — see THIRD_PARTY_NOTICES.md.
//! Every diary event carries the SHA-256 of the previous entry, so
//! editing or deleting history breaks the chain at an exact entry.
//! Approval requests expire into a BLOCKED state: silence never
//! approves, and an expired ask can never be self-approved.

use crate::db;
use anyhow::Result;
use rusqlite::{params, Connection};

pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Canonical hash of one ledger entry.
pub fn entry_hash(
    prev_hash: &str,
    ts: &str,
    kind: &str,
    agent_id: Option<i64>,
    project: Option<&str>,
    payload_json: &str,
) -> String {
    db::sha256_hex(
        format!(
            "{prev_hash}|{ts}|{kind}|{}|{}|{payload_json}",
            agent_id.map(|n| n.to_string()).unwrap_or_default(),
            project.unwrap_or("")
        )
        .as_bytes(),
    )
}

pub struct ChainReport {
    pub checked: i64,
    /// First entry whose stored hash/prev link does not recompute.
    pub first_broken: Option<i64>,
}

/// Verify the whole chain in id order. Legacy entries that predate
/// chaining were backfilled by migration, so every row must link.
pub fn verify_chain(conn: &Connection) -> Result<ChainReport> {
    let mut stmt = conn.prepare(
        "SELECT id, ts, kind, agent_id, project, payload_json, prev_hash, entry_hash
         FROM events ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<i64>>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<String>>(7)?,
        ))
    })?;
    let mut prev = GENESIS.to_string();
    let mut checked = 0i64;
    for row in rows {
        let (id, ts, kind, agent_id, project, payload, prev_hash, hash) = row?;
        checked += 1;
        let expect = entry_hash(&prev, &ts, &kind, agent_id, project.as_deref(), &payload);
        if prev_hash.as_deref() != Some(prev.as_str()) || hash.as_deref() != Some(expect.as_str()) {
            return Ok(ChainReport {
                checked,
                first_broken: Some(id),
            });
        }
        prev = expect;
    }
    Ok(ChainReport {
        checked,
        first_broken: None,
    })
}

/// Default approval lifetime by urgency, in hours. High asks block
/// sooner so a stale "pay now?" can never fire days later.
pub fn expiry_hours(urgency: &str) -> i64 {
    match urgency {
        "high" => 4,
        "low" => 72,
        _ => 24,
    }
}

/// Move overdue pending decisions to `expired` (blocked, never
/// approved) and record each expiry in the diary. Returns their ids.
/// Called when the brief/inbox opens and before any verdict.
pub fn sweep_expired(conn: &Connection) -> Result<Vec<i64>> {
    let now = db::ts(db::now_local());
    let mut stmt = conn.prepare(
        "SELECT id, agent_id, title FROM decisions
         WHERE status='pending' AND expires_at IS NOT NULL AND expires_at < ?1
         ORDER BY id",
    )?;
    let rows = stmt.query_map(params![now], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    let overdue: Vec<(i64, i64, String)> = rows.collect::<std::result::Result<_, _>>()?;
    drop(stmt);
    let mut ids = Vec::new();
    for (id, agent_id, title) in overdue {
        let n = conn.execute(
            "UPDATE decisions SET status='expired', decided_at=?1, decided_by='expiry'
             WHERE id=?2 AND status='pending'",
            params![now, id],
        )?;
        if n == 1 {
            db::log_event(
                conn,
                "decision_expired",
                Some(agent_id),
                None,
                serde_json::json!({
                    "decision_id": id,
                    "title": title,
                    "note": "approval window closed with no verdict — blocked, never auto-approved"
                }),
            )?;
            ids.push(id);
        }
    }
    Ok(ids)
}

/// Plain-words countdown for the phone card, e.g. "3h 12m left".
pub fn expiry_countdown(expires_at: Option<&str>) -> Option<String> {
    let exp = expires_at?;
    let dt = chrono::NaiveDateTime::parse_from_str(exp, "%Y-%m-%d %H:%M:%S").ok()?;
    let mins = (dt - db::now_local().naive_local()).num_minutes();
    if mins < 0 {
        return Some("expired — blocked".to_string());
    }
    if mins < 60 {
        return Some(format!("{mins}m left to decide"));
    }
    if mins < 60 * 24 {
        return Some(format!("{}h {}m left to decide", mins / 60, mins % 60));
    }
    Some(format!("{}d left to decide", mins / (60 * 24)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL,
             kind TEXT NOT NULL, agent_id INTEGER, project TEXT,
             payload_json TEXT NOT NULL DEFAULT '{}', prev_hash TEXT, entry_hash TEXT);
             CREATE TABLE decisions(id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER NOT NULL,
             title TEXT NOT NULL, urgency TEXT NOT NULL DEFAULT 'normal',
             status TEXT NOT NULL DEFAULT 'pending', created_at TEXT NOT NULL,
             decided_at TEXT, decided_by TEXT, expires_at TEXT);",
        )
        .unwrap();
        conn
    }

    #[test]
    fn chain_verifies_and_tamper_is_found_at_exact_entry() {
        let conn = test_conn();
        for i in 0..5 {
            db::log_event(
                &conn,
                "decision_decided",
                Some(1),
                None,
                serde_json::json!({"decision_id": i, "status": "approved"}),
            )
            .unwrap();
        }
        let report = verify_chain(&conn).unwrap();
        assert_eq!(report.checked, 5);
        assert_eq!(report.first_broken, None);
        // Simulate tampering directly in SQLite (triggers absent here).
        conn.execute(
            "UPDATE events SET payload_json='{\"decision_id\":2,\"status\":\"rejected\"}' WHERE id=3",
            [],
        )
        .unwrap();
        let report = verify_chain(&conn).unwrap();
        assert_eq!(report.first_broken, Some(3));
    }

    #[test]
    fn concurrent_writers_do_not_fork_the_chain() {
        // Hook + app + daemon writing at once is the normal case:
        // BEGIN IMMEDIATE in log_event must serialise read-prev+insert.
        let dir = std::env::temp_dir().join(format!(
            "crewdiary-ledger-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ledger.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL,
                 kind TEXT NOT NULL, agent_id INTEGER, project TEXT,
                 payload_json TEXT NOT NULL DEFAULT '{}', prev_hash TEXT, entry_hash TEXT);",
            )
            .unwrap();
        }
        let handles: Vec<_> = (0..8)
            .map(|t| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let conn = Connection::open(&path).unwrap();
                    conn.busy_timeout(std::time::Duration::from_secs(30))
                        .unwrap();
                    for i in 0..25 {
                        db::log_event(
                            &conn,
                            "concurrent",
                            Some(t),
                            None,
                            serde_json::json!({"thread": t, "i": i}),
                        )
                        .unwrap();
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        let conn = Connection::open(&path).unwrap();
        let report = verify_chain(&conn).unwrap();
        assert_eq!(report.checked, 200);
        assert_eq!(report.first_broken, None);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn expiry_tiers() {
        assert_eq!(expiry_hours("high"), 4);
        assert_eq!(expiry_hours("normal"), 24);
        assert_eq!(expiry_hours("low"), 72);
    }

    #[test]
    fn expired_approval_blocks_never_approves() {
        let conn = test_conn();
        conn.execute(
            "INSERT INTO decisions(agent_id,title,urgency,status,created_at,expires_at)
             VALUES (1,'Pay now?','high','pending','2026-01-01 00:00:00','2026-01-01 04:00:00')",
            [],
        )
        .unwrap();
        let ids = sweep_expired(&conn).unwrap();
        assert_eq!(ids, vec![1]);
        let status: String = conn
            .query_row("SELECT status FROM decisions WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "expired");
        // Second sweep is a no-op; expiry is recorded once.
        assert!(sweep_expired(&conn).unwrap().is_empty());
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE kind='decision_expired'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(verify_chain(&conn).unwrap().first_broken, None);
    }
}
