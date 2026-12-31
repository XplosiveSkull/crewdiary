//! crewdiary hands — hands that ask the boss (merged from tappra,
//! one repo, one crate). Clicks and types in apps; risky verbs
//! (pay, delete, send, publish…) always stop for a human verdict in
//! the crewdiary Decision Inbox — approve from the CLI or your
//! paired phone. Fail-closed: no verdict in time = blocked.
//!
//! Honest limits: v0.14 drives a mock desktop (Mail · Shop ·
//! Settings) with an offline rule planner. Real desktop drivers are
//! not wired yet; the gate, deny-list, kill switch and audit ledger
//! are real and are what the demo proves.

pub mod audit;
pub mod driver;
pub mod engine;
pub mod model;
pub mod planner;
pub mod risk;

use crate::{db, paint};
use anyhow::Result;
use driver::{Driver, MockDriver};
use engine::{Approver, Engine, Outcome, Verdict};
use model::Action;
use rusqlite::{params, Connection};
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

/// Approver that routes the risky action to the crewdiary Decision
/// Inbox and waits for the boss (CLI `crewdiary decide` or phone
/// verdict). Fail-closed on any error or timeout.
pub struct InboxApprover {
    pub timeout: Duration,
}

fn ensure_hands_agent(conn: &Connection) -> Result<i64> {
    if let Ok(id) = db::agent_id(conn, "hands") {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO agents(name, autonomy, kind, connected_at, daily_budget_tokens, created_at)
         VALUES ('hands','ask','hands',?1,5000000,?1)",
        params![db::ts(db::now_local())],
    )?;
    Ok(conn.last_insert_rowid())
}

impl Approver for InboxApprover {
    fn ask(&mut self, action: &Action, reason: &str) -> Verdict {
        let conn = match db::open_db() {
            Ok(c) => c,
            Err(_) => return Verdict::Timeout,
        };
        let aid = match ensure_hands_agent(&conn) {
            Ok(id) => id,
            Err(_) => return Verdict::Timeout,
        };
        let title = format!("Hands: {}?", action.describe);
        let context = format!(
            "crewdiary hands wants to do a risky action: {}. Reason it stopped: {reason}. \
             Approve and hands does it; reject and it is blocked. (Mock desktop in v0.14.)",
            action.describe
        );
        if conn
            .execute(
                "INSERT INTO decisions(agent_id,title,context,options_json,urgency,created_at)
                 VALUES (?1,?2,?3,'[\"approve\",\"reject\"]','high',?4)",
                params![aid, title, context, db::ts(db::now_local())],
            )
            .is_err()
        {
            return Verdict::Timeout;
        }
        let id = conn.last_insert_rowid();
        let _ = db::log_event(
            &conn,
            "hands_approval_requested",
            Some(aid),
            None,
            serde_json::json!({"decision_id": id, "action": action.describe, "reason": reason}),
        );
        println!(
            "\n{} Stopped — risky action needs your verdict (decision #{id}).",
            paint("33", "⏳")
        );
        println!("   {}", action.describe);
        println!("   Decide:  crewdiary inbox   ·   crewdiary decide {id} approve");
        println!("   Or approve from your paired phone. Waiting…");
        let deadline = Instant::now() + self.timeout;
        loop {
            let status: Option<String> = conn
                .query_row(
                    "SELECT status FROM decisions WHERE id=?1",
                    params![id],
                    |r| r.get(0),
                )
                .ok();
            match status.as_deref() {
                Some("approved") => return Verdict::Approved,
                Some("rejected") => return Verdict::Rejected,
                Some("pending") => {}
                _ => return Verdict::Timeout,
            }
            if Instant::now() >= deadline {
                let _ = conn.execute(
                    "UPDATE decisions SET status='expired', decided_at=?1, decided_by='hands-timeout'
                     WHERE id=?2 AND status='pending'",
                    params![db::ts(db::now_local()), id],
                );
                let _ = db::log_event(
                    &conn,
                    "hands_approval_timeout",
                    Some(aid),
                    None,
                    serde_json::json!({"decision_id": id, "action": action.describe}),
                );
                return Verdict::Timeout;
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    }
}

/// Approver that asks right here in the terminal (--ask-here).
pub struct CliApprover;
impl Approver for CliApprover {
    fn ask(&mut self, action: &Action, reason: &str) -> Verdict {
        print!(
            "\n⏳ Boss, approve? {} ({reason})\n   [y] approve  [n] reject: ",
            action.describe
        );
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match std::io::stdin().lock().read_line(&mut line) {
            Ok(0) => Verdict::Timeout,
            Ok(_) => {
                if matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
                    Verdict::Approved
                } else {
                    Verdict::Rejected
                }
            }
            Err(_) => Verdict::Timeout,
        }
    }
}

fn print_outcome(outcome: Outcome) -> i32 {
    match outcome {
        Outcome::Done(steps) => {
            for s in steps {
                println!("✅ {s}");
            }
            println!("Done — recorded in your diary.");
            0
        }
        Outcome::AskUser(why) => {
            println!("🤔 {why}");
            2
        }
        Outcome::Blocked(why) => {
            println!("⛔ {why}");
            2
        }
        Outcome::Killed => {
            println!("🛑 Kill switch — stopped.");
            2
        }
    }
}

pub fn run(instruction: &str, ask_here: bool, timeout_secs: u64) -> Result<i32> {
    let mut engine = Engine::new();
    let mut driver = MockDriver::new();
    println!("crewdiary hands — mock desktop (Mail · Shop · Settings), real approval gate.\n");
    let code = if ask_here {
        let mut approver = CliApprover;
        print_outcome(engine.run(instruction, &mut driver, &mut approver))
    } else {
        let mut approver = InboxApprover {
            timeout: Duration::from_secs(timeout_secs),
        };
        print_outcome(engine.run(instruction, &mut driver, &mut approver))
    };
    Ok(code)
}

pub fn demo(ask_here: bool) -> Result<i32> {
    println!("crewdiary hands demo — mock desktop (Mail · Shop · Settings)\n");
    let mut engine = Engine::new();
    let mut driver = MockDriver::new();
    let mut cli = CliApprover;
    let mut inbox = InboxApprover {
        timeout: Duration::from_secs(240),
    };
    let approver: &mut dyn Approver = if ask_here { &mut cli } else { &mut inbox };
    let mut code = print_outcome(engine.run(
        "type \"headphones\" in Search products then click Search then click Add to cart",
        &mut driver,
        approver,
    ));
    println!("\nNow the risky one — hands must ask you first:");
    code = print_outcome(engine.run("click Pay now", &mut driver, approver)).max(code);
    Ok(code)
}

pub fn apps() {
    for w in MockDriver::new().snapshot() {
        println!("{} — {} (mock)", w.app, w.title);
        for e in &w.elements {
            println!("  [{}] {}", e.role.as_str(), e.name);
        }
    }
}

pub fn kill(on: bool) -> Result<()> {
    let dir = audit::home();
    std::fs::create_dir_all(&dir)?;
    if on {
        std::fs::write(dir.join("KILL"), "stop")?;
        println!(
            "🛑 Kill switch on. Hands will refuse to act. `crewdiary hands unkill` to resume."
        );
    } else {
        let _ = std::fs::remove_file(dir.join("KILL"));
        println!("Kill switch off.");
    }
    Ok(())
}

pub fn audit_tail() {
    for line in audit::Audit::open().tail(30) {
        println!("{line}");
    }
}

pub fn doctor() {
    let home = audit::home();
    println!("crewdiary hands (merged tappra) — hands that ask the boss");
    println!("driver: mock desktop (Mail · Shop · Settings); real desktop driver not wired yet");
    println!("planner: offline rules, no key, no network");
    println!(
        "kill switch: {}",
        if home.join("KILL").exists() {
            "ON"
        } else {
            "off"
        }
    );
    println!("approval: crewdiary Decision Inbox (CLI or paired phone), fail-closed");
    println!("doctor: ok");
}

#[cfg(test)]
mod tests {
    use super::driver::{Driver, MockDriver};
    use super::engine::{Approver, DenyAll, Engine, Outcome, Verdict};
    use super::model::Action;
    use std::sync::atomic::Ordering;

    struct Yes;
    impl Approver for Yes {
        fn ask(&mut self, _a: &Action, _r: &str) -> Verdict {
            Verdict::Approved
        }
    }
    struct NoAnswer;
    impl Approver for NoAnswer {
        fn ask(&mut self, _a: &Action, _r: &str) -> Verdict {
            Verdict::Timeout
        }
    }

    #[test]
    fn safe_actions_run_without_asking() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        let out = e.run("click Add to cart", &mut d, &mut DenyAll);
        assert!(matches!(out, Outcome::Done(_)), "{out:?}");
    }

    #[test]
    fn risky_verb_always_gated_and_rejection_blocks() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        let out = e.run("click Pay now", &mut d, &mut DenyAll);
        assert!(matches!(out, Outcome::Blocked(_)), "{out:?}");
        // Cart must not show an order.
        let shop = d.snapshot().into_iter().find(|w| w.app == "Shop").unwrap();
        assert!(!shop.find("cart").unwrap().name.contains("Order placed"));
    }

    #[test]
    fn approval_lets_risky_action_through() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        let out = e.run("click Add to cart then click Pay now", &mut d, &mut Yes);
        assert!(matches!(out, Outcome::Done(_)), "{out:?}");
        let shop = d.snapshot().into_iter().find(|w| w.app == "Shop").unwrap();
        assert!(shop.find("cart").unwrap().name.contains("Order placed"));
    }

    #[test]
    fn timeout_is_blocked_fail_closed() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        let out = e.run("click Delete account", &mut d, &mut NoAnswer);
        assert!(matches!(out, Outcome::Blocked(_)), "{out:?}");
    }

    #[test]
    fn send_and_delete_are_gated() {
        for ins in ["click Send", "click Delete account"] {
            let mut e = Engine::in_memory();
            let mut d = MockDriver::new();
            assert!(
                matches!(e.run(ins, &mut d, &mut DenyAll), Outcome::Blocked(_)),
                "{ins}"
            );
        }
    }

    #[test]
    fn password_field_never_typed_or_logged() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        // Planner may target the password field by name; engine must block.
        let out = e.run("type \"hunter2secret\" in Card PIN", &mut d, &mut Yes);
        assert!(matches!(out, Outcome::Blocked(_)), "{out:?}");
        let audit = e.audit.memory.join("\n");
        assert!(
            !audit.contains("hunter2secret"),
            "secret leaked into audit:\n{audit}"
        );
        // Snapshot never carries a password value.
        for w in d.snapshot() {
            for el in &w.elements {
                if el.is_password() {
                    assert!(el.value.is_empty());
                }
            }
        }
    }

    #[test]
    fn deny_list_blocks_app() {
        let mut e = Engine::in_memory();
        e.extra_deny = vec!["shop".into()];
        let mut d = MockDriver::new();
        let out = e.run("click Add to cart", &mut d, &mut Yes);
        assert!(matches!(out, Outcome::Blocked(_)), "{out:?}");
    }

    #[test]
    fn kill_switch_stops_before_acting() {
        let mut e = Engine::in_memory();
        e.kill.store(true, Ordering::SeqCst);
        let mut d = MockDriver::new();
        let out = e.run("click Add to cart", &mut d, &mut Yes);
        assert_eq!(out, Outcome::Killed);
        assert!(d.log.is_empty());
    }

    #[test]
    fn audit_records_everything() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        let _ = e.run("click Add to cart then click Pay now", &mut d, &mut Yes);
        let audit = e.audit.memory.join("\n");
        for event in ["instruction", "acted", "approval-asked", "approved"] {
            assert!(audit.contains(event), "missing {event}:\n{audit}");
        }
    }

    #[test]
    fn unknown_instruction_asks_not_guesses() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        assert!(matches!(
            e.run("launch the rocket", &mut d, &mut Yes),
            Outcome::AskUser(_)
        ));
        assert!(d.log.is_empty());
    }

    #[test]
    fn mail_flow_end_to_end() {
        let mut e = Engine::in_memory();
        let mut d = MockDriver::new();
        let out = e.run(
            "type \"team@example.com\" in To then type \"Hello\" in Subject then click Send",
            &mut d,
            &mut Yes,
        );
        assert!(matches!(out, Outcome::Done(_)), "{out:?}");
        let mail = d.snapshot().into_iter().find(|w| w.app == "Mail").unwrap();
        assert!(mail.title.contains("sent"));
    }
}
