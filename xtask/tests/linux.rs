use std::{fs, path::Path, time::Duration};

use xtask::{
    build::uefi_image,
    linux::{Linux, MESSAGE, OPTIONS},
    machine::{DEFAULT_BOOT_PATH, Machine},
};

const TIMEOUT: Duration = Duration::from_mins(3);

#[test]
fn boots_linux_with_command_line_and_initrds() {
    let loader = fs::read(uefi_image("loader").unwrap()).unwrap();
    let linux = Linux::build().unwrap();
    let mut disk = vec![(DEFAULT_BOOT_PATH, &loader[..])];
    disk.extend(linux.files());
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("linux");
    let mut machine = Machine::boot(&directory, &disk).unwrap();
    machine
        .expect(&format!("init: command line [{OPTIONS}]"), TIMEOUT)
        .unwrap();
    machine
        .expect(&format!("init: message [{MESSAGE}]"), TIMEOUT)
        .unwrap();
}
