use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Insert(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
}

/// A line of text being edited.
pub struct Editor {
    text: Vec<char>,
    cursor: usize,
    /// The first character that is shown.
    start: usize,
}

impl Editor {
    /// Starts with the cursor at the end.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let text: Vec<char> = text.chars().collect();
        Self {
            cursor: text.len(),
            start: 0,
            text,
        }
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    pub fn apply(&mut self, edit: Edit) {
        match edit {
            Edit::Insert(character) => {
                if !character.is_control() {
                    self.text.insert(self.cursor, character);
                    self.cursor += 1;
                }
            }
            // Terminals send DEL for their backspace key, which some firmware reports
            // as Delete. At the end of the text, it can only be meant that way.
            Edit::Delete if self.cursor < self.text.len() => {
                self.text.remove(self.cursor);
            }
            Edit::Backspace | Edit::Delete => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.text.remove(self.cursor);
                }
            }
            Edit::Left => self.cursor = self.cursor.saturating_sub(1),
            Edit::Right => self.cursor = self.text.len().min(self.cursor + 1),
            Edit::Home => self.cursor = 0,
            Edit::End => self.cursor = self.text.len(),
        }
    }

    /// The part that fits into `width` columns, and the column of the cursor.
    pub fn view(&mut self, width: usize) -> (String, usize) {
        // Behind the last character, the cursor needs a column of its own.
        let columns = self.text.len() + 1;
        self.start = self
            .start
            .min(self.cursor)
            .min(columns.saturating_sub(width))
            .max((self.cursor + 1).saturating_sub(width));
        let text = self.text[self.start..].iter().take(width).collect();
        (text, self.cursor - self.start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(text: &str, edits: &[Edit]) -> String {
        let mut editor = Editor::new(text);
        for &edit in edits {
            editor.apply(edit);
        }
        editor.text()
    }

    #[test]
    fn appends_at_the_end() {
        assert_eq!(
            edited("ab", &[Edit::Insert('c'), Edit::Insert('ä')]),
            "abcä"
        );
        assert_eq!(edited("", &[Edit::Insert('a')]), "a");
    }

    #[test]
    fn inserts_at_the_cursor() {
        let edits = [Edit::Left, Edit::Insert('x'), Edit::Insert('y')];
        assert_eq!(edited("äb", &edits), "äxyb");
        assert_eq!(edited("ab", &[Edit::Home, Edit::Insert('x')]), "xab");
        let edits = [Edit::Home, Edit::Right, Edit::Insert('x')];
        assert_eq!(edited("ab", &edits), "axb");
        let edits = [Edit::Home, Edit::End, Edit::Insert('x')];
        assert_eq!(edited("ab", &edits), "abx");
    }

    #[test]
    fn deletes_around_the_cursor() {
        assert_eq!(edited("abc", &[Edit::Left, Edit::Backspace]), "ac");
        assert_eq!(edited("abc", &[Edit::Left, Edit::Delete]), "ab");
        let edits = [Edit::Left, Edit::Backspace, Edit::Insert('x')];
        assert_eq!(edited("abc", &edits), "axc");
    }

    #[test]
    fn stops_at_both_ends() {
        let edits = [Edit::Home, Edit::Left, Edit::Backspace, Edit::Insert('x')];
        assert_eq!(edited("a", &edits), "xa");
        let edits = [Edit::Right, Edit::Insert('x')];
        assert_eq!(edited("a", &edits), "ax");
        assert_eq!(edited("", &[Edit::Delete, Edit::Backspace]), "");
    }

    #[test]
    fn delete_at_the_end_works_like_backspace() {
        assert_eq!(edited("abc", &[Edit::Delete, Edit::Delete]), "a");
    }

    #[test]
    fn does_not_insert_control_characters() {
        let edits = ['\0', '\t', '\n', '\x1b', '\x7f'].map(Edit::Insert);
        assert_eq!(edited("a", &edits), "a");
    }

    #[test]
    fn shows_a_short_text_whole() {
        assert_eq!(Editor::new("abc").view(4), ("abc".into(), 3));
        assert_eq!(Editor::new("").view(4), (String::new(), 0));
    }

    #[test]
    fn scrolls_only_to_keep_the_cursor_visible() {
        let mut editor = Editor::new("abcdefgh");
        assert_eq!(editor.view(4), ("fgh".into(), 3));
        for (edit, text, column) in [
            (Edit::Left, "fgh", 2),
            (Edit::Left, "fgh", 1),
            (Edit::Left, "fgh", 0),
            (Edit::Left, "efgh", 0),
            (Edit::Home, "abcd", 0),
            (Edit::Right, "abcd", 1),
            (Edit::End, "fgh", 3),
        ] {
            editor.apply(edit);
            assert_eq!(editor.view(4), (text.into(), column), "{edit:?}");
        }
    }

    #[test]
    fn deleting_scrolls_back() {
        let mut editor = Editor::new("abcdefgh");
        editor.view(4);
        for _ in 0..7 {
            editor.apply(Edit::Backspace);
        }
        let (text, column) = editor.view(4);
        assert_eq!((text.as_str(), column), ("a", 1));
    }
}
