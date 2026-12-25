use std::{
    env, fs,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use xtask::{
    build::{WORKSPACE_ROOT, uefi_image},
    linux::Linux,
    machine::{self, DEFAULT_BOOT_PATH},
};

fn main() -> Result<()> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    if arguments != ["run"] {
        bail!("usage: cargo xtask run");
    }
    let loader = fs::read(uefi_image("loader")?)?;
    let linux = Linux::build()?;
    let mut disk = vec![(DEFAULT_BOOT_PATH, &loader[..])];
    disk.push(("loader/loader.conf", b"timeout 5\n"));
    disk.extend(linux.files());
    // Lets tests stay clear of a machine that is running in the default directory.
    let directory = env::var_os("XTASK_RUN_DIR").map_or_else(
        || Path::new(WORKSPACE_ROOT).join("target/run"),
        PathBuf::from,
    );
    let error = machine::prepare(&directory, &disk)?.exec();
    Err(error).context("could not run QEMU")
}
