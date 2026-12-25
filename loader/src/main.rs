#![no_main]
#![no_std]

use uefi::prelude::*;

#[entry]
fn main() -> Status {
    uefi::println!("boot.rs {}", env!("CARGO_PKG_VERSION"));
    Status::SUCCESS
}
