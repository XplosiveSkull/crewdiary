//! Background tracking daemon. Lives in the taskbar era: close the app,
//! close the widget — the daemon keeps watching the ledger, due jobs,
//! budgets and decisions, drafts the journal at day end, and keeps the
//! widget file fresh. Local only: no external network, ever. The optional
//! webhook listens on 127.0.0.1 only and is off unless explicitly enabled.

use crate::db;
use crate::paint;
use anyhow::{bail, Context, Result};
use chrono::Datelike as _;
use rusqlite::{params, Connection};
use std::collections::HashSet;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn pid_file() -> PathBuf {
    db::home_dir().join("daemon.pid")
}
fn log_file() -> PathBuf {
    db::home_dir().join("daemon.log")
}
fn stop_file() -> PathBuf {
    db::home_dir().join("daemon.stop")
}
fn state_file() -> PathBuf {
    db::home_dir().join("daemon.state.json")
}

fn read_pid() -> Option<u32> {
    std::fs::read_to_string(pid_file())
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // /proc on Linux; kill -0 elsewhere on Unix.
        if PathBuf::from(format!("/proc/{pid}")).exists() {
            return true;
        }
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

fn log_line(msg: &str) {
    let line = format!("[{}] {}\n", db::ts(db::now_local()), msg);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file())
    {
        let _ = f.write_all(line.as_bytes());
    }
}

pub fn start(interval: u64, webhook: bool, webhook_port: u16) -> Result<()> {
    if let Some(pid) = read_pid() {
        if alive(pid) {
            println!("{} daemon already running (pid {pid})", paint("32", "●"));
            return Ok(());
        }
    }
    let _ = std::fs::remove_file(stop_file());
    let exe = std::env::current_exe().context("locating crewdiary binary")?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file())?;
    let log_err = log.try_clone()?;
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["daemon", "run", "--interval", &interval.to_string()]);
    if webhook {
        cmd.args(["--webhook", "--webhook-port", &webhook_port.to_string()]);
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(log)
        .stderr(log_err);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0); // survive the terminal/app closing
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(DETACHED_PROCESS);
    }
    let child = cmd.spawn().context("starting daemon")?;
    // Give it a moment to write its pid file, then confirm.
    for _ in 0..20 {
        if read_pid() == Some(child.id()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    println!(
        "{} daemon started (pid {}) — tracking continues even if you close the app/widget",
        paint("32", "●"),
        child.id()
    );
    println!(
        "  widget file: {}",
        db::home_dir().join("widget.html").display()
    );
    println!("  log:         {}", log_file().display());
    if webhook {
        println!(
            "  {} webhook on 127.0.0.1:{webhook_port} (this machine only, token required)",
            paint("33", "⚠")
        );
    }
    println!("  stop:        crewdiary daemon stop");
    Ok(())
}

pub fn stop() -> Result<()> {
    let Some(pid) = read_pid() else {
        println!("daemon is not running");
        return Ok(());
    };
    std::fs::write(stop_file(), "stop")?;
    for _ in 0..50 {
        if !alive(pid) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = std::fs::remove_file(pid_file());
    let _ = std::fs::remove_file(stop_file());
    println!("{} daemon stopped (pid {pid})", paint("32", "✓"));
    Ok(())
}

pub fn status() -> Result<()> {
    match read_pid() {
        Some(pid) if alive(pid) => {
            println!("{} daemon running (pid {pid})", paint("32", "●"));
            if let Ok(state) = std::fs::read_to_string(state_file()) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&state) {
                    println!("  started:   {}", v["started_at"].as_str().unwrap_or("-"));
                    println!("  last tick: {}", v["last_tick"].as_str().unwrap_or("-"));
                    println!(
                        "  webhook:   {}",
                        if v["webhook"].as_bool().unwrap_or(false) {
                            "on (127.0.0.1 only)"
                        } else {
                            "off"
                        }
                    );
                }
            }
            println!("  log: {}", log_file().display());
            if let Ok(log) = std::fs::read_to_string(log_file()) {
                for line in log.lines().rev().take(5).collect::<Vec<_>>().iter().rev() {
                    println!("    {}", db::clean(line));
                }
            }
        }
        Some(pid) => {
            println!("daemon not running (stale pid {pid} — start: crewdiary daemon start)");
        }
        None => println!("daemon not running. Start:  crewdiary daemon start"),
    }
    Ok(())
}

pub fn install_guide() {
    println!(
        "Auto-start the daemon when you log in (pick your OS). The daemon is\n\
         the same binary; it only reads/writes ~/.crewdiary. No network.\n\n\
         ── Linux (systemd user service) ─────────────────────────────\n\
         mkdir -p ~/.config/systemd/user\n\
         cat > ~/.config/systemd/user/crewdiary.service <<'EOF'\n\
         [Unit]\nDescription=crewdiary background tracking\n\
         [Service]\nExecStart=%h/.cargo/bin/crewdiary daemon run\nRestart=on-failure\n\
         [Install]\nWantedBy=default.target\nEOF\n\
         systemctl --user enable --now crewdiary\n\n\
         ── macOS (launchd) ──────────────────────────────────────────\n\
         Save as ~/Library/LaunchAgents/com.crewdiary.daemon.plist with\n\
         ProgramArguments: crewdiary daemon run, RunAtLoad: true,\n\
         KeepAlive: true. Then:\n\
         launchctl load ~/Library/LaunchAgents/com.crewdiary.daemon.plist\n\n\
         ── Windows (Task Scheduler) ─────────────────────────────────\n\
         schtasks /Create /SC ONLOGON /TN crewdiary-daemon \\\n\
           /TR \"crewdiary daemon run\"\n\n\
         Simpler: just run `crewdiary daemon start` — it survives closing\n\
         the terminal, app and widget. Auto-start only adds reboot survival."
    );
}

pub struct State {
    started_at: String,
    alerted: HashSet<String>,
    journal_drafted_for: Option<String>,
}

fn save_state(state: &State, webhook: bool) {
    let v = serde_json::json!({
        "started_at": state.started_at,
        "last_tick": db::ts(db::now_local()),
        "webhook": webhook,
        "alerted": state.alerted.iter().collect::<Vec<_>>(),
        "journal_drafted_for": state.journal_drafted_for,
    });
    let _ = std::fs::write(state_file(), v.to_string());
}

fn load_alerted() -> HashSet<String> {
    std::fs::read_to_string(state_file())
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| {
            v["alerted"].as_array().map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// One tracking pass. Returns human-readable alerts raised this tick.
pub fn tick(conn: &Connection, state: &mut State) -> Result<Vec<String>> {
    let mut alerts = Vec::new();
    let today = db::today();
    let today_s = today.format("%Y-%m-%d").to_string();
    let mut alert = |key: String, msg: String, alerts: &mut Vec<String>| {
        if state.alerted.insert(key) {
            alerts.push(msg);
        }
    };

    // Due recurring jobs.
    {
        let mut stmt = conn.prepare(
            "SELECT j.id, a.name, j.title, j.cadence, j.last_done_date
             FROM jobs j JOIN agents a ON a.id=j.agent_id WHERE j.enabled=1",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (id, agent, title, cadence, last) in rows {
            let due = match last
                .as_deref()
                .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
            {
                None => today,
                Some(d) => match cadence.as_str() {
                    "weekly" => d + chrono::Duration::days(7),
                    "weekdays" => {
                        let mut n = d + chrono::Duration::days(1);
                        while matches!(n.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
                            n += chrono::Duration::days(1);
                        }
                        n
                    }
                    _ => d + chrono::Duration::days(1),
                },
            };
            if due <= today {
                alert(
                    format!("job:{id}:{today_s}"),
                    format!("job due: #{id} {} ({agent})", db::clean_line(&title)),
                    &mut alerts,
                );
            }
        }
    }

    // Budget alerts at 80% and 100%.
    {
        let mut stmt =
            conn.prepare("SELECT id, name, daily_budget_tokens, daily_budget_money FROM agents")?;
        let agents = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<f64>>(3)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (id, name, cap_t, cap_m) in agents {
            let (used_t, used_m) = db::spend_on(conn, id, today)?;
            for (label, used, cap) in [
                ("tokens", used_t as f64, cap_t.map(|c| c as f64)),
                ("money", used_m, cap_m),
            ] {
                if let Some(cap) = cap {
                    if cap > 0.0 {
                        let pct = used / cap * 100.0;
                        if pct >= 100.0 {
                            alert(
                                format!("budget:{id}:{label}:100:{today_s}"),
                                format!("⚠ {name} is OVER {label} budget today ({pct:.0}%)"),
                                &mut alerts,
                            );
                        } else if pct >= 80.0 {
                            alert(
                                format!("budget:{id}:{label}:80:{today_s}"),
                                format!("{name} at {pct:.0}% of {label} budget today"),
                                &mut alerts,
                            );
                        }
                    }
                }
            }
        }
    }

    // High-urgency decisions waiting.
    {
        let mut stmt = conn.prepare(
            "SELECT d.id, a.name, d.title FROM decisions d JOIN agents a ON a.id=d.agent_id
             WHERE d.status='pending' AND d.urgency='high'",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (id, agent, title) in rows {
            alert(
                format!("decision:{id}"),
                format!(
                    "⏳ high-urgency decision #{id} from {agent}: {}",
                    db::clean_line(&title)
                ),
                &mut alerts,
            );
        }
    }

    // Stale runs (>4h still "running" — agent may have died mid-task).
    {
        let cutoff = db::ts(db::now_local() - chrono::Duration::hours(4));
        let mut stmt = conn.prepare(
            "SELECT r.id, a.name, r.title FROM runs r JOIN agents a ON a.id=r.agent_id
             WHERE r.status='running' AND r.started_at < ?1",
        )?;
        let rows = stmt
            .query_map(params![cutoff], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (id, agent, title) in rows {
            alert(
                format!("stale-run:{id}:{today_s}"),
                format!(
                    "run #{id} ({agent}) running >4h: {}",
                    db::clean_line(&title)
                ),
                &mut alerts,
            );
        }
    }

    // Schedule reminders: your items starting within 30 minutes.
    {
        let now = db::now_local();
        let from = now.format("%H:%M").to_string();
        let to = (now + chrono::Duration::minutes(30))
            .format("%H:%M")
            .to_string();
        let mut stmt = conn.prepare(
            "SELECT id, time, title FROM schedule_items
             WHERE date=?1 AND kind='human' AND done=0 AND status!='cancelled'
               AND time IS NOT NULL AND time>=?2 AND time<=?3",
        )?;
        let rows = stmt
            .query_map(params![today_s, from, to], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for (id, time, title) in rows {
            alert(
                format!("reminder:{id}:{today_s}"),
                format!("⏰ {time} — {} (starting soon)", db::clean_line(&title)),
                &mut alerts,
            );
        }
    }

    // Keep linked things fresh (calendar/todo/notes), read-only.
    let _ = crate::connect::link_sync_all(conn);

    // Journal auto-draft: yesterday on catch-up, today after 21:00.
    let hour: u32 = db::now_local()
        .format("%H")
        .to_string()
        .parse()
        .unwrap_or(0);
    let target = if hour >= 21 {
        Some(today)
    } else {
        Some(today - chrono::Duration::days(1))
    };
    if let Some(date) = target {
        let d = date.format("%Y-%m-%d").to_string();
        if state.journal_drafted_for.as_deref() != Some(&d) {
            let status: Option<String> = conn
                .query_row(
                    "SELECT status FROM journal WHERE date=?1",
                    params![d],
                    |r| r.get(0),
                )
                .ok();
            let has_activity: i64 = conn.query_row(
                "SELECT COUNT(*) FROM events WHERE substr(ts,1,10)=?1",
                params![d],
                |r| r.get(0),
            )?;
            if status.is_none() && has_activity > 0 {
                crate::journal::draft(conn, Some(&d))?;
                alerts.push(format!("journal draft written for {d}"));
            }
            state.journal_drafted_for = Some(d);
        }
    }

    // Keep the pinned widget file fresh.
    let report = crate::brief::build(conn)?;
    let widget_path = db::home_dir().join("widget.html");
    std::fs::write(&widget_path, crate::widget::render_widget_html(&report, 30))
        .with_context(|| format!("writing {}", widget_path.display()))?;

    // Alerts also land in the ledger (audit trail), once each.
    for msg in &alerts {
        db::log_event(
            conn,
            "daemon_alert",
            None,
            None,
            serde_json::json!({"message": msg}),
        )?;
    }
    // Prune alert keys older than today to keep state small.
    state
        .alerted
        .retain(|k| k.contains(&today_s) || k.starts_with("decision:"));
    Ok(alerts)
}

pub fn run(interval: u64, webhook: bool, webhook_port: u16) -> Result<()> {
    if interval == 0 {
        bail!("--interval must be at least 1 second");
    }
    if let Some(pid) = read_pid() {
        if alive(pid) && pid != std::process::id() {
            bail!("daemon already running (pid {pid})");
        }
    }
    let _ = std::fs::remove_file(stop_file());
    std::fs::write(pid_file(), std::process::id().to_string())?;
    let mut state = State {
        started_at: db::ts(db::now_local()),
        alerted: load_alerted(),
        journal_drafted_for: None,
    };
    log_line(&format!(
        "daemon started pid {} interval {}s webhook {}",
        std::process::id(),
        interval,
        if webhook { "on (127.0.0.1)" } else { "off" }
    ));
    let limiter = Arc::new(Mutex::new(crate::tunnel::RateLimiter::default()));
    let listener = if webhook {
        Some(
            std::net::TcpListener::bind(("127.0.0.1", webhook_port))
                .with_context(|| format!("binding webhook 127.0.0.1:{webhook_port}"))?,
        )
    } else {
        None
    };
    if let Some(l) = &listener {
        l.set_nonblocking(true)?;
    }
    loop {
        if stop_file().exists() {
            break;
        }
        match db::open_db().and_then(|conn| tick(&conn, &mut state)) {
            Ok(alerts) => {
                for a in alerts {
                    log_line(&a);
                    if let Ok(conn) = db::open_db() {
                        if crate::notify::enabled(&conn) {
                            crate::notify::desktop("crewdiary", &a);
                        }
                    }
                }
            }
            Err(e) => log_line(&format!("tick error: {e:#}")),
        }
        save_state(&state, webhook);
        // Sleep in slices; serve webhook between ticks.
        let slices = interval * 4;
        for _ in 0..slices {
            if stop_file().exists() {
                break;
            }
            if let Some(l) = &listener {
                // Drain every pending connection; each runs on its
                // own thread so a slow client cannot stall the tick
                // loop or other webhook calls.
                loop {
                    match l.accept() {
                        Ok((stream, _)) => {
                            let limiter = Arc::clone(&limiter);
                            std::thread::spawn(move || handle_webhook(stream, limiter));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                        Err(e) => {
                            log_line(&format!("webhook accept error: {e}"));
                            break;
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    log_line("daemon stopped");
    let _ = std::fs::remove_file(pid_file());
    let _ = std::fs::remove_file(stop_file());
    Ok(())
}

/// Loopback webhook for cloud/remote agents relayed by the user.
/// Advanced + off by default: token required (tokenless refused),
/// rate-limited, audit-logged, agent-safe verbs only. Shared with
/// `crewdiary tunnel serve` — see src/tunnel.rs + docs/TUNNEL.md.
fn handle_webhook(
    mut stream: std::net::TcpStream,
    limiter: Arc<Mutex<crate::tunnel::RateLimiter>>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    // Read until headers + Content-Length body complete (caps in
    // tunnel::read_request); a single read truncated slow bodies.
    let Some(req) = crate::tunnel::read_request(&mut stream) else {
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
        crate::tunnel::dispatch(&conn, &req, &mut limiter)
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
