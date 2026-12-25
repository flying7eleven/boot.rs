use std::{env, os::unix::process::CommandExt, path::Path};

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
    let directory = Path::new(WORKSPACE_ROOT).join("target/run");
    let error = machine::command(&directory, &image)?.exec();
    Err(error).context("could not run QEMU")
}
