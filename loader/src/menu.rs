use alloc::{format, string::String, vec::Vec};
use core::time::Duration;

use anyhow::{Error, Result};
use boot_core::menu::{Key, Menu};
use uefi::{
    Event,
    boot::{self, EventType, TimerTrigger, Tpl},
    proto::console::text::{self, Color, Output, ScanCode},
    system,
};

use crate::{
    GREETING,
    console::{print, print_line},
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

/// Whether a key is pressed during startup. A broken keyboard counts as no key,
/// so that it does not keep the machine from booting.
pub fn is_requested() -> bool {
    wait_for_key(KEY_DELAY).is_ok() && read_key().is_some()
}

fn wait_for_key(limit: Duration) -> Result<()> {
    let events = [timer(TimerTrigger::Relative(limit))?, key_event()?];
    wait(&events)?;
    let [timer, _] = events;
    boot::close_event(timer)?;
    Ok(())
}

/// Lets the user choose among `labels`, of which there must be at least one.
///
/// Boots the selected entry after `timeout` seconds without a key.
pub fn choose(
    labels: &[String],
    selected: usize,
    timeout: Option<u32>,
    messages: &[String],
) -> Result<usize> {
    let mut menu = Menu::new(labels.len(), selected, timeout);
    let view = View::new(labels, messages);
    // The first event wins if several happened, and keys must not hold up the
    // countdown.
    let events = [timer(TimerTrigger::Periodic(SECOND))?, key_event()?];
    // The firmware would reset the machine while the menu waits for a choice.
    // This fails only if there is no watchdog.
    let _ = boot::set_watchdog_timer(0, WATCHDOG_CODE, None);

    view.draw(&menu);
    'menu: loop {
        if wait(&events)? == 1 {
            while let Some(key) = read_key() {
                if menu.press(key) {
                    break 'menu;
                }
            }
            view.draw(&menu);
        } else if menu.remaining().is_some() {
            if menu.tick() {
                break;
            }
            view.draw_status(&menu);
        }
    }
    let [timer, _] = events;
    boot::close_event(timer)?;

    control(Output::clear);
    let _ = boot::set_watchdog_timer(WATCHDOG_TIMEOUT, WATCHDOG_CODE, None);
    Ok(menu.selected())
}

struct View<'a> {
    labels: &'a [String],
    messages: Vec<String>,
    /// How much of a row can be used. Filling the last column would start a
    /// new row.
    width: usize,
    entry_rows: usize,
}

impl<'a> View<'a> {
    fn new(labels: &'a [String], messages: &[String]) -> Self {
        let (columns, rows) = system::with_stdout(|output| output.current_mode())
            .ok()
            .flatten()
            .map_or((80, 25), |mode| (mode.columns(), mode.rows()));
        let width = columns.saturating_sub(1).max(1);
        let messages: Vec<String> = messages
            .iter()
            .flat_map(|message| wrap(message, width))
            .take(rows / 3)
            .collect();
        Self {
            labels,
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

/// A console that rejects a command must not keep the machine from booting.
fn control(command: impl FnMut(&mut Output) -> uefi::Result) {
    let _ = system::with_stdout(command);
}

fn key_event() -> Result<Event> {
    Ok(system::with_stdin(|input| input.wait_for_key_event())?)
}

fn read_key() -> Option<Key> {
    let key = system::with_stdin(text::Input::read_key).ok()??;
    Some(match key {
        text::Key::Special(ScanCode::UP) => Key::Up,
        text::Key::Special(ScanCode::DOWN) => Key::Down,
        text::Key::Special(ScanCode::HOME) => Key::First,
        text::Key::Special(ScanCode::END) => Key::Last,
        text::Key::Printable(character) if char::from(character) == '\r' => Key::Enter,
        _ => Key::Other,
    })
}

fn timer(trigger: TimerTrigger) -> Result<Event> {
    // SAFETY: without a callback, the event refers to no code or data.
    let timer = unsafe { boot::create_event(EventType::TIMER, Tpl::APPLICATION, None, None) }?;
    boot::set_timer(&timer, trigger)?;
    Ok(timer)
}

/// Returns the index of the event that happened.
fn wait(events: &[Event]) -> Result<usize> {
    boot::wait_for_event(events).map_err(|error| Error::new(error.to_err_without_payload()))
}
