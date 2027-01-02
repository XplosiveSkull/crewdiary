//! crewdiary core library — shared by the CLI (agent door) and the
//! Tauri standalone app (boss door, zero terminal).

pub mod answered;
pub mod app;
pub mod assets_embedded;
pub mod brief;
pub mod connect;
pub mod daemon;
pub mod db;
pub mod demo;
pub mod diet;
pub mod dump;
pub mod engine;
pub mod features;
pub mod hands;
pub mod hook;
pub mod html;
pub mod journal;
pub mod ledger;
pub mod mcp;
pub mod mobile;
pub mod notify;
#[allow(dead_code)]
pub mod precedent;
pub mod proof;
pub mod provider;
pub mod scar;
pub mod setup;
pub mod shift;
pub mod statusline;
pub mod team;
pub mod telegram;
pub mod tokens;
pub mod tunnel;
pub mod voice;
pub mod widget;

pub fn colour_enabled() -> bool {
    std::env::var_os("NO_COLOR").is_none() && std::io::IsTerminal::is_terminal(&std::io::stdout())
}

pub fn paint(code: &str, s: &str) -> String {
    if colour_enabled() {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

/// Desktop-shell facade: the only core surface the Tauri app needs.
pub mod desktop {
    use anyhow::Result;

    /// Start the embedded glass-GUI server in-process on an ephemeral
    /// 127.0.0.1 port. Returns the token-guarded URL for the webview.
    /// No terminal, no browser, no visible console.
    pub fn start_embedded() -> Result<String> {
        crate::app::serve_embedded()
    }

    pub fn pending_count() -> usize {
        crate::db::open_db()
            .and_then(|c| crate::brief::pending_decisions(&c))
            .map(|v| v.len())
            .unwrap_or(0)
    }

    pub fn is_frozen() -> bool {
        crate::db::open_db()
            .map(|c| crate::engine::frozen(&c))
            .unwrap_or(false)
    }

    pub fn set_freeze(on: bool) -> Result<()> {
        let conn = crate::db::open_db()?;
        crate::engine::set_freeze(&conn, on, "boss")
    }

    pub fn is_first_run() -> bool {
        crate::db::open_db()
            .map(|c| crate::db::is_empty_home(&c).unwrap_or(false))
            .unwrap_or(false)
    }
}
