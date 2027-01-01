//! What is in a window.

/// On the desktop, in pixels: the right and the bottom edge are not part of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// What something does, which is how it is read aloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Does something once.
    Button,
    /// Is on or off.
    Switch,
    /// One of several, of which one is chosen.
    Choice,
    /// Opens a menu.
    Menu,
    /// Only says something.
    Text,
    /// Something to see, such as an annotation or a picture.
    Image,
    /// Takes what is typed.
    Field,
    /// Holds others together, such as a selection. It is never pressed.
    Group,
}

/// One thing in a window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The same for as long as the thing is there, and different from that of every other one.
    pub id: u32,
    pub role: Role,
    /// What people call it. Without a name it is not worth mentioning, and is left out.
    pub name: String,
    /// What else there is to know, for whoever waits a moment.
    pub help: String,
    /// The key that does the same, as people read it, such as `Ctrl+C`.
    pub key: String,
    /// What is in a field, or how something is set, such as `1280 × 720`.
    pub value: String,
    pub place: Place,
    pub is_enabled: bool,
    /// For a switch and a choice.
    pub is_on: bool,
    /// Whoever shows it says itself what has changed about it, and nobody wants to hear that twice.
    pub is_quiet: bool,
}

/// Everything in a window at one moment, in the order in which people go through it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scene {
    /// What the window is called. Without a name of its own it keeps the one before.
    pub name: String,
    pub items: Vec<Item>,
    /// The one that the keys are for.
    pub focus: Option<u32>,
}

/// What an aid has to hear about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Something has come or gone, or is somewhere else in the order.
    Order,
    Focus(u32),
    Name(u32),
    Value(u32),
    Switch(u32),
}

impl Item {
    pub fn new(id: u32, role: Role, name: impl Into<String>, place: Place) -> Self {
        Self {
            id,
            role,
            name: name.into(),
            help: String::new(),
            key: String::new(),
            value: String::new(),
            place,
            is_enabled: true,
            is_on: false,
            is_quiet: false,
        }
    }

    #[must_use]
    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    #[must_use]
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }

    #[must_use]
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    #[must_use]
    pub fn on(mut self, is_on: bool) -> Self {
        self.is_on = is_on;
        self
    }

    #[must_use]
    pub fn enabled(mut self, is_enabled: bool) -> Self {
        self.is_enabled = is_enabled;
        self
    }

    /// For something that goes on changing, such as a size while an area is drawn.
    #[must_use]
    pub fn quiet(mut self) -> Self {
        self.is_quiet = true;
        self
    }

    /// Whether the keyboard can be on it.
    pub fn can_have_keyboard(&self) -> bool {
        self.is_enabled && !matches!(self.role, Role::Text | Role::Group)
    }
}

impl Place {
    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    fn content(self) -> i64 {
        i64::from(self.right - self.left) * i64::from(self.bottom - self.top)
    }
}

impl Scene {
    /// In a window that is called what it was called before.
    pub fn new(items: Vec<Item>, focus: Option<u32>) -> Self {
        Self { name: String::new(), items, focus }
    }

    /// Without what has no name.
    #[must_use]
    pub fn tidied(mut self) -> Self {
        self.items.retain(|item| !item.name.is_empty());
        let has_focus = self.focus.is_some_and(|id| self.item(id).is_some());
        self.focus = self.focus.filter(|_| has_focus);
        self
    }

    pub fn item(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    /// The smallest thing at a place, because large ones hold others.
    pub fn at(&self, x: i32, y: i32) -> Option<&Item> {
        self.items.iter().filter(|item| item.place.contains(x, y)).min_by_key(|item| item.place.content())
    }

    /// The one before or after another one.
    pub fn next_to(&self, id: u32, step: isize) -> Option<&Item> {
        let index = self.items.iter().position(|item| item.id == id)?;
        self.items.get(index.checked_add_signed(step)?)
    }
}

/// What is different in the second one, as far as it has to be told. The keyboard comes last, so that whoever hears
/// about it knows everything else by then.
pub fn changes(before: &Scene, after: &Scene) -> Vec<Change> {
    let ids = |scene: &Scene| scene.items.iter().map(|item| item.id).collect::<Vec<_>>();
    let mut all = Vec::new();
    if ids(before) != ids(after) {
        all.push(Change::Order);
    }
    for item in &after.items {
        let Some(old) = before.item(item.id).filter(|_| !item.is_quiet) else { continue };
        if old.name != item.name {
            all.push(Change::Name(item.id));
        }
        if old.value != item.value {
            all.push(Change::Value(item.id));
        }
        if old.is_on != item.is_on && matches!(item.role, Role::Switch | Role::Choice) {
            all.push(Change::Switch(item.id));
        }
    }
    if let Some(id) = after.focus.filter(|_| after.focus != before.focus) {
        all.push(Change::Focus(id));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: Place = Place { left: 10, top: 10, right: 50, bottom: 30 };

    fn scene(items: &[(u32, &str)], focus: Option<u32>) -> Scene {
        let items = items.iter().map(|(id, name)| Item::new(*id, Role::Button, *name, PLACE)).collect();
        Scene { name: "Window".into(), items, focus }.tidied()
    }

    #[test]
    fn says_only_what_has_changed() {
        let before = scene(&[(1, "Copy"), (2, "Save")], Some(1));
        assert_eq!(changes(&before, &before), []);
        assert_eq!(changes(&before, &scene(&[(1, "Copy"), (2, "Save")], Some(2))), [Change::Focus(2)]);
        assert_eq!(changes(&before, &scene(&[(1, "Copied"), (3, "Pin")], Some(1))), [Change::Order, Change::Name(1)]);
        let mut after = before.clone();
        after.items[1] = Item::new(2, Role::Switch, "Save", PLACE).on(true).with_value("PNG");
        assert_eq!(changes(&before, &after), [Change::Value(2), Change::Switch(2)]);
        assert_eq!(changes(&Scene::default(), &before), [Change::Order, Change::Focus(1)]);
    }

    #[test]
    fn what_is_quiet_changes_without_a_word() {
        let before = scene(&[(1, "Copy")], Some(1));
        let mut after = before.clone();
        after.items[0] = Item::new(1, Role::Group, "Selection", PLACE).with_value("640 by 480 pixels").quiet();
        assert_eq!(changes(&before, &after), []);
        after.focus = None;
        assert_eq!(changes(&after, &before), [Change::Name(1), Change::Value(1), Change::Focus(1)]);
    }

    #[test]
    fn what_has_no_name_is_left_out() {
        let scene = scene(&[(1, ""), (2, "Save")], Some(1));
        assert_eq!((scene.items.len(), scene.focus), (1, None));
    }

    #[test]
    fn finds_the_smallest_thing_and_its_neighbors() {
        let mut scene = scene(&[(1, "Copy"), (2, "Save")], None);
        scene.items.push(Item::new(9, Role::Group, "Selection", Place { left: 0, top: 0, right: 100, bottom: 100 }));
        assert_eq!(scene.at(5, 5).map(|item| item.id), Some(9));
        assert_eq!(scene.at(12, 12).map(|item| item.id), Some(1));
        assert_eq!(scene.at(200, 5), None);
        assert_eq!(scene.next_to(1, 1).map(|item| item.id), Some(2));
        assert_eq!((scene.next_to(1, -1), scene.next_to(9, 1)), (None, None));
    }

    #[test]
    fn only_what_does_something_gets_the_keys() {
        let item = |role| Item::new(1, role, "x", PLACE);
        assert!(item(Role::Button).can_have_keyboard() && item(Role::Image).can_have_keyboard());
        assert!(!item(Role::Text).can_have_keyboard() && !item(Role::Button).enabled(false).can_have_keyboard());
    }
}
