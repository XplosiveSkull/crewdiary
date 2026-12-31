//! Connect system: how a human links their AI agents (Muse, Hermes,
//! Codex, Claude Code, OpenCode, Cursor, Gemini CLI, any CLI/MCP agent)
//! and their own things (calendar .ics, markdown todo, notes folder)
//! into crewdiary. Everything here is local: detection reads PATH and
//! config folders, snippets are text the user pastes, link sync is
//! read-only. Agents get a token identity; only its hash is stored.

use crate::db;
use crate::hook;
use crate::paint;
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

pub struct Tool {
    pub slug: &'static str,
    pub label: &'static str,
    pub default_name: &'static str,
    /// Binary names to look for on PATH.
    pub bins: &'static [&'static str],
    /// Config folders (relative to home) that suggest it's installed.
    pub dirs: &'static [&'static str],
    /// Where the instruction snippet goes, in plain words.
    pub paste_where: &'static str,
    /// Instruction file name for --write-to.
    pub instruction_file: &'static str,
    pub supports_mcp: bool,
    pub blurb: &'static str,
}

pub const TOOLS: &[Tool] = &[
    Tool {
        slug: "muse",
        label: "Muse (Meta Muse personal agent)",
        default_name: "muse",
        bins: &[],
        dirs: &[".muse", "custom-skills"],
        paste_where: "a crewdiary-ops skill file for Muse (./crewdiary-skill/SKILL.md), or paste the block into Muse's standing instructions",
        instruction_file: "SKILL.md",
        supports_mcp: false,
        blurb: "REPORT-ONLY (closed agent, no hook gate): skill + CLI log protocol; scheduled check-ins log runs/decisions",
    },
    Tool {
        slug: "hermes",
        label: "Hermes (Nous Hermes agent)",
        default_name: "hermes",
        bins: &["hermes"],
        dirs: &[".hermes", ".config/hermes"],
        paste_where: "Hermes MCP config (add the crewdiary server JSON) + the instruction block in its system/standing prompt",
        instruction_file: "AGENTS.md",
        supports_mcp: true,
        blurb: "MCP server + instruction snippet",
    },
    Tool {
        slug: "claude-code",
        label: "Claude Code",
        default_name: "claude-code",
        bins: &["claude"],
        dirs: &[".claude"],
        paste_where: "CLAUDE.md in your project (or ~/.claude/CLAUDE.md for every project), plus the MCP JSON in .mcp.json",
        instruction_file: "CLAUDE.md",
        supports_mcp: true,
        blurb: "GATE-CAPABLE: PreToolUse hook blocks risky tools for your verdict + CLAUDE.md + MCP",
    },
    Tool {
        slug: "codex",
        label: "Codex",
        default_name: "codex",
        bins: &["codex"],
        dirs: &[".codex"],
        paste_where: "AGENTS.md in your project, plus the MCP JSON in ~/.codex/config.toml (mcp_servers section)",
        instruction_file: "AGENTS.md",
        supports_mcp: true,
        blurb: "GATE-CAPABLE: hooks.json PreToolUse gate (Bash today) + AGENTS.md + MCP",
    },
    Tool {
        slug: "opencode",
        label: "OpenCode",
        default_name: "opencode",
        bins: &["opencode"],
        dirs: &[".config/opencode"],
        paste_where: "AGENTS.md in your project, plus the MCP JSON in opencode.json",
        instruction_file: "AGENTS.md",
        supports_mcp: true,
        blurb: "GATE-CAPABLE: plugin tool.execute.before gate + AGENTS.md + MCP",
    },
    Tool {
        slug: "cursor",
        label: "Cursor",
        default_name: "cursor",
        bins: &["cursor"],
        dirs: &[".cursor"],
        paste_where: ".cursor/rules/crewdiary.md in your project, plus the MCP JSON in .cursor/mcp.json",
        instruction_file: "AGENTS.md",
        supports_mcp: true,
        blurb: "rules file + MCP server",
    },
    Tool {
        slug: "gemini",
        label: "Gemini CLI",
        default_name: "gemini",
        bins: &["gemini"],
        dirs: &[".gemini"],
        paste_where: "GEMINI.md in your project, plus the MCP JSON in ~/.gemini/settings.json",
        instruction_file: "GEMINI.md",
        supports_mcp: true,
        blurb: "GEMINI.md block + MCP server",
    },
    Tool {
        slug: "mcp",
        label: "Any MCP client",
        default_name: "mcp-agent",
        bins: &[],
        dirs: &[],
        paste_where: "your client's MCP server config (the JSON below) + its instruction/system prompt",
        instruction_file: "AGENTS.md",
        supports_mcp: true,
        blurb: "MCP server config JSON",
    },
    Tool {
        slug: "generic",
        label: "Any other agent (generic CLI protocol)",
        default_name: "my-agent",
        bins: &[],
        dirs: &[],
        paste_where: "the agent's instruction/system prompt, or wrap its launch command with the shell example",
        instruction_file: "AGENTS.md",
        supports_mcp: true,
        blurb: "REPORT-ONLY webhook / CLI / MCP; gate only if your wrapper honours hook exit code 2",
    },
    Tool {
        slug: "api-provider",
        label: "API provider usage (track spend only)",
        default_name: "api-provider",
        bins: &[],
        dirs: &[],
        paste_where: "nowhere — log usage with the CLI verbs from your own script; crewdiary never calls the provider",
        instruction_file: "AGENTS.md",
        supports_mcp: false,
        blurb: "budget tracking for API spend you log yourself",
    },
];

pub fn tool(slug: &str) -> Result<&'static Tool> {
    TOOLS.iter().find(|t| t.slug == slug).with_context(|| {
        format!(
            "unknown agent type '{slug}'. Choose one: {}",
            TOOLS.iter().map(|t| t.slug).collect::<Vec<_>>().join(", ")
        )
    })
}

fn on_path(bin: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let p = dir.join(bin);
        p.is_file() || dir.join(format!("{bin}.exe")).is_file()
    })
}

fn home() -> PathBuf {
    for var in ["HOME", "USERPROFILE"] {
        if let Ok(h) = std::env::var(var) {
            if !h.trim().is_empty() {
                return PathBuf::from(h);
            }
        }
    }
    PathBuf::from(".")
}

pub fn detected(t: &Tool) -> bool {
    t.bins.iter().any(|b| on_path(b)) || t.dirs.iter().any(|d| home().join(d).exists())
}

fn new_token() -> String {
    // 24 random bytes from the OS where available; time+pid fallback.
    let mut buf = [0u8; 24];
    let filled = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_ok();
    if !filled {
        let seed = format!(
            "{}-{}-{:?}",
            std::process::id(),
            db::ts(db::now_local()),
            std::time::SystemTime::now()
        );
        let h = db::sha256_hex(seed.as_bytes());
        return format!("cd_{}", &h[..32]);
    }
    let hex: String = buf.iter().map(|b| format!("{b:02x}")).collect();
    format!("cd_{hex}")
}

pub fn instruction_block(agent: &str) -> String {
    format!(
        "<!-- crewdiary:begin -->\n\
         ## Crewdiary — you report to the crew diary\n\n\
         You are agent `{agent}` in crewdiary, your human's planner + diary.\n\
         Your token is in the CREWDIARY_AGENT_TOKEN environment variable.\n\n\
         SET ONCE, THEN AUTOMATIC — this is your daily diary duty:\n\
         1. Session start: log run-start + add today's intended tasks with\n\
            `crewdiary log task-add --agent {agent} --title \"<task>\"`\n\
            (your own task list — you maintain it, your human just reads it)\n\
         2. During work: log notes + request decisions instead of guessing.\n\
         3. As tasks finish: `crewdiary log task-done --agent {agent} --id <id>`\n\
         4. Session end: run-end with a one-line summary of what you did today.\n\
         The journal then compiles itself; your human never chases you for updates.\n\n\
         At the start of every task, log the run:\n\
         `crewdiary log run-start --agent {agent} --project <project> --title \"<what you are doing>\"`\n\
         (it prints a run id — remember it)\n\n\
         When you finish:\n\
         `crewdiary log run-end --run <id> --status done --summary \"<one line>\" --tokens <n> --cost <usd>`\n\
         (status: done | failed | blocked)\n\n\
         When you need a human decision, do not guess — ask:\n\
         `crewdiary log decision --agent {agent} --title \"<question>\" --context \"<why>\" --options \"<a>|<b>\" --urgency normal`\n\n\
         Notes worth remembering:\n\
         `crewdiary log note --agent {agent} --text \"<note>\"`\n\n\
         Before expensive work, check your budget (exit 2 = over, stop and ask):\n\
         `crewdiary budget check --agent {agent}`\n\n\
         Read standing rules at session start: `crewdiary guidance show`\n\
         (your human edits guidance/schedule/preferences in one place —\n\
         always read the latest before acting).\n\
         Check assignments from your boss at session start:\n\
         `crewdiary log task-list --agent {agent}` — assigned tasks are\n\
         marked in your list; do them in priority order, task-done as you go.\n\
         You cannot approve your own decisions or raise your autonomy/budget —\n\
         those are human-only. Your work appears in the Morning Brief, the\n\
         live widget, and the auto-written journal.\n\
         <!-- crewdiary:end -->"
    )
}

pub fn mcp_config_json(agent: &str, token: &str) -> String {
    serde_json::json!({
        "mcpServers": {
            "crewdiary": {
                "command": "crewdiary",
                "args": ["mcp", "--agent", agent],
                "env": { "CREWDIARY_AGENT_TOKEN": token }
            }
        }
    })
    .to_string()
}

fn shell_wrapper(agent: &str) -> String {
    format!(
        "# Optional wrapper: log any command as a run\n\
         RUN=$(crewdiary log run-start --agent {agent} --title \"$*\")\n\
         \"$@\"; CODE=$?\n\
         crewdiary log run-end --run \"$RUN\" --status $([ $CODE -eq 0 ] && echo done || echo failed) --summary \"exit $CODE\""
    )
}

pub struct ConnectOpts {
    pub name: Option<String>,
    pub autonomy: String,
    pub budget_tokens: Option<i64>,
    pub budget_money: Option<f64>,
    pub write_to: Option<String>,
    pub rotate_token: bool,
}

/// Register (or re-connect) an agent and print exact copy-paste steps.
pub fn connect(conn: &Connection, slug: &str, opts: ConnectOpts) -> Result<()> {
    let t = tool(slug)?;
    if !["watch", "ask", "auto"].contains(&opts.autonomy.as_str()) {
        bail!("autonomy must be watch, ask, or auto");
    }
    if opts.budget_tokens.map(|b| b < 0).unwrap_or(false)
        || opts
            .budget_money
            .map(|m| !m.is_finite() || m < 0.0)
            .unwrap_or(false)
    {
        bail!("budgets must be non-negative");
    }
    let name = opts.name.clone().unwrap_or_else(|| t.default_name.into());
    if name.trim().is_empty() || name.chars().any(|c| c.is_control() || c == '/') {
        bail!("agent name must not be empty or contain control characters or '/'");
    }
    let existing: Option<(i64, Option<String>)> = conn
        .query_row(
            "SELECT id, token_hash FROM agents WHERE name=?1",
            params![name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    let (agent_id, token) = match existing {
        Some((id, Some(ref h))) if !opts.rotate_token && h != "revoked" => {
            // Already connected: keep the token, update settings, reprint steps.
            conn.execute(
                "UPDATE agents SET autonomy=?1, kind=?2, connected_at=?3 WHERE id=?4",
                params![opts.autonomy, slug, db::ts(db::now_local()), id],
            )?;
            (id, None)
        }
        Some((id, _)) => {
            let token = new_token();
            conn.execute(
                "UPDATE agents SET autonomy=?1, kind=?2, connected_at=?3, token_hash=?4 WHERE id=?5",
                params![
                    opts.autonomy,
                    slug,
                    db::ts(db::now_local()),
                    db::sha256_hex(token.as_bytes()),
                    id
                ],
            )?;
            (id, Some(token))
        }
        None => {
            let token = new_token();
            conn.execute(
                "INSERT INTO agents(name, autonomy, kind, connected_at, token_hash, created_at)
                 VALUES (?1,?2,?3,?4,?5,?6)",
                params![
                    name,
                    opts.autonomy,
                    slug,
                    db::ts(db::now_local()),
                    db::sha256_hex(token.as_bytes()),
                    db::ts(db::now_local())
                ],
            )?;
            (conn.last_insert_rowid(), Some(token))
        }
    };
    // Safe default: a budget cap is ON unless the human set one.
    let stored_cap: Option<i64> = conn.query_row(
        "SELECT daily_budget_tokens FROM agents WHERE id=?1",
        params![agent_id],
        |r| r.get(0),
    )?;
    let default_cap = if opts.budget_tokens.is_none() && stored_cap.is_none() {
        conn.execute(
            "UPDATE agents SET daily_budget_tokens=5000000 WHERE id=?1",
            params![agent_id],
        )?;
        Some(5_000_000)
    } else {
        None
    };
    if let Some(bt) = opts.budget_tokens {
        conn.execute(
            "UPDATE agents SET daily_budget_tokens=?1 WHERE id=?2",
            params![bt, agent_id],
        )?;
    }
    if let Some(bm) = opts.budget_money {
        conn.execute(
            "UPDATE agents SET daily_budget_money=?1 WHERE id=?2",
            params![bm, agent_id],
        )?;
    }
    db::log_event(
        conn,
        "agent_connected",
        Some(agent_id),
        None,
        serde_json::json!({"name": name, "kind": slug, "autonomy": opts.autonomy}),
    )?;

    println!(
        "{} {} connected as agent '{}' (autonomy: {}{})",
        paint("32", "✓"),
        t.label,
        name,
        opts.autonomy,
        match (opts.budget_tokens, opts.budget_money) {
            (Some(bt), Some(bm)) => format!(", budget {bt} tokens/day + ${bm:.2}/day"),
            (Some(bt), None) => format!(", budget {bt} tokens/day"),
            (None, Some(bm)) => format!(", budget ${bm:.2}/day"),
            (None, None) => default_cap
                .map(|c| format!(", budget {c} tokens/day (safe default — change: crewdiary agent set-budget {name} --tokens N)"))
                .unwrap_or_default(),
        }
    );
    match &token {
        Some(tok) => {
            println!("\nStep 1 — save this token (shown once; only its hash is stored):");
            println!("  export CREWDIARY_AGENT_TOKEN={tok}");
        }
        None => println!(
            "\nStep 1 — already connected, token unchanged. Lost it? Re-run with --rotate-token."
        ),
    }
    println!(
        "\nStep 2 — paste this instruction block into {}",
        t.paste_where
    );
    println!("\n{}\n", instruction_block(&name));
    if let Some(dir) = &opts.write_to {
        write_instruction_file(Path::new(dir), t, &name)?;
    }
    if t.supports_mcp {
        println!("Step 3 — (recommended) add the MCP server so the agent gets native tools:");
        println!(
            "  {}\n",
            mcp_config_json(&name, token.as_deref().unwrap_or("<your token>"))
        );
        println!("  Tools it gets: log_run_start, log_run_end, request_decision, add_note,");
        println!("  budget_check, read_guidance, read_today_plan. No approve/autonomy/budget tools — human-only.");
    }
    if slug == "generic" || slug == "api-provider" {
        println!("Shell wrapper example:\n{}\n", shell_wrapper(&name));
        println!("Cloud/remote agent? POST the same verbs to the loopback webhook:");
        println!("  crewdiary daemon start --webhook   # 127.0.0.1 only, token required");
        println!("  curl -X POST 127.0.0.1:7879/log -H \"Authorization: Bearer $CREWDIARY_AGENT_TOKEN\" \\");
        println!("       -d '{{\"agent\":\"{name}\",\"kind\":\"note\",\"text\":\"hello\"}}'");
    }
    if slug == "muse" {
        println!("Muse tip: add a scheduled check-in (morning/evening) that logs a run");
        println!("and files decisions into the inbox — the diary then writes itself daily.");
    }
    if hook::is_gate_capable(slug) || slug == "generic" {
        let (where_, snip) = hook::snippet(slug, &name);
        println!("\nAuto-log hook — {}:", hook::capability(slug));
        println!("Paste into {where_}:\n{snip}");
        println!("Risky actions (publish/deploy/delete/spend…) then BLOCK");
        println!("until you approve in the app/inbox. Patterns: crewdiary gate");
    } else {
        println!("\nAuto-log: {}.", hook::capability(slug));
        println!("It reports through the snippet above; it cannot be gated");
        println!("by a hook, so keep its autonomy on ask/watch.");
    }
    println!(
        "\nStep {} — test the round-trip:",
        if t.supports_mcp { 4 } else { 3 }
    );
    println!("  crewdiary connect test {name}");
    println!("\nThen it appears in: crewdiary brief · the live widget · the auto-journal.");
    Ok(())
}

fn write_instruction_file(dir: &Path, t: &Tool, agent: &str) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let file = dir.join(t.instruction_file);
    let block = instruction_block(agent);
    if file.exists() {
        let old = std::fs::read_to_string(&file)?;
        if old.contains("crewdiary:begin") {
            println!(
                "  ({} already has a crewdiary block — left untouched)",
                file.display()
            );
            return Ok(());
        }
        std::fs::write(&file, format!("{old}\n\n{block}\n"))?;
        println!(
            "  {} appended crewdiary block to {}",
            paint("32", "✓"),
            file.display()
        );
    } else {
        let header = if t.slug == "muse" {
            "---\nname: crewdiary-ops\ndescription: Log runs, decisions and notes to crewdiary; read guidance and today's plan.\n---\n\n# Crewdiary ops\n\n"
        } else {
            ""
        };
        std::fs::write(&file, format!("{header}{block}\n"))?;
        println!("  {} wrote {}", paint("32", "✓"), file.display());
    }
    Ok(())
}

/// Wizard home: what's on this machine, what's already connected.
pub fn list(conn: &Connection) -> Result<()> {
    println!("◆ Connect your crew — pick an agent, copy-paste two snippets, done.\n");
    let mut stmt =
        conn.prepare("SELECT name, kind, autonomy, connected_at FROM agents ORDER BY name")?;
    let agents = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for (i, t) in TOOLS.iter().enumerate() {
        let connected = agents
            .iter()
            .find(|(_, kind, _, _)| kind.as_deref() == Some(t.slug));
        let status = match connected {
            Some((name, _, autonomy, _)) => {
                paint("32", &format!("connected as '{name}' ({autonomy})"))
            }
            None if detected(t) => paint("33", "found on this machine"),
            None => "not detected".to_string(),
        };
        println!("  {:>2}. {:<16} {:<44} {}", i + 1, t.slug, t.label, status);
        println!("      {}", t.blurb);
    }
    if !agents.is_empty() {
        println!("\nYour crew:");
        for (name, kind, autonomy, connected_at) in &agents {
            println!(
                "  {:<20} {:<14} autonomy {:<6} {}",
                db::clean(name),
                kind.as_deref().unwrap_or("-"),
                autonomy,
                connected_at
                    .as_ref()
                    .map(|c| format!("connected {c}"))
                    .unwrap_or_else(|| "added manually".into())
            );
        }
    }
    println!("\nConnect one:   crewdiary connect add claude-code");
    println!("               crewdiary connect add muse --name my-agent");
    println!("               crewdiary connect add hermes --autonomy ask --budget-money 5");
    println!("Full guide:    docs/CONNECT.md");
    Ok(())
}

/// Interactive-ish wizard when run in a terminal with no subcommand.
pub fn wizard(conn: &Connection) -> Result<()> {
    list(conn)?;
    if !std::io::stdin().is_terminal() {
        return Ok(());
    }
    print!("\nType a number to connect (or Enter to exit): ");
    std::io::stdout().flush().ok();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        return Ok(());
    }
    let Ok(n) = line.trim().parse::<usize>() else {
        return Ok(());
    };
    let Some(t) = TOOLS.get(n.wrapping_sub(1)) else {
        bail!("pick a number between 1 and {}", TOOLS.len());
    };
    connect(
        conn,
        t.slug,
        ConnectOpts {
            name: None,
            autonomy: "ask".into(),
            budget_tokens: None,
            budget_money: None,
            write_to: None,
            rotate_token: false,
        },
    )
}

/// Round-trip proof: log a run + note as the agent, verify in the ledger.
pub fn test(conn: &Connection, agent: &str) -> Result<()> {
    let aid = db::agent_id(conn, agent)?;
    // Test runs from the human side, so no token needed; it proves the
    // diary side. The agent side is proven when it logs with its token.
    conn.execute(
        "INSERT INTO runs(agent_id, project, title, started_at, ended_at, status, summary)
         VALUES (?1,'crewdiary','[connect test] hello from the diary',?2,?2,'done','round-trip ok')",
        params![aid, db::ts(db::now_local())],
    )?;
    let run_id = conn.last_insert_rowid();
    db::log_event(
        conn,
        "note",
        Some(aid),
        Some("crewdiary"),
        serde_json::json!({"text": format!("connect test ok — {agent} is wired into the diary")}),
    )?;
    db::log_event(
        conn,
        "connect_test",
        Some(aid),
        None,
        serde_json::json!({"run_id": run_id}),
    )?;
    let in_brief: i64 = conn.query_row(
        "SELECT COUNT(*) FROM runs WHERE id=?1 AND status='done'",
        params![run_id],
        |r| r.get(0),
    )?;
    if in_brief != 1 {
        bail!("test run did not land in the ledger — run `crewdiary doctor`");
    }
    println!(
        "{} connect test passed for '{}' (run #{})",
        paint("32", "✓"),
        agent,
        run_id
    );
    println!("  See it:  crewdiary brief   ·   crewdiary widget");
    println!("  Now let the agent log for real — its runs land in the same diary.");
    Ok(())
}

pub fn snippet(slug: &str, name: Option<&str>) -> Result<()> {
    let t = tool(slug)?;
    let agent = name.unwrap_or(t.default_name);
    println!("# {} — paste into {}\n", t.label, t.paste_where);
    println!("{}", instruction_block(agent));
    if t.supports_mcp {
        println!("\n# MCP config\n{}", mcp_config_json(agent, "<your token>"));
    }
    println!("\n# Auto-log hook — {}", hook::capability(slug));
    if hook::is_gate_capable(slug) || slug == "generic" {
        let (where_, snip) = hook::snippet(slug, agent);
        println!("# Paste into {where_}:\n{snip}");
    } else {
        println!("# No hook gate for this agent — it reports via the block above.");
    }
    Ok(())
}

// ---------------- Link your own things ----------------

pub fn link_add(conn: &Connection, kind: &str, path: &str) -> Result<()> {
    if !["ics", "todo", "notes"].contains(&kind) {
        bail!("link kind must be ics, todo, or notes (got '{kind}')");
    }
    let p = Path::new(path);
    if !p.exists() {
        bail!("path does not exist: {path}");
    }
    if kind == "notes" && !p.is_dir() {
        bail!("notes link needs a folder of .md files: {path}");
    }
    if kind != "notes" && !p.is_file() {
        bail!("{kind} link needs a file: {path}");
    }
    let abs = p
        .canonicalize()
        .unwrap_or_else(|_| p.to_path_buf())
        .display()
        .to_string();
    conn.execute(
        "INSERT INTO links(kind, path, created_at) VALUES (?1,?2,?3)
         ON CONFLICT(kind, path) DO UPDATE SET enabled=1",
        params![kind, abs, db::ts(db::now_local())],
    )?;
    db::log_event(
        conn,
        "link_added",
        None,
        None,
        serde_json::json!({"kind": kind, "path": abs}),
    )?;
    println!("{} linked {}: {}", paint("32", "✓"), kind, abs);
    let n = sync_link(conn, kind, &abs)?;
    println!("  synced {n} item(s). The daemon keeps it fresh; or run `crewdiary link sync`.");
    Ok(())
}

pub fn link_list(conn: &Connection) -> Result<()> {
    let mut stmt =
        conn.prepare("SELECT id, kind, path, enabled, last_sync_at FROM links ORDER BY id")?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if rows.is_empty() {
        println!("Nothing linked yet. Link your own things:");
        println!("  crewdiary link add ics ~/calendar.ics        # calendar events → plan");
        println!("  crewdiary link add todo ~/todo.md            # markdown checkboxes → plan");
        println!("  crewdiary link add notes ~/notes             # notes folder → journal notes");
        return Ok(());
    }
    for (id, kind, path, enabled, last) in rows {
        println!(
            "  #{} {:<6} {} {}{}",
            id,
            kind,
            db::clean(&path),
            if enabled == 1 { "" } else { "(disabled) " },
            last.map(|l| format!("· synced {l}")).unwrap_or_default()
        );
    }
    Ok(())
}

pub fn link_remove(conn: &Connection, id: i64) -> Result<()> {
    let n = conn.execute("UPDATE links SET enabled=0 WHERE id=?1", params![id])?;
    if n == 0 {
        bail!("no link #{id}. See: crewdiary link list");
    }
    println!(
        "{} link #{} disabled (already-synced plan items stay)",
        paint("32", "✓"),
        id
    );
    Ok(())
}

pub fn link_sync_all(conn: &Connection) -> Result<usize> {
    let mut stmt = conn.prepare("SELECT kind, path FROM links WHERE enabled=1 ORDER BY id")?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut total = 0;
    for (kind, path) in &rows {
        match sync_link(conn, kind, path) {
            Ok(n) => total += n,
            Err(e) => eprintln!("link sync {kind} {path}: {e:#}"),
        }
    }
    Ok(total)
}

fn upsert_plan(
    conn: &Connection,
    source_key: &str,
    title: &str,
    date: &str,
    time: Option<&str>,
    done: bool,
) -> Result<()> {
    conn.execute(
        "INSERT INTO schedule_items(kind, title, date, time, agent_id, done, created_at, source_key)
         VALUES ('human', ?1, ?2, ?3, NULL, ?4, ?5, ?6)
         ON CONFLICT(source_key) WHERE source_key IS NOT NULL
         DO UPDATE SET title=?1, date=?2, time=?3, done=?4",
        params![
            title,
            date,
            time,
            done as i64,
            db::ts(db::now_local()),
            source_key
        ],
    )?;
    Ok(())
}

fn sync_link(conn: &Connection, kind: &str, path: &str) -> Result<usize> {
    let n = match kind {
        "ics" => sync_ics(conn, path)?,
        "todo" => sync_todo(conn, path)?,
        "notes" => sync_notes(conn, path)?,
        _ => bail!("unknown link kind {kind}"),
    };
    conn.execute(
        "UPDATE links SET last_sync_at=?1 WHERE kind=?2 AND path=?3",
        params![db::ts(db::now_local()), kind, path],
    )?;
    Ok(n)
}

/// Minimal .ics reader: VEVENT UID/DTSTART/SUMMARY. Recurring events sync
/// their first occurrence only (documented limit). Read-only.
fn sync_ics(conn: &Connection, path: &str) -> Result<usize> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
    // Unfold continuation lines.
    let unfolded = text.replace("\r\n ", "").replace("\n ", "");
    let today = db::today();
    let mut count = 0;
    for event in unfolded.split("BEGIN:VEVENT").skip(1) {
        let get = |key: &str| -> Option<String> {
            event.lines().find_map(|l| {
                let l = l.trim_end_matches('\r');
                let (k, v) = l.split_once(':')?;
                if k.split(';').next() == Some(key) {
                    Some(v.trim().to_string())
                } else {
                    None
                }
            })
        };
        let (Some(summary), Some(dtstart)) = (get("SUMMARY"), get("DTSTART")) else {
            continue;
        };
        let uid = get("UID").unwrap_or_else(|| summary.clone());
        // DTSTART forms: 20261225, 20261225T183000, 20261225T130000Z
        let digits: String = dtstart.chars().filter(|c| c.is_ascii_digit()).collect();
        if digits.len() < 8 {
            continue;
        }
        let date = format!("{}-{}-{}", &digits[0..4], &digits[4..6], &digits[6..8]);
        let Ok(parsed) = chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d") else {
            continue;
        };
        if parsed < today - chrono::Duration::days(7) || parsed > today + chrono::Duration::days(60)
        {
            continue;
        }
        let time = if digits.len() >= 12 {
            Some(format!("{}:{}", &digits[8..10], &digits[10..12]))
        } else {
            None
        };
        let title = summary.replace("\\,", ",").replace("\\n", " ");
        upsert_plan(
            conn,
            &format!("ics:{uid}:{date}"),
            &db::clean_line(&title),
            &date,
            time.as_deref(),
            false,
        )?;
        count += 1;
    }
    Ok(count)
}

/// Markdown todo: `- [ ] title 2026-12-26 18:30` / `- [x] done thing`.
fn sync_todo(conn: &Connection, path: &str) -> Result<usize> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {path}"))?;
    let mut count = 0;
    for line in text.lines() {
        let l = line.trim();
        let (done, rest) = if let Some(r) = l.strip_prefix("- [ ]") {
            (false, r)
        } else if let Some(r) = l.strip_prefix("- [x]").or_else(|| l.strip_prefix("- [X]")) {
            (true, r)
        } else {
            continue;
        };
        let mut date = db::today().format("%Y-%m-%d").to_string();
        let mut time: Option<String> = None;
        let mut title_words: Vec<&str> = Vec::new();
        for w in rest.split_whitespace() {
            if chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d").is_ok() {
                date = w.to_string();
            } else if crate::features::valid_time(w).is_ok() {
                time = Some(w.to_string());
            } else {
                title_words.push(w);
            }
        }
        let title = title_words.join(" ");
        if title.is_empty() {
            continue;
        }
        let key = format!("todo:{}:{}", path, &db::sha256_hex(title.as_bytes())[..12]);
        upsert_plan(
            conn,
            &key,
            &db::clean_line(&title),
            &date,
            time.as_deref(),
            done,
        )?;
        count += 1;
    }
    Ok(count)
}

/// Notes folder: .md files touched today/yesterday become journal notes
/// (filename + first heading), once per file version. Read-only.
fn sync_notes(conn: &Connection, path: &str) -> Result<usize> {
    let mut count = 0;
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(48 * 3600);
    for entry in std::fs::read_dir(path).with_context(|| format!("reading {path}"))? {
        let entry = entry?;
        let p = entry.path();
        if p.extension().map(|e| e != "md").unwrap_or(true) {
            continue;
        }
        let meta = entry.metadata()?;
        if meta.modified().map(|m| m < cutoff).unwrap_or(true) {
            continue;
        }
        let stamp = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let key = format!("notes:{}:{stamp}", p.display());
        let seen: i64 = conn.query_row(
            "SELECT COUNT(*) FROM events WHERE kind='note' AND payload_json LIKE ?1",
            params![format!("%\"source_key\":\"{key}\"%")],
            |r| r.get(0),
        )?;
        if seen > 0 {
            continue;
        }
        let content = std::fs::read_to_string(&p).unwrap_or_default();
        let heading = content
            .lines()
            .find(|l| l.starts_with("# "))
            .map(|l| l.trim_start_matches("# ").trim().to_string())
            .unwrap_or_else(|| {
                p.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "note".into())
            });
        db::log_event(
            conn,
            "note",
            None,
            None,
            serde_json::json!({
                "text": format!("📝 {} — {}", db::clean_line(&heading), p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()),
                "source_key": key,
            }),
        )?;
        count += 1;
    }
    Ok(count)
}

/// Revoke an agent's identity: its token stops working immediately,
/// everywhere (CLI env, MCP, webhook). History stays — append-only.
/// Re-connecting issues a fresh token.
pub fn revoke(conn: &Connection, agent: &str) -> Result<()> {
    let aid = db::agent_id(conn, agent)?;
    conn.execute(
        "UPDATE agents SET token_hash='revoked', connected_at=NULL WHERE id=?1",
        params![aid],
    )?;
    db::log_event(
        conn,
        "agent_revoked",
        Some(aid),
        None,
        serde_json::json!({"name": agent}),
    )?;
    println!(
        "{} '{}' revoked — its token no longer works anywhere. History kept.",
        paint("32", "✓"),
        agent
    );
    println!("  Re-connect anytime:  crewdiary connect add <type> --name {agent} --rotate-token");
    Ok(())
}
