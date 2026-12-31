//! Minimal MCP stdio server (JSON-RPC, newline-delimited).
//! Agent-safe surface ONLY: log run start/end, request decision, add
//! note, budget check, read guidance, read today's plan. There is no
//! approve / autonomy / budget / guidance-edit tool — by design, and
//! covered by tests. The server is bound to one agent identity; if that
//! agent was connected with a token, CREWDIARY_AGENT_TOKEN must match.

use crate::db;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

pub fn tools() -> Value {
    json!([
        {"name":"log_run_start","description":"Log the start of a work run. Returns run_id.",
         "inputSchema":{"type":"object","properties":{
            "title":{"type":"string"},"project":{"type":"string"}},"required":["title"]}},
        {"name":"log_run_end","description":"Log the end of a run you started.",
         "inputSchema":{"type":"object","properties":{
            "run_id":{"type":"integer"},"status":{"type":"string","enum":["done","failed","blocked"]},
            "summary":{"type":"string"},"tokens":{"type":"integer"},"cost":{"type":"number"}},
            "required":["run_id"]}},
        {"name":"request_decision","description":"Ask your human a question instead of guessing. It lands in their Decision Inbox.",
         "inputSchema":{"type":"object","properties":{
            "title":{"type":"string"},"context":{"type":"string"},
            "options":{"type":"array","items":{"type":"string"}},
            "urgency":{"type":"string","enum":["low","normal","high"]}},
            "required":["title"]}},
        {"name":"add_note","description":"Add a note to today's journal.",
         "inputSchema":{"type":"object","properties":{
            "text":{"type":"string"},"project":{"type":"string"}},"required":["text"]}},
        {"name":"add_my_task","description":"Add a task to YOUR OWN task list for today (you maintain it; your human reads it in the brief).",
         "inputSchema":{"type":"object","properties":{
            "title":{"type":"string"},"time":{"type":"string"},"date":{"type":"string"}},"required":["title"]}},
        {"name":"complete_my_task","description":"Mark one of your own tasks done.",
         "inputSchema":{"type":"object","properties":{"task_id":{"type":"integer"}},"required":["task_id"]}},
        {"name":"list_my_tasks","description":"List your own open tasks.",
         "inputSchema":{"type":"object","properties":{}}},
        {"name":"budget_check","description":"Check your remaining daily budget before expensive work.",
         "inputSchema":{"type":"object","properties":{}}},
        {"name":"read_guidance","description":"Read your human's standing rules.",
         "inputSchema":{"type":"object","properties":{}}},
        {"name":"read_today_plan","description":"Read today's plan (yours and your human's).",
         "inputSchema":{"type":"object","properties":{}}}
    ])
}

fn str_arg(v: &Value, key: &str) -> Result<String> {
    v[key]
        .as_str()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .with_context(|| format!("{key} is required"))
}

/// Shared agent-safe verb application (MCP tools + loopback webhook).
/// `v` shape: {"kind":"note"|"run_start"|"run_end"|"decision", ...}
/// for webhook; MCP maps tool names onto the same kinds.
pub fn apply_verb(conn: &Connection, aid: i64, agent: &str, v: &Value) -> Result<String> {
    let kind = v["kind"].as_str().unwrap_or("");
    match kind {
        "run_start" => {
            let title = str_arg(v, "title")?;
            conn.execute(
                "INSERT INTO runs(agent_id, project, title, started_at) VALUES (?1,?2,?3,?4)",
                params![aid, v["project"].as_str(), title, db::ts(db::now_local())],
            )?;
            let id = conn.last_insert_rowid();
            db::log_event(
                conn,
                "run_started",
                Some(aid),
                v["project"].as_str(),
                json!({"run_id": id, "title": title, "via": "agent-api"}),
            )?;
            Ok(format!("run_id={id}"))
        }
        "run_end" => {
            let run = v["run_id"]
                .as_i64()
                .ok_or_else(|| anyhow::anyhow!("run_id is required"))?;
            let status = v["status"].as_str().unwrap_or("done");
            if !["done", "failed", "blocked"].contains(&status) {
                bail!("status must be done, failed, or blocked");
            }
            let tokens = v["tokens"].as_i64();
            let cost = v["cost"].as_f64();
            if tokens.map(|t| t < 0).unwrap_or(false)
                || cost.map(|c| !c.is_finite() || c < 0.0).unwrap_or(false)
            {
                bail!("tokens/cost must be non-negative");
            }
            // An agent may only end its OWN runs.
            let n = conn.execute(
                "UPDATE runs SET ended_at=?1, status=?2, summary=?3, tokens=?4, cost=?5
                 WHERE id=?6 AND agent_id=?7 AND status='running'",
                params![
                    db::ts(db::now_local()),
                    status,
                    v["summary"].as_str().unwrap_or(""),
                    tokens,
                    cost,
                    run,
                    aid
                ],
            )?;
            if n == 0 {
                bail!("run #{run} is not a running run owned by {agent}");
            }
            db::log_event(
                conn,
                "run_ended",
                Some(aid),
                None,
                json!({"run_id": run, "status": status, "via": "agent-api"}),
            )?;
            Ok(format!("run #{run} {status}"))
        }
        "decision" => {
            let title = str_arg(v, "title")?;
            let urgency = v["urgency"].as_str().unwrap_or("normal");
            if !["low", "normal", "high"].contains(&urgency) {
                bail!("urgency must be low, normal, or high");
            }
            let options: Vec<String> = v["options"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            conn.execute(
                "INSERT INTO decisions(agent_id, title, context, options_json, urgency, created_at)
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    aid,
                    title,
                    v["context"].as_str().unwrap_or(""),
                    serde_json::to_string(&options)?,
                    urgency,
                    db::ts(db::now_local())
                ],
            )?;
            let id = conn.last_insert_rowid();
            db::log_event(
                conn,
                "decision_requested",
                Some(aid),
                None,
                json!({"decision_id": id, "title": title, "via": "agent-api"}),
            )?;
            Ok(format!("decision_id={id} — waiting in your human's inbox"))
        }
        "note" => {
            let text = str_arg(v, "text")?;
            db::log_event(
                conn,
                "note",
                Some(aid),
                v["project"].as_str(),
                json!({"text": text, "via": "agent-api"}),
            )?;
            Ok("note logged".into())
        }
        "budget_check" => {
            let (bt, bm): (Option<i64>, Option<f64>) = conn.query_row(
                "SELECT daily_budget_tokens, daily_budget_money FROM agents WHERE id=?1",
                params![aid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let (used_t, used_m) = db::spend_on(conn, aid, db::today())?;
            Ok(format!(
                "tokens {used_t}/{} · money ${used_m:.2}/{}",
                bt.map(|c| c.to_string()).unwrap_or_else(|| "no cap".into()),
                bm.map(|c| format!("${c:.2}"))
                    .unwrap_or_else(|| "no cap".into())
            ))
        }
        _ => bail!(
            "unknown verb '{kind}' (allowed: run_start, run_end, decision, note, budget_check)"
        ),
    }
}

fn call_tool(conn: &Connection, aid: i64, agent: &str, name: &str, args: &Value) -> Result<String> {
    match name {
        "log_run_start" => apply_verb(
            conn,
            aid,
            agent,
            &json!({"kind":"run_start","title":args["title"],"project":args["project"]}),
        ),
        "log_run_end" => apply_verb(
            conn,
            aid,
            agent,
            &json!({"kind":"run_end","run_id":args["run_id"],"status":args["status"],
                    "summary":args["summary"],"tokens":args["tokens"],"cost":args["cost"]}),
        ),
        "request_decision" => apply_verb(
            conn,
            aid,
            agent,
            &json!({"kind":"decision","title":args["title"],"context":args["context"],
                    "options":args["options"],"urgency":args["urgency"]}),
        ),
        "add_note" => apply_verb(
            conn,
            aid,
            agent,
            &json!({"kind":"note","text":args["text"],"project":args["project"]}),
        ),
        "budget_check" => apply_verb(conn, aid, agent, &json!({"kind":"budget_check"})),
        "add_my_task" => {
            let title = str_arg(args, "title")?;
            let date = args["date"]
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| db::today().format("%Y-%m-%d").to_string());
            chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
                .map_err(|_| anyhow::anyhow!("date must be YYYY-MM-DD"))?;
            conn.execute(
                "INSERT INTO schedule_items(kind,title,date,time,agent_id,created_at) VALUES ('agent_job',?1,?2,?3,?4,?5)",
                params![title, date, args["time"].as_str(), aid, db::ts(db::now_local())])?;
            let id = conn.last_insert_rowid();
            db::log_event(
                conn,
                "agent_task_added",
                Some(aid),
                None,
                json!({"item_id": id, "title": title, "date": date}),
            )?;
            Ok(format!("task_id={id} added to your list for {date}"))
        }
        "complete_my_task" => {
            let id = args["task_id"]
                .as_i64()
                .ok_or_else(|| anyhow::anyhow!("task_id is required"))?;
            // Own tasks only — an agent cannot complete the human's or another agent's.
            let n = conn.execute(
                "UPDATE schedule_items SET done=1 WHERE id=?1 AND agent_id=?2 AND done=0",
                params![id, aid],
            )?;
            if n == 0 {
                bail!("task #{id} is not an open task owned by {agent}");
            }
            db::log_event(
                conn,
                "agent_task_done",
                Some(aid),
                None,
                json!({"item_id": id}),
            )?;
            Ok(format!("task #{id} done"))
        }
        "list_my_tasks" => {
            let mut stmt = conn.prepare(
                "SELECT id, date, time, title FROM schedule_items
                 WHERE agent_id=?1 AND done=0 ORDER BY date, COALESCE(time,'99:99')",
            )?;
            let rows = stmt
                .query_map(params![aid], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if rows.is_empty() {
                return Ok("Your task list is clear.".into());
            }
            Ok(rows
                .iter()
                .map(|(id, date, time, title)| {
                    format!(
                        "#{id} {date} {} {}",
                        time.as_deref().unwrap_or("--:--"),
                        db::clean_line(title)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "read_guidance" => {
            let path = db::home_dir().join("guidance.md");
            if path.exists() {
                Ok(std::fs::read_to_string(path)?)
            } else {
                Ok("No standing guidance written yet.".into())
            }
        }
        "read_today_plan" => {
            let today = db::today().format("%Y-%m-%d").to_string();
            let mut stmt = conn.prepare(
                "SELECT time, title, done FROM schedule_items WHERE date=?1
                 ORDER BY COALESCE(time,'99:99'), id",
            )?;
            let rows = stmt
                .query_map(params![today], |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            if rows.is_empty() {
                return Ok("Nothing planned today.".into());
            }
            Ok(rows
                .iter()
                .map(|(time, title, done)| {
                    format!(
                        "{} {} {}",
                        if *done == 1 { "✓" } else { "○" },
                        time.as_deref().unwrap_or("--:--"),
                        db::clean_line(title)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        _ => bail!(
            "unknown tool '{name}'. Agent-safe tools only — approving decisions, \
             autonomy and budgets are human-only and intentionally absent."
        ),
    }
}

pub fn serve(conn: &Connection, agent: &str) -> Result<()> {
    let aid = db::agent_id(conn, agent)?;
    let token = std::env::var("CREWDIARY_AGENT_TOKEN").ok();
    db::verify_agent_token(conn, aid, token.as_deref())?;
    eprintln!("crewdiary MCP server for agent '{agent}' (stdio, agent-safe tools only)");
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let id = req["id"].clone();
        let method = req["method"].as_str().unwrap_or("");
        let reply = match method {
            "initialize" => json!({
                "protocolVersion": req["params"]["protocolVersion"].as_str().unwrap_or("2024-11-05"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "crewdiary", "version": env!("CARGO_PKG_VERSION")}
            }),
            "tools/list" => json!({"tools": tools()}),
            "tools/call" => {
                let name = req["params"]["name"].as_str().unwrap_or("");
                let args = &req["params"]["arguments"];
                match call_tool(conn, aid, agent, name, args) {
                    Ok(text) => json!({"content":[{"type":"text","text":text}],"isError":false}),
                    Err(e) => {
                        json!({"content":[{"type":"text","text":format!("{e:#}")}],"isError":true})
                    }
                }
            }
            "ping" => json!({}),
            _ => {
                if id.is_null() {
                    continue; // notification, no reply
                }
                json!({"error": {"code": -32601, "message": format!("method not found: {method}")}})
            }
        };
        if id.is_null() {
            continue;
        }
        let out = if reply.get("error").is_some() && method != "tools/call" {
            json!({"jsonrpc":"2.0","id":id,"error":reply["error"]})
        } else {
            json!({"jsonrpc":"2.0","id":id,"result":reply})
        };
        writeln!(stdout, "{out}")?;
        stdout.flush()?;
    }
    Ok(())
}
