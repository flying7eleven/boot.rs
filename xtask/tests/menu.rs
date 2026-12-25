mod common;

use std::time::Duration;

use common::{boot, expect};

const CONFIG: &str = "loader/loader.conf";
const DOWN: &str = "\x1b[B";
const ENTER: &str = "\r";

const ONE: (&str, &[u8]) = (
    "loader/entries/app-1.conf",
    b"title One\nlinux /test/app.efi\noptions one\n",
);
const TWO: (&str, &[u8]) = (
    "loader/entries/app-2.conf",
    b"title Two\nlinux /test/app.efi\noptions two\n",
);
const BROKEN: (&str, &[u8]) = (
    "loader/entries/app-3.conf",
    b"title Broken\nlinux /test/missing\n",
);

#[test]
fn boots_the_first_entry_at_once_without_configuration() {
    let mut machine = boot("menu-hidden", &[ONE, TWO]);
    expect(&mut machine, &["boot.rs", "command line [two]"]);
    assert!(!machine.output().contains("> Two"), "{}", machine.output());
}

#[test]
fn boots_the_configured_default() {
    let files = [ONE, TWO, (CONFIG, &b"default app-1*\n"[..])];
    expect(&mut boot("menu-default", &files), &["command line [one]"]);
}

#[test]
fn a_key_during_startup_opens_the_menu() {
    let mut machine = boot("menu-key", &[ONE, TWO]);
    expect(&mut machine, &["BdsDxe: starting"]);
    machine.send("xx").unwrap();
    expect(&mut machine, &["> Two", "Select"]);
}

#[test]
fn boots_after_the_countdown() {
    let files = [ONE, TWO, (CONFIG, &b"timeout 2\n"[..])];
    expect(
        &mut boot("menu-countdown", &files),
        &[
            "> Two",
            "One",
            "Booting in 2 s",
            "Booting in 1 s",
            "command line [two]",
        ],
    );
}

#[test]
fn boots_the_selected_entry() {
    let files = [ONE, TWO, (CONFIG, &b"timeout menu-force\n"[..])];
    let mut machine = boot("menu-select", &files);
    expect(&mut machine, &["> Two", "Select"]);
    machine.send(DOWN).unwrap();
    expect(&mut machine, &["> One", "Select"]);
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [one]"]);
}

#[test]
fn a_key_stops_the_countdown() {
    let files = [ONE, TWO, (CONFIG, &b"timeout 3\n"[..])];
    let mut machine = boot("menu-stop", &files);
    expect(&mut machine, &["Booting in 3 s"]);
    machine.send("x").unwrap();
    expect(&mut machine, &["Select"]);
    machine
        .expect("command line", Duration::from_secs(5))
        .unwrap_err();
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [two]"]);
}

#[test]
fn a_failed_boot_opens_the_menu() {
    let mut machine = boot("menu-failure", &[ONE, BROKEN]);
    expect(
        &mut machine,
        &["> Broken", "Select", r"error: could not load \test\missing"],
    );
    machine.send(DOWN).unwrap();
    expect(&mut machine, &["> One", "Select"]);
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [one]"]);
}

#[test]
fn a_program_that_exits_returns_to_the_menu() {
    let mut machine = boot("menu-exit", &[ONE]);
    expect(&mut machine, &["command line [one]", "> One", "One exited"]);
}

#[test]
fn a_disabled_menu_leaves_failures_to_the_firmware() {
    let files = [ONE, BROKEN, (CONFIG, &b"timeout menu-disabled\n"[..])];
    let mut machine = boot("menu-disabled", &files);
    expect(
        &mut machine,
        &[
            r"error: could not load \test\missing",
            "BdsDxe: failed to start",
        ],
    );
    assert!(!machine.output().contains("> Broken"));
}

#[test]
fn reports_broken_entries_and_hides_unsupported_ones() {
    let files: [(&str, &[u8]); 5] = [
        ONE,
        ("loader/entries/no-kernel.conf", b"title Useless\n"),
        ("loader/entries/image.conf", b"title Unified\nuki /w.efi\n"),
        ("loader/entries/notes.txt", b"title Notes\nlinux /x\n"),
        (CONFIG, b"timeout menu-force\n"),
    ];
    let mut machine = boot("menu-broken", &files);
    expect(
        &mut machine,
        &[
            "> One",
            "Select",
            r"error: could not use \loader\entries\no-kernel.conf: the entry has neither a linux nor an efi key",
        ],
    );
    for hidden in ["Unified", "Notes", "Useless"] {
        assert!(!machine.output().contains(hidden), "{hidden}");
    }
}

#[test]
fn shows_titles_the_console_cannot_print() {
    let entry = "title Arch \u{1f600}\nlinux /test/app.efi\n";
    let files = [
        ("loader/entries/a.conf", entry.as_bytes()),
        (CONFIG, b"timeout menu-force\n"),
    ];
    expect(&mut boot("menu-emoji", &files), &["> Arch ?"]);
}

#[test]
fn scrolls_to_the_selected_entry() {
    let entries: Vec<_> = (0..200)
        .map(|n| {
            (
                format!("loader/entries/e-{n}.conf"),
                format!("title Entry {n}.\nlinux /test/app.efi\n"),
            )
        })
        .collect();
    let mut files: Vec<(&str, &[u8])> = entries
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_bytes()))
        .collect();
    files.push((CONFIG, b"timeout menu-force\ndefault e-0.conf\n"));
    let mut machine = boot("menu-scroll", &files);
    expect(&mut machine, &["Entry 1.", "> Entry 0.", "Select"]);
    assert!(!machine.output().contains("Entry 199."));
}

#[test]
fn reports_an_empty_entry_directory() {
    let files: [(&str, &[u8]); 1] = [("loader/entries/readme", b"")];
    expect(
        &mut boot("menu-empty", &files),
        &[r"error: there are no boot entries in \loader\entries"],
    );
}

#[test]
fn a_failed_boot_does_not_hide_broken_entries() {
    let files = [ONE, BROKEN, ("loader/entries/no-kernel.conf", &b""[..])];
    expect(
        &mut boot("menu-failure-and-broken", &files),
        &[
            "> Broken",
            r"error: could not load \test\missing",
            r"error: could not use \loader\entries\no-kernel.conf",
        ],
    );
}

#[test]
fn starts_efi_programs_and_returns_to_the_menu() {
    let files: [(&str, &[u8]); 2] = [
        (
            "loader/entries/tool.conf",
            b"title Tool\nefi /test/app.efi\noptions one\n",
        ),
        (CONFIG, b"timeout menu-force\n"),
    ];
    let mut machine = boot("menu-efi", &files);
    for _ in 0..2 {
        expect(&mut machine, &["> Tool", "Select"]);
        machine.send(ENTER).unwrap();
        expect(
            &mut machine,
            &["command line [one]", "> Tool", "Tool exited"],
        );
        machine.send(DOWN).unwrap();
    }
}

#[test]
fn passes_no_command_line_without_options() {
    let files: [(&str, &[u8]); 1] = [("loader/entries/tool.conf", b"efi /test/app.efi\n")];
    expect(&mut boot("menu-efi-bare", &files), &["no command line"]);
}
