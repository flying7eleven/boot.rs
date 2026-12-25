use alloc::{format, vec::Vec};

use anyhow::{Context, Result};
use uefi::{
    CStr16, boot,
    fs::{FileSystem, Path},
};

/// Opens the partition this loader was started from.
pub fn open() -> Result<FileSystem> {
    let files = boot::get_image_file_system(boot::image_handle())
        .context("could not open the boot partition")?;
    Ok(FileSystem::new(files))
}

pub fn read(files: &mut FileSystem, path: &CStr16) -> Result<Vec<u8>> {
    files
        .read(Path::new(path))
        .with_context(|| format!("could not read {path}"))
}
