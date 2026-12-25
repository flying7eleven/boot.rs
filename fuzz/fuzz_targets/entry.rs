#![no_main]

use boot_core::{entry::Entry, path::to_efi};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    let Ok(entry) = Entry::parse("fuzz.conf", text) else {
        return;
    };
    for value in entry.initrds.iter().chain([&entry.program]) {
        assert!(!value.is_empty());
        assert_eq!(value.trim(), value);
        assert!(!value.contains('\n'));
        if let Ok(path) = to_efi(value) {
            assert!(path.starts_with('\\') && !path.contains('/'));
            assert!(
                path.split('\\')
                    .skip(1)
                    .all(|name| !matches!(name, "" | "." | ".."))
            );
            assert_eq!(to_efi(&path).as_ref(), Ok(&path));
        }
    }
    assert!(!entry.options.contains('\n'));
});
