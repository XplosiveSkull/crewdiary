//! One design-token source for app + phone + widget surfaces.
//! Values mirror docs/DESIGN-SYSTEM.md (the contract): warm paper app,
//! calm dark phone, Approve green / Reject red locked semantics.
//! The crewdiary CD icon is locked brand artwork
//! (assets/crewdiary-logo.svg) - never redraw or recolor it.

#[allow(dead_code)]
pub const APPROVE_PHONE: &str = "#1E9E4A";
#[allow(dead_code)]
pub const REJECT_PHONE: &str = "#E03224";
#[allow(dead_code)]
pub const APPROVE_APP: &str = "#2E6B34";
#[allow(dead_code)]
pub const REJECT_APP: &str = "#A64A3A";
#[allow(dead_code)]
pub const PHONE_BG: &str = "#0F0F10";
#[allow(dead_code)]
pub const PHONE_CARD: &str = "#17181A";
#[allow(dead_code)]
pub const PHONE_TEXT: &str = "#F4F6FA";
#[allow(dead_code)]
pub const WAITING_PHONE: &str = "#FF9F0A";
#[allow(dead_code)]
pub const RADIUS_CARD: &str = "20px";
#[allow(dead_code)]
pub const SPACE: &str = "16px";

#[cfg(test)]
pub const TOKENS_CSS: &str = ":root{--cd-approve:#1E9E4A;--cd-reject:#E03224;--cd-bg:#0F0F10;--cd-surface:#17181A;--cd-text:#F4F6FA;--cd-waiting:#FF9F0A;--cd-radius:20px;--cd-space:16px}";

#[cfg(test)]
mod tests {
    #[test]
    fn locked_semantic_colours() {
        assert_eq!(super::APPROVE_PHONE, "#1E9E4A");
        assert_eq!(super::REJECT_PHONE, "#E03224");
        assert_eq!(super::APPROVE_APP, "#2E6B34");
        assert_eq!(super::REJECT_APP, "#A64A3A");
        assert!(super::TOKENS_CSS.contains(super::APPROVE_PHONE));
        assert!(super::TOKENS_CSS.contains(super::PHONE_BG));
    }
}
