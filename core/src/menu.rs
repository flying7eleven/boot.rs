use alloc::{format, string::String, vec::Vec};
use core::ops::Range;

use crate::entry::Entry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    First,
    Last,
    Enter,
    Edit,
    Other,
}

/// What to do with the selected entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Boot,
    Edit,
}

/// Selection and countdown of a menu with at least one entry.
pub struct Menu {
    entries: usize,
    selected: usize,
    remaining: Option<u32>,
}

impl Menu {
    #[must_use]
    pub fn new(entries: usize, selected: usize, timeout: Option<u32>) -> Self {
        Self {
            entries,
            selected,
            remaining: timeout,
        }
    }

    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Seconds until the selected entry boots, unless a key stopped the countdown.
    #[must_use]
    pub fn remaining(&self) -> Option<u32> {
        self.remaining
    }

    pub fn press(&mut self, key: Key) -> Option<Action> {
        self.remaining = None;
        let last = self.entries - 1;
        match key {
            Key::Up => self.selected = self.selected.saturating_sub(1),
            Key::Down => self.selected = last.min(self.selected + 1),
            Key::First => self.selected = 0,
            Key::Last => self.selected = last,
            Key::Enter => return Some(Action::Boot),
            Key::Edit => return Some(Action::Edit),
            Key::Other => {}
        }
        None
    }

    /// Lets a second pass. Returns whether to boot the selected entry.
    pub fn tick(&mut self) -> bool {
        self.remaining = self.remaining.map(|seconds| seconds.saturating_sub(1));
        self.remaining == Some(0)
    }

    /// The entries to show when only `rows` fit on the screen.
    #[must_use]
    pub fn visible(&self, rows: usize) -> Range<usize> {
        let rows = rows.min(self.entries);
        let start = self
            .selected
            .saturating_sub(rows / 2)
            .min(self.entries - rows);
        start..start + rows
    }
}

/// A name for every entry that tells entries with the same title apart.
#[must_use]
pub fn labels(entries: &[Entry]) -> Vec<String> {
    let mut labels: Vec<String> = entries
        .iter()
        .map(|entry| entry.title.as_deref().unwrap_or(entry.name()).into())
        .collect();
    extend_duplicates(&mut labels, entries, |entry| entry.version.as_deref());
    extend_duplicates(&mut labels, entries, |entry| Some(entry.name()));
    labels
}

fn extend_duplicates(
    labels: &mut [String],
    entries: &[Entry],
    detail: impl Fn(&Entry) -> Option<&str>,
) {
    let duplicates: Vec<bool> = labels
        .iter()
        .map(|label| labels.iter().filter(|other| *other == label).count() > 1)
        .collect();
    for ((label, entry), duplicate) in labels.iter_mut().zip(entries).zip(duplicates) {
        if let Some(detail) = detail(entry).filter(|_| duplicate) {
            *label = format!("{label} ({detail})");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_the_selection_and_stops_at_the_ends() {
        let mut menu = Menu::new(3, 1, None);
        for (key, selected) in [
            (Key::Up, 0),
            (Key::Up, 0),
            (Key::Last, 2),
            (Key::Down, 2),
            (Key::First, 0),
            (Key::Down, 1),
            (Key::Other, 1),
        ] {
            assert_eq!(menu.press(key), None);
            assert_eq!(menu.selected(), selected, "{key:?}");
        }
        assert_eq!(menu.press(Key::Edit), Some(Action::Edit));
        assert_eq!(menu.press(Key::Enter), Some(Action::Boot));
        assert_eq!(menu.selected(), 1);
    }

    #[test]
    fn boots_when_the_countdown_ends() {
        let mut menu = Menu::new(2, 1, Some(2));
        assert_eq!(menu.remaining(), Some(2));
        assert!(!menu.tick());
        assert_eq!(menu.remaining(), Some(1));
        assert!(menu.tick());
        assert_eq!(menu.selected(), 1);
    }

    #[test]
    fn any_key_stops_the_countdown() {
        for (key, action) in [
            (Key::Up, None),
            (Key::Other, None),
            (Key::Edit, Some(Action::Edit)),
        ] {
            let mut menu = Menu::new(2, 0, Some(1));
            assert_eq!(menu.press(key), action);
            assert_eq!(menu.remaining(), None);
            assert!(!menu.tick());
        }
    }

    #[test]
    fn shows_a_window_around_the_selection() {
        for (entries, selected, rows, visible) in [
            (3, 2, 10, 0..3),
            (3, 2, 3, 0..3),
            (10, 0, 4, 0..4),
            (10, 5, 4, 3..7),
            (10, 9, 4, 6..10),
            (10, 5, 1, 5..6),
        ] {
            let menu = Menu::new(entries, selected, None);
            assert_eq!(menu.visible(rows), visible, "{entries} {selected} {rows}");
        }
    }

    fn labels_of(entries: &[(&str, &str)]) -> Vec<String> {
        let entries: Vec<_> = entries
            .iter()
            .map(|(id, text)| Entry::parse(id, &["linux /l\n", text].concat()).unwrap())
            .collect();
        labels(&entries)
    }

    #[test]
    fn labels_are_titles_or_else_file_names() {
        assert_eq!(
            labels_of(&[("a.conf", "title Arch\nversion 1"), ("b.conf", "version 2")]),
            ["Arch", "b"]
        );
    }

    #[test]
    fn equal_titles_get_their_version() {
        assert_eq!(
            labels_of(&[
                ("a.conf", "title Arch\nversion 2"),
                ("b.conf", "title Arch\nversion 1"),
                ("c.conf", "title Fedora\nversion 1"),
            ]),
            ["Arch (2)", "Arch (1)", "Fedora"]
        );
    }

    #[test]
    fn titles_that_stay_equal_get_their_file_name() {
        assert_eq!(
            labels_of(&[
                ("a.conf", "title Arch\nversion 1"),
                ("b.conf", "title Arch\nversion 1"),
                ("c.conf", "title Arch"),
                ("d.conf", "title Arch"),
                ("e.conf", "title Arch\nversion 2"),
            ]),
            [
                "Arch (1) (a)",
                "Arch (1) (b)",
                "Arch (c)",
                "Arch (d)",
                "Arch (2)"
            ]
        );
    }
}
