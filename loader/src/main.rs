#![no_main]
#![no_std]

extern crate alloc;

mod initrd;
mod linux;

use uefi::{prelude::*, println};

#[entry]
fn main() -> Status {
    println!("boot.rs {}", env!("CARGO_PKG_VERSION"));
    match linux::boot() {
        Ok(()) => Status::SUCCESS,
        Err(error) => {
            println!("error: {error:#}");
            Status::LOAD_ERROR
        }
    }
}
