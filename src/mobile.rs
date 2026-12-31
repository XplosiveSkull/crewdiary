//! Phone companion (PWA) + pairing.
//!
//! `crewdiary mobile pair` prints a short-lived 6-digit code (5 min,
//! single use, hashed at rest). `crewdiary mobile serve` serves a
//! phone-width Sky Glass brief; the phone pairs once, gets a device
//! token (hashed, revocable), then reads the brief. Read-only by
//! default: deciding from the phone needs `--allow-decide` at pair
//! time. Loopback by default; `--lan` binds the home network with a
//! loud warning. Installable PWA (manifest + service worker + web
//! notifications while open). True APNs/FCM push needs a hosted relay
//! — documented in docs/MOBILE.md, off by default, not built in.

use crate::{brief, db, paint};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

pub fn pair(conn: &Connection, label: &str, allow_decide: bool) -> Result<()> {
    // 6-digit code from OS entropy.
    let raw = db::new_token("pair");
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let code = format!(
        "{:06}",
        digits[..6.min(digits.len())].parse::<u32>().unwrap_or(0) % 1_000_000
    );
    let expires = db::now_local() + chrono::Duration::minutes(5);
    conn.execute(
        "INSERT INTO pairing_codes(code_hash,label,can_decide,expires_at,created_at)
         VALUES(?1,?2,?3,?4,?5)",
        params![
            db::sha256_hex(code.as_bytes()),
            label,
            allow_decide as i64,
            db::ts(expires),
            db::ts(db::now_local())
        ],
    )?;
    db::log_event(
        conn,
        "mobile_pairing_created",
        None,
        None,
        serde_json::json!({"label": label, "can_decide": allow_decide}),
    )?;
    println!(
        "{} pairing code for '{}':  {}",
        paint("32", "📱"),
        label,
        code
    );
    println!(
        "  Valid 5 minutes, single use. Phone access: {}",
        if allow_decide {
            "read + DECIDE"
        } else {
            "read-only (safest)"
        }
    );
    println!("  1) crewdiary mobile serve --lan      (same Wi-Fi as phone)");
    println!("  2) Open the printed URL on the phone, enter the code.");
    println!("  3) Browser menu → Add to Home Screen (installs the PWA).");
    Ok(())
}

pub fn devices(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT id,label,can_decide,revoked,created_at,last_seen_at FROM devices ORDER BY id",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        println!("No paired phones. Pair one:  crewdiary mobile pair");
    }
    for (id, label, can_decide, revoked, created, seen) in rows {
        println!(
            "  #{} {:<20} {} · paired {} · last seen {}{}",
            id,
            label,
            if can_decide == 1 {
                "read+decide"
            } else {
                "read-only"
            },
            created,
            seen.as_deref().unwrap_or("never"),
            if revoked == 1 { "  [revoked]" } else { "" }
        );
    }
    Ok(())
}

pub fn revoke(conn: &Connection, id: i64) -> Result<()> {
    let n = conn.execute(
        "UPDATE devices SET revoked=1 WHERE id=?1 AND revoked=0",
        params![id],
    )?;
    if n == 0 {
        bail!("no active device #{id}");
    }
    db::log_event(
        conn,
        "mobile_device_revoked",
        None,
        None,
        serde_json::json!({"device_id": id}),
    )?;
    println!(
        "{} device #{} revoked — its token is dead",
        paint("32", "✓"),
        id
    );
    Ok(())
}

struct Device {
    id: i64,
    can_decide: bool,
}

fn device_for_token(conn: &Connection, token: &str) -> Option<Device> {
    let hash = db::sha256_hex(token.trim().as_bytes());
    let row: Option<(i64, String, i64)> = conn
        .query_row(
            "SELECT id, token_hash, CASE WHEN COALESCE(scope,'report')='decide' THEN 1 ELSE can_decide END FROM devices WHERE revoked=0 AND token_hash=?1",
            params![hash],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok();
    row.and_then(|(id, stored, can_decide)| {
        if db::hash_eq(&stored, &hash) {
            let _ = conn.execute(
                "UPDATE devices SET last_seen_at=?1 WHERE id=?2",
                params![db::ts(db::now_local()), id],
            );
            Some(Device {
                id,
                can_decide: can_decide == 1,
            })
        } else {
            None
        }
    })
}

fn redeem_code(conn: &Connection, code: &str) -> Result<String> {
    let hash = db::sha256_hex(code.trim().as_bytes());
    let row: Option<(i64, String, i64, String, String)> = conn
        .query_row(
            "SELECT id,label,can_decide,expires_at,COALESCE(scope,'report') FROM pairing_codes
             WHERE code_hash=?1 AND used=0 ORDER BY id DESC LIMIT 1",
            params![hash],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .ok();
    let (id, label, can_decide, expires, scope) =
        row.ok_or_else(|| anyhow::anyhow!("wrong or already-used pairing code"))?;
    if expires < db::ts(db::now_local()) {
        bail!("pairing code expired — run `crewdiary mobile pair` again");
    }
    let n = conn.execute(
        "UPDATE pairing_codes SET used=1 WHERE id=?1 AND used=0",
        params![id],
    )?;
    if n == 0 {
        bail!("pairing code already used");
    }
    let token = db::new_token("cdp");
    conn.execute(
        "INSERT INTO devices(label,token_hash,can_decide,scope,created_at) VALUES(?1,?2,?3,?4,?5)",
        params![
            label,
            db::sha256_hex(token.as_bytes()),
            can_decide,
            scope,
            db::ts(db::now_local())
        ],
    )?;
    db::log_event(
        conn,
        "mobile_device_paired",
        None,
        None,
        serde_json::json!({"label": label, "can_decide": can_decide == 1}),
    )?;
    Ok(token)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

const MANIFEST: &str = r##"{"name":"crewdiary","short_name":"crewdiary","start_url":"/","display":"standalone","background_color":"#0f0f10","theme_color":"#0f0f10","icons":[{"src":"/icon.svg","sizes":"any","type":"image/svg+xml"}]}"##;
const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><rect x="72" y="72" width="880" height="880" rx="205" fill="#15171d"/><path d="M 428 355 A 160 160 0 1 0 526 604" fill="none" stroke="#f4f6fa" stroke-width="100"/><path d="M 530 352 H 650 C 765 352 848 422 855 498 L 772 498 C 758 462 708 438 650 438 L 530 620 Z" fill="#f4f6fa"/><path d="M 500 672 H 650 C 740 672 812 622 840 548 L 752 532 C 728 564 692 588 650 588 H 585 Z" fill="#f4f6fa"/><circle cx="838" cy="512" r="68" fill="#15171d"/><circle cx="838" cy="512" r="44" fill="#2f8cff"/></svg>"##;
const SW: &str =
    "self.addEventListener('install',e=>self.skipWaiting());self.addEventListener('fetch',e=>{});";

fn page(body: &str) -> String {
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<meta name="theme-color" content="#0f0f10"><link rel="manifest" href="/manifest.json">
<title>crewdiary</title><style>
*{{box-sizing:border-box}}body{{margin:0;font-family:-apple-system,system-ui,sans-serif;color:#fff;
background:#0f0f10;min-height:100dvh;padding:max(20px,env(safe-area-inset-top)) 16px max(40px,env(safe-area-inset-bottom));max-width:560px;margin:auto}}
.card{{background:#17181a;border:1px solid rgba(255,255,255,.09);
border-radius:20px;padding:16px;margin:12px 0;box-shadow:0 8px 30px rgba(0,0,0,.25)}}
h1{{font-size:28px;margin:8px 0 2px}}h2{{font-size:15px;text-transform:uppercase;letter-spacing:.08em;opacity:.85}}
.mut{{opacity:.8;font-size:14px}}.big{{font-size:44px;font-weight:800}}
button{{min-height:48px;background:#f5f5f4;color:#111113;border:0;border-radius:999px;padding:12px 20px;font-weight:700;font-size:16px}}
button.ok{{background:#1e9e4a;color:#fff}}button.no{{background:#e03224;color:#fff}}
input{{font-size:28px;letter-spacing:.3em;text-align:center;width:100%;padding:14px;border-radius:14px;border:0}}
.pill{{display:inline-block;padding:2px 10px;border-radius:999px;background:transparent;border:1.5px solid #ff9f0a;color:#ff9f0a;font-size:12px;font-weight:700}}
li{{margin:8px 0}}
@media(max-width:380px){{h1{{font-size:24px}}.big{{font-size:36px}}}}
</style></head><body>{body}
<script>if('serviceWorker' in navigator){{navigator.serviceWorker.register('/sw.js')}}
if('Notification' in window && Notification.permission==='default'){{Notification.requestPermission()}}
let lastWaiting=null;async function poll(){{try{{const r=await fetch('/api/brief.json');if(!r.ok)return;
const b=await r.json();const w=b.waiting.length;
if(lastWaiting!==null&&w>lastWaiting&&Notification.permission==='granted'){{
new Notification('crewdiary',{{body:w+' decision(s) waiting on you'}});}}
lastWaiting=w;}}catch(e){{}}}}setInterval(poll,30000);poll();</script>
</body></html>"##
    )
}

fn pair_page(msg: &str) -> String {
    page(&format!(
        r##"<h1>crewdiary</h1><p class="mut">Pair this phone with your crew diary.</p>
<div class="card"><p>{}</p><form method="POST" action="/pair">
<input name="code" inputmode="numeric" autocomplete="one-time-code" maxlength="6" placeholder="000000">
<p><button type="submit">Pair phone</button></p></form>
<p class="mut">Code from: <b>crewdiary mobile pair</b> on your computer (5 minutes, single use).</p></div>"##,
        esc(msg)
    ))
}

fn brief_page(conn: &Connection, device: &Device) -> Result<String> {
    let b = brief::build(conn)?;
    let mut waiting = String::new();
    if b.waiting.is_empty() {
        waiting.push_str("<li>All clear — nothing waiting on you.</li>");
    }
    for d in &b.waiting {
        waiting.push_str(&format!(
            "<li><span class=\"pill\">{}</span> <b>{}</b> — {}{}</li>",
            esc(&d.urgency),
            esc(&d.agent),
            esc(&d.title),
            if device.can_decide {
                format!(
                    " <form method=\"POST\" action=\"/api/decide\" style=\"display:inline\">\
                     <input type=\"hidden\" name=\"id\" value=\"{}\">\
                     <button class=\"ok\" name=\"action\" value=\"approve\">Approve</button> \
                     <button class=\"no\" name=\"action\" value=\"reject\">Reject</button></form>",
                    d.id
                )
            } else {
                String::new()
            }
        ));
    }
    let mut today = String::new();
    for t in &b.today {
        today.push_str(&format!(
            "<li>{} {}{}</li>",
            if t.done { "✓" } else { "○" },
            t.time.as_deref().unwrap_or(""),
            esc(&t.title)
        ));
    }
    if today.is_empty() {
        today.push_str("<li>Nothing planned today.</li>");
    }
    let mut boss = String::new();
    for r in &b.boss {
        boss.push_str(&format!(
            "<li><b>{}</b> — {}</li>",
            esc(&r.agent),
            esc(r.doing.as_deref().unwrap_or("idle"))
        ));
    }
    Ok(page(&format!(
        r##"<p class="mut">{}</p><h1>{}</h1>
<div class="card"><div class="big">{}<span style="font-size:18px">/100</span></div>
<p class="mut">Day score · {} day streak · {} waiting</p></div>
<div class="card"><h2>Waiting on you</h2><ul>{}</ul></div>
<div class="card"><h2>Today</h2><ul>{}</ul></div>
<div class="card"><h2>Crew</h2><ul>{}</ul></div>
<p class="mut">Read-only phone{} · refreshes on open · Add to Home Screen to install.</p>"##,
        esc(&b.date),
        esc(&b.greeting),
        b.score,
        b.streak_days,
        b.waiting.len(),
        waiting,
        today,
        boss,
        if device.can_decide {
            " + decide enabled"
        } else {
            ""
        }
    )))
}

fn header(req: &str, name: &str) -> Option<String> {
    req.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        if k.trim().eq_ignore_ascii_case(name) {
            Some(v.trim().to_string())
        } else {
            None
        }
    })
}

fn cookie_token(req: &str) -> Option<String> {
    header(req, "cookie").and_then(|c| {
        c.split(';').find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            if k == "cd_device" {
                Some(v.to_string())
            } else {
                None
            }
        })
    })
}

fn form_field(body: &str, key: &str) -> Option<String> {
    body.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        if k == key {
            Some(v.replace('+', " ").replace("%20", " ").trim().to_string())
        } else {
            None
        }
    })
}

pub struct MobileOpts {
    pub lan: bool,
    pub port: u16,
    pub once: bool,
}

pub fn serve(opts: MobileOpts) -> Result<()> {
    let bind = if opts.lan { "0.0.0.0" } else { "127.0.0.1" };
    let listener = std::net::TcpListener::bind((bind, opts.port))
        .with_context(|| format!("binding {bind}:{} (port busy?)", opts.port))?;
    if opts.lan {
        println!("⚠ LAN mode: anyone on your Wi-Fi can reach the pairing page.");
        println!("  They still need the 6-digit code. Pair, then Ctrl-C and restart without --lan for daily use on this machine.");
        println!("  Phone URL: http://<this-computer-LAN-IP>:{}/", opts.port);
    } else {
        println!(
            "Phone companion at http://127.0.0.1:{}/ (this machine only; --lan for phone on Wi-Fi)",
            opts.port
        );
    }
    println!("Pair first:  crewdiary mobile pair");
    listener.set_nonblocking(true)?;
    // Pairing brute-force guard: max 5 attempts / minute / source.
    let mut attempts: HashMap<String, Vec<Instant>> = HashMap::new();
    loop {
        match listener.accept() {
            Ok((mut stream, addr)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = vec![0u8; 16384];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let mut parts = req.split_whitespace();
                let method = parts.next().unwrap_or("GET").to_string();
                let path = parts
                    .next()
                    .unwrap_or("/")
                    .split('?')
                    .next()
                    .unwrap_or("/")
                    .to_string();
                let body = req
                    .split_once("\r\n\r\n")
                    .map(|(_, b)| b.to_string())
                    .unwrap_or_default();
                let conn = match db::open_db() {
                    Ok(c) => c,
                    Err(e) => {
                        respond(
                            &mut stream,
                            "500 Internal Server Error",
                            "text/plain",
                            &format!("{e:#}"),
                            None,
                        );
                        continue;
                    }
                };
                let token = cookie_token(&req).or_else(|| {
                    header(&req, "authorization")
                        .and_then(|a| a.strip_prefix("Bearer ").map(|s| s.trim().to_string()))
                });
                let device = token.as_deref().and_then(|t| device_for_token(&conn, t));

                match (method.as_str(), path.as_str()) {
                    ("GET", "/manifest.json") => {
                        respond(&mut stream, "200 OK", "application/json", MANIFEST, None)
                    }
                    ("GET", "/icon.svg") => {
                        respond(&mut stream, "200 OK", "image/svg+xml", ICON, None)
                    }
                    ("GET", "/sw.js") => {
                        respond(&mut stream, "200 OK", "text/javascript", SW, None)
                    }
                    ("GET", "/") => match &device {
                        Some(d) => match brief_page(&conn, d) {
                            Ok(html) => respond(
                                &mut stream,
                                "200 OK",
                                "text/html; charset=utf-8",
                                &html,
                                None,
                            ),
                            Err(e) => respond(
                                &mut stream,
                                "500 Internal Server Error",
                                "text/plain",
                                &format!("{e:#}"),
                                None,
                            ),
                        },
                        None => respond(
                            &mut stream,
                            "200 OK",
                            "text/html; charset=utf-8",
                            &pair_page("Enter the pairing code:"),
                            None,
                        ),
                    },
                    ("POST", "/pair") => {
                        let src = addr.ip().to_string();
                        let now = Instant::now();
                        let list = attempts.entry(src).or_default();
                        list.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
                        if list.len() >= 5 {
                            respond(
                                &mut stream,
                                "429 Too Many Requests",
                                "text/html; charset=utf-8",
                                &pair_page("Too many attempts — wait a minute."),
                                None,
                            );
                        } else {
                            list.push(now);
                            let code = form_field(&body, "code").unwrap_or_default();
                            match redeem_code(&conn, &code) {
                                Ok(token) => {
                                    let cookie = format!(
                                        "cd_device={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000"
                                    );
                                    respond(
                                        &mut stream,
                                        "303 See Other",
                                        "text/plain",
                                        "paired",
                                        Some(&cookie),
                                    );
                                }
                                Err(e) => respond(
                                    &mut stream,
                                    "401 Unauthorized",
                                    "text/html; charset=utf-8",
                                    &pair_page(&format!("{e:#}")),
                                    None,
                                ),
                            }
                        }
                    }
                    ("GET", "/api/brief.json") => match &device {
                        Some(_) => match brief::build(&conn) {
                            Ok(b) => respond(
                                &mut stream,
                                "200 OK",
                                "application/json",
                                &serde_json::to_string(&b).unwrap_or_else(|_| "{}".into()),
                                None,
                            ),
                            Err(e) => respond(
                                &mut stream,
                                "500 Internal Server Error",
                                "text/plain",
                                &format!("{e:#}"),
                                None,
                            ),
                        },
                        None => respond(
                            &mut stream,
                            "401 Unauthorized",
                            "text/plain",
                            "pair this phone first",
                            None,
                        ),
                    },
                    ("POST", "/api/decide") => match &device {
                        Some(d) if d.can_decide => {
                            let id: i64 = form_field(&body, "id")
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(0);
                            let action = form_field(&body, "action").unwrap_or_default();
                            let status = match action.as_str() {
                                "approve" => "approved",
                                "reject" => "rejected",
                                _ => "",
                            };
                            if status.is_empty() || id == 0 {
                                respond(
                                    &mut stream,
                                    "400 Bad Request",
                                    "text/plain",
                                    "bad decide request",
                                    None,
                                );
                            } else {
                                let n = conn.execute(
                                    "UPDATE decisions SET status=?1, decided_at=?2, decided_by=?3
                                     WHERE id=?4 AND status='pending'",
                                    params![status, db::ts(db::now_local()), format!("phone#{}", d.id), id],
                                ).unwrap_or(0);
                                if n == 1 {
                                    let _ = db::log_event(
                                        &conn,
                                        "decision_decided",
                                        None,
                                        None,
                                        serde_json::json!({"decision_id": id, "status": status, "actor": format!("phone#{}", d.id)}),
                                    );
                                    respond(
                                        &mut stream,
                                        "303 See Other",
                                        "text/plain",
                                        "decided",
                                        None,
                                    );
                                } else {
                                    respond(
                                        &mut stream,
                                        "409 Conflict",
                                        "text/plain",
                                        "already decided",
                                        None,
                                    );
                                }
                            }
                        }
                        Some(_) => respond(
                            &mut stream,
                            "403 Forbidden",
                            "text/plain",
                            "this phone is read-only (pair with --allow-decide to decide)",
                            None,
                        ),
                        None => respond(
                            &mut stream,
                            "401 Unauthorized",
                            "text/plain",
                            "pair this phone first",
                            None,
                        ),
                    },
                    _ => respond(
                        &mut stream,
                        "404 Not Found",
                        "text/plain",
                        "not found",
                        None,
                    ),
                }
                if opts.once {
                    return Ok(());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if opts.once {
                    // Used by tests: still wait briefly for one request.
                    std::thread::sleep(Duration::from_millis(50));
                } else {
                    std::thread::sleep(Duration::from_millis(120));
                }
            }
            Err(e) => return Err(e.into()),
        }
    }
}

fn respond(
    stream: &mut std::net::TcpStream,
    status: &str,
    ctype: &str,
    body: &str,
    cookie: Option<&str>,
) {
    let location = if status.starts_with("303") {
        "Location: /\r\n"
    } else {
        ""
    };
    let cookie_h = cookie
        .map(|c| format!("Set-Cookie: {c}\r\n"))
        .unwrap_or_default();
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\n{location}{cookie_h}Cache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}
