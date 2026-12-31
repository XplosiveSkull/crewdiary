use crate::db;
use crate::paint;
use anyhow::{bail, Result};
use chrono::Duration;
use rusqlite::{params, Connection};

/// Seed a realistic story: three agents, yesterday's work, decisions
/// waiting this morning, today's plan, a journal draft for yesterday.
pub fn seed(conn: &Connection, force: bool) -> Result<()> {
    if !db::is_empty_home(conn)? && !force {
        bail!(
            "this Crewdiary home already has data — demo seed refuses to mix with it. \
             Use a fresh CREWDIARY_HOME, or pass --force if you really mean it."
        );
    }
    let now = db::now_local();
    let today = db::today();
    let yesterday = today - Duration::days(1);
    let tomorrow = today + Duration::days(1);
    let at = |days_ago: i64, h: u32, m: u32| -> String {
        let d = today - Duration::days(days_ago);
        format!("{} {:02}:{:02}:00", d.format("%Y-%m-%d"), h, m)
    };

    // Agents
    let agents = [
        ("muse", "ask", Some(2_000_000i64), Some(5.00f64)),
        ("claude-code", "ask", Some(5_000_000), Some(10.00)),
        ("opencode", "watch", Some(1_000_000), Some(2.00)),
    ];
    let mut ids = std::collections::HashMap::new();
    for (name, autonomy, bt, bm) in agents {
        conn.execute(
            "INSERT OR IGNORE INTO agents(name, autonomy, daily_budget_tokens, daily_budget_money, created_at)
             VALUES (?1,?2,?3,?4,?5)",
            params![name, autonomy, bt, bm, at(14, 9, 0)],
        )?;
        ids.insert(name, db::agent_id(conn, name)?);
    }
    let planner = ids["muse"];
    let cc = ids["claude-code"];
    let oc = ids["opencode"];

    let run = |agent: i64,
               project: &str,
               title: &str,
               start: String,
               end: Option<String>,
               status: &str,
               summary: &str,
               tokens: Option<i64>,
               cost: Option<f64>|
     -> Result<i64> {
        conn.execute(
            "INSERT INTO runs(agent_id, project, title, started_at, ended_at, status, summary, tokens, cost)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![agent, project, title, start, end, status, summary, tokens, cost],
        )?;
        Ok(conn.last_insert_rowid())
    };

    // Yesterday: a full day of crew work
    run(
        planner,
        "example-project",
        "Example readiness audit",
        at(1, 8, 5),
        Some(at(1, 8, 40)),
        "done",
        "Example checks completed; two issues fixed",
        Some(182_000),
        Some(0.41),
    )?;
    run(
        cc,
        "example-app",
        "Build core skeleton + data layer",
        at(1, 10, 12),
        Some(at(1, 12, 3)),
        "done",
        "CLI, SQLite ledger, agent logging; 14 tests green",
        Some(940_000),
        Some(2.87),
    )?;
    run(
        oc,
        "crewdiary",
        "Try TUI spike",
        at(1, 13, 20),
        Some(at(1, 14, 5)),
        "failed",
        "Layout fought the brief panes; parked until core is solid",
        Some(310_000),
        Some(0.66),
    )?;
    run(
        planner,
        "example-project",
        "Example design prep",
        at(1, 16, 30),
        Some(at(1, 17, 15)),
        "blocked",
        "Waiting on approval before the next step",
        Some(96_000),
        Some(0.22),
    )?;
    run(
        cc,
        "crewdiary",
        "Decision inbox + morning brief",
        at(1, 18, 2),
        Some(at(1, 19, 44)),
        "done",
        "Inbox ordering, brief sections, JSON output",
        Some(720_000),
        Some(2.10),
    )?;

    // Today: one run in flight
    let running_start = now - Duration::minutes(38);
    run(
        planner,
        "example-project",
        "Example background watch",
        db::ts(running_start),
        None,
        "running",
        "",
        None,
        None,
    )?;

    // Decisions: two made yesterday, two waiting this morning
    let decision = |agent: i64,
                    title: &str,
                    context: &str,
                    options: &[&str],
                    urgency: &str,
                    status: &str,
                    answer: Option<&str>,
                    created: String,
                    decided: Option<String>|
     -> Result<()> {
        let expires = if status == "pending" {
            Some(db::ts(
                db::now_local() + Duration::hours(crate::ledger::expiry_hours(urgency)),
            ))
        } else {
            None
        };
        conn.execute(
            "INSERT INTO decisions(agent_id, title, context, options_json, urgency, status, answer, created_at, decided_at, expires_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                agent,
                title,
                context,
                serde_json::to_string(options)?,
                urgency,
                status,
                answer,
                created,
                decided,
                expires
            ],
        )?;
        Ok(())
    };
    decision(
        planner,
        "Archive old experiments?",
        "Two experiments missed the quality bar; focus beats sprawl.",
        &["archive all", "keep one", "keep research"],
        "high",
        "approved",
        Some("Archive all except the main project"),
        at(1, 12, 5),
        Some(at(1, 12, 6)),
    )?;
    decision(
        cc,
        "Ship core before TUI?",
        "TUI spike failed; core CLI + brief is solid and testable.",
        &["core first", "TUI first"],
        "normal",
        "approved",
        None,
        at(1, 14, 10),
        Some(at(1, 14, 22)),
    )?;
    decision(
        planner,
        "Approve the example landing page copy?",
        "Draft is ready to judge; hero section waits on your verdict.",
        &["approve", "changes first"],
        "high",
        "pending",
        None,
        at(0, 7, 46),
        None,
    )?;
    decision(
        cc,
        "Publish the repo this week?",
        "Core + dashboard working; package name availability not yet checked.",
        &["publish", "wait for TUI", "rename first"],
        "normal",
        "pending",
        None,
        at(0, 8, 15),
        None,
    )?;

    conn.execute(
        "UPDATE decisions SET decided_by='boss' WHERE status='approved'",
        [],
    )?;

    // Notes for yesterday's journal
    for (agent, text, when) in [
        (
            planner,
            "Example note: queue checked so the next run can start immediately.",
            at(1, 8, 41),
        ),
        (
            cc,
            "Append-only ledger enforced: no UPDATE/DELETE path on events.",
            at(1, 12, 4),
        ),
    ] {
        conn.execute(
            "INSERT INTO events(ts, kind, agent_id, project, payload_json) VALUES (?1,'note',?2,NULL,?3)",
            params![when, agent, serde_json::json!({"text": text}).to_string()],
        )?;
    }

    // Today's + tomorrow's plan
    let plan = |kind: &str,
                title: &str,
                date: chrono::NaiveDate,
                time: &str,
                agent: Option<i64>|
     -> Result<()> {
        conn.execute(
            "INSERT INTO schedule_items(kind, title, date, time, agent_id, created_at)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                kind,
                title,
                date.format("%Y-%m-%d").to_string(),
                time,
                agent,
                db::ts(now)
            ],
        )?;
        Ok(())
    };
    plan(
        "human",
        "Morning brief + clear decision inbox",
        today,
        "08:30",
        None,
    )?;
    plan(
        "agent_job",
        "Example status check",
        today,
        "13:46",
        Some(planner),
    )?;
    plan(
        "agent_job",
        "Journal + weekly review pass",
        today,
        "15:00",
        Some(cc),
    )?;
    plan("human", "Review example draft", today, "19:00", None)?;
    plan(
        "agent_job",
        "Overnight repo health scan",
        tomorrow,
        "06:00",
        Some(oc),
    )?;

    // Board lens starts alive: one doing, one done, rest to do.
    conn.execute(
        "UPDATE schedule_items SET status='doing' WHERE title LIKE 'Example status%'",
        [],
    )?;
    conn.execute(
        "UPDATE schedule_items SET status='done', done=1 WHERE title LIKE 'Morning brief%'",
        [],
    )?;

    // Earlier this week: history so review/report feel alive
    for (agent, title, ago, status, tokens, cost) in [
        (
            planner,
            "Example documentation update",
            3,
            "done",
            210_000,
            0.52,
        ),
        (cc, "Ledger schema + triggers", 3, "done", 640_000, 1.94),
        (
            oc,
            "Example pipeline experiment",
            2,
            "failed",
            180_000,
            0.38,
        ),
        (planner, "Example copy draft", 2, "done", 96_000, 0.21),
        (cc, "HTML dashboard polish", 4, "done", 420_000, 1.27),
    ] {
        run(
            agent,
            "crewdiary",
            title,
            at(ago, 10, 0),
            Some(at(ago, 11, 30)),
            status,
            "",
            Some(tokens),
            Some(cost),
        )?;
    }
    // Recurring jobs
    for (agent, title, cadence, time, cap, last) in [
        (
            planner,
            "Example status check",
            "daily",
            "13:46",
            Some(50_000),
            Some(at(1, 0, 0)[..10].to_string()),
        ),
        (
            cc,
            "Repo health scan",
            "weekdays",
            "06:00",
            Some(200_000),
            None,
        ),
        (
            planner,
            "Weekly review draft",
            "weekly",
            "18:00",
            Some(100_000),
            None,
        ),
    ] {
        conn.execute(
            "INSERT INTO jobs(agent_id,title,cadence,time,budget_tokens,last_done_date,created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![agent, title, cadence, time, cap, last, db::ts(now)],
        )?;
    }

    // Guidance starter
    let guidance = db::home_dir().join("guidance.md");
    if !guidance.exists() {
        std::fs::write(
            &guidance,
            "# Standing guidance\n\n\
             Rules every agent must follow. Edit freely — agents read this at session start.\n\n\
             - Ask before spending money or deleting anything.\n\
             - Log every run; request a decision instead of guessing.\n\
             - One main project at a time. Quality bar stays high.\n\
             - Nothing ships publicly without the boss verdict.\n",
        )?;
    }

    // Yesterday's journal draft, written by the crew
    crate::journal::draft(conn, Some(&yesterday.format("%Y-%m-%d").to_string()))?;

    db::log_event(
        conn,
        "demo_seeded",
        None,
        None,
        serde_json::json!({"note": "demo story seeded"}),
    )?;
    println!(
        "{} demo crew seeded: 3 agents, yesterday's work, 2 decisions waiting, today's plan, journal draft.",
        paint("32", "✓")
    );
    println!("  Start your morning:  crewdiary brief");
    println!("  Then try:            crewdiary inbox   (Decision Memory inside)");
    println!(
        "                       crewdiary review  ·  crewdiary report  ·  crewdiary job list --due"
    );
    println!("                       crewdiary brief --html brief.html   (shareable dashboard)");
    Ok(())
}
