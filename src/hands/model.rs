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
        }
    }
    pub fn is_password(&self) -> bool {
        self.role == Role::PasswordField
    }
    /// A copy safe to show/log/send anywhere: password values erased.
    pub fn redacted(&self) -> Element {
        let mut e = self.clone();
        if e.is_password() {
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
}
