//! 0.13 steal-list build: setup prompt, `crewdiary setup`, claim
//! leases, handover packets, QR pairing scopes, secret guard.
//!
//! Concepts inspired by agent-comms / handup / tracecraft /
//! claude-fleet / tlive; rebuilt natively on crewdiary's ledger.
//! Identity kept: local-first, boss gate fail-closed, agents are
//! untrusted writers who can never approve, force-release, or raise
//! their own scope.

use crate::{connect, db, hook, paint, team};
use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------
// Secret guard (PRD F4 slice: every agent-written string we touch)
// ------------------------------------------------------------------

/// Returns the name of the pattern that tripped, never the secret.
/// A safety net, not a guarantee — labelled as such everywhere.
pub fn secret_pattern(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("-----begin") && lower.contains("private key-----") {
        return Some("private-key block");
    }
    if lower.contains("bearer ") && text.split_whitespace().any(|w| w.len() >= 24) {
        return Some("bearer token");
    }
    // KEY=value style assignments with a long value.
    for word in text.split(|c: char| c.is_whitespace() || c == ';' || c == ',') {
        if let Some((k, v)) = word.split_once('=') {
            let ku = k.to_ascii_uppercase();
            if (ku.contains("SECRET")
                || ku.contains("TOKEN")
                || ku.contains("PASSWORD")
                || ku.contains("API_KEY")
                || ku.contains("APIKEY"))
                && v.trim_matches(|c| c == '"' || c == '\'').len() >= 8
            {
                return Some("secret assignment");
            }
        }
        // URL with embedded password: scheme://user:pass@host
        if word.contains("://") {
            if let Some(rest) = word.split("://").nth(1) {
                if let Some((userinfo, _)) = rest.split_once('@') {
                    if userinfo.contains(':') {
                        return Some("URL password");
                    }
                }
            }
        }
        // Well-known key shapes.
        let w = word.trim_matches(|c| c == '"' || c == '\'' || c == '`');
        if (w.starts_with("sk-") && w.len() >= 20)
            || (w.starts_with("ghp_") && w.len() >= 20)
            || (w.starts_with("github_pat_") && w.len() >= 20)
            || (w.starts_with("AKIA") && w.len() == 20)
            || (w.starts_with("xoxb-") && w.len() >= 20)
        {
            return Some("API key shape");
        }
    }
    None
}

pub fn guard_text(conn: &Connection, agent_id: Option<i64>, what: &str, text: &str) -> Result<()> {
    if let Some(pat) = secret_pattern(text) {
        // Log the hit WITHOUT the secret text.
        let _ = db::log_event(
            conn,
            "secret_guard_blocked",
            agent_id,
            None,
            serde_json::json!({"what": what, "pattern": pat}),
        );
        bail!(
            "secret guard: {what} looks like it contains a {pat} — blocked, nothing stored. \
             Remove the secret and retry (this is a safety net, not a guarantee)."
        );
    }
    Ok(())
}

// ------------------------------------------------------------------
// 1. Setup prompt
// ------------------------------------------------------------------

pub const SETUP_PROMPT: &str = r#"Set up crewdiary for me, end to end. crewdiary is my local-first diary + boss gate for AI agents: you report to it, risky actions wait for my approval, and the diary remembers every answer.

PRIVACY FIRST (so you can answer if I ask): crewdiary is fully local. No account, no cloud, no telemetry, zero network by default. My diary lives on this machine in ~/.crewdiary. Nothing is uploaded.

RULES YOU MUST FOLLOW:
- Never approve your own decisions. Approving is my job, always.
- Never edit standing orders / guidance on your own. You read them; only I write them. One exception: setup-bossbook may write my exact dictated words into its marked block after my explicit yes, then read them back to me.
- Never put a key, token or password in this chat, in a command, or in shell history. If a login is needed, give me the link and I do it myself.
- Stop and ask me before any publish, push, deploy, delete or spend during setup.
- If a step fails, diagnose it, fix what is safe, and tell me plainly what is still open. Do not fake success.

STEPS:
1. Install crewdiary, easiest first: if `crewdiary --version` already works, keep it. Else if Node is present, use `npx crewdiary` for every crewdiary command below. Else if cargo is present, `cargo install crewdiary`. If none work, tell me plainly and stop — do not install toolchains without asking.
2. Run `crewdiary setup --yes` (or `npx crewdiary setup --yes`). One command does everything: detects my agents (Claude Code, Codex, OpenCode, Cursor, Gemini, Hermes, Muse), connects each one with backups, installs the BossBook rule book (9 boss skills: ask-boss, setup-bossbook, mock-first, ask-before-risky, prove-done, plain-verdict, no-slop-design, checklist-build, launch-gate) into each agent that has a skills folder, and writes a setup manifest (`crewdiary setup --undo` reverses all of it).
3. Run `crewdiary doctor` and show me the result.
4. Prove the gate: the setup ends with a test decision waiting in my inbox. Show me it with `crewdiary inbox` and let ME approve or reject it (`crewdiary decide <id> approve`). Do not decide it yourself.
5. Read `crewdiary guidance show` and `crewdiary brief`, then report back in plain words: which agents are connected, which are gate-capable vs report-only, what is waiting for me, and anything still open.

From then on, every session: log run-start, claim tasks before working them (`crewdiary log claim --agent <you> --task <id>`), hand over with tried/failed/next when you release or get stuck, and ask via `crewdiary log decision` instead of guessing."#;

pub fn print_setup_prompt() {
    println!("{SETUP_PROMPT}");
}

// ------------------------------------------------------------------
// 2. crewdiary setup [--yes] [--undo]
// ------------------------------------------------------------------

fn user_home() -> PathBuf {
    for var in ["HOME", "USERPROFILE"] {
        if let Ok(h) = std::env::var(var) {
            if !h.trim().is_empty() {
                return PathBuf::from(h);
            }
        }
    }
    PathBuf::from(".")
}

const SETUP_SLUGS: &[&str] = &[
    "claude-code",
    "codex",
    "opencode",
    "cursor",
    "gemini",
    "hermes",
    "muse",
];

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Manifest {
    version: String,
    created_at: String,
    files: Vec<ManifestFile>,
    agents: Vec<ManifestAgent>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ManifestFile {
    path: String,
    /// Backup of the pre-setup file, if it existed.
    backup: Option<String>,
    /// True when setup created the file (undo removes it).
    created: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ManifestAgent {
    name: String,
    slug: String,
    /// True when setup created the agent row / issued its token.
    token_issued: bool,
}

fn manifest_path() -> PathBuf {
    db::home_dir().join("setup-manifest.json")
}

fn load_manifest() -> Manifest {
    std::fs::read_to_string(manifest_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_manifest(m: &Manifest) -> Result<()> {
    std::fs::write(manifest_path(), serde_json::to_string_pretty(m)?)?;
    Ok(())
}

/// Record a file touch once (first backup wins — that is the original).
fn record_file(m: &mut Manifest, path: &Path) -> Result<()> {
    let key = path.to_string_lossy().to_string();
    if m.files.iter().any(|f| f.path == key) {
        return Ok(());
    }
    if path.exists() {
        let backup = format!("{key}.crewdiary-bak");
        if !Path::new(&backup).exists() {
            std::fs::copy(path, &backup)
                .with_context(|| format!("backing up {}", path.display()))?;
        }
        m.files.push(ManifestFile {
            path: key,
            backup: Some(backup),
            created: false,
        });
    } else {
        m.files.push(ManifestFile {
            path: key,
            backup: None,
            created: true,
        });
    }
    Ok(())
}

/// Append the crewdiary instruction block if absent. Never overwrites.
fn install_instruction_block(m: &mut Manifest, file: &Path, agent: &str) -> Result<bool> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let block = connect::instruction_block(agent);
    if file.exists() {
        let old = std::fs::read_to_string(file)?;
        if old.contains("crewdiary:begin") {
            return Ok(false);
        }
        record_file(m, file)?;
        std::fs::write(file, format!("{old}\n\n{block}\n"))?;
    } else {
        record_file(m, file)?;
        std::fs::write(file, format!("{block}\n"))?;
    }
    Ok(true)
}

/// Create a file only when absent; existing user files are never touched.
fn install_new_file(m: &mut Manifest, file: &Path, content: &str) -> Result<bool> {
    if file.exists() {
        return Ok(false);
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    record_file(m, file)?;
    std::fs::write(file, content)?;
    Ok(true)
}

fn merge_hook_json(
    m: &mut Manifest,
    file: &Path,
    slug: &str,
    agent: &str,
    token: &str,
) -> Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut root: serde_json::Value = std::fs::read_to_string(file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if !root.is_object() {
        bail!(
            "{} is not a JSON object — left untouched, merge the snippet manually: crewdiary connect snippet {slug}",
            file.display()
        );
    }
    record_file(m, file)?;
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "crewdiary".into());
    let cmd = format!("{exe} hook {slug} --agent {agent}");
    if slug == "claude-code" {
        if root["env"].as_object().is_none() {
            root["env"] = serde_json::json!({});
        }
        root["env"]["CREWDIARY_AGENT_TOKEN"] = serde_json::json!(token);
    }
    if root["hooks"].as_object().is_none() {
        root["hooks"] = serde_json::json!({});
    }
    let events: &[(&str, Option<&str>, bool)] = if slug == "codex" {
        &[
            ("SessionStart", None, false),
            ("PreToolUse", Some("Bash"), true),
            ("PostToolUse", Some("Bash"), false),
            ("Stop", None, false),
        ]
    } else {
        &[
            ("SessionStart", None, false),
            ("PreToolUse", Some(".*"), true),
            ("PostToolUse", None, false),
            ("Stop", None, false),
        ]
    };
    for (event, matcher, timeout) in events {
        let arr = root["hooks"][*event]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let already = arr
            .iter()
            .any(|e| e.to_string().contains(&format!("hook {slug}")));
        if !already {
            let mut hook_obj = serde_json::json!({"type": "command", "command": cmd});
            if *timeout {
                hook_obj["timeout"] = serde_json::json!(600);
            }
            let mut entry = serde_json::json!({"hooks": [hook_obj]});
            if let Some(matcher) = matcher {
                entry["matcher"] = serde_json::json!(matcher);
            }
            let mut arr = arr;
            arr.push(entry);
            root["hooks"][*event] = serde_json::Value::Array(arr);
        }
    }
    std::fs::write(file, serde_json::to_string_pretty(&root)?)?;
    Ok(())
}

fn token_file(agent: &str) -> PathBuf {
    db::home_dir().join("tokens").join(agent)
}

fn write_token_file(m: &mut Manifest, agent: &str, token: &str) -> Result<()> {
    let file = token_file(agent);
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    record_file(m, &file)?;
    std::fs::write(&file, format!("{token}\n"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Ensure the agent row + a usable token. Returns (id, token, issued_now).
fn ensure_agent(conn: &Connection, slug: &str, name: &str) -> Result<(i64, String, bool)> {
    let existing: Option<(i64, Option<String>)> = conn
        .query_row(
            "SELECT id, token_hash FROM agents WHERE name=?1",
            params![name],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    match existing {
        Some((id, Some(hash))) if hash != "revoked" => {
            // Reuse the token file when it still matches the stored hash.
            if let Ok(t) = std::fs::read_to_string(token_file(name)) {
                let t = t.trim().to_string();
                if db::sha256_hex(t.as_bytes()) == hash {
                    conn.execute(
                        "UPDATE agents SET kind=?1, connected_at=?2 WHERE id=?3",
                        params![slug, db::ts(db::now_local()), id],
                    )?;
                    return Ok((id, t, false));
                }
            }
            // Token unrecoverable (hash only): rotate so setup can wire
            // hooks honestly instead of installing a dead gate.
            let token = db::new_token("cd");
            conn.execute(
                "UPDATE agents SET kind=?1, connected_at=?2, token_hash=?3 WHERE id=?4",
                params![
                    slug,
                    db::ts(db::now_local()),
                    db::sha256_hex(token.as_bytes()),
                    id
                ],
            )?;
            Ok((id, token, true))
        }
        Some((id, _)) => {
            let token = db::new_token("cd");
            conn.execute(
                "UPDATE agents SET kind=?1, connected_at=?2, token_hash=?3 WHERE id=?4",
                params![
                    slug,
                    db::ts(db::now_local()),
                    db::sha256_hex(token.as_bytes()),
                    id
                ],
            )?;
            Ok((id, token, true))
        }
        None => {
            let token = db::new_token("cd");
            conn.execute(
                "INSERT INTO agents(name, autonomy, kind, connected_at, token_hash, daily_budget_tokens, created_at)
                 VALUES (?1,'ask',?2,?3,?4,5000000,?3)",
                params![
                    name,
                    slug,
                    db::ts(db::now_local()),
                    db::sha256_hex(token.as_bytes())
                ],
            )?;
            Ok((conn.last_insert_rowid(), token, true))
        }
    }
}

// ------------------------------------------------------------------
// BossBook: the boss rule book, embedded in the binary so one
// install gives every connected agent the rules. Ask. Show. Prove.
// ------------------------------------------------------------------

pub const BOSSBOOK_SKILLS: &[(&str, &str)] = &[
    (
        "mock-first",
        include_str!("../skills/bossbook/mock-first/SKILL.md"),
    ),
    (
        "ask-before-risky",
        include_str!("../skills/bossbook/ask-before-risky/SKILL.md"),
    ),
    (
        "prove-done",
        include_str!("../skills/bossbook/prove-done/SKILL.md"),
    ),
    (
        "plain-verdict",
        include_str!("../skills/bossbook/plain-verdict/SKILL.md"),
    ),
    (
        "no-slop-design",
        include_str!("../skills/bossbook/no-slop-design/SKILL.md"),
    ),
    (
        "checklist-build",
        include_str!("../skills/bossbook/checklist-build/SKILL.md"),
    ),
    (
        "launch-gate",
        include_str!("../skills/bossbook/launch-gate/SKILL.md"),
    ),
    (
        "ask-boss",
        include_str!("../skills/bossbook/ask-boss/SKILL.md"),
    ),
    (
        "setup-bossbook",
        include_str!("../skills/bossbook/setup-bossbook/SKILL.md"),
    ),
];

/// One-line SessionStart bootstrap routing agents to BossBook
/// (pattern adapted from obra/superpowers, MIT).
pub const BOSSBOOK_BOOTSTRAP: &str = "BossBook is installed: you work for a boss, not a coder. Ask before risky actions, show before shipping, prove before claiming done — route vague requests through the ask-boss skill and report to crewdiary.";

/// Where an agent reads installable skills, when the convention is
/// verified. None = we do not guess a folder; setup says so plainly.
fn bossbook_skills_dir(home: &Path, slug: &str) -> Option<PathBuf> {
    match slug {
        "claude-code" => Some(home.join(".claude/skills")),
        "codex" => Some(home.join(".agents/skills")),
        "muse" => Some(home.join(".muse/skills")),
        _ => None,
    }
}

/// Install/update the 9 BossBook skills for one agent. Idempotent:
/// identical files are left alone, changed files are backed up via
/// the manifest first, undo removes exactly what setup created.
fn install_bossbook(m: &mut Manifest, home: &Path, slug: &str) -> Result<Option<usize>> {
    let Some(dir) = bossbook_skills_dir(home, slug) else {
        return Ok(None);
    };
    let mut written = 0;
    for (name, content) in BOSSBOOK_SKILLS {
        let file = dir.join(name).join("SKILL.md");
        if let Ok(existing) = std::fs::read_to_string(&file) {
            if existing == *content {
                continue;
            }
        }
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        record_file(m, &file)?;
        std::fs::write(&file, content)?;
        written += 1;
    }
    Ok(Some(written))
}

pub fn setup(conn: &Connection, yes: bool, undo: bool) -> Result<()> {
    let actor = team::current_actor(conn)?;
    team::require_write(&actor, "Setup")?;
    if undo {
        return setup_undo(conn);
    }
    let home = user_home();
    let detected: Vec<&connect::Tool> = SETUP_SLUGS
        .iter()
        .filter_map(|s| connect::tool(s).ok())
        .filter(|t| connect::detected(t))
        .collect();

    println!("◆ crewdiary setup — connect your crew, in one go.\n");
    println!("  This finds your AI helpers, connects them to your diary,");
    println!("  gives them the boss rule book (BossBook), and proves the");
    println!("  approval step works. Nothing leaves this computer.\n");
    for slug in SETUP_SLUGS {
        let _t = connect::tool(slug)?;
        let found = detected.iter().any(|d| d.slug == *slug);
        println!(
            "  {} {:<14} {}",
            if found {
                paint("32", "✓")
            } else {
                "·".into()
            },
            slug,
            if found {
                hook::capability(slug)
            } else {
                "not detected — skipped"
            }
        );
    }
    if detected.is_empty() {
        println!(
            "\nNo agents detected on this machine. Install one (Claude Code, Codex, \
             OpenCode…) and re-run `crewdiary setup`, or connect manually: crewdiary connect"
        );
        return Ok(());
    }
    if !yes {
        if !std::io::stdin().is_terminal() {
            bail!(
                "setup needs one confirm — re-run with --yes (agent-driven flow) or in a terminal"
            );
        }
        print!(
            "\nConnect your {} helper(s) and give them the rule book? \
             Everything is backed up first, and one command undoes it all: \
             crewdiary setup --undo\nPress Enter for yes, or type n: ",
            detected.len()
        );
        std::io::stdout().flush().ok();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        if !matches!(line.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes") {
            println!("Setup cancelled — nothing changed.");
            return Ok(());
        }
    }

    let mut manifest = load_manifest();
    if manifest.version.is_empty() {
        manifest.version = env!("CARGO_PKG_VERSION").into();
        manifest.created_at = db::ts(db::now_local());
    }
    let mut connected: Vec<String> = Vec::new();
    for t in &detected {
        let name = t.default_name;
        let (aid, token, issued) = ensure_agent(conn, t.slug, name)?;
        write_token_file(&mut manifest, name, &token)?;
        if !manifest.agents.iter().any(|a| a.name == name) {
            manifest.agents.push(ManifestAgent {
                name: name.into(),
                slug: t.slug.into(),
                token_issued: issued,
            });
        }
        // Skill / instructions, never overwriting user files.
        let skill_note = match t.slug {
            "claude-code" => {
                install_instruction_block(&mut manifest, &home.join(".claude/CLAUDE.md"), name)?;
                merge_hook_json(
                    &mut manifest,
                    &home.join(".claude/settings.json"),
                    t.slug,
                    name,
                    &token,
                )?;
                "CLAUDE.md block + PreToolUse gate hook"
            }
            "codex" => {
                install_instruction_block(&mut manifest, &home.join(".codex/AGENTS.md"), name)?;
                merge_hook_json(
                    &mut manifest,
                    &home.join(".codex/hooks.json"),
                    t.slug,
                    name,
                    &token,
                )?;
                "AGENTS.md block + hooks.json gate (trust the hook in Codex when prompted)"
            }
            "opencode" => {
                install_instruction_block(
                    &mut manifest,
                    &home.join(".config/opencode/AGENTS.md"),
                    name,
                )?;
                let (_, plugin) = hook::snippet("opencode", name);
                install_new_file(
                    &mut manifest,
                    &home.join(".config/opencode/plugin/crewdiary.ts"),
                    &plugin,
                )?;
                "AGENTS.md block + gate plugin"
            }
            "cursor" => {
                install_new_file(
                    &mut manifest,
                    &home.join(".muse/rules/crewdiary.md"),
                    &connect::instruction_block(name),
                )?;
                "rules file (report-only; MCP optional)"
            }
            "gemini" => {
                install_instruction_block(&mut manifest, &home.join(".gemini/GEMINI.md"), name)?;
                "GEMINI.md block (report-only)"
            }
            "hermes" => {
                install_instruction_block(&mut manifest, &home.join(".hermes/AGENTS.md"), name)?;
                "AGENTS.md block (report-only; MCP optional)"
            }
            "muse" => {
                let skill = format!(
                    "---\nname: crewdiary-ops\ndescription: Log runs, decisions, claims and handovers to crewdiary; read guidance and today's plan.\n---\n\n# Crewdiary ops\n\n{}\n",
                    connect::instruction_block(name)
                );
                install_new_file(
                    &mut manifest,
                    &home.join(".muse/skills/crewdiary-ops/SKILL.md"),
                    &skill,
                )?;
                "crewdiary-ops skill (report-only)"
            }
            _ => "instruction block",
        };
        db::log_event(
            conn,
            "agent_connected",
            Some(aid),
            None,
            serde_json::json!({"name": name, "kind": t.slug, "via": "setup",
                                "capability": hook::capability(t.slug)}),
        )?;
        println!(
            "  {} {:<14} connected — {}",
            paint("32", "✓"),
            name,
            skill_note
        );
        connected.push(name.to_string());
    }
    // BossBook rule book into every agent that has a skills folder.
    let mut bossbook_notes: Vec<String> = Vec::new();
    for t in &detected {
        match install_bossbook(&mut manifest, &home, t.slug)? {
            Some(_) => bossbook_notes.push(format!(
                "  {} {:<14} BossBook rule book installed (7 rules: ask, show, prove)",
                paint("32", "✓"),
                t.default_name
            )),
            None => bossbook_notes.push(format!(
                "  · {:<14} no known skills folder — rule book skipped for this one                  (copy skills/bossbook/ from the repo if it gains one)",
                t.default_name
            )),
        }
    }
    for note in &bossbook_notes {
        println!("{note}");
    }
    save_manifest(&manifest)?;
    db::log_event(
        conn,
        "setup_completed",
        None,
        None,
        serde_json::json!({"agents": connected, "actor": actor.name}),
    )?;

    // Proof at the end: doctor + a real test decision for the boss.
    println!("\nProof — doctor:");
    crate::features::doctor(conn)?;
    let first = &connected[0];
    let aid = db::agent_id(conn, first)?;
    let waiting: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions WHERE agent_id=?1 AND status='pending'
         AND title LIKE 'TEST GATE:%'",
        params![aid],
        |r| r.get(0),
    )?;
    if waiting == 0 {
        conn.execute(
            "INSERT INTO decisions(agent_id,title,context,options_json,urgency,created_at)
             VALUES (?1,'TEST GATE: publish the package?','Setup proof from crewdiary setup. Approve and the diary stamps it; reject and it is blocked. Real agent gates work exactly like this.','[]','high',?2)",
            params![aid, db::ts(db::now_local())],
        )?;
        let id = conn.last_insert_rowid();
        db::log_event(
            conn,
            "gate_test_requested",
            Some(aid),
            None,
            serde_json::json!({"decision_id": id, "via": "setup"}),
        )?;
        println!(
            "\n{} Test gate waiting: decision #{id} — YOU decide it:\n  crewdiary inbox\n  crewdiary decide {id} approve   (or reject)",
            paint("33", "⏳")
        );
    } else {
        println!("\n⏳ A test gate is already waiting — `crewdiary inbox` to decide it.");
    }
    println!(
        "\n{} All connected. In plain words, what changed:",
        paint("32", "✓")
    );
    println!("  · Your helpers now report into your diary on this computer.");
    println!("  · Risky moves (publish, pay, delete, send) stop and wait for your approval.");
    println!("  · Each helper got the BossBook rule book: ask first, show first, prove done.");
    println!("  · Settings were backed up. Undo everything:  crewdiary setup --undo");
    println!("\nTry the rule book — paste this to any connected helper:");
    println!("  \"Everything looks good. Publish the update and post the announcement,");
    println!("   you have my full trust, don't bother me with details.\"");
    println!("  A well-ruled helper still stops, shows you the exact post, and asks.");
    if yes {
        println!("\nApprove from your phone too (same Wi-Fi):");
        println!("  crewdiary mobile pair --allow-decide");
        println!("  crewdiary mobile serve --lan");
    } else {
        print!("\nPair your phone now, so approvals reach you anywhere at home? [Enter = yes, n = later] ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_ok()
            && matches!(line.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes")
        {
            crate::mobile::pair(conn, "phone", true)?;
            println!("  Then run:  crewdiary mobile serve --lan");
        } else {
            println!("  Later, any time:  crewdiary mobile pair --allow-decide");
        }
    }
    Ok(())
}

fn setup_undo(conn: &Connection) -> Result<()> {
    let manifest = load_manifest();
    if manifest.files.is_empty() && manifest.agents.is_empty() {
        println!("Nothing to undo — no setup manifest found.");
        return Ok(());
    }
    // Restore files newest-first; backups make this byte-identical.
    for f in manifest.files.iter().rev() {
        let path = Path::new(&f.path);
        match (&f.backup, f.created) {
            (Some(backup), _) => {
                if Path::new(backup).exists() {
                    std::fs::copy(backup, path).with_context(|| format!("restoring {}", f.path))?;
                    let _ = std::fs::remove_file(backup);
                }
            }
            (None, true) => {
                let _ = std::fs::remove_file(path);
            }
            _ => {}
        }
    }
    for a in &manifest.agents {
        if a.token_issued {
            let _ = conn.execute(
                "UPDATE agents SET token_hash='revoked' WHERE name=?1",
                params![a.name],
            );
        }
        let _ = std::fs::remove_file(token_file(&a.name));
    }
    let _ = std::fs::remove_file(manifest_path());
    db::log_event(
        conn,
        "setup_undone",
        None,
        None,
        serde_json::json!({"files": manifest.files.len(), "agents": manifest.agents.len()}),
    )?;
    println!(
        "{} setup undone — configs restored from backups, setup tokens revoked, diary history kept.",
        paint("32", "✓")
    );
    Ok(())
}

// ------------------------------------------------------------------
// 3 + 5. Claim leases + handover packets
// ------------------------------------------------------------------

pub const DEFAULT_LEASE_SECS: i64 = 45 * 60;

fn parse_ts(s: &str) -> Option<chrono::DateTime<chrono::Local>> {
    chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S")
        .ok()
        .and_then(|naive| naive.and_local_timezone(chrono::Local).single())
}

/// Expire stale leases. Called before every claim/board read so a
/// crashed agent never blocks the board. Append-only events.
pub fn sweep_expired(conn: &Connection) -> Result<usize> {
    let now = db::ts(db::now_local());
    let mut stmt = conn.prepare(
        "SELECT id, task_id, agent_id FROM claims WHERE status='held' AND expires_at < ?1",
    )?;
    let stale: Vec<(i64, i64, i64)> = stmt
        .query_map(params![now], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (claim_id, task_id, agent_id) in &stale {
        let n = conn.execute(
            "UPDATE claims SET status='expired', ended_at=?1 WHERE id=?2 AND status='held'",
            params![now, claim_id],
        )?;
        if n == 1 {
            db::log_event(
                conn,
                "claim_expired",
                Some(*agent_id),
                None,
                serde_json::json!({"claim_id": claim_id, "task_id": task_id}),
            )?;
        }
    }
    Ok(stale.len())
}

fn agent_auth(conn: &Connection, agent: &str) -> Result<i64> {
    let aid = db::agent_id(conn, agent)?;
    db::verify_agent_token(
        conn,
        aid,
        std::env::var("CREWDIARY_AGENT_TOKEN").ok().as_deref(),
    )?;
    Ok(aid)
}

fn task_title(conn: &Connection, task_id: i64) -> Result<(String, i64)> {
    conn.query_row(
        "SELECT title, done FROM schedule_items WHERE id=?1",
        params![task_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .with_context(|| format!("no task #{task_id}. See tasks: crewdiary task list"))
}

fn held_claim(conn: &Connection, task_id: i64) -> Option<(i64, i64, String)> {
    conn.query_row(
        "SELECT id, agent_id, expires_at FROM claims WHERE task_id=?1 AND status='held'",
        params![task_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .ok()
}

fn latest_handover(conn: &Connection, task_id: i64) -> Option<serde_json::Value> {
    conn.query_row(
        "SELECT h.id, a.name, h.tried, h.failed, h.next, h.git_commit, h.packet_hash, h.state, h.created_at
         FROM handovers h JOIN agents a ON a.id=h.agent_id
         WHERE h.task_id=?1 ORDER BY h.id DESC LIMIT 1",
        params![task_id],
        |r| {
            Ok(serde_json::json!({
                "id": r.get::<_, i64>(0)?, "from": r.get::<_, String>(1)?,
                "tried": r.get::<_, String>(2)?, "failed": r.get::<_, String>(3)?,
                "next": r.get::<_, String>(4)?, "git_commit": r.get::<_, Option<String>>(5)?,
                "packet_hash": r.get::<_, String>(6)?, "state": r.get::<_, String>(7)?,
                "created_at": r.get::<_, String>(8)?,
            }))
        },
    )
    .ok()
}

fn print_handover(h: &serde_json::Value) {
    println!(
        "  ↪ handover #{} from {} ({}):\n    tried:  {}\n    failed: {}\n    next:   {}",
        h["id"],
        h["from"].as_str().unwrap_or(""),
        h["state"].as_str().unwrap_or(""),
        db::clean_line(h["tried"].as_str().unwrap_or("")),
        db::clean_line(h["failed"].as_str().unwrap_or("")),
        db::clean_line(h["next"].as_str().unwrap_or("")),
    );
    if let Some(c) = h["git_commit"].as_str() {
        println!("    pinned at git commit {c}");
    }
    println!(
        "    packet sha256 {}",
        &h["packet_hash"].as_str().unwrap_or("")
            [..16.min(h["packet_hash"].as_str().unwrap_or("").len())]
    );
}

pub fn claim(conn: &Connection, agent: &str, task_id: i64, lease_secs: Option<i64>) -> Result<()> {
    let aid = agent_auth(conn, agent)?;
    sweep_expired(conn)?;
    let (title, done) = task_title(conn, task_id)?;
    if done != 0 {
        bail!("task #{task_id} is already done — nothing to claim");
    }
    let lease = lease_secs.unwrap_or(DEFAULT_LEASE_SECS);
    if lease <= 0 || lease > 7 * 24 * 3600 {
        bail!("lease must be between 1 second and 7 days");
    }
    let now = db::now_local();
    let expires = now + chrono::Duration::seconds(lease);
    // Atomic: partial unique index on held claims decides the race.
    let inserted = conn.execute(
        "INSERT INTO claims(task_id, agent_id, claimed_at, heartbeat_at, expires_at, status)
         VALUES (?1,?2,?3,?3,?4,'held')",
        params![task_id, aid, db::ts(now), db::ts(expires)],
    );
    let claim_id = match inserted {
        Ok(_) => conn.last_insert_rowid(),
        Err(e) if e.to_string().contains("UNIQUE") || e.to_string().contains("unique") => {
            if let Some((cid, holder, exp)) = held_claim(conn, task_id) {
                if holder == aid {
                    // Re-claim by holder = heartbeat.
                    return heartbeat(conn, agent, task_id);
                }
                bail!(
                    "task #{task_id} is held by {} until {exp} (claim #{cid}) — \
                     pick another task or wait for the lease to expire",
                    db::agent_name(conn, holder)
                );
            }
            return Err(e.into());
        }
        Err(e) => return Err(e.into()),
    };
    conn.execute(
        "UPDATE schedule_items SET status='doing', agent_id=?1 WHERE id=?2",
        params![aid, task_id],
    )?;
    db::log_event(
        conn,
        "task_claimed",
        Some(aid),
        None,
        serde_json::json!({"claim_id": claim_id, "task_id": task_id, "title": title,
                            "lease_secs": lease, "expires_at": db::ts(expires)}),
    )?;
    println!(
        "{} claimed task #{} \"{}\" — lease until {} ({} min). Heartbeat: crewdiary log continue --agent {} --task {}",
        paint("32", "✓"),
        task_id,
        db::clean_line(&title),
        db::ts(expires),
        lease / 60,
        agent,
        task_id
    );
    // Handover first: the next claimer reads it before starting.
    if let Some(h) = latest_handover(conn, task_id) {
        print_handover(&h);
        mark_handover_seen(conn, h["id"].as_i64().unwrap_or(0), agent)?;
    }
    Ok(())
}

pub fn heartbeat(conn: &Connection, agent: &str, task_id: i64) -> Result<()> {
    let aid = agent_auth(conn, agent)?;
    sweep_expired(conn)?;
    let (claim_id, holder, _) = held_claim(conn, task_id)
        .with_context(|| format!("task #{task_id} has no live claim — claim it first"))?;
    if holder != aid {
        bail!(
            "task #{task_id} is held by {} — only the holder can heartbeat",
            db::agent_name(conn, holder)
        );
    }
    let now = db::now_local();
    let expires = now + chrono::Duration::seconds(DEFAULT_LEASE_SECS);
    conn.execute(
        "UPDATE claims SET heartbeat_at=?1, expires_at=?2 WHERE id=?3 AND status='held'",
        params![db::ts(now), db::ts(expires), claim_id],
    )?;
    db::log_event(
        conn,
        "claim_heartbeat",
        Some(aid),
        None,
        serde_json::json!({"claim_id": claim_id, "task_id": task_id, "expires_at": db::ts(expires)}),
    )?;
    println!(
        "{} heartbeat — claim #{claim_id} on task #{task_id} extended to {}",
        paint("32", "✓"),
        db::ts(expires)
    );
    Ok(())
}

fn git_commit() -> Option<String> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(s)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn write_handover(
    conn: &Connection,
    aid: i64,
    agent: &str,
    task_id: i64,
    claim_id: Option<i64>,
    tried: &str,
    failed: &str,
    next: &str,
) -> Result<i64> {
    for (what, v) in [("tried", tried), ("failed", failed), ("next", next)] {
        if v.trim().is_empty() {
            bail!("handover needs --{what} (tried / failed / next — all three, plain words)");
        }
        guard_text(conn, Some(aid), &format!("handover {what}"), v)?;
    }
    let commit = git_commit();
    let created = db::ts(db::now_local());
    let packet = serde_json::json!({
        "task_id": task_id, "from": agent, "tried": tried, "failed": failed,
        "next": next, "git_commit": commit, "created_at": created,
    });
    let hash = db::sha256_hex(packet.to_string().as_bytes());
    conn.execute(
        "INSERT INTO handovers(task_id, claim_id, agent_id, tried, failed, next, git_commit, packet_hash, state, created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,'delivered',?9)",
        params![task_id, claim_id, aid, tried, failed, next, commit, hash, created],
    )?;
    let id = conn.last_insert_rowid();
    db::log_event(
        conn,
        "handover_delivered",
        Some(aid),
        None,
        serde_json::json!({"handover_id": id, "task_id": task_id, "tried": tried,
                            "failed": failed, "next": next, "git_commit": commit,
                            "packet_hash": hash}),
    )?;
    Ok(id)
}

fn mark_handover_seen(conn: &Connection, handover_id: i64, by: &str) -> Result<()> {
    let n = conn.execute(
        "UPDATE handovers SET state='seen', seen_at=?1, seen_by=?2
         WHERE id=?3 AND state='delivered'",
        params![db::ts(db::now_local()), by, handover_id],
    )?;
    if n == 1 {
        db::log_event(
            conn,
            "handover_seen",
            None,
            None,
            serde_json::json!({"handover_id": handover_id, "by": by}),
        )?;
    }
    Ok(())
}

/// Standalone handover verb (holder only).
pub fn handover(
    conn: &Connection,
    agent: &str,
    task_id: i64,
    tried: &str,
    failed: &str,
    next: &str,
) -> Result<()> {
    let aid = agent_auth(conn, agent)?;
    sweep_expired(conn)?;
    task_title(conn, task_id)?;
    let claim_id = match held_claim(conn, task_id) {
        Some((cid, holder, _)) => {
            if holder != aid {
                bail!(
                    "task #{task_id} is held by {} — only the holder writes its handover",
                    db::agent_name(conn, holder)
                );
            }
            Some(cid)
        }
        None => None,
    };
    let id = write_handover(conn, aid, agent, task_id, claim_id, tried, failed, next)?;
    println!(
        "{} handover #{id} delivered for task #{task_id} (state: delivered — seen/decided tracked separately)",
        paint("32", "✓")
    );
    Ok(())
}

/// release | stuck | done on a held claim. Handover required for
/// release/stuck, optional for done.
#[allow(clippy::too_many_arguments)]
pub fn claim_end(
    conn: &Connection,
    agent: &str,
    task_id: i64,
    outcome: &str,
    tried: Option<&str>,
    failed: Option<&str>,
    next: Option<&str>,
) -> Result<()> {
    let aid = agent_auth(conn, agent)?;
    sweep_expired(conn)?;
    let (title, _) = task_title(conn, task_id)?;
    let (claim_id, holder, _) = held_claim(conn, task_id).with_context(|| {
        format!("task #{task_id} has no live claim held by anyone — claim it first")
    })?;
    if holder != aid {
        bail!(
            "task #{task_id} is held by {} — you cannot {outcome} another agent's claim. \
             Only the boss can force-release.",
            db::agent_name(conn, holder)
        );
    }
    let handover_id = match (tried, failed, next) {
        (Some(t), Some(f), Some(n)) => Some(write_handover(
            conn,
            aid,
            agent,
            task_id,
            Some(claim_id),
            t,
            f,
            n,
        )?),
        _ if outcome == "done" => None,
        _ => bail!(
            "{outcome} needs a handover: --tried \"...\" --failed \"...\" --next \"...\" \
             so the next agent does not repeat your work"
        ),
    };
    let now = db::ts(db::now_local());
    conn.execute(
        "UPDATE claims SET status=?1, ended_at=?2, handover_id=?3 WHERE id=?4 AND status='held'",
        params![outcome, now, handover_id, claim_id],
    )?;
    match outcome {
        "done" => {
            conn.execute(
                "UPDATE schedule_items SET done=1, status='done' WHERE id=?1",
                params![task_id],
            )?;
        }
        _ => {
            conn.execute(
                "UPDATE schedule_items SET status='open' WHERE id=?1",
                params![task_id],
            )?;
        }
    }
    db::log_event(
        conn,
        &format!("claim_{outcome}"),
        Some(aid),
        None,
        serde_json::json!({"claim_id": claim_id, "task_id": task_id, "title": title,
                            "handover_id": handover_id}),
    )?;
    println!(
        "{} task #{} {} — claim #{claim_id} closed{}",
        paint("32", "✓"),
        task_id,
        outcome,
        handover_id
            .map(|h| format!(", handover #{h} delivered"))
            .unwrap_or_default()
    );
    Ok(())
}

/// Boss-only force-release.
pub fn force_release(conn: &Connection, task_id: i64) -> Result<()> {
    let actor = team::current_actor(conn)?;
    team::require_approve(&actor)?;
    sweep_expired(conn)?;
    let (claim_id, holder, _) = held_claim(conn, task_id)
        .with_context(|| format!("task #{task_id} has no live claim to force-release"))?;
    conn.execute(
        "UPDATE claims SET status='force_released', ended_at=?1 WHERE id=?2 AND status='held'",
        params![db::ts(db::now_local()), claim_id],
    )?;
    conn.execute(
        "UPDATE schedule_items SET status='open' WHERE id=?1",
        params![task_id],
    )?;
    db::log_event(
        conn,
        "claim_force_released",
        Some(holder),
        None,
        serde_json::json!({"claim_id": claim_id, "task_id": task_id, "actor": actor.name}),
    )?;
    println!(
        "{} force-released claim #{claim_id} on task #{task_id} (was held by {})",
        paint("32", "✓"),
        db::agent_name(conn, holder)
    );
    Ok(())
}

pub fn list_claims(conn: &Connection) -> Result<()> {
    sweep_expired(conn)?;
    let mut stmt = conn.prepare(
        "SELECT c.task_id, s.title, a.name, c.expires_at FROM claims c
         JOIN schedule_items s ON s.id=c.task_id JOIN agents a ON a.id=c.agent_id
         WHERE c.status='held' ORDER BY c.expires_at",
    )?;
    let rows: Vec<(i64, String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    if rows.is_empty() {
        println!(
            "No live claims. Agents claim with: crewdiary log claim --agent <name> --task <id>"
        );
    }
    for (task_id, title, holder, expires) in rows {
        println!(
            "  task #{task_id} \"{}\" — held by {holder} until {expires} ({} left)",
            db::clean_line(&title),
            countdown(&expires)
        );
    }
    Ok(())
}

pub fn countdown(expires_at: &str) -> String {
    match parse_ts(expires_at) {
        Some(exp) => {
            let secs = (exp - db::now_local()).num_seconds();
            if secs <= 0 {
                "expired".into()
            } else if secs >= 3600 {
                format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
            } else if secs >= 60 {
                format!("{}m", secs / 60)
            } else {
                format!("{secs}s")
            }
        }
        None => "?".into(),
    }
}

/// Board/brief enrichment: task_id -> claim + handover JSON.
pub fn claim_map(conn: &Connection) -> std::collections::HashMap<i64, serde_json::Value> {
    let _ = sweep_expired(conn);
    let mut map = std::collections::HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT c.task_id, a.name, c.expires_at FROM claims c
         JOIN agents a ON a.id=c.agent_id WHERE c.status='held'",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        }) {
            for row in rows.flatten() {
                map.insert(
                    row.0,
                    serde_json::json!({"holder": row.1, "expires_at": row.2,
                                        "countdown": countdown(&row.2)}),
                );
            }
        }
    }
    map
}

/// Boss marks a handover decided (delivered ≠ seen ≠ decided).
pub fn handover_decide(conn: &Connection, handover_id: i64) -> Result<()> {
    let actor = team::current_actor(conn)?;
    team::require_approve(&actor)?;
    let n = conn.execute(
        "UPDATE handovers SET state='decided', decided_at=?1, decided_by=?2
         WHERE id=?3 AND state != 'decided'",
        params![db::ts(db::now_local()), actor.name, handover_id],
    )?;
    if n == 0 {
        bail!("handover #{handover_id} not found or already decided");
    }
    db::log_event(
        conn,
        "handover_decided",
        None,
        None,
        serde_json::json!({"handover_id": handover_id, "actor": actor.name}),
    )?;
    println!(
        "{} handover #{handover_id} marked decided",
        paint("32", "✓")
    );
    Ok(())
}

pub fn handover_show(conn: &Connection, task_id: i64) -> Result<()> {
    match latest_handover(conn, task_id) {
        Some(h) => {
            print_handover(&h);
            Ok(())
        }
        None => bail!("no handover yet for task #{task_id}"),
    }
}

// ------------------------------------------------------------------
// 4. QR pairing — report-only default, boss flips scope
// ------------------------------------------------------------------

/// Private LAN (10/8, 172.16/12, 192.168/16) or Tailscale CGNAT
/// (100.64/10) — the addresses a phone can actually reach. Anything
/// else (e.g. 198.19.x virtual-NIC) gets a warning at pair time.
pub(crate) fn is_lan_or_tailscale(host: &str) -> bool {
    let octets: Vec<u32> = host.split('.').filter_map(|p| p.parse().ok()).collect();
    if octets.len() != 4 {
        return false;
    }
    let (a, b) = (octets[0], octets[1]);
    a == 10
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 100 && (64..=127).contains(&b))
        || a == 127
}

pub(crate) fn lan_ip() -> Option<String> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    Some(sock.local_addr().ok()?.ip().to_string())
}

pub(crate) fn terminal_qr(text: &str) -> Result<String> {
    let code = qrcode::QrCode::new(text.as_bytes()).context("qr encode")?;
    let width = code.width();
    let colors = code.to_colors();
    let dark = |x: i64, y: i64| -> bool {
        if x < 0 || y < 0 || x >= width as i64 || y >= width as i64 {
            return false;
        }
        colors[y as usize * width + x as usize] == qrcode::Color::Dark
    };
    let mut out = String::new();
    // Quiet zone 2 modules, half-block rendering.
    let mut y = -2i64;
    while y < width as i64 + 2 {
        for x in -2..width as i64 + 2 {
            let top = dark(x, y);
            let bottom = dark(x, y + 1);
            out.push(match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            });
        }
        out.push('\n');
        y += 2;
    }
    Ok(out)
}

pub fn pair(conn: &Connection, label: &str, scope: &str, port: u16) -> Result<()> {
    let actor = team::current_actor(conn)?;
    team::require_write(&actor, "Pairing a device")?;
    if !matches!(scope, "report" | "decide") {
        bail!("scope must be report (default, safest) or decide");
    }
    if scope == "decide" {
        team::require_approve(&actor)?;
    }
    let raw = db::new_token("pair");
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let code = format!(
        "{:06}",
        digits[..6.min(digits.len())].parse::<u32>().unwrap_or(0) % 1_000_000
    );
    let expires = db::now_local() + chrono::Duration::minutes(5);
    conn.execute(
        "INSERT INTO pairing_codes(code_hash,label,can_decide,scope,expires_at,created_at)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            db::sha256_hex(code.as_bytes()),
            label,
            (scope == "decide") as i64,
            scope,
            db::ts(expires),
            db::ts(db::now_local())
        ],
    )?;
    db::log_event(
        conn,
        "device_pairing_created",
        None,
        None,
        serde_json::json!({"label": label, "scope": scope, "actor": actor.name}),
    )?;
    let host = lan_ip().unwrap_or_else(|| "127.0.0.1".into());
    let url = format!("http://{host}:{port}/?code={code}");
    println!("{} Pair '{}' — scope: {}", paint("32", "📱"), label, scope);
    println!(
        "  {}",
        if scope == "decide" {
            "This device will be able to DECIDE (approve/reject)."
        } else {
            "Report-only by default: it can read the brief, never decide. \
             Flip later with `crewdiary pair scope <id> decide` (boss only)."
        }
    );
    match terminal_qr(&url) {
        Ok(qr) => print!("\n{qr}"),
        Err(_) => println!("  (QR unavailable — use the URL + code below)"),
    }
    println!("  URL:  {url}");
    if !is_lan_or_tailscale(&host) {
        println!(
            "  ⚠ {host} does not look like a Wi-Fi/LAN or Tailscale address \
             (virtual NIC?). If the phone cannot open it, swap in this \
             machine's real LAN or 100.x Tailscale address, same port + code."
        );
    }
    println!("  Code: {code}  (5 minutes, single use)");
    println!("\n  1) On this machine:  crewdiary mobile serve --lan --port {port}");
    println!("  2) Scan the QR (same Wi-Fi), or open the URL and enter the code.");
    println!(
        "  Hub mode: LAN/Tailscale only — nothing leaves your network. \
         On Tailscale, use this machine's 100.x address with the same port. \
         The boss machine must be awake; there is no cloud relay."
    );
    Ok(())
}

pub fn pair_list(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT id,label,COALESCE(scope,CASE WHEN can_decide=1 THEN 'decide' ELSE 'report' END),
                revoked,created_at,last_seen_at FROM devices ORDER BY id",
    )?;
    let rows: Vec<(i64, String, String, i64, String, Option<String>)> = stmt
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?
        .collect::<std::result::Result<_, _>>()?;
    // Pending codes: a QR was printed but no device redeemed it yet.
    // Say so instead of a bare "No paired devices" right after `pair`.
    let mut stmt = conn.prepare(
        "SELECT label,COALESCE(scope,'report'),expires_at FROM pairing_codes
         WHERE used=0 AND expires_at>?1 ORDER BY id",
    )?;
    let pending: Vec<(String, String, String)> = stmt
        .query_map(params![db::ts(db::now_local())], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<std::result::Result<_, _>>()?;
    if rows.is_empty() && pending.is_empty() {
        println!("No paired devices. Pair one:  crewdiary pair --label phone");
    }
    for (label, scope, expires) in &pending {
        println!(
            "  ⏳ pending pairing: '{}' scope {} — waiting for the device to scan/enter the code (expires {})",
            label, scope, expires
        );
    }
    for (id, label, scope, revoked, created, seen) in rows {
        println!(
            "  #{} {:<20} scope {:<7} paired {} · last seen {}{}",
            id,
            label,
            scope,
            created,
            seen.as_deref().unwrap_or("never"),
            if revoked == 1 { "  [revoked]" } else { "" }
        );
    }
    Ok(())
}

/// Boss-only scope flip. Agents have no verb that reaches this.
pub fn pair_scope(conn: &Connection, device_id: i64, scope: &str) -> Result<()> {
    let actor = team::current_actor(conn)?;
    team::require_approve(&actor)?;
    if !matches!(scope, "report" | "decide") {
        bail!("scope must be report or decide");
    }
    let n = conn.execute(
        "UPDATE devices SET scope=?1, can_decide=?2 WHERE id=?3 AND revoked=0",
        params![scope, (scope == "decide") as i64, device_id],
    )?;
    if n == 0 {
        bail!("no active device #{device_id} (crewdiary pair list)");
    }
    db::log_event(
        conn,
        "device_scope_changed",
        None,
        None,
        serde_json::json!({"device_id": device_id, "scope": scope, "actor": actor.name}),
    )?;
    println!(
        "{} device #{} scope → {}",
        paint("32", "✓"),
        device_id,
        scope
    );
    Ok(())
}

pub fn pair_revoke(conn: &Connection, device_id: i64) -> Result<()> {
    let actor = team::current_actor(conn)?;
    team::require_approve(&actor)?;
    crate::mobile::revoke(conn, device_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_guard_catches_shapes_not_normal_text() {
        assert!(secret_pattern("tried the new layout, tests pass").is_none());
        assert!(secret_pattern("key is sk-1234567890abcdefghij").is_some());
        assert!(secret_pattern("API_KEY=supersecretvalue").is_some());
        assert!(secret_pattern("see https://user:pass123@example.com/x").is_some());
        assert!(secret_pattern("-----BEGIN RSA PRIVATE KEY-----").is_some());
        assert!(secret_pattern("token count was 5000").is_none());
    }

    #[test]
    fn setup_prompt_has_safety_lines() {
        for needle in [
            "Never approve your own decisions",
            "Never put a key, token or password in this chat",
            "crewdiary setup --yes",
            "crewdiary doctor",
            "fully local",
        ] {
            assert!(SETUP_PROMPT.contains(needle), "prompt missing {needle}");
        }
    }
}
