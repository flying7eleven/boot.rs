//! Starts the loader on a machine whose TPM rejects its records.
//!
//! A TPM that really fails is no substitute: the firmware measures every
//! program before it starts, and refuses to start any if that fails.

use alloc::vec::Vec;
use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicPtr, Ordering},
};

use uefi::{
    Handle, Status,
    boot::{self, LoadImageSource},
    cstr16,
    proto::{
        BootPolicy,
        device_path::{
            DeviceSubType, DeviceType, LoadedImageDevicePath,
            build::{DevicePathBuilder, media::FilePath},
        },
        tcg::v2::Tcg,
    },
};
use uefi_raw::{
    PhysicalAddress,
    protocol::tcg::v2::{Tcg2HashLogExtendEventFlags, Tcg2Protocol},
};

type Record = unsafe extern "efiapi" fn(
    *mut Tcg2Protocol,
    Tcg2HashLogExtendEventFlags,
    PhysicalAddress,
    u64,
    *const c_void,
) -> Status;

/// The function of the firmware that `record` stands in for.
static ORIGINAL: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

pub fn start_loader() -> Status {
    let loader = load_loader();
    let handle = boot::get_handle_for_protocol::<Tcg>().unwrap();
    let mut tcg = boot::open_protocol_exclusive::<Tcg>(handle).unwrap();
    // `Tcg` is a transparent wrapper around the protocol.
    let protocol = ptr::from_mut(&mut *tcg).cast::<Tcg2Protocol>();
    drop(tcg);
    // SAFETY: the firmware never uninstalls the protocol, and nothing else runs
    // while it changes.
    let original = unsafe {
        let original = (*protocol).hash_log_extend_event;
        ORIGINAL.store(original as *mut c_void, Ordering::Relaxed);
        (*protocol).hash_log_extend_event = record;
        original
    };
    let result = boot::start_image(loader);
    // SAFETY: as above. `record` must not be called once this program is gone.
    unsafe { (*protocol).hash_log_extend_event = original };
    result.map_or_else(|error| error.status(), |()| Status::SUCCESS)
}

/// Rejects everything but the programs that the firmware itself records.
unsafe extern "efiapi" fn record(
    this: *mut Tcg2Protocol,
    flags: Tcg2HashLogExtendEventFlags,
    data: PhysicalAddress,
    size: u64,
    event: *const c_void,
) -> Status {
    if !flags.contains(Tcg2HashLogExtendEventFlags::PE_COFF_IMAGE) {
        return Status::DEVICE_ERROR;
    }
    // SAFETY: `start_loader` stored a function of this type, and the arguments
    // are those of the caller.
    unsafe {
        let original =
            core::mem::transmute::<*mut c_void, Record>(ORIGINAL.load(Ordering::Relaxed));
        original(this, flags, data, size, event)
    }
}

fn load_loader() -> Handle {
    let own_path =
        boot::open_protocol_exclusive::<LoadedImageDevicePath>(boot::image_handle()).unwrap();
    let mut buffer = Vec::new();
    let mut builder = DevicePathBuilder::with_vec(&mut buffer);
    for node in own_path.node_iter() {
        if node.full_type() == (DeviceType::MEDIA, DeviceSubType::MEDIA_FILE_PATH) {
            break;
        }
        builder = builder.push(&node).unwrap();
    }
    let path = FilePath {
        path_name: cstr16!(r"\EFI\BOOT\BOOTX64.EFI"),
    };
    let source = LoadImageSource::FromDevicePath {
        device_path: builder.push(&path).unwrap().finalize().unwrap(),
        boot_policy: BootPolicy::ExactMatch,
    };
    boot::load_image(boot::image_handle(), source).unwrap()
}
