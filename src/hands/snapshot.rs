//! Hands safety contract: snapshot-scoped refs + pre-input guard.
//!
//! Patterns adapted (own code, no copied source) from:
//! - vercel-labs/agent-desktop (Apache-2.0): snapshot-scoped element
//!   refs (`@<snapshot>:e8`), typed STALE_REF / AMBIGUOUS_TARGET.
//! - microsoft/Hybrid-Computer-Use (MIT): pre-input layout guard,
//!   `input_emitted:false` proof, diff-only action returns.
//! - agent-sh/computer-use-linux (MIT): semantic selector
//!   re-resolution (role + label) as fallback when an index is stale.
//! - dushyantzz/Ghosthand (MIT): secret redaction before the tree
//!   leaves the machine — password/secret values are never in
//!   snapshot output, diffs, or the audit ledger.
//!
//! Contract in one breath: a ref only means something inside the
//! snapshot that issued it. Before any input is emitted, the target
//! is re-resolved against the live tree and role + label + bounds
//! must match the element that was approved; on any mismatch NOTHING
//! is clicked/typed, and the caller gets `input_emitted:false`, a
//! fresh snapshot, and a plain-language hint. Successful actions
//! return only the diff, never the whole tree.

use crate::hands::audit::Audit;
use crate::hands::driver::Driver;
use crate::hands::engine::Approval;
use crate::hands::model::{Action, Bounds, Element, Role, Window};
use crate::hands::risk::{classify, Risk};

// ---------------------------------------------------------------- errors

#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub ref_id: String,
    pub app: String,
    pub role: Role,
    pub label: String,
    pub bounds: Bounds,
}

impl Candidate {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ref": self.ref_id, "app": self.app, "role": self.role.as_str(),
            "label": self.label,
            "bounds": {"x": self.bounds.x, "y": self.bounds.y,
                       "width": self.bounds.width, "height": self.bounds.height},
        })
    }
    fn describe(&self) -> String {
        format!(
            "{} [{}] \"{}\" in {}",
            self.ref_id,
            self.role.as_str(),
            self.label,
            self.app
        )
    }
}

/// Typed failures. `code()` is the stable machine string for CLI JSON.
#[derive(Clone, Debug, PartialEq)]
pub enum HandsError {
    /// Ref is bare, from an older snapshot, or out of range.
    StaleRef {
        given: String,
        current_snapshot: Option<String>,
    },
    /// Label/selector matched more than one element.
    AmbiguousTarget {
        query: String,
        candidates: Vec<Candidate>,
    },
    TargetNotFound {
        query: String,
    },
    /// Live element no longer matches the approved element.
    GuardMismatch {
        expected: String,
        found: String,
    },
    NeedsApproval {
        reason: String,
    },
    Blocked {
        reason: String,
    },
}

impl HandsError {
    pub fn code(&self) -> &'static str {
        match self {
            HandsError::StaleRef { .. } => "STALE_REF",
            HandsError::AmbiguousTarget { .. } => "AMBIGUOUS_TARGET",
            HandsError::TargetNotFound { .. } => "TARGET_NOT_FOUND",
            HandsError::GuardMismatch { .. } => "GUARD_MISMATCH",
            HandsError::NeedsApproval { .. } => "NEEDS_APPROVAL",
            HandsError::Blocked { .. } => "BLOCKED",
        }
    }
    pub fn candidates(&self) -> &[Candidate] {
        match self {
            HandsError::AmbiguousTarget { candidates, .. } => candidates,
            _ => &[],
        }
    }
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "code": self.code(),
            "message": self.to_string(),
            "candidates": self.candidates().iter().map(|c| c.to_json()).collect::<Vec<_>>(),
        })
    }
}

impl std::fmt::Display for HandsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HandsError::StaleRef { given, current_snapshot } => write!(
                f,
                "STALE_REF: \"{given}\" is not a ref from the current snapshot{} — take a fresh snapshot and use its refs",
                current_snapshot
                    .as_ref()
                    .map(|s| format!(" ({s})"))
                    .unwrap_or_default()
            ),
            HandsError::AmbiguousTarget { query, candidates } => write!(
                f,
                "AMBIGUOUS_TARGET: \"{query}\" matches {} elements: {} — pick one by ref",
                candidates.len(),
                candidates.iter().map(|c| c.describe()).collect::<Vec<_>>().join(", ")
            ),
            HandsError::TargetNotFound { query } => {
                write!(f, "TARGET_NOT_FOUND: nothing matches \"{query}\" in the current snapshot")
            }
            HandsError::GuardMismatch { expected, found } => write!(
                f,
                "GUARD_MISMATCH: approved element {expected} but live tree shows {found} — nothing was clicked"
            ),
            HandsError::NeedsApproval { reason } => write!(f, "NEEDS_APPROVAL: {reason}"),
            HandsError::Blocked { reason } => write!(f, "BLOCKED: {reason}"),
        }
    }
}
impl std::error::Error for HandsError {}

// ---------------------------------------------------------------- snapshot

#[derive(Clone, Debug)]
pub struct SnapshotElement {
    pub ref_id: String,
    pub app: String,
    pub window_title: String,
    pub element_id: String,
    pub role: Role,
    pub label: String,
    /// Always empty for secret fields.
    pub value: String,
    pub enabled: bool,
    pub on: bool,
    pub bounds: Bounds,
    pub secret: bool,
}

impl SnapshotElement {
    fn candidate(&self) -> Candidate {
        Candidate {
            ref_id: self.ref_id.clone(),
            app: self.app.clone(),
            role: self.role,
            label: self.label.clone(),
            bounds: self.bounds,
        }
    }
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ref": self.ref_id, "app": self.app, "window": self.window_title,
            "role": self.role.as_str(), "label": self.label,
            "value": self.value, "enabled": self.enabled, "on": self.on,
            "secret": self.secret,
            "bounds": {"x": self.bounds.x, "y": self.bounds.y,
                       "width": self.bounds.width, "height": self.bounds.height},
        })
    }
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub id: String,
    pub elements: Vec<SnapshotElement>,
    /// (app, title) per window, for title diffs.
    pub windows: Vec<(String, String)>,
}

impl Snapshot {
    /// Build from raw windows. Redacts again even if the driver
    /// already did — defence in depth, secrets never enter a snapshot.
    pub fn from_windows(id: String, windows: &[Window]) -> Snapshot {
        let mut elements = Vec::new();
        let mut wins = Vec::new();
        for w in windows {
            let w = w.redacted();
            wins.push((w.app.clone(), w.title.clone()));
            for e in &w.elements {
                let idx = elements.len();
                elements.push(SnapshotElement {
                    ref_id: format!("@{id}:e{idx}"),
                    app: w.app.clone(),
                    window_title: w.title.clone(),
                    element_id: e.id.clone(),
                    role: e.role,
                    label: e.name.clone(),
                    value: if e.is_secret() {
                        String::new()
                    } else {
                        e.value.clone()
                    },
                    enabled: e.enabled,
                    on: e.on,
                    bounds: e.bounds,
                    secret: e.is_secret(),
                });
            }
        }
        Snapshot {
            id,
            elements,
            windows: wins,
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "snapshot_id": self.id,
            "elements": self.elements.iter().map(|e| e.to_json()).collect::<Vec<_>>(),
        })
    }

    /// Plain-text rendering for terminals. Secret values are absent
    /// by construction (see from_windows).
    #[cfg(test)]
    pub fn render(&self) -> String {
        let mut out = format!("snapshot {}\n", self.id);
        for e in &self.elements {
            out.push_str(&format!(
                "{} [{}] \"{}\" in {}{}\n",
                e.ref_id,
                e.role.as_str(),
                e.label,
                e.app,
                if e.secret {
                    " (secret, value hidden)"
                } else {
                    ""
                }
            ));
        }
        out
    }

    fn by_ref_index(&self, idx: usize) -> Option<&SnapshotElement> {
        self.elements.get(idx)
    }
}

// ---------------------------------------------------------------- diff

#[derive(Clone, Debug, PartialEq)]
pub struct DiffEntry {
    pub app: String,
    pub element_id: String,
    /// Ref in the AFTER snapshot, when the element still exists.
    pub ref_after: Option<String>,
    pub label: String,
    /// Human change lines, secret values already erased.
    pub changes: Vec<String>,
}

impl DiffEntry {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "app": self.app, "element_id": self.element_id,
            "ref": self.ref_after, "label": self.label, "changes": self.changes,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SnapshotDiff {
    pub entries: Vec<DiffEntry>,
}

impl SnapshotDiff {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!(self.entries.iter().map(|e| e.to_json()).collect::<Vec<_>>())
    }
    pub fn summary(&self) -> String {
        if self.is_empty() {
            return "no visible change".into();
        }
        self.entries
            .iter()
            .flat_map(|e| e.changes.iter().cloned())
            .collect::<Vec<_>>()
            .join("; ")
    }
}

fn shown_value(e: &SnapshotElement) -> String {
    if e.secret {
        "[redacted]".into()
    } else {
        format!("\"{}\"", e.value)
    }
}

/// Diff-only comparison: what changed, added, or vanished — keyed by
/// (app, element_id), never the whole tree.
pub fn diff_snapshots(before: &Snapshot, after: &Snapshot) -> SnapshotDiff {
    let mut entries = Vec::new();
    for (app, title) in &after.windows {
        let old = before
            .windows
            .iter()
            .find(|(a, _)| a == app)
            .map(|(_, t)| t);
        if old != Some(title) {
            entries.push(DiffEntry {
                app: app.clone(),
                element_id: String::new(),
                ref_after: None,
                label: title.clone(),
                changes: vec![format!(
                    "window title: \"{}\" -> \"{title}\"",
                    old.cloned().unwrap_or_default()
                )],
            });
        }
    }
    for a in &after.elements {
        match before
            .elements
            .iter()
            .find(|b| b.app == a.app && b.element_id == a.element_id)
        {
            None => entries.push(DiffEntry {
                app: a.app.clone(),
                element_id: a.element_id.clone(),
                ref_after: Some(a.ref_id.clone()),
                label: a.label.clone(),
                changes: vec![format!("appeared: [{}] \"{}\"", a.role.as_str(), a.label)],
            }),
            Some(b) => {
                let mut changes = Vec::new();
                if b.label != a.label {
                    changes.push(format!("label: \"{}\" -> \"{}\"", b.label, a.label));
                }
                if b.value != a.value {
                    changes.push(format!("value: {} -> {}", shown_value(b), shown_value(a)));
                }
                if b.on != a.on {
                    changes.push(format!("on: {} -> {}", b.on, a.on));
                }
                if b.enabled != a.enabled {
                    changes.push(format!("enabled: {} -> {}", b.enabled, a.enabled));
                }
                if b.bounds != a.bounds {
                    changes.push(format!("bounds: {} -> {}", b.bounds, a.bounds));
                }
                if b.role != a.role {
                    changes.push(format!("role: {} -> {}", b.role.as_str(), a.role.as_str()));
                }
                if !changes.is_empty() {
                    entries.push(DiffEntry {
                        app: a.app.clone(),
                        element_id: a.element_id.clone(),
                        ref_after: Some(a.ref_id.clone()),
                        label: a.label.clone(),
                        changes,
                    });
                }
            }
        }
    }
    for b in &before.elements {
        if !after
            .elements
            .iter()
            .any(|a| a.app == b.app && a.element_id == b.element_id)
        {
            entries.push(DiffEntry {
                app: b.app.clone(),
                element_id: b.element_id.clone(),
                ref_after: None,
                label: b.label.clone(),
                changes: vec![format!(
                    "disappeared: [{}] \"{}\"",
                    b.role.as_str(),
                    b.label
                )],
            });
        }
    }
    SnapshotDiff { entries }
}

// ---------------------------------------------------------------- targets

/// Semantic selector: role + label (+ optional app). The fallback
/// when a snapshot index went stale but the element is still there.
#[derive(Clone, Debug, PartialEq)]
pub struct SemanticSelector {
    pub app: Option<String>,
    pub role: Option<Role>,
    pub label: String,
}

impl SemanticSelector {
    #[cfg(test)]
    pub fn label(label: &str) -> SemanticSelector {
        SemanticSelector {
            app: None,
            role: None,
            label: label.into(),
        }
    }
    #[cfg(test)]
    pub fn role_label(role: Role, label: &str) -> SemanticSelector {
        SemanticSelector {
            app: None,
            role: Some(role),
            label: label.into(),
        }
    }
    /// Parse `button:Pay now`, `Shop/button:Pay now`, or bare label.
    pub fn parse(s: &str) -> SemanticSelector {
        let (app, rest) = match s.split_once('/') {
            Some((a, r)) if !a.trim().is_empty() => (Some(a.trim().to_string()), r),
            _ => (None, s),
        };
        match rest.split_once(':') {
            Some((r, label)) => match Role::parse(r) {
                Some(role) => SemanticSelector {
                    app,
                    role: Some(role),
                    label: label.trim().to_string(),
                },
                None => SemanticSelector {
                    app,
                    role: None,
                    label: rest.trim().to_string(),
                },
            },
            None => SemanticSelector {
                app,
                role: None,
                label: rest.trim().to_string(),
            },
        }
    }
    fn describe(&self) -> String {
        format!(
            "{}{}:{}",
            self.app
                .as_ref()
                .map(|a| format!("{a}/"))
                .unwrap_or_default(),
            self.role.map(|r| r.as_str()).unwrap_or("*"),
            self.label
        )
    }
    fn matches(&self, e: &SnapshotElement) -> bool {
        self.app
            .as_ref()
            .is_none_or(|a| a.eq_ignore_ascii_case(&e.app))
            && self.role.is_none_or(|r| r == e.role)
            && self.label.eq_ignore_ascii_case(&e.label)
    }
}

#[derive(Clone, Debug)]
pub enum Target {
    Ref(String),
    Selector(SemanticSelector),
    /// Try the ref first; if stale, re-resolve by selector against
    /// the current snapshot (unique match only).
    RefWithFallback {
        ref_id: String,
        selector: SemanticSelector,
    },
}

#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)] // Toggle wired by CLI integrator
pub enum ActKind {
    Click,
    TypeText(String),
    Toggle,
    /// Background-steal: risky, needs approval.
    StealFocus,
}

#[derive(Clone, Debug)]
#[allow(dead_code)] // snapshot_id read by CLI/diary wiring
pub struct Resolved {
    pub snapshot_id: String,
    pub ref_id: String,
    pub app: String,
    pub element_id: String,
    pub role: Role,
    pub label: String,
    pub bounds: Bounds,
    pub secret: bool,
    pub enabled: bool,
    /// True when the ref was stale and the selector saved it.
    pub fallback_used: bool,
}

impl Resolved {
    fn from_element(snap: &Snapshot, e: &SnapshotElement, fallback_used: bool) -> Resolved {
        Resolved {
            snapshot_id: snap.id.clone(),
            ref_id: e.ref_id.clone(),
            app: e.app.clone(),
            element_id: e.element_id.clone(),
            role: e.role,
            label: e.label.clone(),
            bounds: e.bounds,
            secret: e.secret,
            enabled: e.enabled,
            fallback_used,
        }
    }
    fn identity(&self) -> String {
        format!(
            "[{}] \"{}\" in {} at {}",
            self.role.as_str(),
            self.label,
            self.app,
            self.bounds
        )
    }
    pub fn selector(&self) -> SemanticSelector {
        SemanticSelector {
            app: Some(self.app.clone()),
            role: Some(self.role),
            label: self.label.clone(),
        }
    }
}

/// Result of a guarded act. Always returned (never Err) so the
/// `input_emitted` proof is present on every path.
#[derive(Clone, Debug)]
pub struct ActOutcome {
    pub input_emitted: bool,
    pub snapshot_id: Option<String>,
    pub resolved: Option<Resolved>,
    pub action: Option<String>, // redacted describe
    pub outcome: Option<String>,
    pub diff: SnapshotDiff,
    pub error: Option<HandsError>,
    pub hint: Option<String>,
    /// Fresh snapshot on stale/guard failure; None on success
    /// (diff-only) — the session's current snapshot is the after one.
    pub fresh_snapshot: Option<Snapshot>,
    pub new_snapshot_id: Option<String>,
}

impl ActOutcome {
    pub fn ok(&self) -> bool {
        self.error.is_none() && self.input_emitted
    }
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "ok": self.ok(),
            "input_emitted": self.input_emitted,
            "snapshot_id": self.snapshot_id,
            "new_snapshot_id": self.new_snapshot_id,
            "ref": self.resolved.as_ref().map(|r| r.ref_id.clone()),
            "selector": self.resolved.as_ref().map(|r| serde_json::json!({
                "app": r.app, "role": r.role.as_str(), "label": r.label,
            })),
            "fallback_used": self.resolved.as_ref().map(|r| r.fallback_used).unwrap_or(false),
            "action": self.action,
            "outcome": self.outcome,
            "diff": self.diff.to_json(),
            "error": self.error.as_ref().map(|e| e.to_json()),
            "hint": self.hint,
            "fresh_snapshot": self.fresh_snapshot.as_ref().map(|s| s.to_json()),
        })
    }
}

// ---------------------------------------------------------------- session

/// Stateful hands session: issues snapshots, remembers the current
/// one, resolves refs/selectors, and performs guarded actions.
pub struct HandsSession {
    next: u64,
    current: Option<Snapshot>,
    pub audit: Audit,
}

impl Default for HandsSession {
    fn default() -> Self {
        Self::new()
    }
}

impl HandsSession {
    pub fn new() -> HandsSession {
        HandsSession {
            next: 0,
            current: None,
            audit: Audit::open(),
        }
    }
    pub fn in_memory() -> HandsSession {
        HandsSession {
            next: 0,
            current: None,
            audit: Audit::in_memory(),
        }
    }

    /// Take a snapshot; it becomes the current one and every earlier
    /// ref goes stale.
    pub fn snapshot(&mut self, driver: &dyn Driver) -> Snapshot {
        self.next += 1;
        let snap = Snapshot::from_windows(format!("s{}", self.next), &driver.snapshot());
        self.current = Some(snap.clone());
        self.audit.record(
            "snapshot",
            &format!("{} ({} elements)", snap.id, snap.elements.len()),
        );
        snap
    }

    #[allow(dead_code)] // CLI integrator / diary wiring
    pub fn current(&self) -> Option<&Snapshot> {
        self.current.as_ref()
    }

    fn stale(&self, given: &str) -> HandsError {
        HandsError::StaleRef {
            given: given.to_string(),
            current_snapshot: self.current.as_ref().map(|s| s.id.clone()),
        }
    }

    /// Resolve `@<snapshot>:e8`. Bare refs (`e8`), refs from older
    /// snapshots, and out-of-range indexes are STALE_REF.
    pub fn resolve(&self, ref_id: &str) -> Result<Resolved, HandsError> {
        let Some(snap) = &self.current else {
            return Err(self.stale(ref_id));
        };
        let parsed = ref_id
            .strip_prefix('@')
            .and_then(|r| r.split_once(":e"))
            .and_then(|(sid, idx)| idx.parse::<usize>().ok().map(|i| (sid.to_string(), i)));
        let Some((sid, idx)) = parsed else {
            return Err(self.stale(ref_id));
        };
        if sid != snap.id {
            return Err(self.stale(ref_id));
        }
        match snap.by_ref_index(idx) {
            Some(e) => Ok(Resolved::from_element(snap, e, false)),
            None => Err(self.stale(ref_id)),
        }
    }

    /// Resolve by semantic selector against the current snapshot.
    /// Zero matches = TARGET_NOT_FOUND, many = AMBIGUOUS_TARGET with
    /// every candidate ref listed.
    pub fn resolve_selector(&self, sel: &SemanticSelector) -> Result<Resolved, HandsError> {
        let Some(snap) = &self.current else {
            return Err(HandsError::TargetNotFound {
                query: sel.describe(),
            });
        };
        let hits: Vec<&SnapshotElement> = snap.elements.iter().filter(|e| sel.matches(e)).collect();
        match hits.len() {
            0 => Err(HandsError::TargetNotFound {
                query: sel.describe(),
            }),
            1 => Ok(Resolved::from_element(snap, hits[0], false)),
            _ => Err(HandsError::AmbiguousTarget {
                query: sel.describe(),
                candidates: hits.iter().map(|e| e.candidate()).collect(),
            }),
        }
    }

    pub fn resolve_target(&self, target: &Target) -> Result<Resolved, HandsError> {
        match target {
            Target::Ref(r) => self.resolve(r),
            Target::Selector(sel) => self.resolve_selector(sel),
            Target::RefWithFallback { ref_id, selector } => match self.resolve(ref_id) {
                Ok(r) => Ok(r),
                Err(HandsError::StaleRef { .. }) => {
                    let mut r = self.resolve_selector(selector)?;
                    r.fallback_used = true;
                    Ok(r)
                }
                Err(e) => Err(e),
            },
        }
    }

    fn fail(
        &mut self,
        driver: &dyn Driver,
        error: HandsError,
        hint: String,
        fresh: bool,
        resolved: Option<Resolved>,
        action: Option<String>,
    ) -> ActOutcome {
        let snapshot_id = self.current.as_ref().map(|s| s.id.clone());
        // Audit: code + selector identity only, never typed text/secrets.
        self.audit.record(
            "act-blocked",
            &format!(
                "{} input_emitted:false snapshot={} target={}",
                error.code(),
                snapshot_id.clone().unwrap_or_default(),
                resolved
                    .as_ref()
                    .map(|r| r.identity())
                    .unwrap_or_else(|| "-".into())
            ),
        );
        let fresh_snapshot = if fresh {
            Some(self.snapshot(driver))
        } else {
            None
        };
        let new_snapshot_id = fresh_snapshot.as_ref().map(|s| s.id.clone());
        ActOutcome {
            input_emitted: false,
            snapshot_id,
            resolved,
            action,
            outcome: None,
            diff: SnapshotDiff::default(),
            error: Some(error),
            hint: Some(hint),
            fresh_snapshot,
            new_snapshot_id,
        }
    }

    /// Guarded act: resolve -> risk -> pre-input guard -> perform ->
    /// diff. `approval` is required iff risk classification says so
    /// (risky verb or background-steal); approval binds to the
    /// resolved element identity checked again at input time.
    pub fn act(
        &mut self,
        driver: &mut dyn Driver,
        target: &Target,
        kind: &ActKind,
        approval: Option<&Approval>,
    ) -> ActOutcome {
        if self.current.is_none() {
            self.snapshot(driver);
        }
        let before = self.current.clone().expect("snapshot taken above");

        let resolved = match self.resolve_target(target) {
            Ok(r) => r,
            Err(e) => {
                let (hint, fresh) = match &e {
                    HandsError::StaleRef { .. } => (
                        "That ref is from an old snapshot, so nothing was clicked. \
                         Use a ref from the fresh snapshot below."
                            .to_string(),
                        true,
                    ),
                    HandsError::AmbiguousTarget { candidates, .. } => (
                        format!(
                            "More than one element matches, so nothing was clicked. \
                             Pick exactly one ref: {}",
                            candidates
                                .iter()
                                .map(|c| c.ref_id.clone())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        // Keep current snapshot: candidate refs stay valid.
                        false,
                    ),
                    _ => (
                        "Nothing was clicked. Take a fresh snapshot and check the label."
                            .to_string(),
                        true,
                    ),
                };
                return self.fail(driver, e, hint, fresh, None, None);
            }
        };

        // Build the action + classify risk (secret/disabled blocked,
        // risky verb + background-steal need approval).
        let probe = Element {
            id: resolved.element_id.clone(),
            role: resolved.role,
            name: resolved.label.clone(),
            value: String::new(),
            enabled: resolved.enabled,
            on: false,
            bounds: resolved.bounds,
            secret: resolved.secret,
        };
        let action: Action = match kind {
            ActKind::Click => Action::click(&resolved.app, &probe),
            ActKind::TypeText(text) => Action::type_text(&resolved.app, &probe, text),
            ActKind::Toggle => Action::toggle(&resolved.app, &probe),
            ActKind::StealFocus => Action::steal_focus(&resolved.app, &probe),
        };
        let redacted = action.describe_redacted();
        match classify(&action, Some(&probe)) {
            Risk::Safe => {}
            Risk::Blocked(why) => {
                return self.fail(
                    driver,
                    HandsError::Blocked { reason: why },
                    "Nothing was clicked or typed. Hands never touches secret or disabled fields."
                        .into(),
                    false,
                    Some(resolved),
                    Some(redacted),
                );
            }
            Risk::NeedsApproval(reason) => {
                if approval.is_none() {
                    return self.fail(
                        driver,
                        HandsError::NeedsApproval { reason: reason.clone() },
                        format!(
                            "Nothing was clicked yet — this needs the boss's verdict first ({reason}). \
                             After approval, act on the same ref; the guard re-checks it."
                        ),
                        false,
                        Some(resolved),
                        Some(redacted),
                    );
                }
            }
        }

        // Pre-input guard: re-resolve against the LIVE tree. Role +
        // label + bounds (+ enabled) must match the approved element,
        // or emit no input at all.
        let live = driver.snapshot();
        let found = live
            .iter()
            .find(|w| w.app == resolved.app)
            .and_then(|w| w.find(&resolved.element_id));
        let guard_ok = found.is_some_and(|e| {
            e.role == resolved.role
                && e.name == resolved.label
                && e.bounds == resolved.bounds
                && e.enabled == resolved.enabled
                && !e.is_secret()
        });
        if !guard_ok {
            let found_desc = found
                .map(|e| {
                    format!(
                        "[{}] \"{}\" in {} at {}",
                        e.role.as_str(),
                        e.name,
                        resolved.app,
                        e.bounds
                    )
                })
                .unwrap_or_else(|| "gone".into());
            let err = HandsError::GuardMismatch {
                expected: resolved.identity(),
                found: found_desc,
            };
            return self.fail(
                driver,
                err,
                format!(
                    "The screen moved since the snapshot, so nothing was clicked — \
                     \"{}\" is not where it was approved. Look at the fresh snapshot \
                     below and use its new ref.",
                    resolved.label
                ),
                true,
                Some(resolved),
                Some(redacted),
            );
        }

        match driver.perform(&action) {
            Ok(outcome) => {
                let after = self.snapshot(driver);
                let diff = diff_snapshots(&before, &after);
                self.audit.record(
                    "acted",
                    &format!(
                        "snapshot={} selector={} action={} input_emitted:true diff={}",
                        before.id,
                        resolved.selector().describe(),
                        redacted,
                        diff.summary()
                    ),
                );
                ActOutcome {
                    input_emitted: true,
                    snapshot_id: Some(before.id.clone()),
                    resolved: Some(resolved),
                    action: Some(redacted),
                    outcome: Some(outcome),
                    diff,
                    error: None,
                    hint: None,
                    fresh_snapshot: None,
                    new_snapshot_id: Some(after.id.clone()),
                }
            }
            Err(e) => self.fail(
                driver,
                HandsError::Blocked { reason: e },
                "The driver refused, so no input was emitted.".into(),
                true,
                Some(resolved),
                Some(redacted),
            ),
        }
    }
}

/// Guard check shared with the planner/engine path: does the live
/// element still match the approved one (role + label + bounds)?
pub fn guard_matches(approved: &Element, live: Option<&Element>) -> bool {
    live.is_some_and(|e| {
        e.role == approved.role
            && e.name == approved.name
            && e.bounds == approved.bounds
            && e.enabled == approved.enabled
            && !e.is_secret()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::driver::MockDriver;
    use crate::hands::model::Role;

    fn ref_for(snap: &Snapshot, app: &str, label: &str) -> String {
        snap.elements
            .iter()
            .find(|e| e.app == app && e.label == label)
            .unwrap_or_else(|| panic!("no {label} in {app}"))
            .ref_id
            .clone()
    }

    #[test]
    fn stale_ref_rejected() {
        let mut d = MockDriver::new();
        let mut s = HandsSession::in_memory();
        let snap1 = s.snapshot(&d);
        let old = ref_for(&snap1, "Shop", "Add to cart");
        let _snap2 = s.snapshot(&d); // earlier refs go stale
        let err = s.resolve(&old).unwrap_err();
        assert_eq!(err.code(), "STALE_REF");
        // Bare refs are stale too, never guessed.
        assert_eq!(s.resolve("e3").unwrap_err().code(), "STALE_REF");
        assert_eq!(s.resolve("@s2:e999").unwrap_err().code(), "STALE_REF");
        // Acting on a stale ref emits nothing and hands back a fresh snapshot.
        let out = s.act(&mut d, &Target::Ref(old), &ActKind::Click, None);
        assert!(!out.input_emitted);
        assert_eq!(out.error.as_ref().unwrap().code(), "STALE_REF");
        assert!(out.fresh_snapshot.is_some());
        assert!(out.hint.as_ref().unwrap().contains("nothing was clicked"));
        assert!(d.log.is_empty());
    }

    #[test]
    fn ambiguous_label_lists_candidates() {
        let mut d = MockDriver::new();
        // Two identical "Save" buttons in Mail.
        let mail = d.windows.iter_mut().find(|w| w.app == "Mail").unwrap();
        let mut a = Element::new("save-a", Role::Button, "Save");
        a.bounds = Bounds::new(16, 400, 320, 40);
        let mut b = Element::new("save-b", Role::Button, "Save");
        b.bounds = Bounds::new(16, 448, 320, 40);
        mail.elements.push(a);
        mail.elements.push(b);
        let mut s = HandsSession::in_memory();
        s.snapshot(&d);
        let err = s
            .resolve_selector(&SemanticSelector::role_label(Role::Button, "Save"))
            .unwrap_err();
        assert_eq!(err.code(), "AMBIGUOUS_TARGET");
        assert_eq!(err.candidates().len(), 2);
        assert!(err.to_string().contains("AMBIGUOUS_TARGET"));
        // Act path: nothing emitted, candidates in JSON, refs stay usable.
        let out = s.act(
            &mut d,
            &Target::Selector(SemanticSelector::label("Save")),
            &ActKind::Click,
            None,
        );
        assert!(!out.input_emitted);
        let json = out.to_json().to_string();
        assert!(json.contains("AMBIGUOUS_TARGET"), "{json}");
        for c in err.candidates() {
            assert!(json.contains(&c.ref_id), "{json}");
            assert!(
                s.resolve(&c.ref_id).is_ok(),
                "candidate ref must stay valid"
            );
        }
        assert!(d.log.is_empty());
    }

    #[test]
    fn layout_shift_emits_no_input() {
        let mut d = MockDriver::new();
        let mut s = HandsSession::in_memory();
        let snap = s.snapshot(&d);
        let target = ref_for(&snap, "Shop", "Add to cart");
        // Screen moves between snapshot and act.
        assert!(d.simulate_layout_shift("Shop", "add-cart"));
        let out = s.act(&mut d, &Target::Ref(target), &ActKind::Click, None);
        assert!(!out.input_emitted, "{:?}", out.error);
        assert_eq!(out.error.as_ref().unwrap().code(), "GUARD_MISMATCH");
        assert!(out.fresh_snapshot.is_some());
        assert!(out.hint.as_ref().unwrap().contains("nothing was clicked"));
        assert!(out
            .to_json()
            .to_string()
            .contains("\"input_emitted\":false"));
        // Nothing clicked: no driver log, cart untouched.
        assert!(d.log.is_empty());
        let shop = d.snapshot().into_iter().find(|w| w.app == "Shop").unwrap();
        assert_eq!(shop.find("cart").unwrap().name, "Cart: empty");
    }

    #[test]
    fn diff_only_return() {
        let mut d = MockDriver::new();
        let mut s = HandsSession::in_memory();
        let snap = s.snapshot(&d);
        let target = ref_for(&snap, "Shop", "Add to cart");
        let out = s.act(&mut d, &Target::Ref(target), &ActKind::Click, None);
        assert!(out.ok(), "{:?}", out.error);
        assert!(
            out.fresh_snapshot.is_none(),
            "success returns diff, not the tree"
        );
        assert_eq!(out.diff.entries.len(), 1, "{:?}", out.diff);
        assert!(out.diff.entries[0]
            .changes
            .iter()
            .any(|c| c.contains("Cart: Wireless headphones")));
        let json = out.to_json().to_string();
        assert!(!json.contains("Pay now"), "diff leaked whole tree: {json}");
        assert!(!json.contains("Delete account"), "{json}");
        assert!(json.len() < snap.to_json().to_string().len());
    }

    #[test]
    fn secret_never_in_snapshot_diff_or_audit() {
        let mut d = MockDriver::new();
        // Plant secrets in a password field and a secret-labelled field.
        let settings = d.windows.iter_mut().find(|w| w.app == "Settings").unwrap();
        settings
            .elements
            .iter_mut()
            .find(|e| e.id == "pw")
            .unwrap()
            .value = "hunter2secret".into();
        let mut token = Element::new("api-token", Role::TextField, "API token");
        token.value = "tok-live-abcdef123456".into();
        token.bounds = Bounds::new(856, 400, 320, 40);
        settings.elements.push(token);

        let mut s = HandsSession::in_memory();
        let snap = s.snapshot(&d);
        for text in [snap.render(), snap.to_json().to_string()] {
            assert!(!text.contains("hunter2secret"), "{text}");
            assert!(!text.contains("tok-live-abcdef123456"), "{text}");
        }
        // Typing into the password field is blocked, nothing emitted,
        // and neither secret reaches the audit ledger.
        let pw_ref = ref_for(&snap, "Settings", "Current password");
        let out = s.act(
            &mut d,
            &Target::Ref(pw_ref),
            &ActKind::TypeText("hunter2secret".into()),
            Some(&Approval::from_human()),
        );
        assert!(!out.input_emitted);
        assert_eq!(out.error.as_ref().unwrap().code(), "BLOCKED");
        let audit = s.audit.memory.join("\n");
        assert!(!audit.contains("hunter2secret"), "{audit}");
        assert!(!audit.contains("tok-live"), "{audit}");
        assert!(!out.to_json().to_string().contains("hunter2secret"));
        assert!(d.log.is_empty());
    }

    #[test]
    fn background_steal_classified_risky_and_gated() {
        let mut d = MockDriver::new();
        let mut s = HandsSession::in_memory();
        let snap = s.snapshot(&d);
        let target = ref_for(&snap, "Shop", "Search");
        // No approval -> NEEDS_APPROVAL, no input.
        let out = s.act(
            &mut d,
            &Target::Ref(target.clone()),
            &ActKind::StealFocus,
            None,
        );
        assert!(!out.input_emitted);
        assert_eq!(out.error.as_ref().unwrap().code(), "NEEDS_APPROVAL");
        assert!(out.error.unwrap().to_string().contains("background-steal"));
        assert!(d.log.is_empty());
        // With a human verdict it goes through the same guard.
        let out = s.act(
            &mut d,
            &Target::Ref(target),
            &ActKind::StealFocus,
            Some(&Approval::from_human()),
        );
        assert!(out.ok(), "{:?}", out.error);
        assert_eq!(d.log.len(), 1);
    }

    #[test]
    fn semantic_selector_fallback_rescues_stale_ref() {
        let mut d = MockDriver::new();
        let mut s = HandsSession::in_memory();
        let snap1 = s.snapshot(&d);
        let old = ref_for(&snap1, "Shop", "Add to cart");
        s.snapshot(&d); // old ref now stale
        let target = Target::RefWithFallback {
            ref_id: old,
            selector: SemanticSelector::parse("Shop/button:Add to cart"),
        };
        let resolved = s.resolve_target(&target).unwrap();
        assert!(resolved.fallback_used);
        assert_eq!(resolved.label, "Add to cart");
        let out = s.act(&mut d, &target, &ActKind::Click, None);
        assert!(out.ok(), "{:?}", out.error);
        assert!(out.to_json().to_string().contains("\"fallback_used\":true"));
    }

    #[test]
    fn risky_click_needs_approval_then_guard_binds() {
        let mut d = MockDriver::new();
        let mut s = HandsSession::in_memory();
        let snap = s.snapshot(&d);
        let pay = ref_for(&snap, "Shop", "Pay now");
        let out = s.act(&mut d, &Target::Ref(pay.clone()), &ActKind::Click, None);
        assert!(!out.input_emitted);
        assert_eq!(out.error.as_ref().unwrap().code(), "NEEDS_APPROVAL");
        // Approved, but layout shifts before input: still nothing.
        assert!(d.move_element("Shop", "pay", 0, 120));
        let out = s.act(
            &mut d,
            &Target::Ref(pay),
            &ActKind::Click,
            Some(&Approval::from_human()),
        );
        assert!(!out.input_emitted);
        assert_eq!(out.error.as_ref().unwrap().code(), "GUARD_MISMATCH");
        assert!(d.log.is_empty());
    }
}
