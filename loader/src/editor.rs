use alloc::{format, string::String};

use anyhow::Result;
use boot_core::editor::{Edit, Editor};
use uefi::{
    proto::console::text::{Key, Output, ScanCode},
    system,
};

use crate::{
    GREETING,
    console::{self, control, print, print_line},
    events, keyboard,
};

const TEXT_ROW: usize = 5;

enum Command {
    Edit(Edit),
    Accept,
    Discard,
}

/// Lets the user edit the command line of the entry called `label`. Returns
/// nothing if the user discards the change.
pub fn edit(label: &str, options: &str) -> Result<Option<String>> {
    let mut editor = Editor::new(options);
    let width = console::width();

    control(Output::clear);
    print_line(GREETING);
    print_line("");
    let title = format!("Edit the command line of {label} for this boot.");
    // A title that wraps would move the text below it.
    print_line(&title.chars().take(width).collect::<String>());
    print_line("Boot with Enter, go back with Esc.");
    let cursor_was_visible = system::with_stdout(|output| output.cursor_visible());
    control(|output| output.enable_cursor(true));
    let accepted = run(&mut editor, width);
    control(|output| output.enable_cursor(cursor_was_visible));
    Ok(accepted?.then(|| editor.text()))
}

/// Returns whether to accept the text.
fn run(editor: &mut Editor, width: usize) -> Result<bool> {
    let events = [keyboard::event()?];
    loop {
        draw(editor, width);
        events::wait(&events)?;
        while let Some(key) = keyboard::read() {
            match command(key) {
                Some(Command::Edit(edit)) => editor.apply(edit),
                Some(Command::Accept) => return Ok(true),
                Some(Command::Discard) => return Ok(false),
                None => {}
            }
        }
    }
}

fn draw(editor: &mut Editor, width: usize) {
    let (text, column) = editor.view(width);
    control(|output| output.set_cursor_position(0, TEXT_ROW));
    // The padding covers text that was there before.
    print(&format!("{text:<width$}"));
    control(|output| output.set_cursor_position(column, TEXT_ROW));
}

fn command(key: Key) -> Option<Command> {
    Some(match key {
        Key::Special(ScanCode::LEFT) => Command::Edit(Edit::Left),
        Key::Special(ScanCode::RIGHT) => Command::Edit(Edit::Right),
        Key::Special(ScanCode::HOME) => Command::Edit(Edit::Home),
        Key::Special(ScanCode::END) => Command::Edit(Edit::End),
        Key::Special(ScanCode::DELETE) => Command::Edit(Edit::Delete),
        Key::Special(ScanCode::ESCAPE) => Command::Discard,
        Key::Special(_) => return None,
        Key::Printable(character) => match char::from(character) {
            '\r' => Command::Accept,
            '\x08' => Command::Edit(Edit::Backspace),
            character => Command::Edit(Edit::Insert(character)),
        },
    })
}
