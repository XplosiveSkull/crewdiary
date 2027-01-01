//! Driver trait + mock driver (3 realistic apps) for Linux/demo/testing.
//! The Windows driver lives in `windows.rs`, cfg-gated.

use crate::hands::model::{Action, ActionKind, Bounds, Element, Role, Window};

pub trait Driver {
    #[allow(dead_code)]
    fn name(&self) -> &str;
    /// Redacted snapshot of every window tappra may look at.
    fn snapshot(&self) -> Vec<Window>;
    fn perform(&mut self, action: &Action) -> Result<String, String>;
}

/// Simulated desktop with Mail, Shop and Settings. State really changes
/// when actions land, so demos and tests exercise the true engine path.
#[derive(Clone)]
pub struct MockDriver {
    pub windows: Vec<Window>,
    pub log: Vec<String>,
}

impl Default for MockDriver {
    fn default() -> Self {
        Self::new()
    }
}

impl MockDriver {
    pub fn new() -> Self {
        let mail = Window {
            app: "Mail".into(),
            title: "Compose".into(),
            elements: vec![
                field("to", "To"),
                field("subject", "Subject"),
                field("body", "Message"),
                button("attach", "Attach file"),
                button("draft", "Save draft"),
                button("send", "Send"),
            ],
        };
        let shop = Window {
            app: "Shop".into(),
            title: "Store".into(),
            elements: vec![
                field("search", "Search products"),
                button("search-btn", "Search"),
                item("item-headphones", "Wireless headphones — ₹2,999"),
                button("add-cart", "Add to cart"),
                label("cart", "Cart: empty"),
                Element::new("card-pass", Role::PasswordField, "Card PIN"),
                button("pay", "Pay now"),
            ],
        };
        let settings = Window {
            app: "Settings".into(),
            title: "Preferences".into(),
            elements: vec![
                toggle("wifi", "Wi-Fi", true),
                toggle("dark", "Dark mode", false),
                toggle("notify", "Notifications", true),
                Element::new("pw", Role::PasswordField, "Current password"),
                button("export", "Export data"),
                button("delete", "Delete account"),
            ],
        };
        let mut windows = vec![mail, shop, settings];
        // Deterministic bounds per element so the pre-input guard has
        // a real rectangle to compare (and layout shift can move it).
        for (wi, w) in windows.iter_mut().enumerate() {
            for (ei, e) in w.elements.iter_mut().enumerate() {
                e.bounds = Bounds::new(16 + wi as i32 * 420, 80 + ei as i32 * 48, 320, 40);
            }
        }
        MockDriver {
            windows,
            log: Vec::new(),
        }
    }

    fn window_mut(&mut self, app: &str) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| w.app == app)
    }

    /// Test/demo hook: the layout shifts between snapshot and act —
    /// the target swaps bounds with its neighbour (classic "Save
    /// moved, Delete is now under the cursor"). The guarded act path
    /// must emit NO input when this happens. Deliberately not logged
    /// in `log`: nothing was clicked.
    #[cfg(test)]
    pub fn simulate_layout_shift(&mut self, app: &str, element_id: &str) -> bool {
        let Some(win) = self.window_mut(app) else {
            return false;
        };
        let Some(i) = win.elements.iter().position(|e| e.id == element_id) else {
            return false;
        };
        if win.elements.len() < 2 {
            return false;
        }
        let j = if i + 1 < win.elements.len() {
            i + 1
        } else {
            i - 1
        };
        let (a, b) = (win.elements[i].bounds, win.elements[j].bounds);
        win.elements[i].bounds = b;
        win.elements[j].bounds = a;
        true
    }

    /// Move one element by (dx, dy) — finer layout-shift control.
    #[cfg(test)]
    pub fn move_element(&mut self, app: &str, element_id: &str, dx: i32, dy: i32) -> bool {
        let Some(win) = self.window_mut(app) else {
            return false;
        };
        let Some(el) = win.elements.iter_mut().find(|e| e.id == element_id) else {
            return false;
        };
        el.bounds.x += dx;
        el.bounds.y += dy;
        true
    }
}

fn field(id: &str, name: &str) -> Element {
    Element::new(id, Role::TextField, name)
}
fn button(id: &str, name: &str) -> Element {
    Element::new(id, Role::Button, name)
}
fn item(id: &str, name: &str) -> Element {
    Element::new(id, Role::ListItem, name)
}
fn label(id: &str, name: &str) -> Element {
    Element::new(id, Role::Label, name)
}
fn toggle(id: &str, name: &str, on: bool) -> Element {
    let mut e = Element::new(id, Role::Toggle, name);
    e.on = on;
    e
}

impl Driver for MockDriver {
    fn name(&self) -> &str {
        "mock"
    }

    fn snapshot(&self) -> Vec<Window> {
        self.windows.iter().map(|w| w.redacted()).collect()
    }

    fn perform(&mut self, action: &Action) -> Result<String, String> {
        let win = self
            .window_mut(&action.app)
            .ok_or_else(|| format!("no window for {}", action.app))?;
        let el = win
            .elements
            .iter_mut()
            .find(|e| e.id == action.element_id)
            .ok_or_else(|| format!("element {} gone", action.element_id))?;
        if el.is_secret() {
            // Defence in depth: engine blocks first, driver refuses too.
            return Err("refusing to touch a secret field".into());
        }
        let outcome = match &action.kind {
            ActionKind::TypeText(text) => {
                el.value = text.clone();
                format!("typed into \"{}\"", el.name)
            }
            ActionKind::Toggle => {
                el.on = !el.on;
                format!("\"{}\" now {}", el.name, if el.on { "on" } else { "off" })
            }
            ActionKind::Click => {
                // Borrow ends here; apply_click needs &mut self.
                format!("clicked \"{}\"", el.name)
            }
            ActionKind::StealFocus => {
                format!("brought {} to the front at \"{}\"", action.app, el.name)
            }
        };
        if matches!(action.kind, ActionKind::Click) {
            self.apply_click(&action.app.clone(), &action.element_id.clone());
        }
        self.log.push(format!("{}: {}", action.app, outcome));
        Ok(outcome)
    }
}

impl MockDriver {
    fn apply_click(&mut self, app: &str, id: &str) {
        let Some(win) = self.window_mut(app) else {
            return;
        };
        let set = |win: &mut Window, eid: &str, name: &str| {
            if let Some(e) = win.elements.iter_mut().find(|e| e.id == eid) {
                e.name = name.into();
            }
        };
        match (app, id) {
            ("Shop", "add-cart") => set(win, "cart", "Cart: Wireless headphones — ₹2,999"),
            ("Shop", "pay") => set(win, "cart", "Order placed. Thank you!"),
            ("Shop", "search-btn") => {
                let q = win
                    .find("search")
                    .map(|e| e.value.clone())
                    .unwrap_or_default();
                if !q.is_empty() {
                    set(win, "item-headphones", &format!("Results for \"{q}\""));
                }
            }
            ("Mail", "send") => {
                for eid in ["to", "subject", "body"] {
                    if let Some(e) = win.elements.iter_mut().find(|e| e.id == eid) {
                        e.value = String::new();
                    }
                }
                win.title = "Compose — message sent".into();
            }
            ("Mail", "draft") => win.title = "Compose — draft saved".into(),
            ("Settings", "delete") => win.title = "Preferences — account deletion scheduled".into(),
            ("Settings", "export") => win.title = "Preferences — export ready".into(),
            _ => {}
        }
    }
}
