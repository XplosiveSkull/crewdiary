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
//!
//! Alert hygiene (local only, settings table, no cloud): quiet hours,
//! snooze-until, and a minimum waiting time before a decision may
//! notify; the page dedups by decision id so one decision notifies at
//! most once per phone. WebPush/VAPID lock-screen push is NOT built:
//! it needs ES256 VAPID signing + aes128gcm payload encryption (no
//! such deps in tree; hand-rolling crypto is out) and delivery via
//! Apple/Google push endpoints — a cloud relay this local-first app
//! deliberately avoids. Notifications therefore fire only while the
//! PWA is open (or recently backgrounded, browser permitting).
//!
//! Asymmetric friction: Reject is one tap (optional plain-language
//! reason, stored as the decision answer the agent reads back).
//! Approving a HIGH-urgency decision is deliberate: the server
//! refuses an unconfirmed high approve and returns a confirm page —
//! the two-step is enforced here, not just in page JS.

use crate::{brief, db, paint, setup};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Paired-phone cookie lifetime: 30 days, then re-pair. (Was 1 year:
/// a sniffed LAN token stayed decide-capable far too long.)
pub(crate) const DEVICE_COOKIE_MAX_AGE_SECS: u32 = 30 * 24 * 60 * 60;

/// Loud trusted-network warning for LAN mode. LAN is cleartext HTTP:
/// anyone who can capture Wi-Fi traffic can read the pairing code and
/// the device token. Shown in `mobile pair` output, `mobile serve
/// --lan` output, and on the pairing page itself.
pub(crate) const LAN_WARNING: &str = "TRUSTED NETWORK ONLY: LAN mode is cleartext HTTP (no TLS). \
Anyone on this Wi-Fi who captures traffic can read the pairing code and phone token \
and act as your paired phone for up to 30 days. Use --lan only on Wi-Fi you trust; \
on untrusted Wi-Fi use Tailscale or another VPN instead.";

/// Uniform 0..=999999 from hex entropy (the hex payload of
/// `db::new_token`, which is OS CSPRNG bytes on Unix). Rejection
/// sampling over 32-bit chunks: values at or above the largest
/// multiple of 1,000,000 below 2^32 are discarded, so every code is
/// equally likely — unlike filtering decimal digits out of hex,
/// which biases the distribution. Returns None if every chunk is
/// rejected (caller draws fresh entropy).
fn uniform_pairing_code(hex: &str) -> Option<u32> {
    const LIMIT: u32 = (u32::MAX / 1_000_000) * 1_000_000; // 4,294,000,000
    let bytes = hex.as_bytes();
    for chunk in bytes.chunks(8).filter(|c| c.len() == 8) {
        if let Ok(text) = std::str::from_utf8(chunk) {
            if let Ok(v) = u32::from_str_radix(text, 16) {
                if v < LIMIT {
                    return Some(v % 1_000_000);
                }
            }
        }
    }
    None
}

fn new_pairing_code() -> String {
    // Each token carries 24 CSPRNG bytes (6 chunks); rejection of all
    // six is vanishingly unlikely, but loop rather than fall back to
    // a biased code. Note: on Windows `db::new_token` currently has
    // no OS-entropy path (audit C3, fixed in db.rs separately); the
    // uniformity here holds for whatever entropy the token carries.
    for _ in 0..16 {
        let raw = db::new_token("pair");
        let hex = raw.split('_').nth(1).unwrap_or("");
        if let Some(code) = uniform_pairing_code(hex) {
            return format!("{code:06}");
        }
    }
    // Unreachable in practice; never emit a predictable constant.
    let raw = db::new_token("pair");
    let hex = raw.split('_').nth(1).unwrap_or("0");
    format!(
        "{:06}",
        u64::from_str_radix(&hex[..hex.len().min(12)], 16).unwrap_or(0) % 1_000_000
    )
}

/// Read one HTTP request until headers + Content-Length body are
/// complete (a single read truncates slow/large bodies). Caps:
/// 16 KB headers, 64 KB body. Returns None when a cap is exceeded.
fn read_request(stream: &mut std::net::TcpStream) -> Option<String> {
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

pub fn pair(conn: &Connection, label: &str, allow_decide: bool) -> Result<()> {
    // 6-digit code, uniform over 0..=999999 (rejection sampling).
    let code = new_pairing_code();
    let expires = db::now_local() + chrono::Duration::minutes(5);
    conn.execute(
        "INSERT INTO pairing_codes(code_hash,label,can_decide,scope,expires_at,created_at)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            db::sha256_hex(code.as_bytes()),
            label,
            allow_decide as i64,
            if allow_decide { "decide" } else { "report" },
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
    let host = setup::lan_ip().unwrap_or_else(|| "127.0.0.1".into());
    let url = format!("http://{host}:7880/?code={code}");
    println!(
        "{} Pair '{}' — scan with your phone:",
        paint("32", "📱"),
        label
    );
    match setup::terminal_qr(&url) {
        Ok(qr) => print!("\n{qr}"),
        Err(_) => println!("  (QR unavailable — use the URL + code below)"),
    }
    println!("  URL:  {url}");
    if !setup::is_lan_or_tailscale(&host) {
        println!(
            "  ⚠ That address may not open on your phone. Keep phone and computer \
             on the same Wi-Fi; if the page does not open, ask your agent to \
             find this computer's Wi-Fi address and use it with the same code."
        );
    }
    println!("  Your code:  {code}   (works for 5 minutes, once)");
    println!(
        "  Phone access: {}",
        if allow_decide {
            "read + DECIDE (approve/reject from the phone)"
        } else {
            "report-only (safest) — re-pair with --allow-decide for phone verdicts"
        }
    );
    println!("  1) Keep your phone on the same Wi-Fi as this computer.");
    println!("  2) On this computer, run:  crewdiary mobile serve --lan");
    println!("  3) Scan the QR above with your phone camera. Done.");
    println!("  Tip: browser menu → Add to Home Screen, so it feels like an app.");
    println!(
        "  Private by design: phone talks straight to this computer, nothing goes to a cloud."
    );
    println!("  \u{26a0} {LAN_WARNING}");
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

pub struct Device {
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
/// The locked crewdiary CD icon, byte-for-byte the brand asset.
/// Never redraw or recolor: assets/crewdiary-logo.svg is the single source.
const ICON: &str = include_str!("../assets/crewdiary-logo.svg");
const SW: &str =
    "self.addEventListener('install',e=>self.skipWaiting());self.addEventListener('fetch',e=>{});";

fn page(body: &str) -> String {
    format!(
        r##"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<meta name="theme-color" content="#0f0f10"><link rel="manifest" href="/manifest.json"><link rel="icon" type="image/svg+xml" href="/icon.svg"><link rel="apple-touch-icon" href="/icon.svg">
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
.section{{margin:22px 4px 4px}}
.verdict-card{{padding:20px}}
.vtitle{{font-size:22px;text-transform:none;letter-spacing:0;line-height:1.25;margin:10px 0 8px;opacity:1}}
.ctx{{font-size:16px;line-height:1.5;opacity:.92;white-space:pre-wrap}}
.meta{{margin:0;font-size:13px;opacity:.85}}
form.verdict{{display:flex;gap:12px;margin-top:18px}}
form.verdict button{{flex:1;min-height:60px;font-size:18px;border-radius:16px}}
textarea.note{{width:100%;margin-top:14px;padding:12px;border-radius:14px;border:1px solid rgba(255,255,255,.18);
background:#101112;color:#fff;font-size:16px;font-family:inherit;resize:vertical}}
.settings label{{display:block;margin:12px 0 4px;font-size:14px;opacity:.9}}
.settings input[type=time],.settings input[type=number]{{font-size:18px;letter-spacing:0;text-align:left;
width:auto;padding:10px 12px;background:#101112;color:#fff;border:1px solid rgba(255,255,255,.18)}}
.settings .row{{display:flex;gap:10px;flex-wrap:wrap;align-items:center;margin-top:14px}}
.settings button.small{{min-height:44px;font-size:15px;padding:10px 16px}}
.confirm-card{{border-color:#ff9f0a}}
.result{{border-radius:16px;padding:16px;margin:14px 0;font-weight:700;font-size:16px}}
.result.ok{{background:rgba(30,158,74,.18);border:1px solid #1e9e4a}}
.result.no{{background:rgba(224,50,36,.16);border:1px solid #e03224}}
.allclear{{text-align:center;padding:28px 20px}}
.allclear .big{{color:#1e9e4a}}
@media(max-width:380px){{h1{{font-size:24px}}.big{{font-size:36px}}}}
</style></head><body>{body}
<script>if('serviceWorker' in navigator){{navigator.serviceWorker.register('/sw.js')}}
if('Notification' in window && Notification.permission==='default'){{Notification.requestPermission()}}
/* Alert hygiene: server decides eligibility (quiet hours / snooze /
   min-wait); this page dedups by decision id so the same decision
   never notifies twice on this phone, even across reloads. Ids are
   only marked once actually notified, so a decision suppressed by
   quiet hours can still notify once when quiet hours end. */
function notifiedIds(){{try{{return new Set(JSON.parse(localStorage.getItem('cd_notified')||'[]'))}}catch(e){{return new Set()}}}}
async function poll(){{try{{const r=await fetch('/api/notify.json');if(!r.ok)return;
const b=await r.json();if(!('Notification' in window)||Notification.permission!=='granted')return;
const seen=notifiedIds();let changed=false;
for(const d of b.notify){{const key='decision:'+d.id;if(seen.has(key))continue;
new Notification('crewdiary — decision waiting',{{body:d.title+' ('+d.urgency+')',tag:key}});
seen.add(key);changed=true;}}
if(changed){{try{{localStorage.setItem('cd_notified',JSON.stringify([...seen].slice(-200)))}}catch(e){{}}}}
}}catch(e){{}}}}setInterval(poll,30000);poll();</script>
</body></html>"##
    )
}

fn pair_page(msg: &str) -> String {
    page(&format!(
        r##"<h1>crewdiary</h1><p class="mut">Pair this phone with your crew diary.</p>
<div class="card"><p>{}</p><form method="POST" action="/pair">
<input name="code" inputmode="numeric" autocomplete="one-time-code" maxlength="6" placeholder="000000">
<p><button type="submit">Pair phone</button></p></form>
<p class="mut">Code from: <b>crewdiary mobile pair</b> on your computer (5 minutes, single use).</p></div>
<div class="card confirm-card"><p><b>⚠ Trusted network only.</b> This page is cleartext HTTP (no TLS): anyone on this Wi-Fi who captures traffic can read the pairing code and phone token and act as your paired phone for up to 30 days. Pair only on Wi-Fi you trust; on untrusted Wi-Fi use Tailscale or another VPN instead.</p></div>"##,
        esc(msg)
    ))
}

/// Deny-with-note: plain reason, trimmed, control chars stripped,
/// capped. Empty/whitespace-only is no note. Stored as the decision
/// `answer` — the same field agents read back via inbox/history.
pub(crate) fn parse_note(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let trimmed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(500).collect())
    }
}

pub(crate) fn is_high_urgency(urgency: &str) -> bool {
    urgency.trim().eq_ignore_ascii_case("high")
}

/// Dedup key shared by server payload and page JS (`decision:<id>`).
pub(crate) fn dedup_key(decision_id: i64) -> String {
    format!("decision:{decision_id}")
}

// ---- Alert hygiene settings (settings table, local only) ----

pub(crate) const KEY_QUIET_START: &str = "mobile.quiet_start";
pub(crate) const KEY_QUIET_END: &str = "mobile.quiet_end";
pub(crate) const KEY_SNOOZE_UNTIL: &str = "mobile.snooze_until";
pub(crate) const KEY_NOTIFY_MIN_MINUTES: &str = "mobile.notify_min_minutes";

/// "HH:MM" -> minutes since midnight. None for anything else.
pub(crate) fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Quiet window [start, end) in minutes; wraps midnight when
/// start > end (e.g. 22:00-07:00). start == end means off.
pub(crate) fn in_quiet_hours(now_min: u32, start: u32, end: u32) -> bool {
    if start == end {
        false
    } else if start < end {
        now_min >= start && now_min < end
    } else {
        now_min >= start || now_min < end
    }
}

/// Snooze is a `db::ts` timestamp string; lexicographic compare is
/// chronological for that fixed format. Empty/garbage = not snoozed
/// only when it sorts before now — validate shape first.
pub(crate) fn is_snoozed(now_ts: &str, snooze_until: Option<&str>) -> bool {
    match snooze_until {
        Some(until) if until.len() == 19 => now_ts < until,
        _ => false,
    }
}

/// A decision may notify only once it has waited at least
/// `min_minutes` (0 = immediately). Unparseable created_at fails
/// open (notify) rather than silently swallowing an alert forever.
pub(crate) fn waited_long_enough(created_at: &str, now_ts: &str, min_minutes: i64) -> bool {
    if min_minutes <= 0 {
        return true;
    }
    let fmt = "%Y-%m-%d %H:%M:%S";
    match (
        chrono::NaiveDateTime::parse_from_str(created_at, fmt),
        chrono::NaiveDateTime::parse_from_str(now_ts, fmt),
    ) {
        (Ok(created), Ok(now)) => (now - created).num_minutes() >= min_minutes,
        _ => true,
    }
}

pub(crate) struct AlertSettings {
    pub quiet_start: String,
    pub quiet_end: String,
    pub snooze_until: String,
    pub notify_min_minutes: i64,
}

pub(crate) fn alert_settings(conn: &Connection) -> AlertSettings {
    AlertSettings {
        quiet_start: db::setting(conn, KEY_QUIET_START).unwrap_or_default(),
        quiet_end: db::setting(conn, KEY_QUIET_END).unwrap_or_default(),
        snooze_until: db::setting(conn, KEY_SNOOZE_UNTIL).unwrap_or_default(),
        notify_min_minutes: db::setting(conn, KEY_NOTIFY_MIN_MINUTES)
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
            .clamp(0, 1440),
    }
}

/// Why notifications are currently suppressed, if they are.
pub(crate) fn suppression_reason(
    s: &AlertSettings,
    now: chrono::DateTime<chrono::Local>,
) -> Option<&'static str> {
    if is_snoozed(&db::ts(now), Some(&s.snooze_until)) {
        return Some("snoozed");
    }
    if let (Some(start), Some(end)) = (parse_hm(&s.quiet_start), parse_hm(&s.quiet_end)) {
        use chrono::Timelike;
        if in_quiet_hours(now.hour() * 60 + now.minute(), start, end) {
            return Some("quiet-hours");
        }
    }
    None
}

/// Decisions eligible to notify right now (pending, waited long
/// enough, not suppressed). Page JS dedups by `key`.
fn notify_payload(conn: &Connection) -> Result<serde_json::Value> {
    let s = alert_settings(conn);
    let now = db::now_local();
    if let Some(reason) = suppression_reason(&s, now) {
        return Ok(serde_json::json!({"notify": [], "suppressed": reason}));
    }
    let now_ts = db::ts(now);
    let mut stmt = conn.prepare(
        "SELECT id,title,urgency,created_at FROM decisions WHERE status='pending' ORDER BY id",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let notify: Vec<_> = rows
        .into_iter()
        .filter(|(_, _, _, created)| waited_long_enough(created, &now_ts, s.notify_min_minutes))
        .map(|(id, title, urgency, _)| {
            serde_json::json!({"id": id, "key": dedup_key(id), "title": title, "urgency": urgency})
        })
        .collect();
    Ok(serde_json::json!({"notify": notify, "suppressed": null}))
}

/// Save alert settings from the phone form. Any paired phone may set
/// these (they govern alerts, not verdicts); unpaired/agent callers
/// have no route here. Invalid values are refused, not stored.
fn save_alert_settings(conn: &Connection, body: &str) -> Result<()> {
    if let Some(snooze) = form_field(body, "snooze_hours") {
        if snooze == "clear" {
            db::set_setting(conn, KEY_SNOOZE_UNTIL, "")?;
        } else {
            let hours: i64 = snooze.parse().map_err(|_| anyhow::anyhow!("bad snooze"))?;
            if !(1..=72).contains(&hours) {
                bail!("snooze must be 1-72 hours");
            }
            let until = db::now_local() + chrono::Duration::hours(hours);
            db::set_setting(conn, KEY_SNOOZE_UNTIL, &db::ts(until))?;
        }
        return Ok(());
    }
    let start = form_field(body, "quiet_start").unwrap_or_default();
    let end = form_field(body, "quiet_end").unwrap_or_default();
    for v in [&start, &end] {
        if !v.is_empty() && parse_hm(v).is_none() {
            bail!("quiet hours must be HH:MM");
        }
    }
    if start.is_empty() != end.is_empty() {
        bail!("set both quiet-hours start and end, or neither");
    }
    let min_minutes: i64 = form_field(body, "notify_min_minutes")
        .unwrap_or_else(|| "0".into())
        .parse()
        .map_err(|_| anyhow::anyhow!("minimum wait must be a number of minutes"))?;
    if !(0..=1440).contains(&min_minutes) {
        bail!("minimum wait must be 0-1440 minutes");
    }
    db::set_setting(conn, KEY_QUIET_START, &start)?;
    db::set_setting(conn, KEY_QUIET_END, &end)?;
    db::set_setting(conn, KEY_NOTIFY_MIN_MINUTES, &min_minutes.to_string())?;
    Ok(())
}

/// Phone verdict: the human boss decides from a paired phone.
/// Report-only devices are refused here (not just hidden in UI) —
/// agents have no path to this function at all. Asymmetric friction:
/// reject is one tap and may carry a reason note; approving a
/// high-urgency decision needs `confirmed` (second deliberate tap),
/// enforced server-side so page JS cannot bypass it.
pub fn decide_from_phone(
    conn: &Connection,
    device: &Device,
    id: i64,
    action: &str,
    note: Option<&str>,
    confirmed: bool,
) -> Result<&'static str> {
    if !device.can_decide {
        bail!("this phone is report-only (pair with --allow-decide to decide)");
    }
    let status = match action {
        "approve" => "approved",
        "reject" => "rejected",
        _ => bail!("bad decide request"),
    };
    if id == 0 {
        bail!("bad decide request");
    }
    let (cur_status, urgency): (String, String) = conn
        .query_row(
            "SELECT status, urgency FROM decisions WHERE id=?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|_| anyhow::anyhow!("already decided"))?;
    if cur_status != "pending" {
        bail!("already decided");
    }
    if status == "approved" && is_high_urgency(&urgency) && !confirmed {
        bail!("confirm-required: high-urgency approve needs a second deliberate tap");
    }
    // The note is the deny reason; an approve never records one, so a
    // stale field cannot masquerade as an approval condition.
    let answer = if status == "rejected" {
        parse_note(note)
    } else {
        None
    };
    let n = conn.execute(
        "UPDATE decisions SET status=?1, answer=?2, decided_at=?3, decided_by=?4
         WHERE id=?5 AND status='pending'",
        params![
            status,
            answer,
            db::ts(db::now_local()),
            format!("phone#{}", device.id),
            id
        ],
    )?;
    if n == 0 {
        bail!("already decided");
    }
    db::log_event(
        conn,
        "decision_decided",
        None,
        None,
        serde_json::json!({"decision_id": id, "status": status, "answer": answer,
                           "actor": format!("phone#{}", device.id), "via": "phone"}),
    )?;
    Ok(status)
}

/// Second step for a high-urgency approve: plain page, big deliberate
/// confirm, easy way back. The note (if typed) rides along hidden.
fn confirm_page(conn: &Connection, id: i64, note: Option<&str>) -> String {
    let (title, context, agent): (String, String, String) = conn
        .query_row(
            "SELECT d.title, d.context, COALESCE(a.name,'agent') FROM decisions d
             LEFT JOIN agents a ON a.id=d.agent_id WHERE d.id=?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap_or_else(|_| (format!("Decision #{id}"), String::new(), "agent".into()));
    page(&format!(
        "<h1>Approve this?</h1>\
         <div class=\"card verdict-card confirm-card\">\
         <p class=\"meta\"><span class=\"pill\">high</span> {} · decision #{}</p>\
         <h2 class=\"vtitle\">{}</h2><p class=\"ctx\">{}</p>\
         <p class=\"mut\">High urgency, so approving takes a second deliberate tap. \
         Rejecting never does.</p>\
         <form method=\"POST\" action=\"/api/decide\" class=\"verdict\">\
         <input type=\"hidden\" name=\"id\" value=\"{}\">\
         <input type=\"hidden\" name=\"action\" value=\"approve\">\
         <input type=\"hidden\" name=\"confirm\" value=\"1\">\
         <input type=\"hidden\" name=\"note\" value=\"{}\">\
         <button class=\"ok\" type=\"submit\">✓ Yes, approve</button></form>\
         <p><a href=\"/\" style=\"color:#fff\">← Back, not yet</a></p></div>",
        esc(&agent),
        id,
        esc(&title),
        esc(&context),
        id,
        esc(note.unwrap_or(""))
    ))
}

fn brief_page_result(
    conn: &Connection,
    device: &Device,
    result: Option<(&str, i64)>,
) -> Result<String> {
    let b = brief::build(conn)?;
    let banner = match result {
        Some(("approved", id)) => format!(
            "<div class=\"result ok\">✓ Approved — decision #{id} recorded in the diary.</div>"
        ),
        Some(("rejected", id)) => {
            let note: Option<String> = conn
                .query_row(
                    "SELECT answer FROM decisions WHERE id=?1",
                    params![id],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            match parse_note(note.as_deref()) {
                Some(n) => format!(
                    "<div class=\"result no\">✕ Rejected — decision #{id} recorded in the diary.<br>Reason sent to your agent: {}</div>",
                    esc(&n)
                ),
                None => format!(
                    "<div class=\"result no\">✕ Rejected — decision #{id} recorded in the diary.</div>"
                ),
            }
        }
        _ => String::new(),
    };
    let mut waiting = String::new();
    if b.waiting.is_empty() {
        waiting.push_str(
            "<div class=\"card allclear\"><div class=\"big\">✓</div>\
             <h2>All clear</h2><p class=\"mut\">Nothing waiting on you. \
             Your crew is working; risky moves will stop here for your verdict.</p></div>",
        );
    }
    for d in &b.waiting {
        let options = if d.options.is_empty() {
            String::new()
        } else {
            format!(
                "<p class=\"mut\">Options: {}</p>",
                esc(&d.options.join(" · "))
            )
        };
        let actions = if device.can_decide {
            // Deny easy (one tap, optional reason); high-urgency
            // approve gets a server-enforced confirm step.
            let approve_label = if is_high_urgency(&d.urgency) {
                "✓ Approve…"
            } else {
                "✓ Approve"
            };
            format!(
                "<form method=\"POST\" action=\"/api/decide\">\
                 <input type=\"hidden\" name=\"id\" value=\"{}\">\
                 <textarea class=\"note\" name=\"note\" rows=\"2\" maxlength=\"500\" \
                 placeholder=\"Reason if rejecting (optional) — your agent will read this\"></textarea>\
                 <div class=\"verdict\" style=\"display:flex;gap:12px;margin-top:14px\">\
                 <button class=\"ok\" style=\"flex:1;min-height:60px;font-size:18px;border-radius:16px\" \
                 name=\"action\" value=\"approve\">{}</button>\
                 <button class=\"no\" style=\"flex:1;min-height:60px;font-size:18px;border-radius:16px\" \
                 name=\"action\" value=\"reject\">✕ Reject</button></div></form>",
                d.id, approve_label
            )
        } else {
            "<p class=\"mut\">Report-only phone — decide on your computer, \
             or re-pair with --allow-decide.</p>"
                .to_string()
        };
        let countdown = crate::ledger::expiry_countdown(d.expires_at.as_deref())
            .map(|c| format!(" · ⏳ {}", esc(&c)))
            .unwrap_or_default();
        let proof_line = d
            .proof_status
            .as_ref()
            .map(|ps| format!("<p class=\"mut\">Proof: {}</p>", esc(ps)))
            .unwrap_or_default();
        waiting.push_str(&format!(
            "<div class=\"card verdict-card\">\
             <p class=\"meta\"><span class=\"pill\">{}</span> {} · waiting {}{}</p>\
             <h2 class=\"vtitle\">{}</h2><p class=\"ctx\">{}</p>{}{}{}</div>",
            esc(&d.urgency),
            esc(&d.agent),
            esc(&d.waiting),
            countdown,
            esc(&d.title),
            esc(&d.context),
            options,
            proof_line,
            actions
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
    let alerts = alert_settings(conn);
    let suppressed = suppression_reason(&alerts, db::now_local());
    let alert_state = match suppressed {
        Some("snoozed") => format!(
            "Snoozed until {} — no phone alerts.",
            esc(&alerts.snooze_until)
        ),
        Some(_) => "Quiet hours are on right now — no phone alerts.".to_string(),
        None => "Alerts on (while this app is open; each decision alerts once).".to_string(),
    };
    let settings_card = format!(
        "<div class=\"card settings\"><h2>Phone alerts</h2><p class=\"mut\">{}</p>\
         <form method=\"POST\" action=\"/api/settings\">\
         <label>Quiet hours from</label><input type=\"time\" name=\"quiet_start\" value=\"{}\">\
         <label>until</label><input type=\"time\" name=\"quiet_end\" value=\"{}\">\
         <label>Only alert after a decision has waited (minutes, 0 = right away)</label>\
         <input type=\"number\" name=\"notify_min_minutes\" min=\"0\" max=\"1440\" value=\"{}\">\
         <div class=\"row\"><button class=\"small\" type=\"submit\">Save alert settings</button></div></form>\
         <form method=\"POST\" action=\"/api/settings\"><div class=\"row\">\
         <span class=\"mut\">Snooze alerts:</span>\
         <button class=\"small\" name=\"snooze_hours\" value=\"1\">1h</button>\
         <button class=\"small\" name=\"snooze_hours\" value=\"4\">4h</button>\
         <button class=\"small\" name=\"snooze_hours\" value=\"8\">8h</button>\
         <button class=\"small\" name=\"snooze_hours\" value=\"clear\">Wake</button>\
         </div></form>\
         <p class=\"mut\">Stored on this computer only. No cloud push: alerts fire while \
         the app is open, so a locked phone stays quiet until you open it.</p></div>",
        alert_state,
        esc(&alerts.quiet_start),
        esc(&alerts.quiet_end),
        alerts.notify_min_minutes
    );
    Ok(page(&format!(
        r##"<p class="mut">{}</p><h1>{}</h1>{}
<h2 class="section">Waiting on you ({})</h2>{}
<div class="card"><div class="big">{}<span style="font-size:18px">/100</span></div>
<p class="mut">Day score · {} day streak</p></div>
<div class="card"><h2>Today</h2><ul>{}</ul></div>
<div class="card"><h2>Crew</h2><ul>{}</ul></div>
{}
<p class="mut">{} phone · LAN/Tailscale only, no cloud · Add to Home Screen to install.</p>"##,
        esc(&b.date),
        esc(&b.greeting),
        banner,
        b.waiting.len(),
        waiting,
        b.score,
        b.streak_days,
        today,
        boss,
        settings_card,
        if device.can_decide {
            "Verdict"
        } else {
            "Report-only"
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

/// application/x-www-form-urlencoded decoding (notes carry
/// punctuation/unicode, so %XX must really decode). Invalid escapes
/// pass through literally; invalid UTF-8 is lossy, never a panic.
pub(crate) fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn form_field(body: &str, key: &str) -> Option<String> {
    body.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        if url_decode(k) == key {
            Some(url_decode(v).trim().to_string())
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
        println!("  ⚠ {LAN_WARNING}");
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
    let attempts: Arc<Mutex<HashMap<String, Vec<Instant>>>> = Arc::new(Mutex::new(HashMap::new()));
    loop {
        match listener.accept() {
            Ok((stream, addr)) => {
                // Thread per connection: one slow phone cannot stall
                // verdicts for everyone else. Each thread opens its
                // own DB connection (WAL + busy timeout).
                let attempts = Arc::clone(&attempts);
                let handle = std::thread::spawn(move || handle_connection(stream, addr, attempts));
                if opts.once {
                    let _ = handle.join();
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

fn handle_connection(
    mut stream: std::net::TcpStream,
    addr: std::net::SocketAddr,
    attempts: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let Some(req) = read_request(&mut stream) else {
        respond(
            &mut stream,
            "413 Payload Too Large",
            "text/plain",
            "request too large",
            None,
        );
        return;
    };
    let mut parts = req.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let raw_path = parts.next().unwrap_or("/").to_string();
    let path = raw_path.split('?').next().unwrap_or("/").to_string();
    let query = raw_path.split('?').nth(1).unwrap_or("").to_string();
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
            return;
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
        ("GET", "/icon.svg") => respond(&mut stream, "200 OK", "image/svg+xml", ICON, None),
        ("GET", "/sw.js") => respond(&mut stream, "200 OK", "text/javascript", SW, None),
        ("GET", "/") => match &device {
            Some(d) => match brief_page_result(
                &conn,
                d,
                match (
                    form_field(&query, "decided"),
                    form_field(&query, "id").and_then(|v| v.parse::<i64>().ok()),
                ) {
                    (Some(st), Some(id)) if st == "approved" || st == "rejected" => Some((
                        if st == "approved" {
                            "approved"
                        } else {
                            "rejected"
                        },
                        id,
                    )),
                    _ => None,
                },
            ) {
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
            let allowed = {
                let mut map = attempts.lock().unwrap_or_else(|e| e.into_inner());
                let list = map.entry(src).or_default();
                list.retain(|t| now.duration_since(*t) < Duration::from_secs(60));
                if list.len() >= 5 {
                    false
                } else {
                    list.push(now);
                    true
                }
            };
            if !allowed {
                respond(
                    &mut stream,
                    "429 Too Many Requests",
                    "text/html; charset=utf-8",
                    &pair_page("Too many attempts — wait a minute."),
                    None,
                );
            } else {
                let code = form_field(&body, "code").unwrap_or_default();
                match redeem_code(&conn, &code) {
                    Ok(token) => {
                        let cookie = format!(
                        "cd_device={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={DEVICE_COOKIE_MAX_AGE_SECS}"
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
        ("GET", "/api/notify.json") => match &device {
            Some(_) => match notify_payload(&conn) {
                Ok(v) => respond(
                    &mut stream,
                    "200 OK",
                    "application/json",
                    &v.to_string(),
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
        ("POST", "/api/settings") => match &device {
            Some(_) => match save_alert_settings(&conn, &body) {
                Ok(()) => respond_loc(&mut stream, "/"),
                Err(e) => respond(
                    &mut stream,
                    "400 Bad Request",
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
            Some(d) => {
                let id: i64 = form_field(&body, "id")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let action = form_field(&body, "action").unwrap_or_default();
                let note = form_field(&body, "note");
                let confirmed = form_field(&body, "confirm").as_deref() == Some("1");
                match decide_from_phone(&conn, d, id, &action, note.as_deref(), confirmed) {
                    Ok(status) => respond_loc(&mut stream, &format!("/?decided={status}&id={id}")),
                    Err(e) => {
                        let msg = format!("{e:#}");
                        if msg.starts_with("confirm-required") {
                            // Asymmetric friction, step 2.
                            let html = confirm_page(&conn, id, note.as_deref());
                            respond(
                                &mut stream,
                                "200 OK",
                                "text/html; charset=utf-8",
                                &html,
                                None,
                            );
                        } else {
                            let code = if msg.contains("report-only") {
                                "403 Forbidden"
                            } else if msg.contains("already decided") {
                                "409 Conflict"
                            } else {
                                "400 Bad Request"
                            };
                            respond(&mut stream, code, "text/plain", &msg, None);
                        }
                    }
                }
            }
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
}

fn respond_loc(stream: &mut std::net::TcpStream, location: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 303 See Other\r\nLocation: {location}\r\nContent-Length: 0\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n"
    );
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL,
             kind TEXT NOT NULL, agent_id INTEGER, project TEXT,
             payload_json TEXT NOT NULL DEFAULT '{}', prev_hash TEXT, entry_hash TEXT);
             CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE agents(id INTEGER PRIMARY KEY, name TEXT);
             CREATE TABLE decisions(id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER NOT NULL,
             title TEXT NOT NULL, context TEXT NOT NULL DEFAULT '',
             urgency TEXT NOT NULL DEFAULT 'normal', status TEXT NOT NULL DEFAULT 'pending',
             answer TEXT, created_at TEXT NOT NULL, decided_at TEXT, decided_by TEXT);",
        )
        .unwrap();
        conn
    }

    fn add_decision(conn: &Connection, urgency: &str, created_at: &str) -> i64 {
        conn.execute(
            "INSERT INTO decisions(agent_id,title,urgency,created_at) VALUES(1,'Ship it?',?1,?2)",
            params![urgency, created_at],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    #[test]
    fn pairing_code_is_uniform_rejection_sampled() {
        // 0x00000000 -> 000000; max accepted value maps below 1e6.
        assert_eq!(uniform_pairing_code("00000000"), Some(0));
        assert_eq!(uniform_pairing_code("000f423f"), Some(999_999)); // 999999
                                                                     // 4,294,000,000 = 0xFFF0_... is at the limit: rejected, next
                                                                     // chunk is used instead of a biased modulo.
        let at_limit = format!("{:08x}{:08x}", 4_294_000_000u32, 42u32);
        assert_eq!(uniform_pairing_code(&at_limit), Some(42));
        // All chunks rejected -> None (caller redraws).
        let all_bad = format!("{:08x}", u32::MAX).repeat(6);
        assert_eq!(uniform_pairing_code(&all_bad), None);
        assert_eq!(uniform_pairing_code(""), None);
        let code = new_pairing_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn device_cookie_lives_30_days_and_lan_warning_is_loud() {
        assert_eq!(DEVICE_COOKIE_MAX_AGE_SECS, 2_592_000);
        for needle in ["cleartext HTTP", "Tailscale", "untrusted Wi-Fi", "30 days"] {
            assert!(LAN_WARNING.contains(needle), "warning missing {needle}");
            assert!(
                pair_page("x").contains(needle),
                "pair page missing {needle}"
            );
        }
    }

    #[test]
    fn note_parsing_trims_caps_and_rejects_empty() {
        assert_eq!(parse_note(None), None);
        assert_eq!(parse_note(Some("   \n\t ")), None);
        assert_eq!(
            parse_note(Some("  too   risky\n now ")).as_deref(),
            Some("too risky now")
        );
        assert_eq!(parse_note(Some(&"x".repeat(900))).unwrap().len(), 500);
    }

    #[test]
    fn form_decoding_handles_notes() {
        assert_eq!(url_decode("too+risky%21+%E2%9C%93"), "too risky! ✓");
        assert_eq!(url_decode("100%zz"), "100%zz");
        assert_eq!(
            form_field("id=3&note=wait%20for%20QA%2C+please", "note").as_deref(),
            Some("wait for QA, please")
        );
    }

    #[test]
    fn quiet_hours_wrap_and_off() {
        let (s, e) = (parse_hm("22:00").unwrap(), parse_hm("07:00").unwrap());
        assert!(in_quiet_hours(parse_hm("23:30").unwrap(), s, e));
        assert!(in_quiet_hours(parse_hm("06:59").unwrap(), s, e));
        assert!(!in_quiet_hours(parse_hm("07:00").unwrap(), s, e));
        assert!(!in_quiet_hours(parse_hm("12:00").unwrap(), s, e));
        let (s, e) = (parse_hm("09:00").unwrap(), parse_hm("17:00").unwrap());
        assert!(in_quiet_hours(parse_hm("09:00").unwrap(), s, e));
        assert!(!in_quiet_hours(parse_hm("17:00").unwrap(), s, e));
        assert!(!in_quiet_hours(600, 600, 600)); // start == end = off
        assert_eq!(parse_hm("24:00"), None);
        assert_eq!(parse_hm("9:00"), None);
        assert_eq!(parse_hm(""), None);
    }

    #[test]
    fn snooze_and_min_wait() {
        assert!(is_snoozed(
            "2027-01-01 10:00:00",
            Some("2027-01-01 11:00:00")
        ));
        assert!(!is_snoozed(
            "2027-01-01 11:00:00",
            Some("2027-01-01 11:00:00")
        ));
        assert!(!is_snoozed("2027-01-01 10:00:00", Some("")));
        assert!(!is_snoozed("2027-01-01 10:00:00", None));
        assert!(waited_long_enough(
            "2027-01-01 10:00:00",
            "2027-01-01 10:05:00",
            5
        ));
        assert!(!waited_long_enough(
            "2027-01-01 10:00:00",
            "2027-01-01 10:04:59",
            5
        ));
        assert!(waited_long_enough(
            "2027-01-01 10:00:00",
            "2027-01-01 10:00:00",
            0
        ));
    }

    #[test]
    fn dedup_key_is_stable_per_decision() {
        assert_eq!(dedup_key(42), "decision:42");
        assert_ne!(dedup_key(42), dedup_key(43));
    }

    #[test]
    fn deny_with_note_records_answer_and_actor() {
        let conn = test_conn();
        let id = add_decision(&conn, "high", "2027-01-01 10:00:00");
        let phone = Device {
            id: 7,
            can_decide: true,
        };
        // Reject stays one tap even at high urgency.
        let st =
            decide_from_phone(&conn, &phone, id, "reject", Some(" wait for QA "), false).unwrap();
        assert_eq!(st, "rejected");
        let (status, answer, by): (String, Option<String>, Option<String>) = conn
            .query_row(
                "SELECT status,answer,decided_by FROM decisions WHERE id=?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(status, "rejected");
        assert_eq!(answer.as_deref(), Some("wait for QA"));
        assert_eq!(by.as_deref(), Some("phone#7"));
        let payload: String = conn
            .query_row(
                "SELECT payload_json FROM events ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(payload.contains("\"actor\":\"phone#7\""), "{payload}");
        assert!(payload.contains("wait for QA"), "{payload}");
    }

    #[test]
    fn high_approve_needs_confirm_normal_does_not() {
        let conn = test_conn();
        let phone = Device {
            id: 1,
            can_decide: true,
        };
        let high = add_decision(&conn, "high", "2027-01-01 10:00:00");
        let err = decide_from_phone(&conn, &phone, high, "approve", None, false).unwrap_err();
        assert!(format!("{err:#}").starts_with("confirm-required"));
        // Still pending after the refused tap.
        let st: String = conn
            .query_row(
                "SELECT status FROM decisions WHERE id=?1",
                params![high],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(st, "pending");
        assert_eq!(
            decide_from_phone(&conn, &phone, high, "approve", Some("ignored"), true).unwrap(),
            "approved"
        );
        // Approve never records the note field.
        let answer: Option<String> = conn
            .query_row(
                "SELECT answer FROM decisions WHERE id=?1",
                params![high],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(answer, None);
        let normal = add_decision(&conn, "normal", "2027-01-01 10:00:00");
        assert_eq!(
            decide_from_phone(&conn, &phone, normal, "approve", None, false).unwrap(),
            "approved"
        );
    }

    #[test]
    fn report_only_cannot_decide() {
        let conn = test_conn();
        let id = add_decision(&conn, "normal", "2027-01-01 10:00:00");
        let phone = Device {
            id: 2,
            can_decide: false,
        };
        assert!(decide_from_phone(&conn, &phone, id, "reject", Some("no"), true).is_err());
        assert!(decide_from_phone(&conn, &phone, id, "approve", None, true).is_err());
    }

    #[test]
    fn settings_round_trip_and_validation() {
        let conn = test_conn();
        save_alert_settings(
            &conn,
            "quiet_start=22%3A00&quiet_end=07%3A00&notify_min_minutes=10",
        )
        .unwrap();
        let s = alert_settings(&conn);
        assert_eq!(s.quiet_start, "22:00");
        assert_eq!(s.quiet_end, "07:00");
        assert_eq!(s.notify_min_minutes, 10);
        assert!(
            save_alert_settings(&conn, "quiet_start=22%3A00&quiet_end=&notify_min_minutes=0")
                .is_err()
        );
        assert!(
            save_alert_settings(&conn, "quiet_start=&quiet_end=&notify_min_minutes=9999").is_err()
        );
        save_alert_settings(&conn, "snooze_hours=4").unwrap();
        assert!(is_snoozed(
            &db::ts(db::now_local()),
            Some(&alert_settings(&conn).snooze_until)
        ));
        save_alert_settings(&conn, "snooze_hours=clear").unwrap();
        assert!(!is_snoozed(
            &db::ts(db::now_local()),
            Some(&alert_settings(&conn).snooze_until)
        ));
    }

    #[test]
    fn notify_payload_respects_snooze_and_min_wait() {
        let conn = test_conn();
        add_decision(&conn, "normal", "2020-01-01 00:00:00");
        let v = notify_payload(&conn).unwrap();
        assert_eq!(v["notify"].as_array().unwrap().len(), 1);
        assert_eq!(v["notify"][0]["key"], "decision:1");
        // Fresh decision + 60m min-wait: only the old one notifies.
        add_decision(&conn, "normal", &db::ts(db::now_local()));
        db::set_setting(&conn, KEY_NOTIFY_MIN_MINUTES, "60").unwrap();
        let v = notify_payload(&conn).unwrap();
        assert_eq!(v["notify"].as_array().unwrap().len(), 1);
        // Snooze suppresses everything, with a reason.
        save_alert_settings(&conn, "snooze_hours=1").unwrap();
        let v = notify_payload(&conn).unwrap();
        assert_eq!(v["notify"].as_array().unwrap().len(), 0);
        assert_eq!(v["suppressed"], "snoozed");
    }
}
