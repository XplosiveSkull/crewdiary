//! Telegram verdict adapter (Phase 6). Notify/ask modes adapted from
//! tlive (MIT) patterns, own code. Local-first: no token, no network.
//! The boss creates a bot with @BotFather and sets
//! CREWDIARY_TELEGRAM_TOKEN + CREWDIARY_TELEGRAM_CHAT. Sending uses
//! curl if present (no new deps); --dry-run prints the exact card.
//!
//! Audit M3: the bot token travels in a curl config on STDIN
//! (`curl -K -`), never in argv, so it cannot leak via `ps`.

use anyhow::{bail, Result};
use std::io::Write;
use std::process::{Command, Stdio};

pub fn verdict_card(id: i64, title: &str, context: &str, urgency: &str) -> String {
    format!(
        "⏳ crewdiary verdict #{id} [{urgency}]\n{title}\n{context}\n\nApprove or reject from your paired phone or computer:\ncrewdiary decide {id} approve | reject\nSilence blocks, never approves."
    )
}

/// Escape a value for a double-quoted curl config line.
fn config_escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

/// The full curl config, fed on stdin. This is the only place the
/// token appears; argv stays exactly `curl -sS -K -`.
fn curl_config(token: &str, chat: &str, card: &str) -> String {
    format!(
        "url = \"https://api.telegram.org/bot{}/sendMessage\"\nrequest = \"POST\"\ndata-urlencode = \"chat_id={}\"\ndata-urlencode = \"text={}\"\n",
        config_escape(token),
        config_escape(chat),
        config_escape(card)
    )
}

const CURL_ARGS: [&str; 3] = ["-sS", "-K", "-"];

pub fn send_card(id: i64, title: &str, context: &str, urgency: &str, dry_run: bool) -> Result<()> {
    let card = verdict_card(id, title, context, urgency);
    if dry_run {
        println!("{card}");
        println!("(dry-run: nothing sent)");
        return Ok(());
    }
    let token = std::env::var("CREWDIARY_TELEGRAM_TOKEN").map_err(|_| {
        anyhow::anyhow!(
            "set CREWDIARY_TELEGRAM_TOKEN (from @BotFather) and CREWDIARY_TELEGRAM_CHAT, or use --dry-run"
        )
    })?;
    let chat = std::env::var("CREWDIARY_TELEGRAM_CHAT")
        .map_err(|_| anyhow::anyhow!("set CREWDIARY_TELEGRAM_CHAT to your chat id"))?;
    if token.trim().is_empty() || chat.trim().is_empty() {
        bail!("telegram token/chat must not be empty");
    }
    if token.chars().any(char::is_whitespace) || chat.chars().any(char::is_whitespace) {
        bail!("telegram token/chat must not contain whitespace");
    }
    let mut child = Command::new("curl")
        .args(CURL_ARGS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .expect("stdin piped")
        .write_all(curl_config(&token, &chat, &card).as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        // curl errors can echo the URL; never echo the token back.
        let err = String::from_utf8_lossy(&out.stderr).replace(&token, "[redacted]");
        bail!("telegram send failed: {err}");
    }
    println!("✓ verdict card sent to Telegram (decision #{id})");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn card_is_plain_and_fail_closed() {
        let c = super::verdict_card(3, "Pay now?", "Shop checkout", "high");
        assert!(c.contains("#3") && c.contains("Silence blocks"));
    }

    #[test]
    fn token_rides_stdin_config_never_argv() {
        let cfg = super::curl_config("123:SECRET", "42", "line1\n\"quoted\" \\ end");
        assert!(cfg.contains("bot123:SECRET/sendMessage"));
        // Card newlines/quotes/backslashes are escaped, so card text
        // cannot inject extra curl config directives.
        assert!(
            cfg.contains("text=line1\\n\\\"quoted\\\" \\\\ end"),
            "{cfg}"
        );
        assert_eq!(cfg.lines().count(), 4);
        assert!(!super::CURL_ARGS.iter().any(|a| a.contains("SECRET")));
        assert_eq!(super::CURL_ARGS, ["-sS", "-K", "-"]);
    }
}
