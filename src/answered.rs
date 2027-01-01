//! Already Answered — the ask-gate. Agents may never ask the boss a
//! question the boss already answered. Reads crewdiary's own decision
//! store (`decisions`) plus captured answers in the append-only ledger
//! (`answer_captured` events) — no parallel database. Changed minds
//! supersede via `answer_superseded` events; history is never edited.
//! Matching is token+synonym (Tanglish included), fail-safe = ask:
//! a far rephrasing may miss, it must never false-block.

use anyhow::Result;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashSet;

const STOP: &[&str] = &[
    "a", "an", "the", "is", "are", "was", "were", "do", "does", "did", "should", "shall", "will",
    "would", "can", "could", "i", "you", "we", "it", "this", "that", "to", "of", "in", "on", "for",
    "with", "or", "and", "if", "then", "what", "which", "when", "where", "who", "how", "why", "me",
    "my", "your", "our", "please", "tell", "say", "use", "using", "used", "be", "been", "being",
    "have", "has", "had", "enna", "eppo", "epdi", "enga", "yaaru", "edhu", "idhu", "adhu",
    "enakku", "unakku", "namakku", "konjam", "sollu", "paaru", "theva", "venum", "vendam", "aama",
    "illa", "seri", "ok", "okay",
];

fn synonym(t: &str) -> &str {
    match t {
        "deploy" | "publish" | "ship" | "launch" | "release" => "release",
        "environment" | "env" => "env",
        "stage" | "staging" => "staging",
        "production" | "prod" => "prod",
        "testing" | "tests" | "qa" | "test" => "test",
        "nalaiku" | "naalaiku" | "tomorrow" => "tomorrow",
        "ipo" | "ippo" | "now" => "now",
        "inniku" | "innaiku" | "today" => "today",
        "pannu" | "pannalama" | "seiyalama" | "do" => "do",
        "captions" | "caption" => "caption",
        "cost" | "rate" | "charge" | "price" => "price",
        "approval" | "permission" | "approve" => "approve",
        "remove" | "delete" => "delete",
        "posting" | "reel" | "post" => "post",
        "when" | "time" => "time",
        other => other,
    }
}

pub fn tokens(text: &str) -> HashSet<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| t.len() > 1)
        .map(synonym)
        .filter(|t| !STOP.contains(t))
        .map(str::to_string)
        .collect()
}

/// Containment-weighted Jaccard: rephrased short questions still match.
pub fn similarity(a: &str, b: &str) -> f64 {
    let (ta, tb) = (tokens(a), tokens(b));
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count() as f64;
    let union = ta.union(&tb).count() as f64;
    let containment = 0.75 * inter / ta.len().min(tb.len()) as f64;
    (inter / union).max(containment)
}

#[derive(Debug, Clone)]
pub struct Answer {
    /// "decision:<id>" or "event:<id>" — supersession target handle.
    pub handle: String,
    pub question: String,
    pub answer: String,
    pub scope: String,
    pub date: String,
    pub superseded: bool,
}

/// Every live answer: decided rows + captured-answer ledger events,
/// minus anything an `answer_superseded` event retired.
pub fn load_answers(conn: &Connection) -> Result<Vec<Answer>> {
    let mut superseded: HashSet<String> = HashSet::new();
    {
        let mut stmt =
            conn.prepare("SELECT payload_json FROM events WHERE kind='answer_superseded'")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for row in rows {
            let p: Value = serde_json::from_str(&row?).unwrap_or_else(|_| json!({}));
            if let Some(s) = p.get("supersedes").and_then(Value::as_str) {
                superseded.insert(s.to_string());
            } else if let Some(n) = p.get("supersedes").and_then(Value::as_i64) {
                superseded.insert(format!("decision:{n}"));
            }
        }
    }
    let mut out = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT d.id, d.title, d.answer, COALESCE(d.decided_at, d.created_at), r.project
             FROM decisions d LEFT JOIN runs r ON r.id = d.run_id
             WHERE d.answer IS NOT NULL AND d.answer != ''
               AND d.status IN ('approved','rejected','answered','decided')
             ORDER BY d.id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?;
        for row in rows {
            let (id, question, answer, date, scope) = row?;
            let handle = format!("decision:{id}");
            out.push(Answer {
                superseded: superseded.contains(&handle),
                handle,
                question,
                answer,
                scope: scope.unwrap_or_else(|| "global".to_string()),
                date: date.chars().take(10).collect(),
            });
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT id, ts, project, payload_json FROM events
             WHERE kind='answer_captured' ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (id, ts, project, payload) = row?;
            let p: Value = serde_json::from_str(&payload).unwrap_or_else(|_| json!({}));
            let handle = format!("event:{id}");
            out.push(Answer {
                superseded: superseded.contains(&handle),
                handle,
                question: p["question"].as_str().unwrap_or_default().to_string(),
                answer: p["answer"].as_str().unwrap_or_default().to_string(),
                scope: p["scope"]
                    .as_str()
                    .map(str::to_string)
                    .or(project)
                    .unwrap_or_else(|| "global".to_string()),
                date: ts.chars().take(10).collect(),
            });
        }
    }
    Ok(out)
}

#[derive(Debug)]
pub struct Verdict {
    pub verdict: &'static str,
    pub score: f64,
    pub action: String,
    pub matched: Option<Answer>,
}

fn is_stale(a: &Answer, stale_days: i64) -> bool {
    let time_bound = tokens(&a.question)
        .iter()
        .any(|t| matches!(t.as_str(), "time" | "today" | "tomorrow" | "now" | "price"));
    if !time_bound {
        return false;
    }
    match chrono::NaiveDate::parse_from_str(&a.date, "%Y-%m-%d") {
        Ok(d) => (crate::db::today() - d).num_days() > stale_days,
        Err(_) => false,
    }
}

/// ALREADY_ANSWERED (cite + proceed) / STALE (ask as change) /
/// SIMILAR (ask normally) / NOT_ANSWERED (ask, then capture).
pub fn check(question: &str, answers: &[Answer], scope: &str, stale_days: i64) -> Verdict {
    let mut best: Option<&Answer> = None;
    let mut best_score = 0.0f64;
    for a in answers {
        if a.superseded {
            continue;
        }
        let in_scope = if scope == "global" {
            a.scope == "global"
        } else {
            a.scope == scope || a.scope == "global"
        };
        if !in_scope {
            continue;
        }
        let s = similarity(question, &a.question);
        if s > best_score {
            best = Some(a);
            best_score = s;
        }
    }
    let Some(m) = best.filter(|_| best_score >= 0.35) else {
        return Verdict {
            verdict: "NOT_ANSWERED",
            score: best_score,
            action: "Ask the boss. Then capture the answer.".to_string(),
            matched: None,
        };
    };
    let cite = if m.date.is_empty() {
        format!("\"{}\"", m.answer)
    } else {
        format!("\"{}\" ({})", m.answer, m.date)
    };
    if best_score >= 0.55 {
        if is_stale(m, stale_days) {
            return Verdict {
                verdict: "STALE",
                score: best_score,
                action: format!(
                    "Ask as a change: 'Last time you said {cite}. Still that, or changed?'"
                ),
                matched: Some(m.clone()),
            };
        }
        return Verdict {
            verdict: "ALREADY_ANSWERED",
            score: best_score,
            action: format!("Do not ask. Proceed and cite: 'Using {cite} — already answered.'"),
            matched: Some(m.clone()),
        };
    }
    Verdict {
        verdict: "SIMILAR",
        score: best_score,
        action: format!("Different question — ask normally. Related prior answer: {cite}."),
        matched: Some(m.clone()),
    }
}

/// Capture an answer into the ledger. `supersedes` retires an older
/// handle ("decision:<id>" / "event:<id>") without editing history.
pub fn capture(
    conn: &Connection,
    question: &str,
    answer: &str,
    scope: &str,
    words: &str,
    supersedes: Option<&str>,
) -> Result<()> {
    crate::db::log_event(
        conn,
        "answer_captured",
        None,
        Some(scope),
        json!({
            "question": question,
            "answer": answer,
            "user_words": if words.is_empty() { answer } else { words },
            "scope": scope,
        }),
    )?;
    if let Some(old) = supersedes {
        crate::db::log_event(
            conn,
            "answer_superseded",
            None,
            Some(scope),
            json!({ "supersedes": old, "by_question": question }),
        )?;
    }
    Ok(())
}

/// PreToolUse ask-gate body: block AskUserQuestion when already
/// answered (exit 2, citation shown). Returns (exit_code, message).
pub fn hook_ask_gate(conn: &Connection, payload: &Value, scope: &str) -> Result<(i32, String)> {
    let tool = payload
        .get("tool_name")
        .or_else(|| payload.get("tool"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !tool.contains("AskUser") && tool != "ask" && tool != "question" {
        return Ok((0, String::new()));
    }
    let input = payload
        .get("tool_input")
        .or_else(|| payload.get("input"))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut questions: Vec<String> = Vec::new();
    if let Some(qs) = input.get("questions").and_then(Value::as_array) {
        for q in qs {
            if let Some(t) = q.get("question").and_then(Value::as_str) {
                questions.push(t.to_string());
            }
        }
    } else if let Some(t) = input.get("question").and_then(Value::as_str) {
        questions.push(t.to_string());
    }
    let answers = load_answers(conn)?;
    for q in questions {
        if q.trim().is_empty() {
            continue;
        }
        let v = check(&q, &answers, scope, 90);
        match v.verdict {
            "ALREADY_ANSWERED" => {
                return Ok((2, format!("ALREADY ANSWERED — {}", v.action)));
            }
            "STALE" => return Ok((2, format!("STALE ANSWER — {}", v.action))),
            _ => {}
        }
    }
    Ok((0, String::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL,
             kind TEXT NOT NULL, agent_id INTEGER, project TEXT,
             payload_json TEXT NOT NULL DEFAULT '{}', prev_hash TEXT, entry_hash TEXT);
             CREATE TABLE runs(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT);
             CREATE TABLE decisions(id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER NOT NULL,
             run_id INTEGER, title TEXT NOT NULL, context TEXT NOT NULL DEFAULT '',
             options_json TEXT NOT NULL DEFAULT '[]', urgency TEXT NOT NULL DEFAULT 'normal',
             status TEXT NOT NULL DEFAULT 'pending', answer TEXT,
             created_at TEXT NOT NULL, decided_at TEXT);",
        )
        .unwrap();
        c
    }

    #[test]
    fn capture_then_reask_is_already_answered_with_citation() {
        let c = conn();
        capture(
            &c,
            "Which environment for the release?",
            "staging dhaan, prod vendam",
            "global",
            "staging dhaan, prod vendam",
            None,
        )
        .unwrap();
        let answers = load_answers(&c).unwrap();
        let v = check("Which env should we deploy to?", &answers, "global", 90);
        assert_eq!(v.verdict, "ALREADY_ANSWERED");
        assert!(v.action.contains("staging dhaan, prod vendam"));
    }

    #[test]
    fn never_answered_asks_and_similar_does_not_block() {
        let c = conn();
        capture(
            &c,
            "Caption language for posts?",
            "English only, global reach",
            "global",
            "",
            None,
        )
        .unwrap();
        let answers = load_answers(&c).unwrap();
        assert_eq!(
            check("What time is the dentist?", &answers, "global", 90).verdict,
            "NOT_ANSWERED"
        );
        // Similar-but-different must not false-block.
        let v = check("Caption tone for the video post?", &answers, "global", 90);
        assert_ne!(v.verdict, "ALREADY_ANSWERED");
    }

    #[test]
    fn scope_isolation_and_global_applies() {
        let c = conn();
        capture(&c, "Which env?", "prod mirror", "project-b", "", None).unwrap();
        capture(&c, "Caption language?", "English only", "global", "", None).unwrap();
        let answers = load_answers(&c).unwrap();
        // Project B's answer does not answer project A.
        assert_eq!(
            check("Which env?", &answers, "project-a", 90).verdict,
            "NOT_ANSWERED"
        );
        assert_eq!(
            check("Which env?", &answers, "project-b", 90).verdict,
            "ALREADY_ANSWERED"
        );
        // Global answer applies inside a project.
        assert_eq!(
            check("Caption language?", &answers, "project-a", 90).verdict,
            "ALREADY_ANSWERED"
        );
    }

    #[test]
    fn supersession_retires_old_answer() {
        let c = conn();
        capture(&c, "Caption language?", "English only", "global", "", None).unwrap();
        let old = load_answers(&c).unwrap()[0].handle.clone();
        capture(
            &c,
            "Caption language?",
            "Tanglish captions",
            "global",
            "",
            Some(&old),
        )
        .unwrap();
        let answers = load_answers(&c).unwrap();
        let v = check("Caption language?", &answers, "global", 90);
        assert_eq!(v.verdict, "ALREADY_ANSWERED");
        assert!(v.action.contains("Tanglish captions"));
    }

    #[test]
    fn stale_time_bound_answer_asks_as_change() {
        let old = Answer {
            handle: "event:1".into(),
            question: "What price today?".into(),
            answer: "499".into(),
            scope: "global".into(),
            date: "2020-01-01".into(),
            superseded: false,
        };
        let v = check("What price today?", &[old], "global", 90);
        assert_eq!(v.verdict, "STALE");
    }

    #[test]
    fn hook_blocks_ask_user_question() {
        let c = conn();
        capture(
            &c,
            "Caption language?",
            "English only, global reach",
            "global",
            "",
            None,
        )
        .unwrap();
        let payload = json!({"tool_name": "AskUserQuestion",
            "tool_input": {"questions": [{"question": "Caption language?"}]}});
        let (code, msg) = hook_ask_gate(&c, &payload, "global").unwrap();
        assert_eq!(code, 2);
        assert!(msg.contains("ALREADY ANSWERED"));
        let other = json!({"tool_name": "Bash", "tool_input": {"command": "ls"}});
        assert_eq!(hook_ask_gate(&c, &other, "global").unwrap().0, 0);
    }
}
