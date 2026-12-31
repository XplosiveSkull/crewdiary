//! Engine: plan → risk-check → (ask boss) → act → audit. Fail-closed:
//! no verdict in time = blocked. The planner can never approve itself;
//! approval tokens are only minted by human-facing surfaces.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::hands::audit::Audit;
use crate::hands::driver::Driver;
use crate::hands::model::Action;
use crate::hands::planner::{plan, Plan};
use crate::hands::risk::{app_denied, classify, Risk};
use crate::hands::snapshot::{diff_snapshots, guard_matches, Snapshot};

/// Proof a human said yes. Constructed only by CLI prompt / web UI /
/// crewdiary verdict — there is no planner/model path to one.
pub struct Approval {
    _private: (),
}
impl Approval {
    pub fn from_human() -> Approval {
        Approval { _private: () }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Approved,
    Rejected,
    /// No answer in time. Treated as no.
    Timeout,
}

pub trait Approver {
    /// Ask the boss about one risky action. Must block until verdict
    /// or timeout, and must never auto-approve.
    fn ask(&mut self, action: &Action, reason: &str) -> Verdict;
}

/// Approver that always says no — safe default for headless runs.
#[allow(dead_code)] // test/headless approver
pub struct DenyAll;
impl Approver for DenyAll {
    fn ask(&mut self, _a: &Action, _r: &str) -> Verdict {
        Verdict::Rejected
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Done(Vec<String>),
    AskUser(String),
    Blocked(String),
    Killed,
}

pub struct Engine {
    pub kill: Arc<AtomicBool>,
    pub extra_deny: Vec<String>,
    pub audit: Audit,
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

impl Engine {
    pub fn new() -> Engine {
        Engine {
            kill: Arc::new(AtomicBool::new(false)),
            extra_deny: Vec::new(),
            audit: Audit::open(),
        }
    }
    #[allow(dead_code)] // tests
    pub fn in_memory() -> Engine {
        Engine {
            kill: Arc::new(AtomicBool::new(false)),
            extra_deny: Vec::new(),
            audit: Audit::in_memory(),
        }
    }

    fn killed(&self) -> bool {
        if self.kill.load(Ordering::SeqCst) {
            return true;
        }
        // File kill switch: `crewdiary hands kill` from any terminal.
        crate::hands::audit::home().join("KILL").exists()
    }

    pub fn run(
        &mut self,
        instruction: &str,
        driver: &mut dyn Driver,
        approver: &mut dyn Approver,
    ) -> Outcome {
        self.audit
            .record("instruction", &redact_quoted(instruction));
        let windows = driver.snapshot();
        let steps = match plan(instruction, &windows) {
            Plan::Steps(s) => s,
            Plan::AskUser(why) => {
                self.audit.record("ask-user", &why);
                return Outcome::AskUser(why);
            }
            Plan::Blocked(why) => {
                self.audit.record("blocked", &why);
                return Outcome::Blocked(why);
            }
        };
        let mut done = Vec::new();
        for action in &steps {
            if self.killed() {
                self.audit.record("killed", &action.describe);
                return Outcome::Killed;
            }
            if let Some(why) = app_denied(&action.app, &self.extra_deny) {
                self.audit.record("blocked-deny", &why);
                return Outcome::Blocked(why);
            }
            let element = driver
                .snapshot()
                .iter()
                .find(|w| w.app == action.app)
                .and_then(|w| w.find(&action.element_id).cloned());
            match classify(action, element.as_ref()) {
                Risk::Safe => {}
                Risk::Blocked(why) => {
                    self.audit
                        .record("blocked", &format!("{} — {why}", action.describe));
                    return Outcome::Blocked(why);
                }
                Risk::NeedsApproval(reason) => {
                    self.audit.record(
                        "approval-asked",
                        &format!("{} — {reason}", action.describe_redacted()),
                    );
                    match approver.ask(action, &reason) {
                        Verdict::Approved => {
                            let _token = Approval::from_human();
                            self.audit.record("approved", &action.describe_redacted());
                        }
                        Verdict::Rejected => {
                            self.audit.record("rejected", &action.describe_redacted());
                            return Outcome::Blocked(format!("boss rejected: {}", action.describe));
                        }
                        Verdict::Timeout => {
                            self.audit
                                .record("approval-timeout", &action.describe_redacted());
                            return Outcome::Blocked(format!(
                                "no verdict in time, blocked: {}",
                                action.describe
                            ));
                        }
                    }
                }
            }
            if self.killed() {
                self.audit.record("killed", &action.describe);
                return Outcome::Killed;
            }
            // Pre-input guard: approval binds to the element as seen
            // before the verdict. If role/label/bounds moved while
            // waiting (layout shift), emit NO input.
            let live_windows = driver.snapshot();
            let live = live_windows
                .iter()
                .find(|w| w.app == action.app)
                .and_then(|w| w.find(&action.element_id));
            let approved_ok = element
                .as_ref()
                .map_or(false, |approved| guard_matches(approved, live));
            if !approved_ok {
                self.audit.record(
                    "guard-blocked",
                    &format!(
                        "{} input_emitted:false — element moved or changed since approval",
                        action.describe_redacted()
                    ),
                );
                return Outcome::Blocked(format!(
                    "the screen moved, so nothing was clicked: {} is not where it was approved.                      Look again and retry.",
                    action.element_name
                ));
            }
            let before = Snapshot::from_windows("pre".into(), &live_windows);
            match driver.perform(action) {
                Ok(outcome) => {
                    let after = Snapshot::from_windows("post".into(), &driver.snapshot());
                    let diff = diff_snapshots(&before, &after);
                    self.audit.record(
                        "acted",
                        &format!(
                            "{} → {outcome} input_emitted:true diff={}",
                            action.describe_redacted(),
                            diff.summary()
                        ),
                    );
                    done.push(format!("{} → {outcome}", action.describe));
                }
                Err(e) => {
                    self.audit
                        .record("failed", &format!("{} — {e}", action.describe));
                    return Outcome::Blocked(e);
                }
            }
        }
        Outcome::Done(done)
    }
}

/// Quoted text in an instruction may be a password someone pasted by
/// mistake — the ledger keeps the shape, never the content.
fn redact_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match quote {
            Some(q) => {
                if c == q {
                    out.push(q);
                    quote = None;
                }
            }
            None => {
                out.push(c);
                if c == '"' || c == '\'' {
                    out.push('…');
                    quote = Some(c);
                }
            }
        }
    }
    out
}
