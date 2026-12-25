//! Stands in for a kernel and prints what the loader handed over.

#![no_main]
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

use uefi::{
    Guid, boot, guid,
    prelude::*,
    println,
    proto::{
        device_path::{
            DevicePath,
            build::{DevicePathBuilder, media::Vendor},
        },
        loaded_image::LoadedImage,
        media::load_file::LoadFile2,
    },
};

const LINUX_INITRD: Guid = guid!("5568e427-68fc-4f3d-ac74-ca555231cc68");

#[entry]
fn main() -> Status {
    let image = boot::open_protocol_exclusive::<LoadedImage>(boot::image_handle()).unwrap();
    match image.load_options_as_cstr16() {
        Ok(options) => println!("test-app: command line [{options}]"),
        Err(error) => println!("test-app: command line {error:?}"),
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
    println!("test-app: done");
    Status::SUCCESS
}

fn load(mut path: &DevicePath) -> uefi::Result<alloc::boxed::Box<[u8]>> {
    let handle = boot::locate_device_path::<LoadFile2>(&mut path)?;
    boot::open_protocol_exclusive::<LoadFile2>(handle)?.load_file(path)
}
