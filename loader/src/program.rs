use alloc::{format, string::String, vec::Vec};

use anyhow::{Context, Result};
use boot_core::{entry::Entry, initrd::Initrd, path};
use uefi::{
    CStr16, CString16,
    boot::{self, LoadImageSource},
    prelude::*,
    proto::{
        BootPolicy,
        device_path::{
            DeviceSubType, DeviceType, LoadedImageDevicePath,
            build::{DevicePathBuilder, media::FilePath},
        },
        loaded_image::LoadedImage,
    },
};

use crate::{console::print_line, describe_warning, initrd::Registration, measurement, partition};

/// Starts the program of a boot entry with the command line `options`. Only
/// returns if that fails or the program exits. Prints warnings, and adds them to
/// `warnings` because the program may clear the screen.
pub fn start(entry: &Entry, options: &str, warnings: &mut Vec<String>) -> Result<()> {
    let mut files = partition::open()?;
    let program = efi_path(&entry.program)?;
    let options =
        CString16::try_from(options).context("the options contain unsupported characters")?;
    let initrds = entry
        .initrds
        .iter()
        .map(|initrd| partition::read(&mut files, &efi_path(initrd)?))
        .collect::<Result<Vec<_>>>()?;
    drop(files);

    // The kernel refuses to boot with an initrd of size zero.
    let initrd = Initrd::new(initrds);
    let _registration = (initrd.size() > 0)
        .then(|| Registration::new(initrd))
        .transpose()?;
    let options_size = u32::try_from(options.num_bytes()).context("the options are too long")?;

    let image = load(&program).with_context(|| format!("could not load {program}"))?;
    // Programs may tell an empty command line from none.
    if !options.is_empty() {
        // SAFETY: `options` lives until the started image has returned.
        unsafe {
            boot::open_protocol_exclusive::<LoadedImage>(image)?
                .set_load_options(options.as_ptr().cast(), options_size);
        }
        if let Err(error) = measurement::record_command_line(&options) {
            let warning = describe_warning(&error);
            print_line(&warning);
            warnings.push(warning);
        }
    }
    boot::start_image(image).with_context(|| format!("{program} failed"))
}

fn efi_path(path: &str) -> Result<CString16> {
    let converted = path::to_efi(path).with_context(|| String::from(path))?;
    CString16::try_from(converted.as_str())
        .with_context(|| format!("{path}: the path contains unsupported characters"))
}

/// Loads a program from the partition this loader was started from.
///
/// The firmware reads the file itself, so that its own measurement and
/// signature checks cover what is started.
fn load(path: &CStr16) -> Result<Handle> {
    let own_path = boot::open_protocol_exclusive::<LoadedImageDevicePath>(boot::image_handle())?;
    let mut buffer = Vec::new();
    let mut builder = DevicePathBuilder::with_vec(&mut buffer);
    for node in own_path.node_iter() {
        if node.full_type() == (DeviceType::MEDIA, DeviceSubType::MEDIA_FILE_PATH) {
            break;
        }
        builder = builder.push(&node)?;
    }
    let device_path = builder.push(&FilePath { path_name: path })?.finalize()?;
    let source = LoadImageSource::FromDevicePath {
        device_path,
        boot_policy: BootPolicy::ExactMatch,
    };
    Ok(boot::load_image(boot::image_handle(), source)?)
}
