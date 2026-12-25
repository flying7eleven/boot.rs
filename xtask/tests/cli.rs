use std::{
    process::{Command, Stdio},
    time::Duration,
};

use xtask::console::Console;

const XTASK: &str = env!("CARGO_BIN_EXE_xtask");

#[test]
fn run_boots_the_loader_on_the_terminal() {
    let mut child = Command::new(XTASK)
        .arg("run")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut console = Console::new(child.stdout.take().unwrap());
    let result = console.expect("boot.rs ", Duration::from_mins(1));
    child.kill().unwrap();
    child.wait().unwrap();
    result.unwrap();
}

#[test]
fn anything_else_fails_with_the_usage() {
    for arguments in [&[][..], &["walk"], &["run", "extra"]] {
        let output = Command::new(XTASK).args(arguments).output().unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success(), "{arguments:?}");
        assert!(stderr.contains("usage: cargo xtask run"), "{stderr}");
    }
}
