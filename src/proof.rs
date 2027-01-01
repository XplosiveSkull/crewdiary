//! Proof receipts + frozen acceptance criteria.
//!
//! Receipt schema adapted from agent-done-or-not (MIT) and the
//! frozen-criteria protocol from proof-loop (MIT) — see
//! THIRD_PARTY_NOTICES.md. "Done" must carry a fresh, passing,
//! mechanical receipt per frozen criterion, or the report is
//! marked UNPROVEN. UNKNOWN is an honest verdict, never forced.
//!
//! Honest grading: a receipt is only as strong as its command. When
//! the boss pins the check command in the frozen criterion
//! (`--criterion "tests|all tests pass|cmd:cargo test"`), capture
//! refuses any other command and the verdict is boss-graded. Without
//! a pin the agent chose the command, so the receipt is labelled
//! SELF-GRADED wherever it is shown. Every receipt also records the
//! working directory and git HEAD it ran at.

use crate::db;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Criterion {
    pub label: String,
    pub text: String,
}

impl Criterion {
    /// Boss-pinned check command, encoded in the frozen text as a
    /// trailing `|cmd:<command>` (the CLI criterion format is
    /// `label|text`, so `tests|all tests pass|cmd:cargo test`
    /// freezes label `tests` with pinned command `cargo test`).
    pub fn pinned_command(&self) -> Option<String> {
        let (_, cmd) = self.text.rsplit_once("|cmd:")?;
        let cmd = normalize_command(cmd);
        (!cmd.is_empty()).then_some(cmd)
    }

    /// Criterion text without the pinned-command suffix, for display.
    pub fn display_text(&self) -> &str {
        match self.text.rsplit_once("|cmd:") {
            Some((text, _)) => text.trim(),
            None => self.text.trim(),
        }
    }
}

/// Whitespace-normalised command line, for pin comparison.
fn normalize_command(cmd: &str) -> String {
    cmd.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[derive(Serialize, Clone, Debug)]
pub struct CriterionVerdict {
    pub label: String,
    pub text: String,
    /// PASS | FAIL | UNKNOWN
    pub verdict: String,
    pub receipt_epoch: Option<i64>,
    pub exit_code: Option<i64>,
    /// True unless the frozen criterion pinned the command and the
    /// receipt ran exactly that command. Self-graded PASS is the
    /// agent marking its own homework — shown as such.
    pub self_graded: bool,
    pub command: Option<String>,
    pub cwd: Option<String>,
    pub git_head: Option<String>,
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
    for c in &criteria {
        if c.text.contains("|cmd:") && c.pinned_command().is_none() {
            bail!(
                "criterion '{}' has an empty pinned command — use \"{}|{}|cmd:<command>\" or drop the pin",
                c.label,
                c.label,
                c.display_text()
            );
        }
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

/// Git HEAD of the working directory, when it is a git checkout.
fn git_head(cwd: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(cwd)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let head = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!head.is_empty()).then_some(head)
}

/// Run a check command and record a mechanical receipt:
/// {command, exit_code, output_sha256, epoch, label, cwd, git_head,
/// self_graded}. The epoch is inside the receipt, so touching file
/// times cannot fake freshness. If the frozen criterion pins a
/// command, any other command is refused before it runs; without a
/// pin the receipt is recorded (and shown) as self-graded.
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
    let command_line = normalize_command(&command.join(" "));
    let pinned = match decision_id {
        Some(id) => criteria_of(conn, id)
            .unwrap_or_default()
            .iter()
            .find(|c| c.label == label)
            .and_then(|c| c.pinned_command()),
        None => None,
    };
    if let Some(pin) = &pinned {
        if *pin != command_line {
            bail!(
                "criterion '{label}' pins the check command '{pin}' — refusing to record '{command_line}' as its proof"
            );
        }
    }
    let self_graded = pinned.is_none();
    let cwd_path = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let cwd = cwd_path.display().to_string();
    let head = git_head(&cwd_path);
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
         output_sha256, epoch, verdict, created_at, cwd, git_head, self_graded)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
        params![
            decision_id,
            run_id,
            label,
            command_line,
            exit_code,
            output_sha256,
            epoch,
            verdict,
            db::ts(db::now_local()),
            cwd,
            head,
            self_graded as i64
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
            "command": command_line, "cwd": cwd, "git_head": head,
            "self_graded": self_graded,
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
/// label — and, when the criterion pins a command, only if the
/// receipt ran exactly that command (a self-chosen substitute is
/// UNKNOWN, never PASS). A fresh failing receipt is FAIL; anything
/// else UNKNOWN. Unpinned criteria are labelled self-graded.
pub fn check(
    conn: &Connection,
    decision_id: i64,
    max_age_secs: i64,
) -> Result<Vec<CriterionVerdict>> {
    let criteria = criteria_of(conn, decision_id)?;
    let now_epoch = chrono::Local::now().timestamp();
    let mut out = Vec::new();
    for c in criteria {
        type Receipt = (
            i64,
            i64,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<i64>,
        );
        let receipt: Option<Receipt> = conn
            .query_row(
                "SELECT exit_code, epoch, command, cwd, git_head, self_graded
                 FROM proof_receipts
                 WHERE decision_id=?1 AND label=?2 ORDER BY epoch DESC, id DESC LIMIT 1",
                params![decision_id, c.label],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .ok();
        let pinned = c.pinned_command();
        let (verdict, epoch, exit, command, cwd, head, self_graded) = match receipt {
            Some((exit, epoch, command, cwd, head, graded)) => {
                let pin_ok = match (&pinned, &command) {
                    (None, _) => true,
                    (Some(pin), Some(cmd)) => normalize_command(cmd) == *pin,
                    (Some(_), None) => false,
                };
                let self_graded = pinned.is_none() || !pin_ok || graded.unwrap_or(1) != 0;
                let verdict = if now_epoch - epoch > max_age_secs || !pin_ok {
                    "UNKNOWN"
                } else if exit == 0 {
                    "PASS"
                } else {
                    "FAIL"
                };
                (
                    verdict,
                    Some(epoch),
                    Some(exit),
                    command,
                    cwd,
                    head,
                    self_graded,
                )
            }
            None => ("UNKNOWN", None, None, None, None, None, pinned.is_none()),
        };
        out.push(CriterionVerdict {
            label: c.label.clone(),
            text: c.display_text().to_string(),
            verdict: verdict.to_string(),
            receipt_epoch: epoch,
            exit_code: exit,
            self_graded,
            command,
            cwd,
            git_head: head,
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
        let grading = if v.self_graded {
            "self-graded (no pinned command)"
        } else {
            "pinned command"
        };
        println!(
            "   {mark}  {} — {} [{grading}]",
            v.label,
            db::clean(&v.text)
        );
        if let Some(cmd) = &v.command {
            println!(
                "        ran: {} · cwd: {} · git: {}",
                db::clean(cmd),
                v.cwd.as_deref().unwrap_or("?"),
                v.git_head.as_deref().unwrap_or("no git HEAD")
            );
        }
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
             verdict TEXT NOT NULL, created_at TEXT NOT NULL,
             cwd TEXT, git_head TEXT, self_graded INTEGER NOT NULL DEFAULT 1);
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

    #[test]
    fn unpinned_receipt_is_labelled_self_graded_with_cwd() {
        let conn = test_conn();
        freeze_criteria(&conn, 1, crit(), false, "boss").unwrap();
        capture(&conn, "tests", Some(1), None, &["true".to_string()]).unwrap();
        let v = &check(&conn, 1, 3600).unwrap()[0];
        assert_eq!(v.verdict, "PASS");
        assert!(v.self_graded, "agent-chosen command must be labelled");
        assert_eq!(v.command.as_deref(), Some("true"));
        assert!(v.cwd.as_deref().is_some_and(|d| !d.is_empty()));
    }

    #[test]
    fn pinned_command_refuses_substitutes() {
        let conn = test_conn();
        let pinned = vec![Criterion {
            label: "tests".into(),
            text: "all tests pass|cmd:true".into(),
        }];
        freeze_criteria(&conn, 1, pinned, false, "boss").unwrap();
        // `proof capture --label tests -- true` is the pin here; a
        // different command (the classic self-grade) is refused.
        assert!(capture(&conn, "tests", Some(1), None, &["false".to_string()]).is_err());
        capture(&conn, "tests", Some(1), None, &["true".to_string()]).unwrap();
        let v = &check(&conn, 1, 3600).unwrap()[0];
        assert_eq!(v.verdict, "PASS");
        assert!(!v.self_graded);
        assert_eq!(v.text, "all tests pass");
        // A forged receipt row with a substitute command never passes.
        conn.execute(
            "UPDATE proof_receipts SET command='true --fake', self_graded=0",
            [],
        )
        .unwrap();
        assert_eq!(check(&conn, 1, 3600).unwrap()[0].verdict, "UNKNOWN");
    }
}
