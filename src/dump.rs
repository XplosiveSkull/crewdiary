//! Brain-dump capture shared by CLI text, schedule, and voice notes:
//! plain words in ("movie night saturday 8pm"), a plan item out.

use crate::db;
use anyhow::{bail, Result};
use rusqlite::{params, Connection};

pub struct Captured {
    pub id: i64,
    pub date: String,
    pub time: Option<String>,
    pub title: String,
}

/// Parse date/time words out of a dump. Returns (date, time, title).
pub fn parse(raw: &str) -> Result<(String, Option<String>, String)> {
    let raw = raw.trim();
    if raw.is_empty() {
        bail!("brain dump must not be empty");
    }
    let lower = raw.to_lowercase();
    let mut date = db::today();
    let mut title = raw.to_string();
    if lower.contains("tomorrow") {
        date += chrono::Duration::days(1);
        title = title.replace("tomorrow", "").replace("Tomorrow", "");
    }
    {
        use chrono::Datelike;
        const DAYS: [(&str, u32); 7] = [
            ("monday", 0),
            ("tuesday", 1),
            ("wednesday", 2),
            ("thursday", 3),
            ("friday", 4),
            ("saturday", 5),
            ("sunday", 6),
        ];
        for (name, target) in DAYS {
            if lower.split_whitespace().any(|w| w == name) {
                let today_wd = db::today().weekday().num_days_from_monday();
                let mut ahead = (target + 7 - today_wd) % 7;
                if ahead == 0 {
                    ahead = 7;
                }
                date = db::today() + chrono::Duration::days(ahead as i64);
                title = title
                    .split_whitespace()
                    .filter(|w| w.to_lowercase() != name)
                    .collect::<Vec<_>>()
                    .join(" ");
                break;
            }
        }
    }
    let mut time: Option<String> = None;
    let words: Vec<&str> = title.split_whitespace().collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let lw = w.to_lowercase();
        let (core, suffix) = if let Some(c) = lw.strip_suffix("pm") {
            (c.to_string(), Some("pm"))
        } else if let Some(c) = lw.strip_suffix("am") {
            (c.to_string(), Some("am"))
        } else {
            (lw.clone(), None)
        };
        let parts: Vec<&str> = core.split(':').collect();
        let parsed = if parts.len() == 1 && suffix.is_some() {
            match parts[0].parse::<u32>() {
                Ok(h) if (1..=12).contains(&h) => Some((h, 0)),
                _ => None,
            }
        } else if parts.len() == 2 {
            match (parts[0].parse::<u32>(), parts[1].parse::<u32>()) {
                (Ok(h), Ok(m)) if h < 24 && m < 60 => Some((h, m)),
                _ => None,
            }
        } else {
            None
        };
        if let Some((mut h, m)) = parsed {
            let suffix = suffix.or_else(|| {
                words.get(i + 1).and_then(|n| {
                    let n = n.to_lowercase();
                    if n == "pm" {
                        Some("pm")
                    } else if n == "am" {
                        Some("am")
                    } else {
                        None
                    }
                })
            });
            if suffix == Some("pm") && h < 12 {
                h += 12;
            }
            if suffix == Some("am") && h == 12 {
                h = 0;
            }
            if suffix.is_some()
                && words.get(i + 1).map(|n| n.to_lowercase()) == suffix.map(|x| x.to_string())
            {
                i += 1;
            }
            time = Some(format!("{h:02}:{m:02}"));
        } else {
            kept.push(w);
        }
        i += 1;
    }
    let title = kept.join(" ").trim().to_string();
    if title.is_empty() {
        bail!("brain dump needs some words besides the date/time");
    }
    if title.chars().count() > 500 {
        bail!("brain dump is too long (max 500 chars)");
    }
    Ok((date.format("%Y-%m-%d").to_string(), time, title))
}

/// Capture a dump into the plan + ledger. `source` = text|voice|schedule.
pub fn capture(conn: &Connection, raw: &str, source: &str) -> Result<Captured> {
    let (date_s, time, title) = parse(raw)?;
    conn.execute(
        "INSERT INTO schedule_items(kind, title, date, time, agent_id, created_at, assigned_by, status)
         VALUES ('human', ?1, ?2, ?3, NULL, ?4, 'boss', 'open')",
        params![title, date_s, time, db::ts(db::now_local())],
    )?;
    let id = conn.last_insert_rowid();
    db::log_event(
        conn,
        "brain_dump",
        None,
        None,
        serde_json::json!({"item_id": id, "title": title, "date": date_s, "time": time, "source": source}),
    )?;
    Ok(Captured {
        id,
        date: date_s,
        time,
        title,
    })
}
