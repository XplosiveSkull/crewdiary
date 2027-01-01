//! crewdiary app — Apple-premium glass workspace: system type,
//! numbered Decide ledger rows,
//! crew/journal side column, drag-drop planner board, decision journal,
//! boss view, report, connect wizard, accent picker. One lightweight
//! Rust binary: no Electron, no database server, no Redis.
//! Serves only on 127.0.0.1.
//! Single binary serves the UI on 127.0.0.1 only and opens the browser.
//! A per-launch token guards every API call (CSRF / other local pages).

use crate::{brief, connect, db, dump, hook, team};
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use std::io::{Read, Write};

pub fn run(conn: &Connection, port: u16, no_open: bool) -> Result<()> {
    let token = db::new_token("app");
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("binding 127.0.0.1:{port} (port busy? try --port)"))?;
    let url = format!("http://127.0.0.1:{port}/?t={token}");
    println!("crewdiary app live at {url}");
    println!("This machine only. Ctrl-C to stop.");
    if !no_open {
        open_browser(&url);
    }
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                if let Err(e) = handle(conn, &mut s, &token) {
                    let body = serde_json::json!({"error": e.to_string()}).to_string();
                    reply(&mut s, "400 Bad Request", "application/json", &body);
                }
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

fn reply(s: &mut std::net::TcpStream, status: &str, ctype: &str, body: &str) {
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ctype}; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{body}", body.len());
}

fn reply_bytes(s: &mut std::net::TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n", body.len());
    let _ = s.write_all(body);
}

fn handle(conn: &Connection, s: &mut std::net::TcpStream, token: &str) -> Result<()> {
    // Read until headers + full body arrive (a single read can race
    // and see only the first packet, e.g. "GET ").
    let mut raw: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                raw.extend_from_slice(&chunk[..n]);
                if raw.len() > 1_048_576 {
                    break;
                }
                let text = String::from_utf8_lossy(&raw);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let len: usize = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse().ok())
                        })
                        .unwrap_or(0);
                    if body.len() >= len {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }
    let req = String::from_utf8_lossy(&raw).to_string();
    let mut parts = req.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/").to_string();
    let body = req.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    let authed = req.lines().any(|l| {
        l.to_ascii_lowercase().starts_with("x-crewdiary-token:")
            && db::hash_eq(l.split(':').nth(1).unwrap_or("").trim(), token)
    }) || path.contains(&format!("t={token}"));

    if method == "GET" && (path == "/" || path.starts_with("/?")) {
        if !authed {
            reply(
                s,
                "403 Forbidden",
                "text/plain",
                "Open crewdiary from the link printed in your terminal.\n",
            );
            return Ok(());
        }
        reply(
            s,
            "200 OK",
            "text/html",
            &PAGE
                .replace("__TOKEN__", token)
                .replace("__VERSION__", env!("CARGO_PKG_VERSION")),
        );
        return Ok(());
    }
    if !authed {
        reply(
            s,
            "403 Forbidden",
            "application/json",
            "{\"error\":\"bad token\"}",
        );
        return Ok(());
    }
    match (method, path.split('?').next().unwrap_or("")) {
        ("GET", "/api/state") => {
            let report = brief::build(conn)?;
            let mut stmt = conn.prepare(
                "SELECT e.ts, e.kind, COALESCE(a.name,''), e.payload_json FROM events e LEFT JOIN agents a ON a.id=e.agent_id ORDER BY e.id DESC LIMIT 40")?;
            let diary: Vec<_> = stmt.query_map([], |r| {
                Ok(serde_json::json!({"ts": r.get::<_,String>(0)?, "kind": r.get::<_,String>(1)?,
                    "agent": r.get::<_,String>(2)?, "payload": r.get::<_,String>(3)?}))
            })?.filter_map(|r| r.ok()).collect();
            // Journal live feed: hook reports + gate verdicts, newest first.
            let mut stmt = conn.prepare(
                "SELECT e.ts, e.kind, COALESCE(a.name,''), e.payload_json FROM events e
                 LEFT JOIN agents a ON a.id=e.agent_id
                 WHERE e.kind LIKE 'hook_%' OR e.kind LIKE 'gate_%' OR e.kind='tunnel_request'
                 ORDER BY e.id DESC LIMIT 30",
            )?;
            let feed: Vec<_> = stmt.query_map([], |r| {
                let payload: serde_json::Value =
                    serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
                Ok(serde_json::json!({"ts": r.get::<_,String>(0)?, "kind": r.get::<_,String>(1)?,
                    "agent": r.get::<_,String>(2)?,
                    "summary": payload["summary"].as_str().unwrap_or(""),
                    "source": payload["source"].as_str().unwrap_or(""),
                    "decision_id": payload["decision_id"]}))
            })?.filter_map(|r| r.ok()).collect();
            // 3-column board lens over crew tasks (not a Linear clone):
            // open -> doing -> done, drag-drop in the app.
            let mut stmt = conn.prepare(
                "SELECT s.id, s.title, COALESCE(a.name,'you'), COALESCE(s.status,'open'), s.done, COALESCE(s.priority,'normal'), s.date
                 FROM schedule_items s LEFT JOIN agents a ON a.id=s.agent_id
                 WHERE s.status IS NULL OR s.status != 'cancelled'
                 ORDER BY s.date DESC, s.id DESC LIMIT 60")?;
            let claims = crate::setup::claim_map(conn);
            let board: Vec<_> = stmt
                .query_map([], |r| {
                    let done: i64 = r.get(4)?;
                    let status: String = r.get(3)?;
                    let col = if done != 0 || status == "done" {
                        "done"
                    } else if status == "doing" {
                        "doing"
                    } else {
                        "open"
                    };
                    let tid = r.get::<_, i64>(0)?;
                    Ok(
                        serde_json::json!({"id": tid, "title": r.get::<_,String>(1)?,
                    "claim": claims.get(&tid).cloned().unwrap_or(serde_json::Value::Null),
                    "who": r.get::<_,String>(2)?, "col": col,
                    "priority": r.get::<_,String>(5)?, "date": r.get::<_,String>(6)?}),
                    )
                })?
                .filter_map(|r| r.ok())
                .collect();
            // Decision journal: why each call was made, who approved, cost of waiting.
            let mut stmt = conn.prepare(
                "SELECT d.id, a.name, d.title, d.status, d.answer, d.decided_by, d.decided_at, d.context
                 FROM decisions d JOIN agents a ON a.id=d.agent_id
                 WHERE d.status IN ('approved','rejected','expired')
                 ORDER BY d.decided_at DESC LIMIT 12")?;
            let decision_journal: Vec<_> = stmt.query_map([], |r| {
                Ok(serde_json::json!({"id": r.get::<_,i64>(0)?, "agent": r.get::<_,String>(1)?,
                    "title": r.get::<_,String>(2)?, "status": r.get::<_,String>(3)?,
                    "answer": r.get::<_,Option<String>>(4)?, "decided_by": r.get::<_,Option<String>>(5)?,
                    "decided_at": r.get::<_,Option<String>>(6)?, "context": r.get::<_,String>(7)?}))
            })?.filter_map(|r| r.ok()).collect();
            // Crew planner: linked calendars are read-only lenses, never replaced.
            let linked: i64 = conn
                .query_row("SELECT COUNT(*) FROM links WHERE kind='ics'", [], |r| {
                    r.get(0)
                })
                .unwrap_or(0);
            // Trust dial: level + reasons per agent (engine).
            let mut stmt = conn.prepare("SELECT id, name, autonomy FROM agents ORDER BY name")?;
            let agent_rows: Vec<(i64, String, String)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .filter_map(|r| r.ok())
                .collect();
            let trust: Vec<_> = agent_rows
                .iter()
                .map(|(id, name, autonomy)| {
                    let mut t = crate::engine::trust(conn, *id, autonomy);
                    t["agent"] = serde_json::json!(name);
                    t["autonomy"] = serde_json::json!(autonomy);
                    t
                })
                .collect();
            let standing_orders =
                std::fs::read_to_string(db::home_dir().join("guidance.md")).unwrap_or_default();
            let out = serde_json::json!({"brief": report, "diary": diary, "feed": feed,
                "trust": trust, "standing_orders": standing_orders, "frozen": crate::engine::frozen(conn),
                "precedents": crate::engine::list_precedents(conn).unwrap_or_default(),
                "board": board, "decision_journal": decision_journal,
                "planner": {"linked_calendars": linked, "calendar_read_only": true},
                "positioning": "Agents write the diary, ask before risky moves, you approve in one screen — they can never approve themselves."});
            reply(s, "200 OK", "application/json", &out.to_string());
        }
        ("POST", "/api/decide") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let id = v["id"].as_i64().context("id required")?;
            let status = match v["action"].as_str() {
                Some("approve") => "approved",
                Some("reject") => "rejected",
                _ => anyhow::bail!("action must be approve|reject"),
            };
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let (agent_id, title): (i64, String) = conn
                .query_row(
                    "SELECT agent_id, title FROM decisions WHERE id=?1 AND status='pending'",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .context("decision not pending (already decided?)")?;
            let note = v["note"].as_str().unwrap_or("").trim().to_string();
            let n = conn.execute(
                "UPDATE decisions SET status=?1, decided_at=?2, decided_by=?3, answer=?4 WHERE id=?5 AND status='pending'",
                params![status, db::ts(db::now_local()), actor.name,
                        if note.is_empty() { None } else { Some(note.clone()) }, id])?;
            if n == 0 {
                anyhow::bail!("already decided");
            }
            db::log_event(
                conn,
                "decision_decided",
                Some(agent_id),
                None,
                serde_json::json!({"decision_id": id, "status": status, "actor": actor.name, "note": note, "via": "app"}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "status": status, "title": title}).to_string(),
            );
        }
        ("POST", "/api/dump") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let text = v["text"].as_str().unwrap_or("").trim();
            if text.is_empty() {
                anyhow::bail!("empty dump");
            }
            let actor = team::current_actor(conn)?;
            team::require_write(&actor, "Brain dump")?;
            let c = dump::capture(conn, text, "app")?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "id": c.id, "title": c.title, "date": c.date})
                    .to_string(),
            );
        }
        ("POST", "/api/assign") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let agent = v["agent"].as_str().unwrap_or("").trim();
            let title = v["title"].as_str().unwrap_or("").trim();
            if agent.is_empty() || title.is_empty() {
                anyhow::bail!("agent and title required");
            }
            let aid = db::agent_id(conn, agent)?;
            let actor = team::current_actor(conn)?;
            team::require_agent_access(conn, &actor, aid)?;
            let date = db::today().format("%Y-%m-%d").to_string();
            conn.execute(
                "INSERT INTO schedule_items(kind,title,date,agent_id,created_at,priority,assigned_by,status) VALUES ('agent_job',?1,?2,?3,?4,'normal','boss','open')",
                params![title, date, aid, db::ts(db::now_local())])?;
            let id = conn.last_insert_rowid();
            db::log_event(
                conn,
                "task_assigned",
                Some(aid),
                None,
                serde_json::json!({"item_id": id, "title": title, "date": date, "via": "app"}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "id": id}).to_string(),
            );
        }

        ("POST", "/api/task-move") => {
            // Drag-drop board move (human in app). Ledger keeps the move.
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let id = v["id"].as_i64().context("id required")?;
            let col = v["col"].as_str().unwrap_or("");
            if !["open", "doing", "done"].contains(&col) {
                anyhow::bail!("col must be open|doing|done");
            }
            let actor = team::current_actor(conn)?;
            team::require_write(&actor, "Move task")?;
            let (title, agent_id): (String, Option<i64>) = conn
                .query_row(
                    "SELECT title, agent_id FROM schedule_items WHERE id=?1",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .context("task not found")?;
            conn.execute(
                "UPDATE schedule_items SET status=?1, done=?2 WHERE id=?3",
                params![col, if col == "done" { 1 } else { 0 }, id],
            )?;
            db::log_event(
                conn,
                "task_moved",
                agent_id,
                None,
                serde_json::json!({"item_id": id, "title": title, "col": col, "via": "app-board"}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "col": col}).to_string(),
            );
        }
        ("POST", "/api/undo") => {
            // Human-only undo: decided -> pending. History is NOT erased:
            // the decide + undo both stay in the append-only ledger.
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let id = v["id"].as_i64().context("id required")?;
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let (agent_id, title, prev): (i64, String, String) = conn.query_row(
                "SELECT agent_id, title, status FROM decisions WHERE id=?1 AND status IN ('approved','rejected')",
                params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .context("decision is not in a decided state")?;
            let n = conn.execute(
                "UPDATE decisions SET status='pending', decided_at=NULL, decided_by=NULL, answer=NULL WHERE id=?1 AND status IN ('approved','rejected')",
                params![id])?;
            if n == 0 {
                anyhow::bail!("already pending");
            }
            db::log_event(
                conn,
                "decision_undone",
                Some(agent_id),
                None,
                serde_json::json!({"decision_id": id, "was": prev, "actor": actor.name, "via": "app"}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "title": title}).to_string(),
            );
        }
        ("POST", "/api/guidance") => {
            // Standing Orders are human-only law: boss saves, agents read.
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let text = v["text"].as_str().context("text required")?;
            if text.len() > 65_536 {
                anyhow::bail!("standing orders too long");
            }
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let home = db::home_dir();
            std::fs::create_dir_all(&home)?;
            std::fs::write(home.join("guidance.md"), text)?;
            db::log_event(
                conn,
                "guidance_updated",
                None,
                None,
                serde_json::json!({"bytes": text.len(), "actor": actor.name, "via": "app"}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "bytes": text.len()}).to_string(),
            );
        }
        ("GET", "/api/tools") => {
            let tools: Vec<_> = connect::TOOLS
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "slug": t.slug, "label": t.label, "default_name": t.default_name,
                        "detected": connect::detected(t), "blurb": t.blurb,
                        "paste_where": t.paste_where, "supports_mcp": t.supports_mcp,
                        "capability": hook::capability(t.slug),
                        "gate_capable": hook::is_gate_capable(t.slug)
                    })
                })
                .collect();
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"tools": tools}).to_string(),
            );
        }
        ("POST", "/api/connect") => {
            // Connect wizard: register agent (human action in the app),
            // return the exact snippet to paste. Token shown once here,
            // only its hash is stored (same path as `crewdiary connect`).
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let slug = v["tool"].as_str().unwrap_or("generic").to_string();
            let name = v["name"].as_str().unwrap_or("").trim().to_string();
            let autonomy = v["autonomy"].as_str().unwrap_or("ask").to_string();
            let actor = team::current_actor(conn)?;
            team::require_write(&actor, "Connect agent")?;
            let t = connect::tool(&slug)?;
            let agent = if name.is_empty() {
                t.default_name.to_string()
            } else {
                name
            };
            // Capture connect() stdout is not available; register via the
            // same rules inline so the wizard can return the snippet.
            if !["watch", "ask", "auto"].contains(&autonomy.as_str()) {
                anyhow::bail!("autonomy must be watch, ask, or auto");
            }
            if agent.chars().any(|c| c.is_control() || c == '/') {
                anyhow::bail!("bad agent name");
            }
            let existing: Option<i64> = conn
                .query_row("SELECT id FROM agents WHERE name=?1", params![agent], |r| {
                    r.get(0)
                })
                .ok();
            let agent_id = match existing {
                Some(id) => {
                    conn.execute(
                        "UPDATE agents SET autonomy=?1, kind=?2, connected_at=?3 WHERE id=?4",
                        params![autonomy, slug, db::ts(db::now_local()), id],
                    )?;
                    id
                }
                None => {
                    conn.execute(
                        "INSERT INTO agents(name, autonomy, kind, connected_at, daily_budget_tokens, created_at)
                         VALUES (?1,?2,?3,?4,5000000,?5)",
                        params![agent, autonomy, slug, db::ts(db::now_local()), db::ts(db::now_local())])?;
                    conn.last_insert_rowid()
                }
            };
            db::log_event(
                conn,
                "agent_connected",
                Some(agent_id),
                None,
                serde_json::json!({"tool": slug, "autonomy": autonomy, "via": "app-wizard"}),
            )?;
            let (hook_where, hook_snippet) = if hook::is_gate_capable(&slug) || slug == "generic" {
                hook::snippet(&slug, &agent)
            } else {
                (String::new(), String::new())
            };
            reply(s, "200 OK", "application/json", &serde_json::json!({
                "ok": true, "agent": agent, "paste_where": t.paste_where,
                "capability": hook::capability(&slug),
                "gate_capable": hook::is_gate_capable(&slug),
                "hook_where": hook_where, "hook_snippet": hook_snippet,
                "snippet": connect::instruction_block(&agent),
                "next": "Paste the snippet, restart the agent, then run: crewdiary connect test ".to_string() + &agent
            }).to_string());
        }
        ("POST", "/api/freeze") => {
            let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let on = v["on"].as_bool().unwrap_or(!crate::engine::frozen(conn));
            crate::engine::set_freeze(conn, on, &actor.name)?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "frozen": on}).to_string(),
            );
        }
        ("POST", "/api/precedent") => {
            // Boss marks "always like this" from a decision. Human-only.
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let pattern = v["pattern"].as_str().unwrap_or("").trim().to_string();
            let action = v["action"].as_str().unwrap_or("approve").to_string();
            let agent_id = match v["agent"].as_str() {
                Some(name) if !name.is_empty() => Some(db::agent_id(conn, name)?),
                _ => None,
            };
            let id = crate::engine::add_precedent(conn, agent_id, &pattern, &action, &actor.name)?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "id": id}).to_string(),
            );
        }
        ("POST", "/api/precedent-revoke") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            crate::engine::revoke_precedent(conn, v["id"].as_i64().context("id")?, &actor.name)?;
            reply(s, "200 OK", "application/json", "{\"ok\":true}");
        }
        ("POST", "/api/test-gate") => {
            // One-click proof: a TEST gate decision lands in Decide queue.
            let actor = team::current_actor(conn)?;
            team::require_write(&actor, "Test gate")?;
            let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
            let agent = v["agent"]
                .as_str()
                .unwrap_or("test-agent")
                .trim()
                .to_string();
            if agent.is_empty()
                || agent.len() > 64
                || agent.chars().any(|c| c.is_control() || c == '/')
            {
                anyhow::bail!("bad agent name");
            }
            // Fresh install: no agents exist yet, so the one-click test
            // must register its test agent itself (safest leash: ask)
            // instead of failing with "no agent named 'test-agent'".
            let aid = match db::agent_id(conn, &agent) {
                Ok(id) => id,
                Err(_) => {
                    conn.execute(
                        "INSERT INTO agents(name, autonomy, kind, connected_at, daily_budget_tokens, created_at)
                         VALUES (?1,'ask','test',?2,5000000,?2)",
                        params![agent, db::ts(db::now_local())],
                    )?;
                    let id = conn.last_insert_rowid();
                    db::log_event(
                        conn,
                        "agent_connected",
                        Some(id),
                        None,
                        serde_json::json!({"tool": "test", "autonomy": "ask", "via": "test-gate"}),
                    )?;
                    id
                }
            };
            conn.execute("INSERT INTO decisions(agent_id,title,context,options_json,urgency,created_at)
                          VALUES (?1,'TEST GATE: publish the package?','This is the one-click test gate. Approve and the diary stamps it; reject and it is blocked. Real agent gates work exactly like this.','[]','high',?2)",
                params![aid, db::ts(db::now_local())])?;
            let id = conn.last_insert_rowid();
            db::log_event(
                conn,
                "gate_test_requested",
                Some(aid),
                None,
                serde_json::json!({"decision_id": id, "actor": actor.name}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({"ok": true, "decision_id": id}).to_string(),
            );
        }
        ("POST", "/api/connect-install") => {
            // One-click hook install for Claude Code: merge into
            // ~/.claude/settings.json with a backup, never clobber.
            let actor = team::current_actor(conn)?;
            team::require_write(&actor, "Install hook")?;
            let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
            let slug = v["tool"].as_str().unwrap_or("claude-code").to_string();
            if slug != "claude-code" {
                anyhow::bail!("one-click install is Claude Code today; use the snippet for {slug}");
            }
            let home = std::env::var("HOME").unwrap_or_default();
            if home.is_empty() {
                anyhow::bail!("HOME not set");
            }
            let dir = std::path::Path::new(&home).join(".claude");
            std::fs::create_dir_all(&dir)?;
            let file = dir.join("settings.json");
            let mut root: serde_json::Value = std::fs::read_to_string(&file)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_else(|| serde_json::json!({}));
            if file.exists() {
                let _ = std::fs::copy(&file, dir.join("settings.json.crewdiary-bak"));
            }
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| "crewdiary".into());
            let cmd = format!("{exe} hook claude-code");
            if root["hooks"].as_object().is_none() {
                root["hooks"] = serde_json::json!({});
            }
            for event in ["PreToolUse", "PostToolUse", "SessionStart", "SessionEnd"] {
                let arr = root["hooks"][event].as_array().cloned().unwrap_or_default();
                let already = arr
                    .iter()
                    .any(|e| e.to_string().contains("hook claude-code"));
                if !already {
                    let mut arr = arr;
                    arr.push(serde_json::json!({"matcher": "", "hooks": [
                        {"type": "command", "command": cmd}]}));
                    root["hooks"][event] = serde_json::Value::Array(arr);
                }
            }
            std::fs::write(&file, serde_json::to_string_pretty(&root)?)?;
            db::log_event(
                conn,
                "hook_installed",
                None,
                None,
                serde_json::json!({"tool": slug, "actor": actor.name, "file": file.to_string_lossy()}),
            )?;
            reply(
                s,
                "200 OK",
                "application/json",
                &serde_json::json!({
                "ok": true, "file": file.to_string_lossy(),
                "next": "Restart Claude Code, then press Test gate."})
                .to_string(),
            );
        }
        ("GET", "/api/report-card") => {
            let png = crate::engine::report_card_png(conn)?;
            reply_bytes(s, "200 OK", "image/png", &png);
        }
        ("GET", "/api/qr") => {
            let text = path.split("text=").nth(1).unwrap_or("crewdiary");
            let decoded = text.replace("%20", " ");
            let svg = crate::engine::qr_svg(&decoded)?;
            reply(s, "200 OK", "image/svg+xml", &svg);
        }
        ("GET", p) if p.starts_with("/assets/") => {
            let rel = p.trim_start_matches("/assets/");
            match crate::assets_embedded::get(rel) {
                Some(bytes) => {
                    let ctype = if rel.ends_with(".svg") {
                        "image/svg+xml"
                    } else if rel.ends_with(".png") {
                        "image/png"
                    } else if rel.ends_with(".woff2") {
                        "font/woff2"
                    } else if rel.ends_with(".ttf") {
                        "font/ttf"
                    } else {
                        "application/octet-stream"
                    };
                    reply_bytes(s, "200 OK", ctype, bytes);
                }
                None => reply(
                    s,
                    "404 Not Found",
                    "application/json",
                    "{\"error\":\"no asset\"}",
                ),
            }
        }
        _ => reply(
            s,
            "404 Not Found",
            "application/json",
            "{\"error\":\"not found\"}",
        ),
    }
    Ok(())
}

const PAGE: &str = include_str!("app_page.html");

#[cfg(test)]
mod tests {
    use super::PAGE;

    #[test]
    fn page_is_paper_ledger_not_dark_dashboard() {
        // Apple-glass lock: one token block, system type, exact CD
        // logo, numbered ledger rows, approve/reject colours locked.
        for needle in [
            "Paper Ledger",
            "--amb-3:#F5F5F7",
            "SF Pro Text",
            "--font-ui:-apple-system",
            "waiting on you",
            "Decide · queue",
            "Crew now",
            "Journal · today",
            "Planner · crew board",
            "Decision journal",
            "boss view",
            "Connect your crew",
            "gate-capable",
            "report-only",
            "accentPicker",
            "Match device",
            "dropTask",
            "taskKeys",
            "+ Assign task",
            "they can never approve themselves",
            "Report. Ask. Remember.",
            "calendars stay read-only",
            // semantic colours locked whatever the accent
            "--approve:#137333",
            "--reject:#B3261E",
            "prefers-reduced-motion",
            // mock rail is wordmark-only; exact CD logo stays favicon/app icon
            "crewdiary<span>.</span>",
            "rel=\"icon\"",
            // agent brand icons replace initials
            "AGENT_ICONS",
            "agentIcon(a.agent)",
            "Standing orders",
            "precedent(d)",
            "trustChips",
            "store.get", // storage throws must never blank the diary
            "notenote",  // deny-note field on every Decide row
            "Panic Freeze",
            "Trust dial",
            "Test gate",
            "alwaysLike",
            "freezebanner",
        ] {
            assert!(PAGE.contains(needle), "page missing {needle}");
        }
        // The rejected dark-dashboard generations are gone.
        for gone in [
            "--bg:#0f0f10",
            "data-theme=blush",
            "data-theme=darknight",
            "themePills",
            "heroDecide",
            "dragify",
            "TRUST SCORE",
        ] {
            assert!(!PAGE.contains(gone), "page still has {gone}");
        }
    }
}
