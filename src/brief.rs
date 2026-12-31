use crate::db;
use crate::paint;
use anyhow::Result;
use chrono::{Duration, NaiveDateTime};
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct DecisionItem {
    pub id: i64,
    pub agent: String,
    pub title: String,
    pub context: String,
    pub options: Vec<String>,
    pub urgency: String,
    pub status: String,
    pub answer: Option<String>,
    pub created_at: String,
    pub waiting: String,
    pub expires_at: Option<String>,
    /// PROVEN | UNPROVEN | None (no frozen criteria)
    pub proof_status: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct PlanItem {
    pub id: i64,
    pub title: String,
    pub time: Option<String>,
    pub who: String,
    pub done: bool,
}

#[derive(Serialize, Clone)]
pub struct RunItem {
    pub id: i64,
    pub agent: String,
    pub project: Option<String>,
    pub title: String,
    pub started_at: String,
    pub elapsed: String,
    pub stale: bool,
}

#[derive(Serialize, Clone)]
pub struct BudgetItem {
    pub agent: String,
    pub autonomy: String,
    pub used_tokens: i64,
    pub cap_tokens: Option<i64>,
    pub used_money: f64,
    pub cap_money: Option<f64>,
    pub warn: bool,
}

#[derive(Serialize, Clone)]
pub struct Yesterday {
    pub runs_done: i64,
    pub runs_failed: i64,
    pub runs_blocked: i64,
    pub tokens: i64,
    pub cost: f64,
    pub decisions_made: i64,
    pub journal_status: String,
}

#[derive(Serialize, Clone)]
pub struct DayCell {
    pub label: String,
    pub day: String,
    pub events: i64,
    pub is_today: bool,
}

#[derive(Serialize, Clone)]
pub struct CrewBar {
    pub agent: String,
    pub runs: i64,
    pub success_pct: i64,
}

/// Boss view: one agent's brief — did / doing / blocked / waiting / tasks.
#[derive(Serialize, Clone)]
pub struct BossRow {
    pub agent: String,
    pub autonomy: String,
    pub did_today: i64,
    pub last_summary: Option<String>,
    pub doing: Option<String>,
    pub blocked: i64,
    pub waiting_on_you: i64,
    pub open_tasks: i64,
    pub next_task: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct Brief {
    pub date: String,
    pub greeting: String,
    pub waiting: Vec<DecisionItem>,
    pub today: Vec<PlanItem>,
    pub running: Vec<RunItem>,
    pub yesterday: Yesterday,
    pub budgets: Vec<BudgetItem>,
    /// "It keeps score": 0-100 day score (decisions cleared, plan done, runs done).
    pub score: i64,
    /// Consecutive days (ending today/yesterday) with ledger activity.
    pub streak_days: i64,
    /// This week at a glance, Mon..Sun.
    pub week: Vec<DayCell>,
    /// Last 84 days of ledger activity, bucketed 0..=4 (year-in-pixels style).
    pub heatmap: Vec<i64>,
    /// Per-agent success bars (report-card glance).
    pub crew: Vec<CrewBar>,
    /// Rotating identity line under the greeting (PROJECT YOU lesson).
    pub affirmation: String,
    /// Life-in-numbers totals.
    pub total_runs: i64,
    pub total_decisions: i64,
    pub journal_days: i64,
    /// Garden blooms: one flower per decision ever made (capped in render).
    pub blooms: i64,
    /// Pinboard: latest notes / brain dumps as sticky notes.
    pub pins: Vec<String>,
    /// Boss view: every agent's brief in one place.
    pub boss: Vec<BossRow>,
    /// Your upcoming schedule items (next 2 hours, or the next one today).
    pub reminders: Vec<PlanItem>,
}

fn waiting_str(created: &str) -> String {
    if let Ok(dt) = NaiveDateTime::parse_from_str(created, "%Y-%m-%d %H:%M:%S") {
        let mins = (db::now_local().naive_local() - dt).num_minutes();
        if mins < 60 {
            return format!("{}m", mins.max(0));
        }
        if mins < 60 * 24 {
            return format!("{}h", mins / 60);
        }
        return format!("{}d", mins / (60 * 24));
    }
    "?".to_string()
}

pub fn pending_decisions(conn: &Connection) -> Result<Vec<DecisionItem>> {
    let mut stmt = conn.prepare(
        "SELECT d.id, a.name, d.title, d.context, d.options_json, d.urgency, d.status, d.answer, d.created_at, d.expires_at
         FROM decisions d JOIN agents a ON a.id=d.agent_id
         WHERE d.status='pending'
         ORDER BY CASE d.urgency WHEN 'high' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END, d.created_at ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(DecisionItem {
            id: r.get(0)?,
            agent: r.get(1)?,
            title: r.get(2)?,
            context: r.get(3)?,
            options: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
            urgency: r.get(5)?,
            status: r.get(6)?,
            answer: r.get(7)?,
            created_at: r.get(8)?,
            waiting: String::new(),
            expires_at: r.get(9)?,
            proof_status: None,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        let mut d = row?;
        d.waiting = waiting_str(&d.created_at);
        let verdicts = crate::proof::check(conn, d.id, 3600).unwrap_or_default();
        if !verdicts.is_empty() {
            d.proof_status = Some(if crate::proof::proven(conn, d.id, 3600).unwrap_or(false) {
                "PROVEN".to_string()
            } else {
                "UNPROVEN".to_string()
            });
        }
        out.push(d);
    }
    Ok(out)
}

pub fn build(conn: &Connection) -> Result<Brief> {
    let today = db::today();
    let yesterday = today - Duration::days(1);
    let today_s = today.format("%Y-%m-%d").to_string();
    let y_s = yesterday.format("%Y-%m-%d").to_string();

    let waiting = pending_decisions(conn)?;

    let mut stmt = conn.prepare(
        "SELECT s.id, s.title, s.time, s.kind, s.agent_id, s.done
         FROM schedule_items s WHERE s.date=?1
         ORDER BY COALESCE(s.time,'99:99'), s.id",
    )?;
    let today_items: Vec<PlanItem> = stmt
        .query_map(params![today_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(id, title, time, kind, aid, done)| PlanItem {
            id,
            title,
            time,
            who: match (kind.as_str(), aid) {
                ("agent_job", Some(a)) => db::agent_name(conn, a),
                _ => "you".to_string(),
            },
            done: done == 1,
        })
        .collect();

    let mut stmt = conn.prepare(
        "SELECT r.id, a.name, r.project, r.title, r.started_at
         FROM runs r JOIN agents a ON a.id=r.agent_id
         WHERE r.status='running' ORDER BY r.started_at ASC",
    )?;
    let running = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(id, agent, project, title, started_at)| {
            let mins = NaiveDateTime::parse_from_str(&started_at, "%Y-%m-%d %H:%M:%S")
                .map(|dt| (db::now_local().naive_local() - dt).num_minutes())
                .unwrap_or(0);
            RunItem {
                id,
                agent,
                project,
                title,
                elapsed: if mins < 60 {
                    format!("{}m", mins.max(0))
                } else {
                    format!("{}h{:02}m", mins / 60, mins % 60)
                },
                stale: mins > 240,
                started_at,
            }
        })
        .collect();

    let count_status = |status: &str| -> Result<i64> {
        Ok(conn.query_row(
            "SELECT COUNT(*) FROM runs WHERE status=?1 AND substr(COALESCE(ended_at,started_at),1,10)=?2",
            params![status, y_s],
            |r| r.get(0),
        )?)
    };
    let (y_tokens, y_cost): (Option<i64>, Option<f64>) = conn.query_row(
        "SELECT SUM(tokens), SUM(cost) FROM runs WHERE substr(COALESCE(ended_at,started_at),1,10)=?1",
        params![y_s],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let decisions_made: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE decided_at IS NOT NULL AND substr(decided_at,1,10)=?1",
        params![y_s],
        |r| r.get(0),
    )?;
    let journal_status: String = conn
        .query_row(
            "SELECT status FROM journal WHERE date=?1",
            params![y_s],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "none".to_string());

    let mut stmt = conn.prepare(
        "SELECT id, name, autonomy, daily_budget_tokens, daily_budget_money FROM agents ORDER BY name",
    )?;
    let agents = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, Option<f64>>(4)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut budgets = Vec::new();
    for (id, name, autonomy, cap_t, cap_m) in agents {
        let (used_t, used_m) = db::spend_on(conn, id, today)?;
        let warn = cap_t
            .map(|c| c > 0 && used_t as f64 > 0.8 * c as f64)
            .unwrap_or(false)
            || cap_m.map(|c| c > 0.0 && used_m > 0.8 * c).unwrap_or(false);
        budgets.push(BudgetItem {
            agent: name,
            autonomy,
            used_tokens: used_t,
            cap_tokens: cap_t,
            used_money: used_m,
            cap_money: cap_m,
            warn,
        });
    }

    let hour = db::now_local()
        .format("%H")
        .to_string()
        .parse::<u32>()
        .unwrap_or(9);
    let greeting = match hour {
        0..=4 => "Still up?",
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        17..=21 => "Good evening",
        _ => "Winding down?",
    }
    .to_string();

    // --- Score, streak, week, heatmap, crew bars (reference lessons 2026-12-25) ---
    let decided_today: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE decided_at IS NOT NULL AND substr(decided_at,1,10)=?1",
        params![today_s], |r| r.get(0))?;
    let plan_total = today_items.len() as i64;
    let plan_done = today_items.iter().filter(|p| p.done).count() as i64;
    let runs_done_today: i64 = conn.query_row(
        "SELECT COUNT(*) FROM runs WHERE status='done' AND substr(COALESCE(ended_at,started_at),1,10)=?1",
        params![today_s], |r| r.get(0))?;
    let runs_bad_today: i64 = conn.query_row(
        "SELECT COUNT(*) FROM runs WHERE status IN ('failed','blocked') AND substr(COALESCE(ended_at,started_at),1,10)=?1",
        params![today_s], |r| r.get(0))?;
    let ratio = |a: i64, b: i64| if b > 0 { a as f64 / b as f64 } else { 1.0 };
    let score = (100.0
        * (0.45 * ratio(decided_today, decided_today + waiting.len() as i64)
            + 0.30 * ratio(plan_done, plan_total)
            + 0.25 * ratio(runs_done_today, runs_done_today + runs_bad_today)))
    .round() as i64;

    let mut streak_days = 0i64;
    for back in 0..365 {
        let d = today - Duration::days(back);
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM events WHERE substr(ts,1,10)=?1",
            params![d.format("%Y-%m-%d").to_string()],
            |r| r.get(0),
        )?;
        if n > 0 {
            streak_days += 1;
        } else if back == 0 {
            continue;
        }
        // today may simply not have started
        else {
            break;
        }
    }

    use chrono::Datelike;
    let monday = today - Duration::days(today.weekday().num_days_from_monday() as i64);
    let mut week = Vec::new();
    for i in 0..7 {
        let d = monday + Duration::days(i);
        let events: i64 = conn.query_row(
            "SELECT COUNT(*) FROM events WHERE substr(ts,1,10)=?1",
            params![d.format("%Y-%m-%d").to_string()],
            |r| r.get(0),
        )?;
        week.push(DayCell {
            label: d.format("%a").to_string(),
            day: d.format("%d").to_string(),
            events,
            is_today: d == today,
        });
    }

    let mut heatmap = Vec::new();
    for back in (0..84).rev() {
        let d = today - Duration::days(back);
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM events WHERE substr(ts,1,10)=?1",
            params![d.format("%Y-%m-%d").to_string()],
            |r| r.get(0),
        )?;
        heatmap.push(match n {
            0 => 0,
            1..=2 => 1,
            3..=5 => 2,
            6..=10 => 3,
            _ => 4,
        });
    }

    let mut stmt = conn.prepare(
        "SELECT a.name, COUNT(r.id), SUM(CASE WHEN r.status='done' THEN 1 ELSE 0 END)
         FROM agents a LEFT JOIN runs r ON r.agent_id=a.id AND r.status IN ('done','failed','blocked')
         GROUP BY a.id ORDER BY a.name")?;
    let crew = stmt
        .query_map([], |r| {
            let runs: i64 = r.get(1)?;
            let done: i64 = r.get::<_, Option<i64>>(2)?.unwrap_or(0);
            Ok(CrewBar {
                agent: r.get(0)?,
                runs,
                success_pct: if runs > 0 {
                    (100.0 * done as f64 / runs as f64).round() as i64
                } else {
                    0
                },
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    const AFFIRMATIONS: [&str; 7] = [
        "You are the foreman of this crew — they work, you decide.",
        "Calm is a system, not a mood. Yours is running.",
        "Every decision you make teaches your crew how you think.",
        "Small clear days compound into a year you are proud of.",
        "Your agents remember everything, so your head can rest.",
        "One screen, one crew, one clear next step.",
        "The diary writes itself. You just steer.",
    ];
    let affirmation = AFFIRMATIONS[(today.ordinal() as usize) % AFFIRMATIONS.len()].to_string();
    let total_runs: i64 = conn.query_row("SELECT COUNT(*) FROM runs", [], |r| r.get(0))?;
    let total_decisions: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE status != 'pending'",
        [],
        |r| r.get(0),
    )?;
    let journal_days: i64 = conn.query_row("SELECT COUNT(*) FROM journal", [], |r| r.get(0))?;
    let mut stmt = conn.prepare(
        "SELECT payload_json FROM events WHERE kind IN ('note','brain_dump')
         ORDER BY id DESC LIMIT 6",
    )?;
    let pins: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .flatten()
        .filter_map(|p| {
            let v: serde_json::Value = serde_json::from_str(&p).ok()?;
            v.get("text")
                .or_else(|| v.get("title"))?
                .as_str()
                .map(|t| t.to_string())
        })
        .collect();

    // --- Boss view + reminders (whole-company ledger) ---
    let mut boss = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT id, name, autonomy FROM agents ORDER BY name")?;
        let agents = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (aid, name, autonomy) in agents {
            let did_today: i64 = conn.query_row(
                "SELECT COUNT(*) FROM runs WHERE agent_id=?1 AND status='done' AND substr(COALESCE(ended_at,started_at),1,10)=?2",
                params![aid, today_s], |r| r.get(0))?;
            let last_summary: Option<String> = conn
                .query_row(
                    "SELECT COALESCE(NULLIF(summary,''), title) FROM runs WHERE agent_id=?1 AND status='done' ORDER BY COALESCE(ended_at,started_at) DESC LIMIT 1",
                    params![aid], |r| r.get(0))
                .ok();
            let doing: Option<String> = conn
                .query_row(
                    "SELECT title FROM runs WHERE agent_id=?1 AND status='running' ORDER BY started_at DESC LIMIT 1",
                    params![aid], |r| r.get(0))
                .ok();
            let blocked: i64 = conn.query_row(
                "SELECT COUNT(*) FROM runs WHERE agent_id=?1 AND status='blocked' AND substr(COALESCE(ended_at,started_at),1,10)=?2",
                params![aid, today_s], |r| r.get(0))?;
            let waiting_on_you: i64 = conn.query_row(
                "SELECT COUNT(*) FROM decisions WHERE agent_id=?1 AND status='pending'",
                params![aid],
                |r| r.get(0),
            )?;
            let open_tasks: i64 = conn.query_row(
                "SELECT COUNT(*) FROM schedule_items WHERE agent_id=?1 AND done=0 AND status!='cancelled'",
                params![aid], |r| r.get(0))?;
            let next_task: Option<String> = conn
                .query_row(
                    "SELECT title FROM schedule_items WHERE agent_id=?1 AND done=0 AND status!='cancelled'
                     ORDER BY CASE priority WHEN 'high' THEN 0 WHEN 'normal' THEN 1 ELSE 2 END, date, COALESCE(time,'99:99') LIMIT 1",
                    params![aid], |r| r.get(0))
                .ok();
            boss.push(BossRow {
                agent: name,
                autonomy,
                did_today,
                last_summary,
                doing,
                blocked,
                waiting_on_you,
                open_tasks,
                next_task,
            });
        }
    }
    let now_hm = db::now_local().format("%H:%M").to_string();
    let soon_hm = (db::now_local() + Duration::hours(2))
        .format("%H:%M")
        .to_string();
    let mut reminders: Vec<PlanItem> = today_items
        .iter()
        .filter(|p| {
            !p.done
                && p.who == "you"
                && p.time
                    .as_ref()
                    .map(|t| t.as_str() >= now_hm.as_str() && t.as_str() <= soon_hm.as_str())
                    .unwrap_or(false)
        })
        .cloned()
        .collect();
    if reminders.is_empty() {
        if let Some(next) = today_items.iter().find(|p| {
            !p.done
                && p.who == "you"
                && p.time
                    .as_ref()
                    .map(|t| t.as_str() >= now_hm.as_str())
                    .unwrap_or(false)
        }) {
            reminders.push(next.clone());
        }
    }

    Ok(Brief {
        boss,
        reminders,
        affirmation,
        total_runs,
        total_decisions,
        journal_days,
        blooms: total_decisions,
        pins,
        score,
        streak_days,
        week,
        heatmap,
        crew,
        date: today.format("%A, %d %B %Y").to_string(),
        greeting,
        waiting,
        today: today_items,
        running,
        yesterday: Yesterday {
            runs_done: count_status("done")?,
            runs_failed: count_status("failed")?,
            runs_blocked: count_status("blocked")?,
            tokens: y_tokens.unwrap_or(0),
            cost: y_cost.unwrap_or(0.0),
            decisions_made,
            journal_status,
        },
        budgets,
    })
}

/// Thousands separators, matching the dashboard's number formatting.
pub fn num(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

fn urgency_tag(u: &str) -> String {
    match u {
        "high" => paint("31;1", "HIGH  "),
        "low" => paint("2", "low   "),
        _ => paint("33", "normal"),
    }
}

pub fn render_terminal(b: &Brief) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "\n{}  {}\n",
        paint("1", &format!("◉ {} — Morning Brief", b.greeting)),
        paint("2", &b.date)
    ));
    s.push_str(&paint(
        "2",
        "────────────────────────────────────────────────────────────\n",
    ));
    s.push_str(&format!(
        "   {} day score {}%  ·  🔥 {} day streak  ·  clear your head: crewdiary dump \"...\"\n",
        paint("1", "◉"),
        b.score,
        b.streak_days
    ));

    s.push_str(&format!(
        "\n{}\n",
        paint("1", &format!("◆ WAITING ON YOU ({})", b.waiting.len()))
    ));
    if b.waiting.is_empty() {
        s.push_str("   Nothing. Your crew is unblocked. ✓\n");
    } else {
        for d in b.waiting.iter().take(5) {
            s.push_str(&format!(
                "   #{:<3} [{}] {} — {} (waiting {})\n",
                d.id,
                urgency_tag(&d.urgency),
                paint("1", &db::clean(&d.title)),
                db::clean(&d.agent),
                d.waiting
            ));
            if !d.context.is_empty() {
                s.push_str(&format!("       {}\n", db::clean(&d.context)));
            }
            if !d.options.is_empty() {
                s.push_str(&format!(
                    "       options: {}\n",
                    db::clean(&d.options.join(" | "))
                ));
            }
            if let Some(ps) = &d.proof_status {
                s.push_str(&format!(
                    "       proof: {} (crewdiary proof check --decision {})\n",
                    ps, d.id
                ));
            }
            if let Some(cd) = crate::ledger::expiry_countdown(d.expires_at.as_deref()) {
                s.push_str(&format!(
                    "       ⏳ {cd} — silence blocks, never approves\n"
                ));
            }
        }
        if b.waiting.len() > 5 {
            s.push_str(&format!(
                "   …and {} more:  crewdiary inbox\n",
                b.waiting.len() - 5
            ));
        }
        s.push_str(&paint(
            "2",
            "   Answer:  crewdiary decide <id> approve | reject | answer \"...\"\n",
        ));
    }

    if !b.reminders.is_empty() {
        s.push_str(&format!("\n{}\n", paint("1", "◆ ⏰ COMING UP FOR YOU")));
        for r in &b.reminders {
            s.push_str(&format!(
                "   {}  {}\n",
                r.time.as_deref().unwrap_or("--:--"),
                db::clean_line(&r.title)
            ));
        }
    }
    if !b.boss.is_empty() {
        s.push_str(&format!(
            "\n{}\n",
            paint("1", "◆ BOSS VIEW — your whole crew, one place")
        ));
        for row in &b.boss {
            let state = if let Some(doing) = &row.doing {
                format!("▶ {}", db::clean_line(doing))
            } else if row.blocked > 0 {
                format!("⛔ {} blocked", row.blocked)
            } else if row.waiting_on_you > 0 {
                format!("⏳ {} waiting on you", row.waiting_on_you)
            } else {
                "idle".to_string()
            };
            s.push_str(&format!(
                "   {:<16} {:<38} did {} today · {} open task(s){}\n",
                db::clean(&row.agent),
                state,
                row.did_today,
                row.open_tasks,
                row.next_task
                    .as_ref()
                    .map(|t| format!(" · next: {}", db::clean_line(t)))
                    .unwrap_or_default()
            ));
            if let Some(sum) = &row.last_summary {
                s.push_str(&format!("   {:<16} └ {}\n", "", db::clean_line(sum)));
            }
        }
        s.push_str("   Assign:  crewdiary assign <agent> \"task\" --priority high\n");
    }
    s.push_str(&format!("\n{}\n", paint("1", "◆ TODAY")));
    if b.today.is_empty() {
        s.push_str("   Nothing planned. Add:  crewdiary plan add --title \"...\" --at 09:00\n");
    } else {
        for p in &b.today {
            s.push_str(&format!(
                "   {} {:<6} {} {}\n",
                if p.done {
                    paint("32", "✓")
                } else {
                    "○".to_string()
                },
                p.time.clone().unwrap_or_else(|| "--:--".into()),
                db::clean(&p.title),
                paint("2", &format!("[{}]", p.who))
            ));
        }
    }

    s.push_str(&format!(
        "\n{}\n",
        paint("1", &format!("◆ RUNNING NOW ({})", b.running.len()))
    ));
    if b.running.is_empty() {
        s.push_str("   No agents running.\n");
    } else {
        for r in &b.running {
            s.push_str(&format!(
                "   #{:<3} {} — {} ({}){}\n",
                r.id,
                db::clean(&r.agent),
                db::clean(&r.title),
                r.elapsed,
                if r.stale {
                    paint("31", "  ⚠ stale >4h")
                } else {
                    String::new()
                }
            ));
        }
    }

    let y = &b.yesterday;
    s.push_str(&format!("\n{}\n", paint("1", "◆ YESTERDAY")));
    s.push_str(&format!(
        "   {} done · {} failed · {} blocked · {} tokens · ${:.2} · {} decisions made\n",
        y.runs_done,
        y.runs_failed,
        y.runs_blocked,
        num(y.tokens),
        y.cost,
        y.decisions_made
    ));
    s.push_str(&format!(
        "   Journal: {}{}\n",
        y.journal_status,
        match y.journal_status.as_str() {
            "none" => "  →  crewdiary journal draft",
            "draft" => "  →  crewdiary journal show, then approve",
            _ => " ✓",
        }
    ));

    if b.budgets.is_empty() && b.waiting.is_empty() && b.today.is_empty() {
        s.push_str(&format!(
            "\n{}\n",
            paint("1", "◆ First time? Your crew diary starts in 30 seconds:")
        ));
        s.push_str("   1. See it alive:      crewdiary demo seed   (in a fresh CREWDIARY_HOME)\n");
        s.push_str("   2. Add your agent:    crewdiary agent add claude-code\n");
        s.push_str("   3. Write your rules:  crewdiary guidance edit\n");
        s.push_str("   4. Plan today:        crewdiary plan add --title \"...\" --at 09:00\n");
    }
    let warns: Vec<&BudgetItem> = b.budgets.iter().filter(|x| x.warn).collect();
    if !warns.is_empty() {
        s.push_str(&format!("\n{}\n", paint("1", "◆ BUDGET WARNINGS")));
        for w in warns {
            s.push_str(&format!(
                "   {} {} over 80% of daily budget ({} tokens, ${:.2} today)\n",
                paint("33", "⚠"),
                db::clean(&w.agent),
                num(w.used_tokens),
                w.used_money
            ));
        }
    }
    s.push('\n');
    s
}

/// Decision Memory: past decided decisions sharing keywords with a title.
pub fn similar_past(conn: &Connection, title: &str) -> Vec<(String, String, Option<String>)> {
    let words: Vec<String> = title
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 3)
        .map(|w| w.to_string())
        .collect();
    if words.is_empty() {
        return Vec::new();
    }
    let Ok(mut stmt) = conn.prepare(
        "SELECT title, status, answer FROM decisions WHERE status != 'pending'
         ORDER BY decided_at DESC LIMIT 200",
    ) else {
        return Vec::new();
    };
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    });
    let Ok(rows) = rows else { return Vec::new() };
    type Past = (String, String, Option<String>);
    let mut scored: Vec<(usize, Past)> = rows
        .flatten()
        .filter_map(|row| {
            let t = row.0.to_lowercase();
            let score = words.iter().filter(|w| t.contains(w.as_str())).count();
            (score >= 2).then_some((score, row))
        })
        .collect();
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    scored.into_iter().take(2).map(|(_, r)| r).collect()
}

pub fn inbox(conn: &Connection, history: bool, search: Option<&str>, json: bool) -> Result<()> {
    let items: Vec<DecisionItem> = if history {
        let mut stmt = conn.prepare(
            "SELECT d.id, a.name, d.title, d.context, d.options_json, d.urgency, d.status, d.answer, d.created_at, d.expires_at
             FROM decisions d JOIN agents a ON a.id=d.agent_id
             WHERE d.status != 'pending'
             ORDER BY d.decided_at DESC LIMIT 50",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(DecisionItem {
                id: r.get(0)?,
                agent: r.get(1)?,
                title: r.get(2)?,
                context: r.get(3)?,
                options: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
                urgency: r.get(5)?,
                status: r.get(6)?,
                answer: r.get(7)?,
                created_at: r.get(8)?,
                waiting: String::new(),
                expires_at: r.get(9)?,
                proof_status: None,
            })
        })?;
        rows.collect::<std::result::Result<Vec<_>, _>>()?
    } else {
        pending_decisions(conn)?
    };

    let items: Vec<DecisionItem> = match search {
        Some(q) => {
            let q = q.to_lowercase();
            items
                .into_iter()
                .filter(|d| {
                    d.title.to_lowercase().contains(&q) || d.context.to_lowercase().contains(&q)
                })
                .collect()
        }
        None => items,
    };

    if json {
        println!("{}", serde_json::to_string_pretty(&items)?);
        return Ok(());
    }
    if items.is_empty() {
        if history {
            println!("No decided history yet.");
        } else {
            println!("Inbox zero. Your crew is unblocked. ✓");
        }
        return Ok(());
    }
    for d in &items {
        if history {
            println!(
                "  #{} [{}] {} — {} → {}{}",
                d.id,
                d.status,
                paint("1", &db::clean(&d.title)),
                d.agent,
                d.status,
                d.answer
                    .as_ref()
                    .map(|a| format!(": {a}"))
                    .unwrap_or_default()
            );
        } else {
            println!(
                "  #{} [{}] {} — {} (waiting {})",
                d.id,
                urgency_tag(&d.urgency),
                paint("1", &db::clean(&d.title)),
                db::clean(&d.agent),
                d.waiting
            );
            if !d.context.is_empty() {
                println!("      {}", db::clean(&d.context));
            }
            if !d.options.is_empty() {
                println!("      options: {}", db::clean(&d.options.join(" | ")));
            }
            if let Some(ps) = &d.proof_status {
                println!(
                    "      proof: {} (crewdiary proof check --decision {})",
                    ps, d.id
                );
            }
            if let Some(cd) = crate::ledger::expiry_countdown(d.expires_at.as_deref()) {
                println!("      ⏳ {cd} — silence blocks, never approves");
            }
            for (t, status, answer) in similar_past(conn, &d.title) {
                println!(
                    "      {} last time: \"{}\" → {}{}",
                    paint("2", "🧠"),
                    db::clean(&t),
                    status,
                    answer
                        .map(|a| format!(": {}", db::clean(&a)))
                        .unwrap_or_default()
                );
            }
        }
    }
    if !history {
        println!(
            "{}",
            paint(
                "2",
                "Answer:  crewdiary decide <id> approve | reject | answer \"...\""
            )
        );
    }
    Ok(())
}
