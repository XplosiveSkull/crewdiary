//! Provider switch core — "the switch that asks the boss".
//!
//! Clean-room steal of the provider-switcher idea (presets, key-fields-only
//! edits, import-existing, backup + undo), upgraded with crewdiary's moat:
//! every switch leaves a diary receipt in the hash-chained ledger, and an
//! agent can only *request* a switch — the request lands as a pending
//! decision for the boss, who supplies the key at approval time.
//!
//! Security invariants:
//! - API keys are written only into the tool's own config file (and its
//!   private backup copy). They never enter settings, the ledger, decision
//!   context, diff previews, or error messages — only a masked suffix
//!   (`••••last4`) is recorded.
//! - Edits touch key fields only (endpoint / key / model). Hooks, MCP
//!   servers, comments and unrelated sections survive.
//! - Writes are atomic (temp file in the same directory + rename, 0600 on
//!   Unix) and every switch is preceded by a backup under
//!   `<crewdiary home>/provider-backups/<tool>/<timestamp>-<n>/` (0700/0600).
//! - A config that does not parse (e.g. JSONC comments in a `.json` file)
//!   is an honest error; the file is never overwritten.

use anyhow::{bail, Context, Result};
use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

// ---------------------------------------------------------------- presets

struct Preset {
    id: &'static str,
    name: &'static str,
    anthropic_url: &'static str,
    openai_url: &'static str,
    gemini_url: &'static str,
    model: &'static str,
    note: &'static str,
}

const PRESETS: &[Preset] = &[
    Preset { id: "anthropic", name: "Anthropic", anthropic_url: "https://api.anthropic.com", openai_url: "https://api.anthropic.com/v1", gemini_url: "", model: "claude-sonnet-4-5", note: "Official. Empty key clears key fields and uses your subscription login where the tool supports it." },
    Preset { id: "openai", name: "OpenAI", anthropic_url: "", openai_url: "https://api.openai.com/v1", gemini_url: "", model: "gpt-5", note: "Official. Empty key clears key fields and uses your subscription login where the tool supports it." },
    Preset { id: "kimi", name: "Kimi (Moonshot)", anthropic_url: "https://api.moonshot.ai/anthropic", openai_url: "https://api.moonshot.ai/v1", gemini_url: "", model: "moonshot-v1-128k", note: "Moonshot AI. Anthropic- and OpenAI-compatible endpoints." },
    Preset { id: "deepseek", name: "DeepSeek", anthropic_url: "https://api.deepseek.com/anthropic", openai_url: "https://api.deepseek.com/v1", gemini_url: "", model: "deepseek-chat", note: "Anthropic- and OpenAI-compatible endpoints." },
    Preset { id: "glm", name: "GLM (Zhipu)", anthropic_url: "https://open.bigmodel.cn/api/anthropic", openai_url: "https://open.bigmodel.cn/api/paas/v4", gemini_url: "", model: "glm-4.5", note: "Zhipu GLM. Anthropic- and OpenAI-compatible endpoints." },
    Preset { id: "minimax", name: "MiniMax", anthropic_url: "https://api.minimax.io/anthropic", openai_url: "https://api.minimax.io/v1", gemini_url: "", model: "MiniMax-M2", note: "Anthropic- and OpenAI-compatible endpoints." },
    Preset { id: "openrouter", name: "OpenRouter", anthropic_url: "https://openrouter.ai/api", openai_url: "https://openrouter.ai/api/v1", gemini_url: "", model: "anthropic/claude-sonnet-4.5", note: "One key, many models. Model ids are namespaced (vendor/model)." },
    Preset { id: "bedrock", name: "AWS Bedrock", anthropic_url: "", openai_url: "", gemini_url: "", model: "anthropic.claude-sonnet-4-5", note: "Special: Bedrock uses AWS credentials, not a plain API key. Supply your gateway/relay endpoint and its key, or configure AWS credentials in the tool itself." },
    Preset { id: "nvidia-nim", name: "NVIDIA NIM", anthropic_url: "", openai_url: "https://integrate.api.nvidia.com/v1", gemini_url: "", model: "meta/llama-3.3-70b-instruct", note: "OpenAI-compatible hosted NIM endpoints." },
    Preset { id: "siliconflow", name: "SiliconFlow", anthropic_url: "", openai_url: "https://api.siliconflow.com/v1", gemini_url: "", model: "deepseek-ai/DeepSeek-V3", note: "OpenAI-compatible. Model ids are namespaced (vendor/model)." },
    Preset { id: "groq", name: "Groq", anthropic_url: "", openai_url: "https://api.groq.com/openai/v1", gemini_url: "", model: "llama-3.3-70b-versatile", note: "OpenAI-compatible, very fast inference." },
    Preset { id: "together", name: "Together AI", anthropic_url: "", openai_url: "https://api.together.xyz/v1", gemini_url: "", model: "meta-llama/Llama-3.3-70B-Instruct-Turbo", note: "OpenAI-compatible." },
    Preset { id: "fireworks", name: "Fireworks AI", anthropic_url: "", openai_url: "https://api.fireworks.ai/inference/v1", gemini_url: "", model: "accounts/fireworks/models/llama-v3p3-70b-instruct", note: "OpenAI-compatible." },
    Preset { id: "mistral", name: "Mistral", anthropic_url: "", openai_url: "https://api.mistral.ai/v1", gemini_url: "", model: "mistral-large-latest", note: "OpenAI-compatible." },
    Preset { id: "xai", name: "xAI (Grok)", anthropic_url: "", openai_url: "https://api.x.ai/v1", gemini_url: "", model: "grok-4", note: "OpenAI-compatible." },
    Preset { id: "gemini", name: "Google Gemini", anthropic_url: "", openai_url: "https://generativelanguage.googleapis.com/v1beta/openai/", gemini_url: "https://generativelanguage.googleapis.com", model: "gemini-2.5-pro", note: "Official. Empty key clears key fields and uses your Google login where the tool supports it." },
    Preset { id: "qwen", name: "Qwen (DashScope)", anthropic_url: "https://dashscope.aliyuncs.com/apps/anthropic", openai_url: "https://dashscope.aliyuncs.com/compatible-mode/v1", gemini_url: "", model: "qwen-max", note: "Alibaba DashScope. Anthropic- and OpenAI-compatible endpoints." },
    Preset { id: "stepfun", name: "StepFun", anthropic_url: "", openai_url: "https://api.stepfun.com/v1", gemini_url: "", model: "step-2-16k", note: "OpenAI-compatible." },
    Preset { id: "ollama", name: "Ollama (local)", anthropic_url: "http://localhost:11434", openai_url: "http://localhost:11434/v1", gemini_url: "", model: "llama3.1", note: "Local models, no key needed. Pull the model in Ollama first." },
    Preset { id: "lm-studio", name: "LM Studio (local)", anthropic_url: "", openai_url: "http://localhost:1234/v1", gemini_url: "", model: "local-model", note: "Local models, no key needed. Load a model and start the local server first." },
    Preset { id: "custom", name: "Custom endpoint", anthropic_url: "", openai_url: "", gemini_url: "", model: "", note: "Any relay or self-hosted endpoint. You supply endpoint, model and key (key may be empty for a local endpoint)." },
];

fn preset_by_id(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// All provider presets: `[{id,name,anthropic_url,openai_url,gemini_url,model,note}]`.
/// An empty URL means that preset has no endpoint speaking that protocol —
/// switching then needs a user-supplied relay endpoint.
pub fn presets_json() -> Value {
    Value::Array(
        PRESETS
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.name,
                    "anthropic_url": p.anthropic_url,
                    "openai_url": p.openai_url,
                    "gemini_url": p.gemini_url,
                    "model": p.model,
                    "note": p.note,
                })
            })
            .collect(),
    )
}

// ------------------------------------------------------------------- tools

struct Tool {
    id: &'static str,
    name: &'static str,
    mark: &'static str,
    config_label: &'static str,
    restart_note: &'static str,
    preserved_note: &'static str,
}

const TOOLS: &[Tool] = &[
    Tool {
        id: "claude-code",
        name: "Claude Code",
        mark: "CC",
        config_label: ".claude/settings.json",
        restart_note: "Restart Claude Code (or start a new session) to pick up the new provider.",
        preserved_note: "hooks, MCP servers and all other settings: preserved",
    },
    Tool {
        id: "codex",
        name: "Codex",
        mark: "Cx",
        config_label: ".codex/config.toml",
        restart_note: "Restart Codex (or start a new session) to pick up the new provider.",
        preserved_note: "comments and all other TOML sections: preserved",
    },
    Tool {
        id: "gemini",
        name: "Gemini CLI",
        mark: "G",
        config_label: ".gemini/settings.json + .gemini/.env",
        restart_note: "Restart Gemini CLI (or start a new session) to pick up the new provider.",
        preserved_note: "other settings and .env lines/comments: preserved",
    },
    Tool {
        id: "opencode",
        name: "OpenCode",
        mark: "OC",
        config_label: ".config/opencode/opencode.json",
        restart_note: "Restart OpenCode (or start a new session) to pick up the new provider.",
        preserved_note: "other providers and settings: preserved",
    },
];

fn tool_by_id(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == id)
}

/// Root that tool configs live under. `CREWDIARY_TOOL_HOME` overrides it
/// (tests, portable setups); otherwise the user's home directory.
fn tool_root() -> PathBuf {
    if let Ok(h) = std::env::var("CREWDIARY_TOOL_HOME") {
        if !h.trim().is_empty() {
            return PathBuf::from(h);
        }
    }
    for var in ["HOME", "USERPROFILE"] {
        if let Ok(h) = std::env::var(var) {
            if !h.trim().is_empty() {
                return PathBuf::from(h);
            }
        }
    }
    PathBuf::from(".")
}

/// Relative config paths for a tool (the set backed up / restored together).
/// OpenCode has two historical locations; the existing one wins.
fn tool_rel_paths(tool: &str, root: &Path) -> Vec<PathBuf> {
    match tool {
        "claude-code" => vec![PathBuf::from(".claude/settings.json")],
        "codex" => vec![PathBuf::from(".codex/config.toml")],
        "gemini" => vec![
            PathBuf::from(".gemini/settings.json"),
            PathBuf::from(".gemini/.env"),
        ],
        "opencode" => {
            let primary = PathBuf::from(".config/opencode/opencode.json");
            let alternate = PathBuf::from(".opencode/opencode.json");
            if root.join(&primary).exists() || !root.join(&alternate).exists() {
                vec![primary]
            } else {
                vec![alternate]
            }
        }
        _ => vec![],
    }
}

/// Every relative path a backup manifest may legitimately name for a tool
/// (undo refuses anything else, so a tampered manifest cannot write
/// outside the tool's config files).
fn tool_allowed_rel_paths(tool: &str) -> Vec<PathBuf> {
    match tool {
        "opencode" => vec![
            PathBuf::from(".config/opencode/opencode.json"),
            PathBuf::from(".opencode/opencode.json"),
        ],
        other => tool_rel_paths(other, Path::new("")),
    }
}

fn tool_detected(tool: &str, root: &Path) -> bool {
    tool_rel_paths(tool, root)
        .iter()
        .any(|rel| root.join(rel).exists())
}

// --------------------------------------------------------------- validation

fn validate_tool(id: &str) -> Result<&'static Tool> {
    tool_by_id(id).ok_or_else(|| {
        anyhow::anyhow!(
            "unknown tool '{id}' (expected one of: {})",
            TOOLS.iter().map(|t| t.id).collect::<Vec<_>>().join(", ")
        )
    })
}

fn validate_preset(id: &str) -> Result<&'static Preset> {
    if id == "default" {
        bail!("'default' is your imported existing config, not a switchable preset — pick a provider preset");
    }
    preset_by_id(id).ok_or_else(|| anyhow::anyhow!("unknown provider preset '{id}'"))
}

fn validate_model(model: &str) -> Result<String> {
    let model = model.trim();
    if model.is_empty() {
        bail!("model is empty — pick a model for this provider");
    }
    if model.chars().count() > 200 {
        bail!("model name is too long (over 200 characters)");
    }
    if model.chars().any(|c| c.is_control()) {
        bail!("model name contains control characters");
    }
    Ok(model.to_string())
}

/// Returns the endpoint host (lowercased, brackets stripped for IPv6).
fn validate_endpoint(endpoint: &str) -> Result<String> {
    let endpoint = endpoint.trim();
    if endpoint.is_empty() {
        bail!("endpoint is empty — supply the provider endpoint URL");
    }
    if endpoint
        .chars()
        .any(|c| c.is_whitespace() || c.is_control())
    {
        bail!("endpoint URL must not contain spaces or control characters");
    }
    let rest = endpoint
        .strip_prefix("https://")
        .or_else(|| endpoint.strip_prefix("http://"))
        .ok_or_else(|| anyhow::anyhow!("endpoint must start with http:// or https://"))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        bail!("endpoint URL has no host");
    }
    if authority.contains('@') {
        bail!("endpoint URL must not contain credentials (user:pass@) — paste the key in the key field instead");
    }
    let host = if let Some(stripped) = authority.strip_prefix('[') {
        // IPv6 literal: [::1] or [::1]:8080
        let (host, tail) = stripped
            .split_once(']')
            .ok_or_else(|| anyhow::anyhow!("endpoint URL has a malformed IPv6 host"))?;
        if !tail.is_empty() {
            let port = tail
                .strip_prefix(':')
                .ok_or_else(|| anyhow::anyhow!("endpoint URL has a malformed port"))?;
            if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                bail!("endpoint URL has a malformed port");
            }
        }
        host.to_string()
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => {
                if port.is_empty() || !port.bytes().all(|b| b.is_ascii_digit()) {
                    bail!("endpoint URL has a malformed port");
                }
                host.to_string()
            }
            None => authority.to_string(),
        }
    };
    if host.is_empty() {
        bail!("endpoint URL has no host");
    }
    // Endpoints are recorded in the diary; a key smuggled in the query
    // string would be recorded with it.
    if let Some(query) = endpoint.split_once('?').map(|(_, q)| q) {
        for pair in query.split('&') {
            if let Some((name, _)) = pair.split_once('=') {
                if matches!(
                    name.to_ascii_lowercase().as_str(),
                    "key" | "api_key" | "apikey" | "token" | "access_token" | "password" | "secret"
                ) {
                    bail!("endpoint URL must not contain a key in its query string — paste the key in the key field instead");
                }
            }
        }
    }
    Ok(host.to_ascii_lowercase())
}

fn is_local_host(host: &str) -> bool {
    host == "localhost"
        || host == "::1"
        || host == "0.0.0.0"
        || host
            .strip_prefix("127.")
            .map(|rest| rest.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
            .unwrap_or(false)
}

fn validate_key(key: &str) -> Result<()> {
    if key.chars().count() > 4096 {
        bail!("API key is too long (over 4096 characters)");
    }
    if key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        bail!("API key must not contain spaces or control characters — paste the key exactly as issued");
    }
    Ok(())
}

/// Masked key reference for diary/settings/UI: `••••last4`.
/// Keys of four characters or fewer are fully masked (showing the last
/// four would reveal the whole secret).
fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 4 {
        return "••••".to_string();
    }
    let last4: String = chars[chars.len() - 4..].iter().collect();
    format!("••••{last4}")
}

/// Endpoints read back from a hand-edited config may embed credentials
/// (`https://user:pass@host`, `?api_key=...`). Those must never reach
/// settings, the ledger, or the UI, so display/storage copies are scrubbed.
fn sanitize_endpoint(endpoint: &str) -> String {
    let mut out = endpoint.trim().to_string();
    if let Some(scheme_end) = out.find("://") {
        let rest = &out[scheme_end + 3..];
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        if let Some(at) = rest[..authority_end].rfind('@') {
            out = format!("{}••••@{}", &out[..scheme_end + 3], &rest[at + 1..]);
        }
    }
    if let Some(query_start) = out.find('?') {
        let (base, query) = out.split_at(query_start + 1);
        let scrubbed: Vec<String> = query
            .split('&')
            .map(|pair| match pair.split_once('=') {
                Some((name, _))
                    if matches!(
                        name.to_ascii_lowercase().as_str(),
                        "key"
                            | "api_key"
                            | "apikey"
                            | "token"
                            | "access_token"
                            | "password"
                            | "secret"
                    ) =>
                {
                    format!("{name}=••••")
                }
                _ => pair.to_string(),
            })
            .collect();
        out = format!("{base}{}", scrubbed.join("&"));
    }
    out
}

fn clean_actor(actor: &str) -> String {
    let actor = crate::db::clean_line(actor);
    let actor: String = actor.chars().take(64).collect();
    if actor.is_empty() {
        "boss".to_string()
    } else {
        actor
    }
}

// ------------------------------------------------------------ target resolve

struct Target {
    preset: &'static Preset,
    model: String,
    endpoint: String,
    host: String,
}

fn default_endpoint(tool: &str, preset: &Preset) -> &'static str {
    match tool {
        // Claude Code speaks the Anthropic protocol.
        "claude-code" => preset.anthropic_url,
        // Gemini CLI's base-URL env expects a Gemini-API base for the
        // official preset; other presets fall back to their OpenAI URL
        // (a relay speaking the Gemini shape can be supplied manually).
        "gemini" if preset.id == "gemini" => preset.gemini_url,
        _ => preset.openai_url,
    }
}

fn resolve_target(
    tool: &'static Tool,
    preset: &'static Preset,
    model: Option<&str>,
    endpoint: Option<&str>,
) -> Result<Target> {
    let model = match model.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => validate_model(m)?,
        None => {
            if preset.model.is_empty() {
                bail!(
                    "preset '{}' has no default model — supply a model",
                    preset.name
                );
            }
            validate_model(preset.model)?
        }
    };
    let endpoint = match endpoint.map(str::trim).filter(|e| !e.is_empty()) {
        Some(e) => e.to_string(),
        None => {
            let default = default_endpoint(tool.id, preset);
            if default.is_empty() {
                let protocol = if tool.id == "claude-code" {
                    "Anthropic-compatible"
                } else {
                    "OpenAI-compatible"
                };
                bail!(
                    "{} has no {protocol} endpoint for {} — supply a relay endpoint URL to switch anyway",
                    preset.name,
                    tool.name
                );
            }
            default.to_string()
        }
    };
    let host = validate_endpoint(&endpoint)?;
    Ok(Target {
        preset,
        model,
        endpoint,
        host,
    })
}

/// Whether an empty key is acceptable for this switch: local providers,
/// a custom local endpoint, or an official preset (clearing key fields
/// falls back to the tool's subscription/OAuth login).
fn empty_key_allowed(target: &Target) -> bool {
    matches!(target.preset.id, "ollama" | "lm-studio")
        || matches!(target.preset.id, "anthropic" | "openai" | "gemini")
        || (target.preset.id == "custom" && is_local_host(&target.host))
}

// ------------------------------------------------------------- saved state

const STATE_KEY: &str = "providers_state";

fn empty_state() -> Value {
    json!({"tools": {}, "last_switch": null})
}

fn load_state_strict(conn: &Connection) -> Result<Value> {
    match crate::db::setting(conn, STATE_KEY) {
        None => Ok(empty_state()),
        Some(raw) => {
            let value: Value = serde_json::from_str(&raw).map_err(|_| {
                anyhow::anyhow!(
                    "saved provider state is unreadable — refusing to overwrite it; \
                     check the '{STATE_KEY}' setting"
                )
            })?;
            if value.is_object() {
                Ok(value)
            } else {
                bail!("saved provider state is unreadable — refusing to overwrite it")
            }
        }
    }
}

fn load_state(conn: &Connection) -> Value {
    load_state_strict(conn).unwrap_or_else(|_| empty_state())
}

fn save_state(conn: &Connection, state: &Value) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    )?;
    crate::db::set_setting(conn, STATE_KEY, &state.to_string())
}

fn tool_state<'a>(state: &'a Value, tool: &str) -> Option<&'a Map<String, Value>> {
    state
        .get("tools")
        .and_then(|t| t.get(tool))
        .and_then(|t| t.as_object())
}

fn tool_state_mut<'a>(state: &'a mut Value, tool: &str) -> &'a mut Map<String, Value> {
    let root = state.as_object_mut().expect("state is an object");
    let tools = root.entry("tools".to_string()).or_insert_with(|| json!({}));
    if !tools.is_object() {
        *tools = json!({});
    }
    let entry = tools
        .as_object_mut()
        .expect("tools is an object")
        .entry(tool.to_string())
        .or_insert_with(
            || json!({"saved": [], "active": null, "last_backup": null, "backups": []}),
        );
    if !entry.is_object() {
        *entry = json!({"saved": [], "active": null, "last_backup": null, "backups": []});
    }
    entry.as_object_mut().expect("tool state is an object")
}

fn saved_list(state: &Value, tool: &str) -> Vec<Value> {
    tool_state(state, tool)
        .and_then(|t| t.get("saved"))
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default()
}

/// Run `f` inside a transaction when the connection is not already in one,
/// so a state save + ledger receipt land together or not at all.
fn with_tx<T>(conn: &Connection, f: impl FnOnce() -> Result<T>) -> Result<T> {
    if !conn.is_autocommit() {
        return f();
    }
    conn.execute_batch("BEGIN IMMEDIATE")?;
    match f() {
        Ok(v) => {
            conn.execute_batch("COMMIT")?;
            Ok(v)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- precedent

/// Count of past `provider.switched` ledger events per (tool, preset).
fn precedent_map(conn: &Connection) -> HashMap<(String, String), i64> {
    let mut map = HashMap::new();
    let Ok(mut stmt) =
        conn.prepare("SELECT payload_json FROM events WHERE kind='provider.switched'")
    else {
        return map;
    };
    let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) else {
        return map;
    };
    for payload in rows.flatten() {
        if let Ok(v) = serde_json::from_str::<Value>(&payload) {
            if let (Some(tool), Some(preset)) = (
                v.get("tool").and_then(|t| t.as_str()),
                v.get("preset").and_then(|p| p.as_str()),
            ) {
                *map.entry((tool.to_string(), preset.to_string()))
                    .or_insert(0) += 1;
            }
        }
    }
    map
}

fn precedent_count(conn: &Connection, tool: &str, preset: &str) -> i64 {
    precedent_map(conn)
        .get(&(tool.to_string(), preset.to_string()))
        .copied()
        .unwrap_or(0)
}

fn last_switch_from_events(conn: &Connection) -> Option<Value> {
    let payload: String = conn
        .query_row(
            "SELECT payload_json FROM events WHERE kind='provider.switched' ORDER BY id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok()?;
    serde_json::from_str(&payload).ok()
}

// ------------------------------------------------------------ file plumbing

#[cfg(unix)]
fn restrict(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
}
#[cfg(not(unix))]
fn restrict(_path: &Path, _mode: u32) {}

fn ensure_private_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)
        .with_context(|| format!("creating directory {}", dir.display()))?;
    restrict(dir, 0o700);
    Ok(())
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Atomic write: temp file in the same directory (0600 on Unix), fsync,
/// rename over the target. A crash leaves either the old or the new file,
/// never a half-written config.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("config path {} has no parent directory", path.display()))?;
    std::fs::create_dir_all(parent)
        .with_context(|| format!("creating directory {}", parent.display()))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "config".to_string());
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = parent.join(format!(
        ".{file_name}.crewdiary-tmp-{}-{n}",
        std::process::id()
    ));
    let write_temp = |temp: &Path| -> Result<()> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(temp)
            .with_context(|| format!("creating temp file in {}", parent.display()))?;
        use std::io::Write;
        file.write_all(bytes)
            .with_context(|| format!("writing {}", path.display()))?;
        file.sync_all().ok();
        Ok(())
    };
    if let Err(e) = write_temp(&temp) {
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    restrict(&temp, 0o600);
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(e).with_context(|| format!("replacing {}", path.display()));
    }
    restrict(path, 0o600);
    #[cfg(unix)]
    {
        // Best-effort directory fsync so the rename itself is durable.
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}

/// Apply a set of file writes (`None` deletes the file, used by undo to
/// remove a config the switch created). On failure the original contents
/// are restored best-effort before the error is returned.
fn apply_writes(writes: &[(PathBuf, Option<Vec<u8>>)]) -> Result<()> {
    let snapshot: Vec<(PathBuf, Option<Vec<u8>>)> = writes
        .iter()
        .map(|(path, _)| (path.clone(), std::fs::read(path).ok()))
        .collect();
    let attempt = |set: &[(PathBuf, Option<Vec<u8>>)]| -> Result<()> {
        for (path, content) in set {
            match content {
                Some(bytes) => atomic_write(path, bytes)?,
                None => match std::fs::remove_file(path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => {
                        return Err(e).with_context(|| format!("removing {}", path.display()))
                    }
                },
            }
        }
        Ok(())
    };
    if let Err(e) = attempt(writes) {
        let _ = attempt(&snapshot);
        return Err(e);
    }
    Ok(())
}

/// Back up the tool's config file set before a switch. Returns the backup
/// directory. A manifest records which files existed, so undo can also
/// remove a config file the switch created.
fn make_backup(tool: &str, root: &Path) -> Result<PathBuf> {
    let rel_paths = tool_rel_paths(tool, root);
    let base = crate::db::home_dir().join("provider-backups").join(tool);
    ensure_private_dir(&crate::db::home_dir().join("provider-backups"))?;
    ensure_private_dir(&base)?;
    let stamp = crate::db::now_local().format("%Y%m%d-%H%M%S").to_string();
    let mut n = 1u64;
    let backup_dir = loop {
        let candidate = base.join(format!("{stamp}-{n}"));
        match std::fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                n += 1;
                if n > 10_000 {
                    bail!(
                        "could not allocate a backup directory under {}",
                        base.display()
                    );
                }
            }
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("creating backup directory {}", candidate.display()))
            }
        }
    };
    restrict(&backup_dir, 0o700);
    let mut manifest_files = Vec::new();
    for rel in &rel_paths {
        let source = root.join(rel);
        let existed = source.exists();
        if existed {
            let bytes = std::fs::read(&source)
                .with_context(|| format!("backing up {}", source.display()))?;
            let dest = backup_dir.join(rel);
            if let Some(parent) = dest.parent() {
                ensure_private_dir(parent)?;
            }
            atomic_write(&dest, &bytes)?;
        }
        manifest_files.push(json!({
            "path": rel.to_string_lossy(),
            "existed": existed,
        }));
    }
    let manifest = json!({
        "tool": tool,
        "created_at": crate::db::ts(crate::db::now_local()),
        "files": manifest_files,
    });
    atomic_write(
        &backup_dir.join("manifest.json"),
        format!("{}\n", serde_json::to_string_pretty(&manifest)?).as_bytes(),
    )?;
    Ok(backup_dir)
}

// --------------------------------------------------------- config: reading

struct Current {
    provider: String,
    provider_id: Option<String>,
    model: String,
    endpoint: String,
    masked: String,
}

impl Current {
    fn to_json(&self) -> Value {
        json!({
            "provider": self.provider,
            "provider_id": self.provider_id,
            "model": self.model,
            "endpoint": self.endpoint,
            "masked": self.masked,
        })
    }
}

fn normalize_url(url: &str) -> &str {
    url.trim().trim_end_matches('/')
}

/// Name the provider behind an endpoint: preset match first, then a saved
/// provider with the same endpoint, then the tool's official default when
/// no endpoint is set, else "Custom".
fn provider_for_endpoint(tool: &str, endpoint: &str, saved: &[Value]) -> (String, Option<String>) {
    if !endpoint.trim().is_empty() {
        let needle = normalize_url(endpoint);
        for preset in PRESETS {
            for url in [preset.anthropic_url, preset.openai_url, preset.gemini_url] {
                if !url.is_empty() && normalize_url(url) == needle {
                    return (preset.name.to_string(), Some(preset.id.to_string()));
                }
            }
        }
        for entry in saved {
            if let Some(saved_endpoint) = entry.get("endpoint").and_then(|e| e.as_str()) {
                if !saved_endpoint.is_empty() && normalize_url(saved_endpoint) == needle {
                    let name = entry
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("Custom")
                        .to_string();
                    let id = entry
                        .get("preset")
                        .and_then(|p| p.as_str())
                        .map(str::to_string);
                    return (name, id);
                }
            }
        }
        return ("Custom".to_string(), Some("custom".to_string()));
    }
    match tool {
        "claude-code" => ("Anthropic".to_string(), Some("anthropic".to_string())),
        "codex" => ("OpenAI".to_string(), Some("openai".to_string())),
        "gemini" => ("Google Gemini".to_string(), Some("gemini".to_string())),
        _ => ("Default".to_string(), Some("default".to_string())),
    }
}

fn read_json_object(path: &Path) -> Result<Option<Map<String, Value>>> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    if text.trim().is_empty() {
        return Ok(Some(Map::new()));
    }
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        anyhow::anyhow!(
            "{} is not valid JSON ({e}); crewdiary will not overwrite it — \
             JSON comments/JSONC are not supported, fix the file and retry",
            path.display()
        )
    })?;
    match value {
        Value::Object(map) => Ok(Some(map)),
        _ => bail!(
            "{} does not contain a JSON object; crewdiary will not overwrite it",
            path.display()
        ),
    }
}

fn json_string(map: &Map<String, Value>, key: &str) -> String {
    map.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn read_current_claude(root: &Path, saved: &[Value]) -> Result<Option<Current>> {
    let path = root.join(".claude/settings.json");
    let Some(settings) = read_json_object(&path)? else {
        return Ok(None);
    };
    let env = match settings.get("env") {
        None => Map::new(),
        Some(Value::Object(env)) => env.clone(),
        Some(_) => bail!(
            "{} has a non-object \"env\"; crewdiary will not overwrite it",
            path.display()
        ),
    };
    let endpoint = json_string(&env, "ANTHROPIC_BASE_URL");
    let key = {
        let token = json_string(&env, "ANTHROPIC_AUTH_TOKEN");
        if token.is_empty() {
            json_string(&env, "ANTHROPIC_API_KEY")
        } else {
            token
        }
    };
    let (provider, provider_id) = provider_for_endpoint("claude-code", &endpoint, saved);
    Ok(Some(Current {
        provider,
        provider_id,
        model: json_string(&settings, "model"),
        endpoint: sanitize_endpoint(&endpoint),
        masked: if key.is_empty() {
            String::new()
        } else {
            mask_key(&key)
        },
    }))
}

// --- Codex TOML (line-based, comment-preserving) ---

/// Split a TOML `key = value # comment` line into (value_text, comment).
/// The comment search respects quoted strings.
fn split_toml_value_comment(rest: &str) -> (String, String) {
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    for (i, c) in rest.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if in_basic => escaped = true,
            '"' if !in_literal => in_basic = !in_basic,
            '\'' if !in_basic => in_literal = !in_literal,
            '#' if !in_basic && !in_literal => {
                return (
                    rest[..i].trim().to_string(),
                    rest[i..].trim_end().to_string(),
                );
            }
            _ => {}
        }
    }
    (rest.trim().to_string(), String::new())
}

/// Parse a TOML basic ("...") or literal ('...') string value.
fn parse_toml_string(value_text: &str) -> Option<String> {
    let value_text = value_text.trim();
    if let Some(inner) = value_text.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = inner.chars();
        loop {
            match chars.next()? {
                '"' => return Some(out),
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                },
                c => out.push(c),
            }
        }
    }
    if let Some(inner) = value_text.strip_prefix('\'') {
        let end = inner.find('\'')?;
        return Some(inner[..end].to_string());
    }
    None
}

fn toml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Section header name of a TOML line, e.g. `[model_providers.foo]` ->
/// `model_providers.foo`. Array-of-tables `[[x]]` returns `x` too (its
/// keys are not top-level, which is all the caller needs to know).
fn toml_section(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    let inner = trimmed.trim_start_matches('[');
    let end = inner.find(']')?;
    // Normalise quoted components: [model_providers."crewdiary-kimi"]
    // is the same section as [model_providers.crewdiary-kimi].
    Some(
        inner[..end]
            .trim()
            .replace(['"', '\''], "")
            .replace(" .", ".")
            .replace(". ", "."),
    )
}

/// If a line is a simple `key = value` assignment, return (key, value_text,
/// trailing_comment). Dotted keys are returned whole.
fn toml_assignment(line: &str) -> Option<(String, String, String)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') || trimmed.starts_with('[') {
        return None;
    }
    // Find '=' outside quotes.
    let mut in_basic = false;
    let mut in_literal = false;
    let mut escaped = false;
    for (i, c) in trimmed.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if in_basic => escaped = true,
            '"' if !in_literal => in_basic = !in_basic,
            '\'' if !in_basic => in_literal = !in_literal,
            '=' if !in_basic && !in_literal => {
                let key = trimmed[..i]
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string();
                if key.is_empty() {
                    return None;
                }
                let (value, comment) = split_toml_value_comment(&trimmed[i + 1..]);
                return Some((key, value, comment));
            }
            _ => {}
        }
    }
    None
}

struct CodexConfig {
    model: String,
    model_provider: String,
    /// section id -> (name, base_url, bearer token)
    providers: HashMap<String, (String, String, String)>,
}

fn parse_codex(text: &str) -> CodexConfig {
    let mut config = CodexConfig {
        model: String::new(),
        model_provider: String::new(),
        providers: HashMap::new(),
    };
    let mut section = String::new();
    for line in text.lines() {
        if let Some(header) = toml_section(line) {
            section = header;
            continue;
        }
        let Some((key, value_text, _)) = toml_assignment(line) else {
            continue;
        };
        let Some(value) = parse_toml_string(&value_text) else {
            continue;
        };
        if section.is_empty() {
            match key.as_str() {
                "model" => config.model = value,
                "model_provider" => config.model_provider = value,
                _ => {}
            }
        } else if let Some(id) = section.strip_prefix("model_providers.") {
            let entry = config.providers.entry(id.to_string()).or_default();
            match key.as_str() {
                "name" => entry.0 = value,
                "base_url" => entry.1 = value,
                "experimental_bearer_token" => entry.2 = value,
                _ => {}
            }
        }
    }
    config
}

fn read_current_codex(root: &Path, saved: &[Value]) -> Result<Option<Current>> {
    let path = root.join(".codex/config.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let config = parse_codex(&text);
    let provider_id_raw = if config.model_provider.is_empty() {
        "openai".to_string()
    } else {
        config.model_provider.clone()
    };
    let (section_name, endpoint, key) = config
        .providers
        .get(&provider_id_raw)
        .cloned()
        .unwrap_or_default();
    let (provider, provider_id) =
        if let Some(preset_id) = provider_id_raw.strip_prefix("crewdiary-") {
            match preset_by_id(preset_id) {
                Some(preset) => (preset.name.to_string(), Some(preset.id.to_string())),
                None => (section_name.clone(), Some(preset_id.to_string())),
            }
        } else if provider_id_raw == "openai" {
            ("OpenAI".to_string(), Some("openai".to_string()))
        } else if !section_name.is_empty() {
            (section_name, Some(provider_id_raw.clone()))
        } else if !endpoint.is_empty() {
            provider_for_endpoint("codex", &endpoint, saved)
        } else {
            (provider_id_raw.clone(), Some(provider_id_raw))
        };
    Ok(Some(Current {
        provider,
        provider_id,
        model: config.model,
        endpoint: sanitize_endpoint(&endpoint),
        masked: if key.is_empty() {
            String::new()
        } else {
            mask_key(&key)
        },
    }))
}

// --- Gemini settings.json + .env ---

fn parse_env_file(text: &str) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((key, value)) = trimmed.split_once('=') {
            let mut value = value.trim().to_string();
            if value.len() >= 2
                && ((value.starts_with('"') && value.ends_with('"'))
                    || (value.starts_with('\'') && value.ends_with('\'')))
            {
                value = value[1..value.len() - 1].to_string();
            }
            vars.insert(key.trim().to_string(), value);
        }
    }
    vars
}

fn read_current_gemini(root: &Path, saved: &[Value]) -> Result<Option<Current>> {
    let settings_path = root.join(".gemini/settings.json");
    let env_path = root.join(".gemini/.env");
    let settings = read_json_object(&settings_path)?;
    let env_text = match std::fs::read_to_string(&env_path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", env_path.display())),
    };
    if settings.is_none() && env_text.is_none() {
        return Ok(None);
    }
    let model = settings
        .as_ref()
        .map(|s| match s.get("model") {
            Some(Value::String(m)) => m.clone(),
            Some(Value::Object(obj)) => json_string(obj, "name"),
            _ => String::new(),
        })
        .unwrap_or_default();
    let vars = env_text.as_deref().map(parse_env_file).unwrap_or_default();
    let endpoint = vars
        .get("GOOGLE_GEMINI_BASE_URL")
        .cloned()
        .unwrap_or_default();
    let key = vars
        .get("GEMINI_API_KEY")
        .filter(|k| !k.is_empty())
        .or_else(|| vars.get("GOOGLE_API_KEY"))
        .cloned()
        .unwrap_or_default();
    let (provider, provider_id) = provider_for_endpoint("gemini", &endpoint, saved);
    Ok(Some(Current {
        provider,
        provider_id,
        model,
        endpoint: sanitize_endpoint(&endpoint),
        masked: if key.is_empty() {
            String::new()
        } else {
            mask_key(&key)
        },
    }))
}

fn read_current_opencode(root: &Path, saved: &[Value]) -> Result<Option<Current>> {
    let rel = tool_rel_paths("opencode", root).remove(0);
    let path = root.join(&rel);
    let Some(config) = read_json_object(&path)? else {
        return Ok(None);
    };
    let providers = match config.get("provider") {
        None => Map::new(),
        Some(Value::Object(p)) => p.clone(),
        Some(_) => bail!(
            "{} has a non-object \"provider\"; crewdiary will not overwrite it",
            path.display()
        ),
    };
    let top_model = json_string(&config, "model");
    let (provider_key, model) = match top_model.split_once('/') {
        Some((prefix, rest)) if !prefix.is_empty() => (prefix.to_string(), rest.to_string()),
        _ if providers.len() == 1 => {
            let key = providers.keys().next().expect("one provider").clone();
            (key, top_model.clone())
        }
        _ => (String::new(), top_model.clone()),
    };
    if provider_key.is_empty() {
        let (provider, provider_id) = provider_for_endpoint("opencode", "", saved);
        return Ok(Some(Current {
            provider,
            provider_id,
            model,
            endpoint: String::new(),
            masked: String::new(),
        }));
    }
    let section = providers
        .get(&provider_key)
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let options = section
        .get("options")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();
    let endpoint = {
        let url = json_string(&options, "baseURL");
        if url.is_empty() {
            json_string(&options, "baseUrl")
        } else {
            url
        }
    };
    let key = json_string(&options, "apiKey");
    let (provider, provider_id) = match preset_by_id(&provider_key) {
        Some(preset) => (preset.name.to_string(), Some(preset.id.to_string())),
        None => {
            let name = json_string(&section, "name");
            if name.is_empty() {
                (provider_key.clone(), Some(provider_key))
            } else {
                (name, Some(provider_key))
            }
        }
    };
    Ok(Some(Current {
        provider,
        provider_id,
        model,
        endpoint: sanitize_endpoint(&endpoint),
        masked: if key.is_empty() {
            String::new()
        } else {
            mask_key(&key)
        },
    }))
}

fn read_current(tool: &str, root: &Path, saved: &[Value]) -> Result<Option<Current>> {
    match tool {
        "claude-code" => read_current_claude(root, saved),
        "codex" => read_current_codex(root, saved),
        "gemini" => read_current_gemini(root, saved),
        "opencode" => read_current_opencode(root, saved),
        other => bail!("unknown tool '{other}'"),
    }
}

// --------------------------------------------------------- config: writing

fn pretty_json(map: &Map<String, Value>) -> Result<Vec<u8>> {
    let mut text = serde_json::to_string_pretty(&Value::Object(map.clone()))?;
    text.push('\n');
    Ok(text.into_bytes())
}

fn build_claude_write(
    root: &Path,
    target: &Target,
    key: &str,
) -> Result<Vec<(PathBuf, Option<Vec<u8>>)>> {
    let path = root.join(".claude/settings.json");
    let mut settings = read_json_object(&path)?.unwrap_or_default();
    let mut env = match settings.get("env") {
        None => Map::new(),
        Some(Value::Object(env)) => env.clone(),
        Some(_) => bail!(
            "{} has a non-object \"env\"; crewdiary will not overwrite it",
            path.display()
        ),
    };
    settings.insert("model".to_string(), json!(target.model));
    // Official Anthropic with no key = subscription login: remove the base
    // URL too so nothing points Claude Code away from the official API.
    if target.preset.id == "anthropic"
        && key.is_empty()
        && normalize_url(&target.endpoint) == normalize_url(target.preset.anthropic_url)
    {
        env.remove("ANTHROPIC_BASE_URL");
    } else {
        env.insert("ANTHROPIC_BASE_URL".to_string(), json!(target.endpoint));
    }
    if key.is_empty() {
        env.remove("ANTHROPIC_AUTH_TOKEN");
        env.remove("ANTHROPIC_API_KEY");
    } else {
        env.insert("ANTHROPIC_AUTH_TOKEN".to_string(), json!(key));
        env.remove("ANTHROPIC_API_KEY");
    }
    settings.insert("env".to_string(), Value::Object(env));
    Ok(vec![(path, Some(pretty_json(&settings)?))])
}

/// Replace (or insert) `key = "value"` inside a line range, preserving a
/// trailing comment on the replaced line. `value: None` removes the line.
fn toml_set_in_range(
    lines: &mut Vec<String>,
    start: usize,
    end: usize,
    key: &str,
    value: Option<&str>,
) -> (usize, usize) {
    for i in start..end.min(lines.len()) {
        if let Some((existing_key, _, comment)) = toml_assignment(&lines[i]) {
            if existing_key == key {
                match value {
                    Some(v) => {
                        lines[i] = if comment.is_empty() {
                            format!("{key} = {}", toml_escape(v))
                        } else {
                            format!("{key} = {} {comment}", toml_escape(v))
                        };
                        return (start, end);
                    }
                    None => {
                        lines.remove(i);
                        return (start, end.saturating_sub(1));
                    }
                }
            }
        }
    }
    if let Some(v) = value {
        let insert_at = end.min(lines.len());
        lines.insert(insert_at, format!("{key} = {}", toml_escape(v)));
        return (start, end + 1);
    }
    (start, end)
}

fn build_codex_write(
    root: &Path,
    target: &Target,
    key: &str,
) -> Result<Vec<(PathBuf, Option<Vec<u8>>)>> {
    let path = root.join(".codex/config.toml");
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();

    // Official OpenAI with no key = subscription login via the built-in
    // provider. With a key, a crewdiary-openai section carries the bearer
    // token so the pasted key is actually used.
    let official_openai = target.preset.id == "openai" && key.is_empty();
    let provider_section_id = format!("crewdiary-{}", target.preset.id);
    let model_provider = if official_openai {
        "openai".to_string()
    } else {
        provider_section_id.clone()
    };

    // A provider defined as a dotted key / inline table
    // (model_providers.crewdiary-kimi = { ... }) cannot be edited
    // line-wise without risking invalid TOML; refuse honestly.
    let dotted = format!("model_providers.{provider_section_id}");
    if lines.iter().any(|l| {
        toml_assignment(l)
            .map(|(key, _, _)| key == dotted || key.starts_with(&format!("{dotted}.")))
            .unwrap_or(false)
    }) {
        bail!(
            "{} defines {dotted} as an inline table; crewdiary will not rewrite it — convert it to a [{dotted}] section and retry",
            path.display()
        );
    }

    // Top-level range: everything before the first section header.
    let top_end = lines
        .iter()
        .position(|l| toml_section(l).is_some())
        .unwrap_or(lines.len());
    let (_, top_end) = toml_set_in_range(&mut lines, 0, top_end, "model", Some(&target.model));
    toml_set_in_range(
        &mut lines,
        0,
        top_end,
        "model_provider",
        Some(&model_provider),
    );

    // Provider section range.
    let header = format!("model_providers.{provider_section_id}");
    let section_start = lines
        .iter()
        .position(|l| toml_section(l).as_deref() == Some(header.as_str()));
    match section_start {
        Some(start) => {
            let end = lines
                .iter()
                .enumerate()
                .skip(start + 1)
                .find(|(_, line)| toml_section(line).is_some())
                .map(|(i, _)| i)
                .unwrap_or(lines.len());
            if official_openai {
                // Keep the section harmless; just drop any stored bearer.
                toml_set_in_range(
                    &mut lines,
                    start + 1,
                    end,
                    "experimental_bearer_token",
                    None,
                );
            } else {
                let (_, end) =
                    toml_set_in_range(&mut lines, start + 1, end, "name", Some(target.preset.name));
                let (_, end) = toml_set_in_range(
                    &mut lines,
                    start + 1,
                    end,
                    "base_url",
                    Some(&target.endpoint),
                );
                let (_, end) =
                    toml_set_in_range(&mut lines, start + 1, end, "wire_api", Some("chat"));
                toml_set_in_range(
                    &mut lines,
                    start + 1,
                    end,
                    "experimental_bearer_token",
                    if key.is_empty() { None } else { Some(key) },
                );
            }
        }
        None => {
            if !official_openai {
                if lines.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
                    lines.push(String::new());
                }
                lines.push(format!("[{header}]"));
                lines.push(format!("name = {}", toml_escape(target.preset.name)));
                lines.push(format!("base_url = {}", toml_escape(&target.endpoint)));
                lines.push("wire_api = \"chat\"".to_string());
                if !key.is_empty() {
                    lines.push(format!("experimental_bearer_token = {}", toml_escape(key)));
                }
            }
        }
    }
    let mut out = lines.join(newline);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
    Ok(vec![(path, Some(out.into_bytes()))])
}

/// Set or remove `KEY=value` in .env text, preserving comments and other
/// lines. An existing `export KEY=` prefix is kept.
fn env_set(text: &str, key: &str, value: Option<&str>) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut found = false;
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        let (export_prefix, rest) = match trimmed.strip_prefix("export ") {
            Some(rest) => ("export ", rest),
            None => ("", trimmed),
        };
        let is_match = rest
            .split_once('=')
            .map(|(k, _)| k.trim() == key)
            .unwrap_or(false);
        if is_match {
            found = true;
            match value {
                Some(v) => {
                    lines[i] = format!("{export_prefix}{key}={}", env_value(v));
                    i += 1;
                }
                None => {
                    lines.remove(i);
                }
            }
        } else {
            i += 1;
        }
    }
    if !found {
        if let Some(v) = value {
            lines.push(format!("{key}={}", env_value(v)));
        }
    }
    let mut out = lines.join(newline);
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(newline);
    }
    out
}

fn env_value(value: &str) -> String {
    // Quote only when the raw value could be misread by a dotenv parser.
    if value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-._~:/?#[]@!$&'()*+,;=%".contains(c) && c != '#')
        && !value.contains('#')
    {
        value.to_string()
    } else {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

fn build_gemini_writes(
    root: &Path,
    target: &Target,
    key: &str,
) -> Result<Vec<(PathBuf, Option<Vec<u8>>)>> {
    let settings_path = root.join(".gemini/settings.json");
    let env_path = root.join(".gemini/.env");
    let mut settings = read_json_object(&settings_path)?.unwrap_or_default();
    match settings.get("model").cloned() {
        Some(Value::Object(mut model_obj)) => {
            model_obj.insert("name".to_string(), json!(target.model));
            settings.insert("model".to_string(), Value::Object(model_obj));
        }
        _ => {
            settings.insert("model".to_string(), json!(target.model));
        }
    }
    let env_text = match std::fs::read_to_string(&env_path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e).with_context(|| format!("reading {}", env_path.display())),
    };
    let mut env = env_text.clone().unwrap_or_default();
    // Official Gemini with no key = Google login: drop the base URL too.
    let official_gemini = target.preset.id == "gemini"
        && key.is_empty()
        && normalize_url(&target.endpoint) == normalize_url(target.preset.gemini_url);
    env = env_set(
        &env,
        "GOOGLE_GEMINI_BASE_URL",
        if official_gemini {
            None
        } else {
            Some(target.endpoint.as_str())
        },
    );
    env = env_set(
        &env,
        "GEMINI_API_KEY",
        if key.is_empty() { None } else { Some(key) },
    );
    // A stale GOOGLE_API_KEY alias could shadow the new key; update it in
    // place when present, never add it when absent.
    if env_text
        .as_deref()
        .map(|t| parse_env_file(t).contains_key("GOOGLE_API_KEY"))
        .unwrap_or(false)
    {
        env = env_set(
            &env,
            "GOOGLE_API_KEY",
            if key.is_empty() { None } else { Some(key) },
        );
    }
    let mut writes = vec![(settings_path, Some(pretty_json(&settings)?))];
    // Only create .env when there is something to put in it (or it exists).
    if env_text.is_some() || !env.trim().is_empty() {
        writes.push((env_path, Some(env.into_bytes())));
    }
    Ok(writes)
}

fn build_opencode_write(
    root: &Path,
    target: &Target,
    key: &str,
) -> Result<Vec<(PathBuf, Option<Vec<u8>>)>> {
    let rel = tool_rel_paths("opencode", root).remove(0);
    let path = root.join(&rel);
    let mut config = read_json_object(&path)?.unwrap_or_default();
    let mut providers = match config.get("provider") {
        None => Map::new(),
        Some(Value::Object(p)) => p.clone(),
        Some(_) => bail!(
            "{} has a non-object \"provider\"; crewdiary will not overwrite it",
            path.display()
        ),
    };
    let mut section = match providers.get(target.preset.id) {
        None => Map::new(),
        Some(Value::Object(s)) => s.clone(),
        Some(_) => bail!(
            "{} has a non-object provider.{}; crewdiary will not overwrite it",
            path.display(),
            target.preset.id
        ),
    };
    section.insert("npm".to_string(), json!("@ai-sdk/openai-compatible"));
    section.insert("name".to_string(), json!(target.preset.name));
    let mut options = match section.get("options") {
        None => Map::new(),
        Some(Value::Object(o)) => o.clone(),
        Some(_) => bail!(
            "{} has non-object provider options; crewdiary will not overwrite it",
            path.display()
        ),
    };
    options.insert("baseURL".to_string(), json!(target.endpoint));
    if key.is_empty() {
        options.remove("apiKey");
    } else {
        options.insert("apiKey".to_string(), json!(key));
    }
    section.insert("options".to_string(), Value::Object(options));
    let mut models = match section.get("models") {
        None => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => bail!(
            "{} has non-object provider models; crewdiary will not overwrite it",
            path.display()
        ),
    };
    let mut model_entry = match models.get(&target.model) {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    model_entry.insert("name".to_string(), json!(target.model));
    models.insert(target.model.clone(), Value::Object(model_entry));
    section.insert("models".to_string(), Value::Object(models));
    providers.insert(target.preset.id.to_string(), Value::Object(section));
    config.insert("provider".to_string(), Value::Object(providers));
    config.insert(
        "model".to_string(),
        json!(format!("{}/{}", target.preset.id, target.model)),
    );
    Ok(vec![(path, Some(pretty_json(&config)?))])
}

fn build_writes(
    tool: &str,
    root: &Path,
    target: &Target,
    key: &str,
) -> Result<Vec<(PathBuf, Option<Vec<u8>>)>> {
    match tool {
        "claude-code" => build_claude_write(root, target, key),
        "codex" => build_codex_write(root, target, key),
        "gemini" => build_gemini_writes(root, target, key),
        "opencode" => build_opencode_write(root, target, key),
        other => bail!("unknown tool '{other}'"),
    }
}

// ---------------------------------------------------------------- public API

/// Full provider state for the GUI:
/// `{tools:[{id,name,mark,config_label,detected,restart_note,current,saved,quota}],
///   presets:[...], truth:{tools_detected,providers_saved,last_switch}}`.
/// A tool whose config does not parse reports `current: null` plus an
/// `error` string instead of failing the whole state.
pub fn state_json(conn: &Connection) -> Result<Value> {
    let root = tool_root();
    let state = load_state(conn);
    let precedents = precedent_map(conn);
    let mut tools = Vec::new();
    let mut tools_detected = 0i64;
    let mut providers_saved = 0i64;
    for tool in TOOLS {
        let detected = tool_detected(tool.id, &root);
        if detected {
            tools_detected += 1;
        }
        let saved = saved_list(&state, tool.id);
        providers_saved += saved.len() as i64;
        let (current, error) = match read_current(tool.id, &root, &saved) {
            Ok(Some(current)) => (current.to_json(), Value::Null),
            Ok(None) => (Value::Null, Value::Null),
            Err(e) => (Value::Null, json!(e.to_string())),
        };
        let saved_json: Vec<Value> = saved
            .iter()
            .map(|entry| {
                let preset = entry.get("preset").and_then(|p| p.as_str()).unwrap_or("");
                json!({
                    "preset": preset,
                    "name": entry.get("name").cloned().unwrap_or(json!("")),
                    "model": entry.get("model").cloned().unwrap_or(json!("")),
                    "endpoint": entry.get("endpoint").cloned().unwrap_or(json!("")),
                    "masked": entry.get("masked").cloned().unwrap_or(json!("")),
                    "active": entry.get("active").and_then(|a| a.as_bool()).unwrap_or(false),
                    "precedent": precedents
                        .get(&(tool.id.to_string(), preset.to_string()))
                        .copied()
                        .unwrap_or(0),
                })
            })
            .collect();
        tools.push(json!({
            "id": tool.id,
            "name": tool.name,
            "mark": tool.mark,
            "config_label": tool.config_label,
            "detected": detected,
            "restart_note": tool.restart_note,
            "current": current,
            "error": error,
            "saved": saved_json,
            "quota": "unknown",
        }));
    }
    let last_switch = state
        .get("last_switch")
        .filter(|v| !v.is_null())
        .cloned()
        .or_else(|| last_switch_from_events(conn))
        .unwrap_or(Value::Null);
    Ok(json!({
        "tools": tools,
        "presets": presets_json(),
        "truth": {
            "tools_detected": tools_detected,
            "providers_saved": providers_saved,
            "last_switch": last_switch,
        },
    }))
}

/// Read-only first-launch import: each detected tool's current config is
/// saved as provider `default` (masked key only). Config files are never
/// modified, and an existing `default` is never overwritten, so re-running
/// import after a switch cannot lose the original setup.
pub fn import_existing(conn: &Connection, actor: &str) -> Result<Value> {
    let actor = clean_actor(actor);
    let root = tool_root();
    let mut state = load_state_strict(conn)?;
    let mut imported = Vec::new();
    let mut skipped = Vec::new();
    for tool in TOOLS {
        if !tool_detected(tool.id, &root) {
            skipped.push(json!({"tool": tool.id, "reason": "not detected"}));
            continue;
        }
        let saved = saved_list(&state, tool.id);
        if saved
            .iter()
            .any(|e| e.get("preset").and_then(|p| p.as_str()) == Some("default"))
        {
            skipped.push(json!({"tool": tool.id, "reason": "already imported"}));
            continue;
        }
        match read_current(tool.id, &root, &saved) {
            Ok(Some(current)) => {
                let first_saved = saved.is_empty();
                let entry = json!({
                    "preset": "default",
                    "name": "Default (imported)",
                    "model": current.model,
                    "endpoint": current.endpoint,
                    "masked": current.masked,
                    "active": first_saved,
                });
                let tool_state = tool_state_mut(&mut state, tool.id);
                let saved_arr = tool_state
                    .entry("saved".to_string())
                    .or_insert_with(|| json!([]));
                if !saved_arr.is_array() {
                    *saved_arr = json!([]);
                }
                saved_arr
                    .as_array_mut()
                    .expect("saved is an array")
                    .push(entry);
                if first_saved {
                    tool_state.insert("active".to_string(), json!("default"));
                }
                imported.push(json!({
                    "tool": tool.id,
                    "provider": current.provider,
                    "model": current.model,
                    "endpoint": current.endpoint,
                    "masked": current.masked,
                }));
            }
            Ok(None) => {
                skipped.push(json!({"tool": tool.id, "reason": "not detected"}));
            }
            Err(e) => {
                skipped.push(json!({"tool": tool.id, "reason": e.to_string()}));
            }
        }
    }
    if !imported.is_empty() {
        let payload = json!({
            "actor": actor,
            "count": imported.len(),
            "imported": imported,
        });
        with_tx(conn, || {
            save_state(conn, &state)?;
            crate::db::log_event(conn, "provider.imported", None, None, payload.clone())
        })?;
    }
    Ok(json!({
        "imported": imported,
        "skipped": skipped,
        "count": imported.len(),
        "state": state_json(conn).unwrap_or(Value::Null),
    }))
}

fn diff_line(kind: &str, text: String) -> Value {
    json!({"kind": kind, "text": text})
}

fn diff_compare(diff: &mut Vec<Value>, label: &str, old: &str, new: &str) {
    let display = |v: &str| {
        if v.is_empty() {
            "(not set)".to_string()
        } else {
            v.to_string()
        }
    };
    if old == new {
        diff.push(diff_line("same", format!("{label}: {}", display(new))));
    } else {
        diff.push(diff_line("del", format!("{label}: {}", display(old))));
        diff.push(diff_line("add", format!("{label}: {}", display(new))));
    }
}

/// Preview a switch without touching anything. The diff shows key fields
/// only, keys masked; `key_required` tells the UI whether to ask for a key.
pub fn preview_switch(
    conn: &Connection,
    tool: &str,
    preset: &str,
    model: Option<&str>,
    endpoint: Option<&str>,
) -> Result<Value> {
    let tool = validate_tool(tool)?;
    let preset = validate_preset(preset)?;
    let target = resolve_target(tool, preset, model, endpoint)?;
    let root = tool_root();
    let state = load_state(conn);
    let saved = saved_list(&state, tool.id);
    // A config that does not parse fails the preview honestly, exactly as
    // the real switch would — better than previewing a lie.
    let current = read_current(tool.id, &root, &saved)?;
    let key_required = !empty_key_allowed(&target);
    let mut diff = Vec::new();
    match &current {
        Some(current) => {
            diff_compare(&mut diff, "provider", &current.provider, preset.name);
            diff_compare(&mut diff, "model", &current.model, &target.model);
            diff_compare(&mut diff, "endpoint", &current.endpoint, &target.endpoint);
            if key_required {
                if !current.masked.is_empty() {
                    diff.push(diff_line("del", format!("key: {}", current.masked)));
                }
                diff.push(diff_line(
                    "add",
                    "key: •••• (paste on confirm — never saved in the diary)".to_string(),
                ));
            } else if !current.masked.is_empty() {
                diff.push(diff_line("del", format!("key: {}", current.masked)));
                diff.push(diff_line(
                    "add",
                    "key: cleared (official/local — no key stored)".to_string(),
                ));
            } else {
                diff.push(diff_line("same", "key: none stored".to_string()));
            }
        }
        None => {
            diff.push(diff_line(
                "add",
                format!(
                    "new config for {} ({} will be created; backup records it did not exist)",
                    tool.name, tool.config_label
                ),
            ));
            diff.push(diff_line("add", format!("provider: {}", preset.name)));
            diff.push(diff_line("add", format!("model: {}", target.model)));
            diff.push(diff_line("add", format!("endpoint: {}", target.endpoint)));
            diff.push(diff_line(
                "add",
                if key_required {
                    "key: •••• (paste on confirm — never saved in the diary)".to_string()
                } else {
                    "key: none stored (official/local)".to_string()
                },
            ));
        }
    }
    diff.push(diff_line("same", tool.preserved_note.to_string()));
    Ok(json!({
        "tool": tool.id,
        "tool_name": tool.name,
        "preset": preset.id,
        "name": preset.name,
        "model": target.model,
        "endpoint": target.endpoint,
        "diff": diff,
        "precedent": precedent_count(conn, tool.id, preset.id),
        "quota": "unknown",
        "key_required": key_required,
        "note": preset.note,
        "restart_note": tool.restart_note,
        "current": current.as_ref().map(|c| c.to_json()).unwrap_or(Value::Null),
    }))
}

/// Execute a boss-approved switch: backup the current config set, rewrite
/// key fields only (atomic), remember the provider (masked), and leave a
/// `provider.switched` diary receipt. An empty key is accepted only for
/// local providers, a custom local endpoint, or official presets (where
/// key fields are cleared so the subscription login takes over).
pub fn execute_switch(
    conn: &Connection,
    tool: &str,
    preset: &str,
    model: Option<&str>,
    endpoint: Option<&str>,
    key: &str,
    actor: &str,
) -> Result<Value> {
    let tool = validate_tool(tool)?;
    let preset = validate_preset(preset)?;
    let target = resolve_target(tool, preset, model, endpoint)?;
    validate_key(key)?;
    if key.is_empty() && !empty_key_allowed(&target) {
        bail!(
            "{} needs an API key — paste one to switch {} (empty key is only for local providers or official subscription presets)",
            preset.name,
            tool.name
        );
    }
    let actor = clean_actor(actor);
    let root = tool_root();
    let mut state = load_state_strict(conn)?;
    let saved = saved_list(&state, tool.id);
    let previous = read_current(tool.id, &root, &saved)?;
    // Build (and thereby parse-validate) the new config before backing up
    // or writing anything: an unparseable config is never overwritten.
    let writes = build_writes(tool.id, &root, &target, key)?;
    let backup_dir = make_backup(tool.id, &root)?;
    if let Err(e) = apply_writes(&writes) {
        bail!(
            "switch failed ({e}); your previous config was restored best-effort and a backup is at {}",
            backup_dir.display()
        );
    }
    let masked = if key.is_empty() {
        String::new()
    } else {
        mask_key(key)
    };
    let precedent_before = precedent_count(conn, tool.id, preset.id);
    let switched_at = crate::db::ts(crate::db::now_local());
    let last_switch = json!({
        "tool": tool.id,
        "preset": preset.id,
        "name": preset.name,
        "model": target.model,
        "endpoint": target.endpoint,
        "masked": masked,
        "actor": actor,
        "ts": switched_at,
    });
    {
        let tool_state = tool_state_mut(&mut state, tool.id);
        let saved_arr = tool_state
            .entry("saved".to_string())
            .or_insert_with(|| json!([]));
        if !saved_arr.is_array() {
            *saved_arr = json!([]);
        }
        let saved_arr = saved_arr.as_array_mut().expect("saved is an array");
        for entry in saved_arr.iter_mut() {
            if let Some(obj) = entry.as_object_mut() {
                obj.insert("active".to_string(), json!(false));
            }
        }
        let entry = json!({
            "preset": preset.id,
            "name": preset.name,
            "model": target.model,
            "endpoint": target.endpoint,
            "masked": masked,
            "active": true,
        });
        match saved_arr
            .iter_mut()
            .find(|e| e.get("preset").and_then(|p| p.as_str()) == Some(preset.id))
        {
            Some(existing) => *existing = entry,
            None => saved_arr.push(entry),
        }
        tool_state.insert("active".to_string(), json!(preset.id));
        let backups = tool_state
            .entry("backups".to_string())
            .or_insert_with(|| json!([]));
        if !backups.is_array() {
            *backups = json!([]);
        }
        backups
            .as_array_mut()
            .expect("backups is an array")
            .push(json!(backup_dir.to_string_lossy()));
        tool_state.insert(
            "last_backup".to_string(),
            json!(backup_dir.to_string_lossy()),
        );
    }
    state
        .as_object_mut()
        .expect("state is an object")
        .insert("last_switch".to_string(), last_switch.clone());
    let payload = json!({
        "tool": tool.id,
        "preset": preset.id,
        "name": preset.name,
        "model": target.model,
        "endpoint": target.endpoint,
        "masked": masked,
        "actor": actor,
        "from_provider": previous.as_ref().map(|c| c.provider.clone()),
        "from_model": previous.as_ref().map(|c| c.model.clone()),
        "backup": backup_dir.to_string_lossy(),
        "precedent_before": precedent_before,
    });
    with_tx(conn, || {
        save_state(conn, &state)?;
        crate::db::log_event(conn, "provider.switched", None, None, payload.clone())
    })
    .map_err(|e| {
        anyhow::anyhow!(
            "config was switched but recording the diary receipt failed ({e}); backup at {}",
            backup_dir.display()
        )
    })?;
    let current = read_current(tool.id, &root, &saved_list(&state, tool.id))
        .ok()
        .flatten();
    Ok(json!({
        "tool": tool.id,
        "tool_name": tool.name,
        "preset": preset.id,
        "name": preset.name,
        "model": target.model,
        "endpoint": target.endpoint,
        "masked": masked,
        "backup": backup_dir.to_string_lossy(),
        "precedent": precedent_before + 1,
        "precedent_before": precedent_before,
        "quota": "unknown",
        "restart_note": tool.restart_note,
        "current": current.as_ref().map(|c| c.to_json()).unwrap_or(Value::Null),
        "state": state_json(conn).unwrap_or(Value::Null),
    }))
}

/// Undo the latest switch for a tool by restoring its most recent backup
/// (including removing a config file the switch created). Journalled as
/// `provider.undone`.
pub fn undo(conn: &Connection, tool: &str, actor: &str) -> Result<Value> {
    let tool = validate_tool(tool)?;
    let actor = clean_actor(actor);
    let root = tool_root();
    let mut state = load_state_strict(conn)?;
    let backups: Vec<String> = tool_state(&state, tool.id)
        .and_then(|t| t.get("backups"))
        .and_then(|b| b.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let backup_path = backups
        .last()
        .cloned()
        .or_else(|| {
            tool_state(&state, tool.id)
                .and_then(|t| t.get("last_backup"))
                .and_then(|b| b.as_str())
                .map(str::to_string)
        })
        .ok_or_else(|| {
            anyhow::anyhow!(
                "no backup to undo for {} — switch once first, then undo restores the previous config",
                tool.name
            )
        })?;
    let backup_dir = PathBuf::from(&backup_path);
    // The backup must live where make_backup put it; a tampered state must
    // not turn undo into an arbitrary file restore.
    let expected_base = crate::db::home_dir().join("provider-backups").join(tool.id);
    if !backup_dir.starts_with(&expected_base) {
        bail!("recorded backup path for {} is outside the provider-backups folder; refusing to restore", tool.name);
    }
    let manifest_text = std::fs::read_to_string(backup_dir.join("manifest.json"))
        .with_context(|| format!("reading backup manifest in {}", backup_dir.display()))?;
    let manifest: Value = serde_json::from_str(&manifest_text)
        .with_context(|| format!("backup manifest in {} is unreadable", backup_dir.display()))?;
    let allowed = tool_allowed_rel_paths(tool.id);
    let mut writes: Vec<(PathBuf, Option<Vec<u8>>)> = Vec::new();
    for file in manifest
        .get("files")
        .and_then(|f| f.as_array())
        .cloned()
        .unwrap_or_default()
    {
        let rel = file
            .get("path")
            .and_then(|p| p.as_str())
            .ok_or_else(|| anyhow::anyhow!("backup manifest entry has no path"))?;
        let rel_path = PathBuf::from(rel);
        if !allowed.contains(&rel_path) {
            bail!("backup manifest names an unexpected file '{rel}'; refusing to restore");
        }
        let existed = file
            .get("existed")
            .and_then(|e| e.as_bool())
            .unwrap_or(false);
        if existed {
            let bytes = std::fs::read(backup_dir.join(&rel_path))
                .with_context(|| format!("reading backed-up {}", rel_path.display()))?;
            writes.push((root.join(&rel_path), Some(bytes)));
        } else {
            writes.push((root.join(&rel_path), None));
        }
    }
    if writes.is_empty() {
        bail!("backup for {} is empty; nothing to restore", tool.name);
    }
    apply_writes(&writes).map_err(|e| {
        anyhow::anyhow!(
            "undo failed ({e}); the backup is still at {}",
            backup_dir.display()
        )
    })?;
    // Re-derive the active provider from the restored config.
    let saved = saved_list(&state, tool.id);
    let current = read_current(tool.id, &root, &saved).ok().flatten();
    {
        let tool_state = tool_state_mut(&mut state, tool.id);
        let mut remaining = backups.clone();
        if remaining.last().map(|b| b == &backup_path).unwrap_or(false) {
            remaining.pop();
        }
        let new_last = remaining.last().cloned();
        tool_state.insert(
            "backups".to_string(),
            Value::Array(remaining.into_iter().map(|b| json!(b)).collect()),
        );
        tool_state.insert(
            "last_backup".to_string(),
            new_last.map(|b| json!(b)).unwrap_or(Value::Null),
        );
        let active_preset = current.as_ref().and_then(|c| {
            saved
                .iter()
                .find(|e| {
                    e.get("endpoint").and_then(|v| v.as_str()) == Some(c.endpoint.as_str())
                        && e.get("model").and_then(|v| v.as_str()) == Some(c.model.as_str())
                })
                .and_then(|e| e.get("preset").and_then(|p| p.as_str()).map(str::to_string))
                .or_else(|| c.provider_id.clone())
        });
        if let Some(saved_arr) = tool_state.get_mut("saved").and_then(|s| s.as_array_mut()) {
            for entry in saved_arr.iter_mut() {
                let is_active =
                    entry.get("preset").and_then(|p| p.as_str()) == active_preset.as_deref();
                if let Some(obj) = entry.as_object_mut() {
                    obj.insert("active".to_string(), json!(is_active));
                }
            }
        }
        tool_state.insert(
            "active".to_string(),
            active_preset.map(|p| json!(p)).unwrap_or(Value::Null),
        );
    }
    let payload = json!({
        "tool": tool.id,
        "actor": actor,
        "backup": backup_path,
        "restored_provider": current.as_ref().map(|c| c.provider.clone()),
        "restored_model": current.as_ref().map(|c| c.model.clone()),
        "masked": current.as_ref().map(|c| c.masked.clone()).unwrap_or_default(),
    });
    with_tx(conn, || {
        save_state(conn, &state)?;
        crate::db::log_event(conn, "provider.undone", None, None, payload.clone())
    })?;
    Ok(json!({
        "tool": tool.id,
        "tool_name": tool.name,
        "restored": true,
        "backup": backup_path,
        "current": current.as_ref().map(|c| c.to_json()).unwrap_or(Value::Null),
        "restart_note": tool.restart_note,
        "state": state_json(conn).unwrap_or(Value::Null),
    }))
}

/// An agent asks the boss to switch a tool's provider. This only inserts a
/// pending decision (plus a `provider.requested` ledger event) — it never
/// touches config and never carries a key; the boss supplies the key when
/// approving. Returns the decision id.
pub fn request_switch(
    conn: &Connection,
    agent: &str,
    tool: &str,
    preset: &str,
    model: Option<&str>,
    endpoint: Option<&str>,
    reason: &str,
) -> Result<i64> {
    let agent = crate::db::clean_line(agent);
    let agent: String = agent.chars().take(64).collect();
    if agent.is_empty() {
        bail!("agent name is empty");
    }
    let tool = validate_tool(tool)?;
    let preset = validate_preset(preset)?;
    let target = resolve_target(tool, preset, model, endpoint)?;
    let reason: String = crate::db::clean_line(reason).chars().take(500).collect();
    let context = json!({
        "provider_switch": {
            "tool": tool.id,
            "preset": preset.id,
            "model": target.model,
            "endpoint": target.endpoint,
            "reason": reason,
        }
    })
    .to_string();
    let title = format!(
        "Provider switch: {agent} asks to switch {} to {} ({})",
        tool.name, preset.name, target.model
    );
    let precedent = precedent_count(conn, tool.id, preset.id);
    let decision_id = with_tx(conn, || {
        // Unknown agents get a row (autonomy 'ask') so the request can land
        // in Decide; creating the row grants no approval power.
        conn.execute(
            "INSERT OR IGNORE INTO agents(name, autonomy, created_at) VALUES (?1, 'ask', ?2)",
            params![agent, crate::db::ts(crate::db::now_local())],
        )?;
        let agent_id = crate::db::agent_id(conn, &agent)?;
        conn.execute(
            "INSERT INTO decisions(agent_id, title, context, options_json, urgency, created_at)
             VALUES (?1, ?2, ?3, '[]', 'normal', ?4)",
            params![
                agent_id,
                title,
                context,
                crate::db::ts(crate::db::now_local())
            ],
        )?;
        let decision_id = conn.last_insert_rowid();
        crate::db::log_event(
            conn,
            "provider.requested",
            Some(agent_id),
            None,
            json!({
                "decision_id": decision_id,
                "agent": agent,
                "tool": tool.id,
                "preset": preset.id,
                "name": preset.name,
                "model": target.model,
                "endpoint": target.endpoint,
                "reason": reason,
                "precedent": precedent,
            }),
        )?;
        Ok(decision_id)
    })?;
    Ok(decision_id)
}

/// Parse a decision context created by [`request_switch`], returning the
/// inner `provider_switch` object (`{tool,preset,model,endpoint,reason}`).
pub fn parse_request(context: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(context).ok()?;
    let inner = value.get("provider_switch")?;
    let obj = inner.as_object()?;
    let tool = obj.get("tool")?.as_str()?;
    let preset = obj.get("preset")?.as_str()?;
    if tool.is_empty() || preset.is_empty() {
        return None;
    }
    Some(inner.clone())
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Env vars are process-global; serialise provider tests.
    static ENV_LOCK: Mutex<()> = Mutex::new(());
    static DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestHome {
        _guard: std::sync::MutexGuard<'static, ()>,
        base: PathBuf,
        tool_home: PathBuf,
        crew_home: PathBuf,
        saved_env: Vec<(&'static str, Option<String>)>,
    }

    impl TestHome {
        fn new() -> (Self, Connection) {
            let guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let n = DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let base = std::env::temp_dir().join(format!(
                "crewdiary-provider-test-{}-{n}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&base);
            let tool_home = base.join("tool-home");
            let crew_home = base.join("crew-home");
            std::fs::create_dir_all(&tool_home).unwrap();
            std::fs::create_dir_all(&crew_home).unwrap();
            let saved_env = ["CREWDIARY_TOOL_HOME", "CREWDIARY_HOME"]
                .iter()
                .map(|var| (*var, std::env::var(var).ok()))
                .collect();
            std::env::set_var("CREWDIARY_TOOL_HOME", &tool_home);
            std::env::set_var("CREWDIARY_HOME", &crew_home);
            let conn = crate::db::open_db().unwrap();
            (
                Self {
                    _guard: guard,
                    base,
                    tool_home,
                    crew_home,
                    saved_env,
                },
                conn,
            )
        }

        fn write_tool_file(&self, rel: &str, content: &str) {
            let path = self.tool_home.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }

        fn read_tool_file(&self, rel: &str) -> String {
            std::fs::read_to_string(self.tool_home.join(rel)).unwrap()
        }
    }

    impl Drop for TestHome {
        fn drop(&mut self) {
            for (var, value) in &self.saved_env {
                match value {
                    Some(v) => std::env::set_var(var, v),
                    None => std::env::remove_var(var),
                }
            }
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }

    fn ledger_and_settings_text(conn: &Connection) -> String {
        let mut text = String::new();
        let mut stmt = conn
            .prepare("SELECT kind || ' ' || payload_json FROM events")
            .unwrap();
        for row in stmt.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            text.push_str(&row.unwrap());
            text.push('\n');
        }
        let mut stmt = conn
            .prepare("SELECT key || ' ' || value FROM settings")
            .unwrap();
        for row in stmt.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            text.push_str(&row.unwrap());
            text.push('\n');
        }
        let mut stmt = conn
            .prepare("SELECT title || ' ' || context FROM decisions")
            .unwrap();
        for row in stmt.query_map([], |r| r.get::<_, String>(0)).unwrap() {
            text.push_str(&row.unwrap());
            text.push('\n');
        }
        text
    }

    const SECRET: &str = "sk-test-SECRETKEY-9876wxyz";

    #[test]
    fn presets_and_state_shape() {
        let (_home, conn) = TestHome::new();
        let presets = presets_json();
        let arr = presets.as_array().unwrap();
        assert_eq!(arr.len(), 21);
        for id in [
            "anthropic",
            "openai",
            "kimi",
            "deepseek",
            "glm",
            "minimax",
            "openrouter",
            "bedrock",
            "nvidia-nim",
            "siliconflow",
            "groq",
            "together",
            "fireworks",
            "mistral",
            "xai",
            "gemini",
            "qwen",
            "stepfun",
            "ollama",
            "lm-studio",
            "custom",
        ] {
            let preset = arr
                .iter()
                .find(|p| p["id"] == id)
                .unwrap_or_else(|| panic!("missing preset {id}"));
            for field in ["name", "anthropic_url", "openai_url", "model", "note"] {
                assert!(preset.get(field).is_some(), "{id} missing {field}");
            }
        }
        let bedrock = arr.iter().find(|p| p["id"] == "bedrock").unwrap();
        assert!(bedrock["note"]
            .as_str()
            .unwrap()
            .contains("AWS credentials"));

        let state = state_json(&conn).unwrap();
        assert_eq!(state["tools"].as_array().unwrap().len(), 4);
        assert_eq!(state["truth"]["tools_detected"], 0);
        assert_eq!(state["truth"]["providers_saved"], 0);
        assert!(state["truth"]["last_switch"].is_null());
        for tool in state["tools"].as_array().unwrap() {
            assert_eq!(tool["quota"], "unknown");
            assert_eq!(tool["detected"], false);
            assert!(tool["current"].is_null());
            assert!(tool["saved"].as_array().unwrap().is_empty());
        }
    }

    #[test]
    fn claude_switch_preserves_hooks_and_mcp_and_hides_key() {
        let (home, conn) = TestHome::new();
        home.write_tool_file(
            ".claude/settings.json",
            r#"{
  "model": "claude-old",
  "env": {"ANTHROPIC_API_KEY": "sk-old-key-1111", "MY_FLAG": "keep-me"},
  "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "echo hi"}]}]},
  "mcpServers": {"crewdiary": {"command": "crewdiary", "args": ["mcp"]}},
  "permissions": {"allow": ["Read"]}
}"#,
        );

        let preview = preview_switch(&conn, "claude-code", "kimi", None, None).unwrap();
        assert_eq!(preview["quota"], "unknown");
        assert_eq!(preview["key_required"], true);
        let preview_text = preview.to_string();
        assert!(!preview_text.contains(SECRET));
        assert!(
            !preview_text.contains("sk-old-key-1111"),
            "preview must mask current key"
        );
        assert!(preview_text.contains("••••1111"));

        let result =
            execute_switch(&conn, "claude-code", "kimi", None, None, SECRET, "boss").unwrap();
        assert_eq!(result["masked"], "••••wxyz");
        assert_eq!(result["precedent"], 1);

        let settings: Value =
            serde_json::from_str(&home.read_tool_file(".claude/settings.json")).unwrap();
        assert_eq!(settings["model"], "moonshot-v1-128k");
        assert_eq!(
            settings["env"]["ANTHROPIC_BASE_URL"],
            "https://api.moonshot.ai/anthropic"
        );
        assert_eq!(settings["env"]["ANTHROPIC_AUTH_TOKEN"], SECRET);
        assert!(
            settings["env"].get("ANTHROPIC_API_KEY").is_none(),
            "stale API key removed"
        );
        assert_eq!(settings["env"]["MY_FLAG"], "keep-me");
        assert_eq!(
            settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
            "echo hi"
        );
        assert_eq!(settings["mcpServers"]["crewdiary"]["command"], "crewdiary");
        assert_eq!(settings["permissions"]["allow"][0], "Read");

        // Key lives only in the tool config + its backup, never diary-side.
        let diary = ledger_and_settings_text(&conn);
        assert!(!diary.contains(SECRET), "key leaked into ledger/settings");
        assert!(diary.contains("provider.switched"));
        assert!(diary.contains("••••wxyz"));

        // Backup of the pre-switch config exists, private on Unix.
        let backup = result["backup"].as_str().unwrap();
        let backed_up =
            std::fs::read_to_string(Path::new(backup).join(".claude/settings.json")).unwrap();
        assert!(backed_up.contains("claude-old"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir_mode = std::fs::metadata(backup).unwrap().permissions().mode() & 0o777;
            assert_eq!(dir_mode, 0o700);
            let file_mode = std::fs::metadata(Path::new(backup).join(".claude/settings.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(file_mode, 0o600);
            let config_mode = std::fs::metadata(home.tool_home.join(".claude/settings.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(config_mode, 0o600);
        }

        let state = state_json(&conn).unwrap();
        let claude = &state["tools"][0];
        assert_eq!(claude["detected"], true);
        assert_eq!(claude["current"]["provider"], "Kimi (Moonshot)");
        assert_eq!(claude["current"]["masked"], "••••wxyz");
        assert_eq!(claude["saved"][0]["preset"], "kimi");
        assert_eq!(claude["saved"][0]["active"], true);
        assert_eq!(claude["saved"][0]["precedent"], 1);
        assert_eq!(state["truth"]["last_switch"]["preset"], "kimi");
        assert_eq!(state["truth"]["providers_saved"], 1);
    }

    #[test]
    fn codex_switch_preserves_comments_and_sections() {
        let (home, conn) = TestHome::new();
        home.write_tool_file(
            ".codex/config.toml",
            "# my codex config — do not lose this\nmodel = \"gpt-old\" # favourite\nmodel_provider = \"openai\"\n\n[features]\nweb_search = true # keep\n\n[mcp_servers.crewdiary]\ncommand = \"crewdiary\"\n",
        );
        let result =
            execute_switch(&conn, "codex", "deepseek", None, None, SECRET, "boss").unwrap();
        assert_eq!(result["masked"], "••••wxyz");
        let config = home.read_tool_file(".codex/config.toml");
        assert!(config.contains("# my codex config — do not lose this"));
        assert!(config.contains("web_search = true # keep"));
        assert!(config.contains("[mcp_servers.crewdiary]"));
        assert!(
            config.contains("model = \"deepseek-chat\" # favourite"),
            "trailing comment preserved:\n{config}"
        );
        assert!(config.contains("model_provider = \"crewdiary-deepseek\""));
        assert!(config.contains("[model_providers.crewdiary-deepseek]"));
        assert!(config.contains("base_url = \"https://api.deepseek.com/v1\""));
        assert!(config.contains("wire_api = \"chat\""));
        assert!(config.contains(&format!("experimental_bearer_token = \"{SECRET}\"")));
        assert!(!ledger_and_settings_text(&conn).contains(SECRET));

        // Official OpenAI with empty key: subscription mode, bearer cleared.
        execute_switch(&conn, "codex", "openai", Some("gpt-5"), None, "", "boss").unwrap();
        let config = home.read_tool_file(".codex/config.toml");
        assert!(config.contains("model_provider = \"openai\""));
        assert!(config.contains("model = \"gpt-5\""));
        // The deepseek section remains (harmless), comments intact.
        assert!(config.contains("[model_providers.crewdiary-deepseek]"));
        assert!(config.contains("# my codex config"));
        let state = state_json(&conn).unwrap();
        assert_eq!(state["tools"][1]["current"]["provider"], "OpenAI");
        assert_eq!(state["tools"][1]["current"]["masked"], "");
    }

    #[test]
    fn gemini_switch_preserves_settings_and_env() {
        let (home, conn) = TestHome::new();
        home.write_tool_file(
            ".gemini/settings.json",
            r#"{"model": {"name": "gemini-old", "temperature": 0.7}, "theme": "dark", "mcpServers": {"x": {"command": "y"}}}"#,
        );
        home.write_tool_file(
            ".gemini/.env",
            "# gemini env\nGEMINI_API_KEY=old-gemini-key-2222\nOTHER_FLAG=keep\nGOOGLE_GEMINI_BASE_URL=https://old.example.com\n",
        );
        execute_switch(&conn, "gemini", "gemini", None, None, SECRET, "boss").unwrap();
        let settings: Value =
            serde_json::from_str(&home.read_tool_file(".gemini/settings.json")).unwrap();
        assert_eq!(settings["model"]["name"], "gemini-2.5-pro");
        assert_eq!(
            settings["model"]["temperature"], 0.7,
            "model object shape preserved"
        );
        assert_eq!(settings["theme"], "dark");
        assert_eq!(settings["mcpServers"]["x"]["command"], "y");
        let env = home.read_tool_file(".gemini/.env");
        assert!(env.contains("# gemini env"));
        assert!(env.contains("OTHER_FLAG=keep"));
        assert!(env.contains(&format!("GEMINI_API_KEY={SECRET}")));
        assert!(env.contains("GOOGLE_GEMINI_BASE_URL=https://generativelanguage.googleapis.com"));
        assert!(!env.contains("old-gemini-key-2222"));
        assert!(!ledger_and_settings_text(&conn).contains(SECRET));

        // Empty key on the official preset clears key + base URL (login mode).
        execute_switch(&conn, "gemini", "gemini", None, None, "", "boss").unwrap();
        let env = home.read_tool_file(".gemini/.env");
        assert!(!env.contains("GEMINI_API_KEY="));
        assert!(!env.contains("GOOGLE_GEMINI_BASE_URL="));
        assert!(env.contains("OTHER_FLAG=keep"));
    }

    #[test]
    fn opencode_switch_preserves_other_providers() {
        let (home, conn) = TestHome::new();
        // Alternate historical location is honoured.
        home.write_tool_file(
            ".opencode/opencode.json",
            r#"{"$schema": "https://opencode.ai/config.json", "model": "anthropic/claude-old", "provider": {"anthropic": {"options": {"apiKey": "sk-ant-3333"}}}, "theme": "tokyonight"}"#,
        );
        execute_switch(&conn, "opencode", "groq", None, None, SECRET, "boss").unwrap();
        assert!(
            !home
                .tool_home
                .join(".config/opencode/opencode.json")
                .exists(),
            "must edit the existing alternate config, not create a second one"
        );
        let config: Value =
            serde_json::from_str(&home.read_tool_file(".opencode/opencode.json")).unwrap();
        assert_eq!(config["$schema"], "https://opencode.ai/config.json");
        assert_eq!(config["theme"], "tokyonight");
        assert_eq!(
            config["provider"]["anthropic"]["options"]["apiKey"],
            "sk-ant-3333"
        );
        assert_eq!(config["model"], "groq/llama-3.3-70b-versatile");
        assert_eq!(
            config["provider"]["groq"]["npm"],
            "@ai-sdk/openai-compatible"
        );
        assert_eq!(config["provider"]["groq"]["name"], "Groq");
        assert_eq!(
            config["provider"]["groq"]["options"]["baseURL"],
            "https://api.groq.com/openai/v1"
        );
        assert_eq!(config["provider"]["groq"]["options"]["apiKey"], SECRET);
        assert_eq!(
            config["provider"]["groq"]["models"]["llama-3.3-70b-versatile"]["name"],
            "llama-3.3-70b-versatile"
        );
        assert!(!ledger_and_settings_text(&conn).contains(SECRET));
        let state = state_json(&conn).unwrap();
        assert_eq!(state["tools"][3]["current"]["provider"], "Groq");
        assert_eq!(
            state["tools"][3]["current"]["model"],
            "llama-3.3-70b-versatile"
        );
    }

    #[test]
    fn import_existing_is_read_only_and_idempotent() {
        let (home, conn) = TestHome::new();
        let claude_original = r#"{"model": "claude-mine", "env": {"ANTHROPIC_BASE_URL": "https://relay.example.com", "ANTHROPIC_AUTH_TOKEN": "sk-mine-4444"}}"#;
        home.write_tool_file(".claude/settings.json", claude_original);
        home.write_tool_file(
            ".codex/config.toml",
            "model = \"gpt-mine\"\nmodel_provider = \"openai\"\n",
        );
        let result = import_existing(&conn, "boss").unwrap();
        assert_eq!(result["count"], 2);
        // Config files untouched, byte for byte.
        assert_eq!(
            home.read_tool_file(".claude/settings.json"),
            claude_original
        );
        let state = state_json(&conn).unwrap();
        assert_eq!(state["truth"]["tools_detected"], 2);
        assert_eq!(state["truth"]["providers_saved"], 2);
        let claude_saved = &state["tools"][0]["saved"][0];
        assert_eq!(claude_saved["preset"], "default");
        assert_eq!(claude_saved["name"], "Default (imported)");
        assert_eq!(claude_saved["model"], "claude-mine");
        assert_eq!(claude_saved["endpoint"], "https://relay.example.com");
        assert_eq!(claude_saved["masked"], "••••4444");
        assert_eq!(claude_saved["active"], true);
        assert!(!ledger_and_settings_text(&conn).contains("sk-mine-4444"));
        assert!(ledger_and_settings_text(&conn).contains("provider.imported"));

        // Switch away, then import again: the original default must survive.
        execute_switch(&conn, "claude-code", "kimi", None, None, SECRET, "boss").unwrap();
        let again = import_existing(&conn, "boss").unwrap();
        assert_eq!(again["count"], 0);
        let state = state_json(&conn).unwrap();
        let saved = state["tools"][0]["saved"].as_array().unwrap();
        assert_eq!(saved.len(), 2);
        let default = saved.iter().find(|s| s["preset"] == "default").unwrap();
        assert_eq!(default["model"], "claude-mine");
        assert_eq!(default["active"], false);
    }

    #[test]
    fn undo_restores_previous_config_and_removes_created() {
        let (home, conn) = TestHome::new();
        let original = "{\n  \"model\": \"claude-before\",\n  \"env\": {\"ANTHROPIC_AUTH_TOKEN\": \"sk-before-5555\"}\n}\n";
        home.write_tool_file(".claude/settings.json", original);
        execute_switch(&conn, "claude-code", "deepseek", None, None, SECRET, "boss").unwrap();
        assert_ne!(home.read_tool_file(".claude/settings.json"), original);
        let result = undo(&conn, "claude-code", "boss").unwrap();
        assert_eq!(result["restored"], true);
        assert_eq!(
            home.read_tool_file(".claude/settings.json"),
            original,
            "undo restores the exact previous bytes"
        );
        assert!(ledger_and_settings_text(&conn).contains("provider.undone"));
        // Stack is now empty: a second undo errors honestly.
        assert!(undo(&conn, "claude-code", "boss").is_err());

        // Switch with no prior config creates the file; undo removes it.
        assert!(!home.tool_home.join(".codex/config.toml").exists());
        execute_switch(&conn, "codex", "groq", None, None, SECRET, "boss").unwrap();
        assert!(home.tool_home.join(".codex/config.toml").exists());
        undo(&conn, "codex", "boss").unwrap();
        assert!(!home.tool_home.join(".codex/config.toml").exists());
    }

    #[test]
    fn request_switch_creates_decision_without_key() {
        let (_home, conn) = TestHome::new();
        let decision_id = request_switch(
            &conn,
            "claude-code",
            "claude-code",
            "kimi",
            None,
            None,
            "quota low",
        )
        .unwrap();
        assert!(decision_id > 0);
        let (title, context, status): (String, String, String) = conn
            .query_row(
                "SELECT title, context, status FROM decisions WHERE id=?1",
                params![decision_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(status, "pending");
        assert!(title.contains("Claude Code") && title.contains("Kimi"));
        let parsed = parse_request(&context).expect("context parses as provider switch");
        assert_eq!(parsed["tool"], "claude-code");
        assert_eq!(parsed["preset"], "kimi");
        assert_eq!(parsed["model"], "moonshot-v1-128k");
        assert_eq!(parsed["endpoint"], "https://api.moonshot.ai/anthropic");
        assert_eq!(parsed["reason"], "quota low");
        assert!(parse_request("not json").is_none());
        assert!(parse_request("{}").is_none());
        assert!(parse_request(r#"{"provider_switch":{"tool":""}}"#).is_none());
        let diary = ledger_and_settings_text(&conn);
        assert!(diary.contains("provider.requested"));
        assert!(!diary.to_lowercase().contains("api_key"));
        // The agent row was created with 'ask' autonomy, no approval power.
        let autonomy: String = conn
            .query_row(
                "SELECT autonomy FROM agents WHERE name='claude-code'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(autonomy, "ask");
    }

    #[test]
    fn validation_and_honest_parse_errors() {
        let (home, conn) = TestHome::new();
        // Unknown ids.
        assert!(preview_switch(&conn, "nope", "kimi", None, None).is_err());
        assert!(preview_switch(&conn, "codex", "nope", None, None).is_err());
        assert!(preview_switch(&conn, "codex", "default", None, None).is_err());
        // Endpoint / model / key validation.
        assert!(preview_switch(&conn, "codex", "custom", Some("m"), Some("ftp://x")).is_err());
        assert!(preview_switch(
            &conn,
            "codex",
            "custom",
            Some("m"),
            Some("https://user:pass@x.example.com")
        )
        .is_err());
        assert!(preview_switch(
            &conn,
            "codex",
            "custom",
            Some("  "),
            Some("https://x.example.com")
        )
        .is_err());
        assert!(execute_switch(&conn, "codex", "kimi", None, None, "has space", "boss").is_err());
        // Empty key rejected where a key is required…
        let err = execute_switch(&conn, "codex", "kimi", None, None, "", "boss").unwrap_err();
        assert!(err.to_string().contains("needs an API key"), "{err}");
        // …but allowed for local providers and custom-local endpoints.
        execute_switch(&conn, "codex", "ollama", None, None, "", "boss").unwrap();
        execute_switch(
            &conn,
            "opencode",
            "custom",
            Some("my-model"),
            Some("http://127.0.0.1:9999/v1"),
            "",
            "boss",
        )
        .unwrap();
        // A preset with no Anthropic endpoint cannot silently switch Claude.
        let err = preview_switch(&conn, "claude-code", "groq", None, None).unwrap_err();
        assert!(err.to_string().contains("Anthropic-compatible"), "{err}");
        // …unless the boss supplies a relay endpoint.
        assert!(preview_switch(
            &conn,
            "claude-code",
            "groq",
            None,
            Some("https://relay.example.com/anthropic")
        )
        .is_ok());

        // JSONC comments: honest error, file never overwritten.
        let jsonc = "{\n  // my comment\n  \"model\": \"x\"\n}\n";
        home.write_tool_file(".claude/settings.json", jsonc);
        let err =
            execute_switch(&conn, "claude-code", "kimi", None, None, SECRET, "boss").unwrap_err();
        assert!(err.to_string().contains("will not overwrite"), "{err}");
        assert_eq!(home.read_tool_file(".claude/settings.json"), jsonc);
        // State still renders, with the error surfaced per tool.
        let state = state_json(&conn).unwrap();
        assert!(state["tools"][0]["current"].is_null());
        assert!(state["tools"][0]["error"]
            .as_str()
            .unwrap()
            .contains("not valid JSON"));
    }

    #[test]
    fn endpoint_credentials_never_recorded() {
        let (home, conn) = TestHome::new();
        home.write_tool_file(
            ".claude/settings.json",
            r#"{"model": "m", "env": {"ANTHROPIC_BASE_URL": "https://user:pass12345@relay.example.com/v1?api_key=querysecret99", "ANTHROPIC_AUTH_TOKEN": "sk-mine-4444"}}"#,
        );
        import_existing(&conn, "boss").unwrap();
        let diary = ledger_and_settings_text(&conn);
        assert!(!diary.contains("pass12345"), "endpoint password leaked");
        assert!(
            !diary.contains("querysecret99"),
            "endpoint query key leaked"
        );
        let state = state_json(&conn).unwrap();
        let endpoint = state["tools"][0]["current"]["endpoint"].as_str().unwrap();
        assert!(endpoint.contains("••••@relay.example.com"), "{endpoint}");
        // And a switch target carrying a key in the query is refused.
        assert!(preview_switch(
            &conn,
            "codex",
            "custom",
            Some("m"),
            Some("https://relay.example.com/v1?api_key=abc")
        )
        .is_err());
    }

    #[test]
    fn backup_before_every_switch() {
        let (home, conn) = TestHome::new();
        home.write_tool_file(".claude/settings.json", "{\"model\": \"v0\"}");
        let first =
            execute_switch(&conn, "claude-code", "kimi", None, None, SECRET, "boss").unwrap();
        let second =
            execute_switch(&conn, "claude-code", "deepseek", None, None, SECRET, "boss").unwrap();
        assert_ne!(first["backup"], second["backup"]);
        // First backup holds v0; second holds the kimi config.
        let first_backup = std::fs::read_to_string(
            Path::new(first["backup"].as_str().unwrap()).join(".claude/settings.json"),
        )
        .unwrap();
        assert!(first_backup.contains("v0"));
        let second_backup = std::fs::read_to_string(
            Path::new(second["backup"].as_str().unwrap()).join(".claude/settings.json"),
        )
        .unwrap();
        assert!(second_backup.contains("moonshot"));
        // Undo twice walks back through both switches.
        undo(&conn, "claude-code", "boss").unwrap();
        assert!(home
            .read_tool_file(".claude/settings.json")
            .contains("moonshot"));
        undo(&conn, "claude-code", "boss").unwrap();
        assert!(home.read_tool_file(".claude/settings.json").contains("v0"));
        // Precedent counts each switch once.
        assert_eq!(precedent_count(&conn, "claude-code", "kimi"), 1);
        assert_eq!(precedent_count(&conn, "claude-code", "deepseek"), 1);
        let _ = home.crew_home.clone(); // crew home used via env
    }
}
