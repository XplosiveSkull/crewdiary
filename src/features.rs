//! 0.2.0 features: weekly review, agent report cards, recurring jobs,
//! doctor health check, single-file export/import. All local, zero network.
use crate::db;
use crate::paint;
use anyhow::{bail, Context, Result};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};

fn dstr(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

// ---------- Weekly review ----------
pub fn review(conn: &Connection, days: i64, json: bool) -> Result<()> {
    if !(1..=90).contains(&days) {
        bail!("--days must be between 1 and 90");
    }
    let end = db::today();
    let start = end - Duration::days(days - 1);
    let (s, e) = (dstr(start), dstr(end));
    let q = |sql: &str| -> Result<i64> { Ok(conn.query_row(sql, params![s, e], |r| r.get(0))?) };
    let done = q("SELECT COUNT(*) FROM runs WHERE status='done' AND substr(COALESCE(ended_at,started_at),1,10) BETWEEN ?1 AND ?2")?;
    let failed = q("SELECT COUNT(*) FROM runs WHERE status='failed' AND substr(COALESCE(ended_at,started_at),1,10) BETWEEN ?1 AND ?2")?;
    let blocked = q("SELECT COUNT(*) FROM runs WHERE status='blocked' AND substr(COALESCE(ended_at,started_at),1,10) BETWEEN ?1 AND ?2")?;
    let (tokens, cost): (Option<i64>, Option<f64>) = conn.query_row(
        "SELECT SUM(tokens), SUM(cost) FROM runs WHERE substr(COALESCE(ended_at,started_at),1,10) BETWEEN ?1 AND ?2",
        params![s, e],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let decided = q("SELECT COUNT(*) FROM decisions WHERE decided_at IS NOT NULL AND substr(decided_at,1,10) BETWEEN ?1 AND ?2")?;
    let pending: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE status='pending'",
        [],
        |r| r.get(0),
    )?;
    let journals =
        q("SELECT COUNT(*) FROM journal WHERE status='approved' AND date BETWEEN ?1 AND ?2")?;
    let mut stmt = conn.prepare(
        "SELECT a.name, COUNT(*) c FROM runs r JOIN agents a ON a.id=r.agent_id
         WHERE r.status='done' AND substr(COALESCE(r.ended_at,r.started_at),1,10) BETWEEN ?1 AND ?2
         GROUP BY a.name ORDER BY c DESC LIMIT 1",
    )?;
    let top: Option<(String, i64)> = stmt
        .query_row(params![s, e], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "from": s, "to": e, "days": days, "done": done, "failed": failed,
                "blocked": blocked, "tokens": tokens.unwrap_or(0),
                "cost": cost.unwrap_or(0.0), "decisions_made": decided,
                "decisions_pending": pending, "journals_approved": journals,
                "top_agent": top.as_ref().map(|(n, c)| serde_json::json!({"name": n, "done": c}))
            }))?
        );
        return Ok(());
    }
    println!(
        "\n{}  {} → {}\n",
        paint("1", &format!("🗓  Review — last {days} day(s)")),
        s,
        e
    );
    println!("   Runs:      {done} done · {failed} failed · {blocked} blocked");
    println!(
        "   Spend:     {} tokens · ${:.2}",
        tokens.unwrap_or(0),
        cost.unwrap_or(0.0)
    );
    println!("   Decisions: {decided} made · {pending} still waiting on you");
    println!(
        "   Journal:   {journals} approved entr{}",
        if journals == 1 { "y" } else { "ies" }
    );
    if let Some((name, c)) = top {
        println!("   MVP:       {} ({c} done)", db::clean(&name));
    }
    if pending > 0 {
        println!(
            "\n   {} clear the inbox:  crewdiary inbox",
            paint("33", "→")
        );
    }
    println!();
    Ok(())
}

// ---------- Agent report card ----------
pub fn report(conn: &Connection, days: i64, json: bool) -> Result<()> {
    if !(1..=365).contains(&days) {
        bail!("--days must be between 1 and 365");
    }
    let start = dstr(db::today() - Duration::days(days - 1));
    let mut stmt = conn.prepare(
        "SELECT a.name, a.autonomy,
           SUM(r.status='done'), SUM(r.status='failed'), SUM(r.status='blocked'),
           COALESCE(SUM(r.tokens),0), COALESCE(SUM(r.cost),0)
         FROM agents a LEFT JOIN runs r ON r.agent_id=a.id
           AND substr(COALESCE(r.ended_at,r.started_at),1,10) >= ?1
         GROUP BY a.id ORDER BY a.name",
    )?;
    let rows = stmt
        .query_map(params![start], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, f64>(6)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if json {
        let v: Vec<_> = rows
            .iter()
            .map(|(n, a, d, f, b, t, c)| {
                let (d, f, b) = (d.unwrap_or(0), f.unwrap_or(0), b.unwrap_or(0));
                let total = d + f + b;
                serde_json::json!({"agent": n, "autonomy": a, "done": d, "failed": f,
                    "blocked": b, "success_rate": if total>0 { Some(d as f64/total as f64) } else { None },
                    "tokens": t, "cost": c})
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }
    println!(
        "\n{}\n",
        paint("1", &format!("🏅 Agent report card — last {days} day(s)"))
    );
    if rows.is_empty() {
        println!("   No agents yet. Add one:  crewdiary agent add claude-code\n");
        return Ok(());
    }
    for (name, autonomy, d, f, b, t, c) in &rows {
        let (d, f, b) = (d.unwrap_or(0), f.unwrap_or(0), b.unwrap_or(0));
        let total = d + f + b;
        let rate = if total > 0 {
            format!("{:.0}% success", 100.0 * d as f64 / total as f64)
        } else {
            "no runs yet".to_string()
        };
        println!(
            "   {:<20} {:<6} {} done · {} failed · {} blocked · {} · {} tokens · ${:.2}",
            db::clean(name),
            autonomy,
            d,
            f,
            b,
            rate,
            t,
            c
        );
    }
    println!();
    Ok(())
}

// ---------- Recurring jobs ----------
pub fn valid_time(t: &str) -> Result<()> {
    let ok = t.len() == 5
        && t.as_bytes()[2] == b':'
        && t[..2].parse::<u32>().map(|h| h < 24).unwrap_or(false)
        && t[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false);
    if !ok {
        bail!("time must be HH:MM (00:00-23:59), got '{t}'");
    }
    Ok(())
}

fn next_due(cadence: &str, last_done: Option<&str>) -> NaiveDate {
    let today = db::today();
    let Some(last) = last_done.and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else {
        return today;
    };
    match cadence {
        "weekly" => last + Duration::days(7),
        "weekdays" => {
            let mut d = last + Duration::days(1);
            while matches!(d.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
                d += Duration::days(1);
            }
            d
        }
        _ => last + Duration::days(1),
    }
}

pub fn job_add(
    conn: &Connection,
    agent: &str,
    title: &str,
    cadence: &str,
    time: Option<&str>,
    budget_tokens: Option<i64>,
) -> Result<()> {
    if !["daily", "weekdays", "weekly"].contains(&cadence) {
        bail!("cadence must be daily, weekdays, or weekly (got '{cadence}')");
    }
    if title.trim().is_empty() {
        bail!("job title must not be empty");
    }
    if let Some(t) = time {
        valid_time(t)?;
    }
    if budget_tokens.map(|b| b < 0).unwrap_or(false) {
        bail!("budget must not be negative");
    }
    let aid = db::agent_id(conn, agent)?;
    conn.execute(
        "INSERT INTO jobs(agent_id,title,cadence,time,budget_tokens,created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![aid, title.trim(), cadence, time, budget_tokens, db::ts(db::now_local())],
    )?;
    let id = conn.last_insert_rowid();
    db::log_event(
        conn,
        "job_added",
        Some(aid),
        None,
        serde_json::json!({"job_id": id, "title": title, "cadence": cadence}),
    )?;
    println!(
        "{} job #{} added: {} ({}, {})",
        paint("32", "✓"),
        id,
        db::clean(title),
        cadence,
        agent
    );
    Ok(())
}

pub fn job_list(conn: &Connection, due_only: bool) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT j.id, a.name, j.title, j.cadence, j.time, j.budget_tokens, j.enabled, j.last_done_date
         FROM jobs j JOIN agents a ON a.id=j.agent_id ORDER BY j.id",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<i64>>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, Option<String>>(7)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let today = db::today();
    let mut shown = 0;
    for (id, agent, title, cadence, time, budget, enabled, last) in &rows {
        let due = next_due(cadence, last.as_deref());
        let is_due = *enabled == 1 && due <= today;
        if due_only && !is_due {
            continue;
        }
        shown += 1;
        println!(
            "  {} #{:<3} {:<20} {} · {} {}{} · next due {}{}",
            if is_due {
                paint("33", "●")
            } else {
                "○".to_string()
            },
            id,
            db::clean(agent),
            db::clean(title),
            cadence,
            time.clone().unwrap_or_default(),
            budget
                .map(|b| format!(" · cap {b} tokens"))
                .unwrap_or_default(),
            dstr(due),
            if *enabled == 0 { " (disabled)" } else { "" }
        );
    }
    if shown == 0 {
        if due_only {
            println!("No jobs due. ✓");
        } else {
            println!("No recurring jobs. Add:  crewdiary job add --agent muse --title \"Morning scan\" --cadence daily --at 08:00");
        }
    }
    Ok(())
}

pub fn job_done(conn: &Connection, id: i64) -> Result<()> {
    let n = conn.execute(
        "UPDATE jobs SET last_done_date=?1 WHERE id=?2",
        params![dstr(db::today()), id],
    )?;
    if n == 0 {
        bail!("no job #{id}. See:  crewdiary job list");
    }
    db::log_event(
        conn,
        "job_done",
        None,
        None,
        serde_json::json!({"job_id": id}),
    )?;
    println!("{} job #{} done for today", paint("32", "✓"), id);
    Ok(())
}

pub fn job_set_enabled(conn: &Connection, id: i64, enabled: bool) -> Result<()> {
    let n = conn.execute(
        "UPDATE jobs SET enabled=?1 WHERE id=?2",
        params![enabled as i64, id],
    )?;
    if n == 0 {
        bail!("no job #{id}");
    }
    println!(
        "{} job #{} {}",
        paint("32", "✓"),
        id,
        if enabled { "enabled" } else { "disabled" }
    );
    Ok(())
}

// ---------- Doctor ----------
pub fn doctor(conn: &Connection) -> Result<()> {
    let home = db::home_dir();
    println!("\n{}\n", paint("1", "🩺 crewdiary doctor"));
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .unwrap_or_else(|e| format!("error: {e}"));
    let ok = integrity == "ok";
    println!(
        "   {} database integrity: {}",
        if ok {
            paint("32", "✓")
        } else {
            paint("31", "✗")
        },
        integrity
    );
    let fk: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| {
            r.get(0)
        })
        .unwrap_or(-1);
    println!(
        "   {} foreign keys: {}",
        if fk == 0 {
            paint("32", "✓")
        } else {
            paint("31", "✗")
        },
        if fk == 0 {
            "clean".into()
        } else {
            format!("{fk} violation(s)")
        }
    );
    match crate::ledger::verify_chain(conn) {
        Ok(rep) if rep.first_broken.is_none() => println!(
            "   {} diary chain: {} entries, tamper-evident ✓",
            paint("32", "✓"),
            rep.checked
        ),
        Ok(rep) => println!(
            "   {} diary chain BROKEN at entry #{} — history was edited outside crewdiary",
            paint("31", "✗"),
            rep.first_broken.unwrap_or(-1)
        ),
        Err(e) => println!("   {} diary chain check failed: {e}", paint("31", "✗")),
    }
    println!("   · design: one system, locked CD icon, Approve green / Reject red");
    println!(
        "   · approval expiry: high {}h · normal {}h · low {}h (silence blocks)",
        crate::ledger::expiry_hours("high"),
        crate::ledger::expiry_hours("normal"),
        crate::ledger::expiry_hours("low")
    );
    for (label, table) in [
        ("agents", "agents"),
        ("runs", "runs"),
        ("decisions", "decisions"),
        ("ledger events", "events"),
        ("jobs", "jobs"),
    ] {
        let n: i64 = conn
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(-1);
        println!("   · {label}: {n}");
    }
    let stale: i64 = conn.query_row(
        "SELECT COUNT(*) FROM runs WHERE status='running' AND started_at < datetime('now','localtime','-4 hours')",
        [],
        |r| r.get(0),
    ).unwrap_or(0);
    if stale > 0 {
        println!(
            "   {} {stale} run(s) running >4h — stale? end them with `crewdiary log run-end`",
            paint("33", "⚠")
        );
    }
    let db_size = std::fs::metadata(home.join("crewdiary.db"))
        .map(|m| m.len())
        .unwrap_or(0);
    println!(
        "   · home: {} (db {:.1} KB)",
        home.display(),
        db_size as f64 / 1024.0
    );
    println!("   · version: {}", env!("CARGO_PKG_VERSION"));
    if !ok {
        bail!("database integrity check failed — restore from an export");
    }
    println!("\n   All good. ✓\n");
    Ok(())
}

// ---------- Export / import ----------
/// Allowlisted export/import schema. Column names in an import file
/// are attacker-shaped input: they are NEVER interpolated into SQL
/// unless they appear verbatim in this list for that table. Secret
/// columns (`token_hash` and friends) are deliberately absent, so an
/// export can never leak credential hashes and an import can never
/// plant a chosen credential (audit H3). Import is still trusted
/// input only — it restores history, including past verdicts — so
/// only import backups you made yourself.
const EXPORT_SCHEMA: &[(&str, &[&str])] = &[
    (
        "agents",
        &[
            "id",
            "name",
            "autonomy",
            "daily_budget_tokens",
            "daily_budget_money",
            "created_at",
            "kind",
            "connected_at",
            "owner_user_id",
        ],
    ),
    (
        "runs",
        &[
            "id",
            "agent_id",
            "project",
            "title",
            "started_at",
            "ended_at",
            "status",
            "summary",
            "tokens",
            "cost",
        ],
    ),
    (
        "decisions",
        &[
            "id",
            "agent_id",
            "run_id",
            "title",
            "context",
            "options_json",
            "urgency",
            "status",
            "answer",
            "created_at",
            "decided_at",
            "decided_by",
            "expires_at",
            "criteria_json",
            "criteria_frozen_at",
        ],
    ),
    (
        "events",
        &[
            "id",
            "ts",
            "kind",
            "agent_id",
            "project",
            "payload_json",
            "prev_hash",
            "entry_hash",
        ],
    ),
    ("journal", &["date", "status", "path", "updated_at"]),
    (
        "schedule_items",
        &[
            "id",
            "kind",
            "title",
            "date",
            "time",
            "agent_id",
            "done",
            "created_at",
            "source_key",
            "priority",
            "assigned_by",
            "status",
            "owner_user_id",
        ],
    ),
    (
        "jobs",
        &[
            "id",
            "agent_id",
            "title",
            "cadence",
            "time",
            "budget_tokens",
            "enabled",
            "last_done_date",
            "created_at",
        ],
    ),
];

/// Columns that must never leave or enter via export/import, even if
/// a future schema change adds one to a table above.
fn is_secret_column(col: &str) -> bool {
    let c = col.to_ascii_lowercase();
    c == "token"
        || c.starts_with("token_")
        || c.ends_with("_token")
        || c.contains("password")
        || c.contains("secret")
        || c.ends_with("_hash") && c != "prev_hash" && c != "entry_hash"
        || c == "code_hash"
}

fn allowlisted_columns(table: &str) -> Option<&'static [&'static str]> {
    EXPORT_SCHEMA
        .iter()
        .find(|(t, _)| *t == table)
        .map(|(_, cols)| *cols)
}

/// Validate an import document against the allowlist before any row
/// is written. Unknown tables and unknown columns are rejected
/// outright; secret columns from older exports are dropped (never
/// imported) so pre-fix backups still restore, minus credentials.
fn validate_import(v: &serde_json::Value) -> Result<()> {
    let obj = v.as_object().ok_or_else(|| {
        anyhow::anyhow!("not a crewdiary export file (top level must be an object)")
    })?;
    const META_KEYS: &[&str] = &[
        "crewdiary_export",
        "exported_at",
        "journal_files",
        "guidance",
    ];
    for key in obj.keys() {
        if !META_KEYS.contains(&key.as_str()) && allowlisted_columns(key).is_none() {
            bail!("import refused: unknown table '{key}' in export file");
        }
    }
    for (table, cols) in EXPORT_SCHEMA {
        let Some(rows) = obj.get(*table) else {
            continue;
        };
        let rows = rows
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("import refused: '{table}' must be an array"))?;
        for row in rows {
            let row = row.as_object().ok_or_else(|| {
                anyhow::anyhow!("import refused: every '{table}' row must be an object")
            })?;
            if row.is_empty() {
                bail!("import refused: empty row in '{table}'");
            }
            for (col, val) in row {
                if is_secret_column(col) {
                    continue; // dropped on import, never stored
                }
                if !cols.contains(&col.as_str()) {
                    bail!("import refused: unknown column '{col}' for table '{table}'");
                }
                if val.is_object() || val.is_array() {
                    bail!("import refused: column '{table}.{col}' must be a scalar value");
                }
            }
        }
    }
    Ok(())
}

pub fn export(conn: &Connection, path: &str) -> Result<()> {
    let mut out = serde_json::Map::new();
    out.insert("crewdiary_export".into(), serde_json::json!(1));
    out.insert(
        "exported_at".into(),
        serde_json::json!(db::ts(db::now_local())),
    );
    for (table, allowed) in EXPORT_SCHEMA {
        // Only allowlisted, non-secret columns that exist in this DB
        // (older DBs may predate a column). Never SELECT *.
        let existing: Vec<String> = {
            let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
            let names = stmt.query_map([], |r| r.get::<_, String>(1))?;
            names.collect::<std::result::Result<Vec<_>, _>>()?
        };
        let cols: Vec<&str> = allowed
            .iter()
            .copied()
            .filter(|c| existing.iter().any(|e| e == c) && !is_secret_column(c))
            .collect();
        if cols.is_empty() {
            out.insert(table.to_string(), serde_json::Value::Array(vec![]));
            continue;
        }
        let mut stmt = conn.prepare(&format!("SELECT {} FROM {table}", cols.join(",")))?;
        let cols: Vec<String> = cols.iter().map(|c| c.to_string()).collect();
        let rows = stmt.query_map([], |r| {
            let mut obj = serde_json::Map::new();
            for (i, c) in cols.iter().enumerate() {
                let v = match r.get_ref(i)? {
                    rusqlite::types::ValueRef::Null => serde_json::Value::Null,
                    rusqlite::types::ValueRef::Integer(n) => serde_json::json!(n),
                    rusqlite::types::ValueRef::Real(f) => serde_json::json!(f),
                    rusqlite::types::ValueRef::Text(t) => {
                        serde_json::json!(String::from_utf8_lossy(t).to_string())
                    }
                    rusqlite::types::ValueRef::Blob(b) => serde_json::json!(b),
                };
                obj.insert(c.clone(), v);
            }
            Ok(serde_json::Value::Object(obj))
        })?;
        let rows = rows.collect::<std::result::Result<Vec<_>, _>>()?;
        out.insert(table.to_string(), serde_json::Value::Array(rows));
    }
    // Journal markdown files ride along so one file is a full backup.
    let mut journals = serde_json::Map::new();
    let jdir = db::home_dir().join("journal");
    if let Ok(entries) = std::fs::read_dir(&jdir) {
        for e in entries.flatten() {
            if let Ok(content) = std::fs::read_to_string(e.path()) {
                journals.insert(
                    e.file_name().to_string_lossy().to_string(),
                    serde_json::json!(content),
                );
            }
        }
    }
    out.insert("journal_files".into(), serde_json::Value::Object(journals));
    if let Ok(g) = std::fs::read_to_string(db::home_dir().join("guidance.md")) {
        out.insert("guidance".into(), serde_json::json!(g));
    }
    std::fs::write(
        path,
        serde_json::to_string_pretty(&serde_json::Value::Object(out))?,
    )
    .with_context(|| format!("writing {path}"))?;
    println!("{} exported full backup → {path}", paint("32", "✓"));
    Ok(())
}

pub fn import(conn: &Connection, path: &str) -> Result<()> {
    if !db::is_empty_home(conn)? {
        bail!("import only works into an empty home (protects your ledger). Use a fresh CREWDIARY_HOME.");
    }
    let raw = std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
    let v: serde_json::Value =
        serde_json::from_str(&raw).context("not a valid crewdiary export (JSON)")?;
    if v["crewdiary_export"].as_i64() != Some(1) {
        bail!("not a crewdiary export file");
    }
    // Allowlist gate (H3): reject unknown tables/columns before any
    // write; secret columns are dropped, never imported.
    validate_import(&v)?;
    let tx = conn.unchecked_transaction()?;
    for (table, allowed) in EXPORT_SCHEMA {
        let Some(rows) = v[*table].as_array() else {
            continue;
        };
        for row in rows {
            let obj = row.as_object().expect("validated above");
            // Column identifiers come only from the static allowlist,
            // in allowlist order — never from the file's key order.
            let cols: Vec<&str> = allowed
                .iter()
                .copied()
                .filter(|c| obj.contains_key(*c) && !is_secret_column(c))
                .collect();
            if cols.is_empty() {
                continue;
            }
            let placeholders: Vec<String> = (1..=cols.len()).map(|i| format!("?{i}")).collect();
            let sql = format!(
                "INSERT INTO {table}({}) VALUES ({})",
                cols.join(","),
                placeholders.join(",")
            );
            let values: Vec<rusqlite::types::Value> = cols
                .iter()
                .map(|c| match &obj[*c] {
                    serde_json::Value::Null => rusqlite::types::Value::Null,
                    serde_json::Value::Bool(b) => rusqlite::types::Value::Integer(*b as i64),
                    serde_json::Value::Number(n) => n
                        .as_i64()
                        .map(rusqlite::types::Value::Integer)
                        .unwrap_or_else(|| rusqlite::types::Value::Real(n.as_f64().unwrap_or(0.0))),
                    serde_json::Value::String(s) => rusqlite::types::Value::Text(s.clone()),
                    // validate_import rejects objects/arrays.
                    _ => rusqlite::types::Value::Null,
                })
                .collect();
            tx.execute(&sql, rusqlite::params_from_iter(values))
                .with_context(|| format!("importing {table}"))?;
        }
    }
    tx.commit()?;
    if let Some(files) = v["journal_files"].as_object() {
        for (name, content) in files {
            // Basename only — never let an export write outside journal/.
            let safe = std::path::Path::new(name)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if safe.ends_with(".md") {
                if let Some(text) = content.as_str() {
                    let _ = std::fs::write(db::home_dir().join("journal").join(safe), text);
                }
            }
        }
    }
    if let Some(g) = v["guidance"].as_str() {
        let _ = std::fs::write(db::home_dir().join("guidance.md"), g);
    }
    println!(
        "{} import complete — run `crewdiary brief`",
        paint("32", "✓")
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_allowlist_rejects_unknown_table_and_column() {
        let ok = serde_json::json!({"crewdiary_export":1,
            "agents":[{"id":1,"name":"a","autonomy":"ask","created_at":"now"}]});
        assert!(validate_import(&ok).is_ok());
        // SQL-shaped column name (the H3 injection) is refused.
        let evil_col = serde_json::json!({"crewdiary_export":1,
            "agents":[{"id":1,"name) VALUES (1); DROP TABLE agents; --":"x"}]});
        assert!(validate_import(&evil_col).is_err());
        let evil_table = serde_json::json!({"crewdiary_export":1,
            "users":[{"id":1,"name":"boss","role":"boss"}]});
        assert!(validate_import(&evil_table).is_err());
        let nested = serde_json::json!({"crewdiary_export":1,
            "agents":[{"id":1,"name":{"x":1}}]});
        assert!(validate_import(&nested).is_err());
    }

    #[test]
    fn secret_columns_never_exported_or_imported() {
        for (_, cols) in EXPORT_SCHEMA {
            for c in *cols {
                assert!(!is_secret_column(c), "{c} must not be allowlisted");
            }
        }
        assert!(is_secret_column("token_hash"));
        assert!(!is_secret_column("prev_hash") && !is_secret_column("entry_hash"));
        // Old exports carrying token_hash validate (it is dropped on
        // import), so pre-fix backups still restore minus credentials.
        let old = serde_json::json!({"crewdiary_export":1,
            "agents":[{"id":1,"name":"a","token_hash":"deadbeef"}]});
        assert!(validate_import(&old).is_ok());
    }
}
