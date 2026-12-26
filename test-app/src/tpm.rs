use alloc::{format, string::String};

use uefi::{
    boot, println,
    proto::tcg::{AlgorithmId, PcrIndex, v2::Tcg},
};

/// The registers a boot loader records into.
const PCRS: [u8; 2] = [5, 12];

const PCR_READ_DIGEST: core::ops::Range<usize> = 30..62;

/// Prints the event log and the value of some registers, if there is a TPM.
pub fn print() {
    let Ok(handle) = boot::get_handle_for_protocol::<Tcg>() else {
        return;
    };
    let mut tcg = boot::open_protocol_exclusive::<Tcg>(handle).unwrap();
    if !tcg.get_capability().unwrap().tpm_present() {
        return;
    }
    for event in tcg.get_event_log_v2().unwrap().iter() {
        let PcrIndex(pcr) = event.pcr_index();
        if !PCRS.iter().any(|&index| u32::from(index) == pcr) {
            continue;
        }
        let digests = event.digests();
        let digest = digests
            .into_iter()
            .find(|(algorithm, _)| *algorithm == AlgorithmId::SHA256)
            .map(|(_, digest)| hex(digest))
            .unwrap();
        println!(
            "test-app: event {pcr} {} {digest} {}",
            event.event_type().0,
            hex(event.event_data())
        );
    }
    for pcr in PCRS {
        match read(&mut tcg, pcr) {
            Some(value) => println!("test-app: pcr {pcr} {value}"),
            None => println!("test-app: pcr {pcr} cannot be read"),
        }
    }
}

/// Sends a `TPM2_PCR_Read` command for the SHA-256 value of a register.
fn read(tcg: &mut Tcg, pcr: u8) -> Option<String> {
    let mut command = [
        0x80, 0x01, // no session
        0, 0, 0, 20, // size
        0, 0, 0x01, 0x7e, // TPM2_PCR_Read
        0, 0, 0, 1, // one bank
        0, 0x0b, // SHA-256
        3, 0, 0, 0, // register bitmap
    ];
    command[17 + usize::from(pcr / 8)] = 1 << (pcr % 8);
    let mut response = [0; 128];
    tcg.submit_command(&command, &mut response).ok()?;
    let succeeded = response[6..10] == [0; 4];
    succeeded.then(|| hex(&response[PCR_READ_DIGEST]))
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"))
}
