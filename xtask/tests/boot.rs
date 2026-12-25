use std::{fs, path::Path, time::Duration};

use xtask::{
    build::uefi_image,
    machine::{DEFAULT_BOOT_PATH, Machine},
};

const TIMEOUT: Duration = Duration::from_mins(1);
const ENTRY: &str = "loader/entries/linux.conf";
const APP: &str = "test/app.efi";

/// Boots the loader from a disk that also has the test app and `files`.
fn boot(name: &str, files: &[(&str, &[u8])]) -> Machine {
    let loader = fs::read(uefi_image("loader").unwrap()).unwrap();
    let app = fs::read(uefi_image("test-app").unwrap()).unwrap();
    let mut disk = vec![(DEFAULT_BOOT_PATH, &loader[..]), (APP, &app)];
    disk.extend(files);
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    Machine::boot(&directory, &disk).unwrap()
}

#[test]
fn greets_on_the_console() {
    boot("greeting", &[])
        .expect(concat!("boot.rs ", env!("CARGO_PKG_VERSION")), TIMEOUT)
        .unwrap();
}

#[test]
fn passes_the_command_line() {
    let entry = b"linux /test/app.efi\noptions root=/dev/sda1  quiet\noptions debug\n";
    boot("command-line", &[(ENTRY, entry)])
        .expect("command line [root=/dev/sda1  quiet debug]", TIMEOUT)
        .unwrap();
}

#[test]
fn starts_without_options_and_initrd() {
    let mut machine = boot("bare", &[(ENTRY, b"linux test/app.efi\n")]);
    machine.expect("command line []", TIMEOUT).unwrap();
    machine.expect("initrd NOT_FOUND", TIMEOUT).unwrap();
}

#[test]
fn reports_a_missing_entry() {
    boot("no-entry", &[])
        .expect(r"error: could not read \loader\entries\linux.conf", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_an_entry_without_a_kernel() {
    boot("no-linux-key", &[(ENTRY, b"title Nothing\n")])
        .expect("the entry has no linux key", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_an_entry_that_is_not_utf8() {
    boot(
        "not-utf8",
        &[(ENTRY, b"linux /test/app.efi\noptions \xff\n")],
    )
    .expect(
        r"error: \loader\entries\linux.conf is not valid UTF-8",
        TIMEOUT,
    )
    .unwrap();
}

#[test]
fn reports_a_missing_kernel() {
    boot("no-kernel", &[(ENTRY, b"linux /test/missing\n")])
        .expect(r"error: could not load \test\missing", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_a_kernel_that_is_no_efi_program() {
    let files: [(&str, &[u8]); 2] = [(ENTRY, b"linux /test/text\n"), ("test/text", b"text")];
    boot("bad-kernel", &files)
        .expect(r"error: could not load \test\text", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_an_invalid_path() {
    boot("bad-path", &[(ENTRY, b"linux /test/../app.efi\n")])
        .expect(
            r#"error: /test/../app.efi: the path contains "..""#,
            TIMEOUT,
        )
        .unwrap();
}

#[test]
fn passes_all_initrds_as_one() {
    let entry = b"linux /test/app.efi\ninitrd /test/b\ninitrd /test/a\n";
    let files: [(&str, &[u8]); 3] = [(ENTRY, entry), ("test/a", b"second"), ("test/b", b"first")];
    boot("initrds", &files)
        .expect(r"initrd [first\x00\x00\x00second\x00\x00]", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_a_missing_initrd() {
    let entry = b"linux /test/app.efi\ninitrd /test/missing\n";
    boot("no-initrd", &[(ENTRY, entry)])
        .expect(r"error: could not read \test\missing", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_a_program_that_fails_after_using_its_initrd() {
    let entry = b"linux /test/app.efi\ninitrd /test/a\noptions fail\n";
    let mut machine = boot("failing", &[(ENTRY, entry), ("test/a", b"data")]);
    machine
        .expect(r"error: \test\app.efi failed: UEFI Error ABORTED", TIMEOUT)
        .unwrap();
}

#[test]
fn offers_no_initrd_when_all_files_are_empty() {
    let entry = b"linux /test/app.efi\ninitrd /test/empty\ninitrd /test/empty\n";
    boot("empty-initrd", &[(ENTRY, entry), ("test/empty", b"")])
        .expect("initrd NOT_FOUND", TIMEOUT)
        .unwrap();
}

#[test]
fn reports_options_that_efi_cannot_represent() {
    let entry = "linux /test/app.efi\noptions \u{1f600}\n";
    boot("bad-options", &[(ENTRY, entry.as_bytes())])
        .expect("error: the options contain unsupported characters", TIMEOUT)
        .unwrap();
}
