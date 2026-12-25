use alloc::{boxed::Box, vec::Vec};
use core::ffi::c_void;

use anyhow::{Context, Result};
use boot_core::initrd::Initrd;
use uefi::{
    Guid, Identify, boot, guid,
    prelude::*,
    proto::device_path::{
        DevicePath,
        build::{DevicePathBuilder, media::Vendor},
    },
};
use uefi_raw::{
    Boolean,
    protocol::{device_path::DevicePathProtocol, media::LoadFile2Protocol},
};

/// `LINUX_EFI_INITRD_MEDIA_GUID`, under which the kernel looks for its initrd.
const LINUX_INITRD: Guid = guid!("5568e427-68fc-4f3d-ac74-ca555231cc68");

#[repr(C)]
struct Provider {
    /// Must stay first: the firmware interface passes a pointer to this field,
    /// which `load_file` uses as a pointer to the whole provider.
    protocol: LoadFile2Protocol,
    initrd: Initrd,
    device_path: Vec<u8>,
}

impl Provider {
    fn interfaces(&self) -> [(&'static Guid, *const c_void); 2] {
        [
            (&DevicePath::GUID, self.device_path.as_ptr().cast()),
            (&LoadFile2Protocol::GUID, (&raw const *self).cast()),
        ]
    }
}

/// Offers an initrd to the kernel until dropped.
pub struct Registration {
    handle: Handle,
    provider: *mut Provider,
}

impl Registration {
    pub fn new(initrd: Initrd) -> Result<Self> {
        let mut device_path = Vec::new();
        DevicePathBuilder::with_vec(&mut device_path)
            .push(&Vendor {
                vendor_guid: LINUX_INITRD,
                vendor_defined_data: &[],
            })?
            .finalize()?;
        let provider = Box::into_raw(Box::new(Provider {
            protocol: LoadFile2Protocol { load_file },
            initrd,
            device_path,
        }));
        // SAFETY: the interfaces match their GUIDs and stay allocated until
        // they are uninstalled.
        let installed =
            unsafe { boot::install_multiple_protocol_interfaces(None, &(*provider).interfaces()) };
        match installed {
            Ok(handle) => Ok(Self { handle, provider }),
            Err(error) => {
                // SAFETY: a failed installation leaves no interface behind.
                drop(unsafe { Box::from_raw(provider) });
                Err(error).context("could not offer the initrd")
            }
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        // SAFETY: these are the interfaces installed by `new`, and the started
        // program, their only user, has returned.
        let uninstalled = unsafe {
            boot::uninstall_multiple_protocol_interfaces(
                self.handle,
                &(*self.provider).interfaces(),
            )
        };
        // Memory the firmware still refers to must not be freed.
        if uninstalled.is_ok() {
            // SAFETY: `new` allocated the provider and nothing refers to it.
            drop(unsafe { Box::from_raw(self.provider) });
        }
    }
}

unsafe extern "efiapi" fn load_file(
    this: *mut LoadFile2Protocol,
    file_path: *const DevicePathProtocol,
    boot_policy: Boolean,
    buffer_size: *mut usize,
    buffer: *mut c_void,
) -> Status {
    if this.is_null() || file_path.is_null() || buffer_size.is_null() {
        return Status::INVALID_PARAMETER;
    }
    if bool::from(boot_policy) {
        return Status::UNSUPPORTED;
    }
    // SAFETY: the protocol is the first field of an installed `Provider`.
    let initrd = unsafe { &(*this.cast::<Provider>()).initrd };
    let size = initrd.size();
    // SAFETY: the caller passes a valid pointer to the size of its buffer.
    let available = unsafe { buffer_size.replace(size) };
    if buffer.is_null() || available < size {
        return Status::BUFFER_TOO_SMALL;
    }
    let mut target = buffer.cast::<u8>();
    for part in initrd.parts() {
        // SAFETY: the buffer has room for all parts, whose lengths add up to
        // `size`, and does not overlap with memory of this loader.
        unsafe {
            target.copy_from_nonoverlapping(part.as_ptr(), part.len());
            target = target.add(part.len());
        }
    }
    Status::SUCCESS
}
