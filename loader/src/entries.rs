use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};

use anyhow::{Context, Error, Result};
use boot_core::{
    config::Config,
    entry::{Entry, ParseError},
};
use uefi::{
    CStr16, cstr16,
    fs::{FileSystem, Path, PathBuf},
};

use crate::{measurement, partition};

pub const DIRECTORY: &CStr16 = cstr16!(r"\loader\entries");
const CONFIG: &CStr16 = cstr16!(r"\loader\loader.conf");

/// Returns the configuration, and whether recording it in the TPM worked.
///
/// Falls back to the defaults, so that a missing or damaged file does not keep
/// the machine from booting.
pub fn config(files: &mut FileSystem) -> (Config, Result<()>) {
    let Ok(content) = files.read(Path::new(CONFIG)) else {
        return (Config::default(), Ok(()));
    };
    let recorded = measurement::record_config(&content);
    (Config::parse(&String::from_utf8_lossy(&content)), recorded)
}

/// Returns the sorted entries, and what is wrong with the broken ones.
pub fn find(files: &mut FileSystem) -> Result<(Vec<Entry>, Vec<Error>)> {
    let could_not_read = || format!("could not read {DIRECTORY}");
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    for file in files
        .read_dir(Path::new(DIRECTORY))
        .with_context(could_not_read)?
    {
        let file = file.with_context(could_not_read)?;
        if file.is_directory() || !Entry::is_entry_name(&file.file_name().to_string()) {
            continue;
        }
        match read(files, file.file_name()) {
            Ok(entry) => entries.push(entry),
            Err(error) => match error.downcast_ref() {
                Some(ParseError::Unsupported | ParseError::OtherArchitecture) => {}
                Some(ParseError::MissingProgram) | None => problems.push(error),
            },
        }
    }
    entries.sort_by(Entry::order);
    Ok((entries, problems))
}

fn read(files: &mut FileSystem, name: &CStr16) -> Result<Entry> {
    let mut path = PathBuf::from(DIRECTORY);
    path.push(Path::new(name));
    let text = String::from_utf8(partition::read(files, path.to_cstr16())?)
        .ok()
        .with_context(|| format!("{path} is not valid UTF-8"))?;
    Entry::parse(&name.to_string(), &text).with_context(|| format!("could not use {path}"))
}
