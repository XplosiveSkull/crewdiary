//! UI-tree model: what hands sees of an app. Accessibility tree, not pixels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    TextField,
    PasswordField,
    Toggle,
    #[allow(dead_code)]
    Link,
    Label,
    ListItem,
}

impl Role {
    pub fn parse(s: &str) -> Option<Role> {
        match s.trim().to_ascii_lowercase().as_str() {
            "button" => Some(Role::Button),
            "textfield" | "text" | "field" => Some(Role::TextField),
            "password" | "passwordfield" => Some(Role::PasswordField),
            "toggle" | "switch" => Some(Role::Toggle),
            "link" => Some(Role::Link),
            "label" => Some(Role::Label),
            "listitem" | "item" => Some(Role::ListItem),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Button => "button",
            Role::TextField => "textfield",
            Role::PasswordField => "password",
            Role::Toggle => "toggle",
            Role::Link => "link",
            Role::Label => "label",
            Role::ListItem => "listitem",
        }
    }
}

/// On-screen rectangle. Part of an element's approved identity: the
/// pre-input guard compares bounds before any click/type lands, so a
/// layout shift between snapshot and act blocks the input.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Bounds {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Bounds {
        Bounds {
            x,
            y,
            width,
            height,
        }
    }
}

impl std::fmt::Display for Bounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "({},{},{}x{})", self.x, self.y, self.width, self.height)
    }
}

/// Labels that mark a field secret even when its role is a plain text
/// field (API tokens, PINs…). Secret values never leave the machine:
/// they are erased from snapshots, diffs and the audit ledger.
pub fn label_looks_secret(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "password",
        "passcode",
        "secret",
        "api key",
        "api-key",
        "apikey",
        "access token",
        "auth token",
        "private key",
        "card pin",
        " pin",
        "otp",
        "one-time code",
        "recovery code",
    ]
    .iter()
    .any(|k| n.contains(k))
        || n == "pin"
        || n.ends_with(" token")
}

#[derive(Clone, Debug)]
pub struct Element {
    pub id: String,
    pub role: Role,
    pub name: String,
    /// Current value. For password fields this is ALWAYS empty in any
    /// snapshot hands produces — see `redacted()`.
    pub value: String,
    pub enabled: bool,
    pub on: bool, // toggle state
    pub bounds: Bounds,
    /// Explicit secret flag (in addition to password role / secret
    /// label). Secret values are always erased before output.
    pub secret: bool,
}

impl Element {
    pub fn new(id: &str, role: Role, name: &str) -> Self {
        Element {
            id: id.into(),
            role,
            name: name.into(),
            value: String::new(),
            enabled: true,
            on: false,
            bounds: Bounds::default(),
            secret: role == Role::PasswordField || label_looks_secret(name),
        }
    }
    pub fn is_password(&self) -> bool {
        self.role == Role::PasswordField
    }
    pub fn is_secret(&self) -> bool {
        self.secret || self.is_password() || label_looks_secret(&self.name)
    }
    /// A copy safe to show/log/send anywhere: secret values erased.
    pub fn redacted(&self) -> Element {
        let mut e = self.clone();
        if e.is_secret() {
            e.value = String::new();
        }
        e
    }
}

#[derive(Clone, Debug)]
pub struct Window {
    pub app: String,
    pub title: String,
    pub elements: Vec<Element>,
}

impl Window {
    pub fn redacted(&self) -> Window {
        Window {
            app: self.app.clone(),
            title: self.title.clone(),
            elements: self.elements.iter().map(|e| e.redacted()).collect(),
        }
    }
    pub fn find(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ActionKind {
    Click,
    TypeText(String),
    Toggle,
    /// Pull a background window to the front / steal keyboard focus
    /// from whatever the boss is doing. Classified risky: it always
    /// needs a verdict (see risk::classify).
    StealFocus,
}

#[derive(Clone, Debug)]
pub struct Action {
    pub app: String,
    pub element_id: String,
    pub element_name: String,
    pub kind: ActionKind,
    /// Human sentence, e.g. `Click "Pay now" in Shop`.
    pub describe: String,
}

impl Action {
    pub fn click(app: &str, el: &Element) -> Action {
        Action {
            app: app.into(),
            element_id: el.id.clone(),
            element_name: el.name.clone(),
            kind: ActionKind::Click,
            describe: format!("Click \"{}\" in {}", el.name, app),
        }
    }
    pub fn type_text(app: &str, el: &Element, text: &str) -> Action {
        Action {
            app: app.into(),
            element_id: el.id.clone(),
            element_name: el.name.clone(),
            kind: ActionKind::TypeText(text.into()),
            describe: format!("Type \"{}\" into \"{}\" in {}", text, el.name, app),
        }
    }
    pub fn toggle(app: &str, el: &Element) -> Action {
        Action {
            app: app.into(),
            element_id: el.id.clone(),
            element_name: el.name.clone(),
            kind: ActionKind::Toggle,
            describe: format!("Toggle \"{}\" in {}", el.name, app),
        }
    }
    pub fn steal_focus(app: &str, el: &Element) -> Action {
        Action {
            app: app.into(),
            element_id: el.id.clone(),
            element_name: el.name.clone(),
            kind: ActionKind::StealFocus,
            describe: format!(
                "Bring {} to the front (background steal) at \"{}\"",
                app, el.name
            ),
        }
    }
    /// Describe with typed text hidden — the only form allowed in the
    /// audit ledger / diary. Typed text may be a pasted secret.
    pub fn describe_redacted(&self) -> String {
        match &self.kind {
            ActionKind::TypeText(_) => {
                format!("Type \"…\" into \"{}\" in {}", self.element_name, self.app)
            }
            _ => self.describe.clone(),
        }
    }
}
