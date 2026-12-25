#![no_main]

use boot_core::{config::Config, entry::Entry, text::printable};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (&str, &str)| {
    let (text, id) = input;
    let entries = ["other.conf", id].map(|id| Entry::parse(id, "linux /l").unwrap());
    assert!(Config::parse(text).default_entry(&entries) < entries.len());
    assert_eq!(printable(text).chars().count(), text.chars().count());
});
