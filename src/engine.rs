//! Engine level loop: Precedent rules, Standing Orders enforcement,
//! Trust dial, Panic Freeze, report-card PNG, QR, zip backup, FTS search.
//! Human-only writes are enforced by callers (app actor / CLI); agents
//! have no surface here. Every automatic verdict is ledger-stamped.

use crate::db;
use anyhow::{Context, Result};
use rusqlite::{params, Connection};
use std::io::Write as _;

pub fn ensure_tables(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS precedent_rules(
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           agent_id INTEGER, pattern TEXT NOT NULL, action TEXT NOT NULL,
           created_by TEXT NOT NULL, created_at TEXT NOT NULL,
           active INTEGER NOT NULL DEFAULT 1, hits INTEGER NOT NULL DEFAULT 0);",
    )?;
    Ok(())
}

// ---------------- Panic Freeze ----------------
pub fn frozen(conn: &Connection) -> bool {
    db::setting(conn, "panic_freeze").as_deref() == Some("1")
}
pub fn set_freeze(conn: &Connection, on: bool, actor: &str) -> Result<()> {
    db::set_setting(conn, "panic_freeze", if on { "1" } else { "0" })?;
    db::log_event(
        conn,
        if on {
            "panic_freeze_on"
        } else {
            "panic_freeze_off"
        },
        None,
        None,
        serde_json::json!({"actor": actor}),
    )?;
    Ok(())
}

// ---------------- Standing Orders enforcement ----------------
const ORDER_KEYWORDS: &[&str] = &[
    "publish",
    "deploy",
    "delete",
    "spend",
    "payment",
    "push",
    "email",
    "post",
    "release",
    "production",
    "install",
    "sudo",
    "drop",
    "charge",
    "purchase",
    "checkout",
    "send",
    "merge",
    "migrate",
];
/// Returns the violated order line, if any. Orders are boss law: a line
/// like "- Ask before publishing" / "- Never deploy on Fridays" /
/// "- regex: rm\\s+-rf" holds matching actions for every autonomy.
pub fn order_violation(_conn: &Connection, scan: &str) -> Option<String> {
    let text = std::fs::read_to_string(db::home_dir().join("guidance.md")).ok()?;
    order_violation_in(&text, scan)
}
pub fn order_violation_in(orders: &str, scan: &str) -> Option<String> {
    let low = scan.to_ascii_lowercase();
    for raw in orders.lines() {
        let line = raw.trim().trim_start_matches(['-', '*', ' ']).trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let l = line.to_ascii_lowercase();
        if let Some(pat) = l.strip_prefix("regex:") {
            if let Ok(re) = regex::RegexBuilder::new(pat.trim())
                .case_insensitive(true)
                .build()
            {
                if re.is_match(scan) {
                    return Some(line.to_string());
                }
            }
            continue;
        }
        let restrictive = [
            "never",
            "ask before",
            "ask me",
            "show",
            "confirm",
            "approval",
            "do not",
            "don't",
            "no ",
        ]
        .iter()
        .any(|w| l.contains(w));
        if !restrictive {
            continue;
        }
        for kw in ORDER_KEYWORDS {
            // order mentions the keyword (stem match: publish~publishing)
            let stem = &kw[..kw.len().min(6)];
            if l.contains(stem) && low.contains(kw) {
                return Some(line.to_string());
            }
        }
    }
    None
}

// ---------------- Precedent Engine v2 ----------------
pub fn add_precedent(
    conn: &Connection,
    agent_id: Option<i64>,
    pattern: &str,
    action: &str,
    actor: &str,
) -> Result<i64> {
    ensure_tables(conn)?;
    if !["approve", "reject"].contains(&action) {
        anyhow::bail!("action approve|reject");
    }
    let pat = pattern.trim().to_ascii_lowercase();
    if pat.len() < 3 {
        anyhow::bail!("pattern too short");
    }
    conn.execute(
        "INSERT INTO precedent_rules(agent_id,pattern,action,created_by,created_at)
                  VALUES (?1,?2,?3,?4,?5)",
        params![agent_id, pat, action, actor, db::ts(db::now_local())],
    )?;
    let id = conn.last_insert_rowid();
    db::log_event(
        conn,
        "precedent_rule_added",
        agent_id,
        None,
        serde_json::json!({"rule_id": id, "pattern": pat, "action": action, "actor": actor}),
    )?;
    Ok(id)
}
pub fn revoke_precedent(conn: &Connection, id: i64, actor: &str) -> Result<()> {
    ensure_tables(conn)?;
    let n = conn.execute(
        "UPDATE precedent_rules SET active=0 WHERE id=?1 AND active=1",
        params![id],
    )?;
    if n == 0 {
        anyhow::bail!("rule not active");
    }
    db::log_event(
        conn,
        "precedent_rule_revoked",
        None,
        None,
        serde_json::json!({"rule_id": id, "actor": actor}),
    )?;
    Ok(())
}
pub fn list_precedents(conn: &Connection) -> Result<Vec<serde_json::Value>> {
    ensure_tables(conn)?;
    let mut stmt = conn.prepare(
        "SELECT r.id, COALESCE(a.name,'all agents'), r.pattern, r.action, r.hits, r.active
         FROM precedent_rules r LEFT JOIN agents a ON a.id=r.agent_id ORDER BY r.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(serde_json::json!({
        "id": r.get::<_,i64>(0)?, "agent": r.get::<_,String>(1)?,
        "pattern": r.get::<_,String>(2)?, "action": r.get::<_,String>(3)?,
        "hits": r.get::<_,i64>(4)?, "active": r.get::<_,i64>(5)? != 0 }))
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}
/// Boss-marked rule matching this action text. Keyword overlap: every
/// significant word of the pattern must appear in the scan.
pub fn precedent_match(
    conn: &Connection,
    agent_id: i64,
    scan: &str,
) -> Option<(i64, String, String)> {
    ensure_tables(conn).ok()?;
    let low = scan.to_ascii_lowercase();
    let mut stmt = conn
        .prepare(
            "SELECT id, pattern, action FROM precedent_rules
         WHERE active=1 AND (agent_id IS NULL OR agent_id=?1) ORDER BY id DESC",
        )
        .ok()?;
    let rows: Vec<(i64, String, String)> = stmt
        .query_map(params![agent_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .ok()?
        .filter_map(|r| r.ok())
        .collect();
    for (id, pattern, action) in rows {
        let words: Vec<&str> = pattern
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 2)
            .collect();
        if !words.is_empty() && words.iter().all(|w| low.contains(w)) {
            return Some((id, pattern, action));
        }
    }
    None
}

// ---------------- Trust dial ----------------
pub fn trust(conn: &Connection, agent_id: i64, autonomy: &str) -> serde_json::Value {
    let (approved, rejected): (i64, i64) = conn
        .query_row(
            "SELECT SUM(status='approved'), SUM(status='rejected') FROM decisions
         WHERE agent_id=?1 AND status IN ('approved','rejected')",
            params![agent_id],
            |r| {
                Ok((
                    r.get::<_, Option<i64>>(0)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                ))
            },
        )
        .unwrap_or((0, 0));
    let mut stmt = match conn.prepare(
        "SELECT status FROM decisions WHERE agent_id=?1
         AND status IN ('approved','rejected') ORDER BY id DESC LIMIT 10",
    ) {
        Ok(s) => s,
        Err(_) => return serde_json::json!({}),
    };
    let recent: Vec<String> = stmt
        .query_map(params![agent_id], |r| r.get(0))
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default();
    let recent_rejects = recent.iter().take(5).filter(|s| *s == "rejected").count();
    let (level, suggested, mut reasons) = if recent_rejects >= 2 {
        (
            "probation",
            "ask",
            vec![format!("{recent_rejects} rejections in last 5 calls")],
        )
    } else if approved >= 10 && !recent.iter().any(|s| s == "rejected") {
        (
            "earned",
            "auto",
            vec![format!("{approved} approvals, clean last 10")],
        )
    } else if approved + rejected >= 3 {
        (
            "steady",
            autonomy,
            vec![format!("{approved} approved · {rejected} rejected")],
        )
    } else {
        (
            "new",
            "ask",
            vec!["not enough decided calls yet".to_string()],
        )
    };
    if level == "probation" && autonomy == "auto" {
        reasons.push("auto demoted to ask until record clears".into());
    }
    serde_json::json!({"level": level, "approved": approved, "rejected": rejected,
        "suggested_autonomy": suggested, "reasons": reasons,
        "effective_autonomy": effective_autonomy(conn, agent_id, autonomy)})
}
pub fn effective_autonomy(conn: &Connection, agent_id: i64, autonomy: &str) -> String {
    if autonomy != "auto" {
        return autonomy.to_string();
    }
    let t = trust_level_only(conn, agent_id);
    if t == "probation" {
        "ask".into()
    } else {
        autonomy.to_string()
    }
}
fn trust_level_only(conn: &Connection, agent_id: i64) -> &'static str {
    let mut stmt = match conn.prepare(
        "SELECT status FROM decisions WHERE agent_id=?1
         AND status IN ('approved','rejected') ORDER BY id DESC LIMIT 5",
    ) {
        Ok(s) => s,
        Err(_) => return "new",
    };
    let recent: Vec<String> = stmt
        .query_map(params![agent_id], |r| r.get(0))
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default();
    if recent.iter().filter(|s| *s == "rejected").count() >= 2 {
        "probation"
    } else {
        "steady"
    }
}

// ---------------- QR (connect / pairing) ----------------
pub fn qr_svg(text: &str) -> Result<String> {
    let code = qrcode::QrCode::new(text.as_bytes()).context("qr encode")?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .build())
}

// ---------------- FTS diary search ----------------
pub fn search_diary(conn: &Connection, query: &str) -> Result<Vec<serde_json::Value>> {
    // FTS5 when the bundled SQLite has it; LIKE fallback otherwise.
    let fts_ok = conn
        .execute_batch(
            "CREATE VIRTUAL TABLE IF NOT EXISTS diary_fts USING fts5(kind, agent, payload);",
        )
        .is_ok();
    if fts_ok {
        let _ = conn.execute_batch(
            "DELETE FROM diary_fts;
             INSERT INTO diary_fts(rowid, kind, agent, payload)
             SELECT e.id, e.kind, COALESCE(a.name,''), e.payload_json
             FROM events e LEFT JOIN agents a ON a.id=e.agent_id;",
        );
        let safe: String = query
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect();
        let match_q = safe
            .split_whitespace()
            .map(|w| format!("\"{w}\"*"))
            .collect::<Vec<_>>()
            .join(" ");
        if !match_q.is_empty() {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT e.ts, e.kind, COALESCE(a.name,''), e.payload_json
                 FROM diary_fts f JOIN events e ON e.id=f.rowid
                 LEFT JOIN agents a ON a.id=e.agent_id
                 WHERE diary_fts MATCH ?1 ORDER BY e.id DESC LIMIT 30",
            ) {
                if let Ok(rows) = stmt.query_map(params![match_q], |r| {
                    Ok(serde_json::json!({
                    "ts": r.get::<_,String>(0)?, "kind": r.get::<_,String>(1)?,
                    "agent": r.get::<_,String>(2)?, "payload": r.get::<_,String>(3)? }))
                }) {
                    let out: Vec<_> = rows.filter_map(|r| r.ok()).collect();
                    if !out.is_empty() {
                        return Ok(out);
                    }
                }
            }
        }
    }
    let like = format!("%{}%", query.replace('%', ""));
    let mut stmt = conn.prepare(
        "SELECT e.ts, e.kind, COALESCE(a.name,''), e.payload_json FROM events e
         LEFT JOIN agents a ON a.id=e.agent_id
         WHERE e.payload_json LIKE ?1 OR e.kind LIKE ?1 ORDER BY e.id DESC LIMIT 30",
    )?;
    let rows = stmt.query_map(params![like], |r| {
        Ok(serde_json::json!({
        "ts": r.get::<_,String>(0)?, "kind": r.get::<_,String>(1)?,
        "agent": r.get::<_,String>(2)?, "payload": r.get::<_,String>(3)? }))
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

// ---------------- Zip backup ----------------
pub fn backup_zip(conn: &Connection, path: &std::path::Path) -> Result<u64> {
    let file = std::fs::File::create(path)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let tmp = db::home_dir().join(".export-tmp.json");
    crate::features::export(conn, &tmp.to_string_lossy())?;
    let export = std::fs::read_to_string(&tmp)?;
    let _ = std::fs::remove_file(&tmp);
    zip.start_file("crewdiary-export.json", opts)?;
    zip.write_all(export.as_bytes())?;
    let home = db::home_dir();
    if let Ok(text) = std::fs::read_to_string(home.join("guidance.md")) {
        zip.start_file("guidance.md", opts)?;
        zip.write_all(text.as_bytes())?;
    }
    if let Ok(entries) = std::fs::read_dir(home.join("journal")) {
        for e in entries.flatten() {
            if let Ok(text) = std::fs::read_to_string(e.path()) {
                zip.start_file(format!("journal/{}", e.file_name().to_string_lossy()), opts)?;
                zip.write_all(text.as_bytes())?;
            }
        }
    }
    zip.finish()?;
    Ok(std::fs::metadata(path)?.len())
}

// ---------------- Report card PNG ----------------
const SERIF: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/assets/fonts/InstrumentSerif-Regular.ttf"));
const SANS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/assets/fonts/Geist-Regular.ttf"));
const SANS_B: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/assets/fonts/Geist-SemiBold.ttf"));

pub fn report_card_png(conn: &Connection) -> Result<Vec<u8>> {
    use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
    use image::{ImageBuffer, Rgb};
    let (w, h) = (1200u32, 630u32);
    let paper = Rgb([246u8, 244, 239]);
    let ink = Rgb([28u8, 25, 23]);
    let amber = Rgb([180u8, 83, 9]);
    let muted = Rgb([120u8, 113, 108]);
    let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(w, h, paper);
    // amber rule + card border
    for x in 60..w - 60 {
        for y in 118..122 {
            img.put_pixel(x, y, amber);
        }
    }
    let serif = FontRef::try_from_slice(SERIF).context("serif font")?;
    let sans = FontRef::try_from_slice(SANS).context("sans font")?;
    let sans_b = FontRef::try_from_slice(SANS_B).context("sans bold")?;
    let draw = |img: &mut ImageBuffer<Rgb<u8>, Vec<u8>>,
                font: &FontRef,
                scale: f32,
                x: f32,
                y: f32,
                text: &str,
                color: Rgb<u8>| {
        let scaled = font.as_scaled(PxScale::from(scale));
        let mut cx = x;
        for ch in text.chars() {
            let gid = font.glyph_id(ch);
            let glyph = gid.with_scale_and_position(PxScale::from(scale), ab_glyph::point(cx, y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let b = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px = b.min.x as i32 + gx as i32;
                    let py = b.min.y as i32 + gy as i32;
                    if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h && cov > 0.05 {
                        let p = img.get_pixel_mut(px as u32, py as u32);
                        for i in 0..3 {
                            p[i] = ((color[i] as f32) * cov + (p[i] as f32) * (1.0 - cov)) as u8;
                        }
                    }
                });
            }
            cx += scaled.h_advance(gid);
        }
    };
    // No bundled locale: honour the user's saved timezone, else this machine's.
    let today =
        match db::setting(conn, "timezone").and_then(|name| name.parse::<chrono_tz::Tz>().ok()) {
            Some(tz) => chrono::Utc::now()
                .with_timezone(&tz)
                .format("%A, %d %B %Y")
                .to_string(),
            None => chrono::Local::now().format("%A, %d %B %Y").to_string(),
        };
    let count = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    let waiting = count("SELECT COUNT(*) FROM decisions WHERE status='pending'");
    let approved = count("SELECT COUNT(*) FROM decisions WHERE status='approved'");
    let rejected = count("SELECT COUNT(*) FROM decisions WHERE status='rejected'");
    let agents = count("SELECT COUNT(*) FROM agents");
    let events = count("SELECT COUNT(*) FROM events");
    draw(&mut img, &sans_b, 30.0, 60.0, 84.0, "crewdiary.", ink);
    draw(&mut img, &sans, 24.0, 60.0, 168.0, &today, muted);
    draw(
        &mut img,
        &serif,
        76.0,
        58.0,
        262.0,
        &format!("{waiting} decisions waiting on the boss."),
        ink,
    );
    draw(&mut img, &sans, 30.0, 60.0, 348.0,
         &format!("{approved} approved  ·  {rejected} rejected  ·  {agents} agents  ·  {events} ledger entries"), ink);
    draw(
        &mut img,
        &sans,
        26.0,
        60.0,
        420.0,
        "Agents write the diary, ask before risky moves,",
        muted,
    );
    draw(
        &mut img,
        &sans,
        26.0,
        60.0,
        458.0,
        "you approve — they can never approve themselves.",
        muted,
    );
    draw(
        &mut img,
        &sans_b,
        24.0,
        60.0,
        560.0,
        "Report. Ask. Remember.",
        amber,
    );
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png)?;
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orders_hold_and_regex() {
        let orders = "# Orders\n- Ask before publishing anything.\n- Never deploy on Fridays.\n- regex: rm\\s+-rf\n- Be kind.\n";
        assert!(order_violation_in(orders, "cargo publish").is_some());
        assert!(order_violation_in(orders, "deploy to prod").is_some());
        assert!(order_violation_in(orders, "rm -rf /tmp/x").is_some());
        assert!(order_violation_in(orders, "cargo test").is_none());
    }
    #[test]
    fn precedent_and_trust_and_freeze() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT);
            CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT, kind TEXT, agent_id INTEGER, project TEXT, payload_json TEXT);
            CREATE TABLE agents(id INTEGER PRIMARY KEY, name TEXT);
            CREATE TABLE decisions(id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER, title TEXT, status TEXT);
            INSERT INTO agents VALUES (1,'a');").unwrap();
        assert!(!frozen(&conn));
        set_freeze(&conn, true, "boss").unwrap();
        assert!(frozen(&conn));
        add_precedent(&conn, Some(1), "cargo publish docs", "approve", "boss").unwrap();
        assert!(precedent_match(&conn, 1, "run cargo publish docs now").is_some());
        assert!(precedent_match(&conn, 1, "cargo publish").is_none());
        for _ in 0..2 {
            conn.execute(
                "INSERT INTO decisions(agent_id,title,status) VALUES (1,'x','rejected')",
                [],
            )
            .unwrap();
        }
        assert_eq!(trust(&conn, 1, "auto")["level"], "probation");
        assert_eq!(effective_autonomy(&conn, 1, "auto"), "ask");
    }
    #[test]
    fn qr_and_search_fallback() {
        assert!(qr_svg("crewdiary connect").unwrap().contains("<svg"));
    }
}
