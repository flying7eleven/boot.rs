//! Output that never fails. The `println` of the `uefi` crate panics on
//! characters the console cannot print, which may come from any boot entry.

use boot_core::text::printable;
use uefi::{CStr16, CString16, cstr16, system};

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
