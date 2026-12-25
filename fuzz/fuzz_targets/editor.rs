#![no_main]

use boot_core::editor::{Edit, Editor};
use libfuzzer_sys::fuzz_target;

// Compares the editor with a simple model: the text before and after the cursor.
fuzz_target!(|input: (&str, u8, Vec<(u8, char)>)| {
    let (text, width, edits) = input;
    let width = usize::from(width).max(1);
    let mut editor = Editor::new(text);
    let mut before = text.to_string();
    let mut after = String::new();
    for (kind, character) in edits {
        editor.apply(match kind % 7 {
            0 => {
                before.extend(Some(character).filter(|character| !character.is_control()));
                Edit::Insert(character)
            }
            1 => {
                before.pop();
                Edit::Backspace
            }
            2 => {
                if after.is_empty() {
                    before.pop();
                } else {
                    after.remove(0);
                }
                Edit::Delete
            }
            3 => {
                if let Some(character) = before.pop() {
                    after.insert(0, character);
                }
                Edit::Left
            }
            4 => {
                if !after.is_empty() {
                    before.push(after.remove(0));
                }
                Edit::Right
            }
            5 => {
                after.insert_str(0, &before);
                before.clear();
                Edit::Home
            }
            _ => {
                before.push_str(&after);
                after.clear();
                Edit::End
            }
        });
        let text = [before.as_str(), &after].concat();
        assert_eq!(editor.text(), text);

        let (view, column) = editor.view(width);
        assert!(column < width);
        let start = before.chars().count() - column;
        let expected: String = text.chars().skip(start).take(width).collect();
        assert_eq!(view, expected);
    }
});
