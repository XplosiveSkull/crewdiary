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

/// Redact secrets from text that will be stored/logged (audit M8).
/// Reuses `secret_pattern` as the tripwire; when it fires, the
/// secret-shaped parts are replaced with `[redacted]` so the diary
/// keeps the shape of what happened without keeping the credential.
/// Best-effort safety net, same honesty label as the guard.
pub fn redact_secrets(text: &str) -> String {
    if secret_pattern(text).is_none() {
        return text.to_string();
    }
    let lower = text.to_ascii_lowercase();
    if lower.contains("-----begin") && lower.contains("private key-----") {
        return "[redacted private-key block]".to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut prev_bearer = false;
    for chunk in text.split_inclusive(char::is_whitespace) {
        let (word, ws) = match chunk.find(char::is_whitespace) {
            Some(i) => (&chunk[..i], &chunk[i..]),
            None => (chunk, ""),
        };
        if word.is_empty() {
            out.push_str(chunk);
            continue;
        }
        let word_l = word.to_ascii_lowercase();
        let replaced: Option<String> = if prev_bearer && word.len() >= 8 {
            Some("[redacted]".into())
        } else if let Some((k, _v)) = word.split_once('=') {
            let ku = k.to_ascii_uppercase();
            if ku.contains("SECRET")
                || ku.contains("TOKEN")
                || ku.contains("PASSWORD")
                || ku.contains("API_KEY")
                || ku.contains("APIKEY")
            {
                // Keep trailing JSON/punctuation shape.
                let tail: String = word
                    .chars()
                    .rev()
                    .take_while(|c| matches!(c, '"' | '\'' | ',' | '}' | ']'))
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                Some(format!("{k}=[redacted]{tail}"))
            } else {
                None
            }
        } else if word.contains("://") {
            // scheme://user:pass@host -> scheme://user:[redacted]@host
            word.split_once("://").and_then(|(scheme, rest)| {
                rest.split_once('@').and_then(|(userinfo, host)| {
                    userinfo
                        .split_once(':')
                        .map(|(user, _)| format!("{scheme}://{user}:[redacted]@{host}"))
                })
            })
        } else {
            let w = word.trim_matches(|c| matches!(c, '"' | '\'' | '`' | ',' | '}' | ']'));
            if (w.starts_with("sk-") && w.len() >= 20)
                || (w.starts_with("ghp_") && w.len() >= 20)
                || (w.starts_with("github_pat_") && w.len() >= 20)
                || (w.starts_with("AKIA") && w.len() == 20)
                || (w.starts_with("xoxb-") && w.len() >= 20)
            {
                Some(word.replace(w, "[redacted]"))
            } else {
                None
            }
        };
        prev_bearer = word_l.trim_matches(|c| matches!(c, '"' | '\'' | ':')) == "bearer"
            || word_l.ends_with("bearer");
        out.push_str(replaced.as_deref().unwrap_or(word));
        out.push_str(ws);
    }
    out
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
2. Run `crewdiary setup --yes` (or `npx crewdiary setup --yes`). One command does everything: detects my agents (Claude Code, Codex, OpenCode, Cursor, Gemini, Hermes, Muse), connects each one with backups, installs all 14 embedded skills — the BossBook rule book (9 boss skills: ask-boss, setup-bossbook, mock-first, ask-before-risky, prove-done, plain-verdict, no-slop-design, checklist-build, launch-gate) plus the 5 memory skills (already-answered, scarbook, receipts, shift-change, context-diet) — into each agent's own skills folder, and writes a setup manifest (`crewdiary setup --undo` reverses all of it, removing exactly what setup added). If an agent ever has no verified skills folder, setup labels it snippet-only and does not claim the skills were installed.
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
    /// Directories setup created (undo removes them again, but only
    /// while they are empty — anything the user put there stays).
    #[serde(default)]
    dirs: Vec<String>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ManifestFile {
    path: String,
    /// Backup of the pre-setup file, if it existed.
    backup: Option<String>,
    /// True when setup created the file (undo removes it).
    created: bool,
    /// Hash of the content setup last wrote. On undo, a created file
    /// whose content no longer matches was edited by the user after
    /// setup, so undo keeps it instead of deleting their work.
    #[serde(default)]
    sha256: Option<String>,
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
/// Returns true when a pre-existing file was backed up by this call.
fn record_file(m: &mut Manifest, path: &Path) -> Result<bool> {
    let key = path.to_string_lossy().to_string();
    if m.files.iter().any(|f| f.path == key) {
        return Ok(false);
    }
    if path.exists() {
        let backup = format!("{key}.crewdiary-bak");
        // First backup wins: an existing .crewdiary-bak holds the true
        // pre-setup original (e.g. from a crashed run whose manifest
        // was lost); never overwrite it with the already-edited file.
        if !Path::new(&backup).exists() {
            std::fs::copy(path, &backup)
                .with_context(|| format!("backing up {}", path.display()))?;
        }
        m.files.push(ManifestFile {
            path: key,
            backup: Some(backup),
            created: false,
            sha256: None,
        });
        Ok(true)
    } else {
        m.files.push(ManifestFile {
            path: key,
            backup: None,
            created: true,
            sha256: None,
        });
        Ok(false)
    }
}

/// Remember the hash of what setup just wrote, so undo can tell
/// "still exactly what setup added" apart from "user edited it since".
fn note_written(m: &mut Manifest, path: &Path, content: &str) {
    let key = path.to_string_lossy().to_string();
    if let Some(f) = m.files.iter_mut().find(|f| f.path == key) {
        f.sha256 = Some(db::sha256_hex(content.as_bytes()));
    }
}

/// Create `file`'s parent directories, recording the ones that did not
/// exist yet so undo can remove exactly those (while still empty).
fn ensure_parent_dir(m: &mut Manifest, file: &Path) -> Result<()> {
    let Some(parent) = file.parent() else {
        return Ok(());
    };
    let mut missing: Vec<PathBuf> = Vec::new();
    let mut cur: Option<&Path> = Some(parent);
    while let Some(p) = cur {
        if p.as_os_str().is_empty() || p.exists() {
            break;
        }
        missing.push(p.to_path_buf());
        cur = p.parent();
    }
    std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    for dir in missing {
        let key = dir.to_string_lossy().to_string();
        if !m.dirs.contains(&key) {
            m.dirs.push(key);
        }
    }
    Ok(())
}

/// Append the crewdiary instruction block if absent. Never overwrites:
/// existing content stays byte-for-byte, the block is only appended.
fn install_instruction_block(m: &mut Manifest, file: &Path, agent: &str) -> Result<bool> {
    ensure_parent_dir(m, file)?;
    let block = connect::instruction_block(agent);
    if file.exists() {
        let old = std::fs::read_to_string(file).with_context(|| {
            format!(
                "{} exists but is not readable UTF-8 — left untouched; add the snippet manually: crewdiary connect snippet",
                file.display()
            )
        })?;
        if old.contains("crewdiary:begin") {
            return Ok(false);
        }
        record_file(m, file)?;
        let new = format!("{old}\n\n{block}\n");
        std::fs::write(file, &new)?;
        note_written(m, file, &new);
    } else {
        record_file(m, file)?;
        let new = format!("{block}\n");
        std::fs::write(file, &new)?;
        note_written(m, file, &new);
    }
    Ok(true)
}

#[derive(PartialEq)]
enum NewFile {
    Created,
    /// Already there with exactly the content setup would write.
    AlreadyIdentical,
    /// Already there with different content — left untouched; caller
    /// must label it honestly (setup did not install or verify it).
    AlreadyDifferent,
}

/// Create a file only when absent; existing user files are never touched.
fn install_new_file(m: &mut Manifest, file: &Path, content: &str) -> Result<NewFile> {
    if file.exists() {
        return Ok(
            if std::fs::read_to_string(file).is_ok_and(|old| old == content) {
                NewFile::AlreadyIdentical
            } else {
                NewFile::AlreadyDifferent
            },
        );
    }
    ensure_parent_dir(m, file)?;
    record_file(m, file)?;
    std::fs::write(file, content)?;
    note_written(m, file, content);
    Ok(NewFile::Created)
}

/// Read an agent settings JSON file strictly: a missing/empty file is
/// an empty object, but an existing file that does not parse (or is not
/// an object) is an error — setup must never "fix" it by overwriting
/// the user's settings. Used as a preflight before anything is written.
fn read_settings_json(file: &Path, slug: &str) -> Result<serde_json::Value> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(serde_json::json!({})),
        Err(e) => {
            return Err(e).with_context(|| {
                format!(
                    "{} exists but cannot be read — left untouched",
                    file.display()
                )
            })
        }
    };
    if text.trim().is_empty() {
        return Ok(serde_json::json!({}));
    }
    let root: serde_json::Value = serde_json::from_str(&text).with_context(|| {
        format!(
            "{} is not valid JSON — left untouched so your settings survive; fix it or merge manually: crewdiary connect snippet {slug}",
            file.display()
        )
    })?;
    if !root.is_object() {
        bail!(
            "{} is not a JSON object — left untouched, merge the snippet manually: crewdiary connect snippet {slug}",
            file.display()
        );
    }
    // Shapes setup merges into must already be the right type; replacing
    // a user's non-object env/hooks would silently destroy settings.
    for key in ["env", "hooks"] {
        if let Some(v) = root.get(key) {
            if !v.is_object() {
                bail!(
                    "{}: \"{key}\" is not a JSON object — left untouched, merge the snippet manually: crewdiary connect snippet {slug}",
                    file.display()
                );
            }
        }
    }
    if let Some(hooks) = root.get("hooks").and_then(|h| h.as_object()) {
        for (event, v) in hooks {
            if !v.is_array() {
                bail!(
                    "{}: \"hooks.{event}\" is not a JSON array — left untouched, merge the snippet manually: crewdiary connect snippet {slug}",
                    file.display()
                );
            }
        }
    }
    Ok(root)
}

fn merge_hook_json(
    m: &mut Manifest,
    file: &Path,
    slug: &str,
    agent: &str,
    token: &str,
) -> Result<()> {
    ensure_parent_dir(m, file)?;
    let mut root = read_settings_json(file, slug)?;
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
    let text = serde_json::to_string_pretty(&root)?;
    std::fs::write(file, &text)?;
    note_written(m, file, &text);
    Ok(())
}

fn token_file(agent: &str) -> PathBuf {
    db::home_dir().join("tokens").join(agent)
}

fn write_token_file(m: &mut Manifest, agent: &str, token: &str) -> Result<()> {
    let file = token_file(agent);
    ensure_parent_dir(m, &file)?;
    record_file(m, &file)?;
    let text = format!("{token}\n");
    std::fs::write(&file, &text)?;
    note_written(m, &file, &text);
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

/// The 5 memory skills on the same ledger (skills/<name>/SKILL.md),
/// embedded the same way: one binary carries every skill, so setup
/// needs no network and no repo checkout.
pub const MEMORY_SKILLS: &[(&str, &str)] = &[
    (
        "already-answered",
        include_str!("../skills/already-answered/SKILL.md"),
    ),
    ("scarbook", include_str!("../skills/scarbook/SKILL.md")),
    ("receipts", include_str!("../skills/receipts/SKILL.md")),
    (
        "shift-change",
        include_str!("../skills/shift-change/SKILL.md"),
    ),
    (
        "context-diet",
        include_str!("../skills/context-diet/SKILL.md"),
    ),
];

/// Every skill setup installs: 9 BossBook + 5 memory = 14.
pub fn embedded_skills() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    BOSSBOOK_SKILLS.iter().chain(MEMORY_SKILLS.iter())
}

pub const EMBEDDED_SKILL_COUNT: usize = BOSSBOOK_SKILLS.len() + MEMORY_SKILLS.len();

/// One-line SessionStart bootstrap routing agents to BossBook
/// (pattern adapted from obra/superpowers, MIT).
pub const BOSSBOOK_BOOTSTRAP: &str = "BossBook is installed: you work for a boss, not a coder. Ask before risky actions, show before shipping, prove before claiming done — route vague requests through the ask-boss skill, check already-answered before asking anything twice, and report to crewdiary.";

/// Where an agent reads installable skills, when the convention is
/// verified against that agent's own docs:
/// - Claude Code: ~/.claude/skills, Codex: ~/.agents/skills,
///   OpenCode: ~/.config/opencode/skills, Cursor: ~/.cursor/skills,
///   Gemini CLI: ~/.gemini/skills, Hermes: ~/.hermes/skills,
///   Muse: ~/.muse/skills (crewdiary's own skill convention there).
///
/// None = no verified folder; setup labels the agent snippet-only
/// and never claims skills were installed for it.
fn agent_skills_dir(home: &Path, slug: &str) -> Option<PathBuf> {
    match slug {
        "claude-code" => Some(home.join(".claude/skills")),
        "codex" => Some(home.join(".agents/skills")),
        "opencode" => Some(home.join(".config/opencode/skills")),
        "cursor" => Some(home.join(".cursor/skills")),
        "gemini" => Some(home.join(".gemini/skills")),
        "hermes" => Some(home.join(".hermes/skills")),
        "muse" => Some(home.join(".muse/skills")),
        _ => None,
    }
}

#[derive(Default)]
struct SkillInstall {
    /// Files written this run (new or updated).
    written: usize,
    /// Files already byte-identical — left completely alone.
    current: usize,
    /// Pre-existing differing files backed up before updating.
    backed_up: usize,
}

/// Install/update all 14 embedded skills for one agent. Idempotent:
/// identical files are left alone (not rewritten, not re-recorded),
/// differing pre-existing files are backed up via the manifest first,
/// and undo removes exactly what setup created / restores backups.
fn install_skills(m: &mut Manifest, home: &Path, slug: &str) -> Result<Option<SkillInstall>> {
    let Some(dir) = agent_skills_dir(home, slug) else {
        return Ok(None);
    };
    let mut out = SkillInstall::default();
    for (name, content) in embedded_skills() {
        let file = dir.join(name).join("SKILL.md");
        if let Ok(existing) = std::fs::read_to_string(&file) {
            if existing == *content {
                out.current += 1;
                continue;
            }
        }
        ensure_parent_dir(m, &file)?;
        if record_file(m, &file)? {
            out.backed_up += 1;
        }
        std::fs::write(&file, content)
            .with_context(|| format!("installing skill {}", file.display()))?;
        note_written(m, &file, content);
        out.written += 1;
    }
    Ok(Some(out))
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
    println!(
        "  installs all {} skills (BossBook rule book + 5 memory skills)",
        EMBEDDED_SKILL_COUNT
    );
    println!("  into each helper, and proves the approval step works.");
    println!("  Nothing leaves this computer.\n");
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
            "\nConnect your {} helper(s) and install all {} skills into each? \
             Everything is backed up first, and one command undoes it all: \
             crewdiary setup --undo\nPress Enter for yes, or type n: ",
            detected.len(),
            EMBEDDED_SKILL_COUNT
        );
        std::io::stdout().flush().ok();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        if !matches!(line.trim().to_ascii_lowercase().as_str(), "" | "y" | "yes") {
            println!("Setup cancelled — nothing changed.");
            return Ok(());
        }
    }

    // Preflight: every settings file setup will merge into must parse
    // cleanly BEFORE anything is written, so a broken settings.json
    // stops setup with the user's files exactly as they were.
    for t in &detected {
        match t.slug {
            "claude-code" => {
                read_settings_json(&home.join(".claude/settings.json"), t.slug)?;
            }
            "codex" => {
                read_settings_json(&home.join(".codex/hooks.json"), t.slug)?;
            }
            _ => {}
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
        match manifest.agents.iter_mut().find(|a| a.name == name) {
            Some(a) => a.token_issued = a.token_issued || issued,
            None => manifest.agents.push(ManifestAgent {
                name: name.into(),
                slug: t.slug.into(),
                token_issued: issued,
            }),
        }
        // Save as we go: if a later agent fails, undo still reverses
        // everything setup already touched.
        save_manifest(&manifest)?;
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
                if install_new_file(
                    &mut manifest,
                    &home.join(".config/opencode/plugin/crewdiary.ts"),
                    &plugin,
                )? != NewFile::AlreadyDifferent
                {
                    "AGENTS.md block + gate plugin"
                } else {
                    "AGENTS.md block + gate plugin file already present — left untouched, contents not verified"
                }
            }
            "cursor" => {
                if install_new_file(
                    &mut manifest,
                    &home.join(".muse/rules/crewdiary.md"),
                    &connect::instruction_block(name),
                )? != NewFile::AlreadyDifferent
                {
                    "rules file (report-only; MCP optional)"
                } else {
                    "rules file already present — left untouched, contents not verified (report-only; MCP optional)"
                }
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
                if install_new_file(
                    &mut manifest,
                    &home.join(".muse/skills/crewdiary-ops/SKILL.md"),
                    &skill,
                )? != NewFile::AlreadyDifferent
                {
                    "crewdiary-ops skill (report-only)"
                } else {
                    "crewdiary-ops skill already present — left untouched, contents not verified (report-only)"
                }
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
        save_manifest(&manifest)?;
    }
    // All embedded skills (BossBook + memory) into every agent that
    // has a verified skills folder; snippet-only agents are labelled
    // as such — setup never claims an install it did not do.
    for t in &detected {
        match install_skills(&mut manifest, &home, t.slug)? {
            Some(r) if r.written > 0 => println!(
                "  {} {:<14} {} skills installed (9 BossBook + 5 memory) — {} written, {} already current{}",
                paint("32", "✓"),
                t.default_name,
                EMBEDDED_SKILL_COUNT,
                r.written,
                r.current,
                if r.backed_up > 0 {
                    format!(", {} existing file(s) backed up first", r.backed_up)
                } else {
                    String::new()
                }
            ),
            Some(_) => println!(
                "  {} {:<14} {} skills already installed and up to date (9 BossBook + 5 memory) — nothing rewritten",
                paint("32", "✓"),
                t.default_name,
                EMBEDDED_SKILL_COUNT
            ),
            None => println!(
                "  · {:<14} snippet-only: no verified skills folder, so skills were NOT installed for this one (instruction block only; copy skills/ from the repo manually if it gains one)",
                t.default_name
            ),
        }
        save_manifest(&manifest)?;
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
    println!(
        "  · Each helper got all {} skills: BossBook (ask first, show first, prove done)",
        EMBEDDED_SKILL_COUNT
    );
    println!("    plus already-answered, scarbook, receipts, shift-change, context-diet.");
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

/// Known locations setup may touch (audit M7): agent config dirs
/// under the user's home, plus crewdiary's own token dir. A manifest
/// is agent-writable JSON, so undo must never copy/delete outside
/// these roots, however the manifest is tampered with.
fn undo_roots(home: &Path, crew_home: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        ".claude",
        ".codex",
        ".config/opencode",
        ".cursor",
        ".gemini",
        ".hermes",
        ".muse",
        ".agents",
    ]
    .iter()
    .map(|d| home.join(d))
    .collect();
    roots.push(crew_home.join("tokens"));
    roots
}

/// Lexically normalise (resolve `.`/`..` without touching disk).
/// Returns None for relative paths or paths escaping via `..`.
fn normalise_absolute(path: &Path) -> Option<PathBuf> {
    use std::path::Component;
    if !path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::RootDir => out.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(part) => out.push(part),
            Component::Prefix(_) => out.push(c.as_os_str()),
        }
    }
    Some(out)
}

/// Is `path` a file/dir undo may touch? Must sit strictly under a
/// known root (or be a root/ancestor dir setup created, when
/// `allow_root`), contain no `..` escape after normalisation, and —
/// when its parent exists — not escape through a symlinked parent.
fn undo_path_allowed(path: &Path, home: &Path, crew_home: &Path, allow_root: bool) -> bool {
    let Some(norm) = normalise_absolute(path) else {
        return false;
    };
    let roots = undo_roots(home, crew_home);
    let lexical_ok = roots.iter().any(|r| {
        let Some(rn) = normalise_absolute(r) else {
            return false;
        };
        norm.starts_with(&rn) && (allow_root || norm != rn)
    }) || (allow_root
        && [home.join(".config"), home.to_path_buf()]
            .iter()
            .any(|r| normalise_absolute(r).as_ref() == Some(&norm)));
    if !lexical_ok {
        return false;
    }
    // Symlink escape: the canonical target (or, for a not-yet-
    // restored file, its canonical parent) must still sit under
    // the canonical version of a known root. A missing directory
    // is a no-op for undo, so it needs no canonical check.
    let canon_roots: Vec<PathBuf> = roots
        .iter()
        .filter_map(|r| {
            // Canonicalise the deepest existing ancestor, then
            // re-attach the rest, so not-yet-created roots
            // (restore case) still compare correctly.
            let rn = normalise_absolute(r)?;
            let mut anc: &Path = &rn;
            let mut suffix = PathBuf::new();
            loop {
                if let Ok(c) = anc.canonicalize() {
                    return Some(c.join(&suffix));
                }
                suffix = Path::new(anc.file_name()?).join(&suffix);
                anc = anc.parent()?;
            }
        })
        .collect();
    if let Ok(canon) = norm.canonicalize() {
        if !canon_roots
            .iter()
            .any(|r| canon.starts_with(r) && (allow_root || canon != *r))
        {
            return false;
        }
    } else if !allow_root {
        if let Some(parent) = norm.parent() {
            if let Ok(canon_parent) = parent.canonicalize() {
                if !canon_roots.iter().any(|r| canon_parent.starts_with(r)) {
                    return false;
                }
            }
        }
    }
    // A symlinked target file itself is never followed by undo.
    if let Ok(md) = std::fs::symlink_metadata(&norm) {
        if md.file_type().is_symlink() {
            return false;
        }
    }
    true
}

/// Agent names from the manifest become token-file paths; only a
/// plain name may do that (no separators, no `..`).
fn safe_agent_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn setup_undo(conn: &Connection) -> Result<()> {
    let manifest = load_manifest();
    if manifest.files.is_empty() && manifest.agents.is_empty() && manifest.dirs.is_empty() {
        println!("Nothing to undo — no setup manifest found.");
        return Ok(());
    }
    // M7: the manifest is agent-writable, so every path in it is
    // untrusted. Only known agent-config locations may be restored
    // or deleted; anything else is refused and reported, and the
    // manifest is kept so the boss can inspect it.
    let absolutize = |p: PathBuf| {
        if p.is_absolute() {
            p
        } else {
            std::env::current_dir().map(|cwd| cwd.join(&p)).unwrap_or(p)
        }
    };
    let home = absolutize(user_home());
    let crew_home = absolutize(db::home_dir());
    let mut refused: Vec<String> = Vec::new();
    // Restore files newest-first; backups make this byte-identical.
    // Undo removes exactly what setup added: a file setup created that
    // the user has since edited is theirs now, so it is kept and
    // reported instead of silently deleted.
    let mut kept_edited: Vec<String> = Vec::new();
    let mut unrestored = 0usize;
    for f in manifest.files.iter().rev() {
        let path = Path::new(&f.path);
        if !undo_path_allowed(path, &home, &crew_home, false) {
            refused.push(f.path.clone());
            continue;
        }
        match (&f.backup, f.created) {
            (Some(backup), _) => {
                // The only backup setup ever writes sits beside the
                // file with a fixed suffix; anything else is forged.
                if *backup != format!("{}.crewdiary-bak", f.path)
                    || !undo_path_allowed(Path::new(backup), &home, &crew_home, false)
                {
                    refused.push(backup.clone());
                    continue;
                }
                if Path::new(backup).exists() {
                    if let Some(parent) = path.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    std::fs::copy(backup, path).with_context(|| format!("restoring {}", f.path))?;
                    let _ = std::fs::remove_file(backup);
                } else {
                    unrestored += 1;
                }
            }
            (None, true) => {
                let edited_since = match (&f.sha256, std::fs::read(path)) {
                    (Some(want), Ok(bytes)) => db::sha256_hex(&bytes) != *want,
                    _ => false,
                };
                if edited_since {
                    kept_edited.push(f.path.clone());
                } else {
                    let _ = std::fs::remove_file(path);
                }
            }
            _ => {}
        }
    }
    // Remove directories setup created, deepest first, only while
    // empty — a folder the user has since put files in stays.
    let mut dirs: Vec<&String> = manifest.dirs.iter().collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(Path::new(d).components().count()));
    for dir in dirs {
        if undo_path_allowed(Path::new(dir), &home, &crew_home, true) {
            let _ = std::fs::remove_dir(dir);
        } else {
            refused.push(dir.clone());
        }
    }
    for a in &manifest.agents {
        if !safe_agent_name(&a.name) || !SETUP_SLUGS.contains(&a.slug.as_str()) {
            refused.push(format!("agent:{}", a.name));
            continue;
        }
        if a.token_issued {
            let _ = conn.execute(
                "UPDATE agents SET token_hash='revoked' WHERE name=?1",
                params![a.name],
            );
        }
        let _ = std::fs::remove_file(token_file(&a.name));
    }
    if refused.is_empty() {
        let _ = std::fs::remove_file(manifest_path());
    }
    db::log_event(
        conn,
        "setup_undone",
        None,
        None,
        serde_json::json!({"files": manifest.files.len(), "agents": manifest.agents.len(),
                            "kept_edited": kept_edited.len(), "unrestored": unrestored,
                            "refused": refused.len()}),
    )?;
    println!(
        "{} setup undone — configs restored from backups, skills setup added removed, setup tokens revoked, diary history kept.",
        paint("32", "✓")
    );
    if !kept_edited.is_empty() {
        println!(
            "  Kept {} file(s) you edited after setup (undo never deletes your edits):",
            kept_edited.len()
        );
        for path in &kept_edited {
            println!("    {path}");
        }
    }
    if unrestored > 0 {
        println!(
            "  ⚠ {unrestored} backup file(s) were missing, so those files were left as setup wrote them."
        );
    }
    if !refused.is_empty() {
        println!(
            "  ⛔ Refused {} manifest path(s) outside known agent-config locations (manifest kept for inspection):",
            refused.len()
        );
        for path in &refused {
            println!("    {path}");
        }
    }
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

    fn temp_home(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "crewdiary-setup-unit-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn embedded_skills_are_all_fourteen_with_matching_frontmatter() {
        assert_eq!(BOSSBOOK_SKILLS.len(), 9);
        assert_eq!(MEMORY_SKILLS.len(), 5);
        assert_eq!(EMBEDDED_SKILL_COUNT, 14);
        let mut names: Vec<&str> = embedded_skills().map(|(n, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 14, "skill names must be unique");
        for want in [
            "already-answered",
            "scarbook",
            "receipts",
            "shift-change",
            "context-diet",
        ] {
            assert!(names.contains(&want), "missing memory skill {want}");
        }
        for (name, content) in embedded_skills() {
            assert!(
                content.starts_with("---\n"),
                "{name}: SKILL.md must start with frontmatter"
            );
            assert!(
                content.contains(&format!("name: {name}")),
                "{name}: frontmatter name must match its folder"
            );
            assert!(content.contains("description:"), "{name}: no description");
        }
    }

    #[test]
    fn every_setup_agent_has_a_verified_skills_dir_unknown_is_snippet_only() {
        let home = Path::new("/home/example");
        for slug in SETUP_SLUGS {
            assert!(
                agent_skills_dir(home, slug).is_some(),
                "{slug} must have a skills folder or be labelled snippet-only"
            );
        }
        assert_eq!(
            agent_skills_dir(home, "opencode").unwrap(),
            home.join(".config/opencode/skills")
        );
        assert_eq!(
            agent_skills_dir(home, "cursor").unwrap(),
            home.join(".cursor/skills")
        );
        assert_eq!(
            agent_skills_dir(home, "gemini").unwrap(),
            home.join(".gemini/skills")
        );
        assert_eq!(
            agent_skills_dir(home, "hermes").unwrap(),
            home.join(".hermes/skills")
        );
        // Unknown agents are never guessed a folder.
        assert!(agent_skills_dir(home, "some-future-agent").is_none());
        let mut m = Manifest::default();
        assert!(install_skills(&mut m, home, "some-future-agent")
            .unwrap()
            .is_none());
        assert!(m.files.is_empty() && m.dirs.is_empty());
    }

    #[test]
    fn install_skills_idempotent_and_backs_up_differing_existing() {
        let home = temp_home("skills");
        // A differing pre-existing skill and an unrelated user skill.
        let scar = home.join(".claude/skills/scarbook/SKILL.md");
        std::fs::create_dir_all(scar.parent().unwrap()).unwrap();
        std::fs::write(&scar, "my own scarbook\n").unwrap();
        let mine = home.join(".claude/skills/my-skill/SKILL.md");
        std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
        std::fs::write(&mine, "mine\n").unwrap();

        let mut m = Manifest::default();
        let r = install_skills(&mut m, &home, "claude-code")
            .unwrap()
            .unwrap();
        assert_eq!(r.written, 14);
        assert_eq!(r.current, 0);
        assert_eq!(r.backed_up, 1);
        assert_eq!(
            std::fs::read_to_string(home.join(".claude/skills/scarbook/SKILL.md.crewdiary-bak"))
                .unwrap(),
            "my own scarbook\n"
        );
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine\n");
        for (name, content) in embedded_skills() {
            assert_eq!(
                std::fs::read_to_string(home.join(format!(".claude/skills/{name}/SKILL.md")))
                    .unwrap(),
                *content,
                "{name} installed content must be the embedded bytes"
            );
        }
        // Second run: nothing rewritten, manifest does not grow.
        let files_before = m.files.len();
        let r2 = install_skills(&mut m, &home, "claude-code")
            .unwrap()
            .unwrap();
        assert_eq!(r2.written, 0);
        assert_eq!(r2.current, 14);
        assert_eq!(m.files.len(), files_before);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn settings_json_preserved_and_invalid_json_never_overwritten() {
        let home = temp_home("settings");
        let file = home.join("settings.json");
        let original = "{\n  \"theme\": \"dark\",\n  \"env\": {\"MINE\": \"1\"},\n  \"hooks\": {\"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"my-own-hook\"}]}]}\n}\n";
        std::fs::write(&file, original).unwrap();
        let mut m = Manifest::default();
        merge_hook_json(&mut m, &file, "claude-code", "claude-code", "cd_test").unwrap();
        let merged = std::fs::read_to_string(&file).unwrap();
        assert!(merged.contains("\"theme\": \"dark\""), "{merged}");
        assert!(merged.contains("\"MINE\": \"1\""), "{merged}");
        assert!(merged.contains("my-own-hook"), "{merged}");
        assert!(merged.contains("hook claude-code"), "{merged}");
        assert_eq!(
            std::fs::read_to_string(home.join("settings.json.crewdiary-bak")).unwrap(),
            original
        );
        // Re-merge is idempotent: still exactly one crewdiary hook per event.
        merge_hook_json(&mut m, &file, "claude-code", "claude-code", "cd_test").unwrap();
        let again = std::fs::read_to_string(&file).unwrap();
        assert_eq!(again.matches("hook claude-code").count(), 4, "{again}");

        // Invalid JSON: hard error, file byte-identical afterwards.
        let bad = home.join("bad.json");
        std::fs::write(&bad, "{not json").unwrap();
        let mut m2 = Manifest::default();
        assert!(merge_hook_json(&mut m2, &bad, "claude-code", "claude-code", "cd_test").is_err());
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), "{not json");
        assert!(m2.files.is_empty(), "nothing recorded for a refused file");

        // Non-object env: refused rather than replaced.
        let weird = home.join("weird.json");
        std::fs::write(&weird, "{\"env\": \"oops\"}").unwrap();
        assert!(read_settings_json(&weird, "claude-code").is_err());
        assert_eq!(
            std::fs::read_to_string(&weird).unwrap(),
            "{\"env\": \"oops\"}"
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn undo_paths_constrained_to_known_agent_config_locations() {
        let home = Path::new("/home/example");
        let crew = Path::new("/home/example/.crewdiary");
        for ok in [
            "/home/example/.claude/settings.json",
            "/home/example/.claude/skills/scarbook/SKILL.md",
            "/home/example/.config/opencode/plugin/crewdiary.ts",
            "/home/example/.agents/skills/x/SKILL.md",
            "/home/example/.crewdiary/tokens/claude-code",
        ] {
            assert!(undo_path_allowed(Path::new(ok), home, crew, false), "{ok}");
        }
        for bad in [
            "/etc/passwd",
            "/home/example/.ssh/id_rsa",
            "/home/example/Documents/notes.txt",
            "/home/example/.claude/../../.ssh/id_rsa",
            "/home/example/.crewdiary/crewdiary.db",
            "relative/settings.json",
            "/home/example/.claude", // root itself is not a file target
        ] {
            assert!(
                !undo_path_allowed(Path::new(bad), home, crew, false),
                "{bad}"
            );
        }
        // Dirs setup created may be the roots / .config themselves.
        assert!(undo_path_allowed(
            Path::new("/home/example/.claude"),
            home,
            crew,
            true
        ));
        assert!(undo_path_allowed(
            Path::new("/home/example/.config"),
            home,
            crew,
            true
        ));
        assert!(!undo_path_allowed(Path::new("/etc"), home, crew, true));
        // A created root dir that exists on disk is removable.
        let tmp = temp_home("undo-root");
        std::fs::create_dir_all(tmp.join(".agents/skills")).unwrap();
        assert!(undo_path_allowed(
            &tmp.join(".agents"),
            &tmp,
            &tmp.join(".crewdiary"),
            true
        ));
        assert!(undo_path_allowed(
            &tmp.join(".agents/skills"),
            &tmp,
            &tmp.join(".crewdiary"),
            true
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(safe_agent_name("claude-code"));
        assert!(!safe_agent_name("../../etc/passwd"));
        assert!(!safe_agent_name("a/b"));
        assert!(!safe_agent_name(".."));
    }

    #[test]
    fn redact_secrets_strips_credentials_keeps_shape() {
        let out = redact_secrets(
            "API_KEY=supersecretvalue curl -H 'Authorization: Bearer abcdefghijklmnopqrstuvwxyz' https://user:pass123@example.com/x sk-1234567890abcdefghij",
        );
        for secret in [
            "supersecretvalue",
            "abcdefghijklmnopqrstuvwxyz",
            "pass123",
            "sk-1234567890abcdefghij",
        ] {
            assert!(!out.contains(secret), "{out}");
        }
        assert!(out.contains("API_KEY=[redacted]"), "{out}");
        assert_eq!(
            redact_secrets("tests pass, token count 5000"),
            "tests pass, token count 5000"
        );
    }

    #[test]
    fn setup_prompt_has_safety_lines() {
        for needle in [
            "Never approve your own decisions",
            "Never put a key, token or password in this chat",
            "crewdiary setup --yes",
            "crewdiary doctor",
            "fully local",
            "already-answered",
            "snippet-only",
        ] {
            assert!(SETUP_PROMPT.contains(needle), "prompt missing {needle}");
        }
    }
}
