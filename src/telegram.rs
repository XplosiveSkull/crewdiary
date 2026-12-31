//! Telegram verdict adapter (Phase 6). Notify/ask modes adapted from
//! tlive (MIT) patterns, own code. Local-first: no token, no network.
//! The boss creates a bot with @BotFather and sets
//! CREWDIARY_TELEGRAM_TOKEN + CREWDIARY_TELEGRAM_CHAT. Sending uses
//! curl if present (no new deps); --dry-run prints the exact card.

use anyhow::{bail, Result};

pub fn verdict_card(id: i64, title: &str, context: &str, urgency: &str) -> String {
    format!(
        "⏳ crewdiary verdict #{id} [{urgency}]\n{title}\n{context}\n\nApprove or reject from your paired phone or computer:\ncrewdiary decide {id} approve | reject\nSilence blocks, never approves."
    )
}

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
    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let out = std::process::Command::new("curl")
        .args([
            "-sS",
            "-X",
            "POST",
            &url,
            "--data-urlencode",
            &format!("chat_id={chat}"),
            "--data-urlencode",
            &format!("text={card}"),
        ])
        .output()?;
    if !out.status.success() {
        bail!(
            "telegram send failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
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
}
