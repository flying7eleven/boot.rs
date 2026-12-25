use alloc::{format, string::String, vec::Vec};
use core::time::Duration;

use anyhow::Result;
use boot_core::{
    entry::Entry,
    menu::{Action, Key, Menu},
};
use uefi::{
    boot::{self, TimerTrigger},
    proto::console::text::{self, Color, Output, ScanCode},
};

use crate::{
    GREETING,
    console::{self, control, print, print_line},
    editor, events, keyboard,
};

/// How long the firmware may need to report a key that is already pressed.
const KEY_DELAY: Duration = Duration::from_millis(100);
const SECOND: Duration = Duration::from_secs(1);

/// The seconds until the firmware resets a machine that does not boot.
const WATCHDOG_TIMEOUT: usize = 5 * 60;
/// The lowest code that is not reserved for the firmware.
const WATCHDOG_CODE: u64 = 0x10000;

const FIRST_ENTRY_ROW: usize = 2;
/// The greeting, two empty rows, the status and the final row with the cursor.
const OTHER_ROWS: usize = 5;

/// Whether a key is pressed during startup.
pub fn is_requested() -> bool {
    wait_for_key(KEY_DELAY).is_ok() && read_key().is_some()
}

fn wait_for_key(limit: Duration) -> Result<()> {
    let events = [
        events::timer(TimerTrigger::Relative(limit))?,
        keyboard::event()?,
    ];
    events::wait(&events)?;
    let [timer, _] = events;
    boot::close_event(timer)?;
    Ok(())
}

/// Lets the user choose among `entries`, of which there must be at least one.
/// Returns the index of the entry and its command line, which may be edited.
///
/// Boots the selected entry after `timeout` seconds without a key. The command
/// line can only be edited if `editable`.
pub fn choose(
    entries: &[Entry],
    labels: &[String],
    selected: usize,
    timeout: Option<u32>,
    editable: bool,
    messages: &[String],
) -> Result<(usize, String)> {
    let mut menu = Menu::new(labels.len(), selected, timeout);
    let view = View::new(labels, editable, messages);
    // The first event wins if several happened, and keys must not hold up the
    // countdown.
    let events = [
        events::timer(TimerTrigger::Periodic(SECOND))?,
        keyboard::event()?,
    ];
    // The firmware would reset the machine while the menu waits for a choice.
    // This fails only if there is no watchdog.
    let _ = boot::set_watchdog_timer(0, WATCHDOG_CODE, None);

    view.draw(&menu);
    let options = 'menu: loop {
        if events::wait(&events)? == 1 {
            while let Some(key) = read_key() {
                let entry = &entries[menu.selected()];
                match menu.press(key) {
                    Some(Action::Boot) => break 'menu entry.options.clone(),
                    Some(Action::Edit) if editable => {
                        let label = &labels[menu.selected()];
                        if let Some(options) = editor::edit(label, &entry.options)? {
                            break 'menu options;
                        }
                    }
                    Some(Action::Edit) | None => {}
                }
            }
            view.draw(&menu);
        } else if menu.remaining().is_some() {
            if menu.tick() {
                break entries[menu.selected()].options.clone();
            }
            view.draw_status(&menu);
        }
    };
    let [timer, _] = events;
    boot::close_event(timer)?;

    control(Output::clear);
    let _ = boot::set_watchdog_timer(WATCHDOG_TIMEOUT, WATCHDOG_CODE, None);
    Ok((menu.selected(), options))
}

struct View<'a> {
    labels: &'a [String],
    editable: bool,
    messages: Vec<String>,
    width: usize,
    entry_rows: usize,
}

impl<'a> View<'a> {
    fn new(labels: &'a [String], editable: bool, messages: &[String]) -> Self {
        let (_, rows) = console::size();
        let width = console::width();
        let messages: Vec<String> = messages
            .iter()
            .flat_map(|message| wrap(message, width))
            .take(rows / 3)
            .collect();
        Self {
            labels,
            editable,
            width,
            entry_rows: rows.saturating_sub(OTHER_ROWS + messages.len()).max(1),
            messages,
        }
    }

    fn draw(&self, menu: &Menu) {
        control(Output::clear);
        print_line(GREETING);
        print_line("");
        for index in menu.visible(self.entry_rows) {
            let selected = index == menu.selected();
            let marker = if selected { "> " } else { "  " };
            let row: String = marker
                .chars()
                .chain(self.labels[index].chars())
                .take(self.width)
                .collect();
            set_inverted(selected);
            print(&row);
            set_inverted(false);
            print_line("");
        }
        print_line("");
        self.draw_status(menu);
        print_line("");
        for message in &self.messages {
            print_line(message);
        }
    }

    fn draw_status(&self, menu: &Menu) {
        let row = FIRST_ENTRY_ROW + menu.visible(self.entry_rows).len() + 1;
        control(|output| output.set_cursor_position(0, row));
        let status = match menu.remaining() {
            Some(seconds) => format!("Booting in {seconds} s, press any key to stop."),
            None if self.editable => {
                String::from("Select with the arrow keys, boot with Enter, edit with e.")
            }
            None => String::from("Select with the arrow keys, boot with Enter."),
        };
        // The padding covers a longer countdown that was there before.
        print(&format!("{status:<50}"));
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let characters: Vec<char> = text.chars().collect();
    characters
        .chunks(width)
        .map(|line| line.iter().collect())
        .collect()
}

fn set_inverted(inverted: bool) {
    let (foreground, background) = if inverted {
        (Color::Black, Color::LightGray)
    } else {
        (Color::LightGray, Color::Black)
    };
    control(|output| output.set_color(foreground, background));
}

fn read_key() -> Option<Key> {
    keyboard::read().map(|key| match key {
        text::Key::Special(ScanCode::UP) => Key::Up,
        text::Key::Special(ScanCode::DOWN) => Key::Down,
        text::Key::Special(ScanCode::HOME) => Key::First,
        text::Key::Special(ScanCode::END) => Key::Last,
        text::Key::Printable(character) if char::from(character) == '\r' => Key::Enter,
        text::Key::Printable(character) if matches!(char::from(character), 'e' | 'E') => Key::Edit,
        _ => Key::Other,
    })
}
