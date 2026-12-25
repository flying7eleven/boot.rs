#![no_main]

use boot_core::editor::{Edit, Editor};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (&str, u8, Vec<(u8, char)>)| {
    let (text, width, edits) = input;
    let width = usize::from(width).max(1);
    let mut editor = Editor::new(text);
    for (kind, character) in edits {
        editor.apply(match kind % 7 {
            0 => Edit::Insert(character),
            1 => Edit::Backspace,
            2 => Edit::Delete,
            3 => Edit::Left,
            4 => Edit::Right,
            5 => Edit::Home,
            _ => Edit::End,
        });
        let (view, column) = editor.view(width);
        assert!(column < width);
        assert!(view.chars().count() <= width);
        assert!(editor.text().contains(&view));
    }
});
