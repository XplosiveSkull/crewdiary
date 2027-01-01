//! Shift Change — judgement handoff packet + ack. The cross-tool
//! face of crewdiary handovers: goal, done, tried/failed, decisions,
//! proof, next step, must-not-change. Incomplete packets refuse to
//! build; the receiver reads back goal + next step + must-not-change
//! before touching anything (no ack, no start); stale packets expire
//! fail-closed. Packets are `handover_packet` ledger events.

use anyhow::{bail, Result};
use rusqlite::Connection;
use serde_json::{json, Value};

pub const FIELDS: &[&str] = &[
    "goal",
    "done",
    "tried_failed",
    "decisions",
    "proof",
    "next_step",
    "must_not_change",
];

pub fn make_packet(data: &Value, ttl_hours: i64) -> Result<Value> {
    let missing: Vec<&str> = FIELDS
        .iter()
        .filter(|f| {
            data.get(**f)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .is_empty()
        })
        .copied()
        .collect();
    if !missing.is_empty() {
        bail!("packet incomplete, missing: {}", missing.join(", "));
    }
    let now = chrono::Local::now();
    let expires = now + chrono::Duration::hours(ttl_hours);
    let mut packet = json!({
        "created_at": now.format("%Y-%m-%d %H:%M:%S").to_string(),
        "expires_at": expires.format("%Y-%m-%d %H:%M:%S").to_string(),
        "ledger_event": "handover_packet",
    });
    for f in FIELDS {
        packet[*f] = data[*f].clone();
    }
    Ok(packet)
}

pub fn render_md(packet: &Value) -> String {
    let mut lines = vec![
        "# Shift Change — handoff packet".to_string(),
        format!("Expires: {}", packet["expires_at"].as_str().unwrap_or("")),
        String::new(),
    ];
    for f in FIELDS {
        lines.push(format!("## {}", f.replace('_', " ")));
        lines.push(packet[*f].as_str().unwrap_or_default().to_string());
        lines.push(String::new());
    }
    lines.push(
        "Receiving agent: read back goal, next step and must-not-change \
         before starting. No ack, no start."
            .to_string(),
    );
    lines.join("\n")
}

/// Ack check: packet fresh + readback covers goal/next/must-not-change.
pub fn ack(packet: &Value, readback: &str) -> (bool, String) {
    let expires = packet["expires_at"].as_str().unwrap_or("");
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    if expires < now.as_str() {
        return (
            false,
            "packet expired — ask for a fresh handoff".to_string(),
        );
    }
    let rb = readback.to_lowercase();
    for f in ["goal", "next_step", "must_not_change"] {
        let words: Vec<&str> = packet[f]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .filter(|w| w.len() > 3)
            .collect();
        let hits = words
            .iter()
            .filter(|w| rb.contains(&w.to_lowercase()))
            .count();
        if words.is_empty() || hits < (words.len() / 2).max(1) {
            return (false, format!("readback missing key parts of {f}"));
        }
    }
    (true, "readback matches".to_string())
}

/// Build + record a packet in the ledger; returns the packet.
pub fn record_packet(conn: &Connection, data: &Value, ttl_hours: i64) -> Result<Value> {
    let packet = make_packet(data, ttl_hours)?;
    crate::db::log_event(conn, "handover_packet", None, None, packet.clone())?;
    Ok(packet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Value {
        json!({
            "goal": "ship the login fix",
            "done": "form validation merged",
            "tried_failed": "cookie approach failed on Safari",
            "decisions": "staging only, boss said so",
            "proof": "tests green, receipt recorded",
            "next_step": "wire the reset email flow",
            "must_not_change": "never touch prod database",
        })
    }

    #[test]
    fn complete_packet_builds_incomplete_refused() {
        assert!(make_packet(&full(), 24).is_ok());
        let mut partial = full();
        partial["proof"] = json!("");
        assert!(make_packet(&partial, 24).is_err());
    }

    #[test]
    fn good_readback_acks_bad_readback_blocked() {
        let packet = make_packet(&full(), 24).unwrap();
        let (ok, _) = ack(
            &packet,
            "Goal ship login fix, next wire reset email flow, never touch prod database",
        );
        assert!(ok);
        let (ok, _) = ack(&packet, "sounds good, starting now");
        assert!(!ok);
    }

    #[test]
    fn expired_packet_fails_closed() {
        let packet = make_packet(&full(), -1).unwrap();
        let (ok, reason) = ack(
            &packet,
            "ship login fix, wire reset email flow, never touch prod database",
        );
        assert!(!ok);
        assert!(reason.contains("expired"));
    }
}
