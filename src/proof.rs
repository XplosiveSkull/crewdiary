//! Proof receipts + frozen acceptance criteria.
//!
//! Receipt schema adapted from agent-done-or-not (MIT) and the
//! frozen-criteria protocol from proof-loop (MIT) — see
//! THIRD_PARTY_NOTICES.md. "Done" must carry a fresh, passing,
//! mechanical receipt per frozen criterion, or the report is
//! marked UNPROVEN. UNKNOWN is an honest verdict, never forced.

use crate::db;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Criterion {
    pub label: String,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct CriterionVerdict {
    pub label: String,
    pub text: String,
    /// PASS | FAIL | UNKNOWN
    pub verdict: String,
    pub receipt_epoch: Option<i64>,
    pub exit_code: Option<i64>,
}

pub fn criteria_of(conn: &Connection, decision_id: i64) -> Result<Vec<Criterion>> {
    let raw: String = conn
        .query_row(
            "SELECT criteria_json FROM decisions WHERE id=?1",
            params![decision_id],
            |r| r.get(0),
        )
        .with_context(|| {
            format!("no decision #{decision_id}. See pending ones:  crewdiary inbox")
        })?;
    Ok(serde_json::from_str(&raw).unwrap_or_default())
}

/// Freeze acceptance criteria on a decision (boss action). Once
/// frozen, changing them needs an explicit boss revision, recorded
/// as a new diary entry — agents have no path to edit criteria.
pub fn freeze_criteria(
    conn: &Connection,
    decision_id: i64,
    criteria: Vec<Criterion>,
    revise: bool,
    actor: &str,
) -> Result<()> {
    if criteria.is_empty() {
        bail!("give at least one criterion, e.g. --criterion \"tests|all tests pass\"");
    }
    let existing = criteria_of(conn, decision_id)?;
    if !existing.is_empty() && !revise {
        bail!(
            "criteria for decision #{decision_id} are already frozen. \
             The boss can revise them with --revise; the change is recorded in the diary."
        );
    }
    let now = db::ts(db::now_local());
    conn.execute(
        "UPDATE decisions SET criteria_json=?1, criteria_frozen_at=?2 WHERE id=?3",
        params![serde_json::to_string(&criteria)?, now, decision_id],
    )?;
    let agent_id: i64 = conn.query_row(
        "SELECT agent_id FROM decisions WHERE id=?1",
        params![decision_id],
        |r| r.get(0),
    )?;
    db::log_event(
        conn,
        if existing.is_empty() {
            "criteria_frozen"
        } else {
            "criteria_revised"
        },
        Some(agent_id),
        None,
        serde_json::json!({
            "decision_id": decision_id,
            "criteria": criteria,
            "actor": actor,
        }),
    )?;
    Ok(())
}

/// Run a check command and record a mechanical receipt:
/// {command, exit_code, output_sha256, epoch, label}. The epoch is
/// inside the receipt, so touching file times cannot fake freshness.
pub fn capture(
    conn: &Connection,
    label: &str,
    decision_id: Option<i64>,
    run_id: Option<i64>,
    command: &[String],
) -> Result<(i64, i64)> {
    if command.is_empty() {
        bail!("nothing to run. Example:  crewdiary proof capture --label tests -- cargo test");
    }
    let output = std::process::Command::new(&command[0])
        .args(&command[1..])
        .output()
        .with_context(|| format!("could not run '{}'", command[0]))?;
    let exit_code = output.status.code().unwrap_or(-1) as i64;
    let mut combined = output.stdout.clone();
    combined.extend_from_slice(&output.stderr);
    let output_sha256 = db::sha256_hex(&combined);
    let epoch = chrono::Local::now().timestamp();
    let verdict = if exit_code == 0 { "PASS" } else { "FAIL" };
    conn.execute(
        "INSERT INTO proof_receipts(decision_id, run_id, label, command, exit_code,
         output_sha256, epoch, verdict, created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            decision_id,
            run_id,
            label,
            command.join(" "),
            exit_code,
            output_sha256,
            epoch,
            verdict,
            db::ts(db::now_local())
        ],
    )?;
    let id = conn.last_insert_rowid();
    db::log_event(
        conn,
        "proof_receipt",
        None,
        None,
        serde_json::json!({
            "receipt_id": id, "label": label, "decision_id": decision_id,
            "exit_code": exit_code, "output_sha256": output_sha256,
            "epoch": epoch, "verdict": verdict
        }),
    )?;
    // Show the boss/agent the tail of the real output.
    let text = String::from_utf8_lossy(&combined);
    let tail: Vec<&str> = text.lines().rev().take(5).collect();
    for line in tail.iter().rev() {
        println!("   {}", db::clean(line));
    }
    Ok((id, exit_code))
}

/// Per-criterion verdicts for a decision. A criterion passes only
/// with a fresh (within max_age_secs) passing receipt carrying its
/// label; a fresh failing receipt is FAIL; anything else UNKNOWN.
pub fn check(
    conn: &Connection,
    decision_id: i64,
    max_age_secs: i64,
) -> Result<Vec<CriterionVerdict>> {
    let criteria = criteria_of(conn, decision_id)?;
    let now_epoch = chrono::Local::now().timestamp();
    let mut out = Vec::new();
    for c in criteria {
        let receipt: Option<(i64, i64)> = conn
            .query_row(
                "SELECT exit_code, epoch FROM proof_receipts
                 WHERE decision_id=?1 AND label=?2 ORDER BY epoch DESC, id DESC LIMIT 1",
                params![decision_id, c.label],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let (verdict, epoch, exit) = match receipt {
            Some((exit, epoch)) if now_epoch - epoch <= max_age_secs => {
                if exit == 0 {
                    ("PASS", Some(epoch), Some(exit))
                } else {
                    ("FAIL", Some(epoch), Some(exit))
                }
            }
            Some((exit, epoch)) => ("UNKNOWN", Some(epoch), Some(exit)),
            None => ("UNKNOWN", None, None),
        };
        out.push(CriterionVerdict {
            label: c.label,
            text: c.text,
            verdict: verdict.to_string(),
            receipt_epoch: epoch,
            exit_code: exit,
        });
    }
    Ok(out)
}

/// True when every frozen criterion has a fresh passing receipt.
/// Decisions without criteria are not proof-gated.
pub fn proven(conn: &Connection, decision_id: i64, max_age_secs: i64) -> Result<bool> {
    let verdicts = check(conn, decision_id, max_age_secs)?;
    Ok(!verdicts.is_empty() && verdicts.iter().all(|v| v.verdict == "PASS"))
}

pub fn print_check(conn: &Connection, decision_id: i64, max_age_secs: i64) -> Result<bool> {
    let verdicts = check(conn, decision_id, max_age_secs)?;
    if verdicts.is_empty() {
        println!(
            "No frozen criteria on decision #{decision_id} yet. \
             Freeze them when you approve:  crewdiary proof freeze --decision {decision_id} --criterion \"tests|all tests pass\""
        );
        return Ok(false);
    }
    println!("Proof for decision #{decision_id} (receipts fresh within {max_age_secs}s):");
    for v in &verdicts {
        let mark = match v.verdict.as_str() {
            "PASS" => "✓ PASS",
            "FAIL" => "✗ FAIL",
            _ => "? UNKNOWN",
        };
        println!("   {mark}  {} — {}", v.label, db::clean(&v.text));
    }
    let all_pass = verdicts.iter().all(|v| v.verdict == "PASS");
    if all_pass {
        println!("   Proven. ✓");
    } else {
        println!("   UNPROVEN — done is not proven until every line passes fresh.");
    }
    Ok(all_pass)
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
             title TEXT NOT NULL, criteria_json TEXT NOT NULL DEFAULT '[]', criteria_frozen_at TEXT);
             CREATE TABLE proof_receipts(id INTEGER PRIMARY KEY AUTOINCREMENT,
             decision_id INTEGER, run_id INTEGER, label TEXT NOT NULL, command TEXT NOT NULL,
             exit_code INTEGER NOT NULL, output_sha256 TEXT NOT NULL, epoch INTEGER NOT NULL,
             verdict TEXT NOT NULL, created_at TEXT NOT NULL);
             INSERT INTO decisions(agent_id,title) VALUES (1,'Ship it');",
        )
        .unwrap();
        conn
    }

    fn crit() -> Vec<Criterion> {
        vec![Criterion {
            label: "tests".into(),
            text: "all tests pass".into(),
        }]
    }

    #[test]
    fn frozen_criteria_need_boss_revision() {
        let conn = test_conn();
        freeze_criteria(&conn, 1, crit(), false, "boss").unwrap();
        assert!(freeze_criteria(&conn, 1, crit(), false, "agent").is_err());
        freeze_criteria(&conn, 1, crit(), true, "boss").unwrap();
    }

    #[test]
    fn receipt_pass_fail_unknown_and_stale() {
        let conn = test_conn();
        freeze_criteria(&conn, 1, crit(), false, "boss").unwrap();
        // No receipt yet: UNKNOWN, unproven.
        assert_eq!(check(&conn, 1, 3600).unwrap()[0].verdict, "UNKNOWN");
        assert!(!proven(&conn, 1, 3600).unwrap());
        // Failing receipt: FAIL.
        let (_, exit) = capture(&conn, "tests", Some(1), None, &["false".to_string()]).unwrap();
        assert_ne!(exit, 0);
        assert_eq!(check(&conn, 1, 3600).unwrap()[0].verdict, "FAIL");
        // Passing receipt: PASS + proven.
        capture(&conn, "tests", Some(1), None, &["true".to_string()]).unwrap();
        assert_eq!(check(&conn, 1, 3600).unwrap()[0].verdict, "PASS");
        assert!(proven(&conn, 1, 3600).unwrap());
        // Same receipt, zero freshness window after time passes: stale
        // epoch inside the receipt cannot be forged by touching files.
        conn.execute(
            "UPDATE proof_receipts SET epoch = epoch - 7200 WHERE label='tests'",
            [],
        )
        .unwrap();
        assert_eq!(check(&conn, 1, 3600).unwrap()[0].verdict, "UNKNOWN");
        assert!(!proven(&conn, 1, 3600).unwrap());
    }
}
