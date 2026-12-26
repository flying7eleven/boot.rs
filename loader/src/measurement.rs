//! Records in the TPM what decides about the boot, in the same way as
//! systemd-boot, so that tools which know its events understand these too.

use alloc::vec::Vec;

use anyhow::{Context, Result};
use uefi::{
    CStr16, boot, cstr16,
    proto::tcg::{
        EventType, PcrIndex,
        v2::{HashLogExtendEventFlags, PcrEventInputs, Tcg},
    },
};

const CONFIG_PCR: PcrIndex = PcrIndex(5);
const COMMAND_LINE_PCR: PcrIndex = PcrIndex(12);

/// Tells the event of `loader.conf` from other tagged events.
const CONFIG_TAG: u32 = 0xf5bc_582a;
const CONFIG_DESCRIPTION: &CStr16 = cstr16!("loader.conf");

pub fn record_config(content: &[u8]) -> Result<()> {
    let description = CONFIG_DESCRIPTION.as_bytes();
    let mut event = Vec::new();
    event.extend(CONFIG_TAG.to_le_bytes());
    event.extend(u32::try_from(description.len())?.to_le_bytes());
    event.extend(description);
    record(CONFIG_PCR, EventType::EVENT_TAG, &event, content)
        .context("could not record loader.conf in the TPM")
}

pub fn record_command_line(options: &CStr16) -> Result<()> {
    let options = options.as_bytes();
    record(COMMAND_LINE_PCR, EventType::IPL, options, options)
        .context("could not record the command line in the TPM")
}

/// Extends a register by the hash of `data` and logs `event`. Does nothing
/// without a TPM.
fn record(pcr: PcrIndex, kind: EventType, event: &[u8], data: &[u8]) -> Result<()> {
    let Ok(handle) = boot::get_handle_for_protocol::<Tcg>() else {
        return Ok(());
    };
    let mut tcg = boot::open_protocol_exclusive::<Tcg>(handle)?;
    if !tcg.get_capability()?.tpm_present() {
        return Ok(());
    }
    let event = PcrEventInputs::new_in_box(pcr, kind, event)?;
    tcg.hash_log_extend_event(HashLogExtendEventFlags::empty(), data, &event)?;
    Ok(())
}
