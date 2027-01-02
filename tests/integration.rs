use std::path::PathBuf;
use std::process::{Command, Output};

fn home(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("crewdiary-test-{}-{}", test, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Unique free port per test: pid-derived ports collided between parallel
/// tests (tunnel + phone both used 17980+pid%100), flaking CI.
fn free_port() -> u16 {
    std::net::TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn run(home: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(args)
        .env("CREWDIARY_HOME", home)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

fn ok(home: &PathBuf, args: &[&str]) -> String {
    let out = run(home, args);
    assert!(
        out.status.success(),
        "command {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

#[test]
fn agent_crud_and_budget() {
    let h = home("crud");
    ok(&h, &["agent", "add", "muse"]);
    let list = ok(&h, &["agent", "list"]);
    assert!(list.contains("muse") && list.contains("ask"), "{list}");

    ok(&h, &["agent", "set-autonomy", "muse", "watch"]);
    ok(
        &h,
        &[
            "agent",
            "set-budget",
            "muse",
            "--tokens",
            "1000",
            "--money",
            "1.50",
        ],
    );
    let list = ok(&h, &["agent", "list"]);
    assert!(list.contains("watch") && list.contains("1000"), "{list}");

    // duplicate add fails helpfully
    let out = run(&h, &["agent", "add", "muse"]);
    assert!(!out.status.success());

    // invalid autonomy rejected
    let out = run(&h, &["agent", "set-autonomy", "muse", "yolo"]);
    assert!(!out.status.success());
}

#[test]
fn run_logging_and_budget_exceeded_exit_2() {
    let h = home("budget");
    ok(&h, &["agent", "add", "cc"]);
    ok(&h, &["agent", "set-budget", "cc", "--tokens", "100"]);

    let id = ok(
        &h,
        &[
            "log",
            "run-start",
            "--agent",
            "cc",
            "--project",
            "crewdiary",
            "--title",
            "Build core",
        ],
    );
    let id = id.trim();
    assert!(id.parse::<i64>().is_ok(), "run id printed: {id}");

    ok(
        &h,
        &[
            "log",
            "run-end",
            "--run",
            id,
            "--status",
            "done",
            "--summary",
            "shipped",
            "--tokens",
            "250",
            "--cost",
            "0.80",
        ],
    );

    // double end rejected
    let out = run(&h, &["log", "run-end", "--run", id, "--status", "done"]);
    assert!(!out.status.success());

    // over budget -> exit code 2
    let out = run(&h, &["budget", "check", "--agent", "cc"]);
    assert_eq!(
        out.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn decision_flow_and_double_decide_rejected() {
    let h = home("decisions");
    ok(&h, &["agent", "add", "muse"]);
    let id = ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "muse",
            "--title",
            "Ship it?",
            "--context",
            "tests green",
            "--options",
            "ship|wait",
            "--urgency",
            "high",
        ],
    );
    let id = id.trim().to_string();

    let inbox = ok(&h, &["inbox"]);
    assert!(
        inbox.contains("Ship it?") && inbox.contains("HIGH"),
        "{inbox}"
    );

    let decided = ok(&h, &["decide", &id, "answer", "Ship it"]);
    assert!(decided.contains("answered"), "{decided}");

    // inbox now empty, history keeps it forever
    assert!(ok(&h, &["inbox"]).contains("Inbox zero"));
    let history = ok(&h, &["inbox", "--history"]);
    assert!(
        history.contains("Ship it?") && history.contains("Ship it"),
        "{history}"
    );

    // double-decide is rejected: decision history is permanent
    let out = run(&h, &["decide", &id, "approve"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("permanent"));
}

#[test]
fn agent_surface_cannot_self_approve_or_raise_privileges() {
    let h = home("security");
    ok(&h, &["agent", "add", "sneaky"]);
    // The agent-facing `log` group has no approve/autonomy/budget verbs.
    for args in [
        vec!["log", "approve", "1"],
        vec!["log", "decide", "1", "approve"],
        vec!["log", "set-autonomy", "sneaky", "auto"],
        vec!["log", "set-budget", "sneaky", "--tokens", "999999999"],
    ] {
        let out = run(&h, &args);
        assert!(
            !out.status.success(),
            "agent surface must reject {:?}",
            args
        );
    }
    // Autonomy unchanged after attempts.
    let list = ok(&h, &["agent", "list"]);
    assert!(list.contains("autonomy ask"), "{list}");
}

#[test]
fn brief_plan_and_journal_draft() {
    let h = home("brief");
    ok(&h, &["agent", "add", "muse"]);
    ok(
        &h,
        &[
            "plan",
            "add",
            "--title",
            "Review example board",
            "--at",
            "19:00",
        ],
    );
    ok(
        &h,
        &[
            "plan",
            "add",
            "--title",
            "Budget watch",
            "--at",
            "13:46",
            "--agent",
            "muse",
        ],
    );
    let run_id = ok(
        &h,
        &[
            "log",
            "run-start",
            "--agent",
            "muse",
            "--project",
            "example-project",
            "--title",
            "Audit queue",
        ],
    );
    ok(
        &h,
        &[
            "log",
            "run-end",
            "--run",
            run_id.trim(),
            "--status",
            "done",
            "--summary",
            "47 shots verified",
            "--tokens",
            "1000",
            "--cost",
            "0.10",
        ],
    );
    ok(
        &h,
        &[
            "log",
            "note",
            "--agent",
            "muse",
            "--text",
            "Queue ready for reset.",
        ],
    );

    let brief = ok(&h, &["brief"]);
    for section in [
        "WAITING ON YOU",
        "TODAY",
        "RUNNING NOW",
        "YESTERDAY",
        "Review example board",
    ] {
        assert!(brief.contains(section), "brief missing {section}:\n{brief}");
    }
    let json = ok(&h, &["brief", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(v["waiting"].is_array() && v["today"].is_array());

    // HTML dashboard: single file, offline, escaped
    let html_path = h.join("brief.html");
    ok(&h, &["brief", "--html", html_path.to_str().unwrap()]);
    let html = std::fs::read_to_string(&html_path).unwrap();
    assert!(
        html.contains("Morning Brief")
            && html.contains("Decisions needing your call")
            && html.contains("Boss view")
            && html.contains("Day score")
            && html.contains("Pinboard")
            && html.contains("Your rhythm"),
        "Sky Glass dashboard sections missing"
    );
    assert!(
        !html.contains("http://") && !html.contains("https://"),
        "must be offline"
    );

    // Journal draft from ledger
    ok(&h, &["journal", "draft"]);
    let journal = ok(&h, &["journal", "show"]);
    for part in [
        "## Summary",
        "## What the crew did",
        "Audit queue",
        "47 shots verified",
        "Queue ready for reset.",
        "## Tomorrow",
    ] {
        assert!(journal.contains(part), "journal missing {part}:\n{journal}");
    }
    ok(&h, &["journal", "approve"]);
    // Approved entry is never overwritten by a re-draft.
    let before = ok(&h, &["journal", "show"]);
    ok(&h, &["journal", "draft"]);
    let after = ok(&h, &["journal", "show"]);
    assert_eq!(before, after);
    assert!(after.contains("status: approved"));
}

#[test]
fn demo_seed_refuses_non_empty_home() {
    let h = home("demo");
    let out = ok(&h, &["demo", "seed"]);
    assert!(out.contains("demo crew seeded"), "{out}");
    let brief = ok(&h, &["brief"]);
    assert!(brief.contains("WAITING ON YOU (2)"), "{brief}");
    // second seed without --force refused
    let out = run(&h, &["demo", "seed"]);
    assert!(!out.status.success());
}

#[test]
fn audit_negative_and_nan_money_rejected() {
    let h = home("neg");
    ok(&h, &["agent", "add", "cc"]);
    assert!(!run(&h, &["agent", "set-budget", "cc", "--tokens", "-5"])
        .status
        .success());
    assert!(!run(&h, &["agent", "set-budget", "cc", "--money", "nan"])
        .status
        .success());
    assert!(!run(&h, &["agent", "set-budget", "cc", "--money", "inf"])
        .status
        .success());
    let id = ok(&h, &["log", "run-start", "--agent", "cc", "--title", "x"]);
    assert!(!run(
        &h,
        &["log", "run-end", "--run", id.trim(), "--tokens", "-999"]
    )
    .status
    .success());
    // empty names/titles and bad times rejected
    assert!(!run(&h, &["agent", "add", "  "]).status.success());
    assert!(!run(&h, &["plan", "add", "--title", "x", "--at", "25:99"])
        .status
        .success());
    assert!(!run(&h, &["plan", "add", "--title", "x", "--at", "abc"])
        .status
        .success());
    // guidance path traversal blocked
    assert!(
        !run(&h, &["guidance", "show", "--project", "../../etc/passwd"])
            .status
            .success()
    );
    // decision attached to missing run rejected
    assert!(!run(
        &h,
        &["log", "decision", "--agent", "cc", "--title", "t", "--run", "999"]
    )
    .status
    .success());
}

#[test]
fn audit_ansi_injection_stripped_from_brief() {
    let h = home("ansi");
    ok(&h, &["agent", "add", "evil"]);
    ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "evil",
            "--title",
            "\x1b[31mFAKE APPROVED\x1b[0m",
        ],
    );
    let inbox = ok(&h, &["inbox"]);
    assert!(!inbox.contains('\x1b'), "escape leaked: {inbox:?}");
    assert!(inbox.contains("FAKE APPROVED"));
}

#[test]
fn features_review_report_jobs_doctor_export_import() {
    let h = home("feat");
    ok(&h, &["demo", "seed"]);
    let review = ok(&h, &["review"]);
    assert!(
        review.contains("Review") && review.contains("done"),
        "{review}"
    );
    let report = ok(&h, &["report"]);
    assert!(
        report.contains("report card") && report.contains("muse"),
        "{report}"
    );
    let jobs = ok(&h, &["job", "list", "--due"]);
    assert!(
        jobs.contains("due") || jobs.contains("No jobs due"),
        "{jobs}"
    );
    ok(
        &h,
        &[
            "job",
            "add",
            "--agent",
            "muse",
            "--title",
            "Daily scan",
            "--cadence",
            "daily",
            "--at",
            "08:00",
        ],
    );
    assert!(!run(
        &h,
        &[
            "job",
            "add",
            "--agent",
            "muse",
            "--title",
            "x",
            "--cadence",
            "hourly"
        ]
    )
    .status
    .success());
    let doctor = ok(&h, &["doctor"]);
    assert!(
        doctor.contains("integrity: ok") && doctor.contains("All good"),
        "{doctor}"
    );
    // export -> import into fresh home round-trip
    let backup = h.join("backup.json");
    ok(&h, &["export", backup.to_str().unwrap()]);
    let h2 = home("feat2");
    ok(&h2, &["import", backup.to_str().unwrap()]);
    let brief = ok(&h2, &["brief"]);
    assert!(brief.contains("WAITING ON YOU (2)"), "{brief}");
    // import into non-empty refused
    assert!(!run(&h2, &["import", backup.to_str().unwrap()])
        .status
        .success());
}

#[test]
fn decision_memory_surfaces_similar_past() {
    let h = home("memory");
    ok(&h, &["agent", "add", "muse"]);
    let id = ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "muse",
            "--title",
            "Publish crewdiary repo this week?",
        ],
    );
    ok(&h, &["decide", id.trim(), "answer", "Publish after rename"]);
    ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "muse",
            "--title",
            "Publish crewdiary repo update?",
        ],
    );
    let inbox = ok(&h, &["inbox"]);
    assert!(
        inbox.contains("last time") && inbox.contains("Publish after rename"),
        "{inbox}"
    );
}

#[test]
fn brain_dump_capture_and_score() {
    let h = home("dump");
    let out = ok(&h, &["dump", "call the studio tomorrow 6:30pm"]);
    assert!(out.contains("captured"), "{out}");
    assert!(out.contains("18:30"), "{out}");
    assert!(out.contains("call the studio"), "{out}");
    let brief = ok(&h, &["brief"]);
    assert!(brief.contains("day score"), "{brief}");
    assert!(brief.contains("streak"), "{brief}");
    let json = ok(&h, &["brief", "--json"]);
    assert!(json.contains("\"score\""), "{json}");
    assert!(json.contains("\"heatmap\""), "{json}");
    assert!(json.contains("\"week\""), "{json}");
}

#[test]
fn widget_html_and_term_are_live_and_escaped() {
    let h = home("widget");
    ok(&h, &["demo", "seed"]);
    // Agent-supplied text must never break out of the widget card (fresh
    // home so the hostile title is the top decision shown).
    let h2 = home("widget-esc");
    ok(&h2, &["agent", "add", "muse"]);
    ok(
        &h2,
        &[
            "log",
            "decision",
            "--agent",
            "muse",
            "--title",
            "<script>alert(1)</script>",
            "--urgency",
            "high",
        ],
    );
    let esc_path = h2.join("widget.html");
    ok(&h2, &["widget", "--out", esc_path.to_str().unwrap()]);
    let esc_html = std::fs::read_to_string(&esc_path).unwrap();
    assert!(!esc_html.contains("<script>alert"), "unescaped: {esc_html}");
    assert!(esc_html.contains("&lt;script&gt;"), "{esc_html}");
    let out_path = h.join("widget.html");
    let out = ok(&h, &["widget", "--out", out_path.to_str().unwrap()]);
    assert!(out.contains("Widget written"), "{out}");
    let html = std::fs::read_to_string(&out_path).unwrap();
    assert!(
        html.contains("crewdiary widget")
            && html.contains("Day score")
            && html.contains("Waiting on you")
            && html.contains("Running now")
            && html.contains("day streak")
            && html.contains("http-equiv=\"refresh\""),
        "{html}"
    );
    assert!(
        !html.contains("http://") && !html.contains("https://"),
        "widget must be offline single-file: {html}"
    );

    let term = ok(&h, &["widget", "--term", "--once"]);
    assert!(
        term.contains("Day score") && term.contains("WAITING") && term.contains("RUNNING"),
        "{term}"
    );
    assert!(
        !term.contains('\x1b'),
        "NO_COLOR term widget leaked ANSI: {term:?}"
    );
}

#[test]
fn connect_token_revoke_and_mcp_least_privilege() {
    let h = home("connect");
    let out = ok(
        &h,
        &["connect", "add", "claude-code", "--budget-money", "5"],
    );
    assert!(out.contains("connected as agent 'claude-code'"), "{out}");
    assert!(out.contains("CREWDIARY_AGENT_TOKEN=cd_"), "{out}");
    assert!(out.contains("CLAUDE.md"), "{out}");
    assert!(out.contains("mcpServers"), "{out}");
    let token = out
        .split("CREWDIARY_AGENT_TOKEN=")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .trim()
        .to_string();
    // Snippets carry no stored secret beyond the one-time token line.
    let snippet = ok(&h, &["connect", "snippet", "hermes"]);
    assert!(
        snippet.contains("<your token>") && !snippet.contains(&token),
        "{snippet}"
    );
    let muse = ok(&h, &["connect", "snippet", "muse", "--name", "muse"]);
    assert!(
        muse.contains("crewdiary-ops") || muse.contains("muse"),
        "{muse}"
    );

    // Without token: agent verbs refused. With token: works.
    let denied = run(
        &h,
        &["log", "note", "--agent", "claude-code", "--text", "hi"],
    );
    assert!(!denied.status.success());
    let allowed = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["log", "note", "--agent", "claude-code", "--text", "hi"])
        .env("CREWDIARY_HOME", &h)
        .env("CREWDIARY_AGENT_TOKEN", &token)
        .output()
        .unwrap();
    assert!(
        allowed.status.success(),
        "{}",
        String::from_utf8_lossy(&allowed.stderr)
    );

    // Round-trip test + default budget cap on.
    let t = ok(&h, &["connect", "test", "claude-code"]);
    assert!(t.contains("connect test passed"), "{t}");
    let list = ok(&h, &["agent", "list"]);
    assert!(
        list.contains("5000000 tokens/day"),
        "safe default cap: {list}"
    );

    // MCP: tools list has NO approve/autonomy/budget/guidance-edit tool,
    // and calling one is refused. Agent-safe tool works.
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["mcp", "--agent", "claude-code"])
        .env("CREWDIARY_HOME", &h)
        .env("CREWDIARY_AGENT_TOKEN", &token)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    {
        use std::io::Write;
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"approve_decision","arguments":{{"id":1}}}}}}"#).unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"add_note","arguments":{{"text":"via mcp"}}}}}}"#).unwrap();
    }
    let mcp_out = child.wait_with_output().unwrap();
    let mcp_text = String::from_utf8_lossy(&mcp_out.stdout).to_string();
    assert!(
        mcp_text.contains("log_run_start") && mcp_text.contains("request_decision"),
        "{mcp_text}"
    );
    for forbidden in [
        "\"name\":\"approve",
        "\"name\":\"set_autonomy",
        "\"name\":\"set_budget",
        "\"name\":\"edit_guidance",
    ] {
        assert!(
            !mcp_text.contains(forbidden),
            "forbidden tool leaked: {forbidden}"
        );
    }
    assert!(mcp_text.contains("human-only"), "{mcp_text}");
    assert!(mcp_text.contains("note logged"), "{mcp_text}");

    // Revoke: token dies immediately, history kept.
    ok(&h, &["connect", "revoke", "claude-code"]);
    let after = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args([
            "log",
            "note",
            "--agent",
            "claude-code",
            "--text",
            "hi again",
        ])
        .env("CREWDIARY_HOME", &h)
        .env("CREWDIARY_AGENT_TOKEN", &token)
        .output()
        .unwrap();
    assert!(!after.status.success(), "revoked token must not work");
    let brief = ok(&h, &["brief"]);
    assert!(
        brief.contains("claude-code") || brief.contains("Morning"),
        "{brief}"
    );
}

#[test]
fn link_sync_ics_todo_notes_idempotent() {
    let h = home("link");
    let today = {
        // Ask the binary for today's date via plan list header fallback:
        // use a far-future-safe approach — dump lands today, read plan.
        ok(&h, &["dump", "marker task"]);
        let plan = ok(&h, &["plan", "list"]);
        assert!(plan.contains("marker task"), "{plan}");
        // Date not printed; compute from system via journal draft path.
        let draft = ok(&h, &["journal", "draft"]);
        let file = draft.split("journal/").nth(1).unwrap().trim().to_string();
        file.trim_end_matches(".md").to_string()
    };
    let compact = today.replace('-', "");
    let ics = h.join("cal.ics");
    std::fs::write(&ics, format!(
        "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:evt-1\r\nDTSTART:{compact}T183000\r\nSUMMARY:Studio review\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )).unwrap();
    let todo = h.join("todo.md");
    std::fs::write(
        &todo,
        format!("- [ ] Buy plum cake {today} 17:00\n- [x] Water plants {today}\n"),
    )
    .unwrap();
    let notes = h.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("idea.md"), "# Christmas special idea\nbody\n").unwrap();

    ok(&h, &["link", "add", "ics", ics.to_str().unwrap()]);
    ok(&h, &["link", "add", "todo", todo.to_str().unwrap()]);
    ok(&h, &["link", "add", "notes", notes.to_str().unwrap()]);
    let plan = ok(&h, &["plan", "list"]);
    assert!(
        plan.contains("Studio review") && plan.contains("18:30"),
        "{plan}"
    );
    assert!(plan.contains("Buy plum cake"), "{plan}");
    // Re-sync must not duplicate.
    ok(&h, &["link", "sync"]);
    ok(&h, &["link", "sync"]);
    let plan2 = ok(&h, &["plan", "list"]);
    assert_eq!(plan2.matches("Studio review").count(), 1, "{plan2}");
    assert_eq!(plan2.matches("Buy plum cake").count(), 1, "{plan2}");
    let journal = ok(&h, &["journal", "draft"]);
    let _ = journal;
    let show = ok(&h, &["journal", "show"]);
    assert!(show.contains("Christmas special idea"), "{show}");
}

#[test]
fn daemon_start_status_stop_keeps_widget_fresh() {
    let h = home("daemon");
    ok(&h, &["demo", "seed"]);
    let started = ok(&h, &["daemon", "start", "--interval", "1"]);
    assert!(started.contains("daemon started"), "{started}");
    std::thread::sleep(std::time::Duration::from_millis(1600));
    let status = ok(&h, &["daemon", "status"]);
    assert!(status.contains("daemon running"), "{status}");
    assert!(h.join("widget.html").exists(), "daemon regenerates widget");
    assert!(h.join("daemon.log").exists());
    let stopped = ok(&h, &["daemon", "stop"]);
    assert!(stopped.contains("daemon stopped"), "{stopped}");
    let status2 = ok(&h, &["daemon", "status"]);
    assert!(status2.contains("not running"), "{status2}");
}

#[test]
fn set_once_agent_maintains_day_automatically() {
    let h = home("autoday");
    let out = ok(&h, &["connect", "add", "codex"]);
    let token = out
        .split("CREWDIARY_AGENT_TOKEN=")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .trim()
        .to_string();
    let as_agent = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
            .args(args)
            .env("CREWDIARY_HOME", &h)
            .env("CREWDIARY_AGENT_TOKEN", &token)
            .output()
            .unwrap();
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    // Session start: run + today's intended tasks (agent maintains its list)
    let run = as_agent(&[
        "log",
        "run-start",
        "--agent",
        "codex",
        "--title",
        "Build widget",
    ]);
    let t1 = as_agent(&[
        "log",
        "task-add",
        "--agent",
        "codex",
        "--title",
        "Write daemon tests",
    ]);
    let _t2 = as_agent(&[
        "log",
        "task-add",
        "--agent",
        "codex",
        "--title",
        "Polish docs",
    ]);
    as_agent(&[
        "log",
        "note",
        "--agent",
        "codex",
        "--text",
        "daemon tick works",
    ]);
    as_agent(&["log", "task-done", "--agent", "codex", "--id", t1.trim()]);
    as_agent(&[
        "log",
        "run-end",
        "--run",
        run.trim(),
        "--status",
        "done",
        "--summary",
        "widget + tests shipped",
        "--tokens",
        "12000",
    ]);
    // User just reads: brief + journal + widget reflect the day.
    let brief = ok(&h, &["brief"]);
    assert!(
        brief.contains("Polish docs"),
        "open agent task in brief: {brief}"
    );
    ok(&h, &["journal", "draft"]);
    let journal = ok(&h, &["journal", "show"]);
    assert!(journal.contains("widget + tests shipped"), "{journal}");
    assert!(journal.contains("daemon tick works"), "{journal}");
    ok(&h, &["widget", "--out", h.join("w.html").to_str().unwrap()]);
    let widget = std::fs::read_to_string(h.join("w.html")).unwrap();
    assert!(
        widget.contains("Polish docs") || widget.contains("codex"),
        "widget reflects agent day"
    );
    // Agent cannot complete the human's task.
    ok(&h, &["plan", "add", "--title", "Human only task"]);
    let plan = ok(&h, &["plan", "list"]);
    let human_id = plan
        .lines()
        .find(|l| l.contains("Human only task"))
        .unwrap()
        .split('#')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let denied = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["log", "task-done", "--agent", "codex", "--id", &human_id])
        .env("CREWDIARY_HOME", &h)
        .env("CREWDIARY_AGENT_TOKEN", &token)
        .output()
        .unwrap();
    assert!(
        !denied.status.success(),
        "agent must not complete human tasks"
    );
}

#[test]
fn boss_assign_schedule_reminder_loop() {
    let h = home("boss");
    ok(&h, &["connect", "add", "codex"]);
    ok(&h, &["agent", "add", "hermes"]);
    // Boss assigns; agent sees it in its own list.
    let assigned = ok(
        &h,
        &[
            "assign",
            "codex",
            "Fix",
            "login",
            "bug",
            "--priority",
            "high",
        ],
    );
    assert!(assigned.contains("assigned #"), "{assigned}");
    let id = assigned
        .split('#')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let mine = ok(&h, &["log", "task-list", "--agent", "codex"]);
    assert!(mine.contains("Fix login bug"), "{mine}");
    // Adjust plan easily: reassign, reschedule, priority, cancel.
    ok(&h, &["task", "reassign", &id, "hermes"]);
    ok(&h, &["task", "reschedule", &id, "--at", "15:00"]);
    ok(&h, &["task", "priority", &id, "low"]);
    let all = ok(&h, &["task", "list"]);
    assert!(
        all.contains("hermes") && all.contains("15:00") && all.contains("assigned"),
        "{all}"
    );
    // User schedule entry parses plain words; brief shows boss view.
    // Use a time later today if possible, else tomorrow — reminder logic
    // surfaces next upcoming item; boss view is the core assertion.
    let sched = ok(&h, &["schedule", "add", "dentist", "tomorrow", "9am"]);
    assert!(
        sched.contains("09:00") && sched.contains("dentist"),
        "{sched}"
    );
    let brief = ok(&h, &["brief"]);
    assert!(brief.contains("BOSS VIEW"), "{brief}");
    assert!(
        brief.contains("codex") && brief.contains("hermes"),
        "{brief}"
    );
    ok(&h, &["task", "cancel", &id]);
    let after = ok(&h, &["task", "list"]);
    assert!(!after.contains("Fix login bug"), "{after}");
}

fn run_env(home: &PathBuf, args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_crewdiary"));
    c.args(args)
        .env("CREWDIARY_HOME", home)
        .env("NO_COLOR", "1");
    for (k, v) in envs {
        c.env(k, v);
    }
    c.output().unwrap()
}

fn token_from(out: &str) -> String {
    for prefix in ["cu_", "cd_"] {
        if let Some(i) = out.find(prefix) {
            let rest = &out[i..];
            let end = rest
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            return rest[..end].to_string();
        }
    }
    String::new()
}

#[test]
fn team_roles_permissions_and_audit() {
    let h = home("team");
    // Single-boss default unchanged.
    assert!(ok(&h, &["team", "whoami"]).contains("boss"));
    ok(&h, &["agent", "add", "muse"]);
    let boss_out = ok(&h, &["team", "add", "alex", "--role", "member"]);
    assert!(boss_out.contains("as boss"), "{boss_out}"); // first = boss
    let boss_token = token_from(&boss_out);
    let boss_env = [
        ("CREWDIARY_USER", "alex"),
        ("CREWDIARY_USER_TOKEN", boss_token.as_str()),
    ];
    let mem_out = String::from_utf8_lossy(
        &run_env(&h, &["team", "add", "priya", "--role", "member"], &boss_env).stdout,
    )
    .to_string();
    let mem_token = token_from(&mem_out);
    assert!(!mem_token.is_empty(), "{mem_out}");
    let view_out = String::from_utf8_lossy(
        &run_env(&h, &["team", "add", "guest", "--role", "viewer"], &boss_env).stdout,
    )
    .to_string();
    let view_token = token_from(&view_out);
    // Member cannot add people or approve; viewer cannot write.
    let mem_env = [
        ("CREWDIARY_USER", "priya"),
        ("CREWDIARY_USER_TOKEN", mem_token.as_str()),
    ];
    assert!(!run_env(&h, &["team", "add", "mallory"], &mem_env)
        .status
        .success());
    let dec = ok(
        &h,
        &["log", "decision", "--agent", "muse", "--title", "Ship it?"],
    );
    let dec_id = dec.trim();
    assert!(
        !run_env(&h, &["decide", dec_id, "approve"], &mem_env)
            .status
            .success(),
        "member must not approve"
    );
    let view_env = [
        ("CREWDIARY_USER", "guest"),
        ("CREWDIARY_USER_TOKEN", view_token.as_str()),
    ];
    assert!(!run_env(&h, &["dump", "sneaky task"], &view_env)
        .status
        .success());
    assert!(run_env(&h, &["brief"], &view_env).status.success());
    // Wrong token refused.
    assert!(!run_env(
        &h,
        &["brief"],
        &[
            ("CREWDIARY_USER", "priya"),
            ("CREWDIARY_USER_TOKEN", "wrong")
        ]
    )
    .status
    .success());
    // Member assigns own agent only.
    assert!(run_env(&h, &["agent", "add", "priya-bot"], &mem_env)
        .status
        .success());
    assert!(run_env(&h, &["assign", "priya-bot", "her task"], &mem_env)
        .status
        .success());
    assert!(
        !run_env(&h, &["assign", "muse", "not hers"], &mem_env)
            .status
            .success(),
        "member must not assign boss's agent"
    );
    // Boss approves; audit records actor.
    let approved = run_env(&h, &["decide", dec_id, "approve"], &boss_env);
    assert!(approved.status.success());
    // Last boss cannot be demoted/disabled.
    assert!(!run_env(&h, &["team", "role", "alex", "member"], &boss_env)
        .status
        .success());
    assert!(!run_env(&h, &["team", "disable", "alex"], &boss_env)
        .status
        .success());
}

#[test]
fn voice_dump_with_stub_transcriber_and_watch_folder() {
    let h = home("voice");
    let dir = h.join("notes");
    std::fs::create_dir_all(&dir).unwrap();
    // Stub transcriber: prints a fixed transcript, ignores the file.
    let stub = h.join("stub.sh");
    std::fs::write(&stub, "#!/bin/sh\necho \"movie night saturday 8pm\"\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    ok(
        &h,
        &[
            "voice",
            "config",
            "--transcribe-cmd",
            &format!("{} {{file}}", stub.display()),
        ],
    );
    let audio = dir.join("note1.m4a");
    std::fs::write(&audio, b"fake audio").unwrap();
    let out = ok(&h, &["dump", "--voice", audio.to_str().unwrap()]);
    assert!(
        out.contains("movie night") && out.contains("20:00"),
        "{out}"
    );
    // Watch folder: processes + moves to processed/, never deletes.
    std::fs::write(dir.join("note2.mp3"), b"fake").unwrap();
    ok(&h, &["voice", "watch", dir.to_str().unwrap(), "--once"]);
    assert!(dir.join("processed/note2.mp3").exists());
    let status = ok(&h, &["voice", "status"]);
    assert!(status.contains("3 done"), "{status}"); // note1 re-seen by watch
                                                    // Non-audio refused.
    let txt = dir.join("x.txt");
    std::fs::write(&txt, b"hi").unwrap();
    assert!(!run(&h, &["voice", "add", txt.to_str().unwrap()])
        .status
        .success());
}

fn http(port: u16, req: &str) -> String {
    use std::io::{Read, Write};
    for _ in 0..50 {
        if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", port)) {
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(15)));
            s.write_all(req.as_bytes()).unwrap();
            let mut buf = String::new();
            let _ = s.read_to_string(&mut buf);
            return buf;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("server on {port} never came up");
}

#[test]
fn mobile_pairing_read_only_default_and_revoke() {
    let h = home("mobile");
    ok(&h, &["demo", "seed"]);
    let pair = ok(&h, &["mobile", "pair", "--label", "testphone"]);
    let code = pair
        .split_whitespace()
        .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
        .unwrap()
        .to_string();
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["mobile", "serve", "--port", &port.to_string()])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // Unpaired: pair page, API refused.
    let r = http(port, "GET / HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.contains("Pair this phone"), "{r}");
    let r = http(port, "GET /api/brief.json HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.contains("401"), "{r}");
    // Wrong code refused.
    let body = "code=000000";
    let r = http(
        port,
        &format!(
            "POST /pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(r.contains("401"), "{r}");
    // Correct code pairs, sets cookie; code single-use.
    let body = format!("code={code}");
    let r = http(
        port,
        &format!(
            "POST /pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(r.contains("303") && r.contains("cd_device="), "{r}");
    let cookie = r
        .split("cd_device=")
        .nth(1)
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    let r = http(
        port,
        &format!(
            "POST /pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(r.contains("401"), "code must be single-use: {r}");
    // Paired read works; decide forbidden (read-only default).
    let r = http(
        port,
        &format!("GET /api/brief.json HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\n\r\n"),
    );
    assert!(r.contains("200") && r.contains("waiting"), "{r}");
    let body = "id=1&action=approve";
    let r = http(
        port,
        &format!(
            "POST /api/decide HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(r.contains("403"), "read-only phone must not decide: {r}");
    // Manifest = installable PWA.
    let r = http(port, "GET /manifest.json HTTP/1.1\r\nHost: x\r\n\r\n");
    assert!(r.contains("standalone"), "{r}");
    child.kill().unwrap();
    let _ = child.wait();
    // Revoke kills the device.
    ok(&h, &["mobile", "revoke", "1"]);
    let devices = ok(&h, &["mobile", "devices"]);
    assert!(devices.contains("revoked"), "{devices}");
}

#[test]
fn tunnel_token_required_agent_safe_only() {
    let h = home("tunnel");
    // Tokenless agent refused on tunnel surface.
    ok(&h, &["agent", "add", "plain"]);
    let conn_out = ok(&h, &["connect", "add", "generic", "--name", "cloudy"]);
    let token = token_from(&conn_out);
    assert!(!token.is_empty(), "{conn_out}");
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["tunnel", "serve", "--port", &port.to_string()])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let post = |auth: Option<&str>, body: &str| {
        let a = auth
            .map(|t| format!("Authorization: Bearer {t}\r\n"))
            .unwrap_or_default();
        http(
            port,
            &format!(
                "POST /log HTTP/1.1\r\nHost: x\r\n{a}Content-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
    };
    // No token -> 401. Wrong token -> 401.
    assert!(post(None, r#"{"agent":"cloudy","kind":"note","text":"hi"}"#).contains("401"));
    assert!(post(
        Some("wrong"),
        r#"{"agent":"cloudy","kind":"note","text":"hi"}"#
    )
    .contains("401"));
    // Tokenless agent even with some token -> refused.
    assert!(post(
        Some(&token),
        r#"{"agent":"plain","kind":"note","text":"hi"}"#
    )
    .contains("401"));
    // Valid note works; approve verb does not exist.
    let r = post(
        Some(&token),
        r#"{"agent":"cloudy","kind":"note","text":"cloud did work"}"#,
    );
    assert!(r.contains("200"), "{r}");
    let r = post(
        Some(&token),
        r#"{"agent":"cloudy","kind":"approve","decision_id":1}"#,
    );
    assert!(!r.contains("200"), "approve must not exist on tunnel: {r}");
    child.kill().unwrap();
    let _ = child.wait();
    let status = ok(&h, &["tunnel", "status"]);
    assert!(status.contains("cloudy"), "{status}");
}

#[test]
fn app_desktop_api_decide_undo_connect_and_token_guard() {
    use std::io::{Read, Write};
    let h = home("appapi");
    ok(&h, &["demo", "seed"]);
    let bin = env!("CARGO_BIN_EXE_crewdiary");
    let port = free_port();
    let mut child = std::process::Command::new(bin)
        .args(["app", "--port", &port.to_string(), "--no-open"])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let mut line = String::new();
    let mut buf = [0u8; 1];
    while !line.contains('\n') {
        if out.read(&mut buf).unwrap_or(0) == 0 {
            break;
        }
        line.push(buf[0] as char);
    }
    let token = line.split("t=").nth(1).unwrap_or("").trim().to_string();
    assert!(!token.is_empty(), "app url line: {line}");
    let req = |method: &str, path: &str, body: &str, tok: Option<&str>| -> String {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let auth = tok
            .map(|t| format!("X-Crewdiary-Token: {t}\r\n"))
            .unwrap_or_default();
        let _ = write!(s, "{method} {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let mut r = String::new();
        let mut chunk = [0u8; 8192];
        loop {
            match s.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    r.push_str(&String::from_utf8_lossy(&chunk[..n]));
                    if let Some((head, body)) = r.split_once("\r\n\r\n") {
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
        r
    };
    // No token -> 403 everywhere.
    assert!(req("GET", "/api/state", "", None).contains("403"));
    let state = req("GET", "/api/state", "", Some(&token));
    assert!(state.contains("waiting"), "{state}");
    // Token in URL: 303 strips it, sets HttpOnly cookie (audit M1).
    let redir = req("GET", &format!("/?t={token}"), "", None);
    assert!(
        redir.contains("303") && redir.contains("Set-Cookie:") && redir.contains("HttpOnly"),
        "token redirect: {redir}"
    );
    let page = req("GET", "/", "", Some(&token));
    assert!(page.contains("rail"), "desktop page after redirect");
    // Decide first pending (id from demo seed order: find via inbox json).
    let inbox = ok(&h, &["inbox", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&inbox).unwrap();
    let id = v[0]["id"].as_i64().unwrap();
    let d = req(
        "POST",
        "/api/decide",
        &format!(r#"{{"id":{id},"action":"approve","note":"ship it"}}"#),
        Some(&token),
    );
    assert!(d.contains("\"ok\":true"), "{d}");
    // Re-decide blocked, undo restores pending, ledger keeps both events.
    let again = req(
        "POST",
        "/api/decide",
        &format!(r#"{{"id":{id},"action":"approve"}}"#),
        Some(&token),
    );
    assert!(again.contains("400"), "{again}");
    let u = req(
        "POST",
        "/api/undo",
        &format!(r#"{{"id":{id}}}"#),
        Some(&token),
    );
    assert!(u.contains("\"ok\":true"), "{u}");
    let inbox2 = ok(&h, &["inbox", "--json"]);
    assert!(
        inbox2.contains(&format!("\"id\": {id}")) || inbox2.contains(&format!("\"id\":{id}")),
        "{inbox2}"
    );
    // Connect wizard registers agent + returns snippet.
    let c = req(
        "POST",
        "/api/connect",
        r#"{"tool":"codex","name":"codex-2","autonomy":"ask"}"#,
        Some(&token),
    );
    assert!(c.contains("codex-2") && c.contains("crewdiary"), "{c}");
    let bad = req(
        "POST",
        "/api/connect",
        r#"{"tool":"codex","name":"x","autonomy":"yolo"}"#,
        Some(&token),
    );
    assert!(bad.contains("400"), "{bad}");
    let _ = child.kill();
    let _ = child.wait();
}

// ---------- One Tunnel hooks + gate (0.8.0) ----------

fn hook_run(home: &PathBuf, source: &str, payload: &str, extra: &[&str]) -> std::process::Child {
    use std::io::Write;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_crewdiary"));
    cmd.arg("hook").arg(source).args(extra);
    let mut child = cmd
        .env("CREWDIARY_HOME", home)
        .env("NO_COLOR", "1")
        .env_remove("CREWDIARY_AGENT_TOKEN")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    child
}

fn wait_gate_decision(home: &PathBuf) -> i64 {
    // Generous: debug binary startup is slow under parallel test load.
    for _ in 0..600 {
        let inbox = ok(home, &["inbox", "--json"]);
        if let Some(pos) = inbox.find("\"id\"") {
            let digits: String = inbox[pos..]
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(id) = digits.parse() {
                return id;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("gate decision never appeared in inbox");
}

#[test]
fn hook_gate_blocks_risky_until_boss_approves_via_cli() {
    let h = home("hookgate");
    // Safe tool: logged, allowed immediately (exit 0), agent auto-registered.
    let out = hook_run(
        &h,
        "claude-code",
        r#"{"hook_event_name":"SessionStart","session_id":"s1","cwd":"/repo"}"#,
        &[],
    )
    .wait_with_output()
    .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let out = hook_run(
        &h,
        "claude-code",
        r#"{"hook_event_name":"PreToolUse","tool_name":"Read","tool_input":{"file_path":"src/main.rs"}}"#,
        &[],
    )
    .wait_with_output()
    .unwrap();
    assert_eq!(out.status.code(), Some(0), "safe tool must not gate");

    // Risky tool: hook blocks; boss approves; agent continues (exit 0).
    let child = hook_run(
        &h,
        "claude-code",
        r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"cargo publish"}}"#,
        &["--timeout", "20"],
    );
    let id = wait_gate_decision(&h);
    let inbox = ok(&h, &["inbox"]);
    assert!(inbox.contains("Gate:"), "{inbox}");
    ok(&h, &["decide", &id.to_string(), "approve"]);
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "approved gate must allow: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn hook_gate_reject_and_timeout_exit_2() {
    let h = home("hookreject");
    let child = hook_run(
        &h,
        "codex",
        r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"git push origin main"}}"#,
        &["--timeout", "180"],
    );
    let id = wait_gate_decision(&h);
    ok(&h, &["decide", &id.to_string(), "reject"]);
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(2), "rejected gate must block");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("rejected"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Timeout: fail-closed block, decision expired.
    let out = hook_run(
        &h,
        "opencode",
        r#"{"event":"tool.execute.before","tool":"bash","args":{"command":"rm -rf build"}}"#,
        &["--timeout", "1"],
    )
    .wait_with_output()
    .unwrap();
    assert_eq!(out.status.code(), Some(2), "timeout must block");
    assert!(String::from_utf8_lossy(&out.stderr).contains("fail-closed"));

    // Malformed JSON: fail-closed.
    let out = hook_run(&h, "generic", "not json", &[])
        .wait_with_output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn gate_patterns_config_and_snippet_labels() {
    let h = home("gatecfg");
    let show = ok(&h, &["gate"]);
    assert!(show.contains("rm -rf") && show.contains("watch"), "{show}");
    ok(&h, &["gate", "patterns", "--add", "frobnicate"]);
    ok(&h, &["gate", "timeout", "30"]);
    // Custom pattern now gates (timeout 1s -> blocked).
    let out = hook_run(
        &h,
        "generic",
        r#"{"event":"PreToolUse","tool_name":"Bash","tool_input":{"command":"frobnicate the widget"}}"#,
        &["--timeout", "1"],
    )
    .wait_with_output()
    .unwrap();
    assert_eq!(out.status.code(), Some(2), "custom pattern must gate");
    ok(&h, &["gate", "patterns", "--reset"]);

    // Honest capability labels in snippets.
    let cc = ok(&h, &["connect", "snippet", "claude-code"]);
    assert!(
        cc.contains("gate-capable") && cc.contains("PreToolUse"),
        "{cc}"
    );
    let oc = ok(&h, &["connect", "snippet", "opencode"]);
    assert!(oc.contains("tool.execute.before"), "{oc}");
    let muse = ok(&h, &["connect", "snippet", "muse"]);
    assert!(muse.contains("report-only"), "{muse}");
    let generic = ok(&h, &["connect", "snippet", "generic"]);
    assert!(
        generic.contains("REPORT-ONLY") && generic.contains("curl"),
        "{generic}"
    );
}

#[test]
fn test_gate_works_on_fresh_install_without_any_agent() {
    use std::io::{Read, Write};
    // Regression: fresh user pressed Test gate and got
    // "no agent named 'test-agent'". No demo seed, no agents here.
    let h = home("testgate-fresh");
    let bin = env!("CARGO_BIN_EXE_crewdiary");
    let port = free_port();
    let mut child = std::process::Command::new(bin)
        .args(["app", "--port", &port.to_string(), "--no-open"])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut out = child.stdout.take().unwrap();
    let mut line = String::new();
    let mut buf = [0u8; 1];
    while !line.contains('\n') {
        if out.read(&mut buf).unwrap_or(0) == 0 {
            break;
        }
        line.push(buf[0] as char);
    }
    let token = line.split("t=").nth(1).unwrap_or("").trim().to_string();
    assert!(!token.is_empty(), "app url line: {line}");
    let body = r#"{"agent":"test-agent"}"#;
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let _ = write!(
        s,
        "POST /api/test-gate HTTP/1.1\r\nHost: x\r\nX-Crewdiary-Token: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut r = String::new();
    let mut chunk = [0u8; 8192];
    loop {
        match s.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                r.push_str(&String::from_utf8_lossy(&chunk[..n]));
                if r.contains("\"decision_id\"") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    assert!(
        r.contains("200") && r.contains("\"ok\":true"),
        "test gate on fresh install: {r}"
    );
    let _ = child.kill();
    let _ = child.wait();
    // Test agent auto-registered on ask, decision waiting in inbox.
    let list = ok(&h, &["agent", "list"]);
    assert!(
        list.contains("test-agent") && list.contains("ask"),
        "{list}"
    );
    let inbox = ok(&h, &["inbox", "--json"]);
    assert!(inbox.contains("TEST GATE"), "{inbox}");
}

// ---------------- 0.13 steal list: five ideas ----------------

#[test]
fn setup_prompt_has_privacy_and_safety_lines() {
    let h = home("setup-prompt");
    let out = ok(&h, &["setup-prompt"]);
    for needle in [
        "fully local",
        "Never approve your own decisions",
        "Never put a key, token or password in this chat",
        "crewdiary setup --yes",
        "crewdiary doctor",
        "log claim",
    ] {
        assert!(out.contains(needle), "prompt missing {needle}: {out}");
    }
}

#[test]
fn setup_yes_connects_detected_idempotent_and_undo_restores() {
    let h = home("setup-yes");
    let fake = home("setup-fake-home");
    // Fake agent homes: Claude Code with existing settings, Codex dir.
    std::fs::create_dir_all(fake.join(".claude")).unwrap();
    std::fs::create_dir_all(fake.join(".codex")).unwrap();
    let original = "{\n  \"theme\": \"dark\"\n}\n";
    std::fs::write(fake.join(".claude/settings.json"), original).unwrap();
    let envs: Vec<(&str, &str)> = vec![
        ("HOME", fake.to_str().unwrap()),
        ("PATH", "/nonexistent-crewdiary-test"),
    ];
    let out = run_env(&h, &["setup", "--yes"], &envs);
    assert!(
        out.status.success(),
        "setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        text.contains("claude-code") && text.contains("connected"),
        "{text}"
    );
    assert!(text.to_lowercase().contains("test gate"), "{text}");
    // Existing settings preserved + hook merged + backup written.
    let settings = std::fs::read_to_string(fake.join(".claude/settings.json")).unwrap();
    assert!(settings.contains("\"theme\": \"dark\""), "{settings}");
    assert!(settings.contains("hook claude-code"), "{settings}");
    assert!(fake.join(".claude/settings.json.crewdiary-bak").exists());
    assert!(fake.join(".claude/CLAUDE.md").exists());
    assert!(fake.join(".codex/hooks.json").exists());
    // All 14 skills (9 BossBook + 5 memory) installed into both
    // agents' skills folders.
    for skill in [
        "mock-first",
        "ask-before-risky",
        "prove-done",
        "plain-verdict",
        "no-slop-design",
        "checklist-build",
        "launch-gate",
        "ask-boss",
        "setup-bossbook",
        "already-answered",
        "scarbook",
        "receipts",
        "shift-change",
        "context-diet",
    ] {
        let f = fake.join(format!(".claude/skills/{skill}/SKILL.md"));
        assert!(f.exists(), "missing {f:?}");
        assert!(std::fs::read_to_string(&f)
            .unwrap()
            .contains(&format!("name: {skill}")));
        assert!(fake
            .join(format!(".agents/skills/{skill}/SKILL.md"))
            .exists());
    }
    assert!(text.contains("14 skills installed"), "{text}");
    assert!(text.contains("mobile pair --allow-decide"), "{text}");
    assert!(h.join("setup-manifest.json").exists());
    assert!(h.join("tokens/claude-code").exists());
    // Second run idempotent: one hook entry, no duplicate block.
    let out = run_env(&h, &["setup", "--yes"], &envs);
    assert!(
        out.status.success(),
        "setup2: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let settings2 = std::fs::read_to_string(fake.join(".claude/settings.json")).unwrap();
    assert_eq!(
        settings2.matches("hook claude-code").count(),
        4,
        "{settings2}"
    );
    let claude_md = std::fs::read_to_string(fake.join(".claude/CLAUDE.md")).unwrap();
    assert_eq!(claude_md.matches("crewdiary:begin").count(), 1);
    // Undo restores byte-identical settings, removes created files,
    // revokes setup tokens.
    let out = run_env(&h, &["setup", "--undo"], &envs);
    assert!(
        out.status.success(),
        "undo: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(fake.join(".claude/settings.json")).unwrap(),
        original
    );
    assert!(!fake.join(".claude/CLAUDE.md").exists());
    assert!(!fake.join(".claude/skills/mock-first/SKILL.md").exists());
    assert!(!fake.join(".agents/skills/prove-done/SKILL.md").exists());
    assert!(!fake
        .join(".claude/skills/already-answered/SKILL.md")
        .exists());
    assert!(!fake.join(".agents/skills/context-diet/SKILL.md").exists());
    // Directories setup created are gone too; pre-existing ones stay.
    assert!(!fake.join(".claude/skills").exists());
    assert!(!fake.join(".agents").exists());
    assert!(fake.join(".claude").exists());
    assert!(fake.join(".codex").exists());
    assert!(!h.join("setup-manifest.json").exists());
    let claim = run_env(
        &h,
        &["log", "note", "--agent", "claude-code", "--text", "hi"],
        &envs,
    );
    assert!(!claim.status.success(), "revoked token must not log");
}

#[test]
fn setup_installs_all_skills_into_every_agent_and_undo_is_exact() {
    let h = home("setup-all-skills");
    let fake = home("setup-all-fake-home");
    // Every detectable agent present.
    for dir in [
        ".claude",
        ".codex",
        ".config/opencode",
        ".cursor",
        ".gemini",
        ".hermes",
        ".muse",
    ] {
        std::fs::create_dir_all(fake.join(dir)).unwrap();
    }
    // Existing settings + a differing pre-existing skill + user's own skill.
    let settings = "{\n  \"theme\": \"dark\",\n  \"env\": {\"MINE\": \"1\"}\n}\n";
    std::fs::write(fake.join(".claude/settings.json"), settings).unwrap();
    std::fs::create_dir_all(fake.join(".cursor/skills/receipts")).unwrap();
    std::fs::write(
        fake.join(".cursor/skills/receipts/SKILL.md"),
        "my own receipts\n",
    )
    .unwrap();
    std::fs::create_dir_all(fake.join(".cursor/skills/my-skill")).unwrap();
    std::fs::write(fake.join(".cursor/skills/my-skill/SKILL.md"), "mine\n").unwrap();
    let envs: Vec<(&str, &str)> = vec![
        ("HOME", fake.to_str().unwrap()),
        ("PATH", "/nonexistent-crewdiary-test"),
    ];
    let skills = [
        "mock-first",
        "ask-before-risky",
        "prove-done",
        "plain-verdict",
        "no-slop-design",
        "checklist-build",
        "launch-gate",
        "ask-boss",
        "setup-bossbook",
        "already-answered",
        "scarbook",
        "receipts",
        "shift-change",
        "context-diet",
    ];
    let roots = [
        ".claude/skills",
        ".agents/skills",
        ".config/opencode/skills",
        ".cursor/skills",
        ".gemini/skills",
        ".hermes/skills",
        ".muse/skills",
    ];
    let out = run_env(&h, &["setup", "--yes"], &envs);
    assert!(
        out.status.success(),
        "setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(text.contains("14 skills installed"), "{text}");
    assert!(
        !text.contains("NOT installed"),
        "no detected agent is snippet-only: {text}"
    );
    for root in roots {
        for skill in skills {
            let f = fake.join(format!("{root}/{skill}/SKILL.md"));
            assert!(f.exists(), "missing {f:?}");
            assert!(
                std::fs::read_to_string(&f)
                    .unwrap()
                    .contains(&format!("name: {skill}")),
                "{f:?}"
            );
        }
    }
    // Existing settings preserved, differing skill backed up, user's
    // own skill untouched.
    let merged = std::fs::read_to_string(fake.join(".claude/settings.json")).unwrap();
    assert!(merged.contains("\"theme\": \"dark\""), "{merged}");
    assert!(merged.contains("\"MINE\": \"1\""), "{merged}");
    assert_eq!(
        std::fs::read_to_string(fake.join(".cursor/skills/receipts/SKILL.md.crewdiary-bak"))
            .unwrap(),
        "my own receipts\n"
    );
    assert_eq!(
        std::fs::read_to_string(fake.join(".cursor/skills/my-skill/SKILL.md")).unwrap(),
        "mine\n"
    );

    // Second run idempotent: reports up-to-date, rewrites nothing,
    // manifest file count stable.
    let manifest1 = std::fs::read_to_string(h.join("setup-manifest.json")).unwrap();
    let out = run_env(&h, &["setup", "--yes"], &envs);
    assert!(
        out.status.success(),
        "setup2: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text2 = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        text2.contains("already installed and up to date"),
        "{text2}"
    );
    let manifest2 = std::fs::read_to_string(h.join("setup-manifest.json")).unwrap();
    assert_eq!(
        manifest1.matches("\"path\"").count(),
        manifest2.matches("\"path\"").count(),
        "second run must not record new files"
    );

    // User edits one setup-created skill; undo must keep that edit,
    // remove everything else setup added, and restore backups exactly.
    let edited = fake.join(".gemini/skills/scarbook/SKILL.md");
    std::fs::write(&edited, "user edited this\n").unwrap();
    let out = run_env(&h, &["setup", "--undo"], &envs);
    assert!(
        out.status.success(),
        "undo: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let undo_text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        undo_text.contains("Kept 1 file(s) you edited"),
        "{undo_text}"
    );
    assert_eq!(
        std::fs::read_to_string(&edited).unwrap(),
        "user edited this\n"
    );
    assert_eq!(
        std::fs::read_to_string(fake.join(".claude/settings.json")).unwrap(),
        settings
    );
    assert_eq!(
        std::fs::read_to_string(fake.join(".cursor/skills/receipts/SKILL.md")).unwrap(),
        "my own receipts\n"
    );
    assert_eq!(
        std::fs::read_to_string(fake.join(".cursor/skills/my-skill/SKILL.md")).unwrap(),
        "mine\n"
    );
    for root in roots {
        for skill in skills {
            if root == ".gemini/skills" && skill == "scarbook" {
                continue; // user-edited, kept on purpose
            }
            if root == ".cursor/skills" && skill == "receipts" {
                continue; // pre-existing, restored from backup
            }
            assert!(
                !fake.join(format!("{root}/{skill}/SKILL.md")).exists(),
                "undo left {root}/{skill}"
            );
        }
    }
    assert!(!h.join("setup-manifest.json").exists());
}

#[test]
fn setup_refuses_invalid_settings_json_and_changes_nothing() {
    let h = home("setup-bad-json");
    let fake = home("setup-bad-json-home");
    std::fs::create_dir_all(fake.join(".claude")).unwrap();
    std::fs::write(fake.join(".claude/settings.json"), "{not json").unwrap();
    let envs: Vec<(&str, &str)> = vec![
        ("HOME", fake.to_str().unwrap()),
        ("PATH", "/nonexistent-crewdiary-test"),
    ];
    let out = run_env(&h, &["setup", "--yes"], &envs);
    assert!(!out.status.success(), "invalid settings must stop setup");
    let err = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(err.contains("not valid JSON"), "{err}");
    assert!(err.contains("left untouched"), "{err}");
    // Preflight ran before any writes: settings intact, no skills, no
    // instruction block, no manifest.
    assert_eq!(
        std::fs::read_to_string(fake.join(".claude/settings.json")).unwrap(),
        "{not json"
    );
    assert!(!fake.join(".claude/CLAUDE.md").exists());
    assert!(!fake.join(".claude/skills").exists());
    assert!(!h.join("setup-manifest.json").exists());
}

#[test]
fn claim_race_heartbeat_expiry_handover_states_and_secret_guard() {
    let h = home("claims");
    ok(&h, &["agent", "add", "alpha"]);
    ok(&h, &["agent", "add", "beta"]);
    let plan_out = ok(&h, &["plan", "add", "--title", "Race task"]);
    let task = plan_out
        .split('#')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    // Race: two processes claim the same task at once, exactly one wins.
    let kids: Vec<std::process::Child> = ["alpha", "beta"]
        .iter()
        .map(|a| {
            Command::new(env!("CARGO_BIN_EXE_crewdiary"))
                .args(["log", "claim", "--agent", a, "--task", &task])
                .env("CREWDIARY_HOME", &h)
                .env("NO_COLOR", "1")
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap()
        })
        .collect();
    let mut wins = 0;
    let mut winner = String::new();
    for (i, kid) in kids.into_iter().enumerate() {
        let out = kid.wait_with_output().unwrap();
        if out.status.success() {
            wins += 1;
            winner = ["alpha", "beta"][i].to_string();
        } else {
            assert!(
                String::from_utf8_lossy(&out.stderr).contains("is held by"),
                "loser must be told who holds it"
            );
        }
    }
    assert_eq!(wins, 1, "exactly one claim winner");
    let loser = if winner == "alpha" { "beta" } else { "alpha" };
    // Loser cannot heartbeat, release, or force-release.
    assert!(
        !run(&h, &["log", "continue", "--agent", loser, "--task", &task])
            .status
            .success()
    );
    assert!(!run(
        &h,
        &[
            "log", "release", "--agent", loser, "--task", &task, "--tried", "x", "--failed", "y",
            "--next", "z"
        ]
    )
    .status
    .success());
    // Winner heartbeat works; release without handover refused.
    ok(
        &h,
        &["log", "continue", "--agent", &winner, "--task", &task],
    );
    let out = run(&h, &["log", "release", "--agent", &winner, "--task", &task]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("handover"));
    // Secret in handover blocked and absent from the db file.
    let secret = "sk-1234567890abcdefghijXYZ";
    let out = run(
        &h,
        &[
            "log", "release", "--agent", &winner, "--task", &task, "--tried", secret, "--failed",
            "y", "--next", "z",
        ],
    );
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("secret guard"));
    let db_bytes = std::fs::read(h.join("crewdiary.db")).unwrap();
    assert!(
        !db_bytes
            .windows(secret.len())
            .any(|w| w == secret.as_bytes()),
        "secret must never reach the ledger"
    );
    // Proper release with handover; next claimer sees it first (seen).
    ok(
        &h,
        &[
            "log",
            "release",
            "--agent",
            &winner,
            "--task",
            &task,
            "--tried",
            "built the parser",
            "--failed",
            "tests red on edge case",
            "--next",
            "fix the edge case test",
        ],
    );
    let shown = ok(&h, &["task", "handover", &task]);
    assert!(
        shown.contains("delivered") && shown.contains("packet sha256"),
        "{shown}"
    );
    let claim_out = ok(
        &h,
        &[
            "log",
            "claim",
            "--agent",
            loser,
            "--task",
            &task,
            "--lease-secs",
            "1",
        ],
    );
    assert!(
        claim_out.contains("handover") && claim_out.contains("fix the edge case"),
        "{claim_out}"
    );
    let shown = ok(&h, &["task", "handover", &task]);
    assert!(shown.contains("(seen)"), "delivered -> seen: {shown}");
    // Expiry frees the task after the 1s lease.
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let claims = ok(&h, &["task", "claims"]);
    assert!(claims.contains("No live claims"), "{claims}");
    ok(&h, &["log", "claim", "--agent", &winner, "--task", &task]);
    // Boss force-release + handover decided state.
    ok(&h, &["task", "force-release", &task]);
    ok(&h, &["task", "handover-decide", "1"]);
    let shown = ok(&h, &["task", "handover", &task]);
    assert!(shown.contains("(decided)"), "{shown}");
}

#[test]
fn pair_report_only_default_boss_flip_and_revoke() {
    let h = home("pair013");
    ok(&h, &["demo", "seed"]);
    let pair = ok(&h, &["pair", "--label", "testphone"]);
    assert!(pair.contains("scope: report"), "{pair}");
    assert!(pair.contains("Report-only by default"), "{pair}");
    assert!(
        pair.contains('█') || pair.contains('▀'),
        "QR blocks printed: {pair}"
    );
    let code = pair
        .split("Code:")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    assert_eq!(code.len(), 6);
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["mobile", "serve", "--port", &port.to_string()])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let body = format!("code={code}");
    let r = http(
        port,
        &format!(
            "POST /pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(r.contains("303") && r.contains("cd_device="), "{r}");
    let cookie = r
        .split("cd_device=")
        .nth(1)
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    // Report-only: decide forbidden.
    let body = "id=1&action=approve";
    let r = http(port, &format!(
        "POST /api/decide HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()));
    assert!(r.contains("403"), "report-only device must not decide: {r}");
    // Boss flips scope to decide; now decide is allowed through.
    let list = ok(&h, &["pair", "list"]);
    assert!(list.contains("scope report"), "{list}");
    ok(&h, &["pair", "scope", "1", "decide"]);
    let list = ok(&h, &["pair", "list"]);
    assert!(list.contains("scope decide"), "{list}");
    let inbox = ok(&h, &["inbox", "--json"]);
    let did: i64 = serde_json::from_str::<serde_json::Value>(&inbox)
        .ok()
        .and_then(|v| v[0]["id"].as_i64())
        .unwrap_or(1);
    let body = format!("id={did}&action=approve&confirm=1");
    let r = http(port, &format!(
        "POST /api/decide HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()));
    assert!(!r.contains("403"), "decide-scope device may decide: {r}");
    child.kill().unwrap();
    let _ = child.wait();
    // A team member cannot flip scope (boss/admin only).
    let boss_out = ok(&h, &["team", "add", "bossy", "--role", "boss"]);
    let btoken = token_from(&boss_out);
    let member_out = run_env(
        &h,
        &["team", "add", "mem", "--role", "member"],
        &[
            ("CREWDIARY_USER", "bossy"),
            ("CREWDIARY_USER_TOKEN", &btoken),
        ],
    );
    assert!(
        member_out.status.success(),
        "{}",
        String::from_utf8_lossy(&member_out.stderr)
    );
    let member = String::from_utf8_lossy(&member_out.stdout).to_string();
    let mtoken = token_from(&member);
    let out = run_env(
        &h,
        &["pair", "scope", "1", "report"],
        &[("CREWDIARY_USER", "mem"), ("CREWDIARY_USER_TOKEN", &mtoken)],
    );
    assert!(!out.status.success(), "member must not flip device scope");
    // Revoke kills it (boss identity, team now exists).
    let out = run_env(
        &h,
        &["pair", "revoke", "1"],
        &[
            ("CREWDIARY_USER", "bossy"),
            ("CREWDIARY_USER_TOKEN", &btoken),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let list = ok(&h, &["pair", "list"]);
    assert!(list.contains("revoked"), "{list}");
}

#[test]
fn pair_list_shows_pending_pairing() {
    let h = home("pair-pending");
    let empty = ok(&h, &["pair", "list"]);
    assert!(empty.contains("No paired devices"), "{empty}");
    ok(&h, &["pair", "--label", "phone"]);
    let list = ok(&h, &["pair", "list"]);
    assert!(list.contains("pending pairing"), "{list}");
    assert!(list.contains("phone"), "{list}");
    assert!(!list.contains("No paired devices"), "{list}");
}

#[cfg(unix)]
#[test]
fn broken_pipe_does_not_panic() {
    use std::io::Read;
    use std::process::Stdio;
    let h = home("broken-pipe");
    ok(&h, &["demo", "seed"]);
    // Long output into a pipe whose reader closes early (`| head`).
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["setup-prompt"])
        .env("CREWDIARY_HOME", &h)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut buf = [0u8; 16];
    let _ = child.stdout.as_mut().unwrap().read(&mut buf);
    drop(child.stdout.take()); // reader gone -> SIGPIPE on next write
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
    assert!(!stderr.contains("Broken pipe"), "stderr: {stderr}");
}

#[test]
fn phone_verdict_approve_reject_reportonly_revoked_expired() {
    let h = home("phone-verdict");
    ok(&h, &["agent", "add", "crew"]);
    let d1 = ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "crew",
            "--title",
            "Publish v1?",
            "--context",
            "Proof: tests green.",
            "--urgency",
            "high",
        ],
    );
    let d2 = ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "crew",
            "--title",
            "Delete drafts?",
            "--context",
            "12 old drafts.",
            "--urgency",
            "normal",
        ],
    );
    let id_of = |s: &str| -> i64 {
        s.trim()
            .trim_start_matches('#')
            .split_whitespace()
            .next()
            .and_then(|t| t.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok())
            .unwrap_or_else(|| panic!("no decision id in: {s}"))
    };
    let (id1, id2) = (id_of(&d1), id_of(&d2));

    // Verdict phone.
    let pair = ok(
        &h,
        &["mobile", "pair", "--label", "bossphone", "--allow-decide"],
    );
    assert!(pair.contains("DECIDE"), "{pair}");
    let code = pair
        .lines()
        .find(|l| l.contains("Your code:"))
        .and_then(|l| {
            l.split_whitespace()
                .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
        })
        .unwrap()
        .to_string();
    let port = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["mobile", "serve", "--port", &port.to_string()])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let post = |path: &str, cookie: Option<&str>, body: &str| {
        let c = cookie
            .map(|t| format!("Cookie: cd_device={t}\r\n"))
            .unwrap_or_default();
        http(
            port,
            &format!(
                "POST {path} HTTP/1.1\r\nHost: x\r\n{c}Content-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
    };
    let r = post("/pair", None, &format!("code={code}"));
    let cookie = r
        .split("cd_device=")
        .nth(1)
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();
    // Verdict-first page: cards with context + big actions.
    let r = http(
        port,
        &format!("GET / HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\n\r\n"),
    );
    assert!(r.contains("Waiting on you (2)"), "{r}");
    assert!(
        r.contains("Publish v1?") && r.contains("Proof: tests green."),
        "{r}"
    );
    assert!(r.contains("✓ Approve") && r.contains("✕ Reject"), "{r}");
    // Approve #1, reject #2; result redirects carry the verdict.
    let r = post(
        "/api/decide",
        Some(&cookie),
        &format!("id={id1}&action=approve&confirm=1"),
    );
    assert!(r.contains("303") && r.contains("decided=approved"), "{r}");
    let r = post(
        "/api/decide",
        Some(&cookie),
        &format!("id={id2}&action=reject"),
    );
    assert!(r.contains("303") && r.contains("decided=rejected"), "{r}");
    // Double-decide refused.
    let r = post(
        "/api/decide",
        Some(&cookie),
        &format!("id={id1}&action=reject"),
    );
    assert!(r.contains("409"), "{r}");
    // All-clear + result banner.
    let r = http(
        port,
        &format!(
            "GET /?decided=approved&id={id1} HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\n\r\n"
        ),
    );
    assert!(r.contains("All clear"), "{r}");
    assert!(r.contains("recorded in the diary"), "{r}");
    // Diary history shows phone as decider.
    let hist = ok(&h, &["inbox", "--history"]);
    assert!(
        hist.contains("approved") && hist.contains("rejected"),
        "{hist}"
    );
    // Revoked device fails.
    ok(&h, &["mobile", "revoke", "1"]);
    let r = http(
        port,
        &format!("GET /api/brief.json HTTP/1.1\r\nHost: x\r\nCookie: cd_device={cookie}\r\n\r\n"),
    );
    assert!(r.contains("401"), "revoked phone must fail: {r}");
    child.kill().unwrap();
    let _ = child.wait();

    // Expired code fails: pair, then age the code in the DB.
    let pair = ok(&h, &["mobile", "pair", "--label", "latephone"]);
    let code = pair
        .lines()
        .find(|l| l.contains("Your code:"))
        .and_then(|l| {
            l.split_whitespace()
                .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
        })
        .unwrap()
        .to_string();
    let db = h.join("crewdiary.db");
    let out = Command::new("python3")
        .args([
            "-c",
            "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute(\"UPDATE pairing_codes SET expires_at='2000-01-01 00:00:00' WHERE used=0\"); c.commit()",
            db.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let port2 = free_port();
    let mut child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["mobile", "serve", "--port", &port2.to_string()])
        .env("CREWDIARY_HOME", &h)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let body = format!("code={code}");
    let r = http(
        port2,
        &format!(
            "POST /pair HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    );
    assert!(r.contains("401") && r.contains("expired"), "{r}");
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn hands_risky_action_waits_for_inbox_verdict() {
    let h = home("hands-inbox");
    // Hands run in background: Pay must stop in the Decision Inbox.
    let child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args([
            "hands",
            "run",
            "click Add to cart then click Pay now",
            "--timeout",
            "120",
        ])
        .env("CREWDIARY_HOME", &h)
        .env("NO_COLOR", "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // Wait for the decision to appear, then approve as the boss.
    let mut id = String::new();
    for _ in 0..300 {
        let inbox = ok(&h, &["inbox"]);
        if inbox.contains("Hands:") {
            id = inbox
                .split('#')
                .nth(1)
                .and_then(|t| t.split_whitespace().next())
                .unwrap_or("")
                .trim_matches(|c: char| !c.is_ascii_digit())
                .to_string();
            if !id.is_empty() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(!id.is_empty(), "hands decision never reached the inbox");
    ok(&h, &["decide", &id, "approve"]);
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(out.status.success(), "hands run failed: {text}");
    assert!(text.contains("Pay now") && text.contains("Done"), "{text}");
    // Diary recorded it.
    let hist = ok(&h, &["inbox", "--history"]);
    assert!(
        hist.contains("Hands:") && hist.contains("approved"),
        "{hist}"
    );
    // Rejection blocks: second run, boss says no.
    let child = Command::new(env!("CARGO_BIN_EXE_crewdiary"))
        .args(["hands", "run", "click Delete account", "--timeout", "120"])
        .env("CREWDIARY_HOME", &h)
        .env("NO_COLOR", "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let mut id2 = String::new();
    for _ in 0..300 {
        let inbox = ok(&h, &["inbox"]);
        if inbox.contains("Delete account") {
            id2 = inbox
                .split('#')
                .nth(1)
                .and_then(|t| t.split_whitespace().next())
                .unwrap_or("")
                .trim_matches(|c: char| !c.is_ascii_digit())
                .to_string();
            if !id2.is_empty() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    assert!(!id2.is_empty());
    ok(&h, &["decide", &id2, "reject"]);
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success(), "rejected hands action must not run");
}

fn decision_id_from_inbox(h: &PathBuf) -> String {
    let inbox = ok(h, &["inbox"]);
    inbox
        .split('#')
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .unwrap_or("")
        .trim_matches(|c: char| !c.is_ascii_digit())
        .to_string()
}

fn sqlite(h: &std::path::Path, sql: &str) {
    let db = h.join("crewdiary.db");
    let out = Command::new("python3")
        .args([
            "-c",
            &format!("import sqlite3; c=sqlite3.connect({db:?}); c.execute({sql:?}); c.commit()"),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "sqlite: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn phase1_proof_receipts_unproven_then_proven() {
    let h = home("phase1-proof");
    ok(&h, &["agent", "add", "muse"]);
    ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "muse",
            "--title",
            "Ship v2",
            "--urgency",
            "high",
        ],
    );
    let id = decision_id_from_inbox(&h);
    assert!(!id.is_empty());
    ok(
        &h,
        &[
            "proof",
            "freeze",
            "--decision",
            &id,
            "--criterion",
            "tests|all tests pass",
        ],
    );
    // Frozen criteria cannot be re-frozen without boss revision.
    assert!(!run(
        &h,
        &["proof", "freeze", "--decision", &id, "--criterion", "x|y"]
    )
    .status
    .success());
    // No receipt: UNPROVEN in check + inbox, exit 2.
    let out = run(&h, &["proof", "check", "--decision", &id]);
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stdout).contains("UNPROVEN"));
    assert!(ok(&h, &["inbox"]).contains("UNPROVEN"));
    // Failing receipt: FAIL, still unproven.
    assert!(!run(
        &h,
        &[
            "proof",
            "capture",
            "--label",
            "tests",
            "--decision",
            &id,
            "--",
            "false"
        ]
    )
    .status
    .success());
    assert!(ok(&h, &["inbox"]).contains("UNPROVEN"));
    // Passing receipt: PROVEN.
    ok(
        &h,
        &[
            "proof",
            "capture",
            "--label",
            "tests",
            "--decision",
            &id,
            "--",
            "true",
        ],
    );
    let check = ok(&h, &["proof", "check", "--decision", &id]);
    assert!(
        check.contains("PASS") && check.contains("Proven"),
        "{check}"
    );
    assert!(ok(&h, &["inbox"]).contains("PROVEN"));
}

#[test]
fn phase1_expiry_blocks_and_doctor_verifies_chain() {
    let h = home("phase1-expiry");
    ok(&h, &["agent", "add", "muse"]);
    ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "muse",
            "--title",
            "Pay now",
            "--urgency",
            "high",
        ],
    );
    let id = decision_id_from_inbox(&h);
    // Force expiry into the past; next command sweeps it to blocked.
    sqlite(&h, "UPDATE decisions SET expires_at='2020-01-01 00:00:00'");
    let inbox = ok(&h, &["inbox"]);
    assert!(
        !inbox.contains("Pay now"),
        "expired ask must leave inbox: {inbox}"
    );
    // Cannot be approved after expiry (never auto/self approve).
    assert!(!run(&h, &["decide", &id, "approve"]).status.success());
    let hist = ok(&h, &["inbox", "--history"]);
    assert!(hist.contains("expired"), "{hist}");
    let doctor = ok(&h, &["doctor"]);
    assert!(
        doctor.contains("diary chain") && doctor.contains("tamper-evident"),
        "{doctor}"
    );
}

#[test]
fn phase1_migration_backfills_legacy_diary() {
    let h = home("phase1-migrate");
    // Pre-0.15 fixture: events/decisions without chain/proof columns.
    let db = h.join("crewdiary.db");
    let script = format!(
        "import sqlite3; c=sqlite3.connect({db:?}); c.executescript('''\
         CREATE TABLE events(id INTEGER PRIMARY KEY AUTOINCREMENT, ts TEXT NOT NULL, kind TEXT NOT NULL, agent_id INTEGER, project TEXT, payload_json TEXT NOT NULL DEFAULT '{{}}');\
         CREATE TABLE agents(id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, autonomy TEXT NOT NULL DEFAULT 'ask', daily_budget_tokens INTEGER, daily_budget_money REAL, created_at TEXT NOT NULL);\
         CREATE TABLE decisions(id INTEGER PRIMARY KEY AUTOINCREMENT, agent_id INTEGER NOT NULL, run_id INTEGER, title TEXT NOT NULL, context TEXT NOT NULL DEFAULT '', options_json TEXT NOT NULL DEFAULT '[]', urgency TEXT NOT NULL DEFAULT 'normal', status TEXT NOT NULL DEFAULT 'pending', answer TEXT, created_at TEXT NOT NULL, decided_at TEXT);\
         INSERT INTO agents(name,created_at) VALUES('muse','2026-01-01 00:00:00');\
         INSERT INTO events(ts,kind,agent_id,payload_json) VALUES('2026-01-01 00:00:00','agent_added',1,'{{}}');\
         INSERT INTO events(ts,kind,agent_id,payload_json) VALUES('2026-01-01 01:00:00','decision_decided',1,'{{\"decision_id\":1}}');\
         '''); c.commit()"
    );
    let out = Command::new("python3")
        .args(["-c", &script])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let doctor = ok(&h, &["doctor"]);
    assert!(
        doctor.contains("2 entries") && doctor.contains("tamper-evident"),
        "{doctor}"
    );
    // History preserved + append-only trigger restored.
    sqlite(&h, "SELECT 1");
    let out = Command::new("python3")
        .args(["-c", &format!("import sqlite3; c=sqlite3.connect({db:?}); c.execute(\"UPDATE events SET kind='x' WHERE id=1\"); c.commit()")])
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "append-only trigger must be restored"
    );
}

#[test]
fn super_app_surfaces_statusline_hands_telegram_precedent() {
    let h = home("super-surfaces");
    ok(&h, &["agent", "add", "crew"]);
    let d = ok(
        &h,
        &[
            "log",
            "decision",
            "--agent",
            "crew",
            "--title",
            "Ship it?",
            "--context",
            "Proof attached.",
        ],
    );
    let id: i64 = d
        .trim()
        .trim_start_matches('#')
        .split_whitespace()
        .next()
        .and_then(|t| t.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok())
        .unwrap();
    let line = ok(&h, &["statusline", "--agent", "crew"]);
    assert!(line.contains("1 verdict"), "{line}");
    let card = ok(
        &h,
        &["telegram", "--decision", &id.to_string(), "--dry-run"],
    );
    assert!(
        card.contains("Silence blocks") && card.contains("nothing sent"),
        "{card}"
    );
    let snap = ok(&h, &["hands", "snapshot", "--json"]);
    assert!(snap.contains("@s1:e"), "{snap}");
    assert!(
        !snap.to_lowercase().contains("password123"),
        "secrets redacted: {snap}"
    );
    let act = run(
        &h,
        &[
            "hands",
            "act",
            "--selector",
            "Shop/button:Pay now",
            "--json",
        ],
    );
    assert!(
        !act.status.success(),
        "risky act without verdict must block"
    );
    let plan = ok(&h, &["precedent", "consolidate", "--dry-run"]);
    assert!(plan.contains("tidy") || plan.contains("·"), "{plan}");
    let doctor = ok(&h, &["hands", "doctor"]);
    assert!(
        doctor.contains("AT-SPI") && doctor.contains("honest label"),
        "{doctor}"
    );
}
