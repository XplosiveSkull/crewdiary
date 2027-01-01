//! Cloud agents via a user-chosen tunnel (opt-in, off by default).
//!
//! crewdiary itself never opens a public port. `tunnel serve` runs the
//! agent webhook on 127.0.0.1 only; the USER relays it with their own
//! Cloudflare Tunnel / Tailscale Funnel. Every request needs the
//! agent's bearer token (tokenless agents are refused here), is rate
//! limited per agent, audit-logged, and can only use agent-safe verbs
//! — approve / autonomy / budget / guidance / delete do not exist on
//! this surface, same as MCP.

use crate::{db, paint};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const RATE_PER_MIN: usize = 60;

#[derive(Default)]
pub struct RateLimiter {
    hits: HashMap<String, Vec<Instant>>,
}

impl RateLimiter {
    pub fn allow(&mut self, key: &str) -> bool {
        let now = Instant::now();
        let list = self.hits.entry(key.to_string()).or_default();
        list.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
        if list.len() >= RATE_PER_MIN {
            return false;
        }
        list.push(now);
        true
    }
}

/// Dispatch one webhook request. Shared by daemon webhook + tunnel serve.
pub fn dispatch(conn: &Connection, req: &str, limiter: &mut RateLimiter) -> Result<String> {
    let (head, body) = req
        .split_once("\r\n\r\n")
        .ok_or_else(|| anyhow::anyhow!("malformed request"))?;
    if !head.starts_with("POST /log") {
        bail!("only POST /log is supported");
    }
    if body.len() > 64 * 1024 {
        bail!("body too large (64KB max)");
    }
    let token = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("authorization") {
                v.trim()
                    .strip_prefix("Bearer ")
                    .map(|s| s.trim().to_string())
            } else {
                None
            }
        })
        .ok_or_else(|| anyhow::anyhow!("missing Authorization: Bearer <agent token>"))?;
    let v: serde_json::Value = serde_json::from_str(body).context("body must be JSON")?;
    let agent = v["agent"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("agent required"))?
        .to_string();
    if !limiter.allow(&agent) {
        bail!("rate limit: max {RATE_PER_MIN} requests/minute per agent");
    }
    let aid = db::agent_id(conn, &agent)?;
    // Tunnel surface is stricter than local CLI: token is mandatory.
    let stored: Option<String> = conn.query_row(
        "SELECT token_hash FROM agents WHERE id=?1",
        params![aid],
        |r| r.get(0),
    )?;
    let Some(hash) = stored else {
        bail!(
            "agent '{agent}' has no token — connect it first: crewdiary connect add generic --name {agent}"
        );
    };
    if !db::hash_eq(&db::sha256_hex(token.as_bytes()), &hash) {
        let _ = db::log_event(
            conn,
            "tunnel_auth_failed",
            Some(aid),
            None,
            serde_json::json!({"agent": agent}),
        );
        bail!("invalid agent token");
    }
    let kind = v["kind"].as_str().unwrap_or("").to_string();
    let out = crate::mcp::apply_verb(conn, aid, &agent, &v)?;
    db::log_event(
        conn,
        "tunnel_request",
        Some(aid),
        None,
        serde_json::json!({"agent": agent, "kind": kind}),
    )?;
    Ok(out)
}

pub fn guide(port: u16) {
    println!("Cloud agents → crewdiary, safest route 🔒");
    println!();
    println!("crewdiary never opens a public port itself. You relay a");
    println!("loopback webhook through YOUR tunnel, with per-agent tokens.");
    println!();
    println!("1) Connect the cloud agent (gets a token, Ask autonomy, budget cap):");
    println!("     crewdiary connect add generic --name cloud-agent");
    println!("2) Start the loopback webhook:");
    println!("     crewdiary tunnel serve --port {port}");
    println!("3) Relay it with ONE of (your account, your choice):");
    println!("     Cloudflare Tunnel:  cloudflared tunnel --url http://127.0.0.1:{port}");
    println!("     Tailscale Funnel:   tailscale funnel {port}");
    println!("4) Cloud agent POSTs to <tunnel-url>/log with:");
    println!("     Authorization: Bearer <agent token>");
    println!("     {{\"agent\":\"cloud-agent\",\"kind\":\"note\",\"text\":\"did the thing\"}}");
    println!("     kinds: run_start | run_end | decision | note (agent-safe only)");
    println!();
    println!("⚠ Warnings: anyone with the tunnel URL + a leaked token can log");
    println!("  as that agent (never approve/raise budget/delete — those verbs");
    println!("  don't exist here). Rate limit {RATE_PER_MIN}/min/agent, every request");
    println!("  audit-logged. Revoke instantly: crewdiary connect revoke <agent>.");
    println!("  Stop the tunnel when not in use. Full doc: docs/TUNNEL.md");
}

pub fn status(conn: &Connection) -> Result<()> {
    let mut stmt =
        conn.prepare("SELECT name FROM agents WHERE token_hash IS NOT NULL ORDER BY name")?;
    let names = stmt
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    println!("Tunnel webhook: off unless you run `crewdiary tunnel serve` (loopback only).");
    if names.is_empty() {
        println!("No token-connected agents yet — tunnel refuses tokenless agents.");
        println!("Connect one:  crewdiary connect add generic --name cloud-agent");
    } else {
        println!(
            "Agents allowed via tunnel (token required): {}",
            names.join(", ")
        );
    }
    let recent: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM events WHERE kind='tunnel_request'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    println!("Tunnel requests in ledger: {recent} (audit: events kind=tunnel_request)");
    Ok(())
}

/// Read until headers + Content-Length body are complete, with caps
/// (16 KB headers, 64 KB body — dispatch enforces the same body cap).
/// A single read truncates slow/large webhook bodies. None = too big.
pub(crate) fn read_request(stream: &mut std::net::TcpStream) -> Option<String> {
    const MAX_HEADER: usize = 16 * 1024;
    const MAX_BODY: usize = 64 * 1024;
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
        match stream.read(&mut chunk) {
            Ok(0) => return Some(String::from_utf8_lossy(&raw).into_owned()),
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(_) => return Some(String::from_utf8_lossy(&raw).into_owned()),
        }
        if raw.len() > MAX_HEADER + MAX_BODY {
            return None;
        }
    }
}

fn handle_connection(mut stream: std::net::TcpStream, limiter: Arc<Mutex<RateLimiter>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let Some(req) = read_request(&mut stream) else {
        let body = "request too large (64KB max)";
        let _ = write!(
            stream,
            "HTTP/1.1 413 Payload Too Large\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        return;
    };
    let (status, body) = match db::open_db().and_then(|conn| {
        let mut limiter = limiter.lock().unwrap_or_else(|e| e.into_inner());
        dispatch(&conn, &req, &mut limiter)
    }) {
        Ok(msg) => ("200 OK", msg),
        Err(e) => {
            let msg = format!("{e:#}");
            let status = if msg.contains("rate limit") {
                "429 Too Many Requests"
            } else if msg.contains("token") {
                "401 Unauthorized"
            } else {
                "400 Bad Request"
            };
            (status, msg)
        }
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

pub fn serve(port: u16, once: bool) -> Result<()> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", port))
        .with_context(|| format!("binding 127.0.0.1:{port} (port busy?)"))?;
    println!(
        "{} tunnel webhook on http://127.0.0.1:{port}/log (loopback only)",
        paint("32", "🔒")
    );
    println!("Relay with your tunnel:  cloudflared tunnel --url http://127.0.0.1:{port}");
    println!("                         tailscale funnel {port}");
    println!(
        "Token required per agent · {RATE_PER_MIN}/min rate limit · audit-logged · Ctrl-C to stop"
    );
    listener.set_nonblocking(true)?;
    let limiter = Arc::new(Mutex::new(RateLimiter::default()));
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                // Thread per connection: a slow relayed client must
                // not stall other agents' webhook calls.
                let limiter = Arc::clone(&limiter);
                let handle = std::thread::spawn(move || handle_connection(stream, limiter));
                if once {
                    let _ = handle.join();
                    return Ok(());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(e.into()),
        }
    }
}
