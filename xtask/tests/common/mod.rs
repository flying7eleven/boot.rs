use std::{fs, path::Path, time::Duration};

use anyhow::Result;
use xtask::{
    build::uefi_image,
    machine::{DEFAULT_BOOT_PATH, Machine},
};

pub const TIMEOUT: Duration = Duration::from_mins(1);

/// Boots the loader from a disk that also has `test/app.efi` and `files`.
pub fn boot(name: &str, files: &[(&str, &[u8])]) -> Machine {
    start(name, files, Machine::boot)
}

#[allow(dead_code, reason = "not all test files need a TPM")]
pub fn boot_with_tpm(name: &str, files: &[(&str, &[u8])]) -> Machine {
    start(name, files, Machine::boot_with_tpm)
}

fn start(
    name: &str,
    files: &[(&str, &[u8])],
    start: impl FnOnce(&Path, &[(&str, &[u8])]) -> Result<Machine>,
) -> Machine {
    let loader = fs::read(uefi_image("loader").unwrap()).unwrap();
    let app = fs::read(uefi_image("test-app").unwrap()).unwrap();
    let mut disk = vec![(DEFAULT_BOOT_PATH, &loader[..]), ("test/app.efi", &app)];
    disk.extend(files);
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    start(&directory, &disk).unwrap()
}

/// Waits for all markers in the given order.
pub fn expect(machine: &mut Machine, markers: &[&str]) {
    for marker in markers {
        machine.expect(marker, TIMEOUT).unwrap();
    }
}
