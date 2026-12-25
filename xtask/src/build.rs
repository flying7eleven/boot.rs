use std::{
    env,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};

pub const WORKSPACE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// Builds a package for UEFI and returns the path of its image.
pub fn uefi_image(package: &str) -> Result<PathBuf> {
    build(package, "x86_64-unknown-uefi").map(|path| path.with_extension("efi"))
}

/// Builds a package as a Linux program that needs no other files.
pub fn static_program(package: &str) -> Result<PathBuf> {
    build(package, "x86_64-unknown-linux-musl")
}

fn build(package: &str, target: &str) -> Result<PathBuf> {
    let target_dir = Path::new(WORKSPACE_ROOT).join("target");
    let cargo = env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .current_dir(WORKSPACE_ROOT)
        .args(["build", "--package", package, "--target", target])
        .arg("--target-dir")
        .arg(&target_dir)
        .status()
        .context("could not run cargo")?;
    ensure!(status.success(), "building {package} failed: {status}");
    Ok(target_dir.join(target).join("debug").join(package))
}

/// Relative paths of the user start at the workspace root, because `cargo test`
/// and `cargo xtask` run in different directories.
pub(crate) fn from_root(path: &Path) -> PathBuf {
    Path::new(WORKSPACE_ROOT).join(path)
}
