use std::{
    env,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use xtask::{
    build::{WORKSPACE_ROOT, uefi_image},
    machine,
};

fn main() -> Result<()> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    if arguments != ["run"] {
        bail!("usage: cargo xtask run");
    }
    let image = uefi_image("loader")?;
    // Lets tests stay clear of a machine that is running in the default directory.
    let directory = env::var_os("XTASK_RUN_DIR").map_or_else(
        || Path::new(WORKSPACE_ROOT).join("target/run"),
        PathBuf::from,
    );
    let error = machine::prepare(&directory, &image)?.exec();
    Err(error).context("could not run QEMU")
}
