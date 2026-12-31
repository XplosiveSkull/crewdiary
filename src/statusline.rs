//! Statusline segment: one line for a terminal status bar
//! (ccstatusline-style segment pattern, MIT; concept only, no code
//! copied). Pure rendering from plain structs — no DB, no I/O, no
//! external crates — so it compiles and tests standalone before the
//! integrator wires a `crewdiary statusline` CLI command.
//!
//! What the boss must see at a glance, in priority order:
//!   1. FREEZE (panic freeze blocks every agent tool call) — first,
//!      and it survives truncation;
//!   2. verdicts waiting on the boss (pending decisions), with
//!      high-urgency count and oldest age when known;
//!   3. trust level of the crew (engine::trust levels).
//!
//! Agent-supplied names are untrusted text: they are sanitised
//! (control characters and newlines stripped, length capped) so a
//! crafted name cannot spoof extra statusline segments or break the
//! one-line contract.

/// Trust levels, mirroring `engine::trust`'s level strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustLevel {
    New,
    Steady,
    Earned,
    Probation,
}

impl TrustLevel {
    /// Parse an `engine::trust` level string. Unknown values are
    /// `None`, never silently upgraded.
    pub fn from_engine_str(s: &str) -> Option<Self> {
        match s {
            "new" => Some(Self::New),
            "steady" => Some(Self::Steady),
            "earned" => Some(Self::Earned),
            "probation" => Some(Self::Probation),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Steady => "steady",
            Self::Earned => "earned",
            Self::Probation => "probation",
        }
    }
}

/// Plain input for one render. The integrator fills this from the DB:
/// pending count / urgency / oldest age from `decisions`
/// (`status='pending'`), `frozen` from `engine::frozen`, trust from
/// `engine::trust(..)["level"]`.
#[derive(Debug, Clone, Default)]
pub struct StatusInput {
    pub pending_verdicts: u32,
    pub high_urgency_pending: u32,
    /// Age of the oldest pending verdict, if known.
    pub oldest_pending_age_mins: Option<u64>,
    pub trust: Option<TrustLevel>,
    pub frozen: bool,
    /// Optional agent/crew name shown last. Untrusted: sanitised.
    pub agent_name: Option<String>,
}

fn sanitise_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| !c.is_control()).take(24).collect();
    cleaned.trim().to_string()
}

fn format_age(mins: u64) -> String {
    if mins < 60 {
        format!("{mins}m")
    } else if mins < 60 * 24 {
        format!("{}h", mins / 60)
    } else {
        format!("{}d", mins / (60 * 24))
    }
}

/// Render the full one-line segment. Never contains a newline.
pub fn render(input: &StatusInput) -> String {
    let mut parts: Vec<String> = Vec::new();
    if input.frozen {
        parts.push("⛔ FREEZE".to_string());
    }
    if input.pending_verdicts == 0 {
        parts.push("✓ no verdicts waiting".to_string());
    } else {
        let noun = if input.pending_verdicts == 1 {
            "verdict"
        } else {
            "verdicts"
        };
        let mut seg = format!("⚖ {} {} waiting", input.pending_verdicts, noun);
        if input.high_urgency_pending > 0 {
            seg.push_str(&format!(" ({} high)", input.high_urgency_pending));
        }
        if let Some(age) = input.oldest_pending_age_mins {
            seg.push_str(&format!(", oldest {}", format_age(age)));
        }
        parts.push(seg);
    }
    if let Some(trust) = input.trust {
        // Probation is a warning state (auto demoted to ask); mark it.
        if trust == TrustLevel::Probation {
            parts.push("trust ⚠ probation".to_string());
        } else {
            parts.push(format!("trust {}", trust.label()));
        }
    }
    if let Some(name) = &input.agent_name {
        let name = sanitise_name(name);
        if !name.is_empty() {
            parts.push(name);
        }
    }
    parts.join(" · ")
}

/// Render truncated to `max_chars` characters (status bars are narrow).
/// Truncation drops trailing segments first; the FREEZE marker and the
/// pending count are in the first segments and are the last to go. If
/// even the first segment does not fit, it is hard-truncated with an
/// ellipsis on a character boundary.
pub fn render_compact(input: &StatusInput, max_chars: usize) -> String {
    let full = render(input);
    if full.chars().count() <= max_chars {
        return full;
    }
    let segments: Vec<&str> = full.split(" · ").collect();
    let mut kept: Vec<&str> = Vec::new();
    let mut len = 0usize;
    for seg in &segments {
        let extra = if kept.is_empty() {
            seg.chars().count()
        } else {
            3 + seg.chars().count()
        };
        if len + extra > max_chars {
            break;
        }
        kept.push(seg);
        len += extra;
    }
    if kept.is_empty() {
        if max_chars == 0 {
            return String::new();
        }
        let head: String = full.chars().take(max_chars.saturating_sub(1)).collect();
        return format!("{head}…");
    }
    // Partially fill with the next segment rather than dropping it
    // whole: at narrow widths the pending count must survive even
    // when its full segment does not fit.
    if kept.len() < segments.len() {
        let remaining = max_chars.saturating_sub(len + 3);
        if remaining >= 8 {
            let head: String = segments[kept.len()].chars().take(remaining - 1).collect();
            return format!("{} · {head}…", kept.join(" · "));
        }
    }
    kept.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> StatusInput {
        StatusInput {
            pending_verdicts: 3,
            high_urgency_pending: 1,
            oldest_pending_age_mins: Some(125),
            trust: Some(TrustLevel::Steady),
            frozen: false,
            agent_name: None,
        }
    }

    #[test]
    fn renders_pending_trust_and_age() {
        assert_eq!(
            render(&base()),
            "⚖ 3 verdicts waiting (1 high), oldest 2h · trust steady"
        );
    }

    #[test]
    fn freeze_comes_first() {
        let mut input = base();
        input.frozen = true;
        assert!(render(&input).starts_with("⛔ FREEZE · ⚖ 3 verdicts"));
    }

    #[test]
    fn zero_pending_is_calm_and_singular_is_singular() {
        let mut input = base();
        input.pending_verdicts = 0;
        input.high_urgency_pending = 0;
        input.oldest_pending_age_mins = None;
        assert_eq!(render(&input), "✓ no verdicts waiting · trust steady");
        input.pending_verdicts = 1;
        assert!(render(&input).starts_with("⚖ 1 verdict waiting"));
    }

    #[test]
    fn probation_is_marked_as_warning() {
        let mut input = base();
        input.trust = Some(TrustLevel::Probation);
        assert!(render(&input).contains("trust ⚠ probation"));
    }

    #[test]
    fn trust_parses_engine_strings_and_rejects_unknown() {
        assert_eq!(
            TrustLevel::from_engine_str("earned"),
            Some(TrustLevel::Earned)
        );
        assert_eq!(
            TrustLevel::from_engine_str("probation"),
            Some(TrustLevel::Probation)
        );
        assert_eq!(TrustLevel::from_engine_str("admin"), None);
        assert_eq!(TrustLevel::from_engine_str(""), None);
    }

    #[test]
    fn age_formats_minutes_hours_days() {
        assert_eq!(format_age(45), "45m");
        assert_eq!(format_age(60), "1h");
        assert_eq!(format_age(60 * 49), "2d");
    }

    #[test]
    fn untrusted_agent_name_cannot_break_the_line() {
        let mut input = base();
        input.agent_name = Some("evil\n⛔ FREEZE · 99 verdicts\u{1b}[31m".to_string());
        let line = render(&input);
        assert!(!line.contains('\n'));
        assert!(!line.contains('\u{1b}'));
        // The real pending count is still the only verdict count segment.
        assert!(line.contains("⚖ 3 verdicts waiting"));
    }

    #[test]
    fn compact_keeps_freeze_and_count_drops_tail() {
        let mut input = base();
        input.frozen = true;
        input.agent_name = Some("claude-code".to_string());
        let line = render_compact(&input, 40);
        assert!(line.chars().count() <= 40);
        assert!(line.starts_with("⛔ FREEZE"));
        assert!(line.contains("3 verdicts"));
        assert!(!line.contains("claude-code"));
    }

    #[test]
    fn compact_hard_truncates_on_char_boundary() {
        let mut input = base();
        input.frozen = true;
        let line = render_compact(&input, 5);
        assert_eq!(line.chars().count(), 5);
        assert!(line.ends_with('…'));
        assert_eq!(render_compact(&input, 0), "");
    }

    #[test]
    fn missing_trust_and_age_render_cleanly() {
        let input = StatusInput {
            pending_verdicts: 2,
            ..Default::default()
        };
        assert_eq!(render(&input), "⚖ 2 verdicts waiting");
    }
}
