//! Risk policy. Plain code, checked before every action. A planner or
//! model can escalate a verdict, never bypass it.

use crate::hands::model::{Action, ActionKind, Element};

/// Verbs that always need a human verdict, matched on the target
/// element's name. Deliberately broad: asking once too often beats
/// paying once too often.
pub const RISKY_VERBS: &[&str] = &[
    "pay",
    "delete",
    "send",
    "submit",
    "buy",
    "transfer",
    "remove",
    "post",
    "install",
    "run",
    "confirm",
    "checkout",
    "purchase",
    "erase",
    "publish",
    "order",
    "book",
    "charge",
    "withdraw",
    "deposit",
    "approve",
    "accept",
    "sign",
    "authorize",
    "authorise",
    "grant",
    "share",
    "upload",
    "download and run",
    "factory reset",
    "close account",
];

/// Apps hands refuses to touch at all (password managers, banking).
pub const DEFAULT_DENY_APPS: &[&str] = &[
    "1password",
    "bitwarden",
    "keepass",
    "lastpass",
    "dashlane",
    "proton pass",
    "authenticator",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Risk {
    Safe,
    /// Needs a human verdict. Carries the matched verb/reason.
    NeedsApproval(String),
    /// Never allowed, no verdict can override.
    Blocked(String),
}

pub fn classify(action: &Action, element: Option<&Element>) -> Risk {
    // Background-steal: yanking focus/window order away from the boss
    // is risky even when the target label looks harmless.
    if matches!(action.kind, ActionKind::StealFocus) {
        return Risk::NeedsApproval(
            "background-steal (bringing a window to the front / stealing focus) always needs a verdict"
                .into(),
        );
    }
    if let Some(el) = element {
        if el.is_secret() {
            return Risk::Blocked(
                "secret fields (password/PIN/token) are never read or typed into by hands".into(),
            );
        }
        if !el.enabled {
            return Risk::Blocked(format!("\"{}\" is disabled", el.name));
        }
    }
    let hay = format!("{} {}", action.element_name, action.describe).to_lowercase();
    // Typing ordinary text into an ordinary field is safe; the risky
    // moment is the button that commits it.
    if matches!(action.kind, ActionKind::TypeText(_)) {
        return Risk::Safe;
    }
    for verb in RISKY_VERBS {
        if word_present(&hay, verb) {
            return Risk::NeedsApproval(format!("\"{verb}\" is a risky verb"));
        }
    }
    Risk::Safe
}

fn word_present(haystack: &str, needle: &str) -> bool {
    if needle.contains(' ') {
        return haystack.contains(needle);
    }
    haystack
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w == needle)
}

pub fn app_denied(app: &str, extra_deny: &[String]) -> Option<String> {
    let a = app.to_lowercase();
    for d in DEFAULT_DENY_APPS {
        if a.contains(d) {
            return Some(format!(
                "{app} is on the deny-list (credential/banking app)"
            ));
        }
    }
    for d in extra_deny {
        if !d.is_empty() && a.contains(&d.to_lowercase()) {
            return Some(format!("{app} is on your deny-list"));
        }
    }
    None
}

/// Redact anything that looks like a secret before it reaches a log,
/// the audit ledger, or a model. Safety net, not a guarantee.
pub fn redact_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for token in text.split_inclusive(|c: char| c.is_whitespace()) {
        let trimmed = token.trim();
        if looks_secret(trimmed) {
            out.push_str("[redacted]");
            if token.ends_with(|c: char| c.is_whitespace()) {
                out.push(' ');
            }
        } else {
            out.push_str(token);
        }
    }
    out
}

fn looks_secret(t: &str) -> bool {
    if t.len() < 12 {
        return false;
    }
    let prefixes = [
        "sk-",
        "ghp_",
        "github_pat_",
        "AKIA",
        "xoxb-",
        "xoxp-",
        "AIza",
    ];
    if prefixes.iter().any(|p| t.starts_with(p)) {
        return true;
    }
    // Long digit runs (card-like).
    let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
    digits >= 13 && t.chars().all(|c| c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::model::{Element, Role};

    #[test]
    fn risky_verbs_need_approval() {
        for name in ["Pay now", "Delete account", "Send", "Submit order", "Buy"] {
            let el = Element::new("x", Role::Button, name);
            let a = Action::click("Shop", &el);
            assert!(
                matches!(classify(&a, Some(&el)), Risk::NeedsApproval(_)),
                "{name}"
            );
        }
    }

    #[test]
    fn safe_clicks_pass() {
        let el = Element::new("x", Role::Button, "Search");
        assert_eq!(classify(&Action::click("Shop", &el), Some(&el)), Risk::Safe);
    }

    #[test]
    fn password_always_blocked() {
        let el = Element::new("p", Role::PasswordField, "Password");
        assert!(matches!(
            classify(&Action::type_text("Shop", &el, "hunter2"), Some(&el)),
            Risk::Blocked(_)
        ));
    }

    #[test]
    fn deny_list_matches() {
        assert!(app_denied("1Password", &[]).is_some());
        assert!(app_denied("Mail", &[]).is_none());
        assert!(app_denied("My Bank", &["bank".into()]).is_some());
    }

    #[test]
    fn secrets_redacted() {
        let s = redact_secrets("key sk-1234567890abcdef and card 4111-1111-1111-1111 ok");
        assert!(!s.contains("sk-1234"));
        assert!(!s.contains("4111"));
        assert!(s.contains("ok"));
    }

    #[test]
    fn background_steal_is_risky() {
        let el = Element::new("x", Role::Button, "Search");
        let a = Action::steal_focus("Shop", &el);
        match classify(&a, Some(&el)) {
            Risk::NeedsApproval(why) => assert!(why.contains("background-steal"), "{why}"),
            other => panic!("expected NeedsApproval, got {other:?}"),
        }
    }

    #[test]
    fn secret_labelled_text_field_blocked() {
        let el = Element::new("t", Role::TextField, "API token");
        assert!(el.is_secret());
        assert!(matches!(
            classify(&Action::type_text("Shop", &el, "abc"), Some(&el)),
            Risk::Blocked(_)
        ));
        let mut with_value = el.clone();
        with_value.value = "should-never-leak".into();
        assert!(with_value.redacted().value.is_empty());
    }
}
