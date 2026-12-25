use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};

const TARGET: &str = "x86_64-unknown-uefi";

pub const WORKSPACE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Builds a package for UEFI and returns the path of its image.
pub fn uefi_image(package: &str) -> Result<PathBuf> {
    let target_dir = Path::new(WORKSPACE_ROOT).join("target");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(WORKSPACE_ROOT)
        .args(["build", "--package", package, "--target", TARGET])
        .arg("--target-dir")
        .arg(&target_dir)
        .status()
        .context("could not run cargo")?;
    ensure!(status.success(), "building {package} failed: {status}");
    Ok(target_dir
        .join(TARGET)
        .join("debug")
        .join(package)
        .with_extension("efi"))
}
