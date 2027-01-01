//! ScarBook / Never Twice — a correction is compiled into the
//! smallest trap that fires at the repeat moment. Scars are ledger
//! events (`scar_recorded` / `scar_fired`); superseded, never deleted.
//! Tanglish corrections are first-class: "marupadiyum ... vendam".

use anyhow::Result;
use rusqlite::Connection;
use serde_json::{json, Value};

const MARKERS: &[&str] = &[
    "never",
    "always",
    "from now on",
    "stop doing",
    "not again",
    "i told you",
    "marupadiyum",
    "vendam",
    "solliten",
    "thirumba",
    "eppavum",
    "eppodhum",
];

pub fn is_correction(text: &str) -> bool {
    let t = text.to_lowercase();
    if MARKERS.iter().any(|m| t.contains(m)) {
        return true;
    }
    // "don't ... again" / "do not ... again"
    (t.contains("don't") || t.contains("do not")) && t.contains("again")
}

/// Smallest enforcement that fits the correction.
pub fn classify(correction: &str, pattern: &str) -> &'static str {
    let t = correction.to_lowercase();
    if ["publish", "push", "deploy", "delete", "pay", "send", "post"]
        .iter()
        .any(|w| {
            t.split(|c: char| !c.is_ascii_alphanumeric())
                .any(|x| x == *w)
        })
    {
        return "hook"; // PreToolUse gate via hook.rs
    }
    let p = pattern.to_lowercase();
    if p.contains(['.', '/', '_']) || p.contains("()") || p.contains("api") || p.contains("import")
    {
        return "grep-guard";
    }
    if ["test", "build", "compile"].iter().any(|w| {
        t.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|x| x == *w)
    }) {
        return "test";
    }
    "standing-order"
}

#[derive(Debug, Clone)]
pub struct Scar {
    pub id: i64,
    pub correction: String,
    pub pattern: String,
    pub user_words: String,
    pub trap: String,
    pub superseded: bool,
}

pub fn record(
    conn: &Connection,
    correction: &str,
    pattern: &str,
    words: &str,
    supersedes: Option<i64>,
) -> Result<&'static str> {
    let trap = classify(correction, pattern);
    crate::db::log_event(
        conn,
        "scar_recorded",
        None,
        None,
        json!({
            "correction": correction,
            "pattern": pattern,
            "user_words": if words.is_empty() { correction } else { words },
            "trap": trap,
            "supersedes": supersedes,
        }),
    )?;
    Ok(trap)
}

pub fn load(conn: &Connection) -> Result<Vec<Scar>> {
    let mut stmt =
        conn.prepare("SELECT id, payload_json FROM events WHERE kind='scar_recorded' ORDER BY id")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
    let mut scars = Vec::new();
    let mut retired: Vec<i64> = Vec::new();
    for row in rows {
        let (id, payload) = row?;
        let p: Value = serde_json::from_str(&payload).unwrap_or_else(|_| json!({}));
        if let Some(old) = p.get("supersedes").and_then(Value::as_i64) {
            retired.push(old);
        }
        scars.push(Scar {
            id,
            correction: p["correction"].as_str().unwrap_or_default().to_string(),
            pattern: p["pattern"].as_str().unwrap_or_default().to_string(),
            user_words: p["user_words"].as_str().unwrap_or_default().to_string(),
            trap: p["trap"].as_str().unwrap_or("standing-order").to_string(),
            superseded: false,
        });
    }
    for s in &mut scars {
        s.superseded = retired.contains(&s.id);
    }
    Ok(scars)
}

/// Would this action repeat a scarred mistake? Returns firing scars.
pub fn replay(action: &str, scars: &[Scar]) -> Vec<Scar> {
    let a = action.to_lowercase();
    scars
        .iter()
        .filter(|s| !s.superseded && !s.pattern.is_empty() && a.contains(&s.pattern.to_lowercase()))
        .cloned()
        .collect()
}

/// Check an action against scars; log `scar_fired` for each hit.
/// Returns (exit_code, message): exit 2 = blocked.
pub fn check_action(conn: &Connection, action: &str) -> Result<(i32, String)> {
    let scars = load(conn)?;
    let fired = replay(action, &scars);
    if fired.is_empty() {
        return Ok((0, String::new()));
    }
    let mut lines = Vec::new();
    for s in &fired {
        crate::db::log_event(
            conn,
            "scar_fired",
            None,
            None,
            json!({ "scar_id": s.id, "action": action, "trap": s.trap }),
        )?;
        lines.push(format!(
            "SCAR BLOCKED [{}]: {} (your words: \"{}\")",
            s.trap, s.correction, s.user_words
        ));
    }
    Ok((2, lines.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL,
             kind TEXT NOT NULL, agent_id INTEGER, project TEXT,
             payload_json TEXT NOT NULL DEFAULT '{}', prev_hash TEXT, entry_hash TEXT);",
        )
        .unwrap();
        c
    }

    #[test]
    fn tanglish_correction_detected_one_off_no_is_not() {
        assert!(is_correction("marupadiyum prod-ku deploy pannadha, vendam"));
        assert!(is_correction("I told you, never publish without asking"));
        assert!(!is_correction("no, use the blue one this time"));
    }

    #[test]
    fn publish_correction_compiles_to_gate_hook() {
        assert_eq!(
            classify("never publish without my verdict", "publish"),
            "hook"
        );
        assert_eq!(
            classify("stop using that api call", "old_api()"),
            "grep-guard"
        );
        assert_eq!(classify("always run the test suite first", "ship"), "test");
    }

    #[test]
    fn repeat_blocked_safe_action_allowed() {
        let c = conn();
        record(
            &c,
            "never deploy to prod on Fridays",
            "deploy to prod",
            "marupadiyum prod deploy vendam",
            None,
        )
        .unwrap();
        let (code, msg) = check_action(&c, "deploy to prod now").unwrap();
        assert_eq!(code, 2);
        assert!(msg.contains("SCAR BLOCKED"));
        assert_eq!(check_action(&c, "deploy to staging").unwrap().0, 0);
        // scar_fired landed in the ledger.
        let fired: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM events WHERE kind='scar_fired'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fired, 1);
    }

    #[test]
    fn superseded_scar_stops_firing() {
        let c = conn();
        record(&c, "never use blue", "blue", "", None).unwrap();
        let old = load(&c).unwrap()[0].id;
        record(&c, "blue is fine now", "green", "", Some(old)).unwrap();
        assert_eq!(check_action(&c, "paint it blue").unwrap().0, 0);
    }
}
