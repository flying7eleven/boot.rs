#![no_main]
#![no_std]

extern crate alloc;

mod console;
mod editor;
mod entries;
mod events;
mod initrd;
mod keyboard;
mod measurement;
mod menu;
mod partition;
mod program;

use alloc::{format, string::String, vec::Vec};

use anyhow::{Error, Result, ensure};
use boot_core::{config::Timeout, menu::labels};
use uefi::prelude::*;

use crate::console::print_line;

const GREETING: &str = concat!("boot.rs ", env!("CARGO_PKG_VERSION"));

#[entry]
fn main() -> Status {
    print_line(GREETING);
    match run() {
        Ok(()) => Status::SUCCESS,
        Err(error) => {
            print_line(&describe(&error));
            Status::LOAD_ERROR
        }
    }
}

/// Boots entries until one takes over the machine. Only returns if the user
/// cannot choose another one.
fn run() -> Result<()> {
    let mut files = partition::open()?;
    let (config, recorded) = entries::config(&mut files);
    let (entries, problems) = entries::find(&mut files)?;
    drop(files);

    let problems: Vec<String> = recorded
        .err()
        .iter()
        .map(describe_warning)
        .chain(problems.iter().map(describe))
        .collect();
    for problem in &problems {
        print_line(problem);
    }
    ensure!(
        !entries.is_empty(),
        "there are no boot entries in {}",
        entries::DIRECTORY
    );

    let labels = labels(&entries);
    let mut selected = config.default_entry(&entries);
    let (mut show_menu, mut countdown) = match config.timeout {
        Timeout::Disabled => {
            let entry = &entries[selected];
            return program::start(entry, &entry.options, &mut Vec::new());
        }
        Timeout::Hidden => (menu::is_requested(), None),
        Timeout::Seconds(seconds) => (true, Some(seconds)),
        Timeout::Never => (true, None),
    };
    let mut messages = problems.clone();
    loop {
        let options;
        (selected, options) = if show_menu {
            menu::choose(
                &entries,
                &labels,
                selected,
                countdown,
                config.editor,
                &messages,
            )?
        } else {
            (selected, entries[selected].options.clone())
        };
        let mut warnings = Vec::new();
        let result = match program::start(&entries[selected], &options, &mut warnings) {
            Ok(()) => format!("{} exited", labels[selected]),
            Err(error) => describe(&error),
        };
        messages = [&[result], &warnings[..], &problems[..]].concat();
        (show_menu, countdown) = (true, None);
    }
}

fn describe(error: &Error) -> String {
    format!("error: {error:#}")
}

/// Describes an error that does not keep an entry from booting.
fn describe_warning(error: &Error) -> String {
    format!("warning: {error:#}")
}
