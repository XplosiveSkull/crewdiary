//! crewdiary app — Apple-premium glass workspace: system type,
//! numbered Decide ledger rows,
//! crew/journal side column, drag-drop planner board, decision journal,
//! boss view, report, connect wizard, accent picker. One lightweight
//! Rust binary: no Electron, no database server, no Redis.
//! Serves only on 127.0.0.1.
//! Single binary serves the UI on 127.0.0.1 only and opens the browser.
//! A per-launch token guards every API call (CSRF / other local pages).

use crate::{brief, connect, db, dump, hook, provider, team};
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use std::io::{Read, Write};

pub fn run(_conn: &Connection, port: u16, no_open: bool) -> Result<()> {
    let token = std::sync::Arc::new(db::new_token("app"));
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("binding 127.0.0.1:{port} (port busy? try --port)"))?;
    let url = format!("http://127.0.0.1:{port}/?t={token}");
    println!("crewdiary app live at {url}");
    println!("This machine only. Ctrl-C to stop.");
    if !no_open {
        open_browser(&url);
    }
    serve(listener, token)
}

/// Tauri shell entry: bind an ephemeral loopback port, serve the
/// glass GUI in a background thread, return the token-guarded URL.
/// Same per-launch token + cookie + header auth as the CLI app;
/// the token never leaves this process except into the webview.
pub fn serve_embedded() -> Result<String> {
    let token = std::sync::Arc::new(db::new_token("app"));
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .context("binding embedded app server on 127.0.0.1")?;
    let port = listener.local_addr()?.port();
    let url = format!("http://127.0.0.1:{port}/?t={token}");
    std::thread::spawn(move || {
        let _ = serve(listener, token);
    });
    Ok(url)
}

fn serve(listener: std::net::TcpListener, token: std::sync::Arc<String>) -> Result<()> {
    // Each connection thread opens its own DB handle (Connection is
    // not Sync; WAL + busy timeout make this safe) so one slow
    // client cannot stall the whole app.
    for stream in listener.incoming() {
        match stream {
            Ok(mut s) => {
                let token = std::sync::Arc::clone(&token);
                std::thread::spawn(move || {
                    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
                    match db::open_db() {
                        Ok(conn) => {
                            if let Err(e) = handle(&conn, &mut s, &token) {
                                let body = serde_json::json!({"error": e.to_string()}).to_string();
                                reply(&mut s, "400 Bad Request", "application/json", &body);
                            }
                        }
                        Err(e) => {
                            let body = serde_json::json!({"error": e.to_string()}).to_string();
                            reply(
                                &mut s,
                                "500 Internal Server Error",
                                "application/json",
                                &body,
                            );
                        }
                    }
                });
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

/// Exact query-param lookup: key must match a whole `key=value`
/// pair. (Substring search accepted `xt=<token>`, `<token>` anywhere
/// in the path, or a longer value with the token as prefix.)
fn query_param<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    let query = path.split_once('?')?.1;
    query.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            Some(v)
        } else {
            None
        }
    })
}

/// Path with the `t` param stripped (other params kept), for the
/// redirect that moves the token out of the URL into a cookie.
fn path_without_token(path: &str) -> String {
    let (base, query) = match path.split_once('?') {
        Some((b, q)) => (b, q),
        None => return path.to_string(),
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| pair.split_once('=').map(|(k, _)| k) != Some("t"))
        .filter(|pair| !pair.is_empty())
        .collect();
    if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    }
}

fn cookie_value(req: &str, name: &str) -> Option<String> {
    req.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        if !k.trim().eq_ignore_ascii_case("cookie") {
            return None;
        }
        v.split(';').find_map(|kv| {
            let (ck, cv) = kv.trim().split_once('=')?;
            if ck == name {
                Some(cv.to_string())
            } else {
                None
            }
        })
    })
}

/// Read until headers + Content-Length body are complete, with caps
/// (16 KB headers, 1 MB body). Returns None when a cap is exceeded.
fn read_request(s: &mut std::net::TcpStream) -> Option<String> {
    const MAX_HEADER: usize = 16 * 1024;
    const MAX_BODY: usize = 1_048_576;
    let mut raw: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..pos]);
            let len: usize = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("content-length") {
                        v.trim().parse().ok()
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            if len > MAX_BODY {
                return None;
            }
            if raw.len() >= pos + 4 + len {
                raw.truncate(pos + 4 + len);
                return Some(String::from_utf8_lossy(&raw).into_owned());
            }
        } else if raw.len() > MAX_HEADER {
            return None;
        }
        match s.read(&mut chunk) {
            Ok(0) => return Some(String::from_utf8_lossy(&raw).into_owned()),
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(_) => return Some(String::from_utf8_lossy(&raw).into_owned()),
        }
        if raw.len() > MAX_HEADER + MAX_BODY {
            return None;
        }
    }
}

fn reply_redirect_with_cookie(s: &mut std::net::TcpStream, location: &str, token: &str) {
    // Session cookie (no Max-Age): the per-launch token dies with
    // the process anyway. HttpOnly + SameSite=Strict, loopback only.
    let _ = write!(
        s,
        "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nSet-Cookie: cd_app={token}; Path=/; HttpOnly; SameSite=Strict\r\nContent-Length: 0\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n"
    );
}

fn handle(conn: &Connection, s: &mut std::net::TcpStream, token: &str) -> Result<()> {
    let Some(req) = read_request(s) else {
        reply(
            s,
            "413 Payload Too Large",
            "application/json",
            "{\"error\":\"request too large\"}",
        );
        return Ok(());
    };
    let mut parts = req.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("/").to_string();
    let body = req.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    let header_authed = req.lines().any(|l| {
        l.split_once(':').is_some_and(|(k, v)| {
            k.trim().eq_ignore_ascii_case("x-crewdiary-token") && db::hash_eq(v.trim(), token)
        })
    });
    let cookie_authed = cookie_value(&req, "cd_app").is_some_and(|v| db::hash_eq(&v, token));
    let query_authed = query_param(&path, "t").is_some_and(|v| db::hash_eq(v, token));
    let authed = header_authed || cookie_authed || query_authed;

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
        if query_authed {
            // Move the token out of the URL (browser history,
            // screenshots) into an HttpOnly cookie, then reload
            // clean. API calls keep using the header token embedded
            // in the page; the cookie also authenticates reloads.
            reply_redirect_with_cookie(s, &path_without_token(&path), token);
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
                "first_run": db::is_empty_home(conn).unwrap_or(false),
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
            let (agent_id, title, context): (i64, String, String) = conn
                .query_row(
                    "SELECT agent_id, title, context FROM decisions WHERE id=?1 AND status='pending'",
                    params![id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .context("decision not pending (already decided?)")?;
            // Agent-requested provider switch: the switch that asks
            // the boss. Approving needs the key at approve time —
            // it is never stored, logged, or echoed. Without a key
            // nothing is decided; the GUI opens the Providers sheet
            // to collect it, then re-posts approve with the key.
            let mut switched = false;
            if status == "approved" {
                if let Some(req) = provider::parse_request(&context) {
                    let key = v["key"].as_str().unwrap_or("");
                    if key.trim().is_empty() {
                        reply(
                            s,
                            "200 OK",
                            "application/json",
                            &serde_json::json!({"ok": false, "needs_provider_key": {
                                "decision_id": id,
                                "tool": req["tool"], "preset": req["preset"],
                                "model": req["model"], "endpoint": req["endpoint"],
                                "reason": req["reason"],
                            }})
                            .to_string(),
                        );
                        return Ok(());
                    }
                    provider::execute_switch(
                        conn,
                        req["tool"].as_str().unwrap_or(""),
                        req["preset"].as_str().unwrap_or(""),
                        req["model"].as_str(),
                        req["endpoint"].as_str(),
                        key,
                        &actor.name,
                    )?;
                    switched = true;
                }
            }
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
                &serde_json::json!({"ok": true, "status": status, "title": title, "switched": switched})
                    .to_string(),
            );
        }
        // Providers Phase 1: boss-only switch surface. Token auth is
        // global (above); every mutation also requires the boss
        // actor. Keys pass straight to provider::execute_switch —
        // never logged, never echoed in a reply.
        ("GET", "/api/providers") => {
            let out = provider::state_json(conn)?;
            reply(s, "200 OK", "application/json", &out.to_string());
        }
        ("POST", "/api/provider-import") => {
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let out = provider::import_existing(conn, &actor.name)?;
            reply(s, "200 OK", "application/json", &out.to_string());
        }
        ("POST", "/api/provider-preview") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let tool = v["tool"].as_str().unwrap_or("").trim();
            let preset = v["preset"].as_str().unwrap_or("").trim();
            if tool.is_empty() || preset.is_empty() {
                anyhow::bail!("tool and preset required");
            }
            let model = v["model"].as_str().map(str::trim).filter(|x| !x.is_empty());
            let endpoint = v["endpoint"]
                .as_str()
                .map(str::trim)
                .filter(|x| !x.is_empty());
            let out = provider::preview_switch(conn, tool, preset, model, endpoint)?;
            reply(s, "200 OK", "application/json", &out.to_string());
        }
        ("POST", "/api/provider-switch") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let tool = v["tool"].as_str().unwrap_or("").trim();
            let preset = v["preset"].as_str().unwrap_or("").trim();
            if tool.is_empty() || preset.is_empty() {
                anyhow::bail!("tool and preset required");
            }
            let model = v["model"].as_str().map(str::trim).filter(|x| !x.is_empty());
            let endpoint = v["endpoint"]
                .as_str()
                .map(str::trim)
                .filter(|x| !x.is_empty());
            let key = v["key"].as_str().unwrap_or("");
            let out =
                provider::execute_switch(conn, tool, preset, model, endpoint, key, &actor.name)?;
            reply(s, "200 OK", "application/json", &out.to_string());
        }
        ("POST", "/api/provider-undo") => {
            let v: serde_json::Value = serde_json::from_str(&body).context("bad json")?;
            let actor = team::current_actor(conn)?;
            team::require_approve(&actor)?;
            let tool = v["tool"].as_str().unwrap_or("").trim();
            if tool.is_empty() {
                anyhow::bail!("tool required");
            }
            let out = provider::undo(conn, tool, &actor.name)?;
            reply(s, "200 OK", "application/json", &out.to_string());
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
        ("POST", "/api/setup-all") => {
            // First-run / Connect: install all skills into every
            // detected agent. Boss-only surface (token-guarded app).
            let actor = team::current_actor(conn)?;
            team::require_write(&actor, "Setup")?;
            match crate::setup::setup(conn, true, false) {
                Ok(()) => reply(s, "200 OK", "application/json", "{\"ok\":true}"),
                Err(e) => reply(
                    s,
                    "400 Bad Request",
                    "application/json",
                    &serde_json::json!({"error": e.to_string()}).to_string(),
                ),
            }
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
    use super::{path_without_token, query_param, PAGE};

    #[test]
    fn page_is_paper_ledger_not_dark_dashboard() {
        // Apple-glass lock: one token block, system type, exact CD
        // logo, numbered ledger rows, approve/reject colours locked.
        for needle in [
            "Paper Ledger",
            // current glass token block (light + dark), not the old
            // Paper Ledger canvas token
            "--amb-1:#D9E2EC",
            "--amb-3:#F5F5F7",
            "--glass:rgba(255,255,255,.82)",
            "--glass-control:rgba(255,255,255,.60)",
            "--glass-edge:rgba(255,255,255,.70)",
            "--blur:28px",
            "backdrop-filter:blur(var(--blur))",
            "html[data-theme=\"dark\"]",
            "--glass:rgba(30,32,37,.80)",
            // hash routing + visible load-error state (audit H5)
            "hashchange",
            "location.hash",
            "loaderror",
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
            // Providers Phase 1: switch asks the boss, keys never in diary
            "data-nav=\"providers\"",
            "data-view=\"providers\"",
            "Your crew, one switch.",
            "loadProviders",
            "needs_provider_key",
            "quota unknown",
            "keys never in the diary",
            "Approve switch",
        ] {
            assert!(PAGE.contains(needle), "page missing {needle}");
        }
        // The rejected dark-dashboard generations are gone.
        assert!(
            !PAGE.contains("--canvas:#F6F4EF"),
            "stale canvas token back"
        );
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

    #[test]
    fn query_token_parse_is_exact_not_substring() {
        assert_eq!(query_param("/?t=app_abc", "t"), Some("app_abc"));
        assert_eq!(
            query_param("/?view=journal&t=app_abc", "t"),
            Some("app_abc")
        );
        // Substring lookalikes must not authenticate.
        assert_eq!(query_param("/?xt=app_abc", "t"), None);
        assert_eq!(query_param("/t=app_abc", "t"), None);
        assert_eq!(query_param("/?t", "t"), None);
        assert_eq!(query_param("/", "t"), None);
        // A longer value is a different value (hash_eq then fails).
        assert_eq!(query_param("/?t=app_abcEXTRA", "t"), Some("app_abcEXTRA"));
        assert_eq!(path_without_token("/?t=app_abc"), "/");
        assert_eq!(
            path_without_token("/?view=journal&t=app_abc&theme=dark"),
            "/?view=journal&theme=dark"
        );
        assert_eq!(path_without_token("/"), "/");
    }
}
