#![no_main]

use std::cmp::Ordering;

use boot_core::{entry::Entry, menu::labels};
use libfuzzer_sys::fuzz_target;

// Sorting may panic unless the order is a total one.
fuzz_target!(|input: [(&str, Option<(&str, &str, &str)>); 3]| {
    let entries = input.map(|(id, sort)| Entry {
        id: id.into(),
        sort_key: sort.map(|(key, _, _)| key.into()),
        machine_id: sort.map(|(_, machine, _)| machine.into()),
        version: sort.map(|(_, _, version)| version.into()),
        ..Entry::default()
    });
    for a in &entries {
        for b in &entries {
            let order = a.order(b);
            assert_eq!(order, b.order(a).reverse());
            for c in &entries {
                if order != Ordering::Greater && b.order(c) != Ordering::Greater {
                    assert_ne!(a.order(c), Ordering::Greater, "{a:?} {b:?} {c:?}");
                }
            }
        }
    }
    assert_eq!(labels(&entries).len(), entries.len());
});
