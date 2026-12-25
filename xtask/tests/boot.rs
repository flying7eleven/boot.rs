use std::{path::Path, time::Duration};

use xtask::{build::uefi_image, machine::Machine};

const TIMEOUT: Duration = Duration::from_mins(1);

#[test]
fn loader_greets_on_the_console() {
    let image = uefi_image("loader").unwrap();
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("greeting");
    let mut machine = Machine::boot(&directory, &image).unwrap();
    machine
        .expect(concat!("boot.rs ", env!("CARGO_PKG_VERSION")), TIMEOUT)
        .unwrap();
}
