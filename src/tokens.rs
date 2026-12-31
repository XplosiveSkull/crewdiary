//! One design-token source for app + phone + widget surfaces.
//! Approve green / Reject red are locked semantic colours.
//! See docs/DESIGN-SYSTEM.md for the screenshot gate.

#[allow(dead_code)]
pub const APPROVE: &str = "#22C55E";
#[allow(dead_code)]
pub const REJECT: &str = "#EF4444";
#[allow(dead_code)]
pub const BG: &str = "#0B0F14";
#[allow(dead_code)]
pub const SURFACE: &str = "#151B23";
#[allow(dead_code)]
pub const TEXT: &str = "#F3F6F9";
#[allow(dead_code)]
pub const MUTED: &str = "#9AA7B4";
#[allow(dead_code)]
pub const RADIUS: &str = "16px";
#[allow(dead_code)]
pub const SPACE: &str = "16px";

pub const TOKENS_CSS: &str = ":root{--cd-approve:#22C55E;--cd-reject:#EF4444;--cd-bg:#0B0F14;--cd-surface:#151B23;--cd-text:#F3F6F9;--cd-muted:#9AA7B4;--cd-radius:16px;--cd-space:16px}";

#[cfg(test)]
mod tests {
    #[test]
    fn locked_semantic_colours() {
        assert_eq!(super::APPROVE, "#22C55E");
        assert_eq!(super::REJECT, "#EF4444");
        assert!(super::TOKENS_CSS.contains(super::APPROVE));
    }
}
