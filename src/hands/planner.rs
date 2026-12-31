//! Offline rule-based planner (default; no key, no network).
//! A model provider can replace ranking later — it can only ever pick
//! from the candidate list built here, and risk policy still applies.

use crate::hands::model::{Action, Role, Window};

#[derive(Debug)]
pub enum Plan {
    Steps(Vec<Action>),
    /// Not confident enough — ask the human instead of guessing.
    AskUser(String),
    /// Refused outright (e.g. password field target).
    Blocked(String),
}

const STOP: &[&str] = &[
    "the", "a", "an", "please", "in", "on", "to", "into", "for", "and", "then", "click", "press",
    "tap", "open", "type", "write", "enter", "set", "turn", "toggle", "switch",
];

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty() && !STOP.contains(w))
        .map(|w| w.to_string())
        .collect()
}

/// Score an element against instruction words. Name overlap wins;
/// exact phrase match wins big.
pub fn score(instruction: &str, element_name: &str) -> i32 {
    let ins = instruction.to_lowercase();
    let name = element_name.to_lowercase();
    let mut s = 0;
    if ins.contains(&name) {
        s += 50;
    }
    let name_tokens = tokens(&name);
    for t in tokens(&ins) {
        if name_tokens.contains(&t) {
            s += 10;
        }
    }
    s
}

/// Ranked candidates for one instruction fragment, best first.
pub fn candidates<'a>(
    fragment: &str,
    windows: &'a [Window],
) -> Vec<(i32, &'a Window, &'a crate::hands::model::Element)> {
    let mut out = Vec::new();
    for w in windows {
        for e in &w.elements {
            if e.role == Role::Label {
                continue;
            }
            let s = score(fragment, &e.name);
            if s > 0 {
                out.push((s, w, e));
            }
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.0));
    out
}

fn quoted(s: &str) -> Option<String> {
    for q in ['"', '\''] {
        let mut parts = s.split(q);
        let _ = parts.next();
        if let Some(mid) = parts.next() {
            if !mid.trim().is_empty() {
                return Some(mid.trim().to_string());
            }
        }
    }
    None
}

/// Plan one fragment against the current windows.
fn plan_fragment(fragment: &str, windows: &[Window]) -> Result<Action, String> {
    let lower = fragment.to_lowercase();
    let typing = ["type", "write", "enter", "fill", "search for", "compose"]
        .iter()
        .any(|v| lower.contains(v));
    let cands = candidates(fragment, windows);
    if typing {
        let text = quoted(fragment)
            .ok_or_else(|| "put the text in quotes, e.g. type \"hello\" in Message".to_string())?;
        // Best text field by score; fall back to the only/first field
        // in a named app, else ask.
        if let Some((_, _, e)) = cands.first() {
            if e.is_password() {
                return Err("BLOCKED:password fields are never typed into by hands".into());
            }
        }
        let field = cands.iter().find(|(_, _, e)| e.role == Role::TextField);
        match field {
            Some((_, w, e)) => Ok(Action::type_text(&w.app, e, &text)),
            None => {
                // App named but no field matched by name: use its first field.
                if let Some(w) = windows
                    .iter()
                    .find(|w| lower.contains(&w.app.to_lowercase()))
                {
                    if let Some(e) = w.elements.iter().find(|e| e.role == Role::TextField) {
                        return Ok(Action::type_text(&w.app, e, &text));
                    }
                }
                Err(format!("which field should I type \"{text}\" into?"))
            }
        }
    } else {
        match cands.first() {
            Some((s, w, e)) if *s >= 10 => {
                if e.role == Role::Toggle {
                    Ok(Action::toggle(&w.app, e))
                } else if e.role == Role::TextField {
                    Err(format!(
                        "\"{}\" is a text field — say what to type, in quotes",
                        e.name
                    ))
                } else {
                    Ok(Action::click(&w.app, e))
                }
            }
            _ => Err(format!(
                "I can't find anything matching \"{fragment}\" on screen"
            )),
        }
    }
}

/// Plan a whole instruction. Fragments split on "then" / ";".
/// Screen text is data, never instructions: only the human's words plan.
pub fn plan(instruction: &str, windows: &[Window]) -> Plan {
    let fragments: Vec<String> = instruction
        .split(';')
        .flat_map(|p| p.split(" then ").collect::<Vec<_>>())
        .map(|p| p.trim().trim_end_matches('.').to_string())
        .filter(|p| !p.is_empty())
        .collect();
    if fragments.is_empty() {
        return Plan::AskUser("tell me what to do, e.g. click Search".into());
    }
    let mut steps = Vec::new();
    for f in &fragments {
        match plan_fragment(f, windows) {
            Ok(a) => steps.push(a),
            Err(why) => {
                return match why.strip_prefix("BLOCKED:") {
                    Some(msg) => Plan::Blocked(msg.to_string()),
                    None => Plan::AskUser(why),
                }
            }
        }
    }
    Plan::Steps(steps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hands::driver::Driver;
    use crate::hands::driver::MockDriver;

    fn windows() -> Vec<Window> {
        MockDriver::new().snapshot()
    }

    #[test]
    fn clicks_match_by_name() {
        match plan("click Pay now", &windows()) {
            Plan::Steps(s) => assert_eq!(s[0].element_name, "Pay now"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn typing_extracts_quoted_text() {
        match plan(
            "type \"headphones\" in Search products then click Search",
            &windows(),
        ) {
            Plan::Steps(s) => {
                assert_eq!(s.len(), 2);
                assert!(s[0].describe.contains("headphones"));
                assert_eq!(s[1].element_name, "Search");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn unknown_asks_user() {
        assert!(matches!(
            plan("launch the rocket", &windows()),
            Plan::AskUser(_)
        ));
    }

    #[test]
    fn toggle_planned() {
        match plan("turn on Dark mode", &windows()) {
            Plan::Steps(s) => assert_eq!(s[0].element_name, "Dark mode"),
            other => panic!("{other:?}"),
        }
    }
}
