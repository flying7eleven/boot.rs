//! Output that never fails. The `println` of the `uefi` crate panics on
//! characters the console cannot print, which may come from any boot entry.

use boot_core::text::printable;
use uefi::{
    CStr16, CString16, cstr16,
    proto::console::text::{Color, Output},
    system,
};

pub fn print(text: &str) {
    if let Ok(text) = CString16::try_from(printable(text).as_str()) {
        write(&text);
    }
}

pub fn print_line(text: &str) {
    print(text);
    write(cstr16!("\r\n"));
}

fn write(text: &CStr16) {
    // There is no other place to report a broken console to.
    system::with_stdout(|output| drop(output.output_string_lossy(text)));
}

/// Sends a command to the console. One that rejects it must not keep the
/// machine from booting.
pub fn control(command: impl FnMut(&mut Output) -> uefi::Result) {
    let _ = system::with_stdout(command);
}

/// The columns and rows of the screen.
pub fn size() -> (usize, usize) {
    system::with_stdout(|output| output.current_mode())
        .ok()
        .flatten()
        .map_or((80, 25), |mode| (mode.columns(), mode.rows()))
}

/// How much of a row can be used. Filling the last column would start a new row.
pub fn width() -> usize {
    size().0.saturating_sub(1).max(1)
}

/// Clears the screen, also of the colors and cursor a started program may have
/// left.
pub fn clear() {
    set_inverted(false);
    control(|output| output.enable_cursor(false));
    control(Output::clear);
}

pub fn set_inverted(inverted: bool) {
    let (foreground, background) = if inverted {
        (Color::Black, Color::LightGray)
    } else {
        (Color::LightGray, Color::Black)
    };
    control(|output| output.set_color(foreground, background));
}
