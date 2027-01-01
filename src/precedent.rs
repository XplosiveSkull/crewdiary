//! Precedent receipts, admission policy, and consolidation planning.
//!
//! This layer sits ON the existing precedent engine, it does not
//! replace it:
//!   - storage stays `precedent_rules(id, agent_id, pattern, action,
//!     created_by, created_at, active, hits)` (engine::ensure_tables);
//!   - matching stays `engine::precedent_match` (every significant
//!     pattern word present in the scan text);
//!   - application stays in hook.rs: soft gates only, never hard,
//!     never against a standing order, diary-stamped as a decision
//!     with `decided_by='precedent (boss-marked)'` plus a
//!     `precedent_applied` ledger event.
//!
//! What this module adds, as pure logic with no DB wiring yet
//! (concepts adapted from memoripy / memmesh, Apache-2.0; no code
//! copied):
//!   1. Admission — when a verdict may become a precedent rule:
//!      boss-marked immediately, or repeated consistent boss verdicts.
//!      Agent verdicts never count; hard-risk and standing-order
//!      conflicts are never auto-admitted.
//!   2. Recall receipts — a structured "why did this precedent apply"
//!      record for the ledger event, so an auto-answer is explainable
//!      after the fact, not just stamped.
//!   3. Consolidate dry-run — proposals to supersede duplicate or
//!      subsumed rules. Supersede-never-delete: rules are deactivated
//!      and pointed at their successor, history stays readable.
//!      Conflicting rules are surfaced for the boss, never resolved
//!      automatically.

/// What a precedent rule does at a soft gate. Mirrors the
/// `precedent_rules.action` values engine::add_precedent accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Approve,
    Reject,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Approve => "approve",
            Self::Reject => "reject",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "approve" => Some(Self::Approve),
            "reject" => Some(Self::Reject),
            _ => None,
        }
    }

    fn opposite(self) -> Self {
        match self {
            Self::Approve => Self::Reject,
            Self::Reject => Self::Approve,
        }
    }
}

/// Gate risk, mirroring hook.rs classification. Precedent may only
/// ever auto-answer soft gates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    Soft,
    Hard,
}

/// Normalise free text into a precedent pattern key the same way
/// engine matching sees it: lowercase alphanumeric words longer than
/// two characters, in order, duplicates removed. Two verdicts are
/// "the same call" iff their keys are equal.
pub fn normalize_pattern(text: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for word in text
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
    {
        if !words.iter().any(|w| w == word) {
            words.push(word.to_string());
        }
    }
    words.join(" ")
}

/// One past verdict (a decided row from `decisions`, projected).
#[derive(Debug, Clone)]
pub struct Verdict {
    pub decision_id: i64,
    pub agent_id: Option<i64>,
    /// Normalised pattern key (see normalize_pattern).
    pub pattern_key: String,
    pub action: Action,
    /// Only boss verdicts can found a precedent. Agent/auto verdicts
    /// (including precedent-applied ones) must never self-reinforce.
    pub decided_by_boss: bool,
    pub decided_at_epoch: i64,
}

/// The candidate verdict being considered for admission.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub pattern_key: String,
    pub action: Action,
    pub agent_id: Option<i64>,
    /// Boss explicitly marked "make this a rule" — the existing
    /// add_precedent path.
    pub boss_marked: bool,
    pub risk: Risk,
    /// A standing order already governs this action; orders are boss
    /// law above precedent (hook.rs enforces the same precedence).
    pub standing_order_conflict: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct AdmissionPolicy {
    /// Consistent boss verdicts (including the candidate) required
    /// for admission without an explicit boss mark.
    pub min_consistent: usize,
    /// Verdicts older than this do not count toward consistency.
    pub max_age_days: i64,
}

impl Default for AdmissionPolicy {
    fn default() -> Self {
        Self {
            min_consistent: 3,
            max_age_days: 90,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionBasis {
    BossMarked,
    /// Admitted on a streak of consistent boss verdicts; carries the
    /// decision ids that founded the rule, oldest first.
    RepeatedConsistent {
        decision_ids: Vec<i64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    Admit {
        basis: AdmissionBasis,
    },
    /// Not yet: keep asking the boss; the streak so far is reported
    /// so the UI can show "2 of 3 consistent calls".
    NotYet {
        consistent_so_far: usize,
        needed: usize,
    },
    Deny {
        reason: String,
    },
}

/// Decide whether `candidate` becomes a precedent rule, given verdict
/// history (any order; only same-agent, same-pattern, boss-decided,
/// in-window verdicts count). A contrary boss verdict breaks the
/// streak: consistency is measured on the trailing run of verdicts
/// agreeing with the candidate, newest last.
pub fn evaluate_admission(
    policy: &AdmissionPolicy,
    history: &[Verdict],
    candidate: &Candidate,
    now_epoch: i64,
) -> Admission {
    if candidate.risk == Risk::Hard {
        return Admission::Deny {
            reason: "hard-risk gates are never auto-answered by precedent".into(),
        };
    }
    if candidate.standing_order_conflict {
        return Admission::Deny {
            reason: "a standing order governs this action; orders outrank precedent".into(),
        };
    }
    if candidate.pattern_key.trim().is_empty() {
        return Admission::Deny {
            reason: "pattern has no significant words".into(),
        };
    }
    if candidate.boss_marked {
        return Admission::Admit {
            basis: AdmissionBasis::BossMarked,
        };
    }
    let cutoff = now_epoch - policy.max_age_days * 86_400;
    let mut relevant: Vec<&Verdict> = history
        .iter()
        .filter(|v| {
            v.decided_by_boss
                && v.agent_id == candidate.agent_id
                && v.pattern_key == candidate.pattern_key
                && v.decided_at_epoch >= cutoff
        })
        .collect();
    relevant.sort_by_key(|v| v.decided_at_epoch);
    // Trailing streak agreeing with the candidate; a contrary verdict
    // resets it (the boss changed their mind — ask again).
    let mut streak: Vec<i64> = Vec::new();
    for v in &relevant {
        if v.action == candidate.action {
            streak.push(v.decision_id);
        } else {
            streak.clear();
        }
    }
    // The candidate itself is the newest consistent verdict.
    let consistent = streak.len() + 1;
    if consistent >= policy.min_consistent {
        Admission::Admit {
            basis: AdmissionBasis::RepeatedConsistent {
                decision_ids: streak,
            },
        }
    } else {
        Admission::NotYet {
            consistent_so_far: consistent,
            needed: policy.min_consistent,
        }
    }
}

// ---------------------------------------------------------------------
// Recall receipts
// ---------------------------------------------------------------------

/// Why a precedent applied to one gate. The integrator stores this
/// as the `precedent_applied` ledger event payload (extending the
/// keys hook.rs already writes: rule_id, decision_id, action,
/// summary) so "why was this auto-answered?" has a receipt, and the
/// boss can revoke the exact rule that fired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallReceipt {
    pub rule_id: i64,
    pub pattern: String,
    pub action: Action,
    pub decision_id: i64,
    pub agent_id: i64,
    /// Pattern words found in the gate text (engine matching rule:
    /// every significant pattern word must be present).
    pub matched_words: Vec<String>,
    pub basis: AdmissionBasis,
    /// Rule hit count before this application.
    pub hits_before: i64,
    pub applied_at_epoch: i64,
    /// One plain line for the diary / inbox.
    pub explanation: String,
}

// Receipt fields are all distinct diary facts; a params struct would
// obscure the call sites for no safety gain.
#[allow(clippy::too_many_arguments)]
pub fn build_receipt(
    rule_id: i64,
    pattern: &str,
    action: Action,
    decision_id: i64,
    agent_id: i64,
    gate_text: &str,
    basis: AdmissionBasis,
    hits_before: i64,
    applied_at_epoch: i64,
) -> RecallReceipt {
    let low = gate_text.to_ascii_lowercase();
    let matched_words: Vec<String> = pattern
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2 && low.contains(&w.to_ascii_lowercase()))
        .map(|w| w.to_ascii_lowercase())
        .collect();
    let basis_text = match &basis {
        AdmissionBasis::BossMarked => "boss-marked rule".to_string(),
        AdmissionBasis::RepeatedConsistent { decision_ids } => format!(
            "rule from {} consistent boss verdicts ({})",
            decision_ids.len() + 1,
            decision_ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let explanation = format!(
        "Auto-{} by precedent rule #{rule_id} \"{pattern}\" ({basis_text}); \
         matched words: {}. Revoke with: crewdiary precedent revoke {rule_id}",
        if action == Action::Approve {
            "approved"
        } else {
            "rejected"
        },
        matched_words.join(", ")
    );
    RecallReceipt {
        rule_id,
        pattern: pattern.to_string(),
        action,
        decision_id,
        agent_id,
        matched_words,
        basis,
        hits_before,
        applied_at_epoch,
        explanation,
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

impl RecallReceipt {
    /// JSON payload for the `precedent_applied` ledger event. Hand-
    /// rolled so this module stays dependency-free standalone; the
    /// integrator may swap in serde_json once wired into main.rs,
    /// keeping these exact keys.
    pub fn to_event_payload(&self, summary: &str) -> String {
        let basis = match &self.basis {
            AdmissionBasis::BossMarked => "\"boss_marked\"".to_string(),
            AdmissionBasis::RepeatedConsistent { decision_ids } => format!(
                "{{\"repeated_consistent\":[{}]}}",
                decision_ids
                    .iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        };
        format!(
            "{{\"rule_id\":{},\"decision_id\":{},\"agent_id\":{},\"action\":\"{}\",\
             \"pattern\":\"{}\",\"matched_words\":[{}],\"basis\":{},\
             \"hits_before\":{},\"applied_at_epoch\":{},\"explanation\":\"{}\",\
             \"summary\":\"{}\"}}",
            self.rule_id,
            self.decision_id,
            self.agent_id,
            self.action.as_str(),
            json_escape(&self.pattern),
            self.matched_words
                .iter()
                .map(|w| format!("\"{}\"", json_escape(w)))
                .collect::<Vec<_>>()
                .join(","),
            basis,
            self.hits_before,
            self.applied_at_epoch,
            json_escape(&self.explanation),
            json_escape(summary),
        )
    }
}

// ---------------------------------------------------------------------
// Consolidate dry-run (supersede-never-delete)
// ---------------------------------------------------------------------

/// One row of `precedent_rules`, projected for planning.
#[derive(Debug, Clone)]
pub struct Rule {
    pub id: i64,
    pub agent_id: Option<i64>,
    pub pattern: String,
    pub action: Action,
    pub active: bool,
    pub hits: i64,
    pub created_at_epoch: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proposal {
    /// Duplicate rules: keep `keep_id`, supersede the rest
    /// (active=0, superseded_by=keep_id — column to be added by the
    /// integrator; rows are never deleted).
    SupersedeDuplicates {
        keep_id: i64,
        supersede_ids: Vec<i64>,
        reason: String,
    },
    /// A narrower rule is fully covered by a broader same-action rule
    /// (every gate the narrow one matches, the broad one matches
    /// first). Proposed for boss review, not auto-applied: breadth
    /// is exactly where precedent can overreach.
    ReviewSubsumed {
        broad_id: i64,
        narrow_id: i64,
        reason: String,
    },
    /// Same pattern, opposite actions. The boss must pick; the
    /// planner never resolves a conflict on its own.
    Conflict { rule_ids: Vec<i64>, reason: String },
}

fn pattern_words(pattern: &str) -> Vec<String> {
    normalize_pattern(pattern)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(|w| w.to_string())
        .collect()
}

/// Plan consolidation over active rules. Pure and deterministic:
/// same input, same proposals, sorted by first rule id. Applying a
/// plan is the integrator's job (boss-confirmed, ledger-stamped);
/// this function only proposes.
pub fn plan_consolidation(rules: &[Rule]) -> Vec<Proposal> {
    let active: Vec<&Rule> = rules.iter().filter(|r| r.active).collect();
    let mut proposals: Vec<Proposal> = Vec::new();
    let mut grouped: Vec<i64> = Vec::new();

    // Duplicates and conflicts: same agent scope + same pattern key.
    for rule in &active {
        if grouped.contains(&rule.id) {
            continue;
        }
        let key = normalize_pattern(&rule.pattern);
        let group: Vec<&&Rule> = active
            .iter()
            .filter(|r| r.agent_id == rule.agent_id && normalize_pattern(&r.pattern) == key)
            .collect();
        if group.len() < 2 {
            continue;
        }
        for r in &group {
            grouped.push(r.id);
        }
        let actions: Vec<Action> = group.iter().map(|r| r.action).collect();
        if actions.contains(&Action::Approve) && actions.contains(&Action::Reject) {
            let mut ids: Vec<i64> = group.iter().map(|r| r.id).collect();
            ids.sort_unstable();
            proposals.push(Proposal::Conflict {
                rule_ids: ids,
                reason: format!("pattern \"{key}\" both approves and rejects; boss must pick one"),
            });
        } else {
            // Keep the most-used rule; ties keep the oldest (the
            // original the boss marked first).
            let keep = group
                .iter()
                .max_by(|a, b| {
                    a.hits
                        .cmp(&b.hits)
                        .then(b.created_at_epoch.cmp(&a.created_at_epoch))
                        .then(b.id.cmp(&a.id))
                })
                .expect("group is non-empty");
            let mut supersede: Vec<i64> = group
                .iter()
                .map(|r| r.id)
                .filter(|id| *id != keep.id)
                .collect();
            supersede.sort_unstable();
            proposals.push(Proposal::SupersedeDuplicates {
                keep_id: keep.id,
                supersede_ids: supersede,
                reason: format!(
                    "duplicate {} rule for pattern \"{key}\"",
                    keep.action.as_str()
                ),
            });
        }
    }

    // Subsumption: broad pattern words are a strict subset of a
    // narrow rule's words, same scope and action. Opposite-action
    // overlap is a conflict in effect, so surface it too.
    for broad in &active {
        let broad_words = pattern_words(&broad.pattern);
        if broad_words.is_empty() {
            continue;
        }
        for narrow in &active {
            if narrow.id == broad.id || narrow.agent_id != broad.agent_id {
                continue;
            }
            let narrow_words = pattern_words(&narrow.pattern);
            let strict_subset = broad_words.len() < narrow_words.len()
                && broad_words.iter().all(|w| narrow_words.contains(w));
            if !strict_subset {
                continue;
            }
            if narrow.action == broad.action {
                proposals.push(Proposal::ReviewSubsumed {
                    broad_id: broad.id,
                    narrow_id: narrow.id,
                    reason: format!(
                        "rule #{} \"{}\" is covered by broader rule #{} \"{}\" (both {})",
                        narrow.id,
                        narrow.pattern,
                        broad.id,
                        broad.pattern,
                        broad.action.as_str()
                    ),
                });
            } else if broad.action == narrow.action.opposite() {
                proposals.push(Proposal::Conflict {
                    rule_ids: vec![broad.id.min(narrow.id), broad.id.max(narrow.id)],
                    reason: format!(
                        "broader rule #{} \"{}\" {}s gates that narrower rule #{} \"{}\" {}s",
                        broad.id,
                        broad.pattern,
                        broad.action.as_str(),
                        narrow.id,
                        narrow.pattern,
                        narrow.action.as_str()
                    ),
                });
            }
        }
    }

    proposals.sort_by_key(|p| match p {
        Proposal::SupersedeDuplicates { keep_id, .. } => *keep_id,
        Proposal::ReviewSubsumed { broad_id, .. } => *broad_id,
        Proposal::Conflict { rule_ids, .. } => rule_ids.first().copied().unwrap_or(0),
    });
    proposals.dedup();
    proposals
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn verdict(id: i64, action: Action, boss: bool, days_ago: i64) -> Verdict {
        Verdict {
            decision_id: id,
            agent_id: Some(1),
            pattern_key: "cargo publish docs".into(),
            action,
            decided_by_boss: boss,
            decided_at_epoch: NOW - days_ago * 86_400,
        }
    }

    fn candidate() -> Candidate {
        Candidate {
            pattern_key: "cargo publish docs".into(),
            action: Action::Approve,
            agent_id: Some(1),
            boss_marked: false,
            risk: Risk::Soft,
            standing_order_conflict: false,
        }
    }

    #[test]
    fn normalize_matches_engine_word_rule() {
        assert_eq!(
            normalize_pattern("Run: cargo publish the DOCS, cargo!"),
            "run cargo publish the docs"
        );
        assert_eq!(normalize_pattern("a an to"), "");
    }

    #[test]
    fn boss_marked_admits_immediately() {
        let mut c = candidate();
        c.boss_marked = true;
        assert_eq!(
            evaluate_admission(&AdmissionPolicy::default(), &[], &c, NOW),
            Admission::Admit {
                basis: AdmissionBasis::BossMarked
            }
        );
    }

    #[test]
    fn hard_risk_and_standing_orders_never_admit() {
        let mut c = candidate();
        c.boss_marked = true;
        c.risk = Risk::Hard;
        assert!(matches!(
            evaluate_admission(&AdmissionPolicy::default(), &[], &c, NOW),
            Admission::Deny { .. }
        ));
        c.risk = Risk::Soft;
        c.standing_order_conflict = true;
        assert!(matches!(
            evaluate_admission(&AdmissionPolicy::default(), &[], &c, NOW),
            Admission::Deny { .. }
        ));
    }

    #[test]
    fn three_consistent_boss_verdicts_admit() {
        let history = vec![
            verdict(10, Action::Approve, true, 5),
            verdict(11, Action::Approve, true, 2),
        ];
        assert_eq!(
            evaluate_admission(&AdmissionPolicy::default(), &history, &candidate(), NOW),
            Admission::Admit {
                basis: AdmissionBasis::RepeatedConsistent {
                    decision_ids: vec![10, 11]
                }
            }
        );
    }

    #[test]
    fn agent_verdicts_never_count() {
        let history = vec![
            verdict(10, Action::Approve, false, 5),
            verdict(11, Action::Approve, false, 2),
        ];
        assert_eq!(
            evaluate_admission(&AdmissionPolicy::default(), &history, &candidate(), NOW),
            Admission::NotYet {
                consistent_so_far: 1,
                needed: 3
            }
        );
    }

    #[test]
    fn contrary_verdict_breaks_the_streak() {
        let history = vec![
            verdict(10, Action::Approve, true, 9),
            verdict(11, Action::Approve, true, 6),
            verdict(12, Action::Reject, true, 3),
            verdict(13, Action::Approve, true, 1),
        ];
        assert_eq!(
            evaluate_admission(&AdmissionPolicy::default(), &history, &candidate(), NOW),
            Admission::NotYet {
                consistent_so_far: 2,
                needed: 3
            }
        );
    }

    #[test]
    fn stale_verdicts_do_not_count() {
        let history = vec![
            verdict(10, Action::Approve, true, 200),
            verdict(11, Action::Approve, true, 150),
        ];
        assert!(matches!(
            evaluate_admission(&AdmissionPolicy::default(), &history, &candidate(), NOW),
            Admission::NotYet { .. }
        ));
    }

    #[test]
    fn other_agent_or_pattern_does_not_count() {
        let mut v = verdict(10, Action::Approve, true, 2);
        v.agent_id = Some(2);
        let mut w = verdict(11, Action::Approve, true, 1);
        w.pattern_key = "deploy staging".into();
        assert!(matches!(
            evaluate_admission(&AdmissionPolicy::default(), &[v, w], &candidate(), NOW),
            Admission::NotYet {
                consistent_so_far: 1,
                ..
            }
        ));
    }

    #[test]
    fn receipt_explains_why_and_payload_is_json_shaped() {
        let receipt = build_receipt(
            7,
            "cargo publish docs",
            Action::Approve,
            42,
            1,
            "run cargo publish docs now",
            AdmissionBasis::RepeatedConsistent {
                decision_ids: vec![10, 11],
            },
            4,
            NOW,
        );
        assert_eq!(receipt.matched_words, vec!["cargo", "publish", "docs"]);
        assert!(receipt.explanation.contains("precedent rule #7"));
        assert!(receipt.explanation.contains("3 consistent boss verdicts"));
        assert!(receipt.explanation.contains("crewdiary precedent revoke 7"));
        let payload = receipt.to_event_payload("gate \"quoted\" \\ summary");
        assert!(payload.contains("\"rule_id\":7"));
        assert!(payload.contains("\"repeated_consistent\":[10,11]"));
        assert!(payload.contains("\\\"quoted\\\""));
        assert!(!payload.contains('\n'));
    }

    fn rule(id: i64, pattern: &str, action: Action, hits: i64) -> Rule {
        Rule {
            id,
            agent_id: Some(1),
            pattern: pattern.into(),
            action,
            active: true,
            hits,
            created_at_epoch: NOW - id * 86_400,
        }
    }

    #[test]
    fn duplicates_supersede_never_delete() {
        let rules = vec![
            rule(1, "cargo publish docs", Action::Approve, 2),
            rule(2, "Cargo Publish Docs!", Action::Approve, 9),
            rule(3, "deploy staging", Action::Reject, 0),
        ];
        let plan = plan_consolidation(&rules);
        assert_eq!(plan.len(), 1);
        assert!(matches!(
            &plan[0],
            Proposal::SupersedeDuplicates { keep_id: 2, supersede_ids, .. }
                if supersede_ids == &vec![1]
        ));
    }

    #[test]
    fn opposite_actions_are_a_conflict_for_the_boss() {
        let rules = vec![
            rule(1, "cargo publish", Action::Approve, 5),
            rule(2, "cargo publish", Action::Reject, 5),
        ];
        let plan = plan_consolidation(&rules);
        assert!(matches!(
            &plan[0],
            Proposal::Conflict { rule_ids, .. } if rule_ids == &vec![1, 2]
        ));
    }

    #[test]
    fn subsumed_narrow_rule_is_review_not_auto() {
        let rules = vec![
            rule(1, "publish docs", Action::Approve, 5),
            rule(2, "cargo publish docs nightly", Action::Approve, 1),
        ];
        let plan = plan_consolidation(&rules);
        assert!(plan.iter().any(|p| matches!(
            p,
            Proposal::ReviewSubsumed {
                broad_id: 1,
                narrow_id: 2,
                ..
            }
        )));
    }

    #[test]
    fn broad_approve_over_narrow_reject_is_conflict() {
        let rules = vec![
            rule(1, "publish docs", Action::Approve, 5),
            rule(2, "cargo publish docs nightly", Action::Reject, 1),
        ];
        let plan = plan_consolidation(&rules);
        assert!(plan.iter().any(|p| matches!(p, Proposal::Conflict { .. })));
    }

    #[test]
    fn inactive_rules_are_ignored_and_plan_is_deterministic() {
        let mut dead = rule(9, "cargo publish docs", Action::Reject, 99);
        dead.active = false;
        let rules = vec![
            rule(1, "cargo publish docs", Action::Approve, 2),
            rule(2, "cargo publish docs", Action::Approve, 9),
            dead,
        ];
        assert_eq!(plan_consolidation(&rules), plan_consolidation(&rules));
        assert_eq!(plan_consolidation(&rules).len(), 1);
    }
}
