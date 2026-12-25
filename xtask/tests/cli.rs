use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

use xtask::{
    build::{static_program, uefi_image},
    console::Console,
    firmware::Firmware,
};

const XTASK: &str = env!("CARGO_BIN_EXE_xtask");
const TEMPORARY: &str = env!("CARGO_TARGET_TMPDIR");

fn assert_run_boots(name: &str, environment: &[(&str, &Path)]) {
    // Keeps the build out of the timeout below.
    uefi_image("loader").unwrap();
    static_program("init").unwrap();
    let mut child = Command::new(XTASK)
        .arg("run")
        .env("XTASK_RUN_DIR", Path::new(TEMPORARY).join(name))
        .envs(environment.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut console = Console::new(child.stdout.take().unwrap());
    let result = console.expect("init: message", Duration::from_mins(1));
    child.kill().unwrap();
    child.wait().unwrap();
    result.unwrap();
}

#[test]
fn run_boots_linux_on_the_terminal() {
    assert_run_boots("run", &[]);
    assert!(Path::new(TEMPORARY).join("run/esp").is_dir());
}

#[test]
fn run_accepts_read_only_firmware_files() {
    let firmware = Firmware::locate().unwrap();
    let directory = Path::new(TEMPORARY).join("read-only-firmware");
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    let copy = |from: &Path, name: &str| {
        let to = directory.join(name);
        fs::copy(from, &to).unwrap();
        let mut permissions = fs::metadata(&to).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&to, permissions).unwrap();
        to
    };
    let code = copy(&firmware.code, "code.fd");
    let vars = copy(&firmware.vars, "vars.fd");
    assert_run_boots(
        "run-read-only",
        &[("OVMF_CODE", &code), ("OVMF_VARS", &vars)],
    );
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
