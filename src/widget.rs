//! Live widget mode: crewdiary pinned on the taskbar / home screen.
//!
//! Three surfaces, all local-first (zero network unless `--serve` is
//! explicitly asked for, and then loopback only):
//! - `crewdiary widget` — one compact Sky Glass card as a single HTML file
//!   with `<meta http-equiv="refresh">`, sized for a small app-mode browser
//!   window / desktop-widget embed (Rainmeter, Übersicht, Conky, ...).
//! - `crewdiary widget --watch` — keeps regenerating that file so the
//!   pinned card stays live; `--serve` instead serves it on 127.0.0.1.
//! - `crewdiary widget --term` — compact ANSI live view for a small
//!   terminal / tmux pane beside the taskbar. `q` quits.
//!
//! Agent text is untrusted: HTML goes through `esc`, terminal text through
//! `db::clean` (strips ANSI/control), same as the dashboard and brief.

use crate::brief::{self, Brief};
use crate::db;
use crate::paint;
use anyhow::{bail, Context, Result};
use rusqlite::Connection;
use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::Duration;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn trunc(s: &str, max: usize) -> String {
    let clean = db::clean(s);
    if clean.chars().count() <= max {
        clean
    } else {
        let cut: String = clean.chars().take(max.saturating_sub(1)).collect();
        format!("{cut}…")
    }
}

/// Compact Sky Glass widget card. `refresh_secs` > 0 adds a meta refresh so
/// a pinned window reloads itself; pair it with `--watch`/`--serve`, which
/// regenerate the data behind it.
pub fn render_widget_html(b: &Brief, refresh_secs: u64) -> String {
    let refresh = if refresh_secs > 0 {
        format!("<meta http-equiv=\"refresh\" content=\"{refresh_secs}\">")
    } else {
        String::new()
    };
    let ring = 2.0 * std::f64::consts::PI * 26.0;
    let ring_off = ring * (1.0 - b.score.clamp(0, 100) as f64 / 100.0);

    let waiting = if b.waiting.is_empty() {
        "<div class=\"clear\">🌤️ All clear — crew unblocked</div>".to_string()
    } else {
        let top = &b.waiting[0];
        let pill = match top.urgency.as_str() {
            "high" => "<span class=\"pill red\">● Needs you</span>",
            "low" => "<span class=\"pill dim\">Low</span>",
            _ => "<span class=\"pill amber\">Needs you</span>",
        };
        let more = if b.waiting.len() > 1 {
            format!(
                "<div class=\"muted\">+{} more in inbox</div>",
                b.waiting.len() - 1
            )
        } else {
            String::new()
        };
        format!(
            "<div class=\"row\"><strong>{n} waiting</strong>{pill}</div>\
             <div class=\"top\">#{id} {title}</div>\
             <div class=\"muted\">{agent} · waiting {waiting}</div>{more}",
            n = b.waiting.len(),
            pill = pill,
            id = top.id,
            title = esc(&trunc(&top.title, 64)),
            agent = esc(&trunc(&top.agent, 24)),
            waiting = esc(&top.waiting),
            more = more,
        )
    };

    let running = if b.running.is_empty() {
        "<div class=\"muted\">No agents running</div>".to_string()
    } else {
        b.running
            .iter()
            .take(3)
            .map(|r| {
                format!(
                    "<div class=\"line\"><span class=\"dot\"></span>{} — {} <span class=\"muted\">({})</span></div>",
                    esc(&trunc(&r.agent, 18)),
                    esc(&trunc(&r.title, 34)),
                    esc(&r.elapsed),
                )
            })
            .collect::<Vec<_>>()
            .join("")
    };

    let open_today: Vec<_> = b.today.iter().filter(|p| !p.done).collect();
    let done_today = b.today.len() - open_today.len();
    let today = if b.today.is_empty() {
        "<div class=\"muted\">Nothing planned — <code>crewdiary dump \"…\"</code></div>".to_string()
    } else if open_today.is_empty() {
        format!(
            "<div class=\"clear\">✓ Plan closed ({done_today}/{})</div>",
            b.today.len()
        )
    } else {
        let mut s = String::new();
        for p in open_today.iter().take(3) {
            s.push_str(&format!(
                "<div class=\"line\">○ {} {}</div>",
                esc(p.time.as_deref().unwrap_or("--:--")),
                esc(&trunc(&p.title, 40)),
            ));
        }
        s.push_str(&format!(
            "<div class=\"muted\">{done_today}/{} done</div>",
            b.today.len()
        ));
        s
    };

    let reminders = if b.reminders.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = b
            .reminders
            .iter()
            .map(|r| {
                format!(
                    "<div class=\"line\">⏰ {} {}</div>",
                    esc(r.time.as_deref().unwrap_or("--:--")),
                    esc(&trunc(&r.title, 40))
                )
            })
            .collect();
        format!(
            "<section><h2>Coming up for you</h2>{}</section>",
            lines.join("")
        )
    };
    let boss = if b.boss.is_empty() {
        String::new()
    } else {
        let lines: Vec<String> = b
            .boss
            .iter()
            .take(4)
            .map(|row| {
                let state = if row.doing.is_some() {
                    "▶ working"
                } else if row.waiting_on_you > 0 {
                    "⏳ waiting on you"
                } else if row.blocked > 0 {
                    "⛔ blocked"
                } else {
                    "resting"
                };
                format!(
                    "<div class=\"line\">{} · {} · {} open</div>",
                    esc(&trunc(&row.agent, 18)),
                    state,
                    row.open_tasks
                )
            })
            .collect();
        format!("<section><h2>Boss view</h2>{}</section>", lines.join(""))
    };

    format!(
        r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
{refresh}
<title>crewdiary widget</title>
<style>
  *{{box-sizing:border-box;margin:0}}
  body{{font-family:-apple-system,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif;
    min-height:100vh;display:grid;place-items:center;padding:10px;color:#fff;
    background:linear-gradient(165deg,#123a6d 0%,#1d6fb8 46%,#7ec3ee 100%)}}
  body::before{{content:"";position:fixed;inset:auto -20% -35% -20%;height:70%;
    background:radial-gradient(closest-side,rgba(255,138,42,.85),rgba(255,138,42,0) 72%);
    pointer-events:none}}
  .card{{position:relative;width:min(360px,100%);border-radius:22px;padding:18px;
    background:rgba(255,255,255,.16);border:1px solid rgba(255,255,255,.35);
    box-shadow:0 18px 44px rgba(6,32,64,.38);backdrop-filter:blur(14px);
    -webkit-backdrop-filter:blur(14px)}}
  .head{{display:flex;align-items:center;gap:14px}}
  .ring{{position:relative;width:64px;height:64px;flex:none}}
  .ring svg{{transform:rotate(-90deg)}}
  .ring .pct{{position:absolute;inset:0;display:grid;place-items:center;
    font-weight:700;font-size:17px;font-variant-numeric:tabular-nums}}
  h1{{font-size:17px;letter-spacing:-.01em}}
  .date{{opacity:.82;font-size:12.5px;margin-top:2px}}
  .streak{{font-size:12.5px;margin-top:4px}}
  section{{margin-top:14px;padding-top:12px;border-top:1px solid rgba(255,255,255,.28)}}
  h2{{font-size:11px;letter-spacing:.14em;text-transform:uppercase;opacity:.85;margin-bottom:7px}}
  .row{{display:flex;align-items:center;gap:8px}}
  .top{{font-weight:600;margin:5px 0 2px;line-height:1.35}}
  .line{{line-height:1.45;font-size:14px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
  .muted{{opacity:.82;font-size:12.5px;margin-top:3px}}
  .clear{{font-weight:600}}
  .dot{{display:inline-block;width:8px;height:8px;border-radius:50%;
    background:#4ade80;margin-right:7px;box-shadow:0 0 8px #4ade80}}
  .pill{{font-size:11px;font-weight:700;padding:2px 8px;border-radius:999px}}
  .pill.amber{{background:rgba(251,191,36,.9);color:#451a03}}
  .pill.red{{background:rgba(248,113,113,.95);color:#450a0a}}
  .pill.dim{{background:rgba(255,255,255,.3)}}
  code{{font-family:ui-monospace,Consolas,monospace;font-size:12px}}
  .foot{{margin-top:14px;font-size:11.5px;opacity:.75;display:flex;justify-content:space-between}}
  @media (prefers-reduced-motion:reduce){{*{{transition:none!important}}}}
</style></head><body>
<main class="card">
  <div class="head">
    <div class="ring"><svg width="64" height="64" viewBox="0 0 64 64">
      <circle cx="32" cy="32" r="26" fill="none" stroke="rgba(255,255,255,.3)" stroke-width="7"/>
      <circle cx="32" cy="32" r="26" fill="none" stroke="#ffb454" stroke-width="7"
        stroke-linecap="round" stroke-dasharray="{ring:.1}" stroke-dashoffset="{ring_off:.1}"/>
    </svg><div class="pct">{score}%</div></div>
    <div><h1>{greeting}</h1><div class="date">{date} · Day score</div>
    <div class="streak">🔥 {streak} day streak</div></div>
  </div>
  {reminders}
  <section><h2>Waiting on you</h2>{waiting}</section>
  {boss}
  <section><h2>Running now ({running_n})</h2>{running}</section>
  <section><h2>Today</h2>{today}</section>
  <div class="foot"><span>crewdiary</span><span>live · refresh {refresh_secs}s</span></div>
</main></body></html>
"##,
        refresh = refresh,
        ring = ring,
        ring_off = ring_off,
        score = b.score,
        greeting = esc(&b.greeting),
        date = esc(&b.date),
        streak = b.streak_days,
        waiting = waiting,
        reminders = reminders,
        boss = boss,
        running_n = b.running.len(),
        running = running,
        today = today,
        refresh_secs = refresh_secs,
    )
}

/// Compact terminal widget frame (no trailing clear codes; caller frames it).
pub fn render_widget_term(b: &Brief) -> String {
    let mut s = String::new();
    s.push_str(&format!(
        "{}  {}\n",
        paint("1", &format!("◉ crewdiary · {}", b.greeting)),
        paint("2", &b.date)
    ));
    s.push_str(&format!(
        "   Day score {}%  ·  🔥 {} day streak\n",
        b.score, b.streak_days
    ));
    if !b.reminders.is_empty() {
        s.push_str(&format!("\n{}\n", paint("1", "◆ ⏰ COMING UP FOR YOU")));
        for r in &b.reminders {
            s.push_str(&format!(
                "   {} {}\n",
                r.time.as_deref().unwrap_or("--:--"),
                trunc(&r.title, 48)
            ));
        }
    }
    s.push_str(&format!(
        "\n{}\n",
        paint("1", &format!("◆ WAITING ({})", b.waiting.len()))
    ));
    if b.waiting.is_empty() {
        s.push_str("   🌤️ All clear — crew unblocked\n");
    } else {
        let top = &b.waiting[0];
        s.push_str(&format!(
            "   #{} {} — {} (waiting {})\n",
            top.id,
            paint("1", &trunc(&top.title, 52)),
            trunc(&top.agent, 20),
            top.waiting
        ));
        if b.waiting.len() > 1 {
            s.push_str(&format!(
                "   +{} more:  crewdiary inbox\n",
                b.waiting.len() - 1
            ));
        }
    }
    s.push_str(&format!(
        "\n{}\n",
        paint("1", &format!("◆ RUNNING ({})", b.running.len()))
    ));
    if b.running.is_empty() {
        s.push_str("   No agents running\n");
    } else {
        for r in b.running.iter().take(3) {
            s.push_str(&format!(
                "   ● {} — {} ({})\n",
                trunc(&r.agent, 18),
                trunc(&r.title, 36),
                r.elapsed
            ));
        }
    }
    let open: Vec<_> = b.today.iter().filter(|p| !p.done).collect();
    s.push_str(&format!(
        "\n{}\n",
        paint(
            "1",
            &format!(
                "◆ TODAY ({}/{} done)",
                b.today.len() - open.len(),
                b.today.len()
            )
        )
    ));
    if b.today.is_empty() {
        s.push_str("   Nothing planned\n");
    } else if open.is_empty() {
        s.push_str("   ✓ Plan closed\n");
    } else {
        for p in open.iter().take(3) {
            s.push_str(&format!(
                "   ○ {} {}\n",
                p.time.as_deref().unwrap_or("--:--"),
                trunc(&p.title, 48)
            ));
        }
    }
    s
}

fn write_widget(conn: &Connection, out: &str, refresh_secs: u64) -> Result<()> {
    let report = brief::build(conn)?;
    std::fs::write(out, render_widget_html(&report, refresh_secs))
        .with_context(|| format!("writing {out}"))?;
    Ok(())
}

/// Spawn a thread forwarding stdin bytes; `q` (or Ctrl-C byte) quits.
/// In a canonical-mode terminal the byte arrives after Enter; we try
/// `stty raw` on Unix so `q` alone works, and restore on drop.
struct RawGuard(Option<String>);
impl Drop for RawGuard {
    fn drop(&mut self) {
        if let Some(saved) = &self.0 {
            let _ = std::process::Command::new("stty")
                .arg(saved)
                .stdin(std::process::Stdio::inherit())
                .status();
        }
    }
}

fn try_raw_terminal() -> RawGuard {
    #[cfg(unix)]
    {
        if std::io::IsTerminal::is_terminal(&std::io::stdin()) {
            if let Ok(out) = std::process::Command::new("stty")
                .arg("-g")
                .stdin(std::process::Stdio::inherit())
                .output()
            {
                let saved = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !saved.is_empty()
                    && std::process::Command::new("stty")
                        .args(["raw", "-echo"])
                        .stdin(std::process::Stdio::inherit())
                        .status()
                        .map(|s| s.success())
                        .unwrap_or(false)
                {
                    return RawGuard(Some(saved));
                }
            }
        }
    }
    RawGuard(None)
}

fn key_channel() -> mpsc::Receiver<u8> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stdin = std::io::stdin().lock();
        let mut buf = [0u8; 1];
        while stdin.read(&mut buf).map(|n| n == 1).unwrap_or(false) {
            if tx.send(buf[0]).is_err() {
                break;
            }
        }
    });
    rx
}

fn quit_pressed(rx: &mpsc::Receiver<u8>) -> bool {
    while let Ok(k) = rx.try_recv() {
        if k == b'q' || k == b'Q' || k == 3 {
            return true;
        }
    }
    false
}

pub struct WidgetOpts {
    pub out: String,
    pub watch: bool,
    pub serve: bool,
    pub port: u16,
    pub term: bool,
    pub once: bool,
    pub interval: u64,
}

pub fn run(conn: &Connection, opts: WidgetOpts) -> Result<()> {
    if opts.interval == 0 {
        bail!("--interval must be at least 1 second");
    }
    if opts.term {
        return run_term(conn, &opts);
    }
    if opts.serve {
        return run_serve(conn, &opts);
    }
    write_widget(conn, &opts.out, opts.interval)?;
    println!("Widget written: {}", opts.out);
    println!(
        "Pin it live: open it in a small browser app window — it refreshes itself every {}s.",
        opts.interval
    );
    println!(
        "Keep the data behind it live:  crewdiary widget --watch --out {}",
        opts.out
    );
    println!("Pinning guides (Windows/macOS/Linux):  docs/WIDGET.md");
    if !opts.watch {
        return Ok(());
    }
    println!(
        "Watching — regenerating {} every {}s. q or Ctrl-C to stop.",
        opts.out, opts.interval
    );
    let keys = key_channel();
    loop {
        // Sleep in slices so `q` feels instant.
        for _ in 0..opts.interval * 4 {
            if quit_pressed(&keys) {
                println!("\nWidget watch stopped.");
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        write_widget(conn, &opts.out, opts.interval)?;
    }
}

fn run_term(conn: &Connection, opts: &WidgetOpts) -> Result<()> {
    if opts.once {
        print!("{}", render_widget_term(&brief::build(conn)?));
        return Ok(());
    }
    let _raw = try_raw_terminal();
    let keys = key_channel();
    let mut stdout = std::io::stdout().lock();
    loop {
        let frame = render_widget_term(&brief::build(conn)?);
        // Home cursor + clear screen, draw, footer. \r\n for raw mode.
        let body = frame.replace('\n', "\r\n");
        write!(
            stdout,
            "\x1b[H\x1b[2J{body}\r\n{}",
            paint(
                "2",
                &format!("live · refresh {}s · q to quit", opts.interval)
            )
        )?;
        stdout.flush()?;
        for _ in 0..opts.interval * 4 {
            if quit_pressed(&keys) {
                write!(stdout, "\r\n")?;
                stdout.flush()?;
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
}

/// Opt-in localhost server: the ONLY network crewdiary ever opens, and only
/// on 127.0.0.1 when the user passes `--serve`. Read-only widget page.
fn run_serve(conn: &Connection, opts: &WidgetOpts) -> Result<()> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", opts.port))
        .with_context(|| format!("binding 127.0.0.1:{} (port busy?)", opts.port))?;
    println!(
        "Widget live at http://127.0.0.1:{}/  (this machine only)",
        opts.port
    );
    println!("Pin that URL in a small browser app window. q or Ctrl-C to stop.");
    listener.set_nonblocking(true)?;
    let keys = key_channel();
    loop {
        if quit_pressed(&keys) {
            println!("\nWidget server stopped.");
            return Ok(());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 1024];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/");
                let (status, body) = if path == "/" || path.starts_with("/?") {
                    let report = brief::build(conn)?;
                    ("200 OK", render_widget_html(&report, opts.interval))
                } else {
                    ("404 Not Found", "crewdiary widget lives at /\n".to_string())
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\n\
                     Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(e) => return Err(e.into()),
        }
    }
}
