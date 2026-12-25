mod common;

use common::{boot, expect};
use xtask::machine::Machine;

const LEFT: &str = "\x1b[D";
const BACKSPACE: &str = "\x08";
const ESCAPE: &str = "\x1b";
const ENTER: &str = "\r";

/// Opens the editor for an entry with the given lines.
fn edit(name: &str, entry: &str) -> Machine {
    let entry = ["title App\nlinux /test/app.efi\n", entry].concat();
    let files: [(&str, &[u8]); 2] = [
        ("loader/entries/app.conf", entry.as_bytes()),
        ("loader/loader.conf", b"timeout 30\n"),
    ];
    let mut machine = boot(name, &files);
    expect(&mut machine, &["> App", "Booting in"]);
    machine.send("e").unwrap();
    expect(&mut machine, &["Edit the command line of App"]);
    machine
}

#[test]
fn changes_the_command_line_for_one_boot() {
    let mut machine = edit("edit-once", "options one\n");
    expect(&mut machine, &["one"]);
    machine.send(" two").unwrap();
    expect(&mut machine, &["one two"]);
    machine.send(ENTER).unwrap();
    expect(
        &mut machine,
        &["command line [one two]", "> App", "edit with e"],
    );
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [one]"]);
}

#[test]
fn escape_discards_the_change() {
    let mut machine = edit("edit-escape", "options one\n");
    machine.send("x").unwrap();
    expect(&mut machine, &["onex"]);
    machine.send(ESCAPE).unwrap();
    expect(&mut machine, &["> App", "edit with e"]);
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [one]"]);
}

#[test]
fn edits_inside_the_line() {
    let mut machine = edit("edit-inside", "options one\n");
    machine.send(LEFT).unwrap();
    machine.send(BACKSPACE).unwrap();
    machine.send("X").unwrap();
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [oXe]"]);
}

#[test]
fn starts_empty_without_options() {
    let mut machine = edit("edit-empty", "");
    machine.send("debug").unwrap();
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["command line [debug]"]);
}

#[test]
fn keeps_lines_that_are_longer_than_the_screen() {
    let options = "0123456789".repeat(100);
    let mut machine = edit("edit-long", &format!("options {options}\n"));
    machine.send("z").unwrap();
    machine.send(ENTER).unwrap();
    expect(&mut machine, &[&format!("command line [{options}z]")]);
}
