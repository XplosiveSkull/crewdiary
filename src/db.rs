use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDate};
use rusqlite::{params, Connection};
use std::path::PathBuf;

pub fn home_dir() -> PathBuf {
    // CREWDIARY_HOME is canonical; FOREMAN_HOME kept as fallback alias
    // from the pre-rename codename.
    for var in ["CREWDIARY_HOME", "FOREMAN_HOME"] {
        if let Ok(h) = std::env::var(var) {
            if !h.trim().is_empty() {
                return PathBuf::from(h);
            }
        }
    }
    // HOME on Unix, USERPROFILE on Windows.
    for var in ["HOME", "USERPROFILE"] {
        if let Ok(h) = std::env::var(var) {
            if !h.trim().is_empty() {
                return PathBuf::from(h).join(".crewdiary");
            }
        }
    }
    PathBuf::from(".crewdiary")
}

pub fn now_local() -> DateTime<Local> {
    Local::now()
}

pub fn ts(dt: DateTime<Local>) -> String {
    dt.format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn open_db() -> Result<Connection> {
    // Fresh-home race: hook/app/inbox may open simultaneously and
    // contend on schema creation. Retry briefly instead of failing.
    let mut last_err = None;
    for _ in 0..40 {
        match open_db_once() {
            Ok(conn) => return Ok(conn),
            Err(e) if e.to_string().contains("locked") => {
                last_err = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            Err(e) => return Err(e),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("database locked")))
}

/// Diary files are private: on Unix the home/journal/tokens dirs are
/// 0700 and the DB (plus WAL/SHM sidecars) 0600, so other local users
/// on a shared machine cannot read verdicts, budgets or token hashes.
/// Best-effort: a filesystem that refuses chmod must not brick the app.
/// Windows ACLs are left to the user profile's defaults.
#[cfg(unix)]
fn restrict(path: &std::path::Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}
#[cfg(not(unix))]
fn restrict(_path: &std::path::Path, _mode: u32) {}

fn open_db_once() -> Result<Connection> {
    let home = home_dir();
    for sub in ["journal", "tokens"] {
        std::fs::create_dir_all(home.join(sub))
            .with_context(|| format!("creating {}", home.display()))?;
    }
    restrict(&home, 0o700);
    restrict(&home.join("journal"), 0o700);
    restrict(&home.join("tokens"), 0o700);
    let db_path = home.join("crewdiary.db");
    let conn = Connection::open(&db_path)
        .with_context(|| format!("opening database in {}", home.display()))?;
    restrict(&db_path, 0o600);
    conn.busy_timeout(std::time::Duration::from_secs(30))?;
    conn.execute_batch(
        "
        PRAGMA journal_mode=WAL;
        PRAGMA synchronous=NORMAL;
        PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS events(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            ts TEXT NOT NULL,
            kind TEXT NOT NULL,
            agent_id INTEGER,
            project TEXT,
            payload_json TEXT NOT NULL DEFAULT '{}'
        );
        CREATE TABLE IF NOT EXISTS agents(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            autonomy TEXT NOT NULL DEFAULT 'ask',
            daily_budget_tokens INTEGER,
            daily_budget_money REAL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS runs(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            agent_id INTEGER NOT NULL REFERENCES agents(id),
            project TEXT,
            title TEXT NOT NULL,
            started_at TEXT NOT NULL,
            ended_at TEXT,
            status TEXT NOT NULL DEFAULT 'running',
            summary TEXT,
            tokens INTEGER,
            cost REAL
        );
        CREATE TABLE IF NOT EXISTS decisions(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            agent_id INTEGER NOT NULL REFERENCES agents(id),
            run_id INTEGER,
            title TEXT NOT NULL,
            context TEXT NOT NULL DEFAULT '',
            options_json TEXT NOT NULL DEFAULT '[]',
            urgency TEXT NOT NULL DEFAULT 'normal',
            status TEXT NOT NULL DEFAULT 'pending',
            answer TEXT,
            created_at TEXT NOT NULL,
            decided_at TEXT
        );
        CREATE TABLE IF NOT EXISTS journal(
            date TEXT PRIMARY KEY,
            status TEXT NOT NULL DEFAULT 'draft',
            path TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS jobs(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            agent_id INTEGER NOT NULL REFERENCES agents(id),
            title TEXT NOT NULL,
            cadence TEXT NOT NULL DEFAULT 'daily',
            time TEXT,
            budget_tokens INTEGER,
            enabled INTEGER NOT NULL DEFAULT 1,
            last_done_date TEXT,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS schedule_items(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL DEFAULT 'human',
            title TEXT NOT NULL,
            date TEXT NOT NULL,
            time TEXT,
            agent_id INTEGER,
            done INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_runs_agent_started ON runs(agent_id, started_at);
        CREATE INDEX IF NOT EXISTS idx_runs_status ON runs(status);
        CREATE INDEX IF NOT EXISTS idx_decisions_status ON decisions(status, urgency, created_at);
        CREATE INDEX IF NOT EXISTS idx_events_kind_ts ON events(kind, ts);
        CREATE INDEX IF NOT EXISTS idx_schedule_date ON schedule_items(date);
        CREATE TRIGGER IF NOT EXISTS events_no_update BEFORE UPDATE ON events
        BEGIN SELECT RAISE(ABORT, 'ledger is append-only'); END;
        CREATE TRIGGER IF NOT EXISTS events_no_delete BEFORE DELETE ON events
        BEGIN SELECT RAISE(ABORT, 'ledger is append-only'); END;
        CREATE TABLE IF NOT EXISTS links(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL,
            path TEXT NOT NULL,
            label TEXT,
            enabled INTEGER NOT NULL DEFAULT 1,
            last_sync_at TEXT,
            created_at TEXT NOT NULL,
            UNIQUE(kind, path)
        );
        ",
    )
    .with_context(|| {
        format!(
            "database in {} looks corrupt or unreadable — run `crewdiary doctor`,              or restore from an export (`crewdiary import`)",
            home.display()
        )
    })?;
    migrate(&conn)?;
    // WAL/SHM sidecars exist by now and carry the same diary content.
    restrict(&db_path, 0o600);
    restrict(&home.join("crewdiary.db-wal"), 0o600);
    restrict(&home.join("crewdiary.db-shm"), 0o600);
    Ok(conn)
}

/// Append-only ledger write. Events are never updated or deleted.
/// Each entry is hash-chained to the previous one (see ledger.rs),
/// so editing history breaks the chain at an exact entry.
///
/// Read-prev-hash + insert run inside `BEGIN IMMEDIATE`, so concurrent
/// writers (hook + app + daemon is the normal case) serialise instead
/// of both chaining onto the same prev-hash and forking the chain.
/// If the caller already holds a transaction, the insert joins it and
/// inherits its atomicity.
pub fn log_event(
    conn: &Connection,
    kind: &str,
    agent_id: Option<i64>,
    project: Option<&str>,
    payload: serde_json::Value,
) -> Result<()> {
    let now = ts(now_local());
    let payload_json = payload.to_string();
    let own_tx = conn.is_autocommit();
    if own_tx {
        conn.execute_batch("BEGIN IMMEDIATE")?;
    }
    let result = (|| -> Result<()> {
        let prev_hash: String = conn
            .query_row(
                "SELECT entry_hash FROM events ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get::<_, Option<String>>(0),
            )
            .ok()
            .flatten()
            .unwrap_or_else(|| crate::ledger::GENESIS.to_string());
        let entry_hash =
            crate::ledger::entry_hash(&prev_hash, &now, kind, agent_id, project, &payload_json);
        conn.execute(
            "INSERT INTO events(ts, kind, agent_id, project, payload_json, prev_hash, entry_hash)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                now,
                kind,
                agent_id,
                project,
                payload_json,
                prev_hash,
                entry_hash
            ],
        )?;
        Ok(())
    })();
    if own_tx {
        match result {
            Ok(()) => conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
    } else {
        result?;
    }
    Ok(())
}

pub fn agent_id(conn: &Connection, name: &str) -> Result<i64> {
    conn.query_row("SELECT id FROM agents WHERE name=?1", params![name], |r| {
        r.get(0)
    })
    .with_context(|| format!("no agent named '{name}'. Add one first:  crewdiary agent add {name}"))
}

pub fn agent_name(conn: &Connection, id: i64) -> String {
    conn.query_row("SELECT name FROM agents WHERE id=?1", params![id], |r| {
        r.get::<_, String>(0)
    })
    .unwrap_or_else(|_| format!("agent#{id}"))
}

/// Tokens + cost spent by an agent on a given local date (from ended runs).
pub fn spend_on(conn: &Connection, agent_id: i64, date: NaiveDate) -> Result<(i64, f64)> {
    let d = date.format("%Y-%m-%d").to_string();
    let (tokens, cost): (Option<i64>, Option<f64>) = conn.query_row(
        "SELECT SUM(tokens), SUM(cost) FROM runs WHERE agent_id=?1 AND substr(COALESCE(ended_at, started_at),1,10)=?2",
        params![agent_id, d],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((tokens.unwrap_or(0), cost.unwrap_or(0.0)))
}

pub fn is_empty_home(conn: &Connection) -> Result<bool> {
    let n: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM agents)+(SELECT COUNT(*) FROM events)",
        [],
        |r| r.get(0),
    )?;
    Ok(n == 0)
}

/// Strip terminal control/escape characters from agent-supplied text before
/// printing, so untrusted text cannot spoof the terminal.
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

/// Single-line version for journal/Markdown fields (no structure injection).
pub fn clean_line(s: &str) -> String {
    clean(s).replace(['\n', '\r'], " ").trim().to_string()
}

fn add_column_if_missing(conn: &Connection, table: &str, col: &str, decl: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let cols = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if !cols.iter().any(|c| c == col) {
        // Two processes can open a fresh home at once (hook + app):
        // the loser of the race sees "duplicate column" — that's fine,
        // the column exists either way.
        match conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {col} {decl}")) {
            Ok(()) => {}
            Err(e) if e.to_string().contains("duplicate column") => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

fn migrate(conn: &Connection) -> Result<()> {
    // Connect system: per-agent identity. Only a SHA-256 hash is stored.
    add_column_if_missing(conn, "agents", "token_hash", "TEXT")?;
    add_column_if_missing(conn, "agents", "kind", "TEXT")?;
    add_column_if_missing(conn, "agents", "connected_at", "TEXT")?;
    // Link sync: stable source identity so re-syncs update, never duplicate.
    add_column_if_missing(conn, "schedule_items", "source_key", "TEXT")?;
    add_column_if_missing(
        conn,
        "schedule_items",
        "priority",
        "TEXT NOT NULL DEFAULT 'normal'",
    )?;
    add_column_if_missing(conn, "schedule_items", "assigned_by", "TEXT")?;
    add_column_if_missing(
        conn,
        "schedule_items",
        "status",
        "TEXT NOT NULL DEFAULT 'open'",
    )?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_schedule_source
         ON schedule_items(source_key) WHERE source_key IS NOT NULL;
         CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS users(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            role TEXT NOT NULL DEFAULT 'member',
            token_hash TEXT,
            disabled INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS devices(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            label TEXT NOT NULL DEFAULT 'phone',
            token_hash TEXT NOT NULL,
            can_decide INTEGER NOT NULL DEFAULT 0,
            revoked INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            last_seen_at TEXT);
         CREATE TABLE IF NOT EXISTS pairing_codes(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            code_hash TEXT NOT NULL,
            label TEXT NOT NULL DEFAULT 'phone',
            can_decide INTEGER NOT NULL DEFAULT 0,
            expires_at TEXT NOT NULL,
            used INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS voice_notes(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'pending',
            transcript TEXT,
            item_id INTEGER,
            error TEXT,
            created_at TEXT NOT NULL,
            processed_at TEXT);",
    )?;
    add_column_if_missing(conn, "agents", "owner_user_id", "INTEGER")?;
    add_column_if_missing(conn, "schedule_items", "owner_user_id", "INTEGER")?;
    add_column_if_missing(conn, "decisions", "decided_by", "TEXT")?;
    // 0.13 steal list: claim leases, handover packets, device scopes.
    add_column_if_missing(conn, "devices", "scope", "TEXT NOT NULL DEFAULT 'report'")?;
    add_column_if_missing(
        conn,
        "pairing_codes",
        "scope",
        "TEXT NOT NULL DEFAULT 'report'",
    )?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS claims(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER NOT NULL REFERENCES schedule_items(id),
            agent_id INTEGER NOT NULL REFERENCES agents(id),
            claimed_at TEXT NOT NULL,
            heartbeat_at TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'held',
            ended_at TEXT,
            handover_id INTEGER);
         CREATE UNIQUE INDEX IF NOT EXISTS idx_claims_one_holder
            ON claims(task_id) WHERE status='held';
         CREATE INDEX IF NOT EXISTS idx_claims_status_expires
            ON claims(status, expires_at);
         CREATE TABLE IF NOT EXISTS handovers(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER NOT NULL REFERENCES schedule_items(id),
            claim_id INTEGER,
            agent_id INTEGER NOT NULL REFERENCES agents(id),
            tried TEXT NOT NULL,
            failed TEXT NOT NULL,
            next TEXT NOT NULL,
            git_commit TEXT,
            packet_hash TEXT NOT NULL,
            state TEXT NOT NULL DEFAULT 'delivered',
            created_at TEXT NOT NULL,
            seen_at TEXT,
            seen_by TEXT,
            decided_at TEXT,
            decided_by TEXT);
         CREATE INDEX IF NOT EXISTS idx_handovers_task ON handovers(task_id, id);",
    )?;
    // 0.15 Trust Core: hash-chained ledger, proof receipts, expiry.
    add_column_if_missing(conn, "events", "prev_hash", "TEXT")?;
    add_column_if_missing(conn, "events", "entry_hash", "TEXT")?;
    add_column_if_missing(conn, "decisions", "expires_at", "TEXT")?;
    add_column_if_missing(
        conn,
        "decisions",
        "criteria_json",
        "TEXT NOT NULL DEFAULT '[]'",
    )?;
    add_column_if_missing(conn, "decisions", "criteria_frozen_at", "TEXT")?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS proof_receipts(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            decision_id INTEGER, run_id INTEGER, label TEXT NOT NULL,
            command TEXT NOT NULL, exit_code INTEGER NOT NULL,
            output_sha256 TEXT NOT NULL, epoch INTEGER NOT NULL,
            verdict TEXT NOT NULL, created_at TEXT NOT NULL);
         CREATE INDEX IF NOT EXISTS idx_proof_decision_label
            ON proof_receipts(decision_id, label, epoch);
         CREATE TRIGGER IF NOT EXISTS decisions_set_expiry
         AFTER INSERT ON decisions WHEN NEW.expires_at IS NULL
         BEGIN
           UPDATE decisions SET expires_at = datetime(NEW.created_at,
             CASE NEW.urgency WHEN 'high' THEN '+4 hours'
                              WHEN 'low' THEN '+72 hours'
                              ELSE '+24 hours' END)
           WHERE id = NEW.id;
         END;",
    )?;
    // Proof receipts record where they ran and whether the command was
    // pinned by the frozen criterion or chosen by the agent (self-graded).
    add_column_if_missing(conn, "proof_receipts", "cwd", "TEXT")?;
    add_column_if_missing(conn, "proof_receipts", "git_head", "TEXT")?;
    add_column_if_missing(
        conn,
        "proof_receipts",
        "self_graded",
        "INTEGER NOT NULL DEFAULT 1",
    )?;
    backfill_chain(conn)?;
    // Pending asks from before 0.15 get an expiry from creation time.
    conn.execute(
        "UPDATE decisions SET expires_at = datetime(created_at,
           CASE urgency WHEN 'high' THEN '+4 hours'
                        WHEN 'low' THEN '+72 hours'
                        ELSE '+24 hours' END)
         WHERE status='pending' AND expires_at IS NULL",
        [],
    )?;
    Ok(())
}

/// Backfill hash chain for pre-0.15 events, preserving every row.
/// Append-only triggers are dropped only for this one migration pass.
fn backfill_chain(conn: &Connection) -> Result<()> {
    let missing: i64 = conn.query_row(
        "SELECT COUNT(*) FROM events WHERE entry_hash IS NULL OR prev_hash IS NULL",
        [],
        |r| r.get(0),
    )?;
    if missing == 0 {
        return Ok(());
    }
    conn.execute_batch(
        "DROP TRIGGER IF EXISTS events_no_update;
         DROP TRIGGER IF EXISTS events_no_delete;",
    )?;
    let result = (|| -> Result<()> {
        let mut stmt = conn.prepare(
            "SELECT id, ts, kind, agent_id, project, payload_json FROM events ORDER BY id ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        drop(stmt);
        let mut prev = crate::ledger::GENESIS.to_string();
        for (id, ts, kind, agent_id, project, payload) in rows {
            let hash = crate::ledger::entry_hash(
                &prev,
                &ts,
                &kind,
                agent_id,
                project.as_deref(),
                &payload,
            );
            conn.execute(
                "UPDATE events SET prev_hash=?1, entry_hash=?2 WHERE id=?3",
                params![prev, hash, id],
            )?;
            prev = hash;
        }
        Ok(())
    })();
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS events_no_update BEFORE UPDATE ON events
         BEGIN SELECT RAISE(ABORT, 'ledger is append-only'); END;
         CREATE TRIGGER IF NOT EXISTS events_no_delete BEFORE DELETE ON events
         BEGIN SELECT RAISE(ABORT, 'ledger is append-only'); END;",
    )?;
    result
}

/// SHA-256 (FIPS 180-4), implemented locally so the binary stays
/// dependency-light. Used only to hash agent tokens at rest.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// If the agent was connected with a token, the caller must present it
/// (CREWDIARY_AGENT_TOKEN env for CLI/hook, token for MCP). The verifier
/// never reads the token file itself: self-presenting the stored secret
/// would authenticate anyone who can name the agent. Setup injects the
/// token into the agent's hook env; a caller with no token fails closed.
/// Agents added the old way (no token hash) are identification only,
/// not authentication — connecting them upgrades them to a real token.
pub fn verify_agent_token(conn: &Connection, agent_id: i64, presented: Option<&str>) -> Result<()> {
    let stored: Option<String> = conn.query_row(
        "SELECT token_hash FROM agents WHERE id=?1",
        params![agent_id],
        |r| r.get(0),
    )?;
    if let Some(hash) = stored {
        let ok = presented
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| hash_eq(&sha256_hex(t.as_bytes()), &hash))
            .unwrap_or(false);
        if !ok {
            anyhow::bail!(
                "this agent is connected with a token — present it via CREWDIARY_AGENT_TOKEN (see `crewdiary connect`)"
            );
        }
    }
    Ok(())
}

pub fn setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key=?1",
        params![key],
        |r| r.get(0),
    )
    .ok()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings(key,value) VALUES(?1,?2)
         ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![key, value],
    )?;
    Ok(())
}

/// Fill `buf` from the OS CSPRNG (getrandom: BCryptGenRandom on
/// Windows, getrandom(2)/arc4random on Unix). Fail closed: without OS
/// entropy we refuse to mint secrets — a time+pid fallback is
/// brute-forceable, so there is deliberately no fallback at all.
fn fill_random(buf: &mut [u8]) {
    getrandom::fill(buf).expect(
        "OS CSPRNG unavailable — refusing to mint a predictable token. \
         Check the operating system's entropy source and retry.",
    );
}

/// Random token from the OS CSPRNG on every platform. Prefix keeps
/// tokens recognisable in logs without revealing anything.
/// Panics (fail closed) if the OS cannot supply entropy.
pub fn new_token(prefix: &str) -> String {
    let mut buf = [0u8; 24];
    fill_random(&mut buf);
    let hex: String = buf.iter().map(|b| format!("{b:02x}")).collect();
    format!("{prefix}_{hex}")
}

/// Uniform 6-digit pairing code ("000000".."999999") from the OS
/// CSPRNG, rejection-sampled so every code is equally likely
/// (deriving digits from a hex token biases the distribution).
/// Mobile pairing should call this instead of deriving digits from
/// a hex token.
#[allow(dead_code)] // caller is mobile.rs pairing (adopt there)
pub fn new_pairing_code() -> String {
    // Largest multiple of 1_000_000 that fits in u32; values at or
    // above it are resampled to keep the distribution uniform.
    const LIMIT: u32 = u32::MAX - (u32::MAX % 1_000_000);
    loop {
        let mut buf = [0u8; 4];
        fill_random(&mut buf);
        let n = u32::from_le_bytes(buf);
        if n < LIMIT {
            return format!("{:06}", n % 1_000_000);
        }
    }
}

/// Constant-time comparison for token hashes. No early return on
/// length mismatch: the loop always runs over the longer input and
/// the length difference is folded into the accumulator.
pub fn hash_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut acc = (a.len() ^ b.len()) as u32;
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        acc |= (x ^ y) as u32;
    }
    acc == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_nist_test_vectors() {
        // FIPS 180-4 / NIST CAVP example vectors.
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn hash_eq_matches_only_identical() {
        assert!(hash_eq("abc", "abc"));
        assert!(hash_eq("", ""));
        assert!(!hash_eq("abc", "abd"));
        assert!(!hash_eq("abc", "ab"));
        assert!(!hash_eq("ab", "abc"));
        assert!(!hash_eq("", "a"));
    }

    #[test]
    fn tokens_are_unique_and_prefixed() {
        let a = new_token("cd");
        let b = new_token("cd");
        assert_ne!(a, b);
        assert!(a.starts_with("cd_") && a.len() == 3 + 48);
    }

    #[test]
    fn pairing_codes_are_six_digits() {
        for _ in 0..200 {
            let code = new_pairing_code();
            assert_eq!(code.len(), 6, "{code}");
            assert!(code.bytes().all(|b| b.is_ascii_digit()), "{code}");
        }
    }

    #[test]
    fn verify_agent_token_requires_presented_token() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE agents(id INTEGER PRIMARY KEY, name TEXT, token_hash TEXT);
             INSERT INTO agents VALUES (1,'connected',NULL),(2,'legacy',NULL);",
        )
        .unwrap();
        let token = new_token("cd");
        conn.execute(
            "UPDATE agents SET token_hash=?1 WHERE id=1",
            params![sha256_hex(token.as_bytes())],
        )
        .unwrap();
        // Presented correctly: ok. Absent, empty, or wrong: fail closed.
        // (The verifier must not read ~/.crewdiary/tokens/<agent> itself.)
        assert!(verify_agent_token(&conn, 1, Some(&token)).is_ok());
        assert!(verify_agent_token(&conn, 1, None).is_err());
        assert!(verify_agent_token(&conn, 1, Some("")).is_err());
        assert!(verify_agent_token(&conn, 1, Some("cd_wrong")).is_err());
        // Tokenless legacy agents remain identification-only.
        assert!(verify_agent_token(&conn, 2, None).is_ok());
    }
}
