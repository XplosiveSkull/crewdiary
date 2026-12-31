use crate::db;
use crate::paint;
use anyhow::{bail, Context, Result};
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection};

fn parse_date(date: Option<&str>) -> Result<NaiveDate> {
    match date {
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d")
            .with_context(|| format!("date must be YYYY-MM-DD (got '{d}')")),
        None => Ok(db::today()),
    }
}

fn journal_path(date: NaiveDate) -> std::path::PathBuf {
    db::home_dir()
        .join("journal")
        .join(format!("{}.md", date.format("%Y-%m-%d")))
}

pub fn render_draft(conn: &Connection, date: NaiveDate) -> Result<String> {
    let d = date.format("%Y-%m-%d").to_string();
    let tomorrow = (date + Duration::days(1)).format("%Y-%m-%d").to_string();

    let count =
        |sql: &str, p: &str| -> Result<i64> { Ok(conn.query_row(sql, params![p], |r| r.get(0))?) };
    let done = count(
        "SELECT COUNT(*) FROM runs WHERE status='done' AND substr(COALESCE(ended_at,started_at),1,10)=?1",
        &d,
    )?;
    let failed = count(
        "SELECT COUNT(*) FROM runs WHERE status='failed' AND substr(COALESCE(ended_at,started_at),1,10)=?1",
        &d,
    )?;
    let blocked = count(
        "SELECT COUNT(*) FROM runs WHERE status='blocked' AND substr(COALESCE(ended_at,started_at),1,10)=?1",
        &d,
    )?;
    let (tokens, cost): (Option<i64>, Option<f64>) = conn.query_row(
        "SELECT SUM(tokens), SUM(cost) FROM runs WHERE substr(COALESCE(ended_at,started_at),1,10)=?1",
        params![d],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let mut s = String::new();
    s.push_str(&format!(
        "---\ndate: {d}\nstatus: draft\ngenerated_by: crewdiary\n---\n\n# Journal — {}\n\n",
        date.format("%A, %d %B %Y")
    ));
    s.push_str("## Summary\n\n");
    s.push_str(&format!(
        "- Runs: {done} done · {failed} failed · {blocked} blocked\n- Tokens: {}\n- Cost: ${:.2}\n\n",
        tokens.unwrap_or(0),
        cost.unwrap_or(0.0)
    ));

    s.push_str("## What the crew did\n\n");
    let mut stmt = conn.prepare(
        "SELECT a.name, r.project, r.title, r.status, r.summary
         FROM runs r JOIN agents a ON a.id=r.agent_id
         WHERE substr(COALESCE(r.ended_at,r.started_at),1,10)=?1
         ORDER BY COALESCE(r.project,''), r.started_at",
    )?;
    let runs = stmt
        .query_map(params![d], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if runs.is_empty() {
        s.push_str("_No runs recorded._\n\n");
    } else {
        let mut cur_project: Option<Option<String>> = None;
        for (agent, project, title, status, summary) in &runs {
            if cur_project.as_ref() != Some(project) {
                s.push_str(&format!(
                    "### {}\n\n",
                    db::clean_line(&project.clone().unwrap_or_else(|| "General".into()))
                ));
                cur_project = Some(project.clone());
            }
            let mark = match status.as_str() {
                "done" => "✓",
                "failed" => "✗",
                "blocked" => "⛔",
                _ => "▶",
            };
            s.push_str(&format!(
                "- {mark} **{}** ({}, {status})",
                db::clean_line(title),
                db::clean_line(agent)
            ));
            if let Some(sum) = summary {
                if !sum.is_empty() {
                    s.push_str(&format!(" — {}", db::clean_line(sum)));
                }
            }
            s.push('\n');
        }
        s.push('\n');
    }

    s.push_str("## Decisions you made\n\n");
    let mut stmt = conn.prepare(
        "SELECT a.name, d.title, d.status, d.answer
         FROM decisions d JOIN agents a ON a.id=d.agent_id
         WHERE d.decided_at IS NOT NULL AND substr(d.decided_at,1,10)=?1
         ORDER BY d.decided_at",
    )?;
    let decisions = stmt
        .query_map(params![d], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if decisions.is_empty() {
        s.push_str("_No decisions recorded._\n\n");
    } else {
        for (agent, title, status, answer) in &decisions {
            s.push_str(&format!(
                "- **{}** ({}) → {status}",
                db::clean_line(title),
                db::clean_line(agent)
            ));
            if let Some(a) = answer {
                s.push_str(&format!(": {}", db::clean_line(a)));
            }
            s.push('\n');
        }
        s.push('\n');
    }

    s.push_str("## Notes\n\n");
    let mut stmt = conn.prepare(
        "SELECT a.name, e.payload_json FROM events e LEFT JOIN agents a ON a.id=e.agent_id
         WHERE e.kind='note' AND substr(e.ts,1,10)=?1 ORDER BY e.ts",
    )?;
    let notes = stmt
        .query_map(params![d], |r| {
            Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if notes.is_empty() {
        s.push_str("_No notes._\n\n");
    } else {
        for (agent, payload) in &notes {
            let text = serde_json::from_str::<serde_json::Value>(payload)
                .ok()
                .and_then(|v| v["text"].as_str().map(|t| t.to_string()))
                .unwrap_or_default();
            s.push_str(&format!(
                "- {}: {}\n",
                db::clean_line(&agent.clone().unwrap_or_else(|| "you".into())),
                db::clean_line(&text)
            ));
        }
        s.push('\n');
    }

    s.push_str("## Tomorrow\n\n");
    let mut stmt = conn.prepare(
        "SELECT title, time FROM schedule_items WHERE date=?1 AND done=0 ORDER BY COALESCE(time,'99:99')",
    )?;
    let items = stmt
        .query_map(params![tomorrow], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if items.is_empty() {
        s.push_str("- Nothing planned yet.\n");
    } else {
        for (title, time) in &items {
            s.push_str(&format!(
                "- {} {}\n",
                time.clone().unwrap_or_else(|| "--:--".into()),
                db::clean_line(title)
            ));
        }
    }
    let pending: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE status='pending'",
        [],
        |r| r.get(0),
    )?;
    if pending > 0 {
        s.push_str(&format!(
            "- ⏳ {pending} decision(s) still waiting on you.\n"
        ));
    }
    s.push_str(
        "\n---\n_Drafted by your crew. Edit freely, then approve: `crewdiary journal approve`._\n",
    );
    Ok(s)
}

pub fn draft(conn: &Connection, date: Option<&str>) -> Result<()> {
    let date = parse_date(date)?;
    let d = date.format("%Y-%m-%d").to_string();
    let content = render_draft(conn, date)?;
    let path = journal_path(date);

    let existing_status: Option<String> = conn
        .query_row(
            "SELECT status FROM journal WHERE date=?1",
            params![d],
            |r| r.get(0),
        )
        .ok();

    let write_path = if existing_status.as_deref() == Some("approved") {
        // Never overwrite an approved entry; regenerate alongside.
        db::home_dir().join("journal").join(format!("{d}.draft.md"))
    } else {
        path.clone()
    };
    if write_path.exists() {
        if let Ok(old) = std::fs::read_to_string(&write_path) {
            if old != content {
                let bak = write_path.with_extension("md.bak");
                let _ = std::fs::write(&bak, old);
                println!("  (previous draft backed up: {})", bak.display());
            }
        }
    }
    std::fs::write(&write_path, &content)
        .with_context(|| format!("writing {}", write_path.display()))?;

    if existing_status.as_deref() != Some("approved") {
        conn.execute(
            "INSERT INTO journal(date, status, path, updated_at) VALUES (?1,'draft',?2,?3)
             ON CONFLICT(date) DO UPDATE SET status='draft', path=?2, updated_at=?3",
            params![d, write_path.display().to_string(), db::ts(db::now_local())],
        )?;
    }
    db::log_event(
        conn,
        "journal_drafted",
        None,
        None,
        serde_json::json!({"date": d, "path": write_path.display().to_string()}),
    )?;
    println!(
        "{} journal draft written: {}",
        paint("32", "✓"),
        write_path.display()
    );
    if existing_status.as_deref() == Some("approved") {
        println!("  (approved entry untouched — regenerated draft is alongside it)");
    }
    Ok(())
}

pub fn show(conn: &Connection, date: Option<&str>) -> Result<()> {
    let date = parse_date(date)?;
    let path = journal_path(date);
    if !path.exists() {
        bail!(
            "no journal for {}. Draft one from the ledger:  crewdiary journal draft {}",
            date.format("%Y-%m-%d"),
            date.format("%Y-%m-%d")
        );
    }
    let _ = conn;
    print!("{}", std::fs::read_to_string(&path)?);
    Ok(())
}

pub fn approve(conn: &Connection, date: Option<&str>) -> Result<()> {
    let date = parse_date(date)?;
    let d = date.format("%Y-%m-%d").to_string();
    let path = journal_path(date);
    if !path.exists() {
        bail!("no journal draft for {d}. First:  crewdiary journal draft {d}");
    }
    // Flip front-matter status in the file, keep everything else as edited.
    let content = std::fs::read_to_string(&path)?;
    let updated = if let Some(stripped) = content.strip_prefix("---") {
        match stripped.find("\n---") {
            Some(end) => {
                let (head, rest) = content.split_at(3 + end);
                format!(
                    "{}{}",
                    head.replacen("status: draft", "status: approved", 1),
                    rest
                )
            }
            None => content.clone(),
        }
    } else {
        content.clone()
    };
    std::fs::write(&path, updated)?;
    conn.execute(
        "INSERT INTO journal(date, status, path, updated_at) VALUES (?1,'approved',?2,?3)
         ON CONFLICT(date) DO UPDATE SET status='approved', updated_at=?3",
        params![d, path.display().to_string(), db::ts(db::now_local())],
    )?;
    db::log_event(
        conn,
        "journal_approved",
        None,
        None,
        serde_json::json!({"date": d}),
    )?;
    println!("{} journal for {} approved", paint("32", "✓"), d);
    Ok(())
}
