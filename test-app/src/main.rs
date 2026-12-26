//! Stands in for a kernel and prints what the loader handed over.

#![no_main]
#![no_std]

extern crate alloc;

mod fault;
mod tpm;

use alloc::vec::Vec;

use uefi::{
    Guid, boot, cstr16, guid,
    prelude::*,
    println,
    proto::{
        device_path::{
            DevicePath,
            build::{DevicePathBuilder, media::Vendor},
        },
        loaded_image::{LoadOptionsError, LoadedImage},
        media::load_file::LoadFile2,
    },
};

const LINUX_INITRD: Guid = guid!("5568e427-68fc-4f3d-ac74-ca555231cc68");

#[entry]
fn main() -> Status {
    let image = boot::open_protocol_exclusive::<LoadedImage>(boot::image_handle()).unwrap();
    let options = match image.load_options_as_cstr16() {
        Err(LoadOptionsError::NotSet) => {
            println!("test-app: no command line");
            cstr16!("")
        }
        options => {
            let options = options.unwrap();
            println!("test-app: command line [{options}]");
            options
        }
    };
    if options == cstr16!("break-tpm") {
        return fault::start_loader();
    }

    let mut buffer = Vec::new();
    let path = DevicePathBuilder::with_vec(&mut buffer)
        .push(&Vendor {
            vendor_guid: LINUX_INITRD,
            vendor_defined_data: &[],
        })
        .unwrap()
        .finalize()
        .unwrap();
    match load(path) {
        Ok(initrd) => println!("test-app: initrd [{}]", initrd.escape_ascii()),
        Err(error) => println!("test-app: initrd {}", error.status()),
    }
    tpm::print();
    if options == cstr16!("fail") {
        Status::ABORTED
    } else {
        Status::SUCCESS
    }
}

fn load(mut path: &DevicePath) -> uefi::Result<alloc::boxed::Box<[u8]>> {
    let handle = boot::locate_device_path::<LoadFile2>(&mut path)?;
    boot::open_protocol_exclusive::<LoadFile2>(handle)?.load_file(path)
}
