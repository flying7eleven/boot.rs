mod common;

use common::{boot, boot_with_tpm, expect};
use sha2::{Digest, Sha256};
use xtask::machine::Machine;

const UP: &str = "\x1b[A";
const DOWN: &str = "\x1b[B";
const ENTER: &str = "\r";
const BACKSPACE: &str = "\x08";
const APP: (&str, &[u8]) = (
    "loader/entries/app.conf",
    b"title App\nlinux /test/app.efi\noptions root=/dev/sda1\n",
);
/// Starts the loader again, on a TPM that rejects its records.
const BREAKER: (&str, &[u8]) = (
    "loader/entries/breaker.conf",
    b"title Breaker\nsort-key 0\nefi /test/app.efi\noptions break-tpm\n",
);
const CONFIG: &str = "loader/loader.conf";

const CONFIG_PCR: u32 = 5;
const COMMAND_LINE_PCR: u32 = 12;
const EV_NO_ACTION: u32 = 0x3;
const EV_EVENT_TAG: u32 = 0x6;
const EV_IPL: u32 = 0xd;

/// An entry of the firmware's log of what was recorded in the TPM.
#[derive(Debug)]
struct Event {
    pcr: u32,
    kind: u32,
    digest: Vec<u8>,
    data: Vec<u8>,
}

/// What the test app read from the TPM.
struct Recorded {
    events: Vec<Event>,
    config_pcr: Vec<u8>,
    command_line_pcr: Vec<u8>,
}

impl Recorded {
    fn read(machine: &mut Machine) -> Self {
        expect(machine, &["test-app: pcr 12 ", "\n"]);
        let output = machine.output();
        let values = |prefix: &str| -> Vec<Vec<String>> {
            output
                .lines()
                .filter_map(|line| line.strip_prefix(prefix))
                .map(|values| values.split(' ').map(String::from).collect())
                .collect()
        };
        let pcr = |index: u32| {
            values("test-app: pcr ")
                .iter()
                .find(|values| values[0] == index.to_string())
                .map(|values| bytes(&values[1]))
                .unwrap()
        };
        Self {
            events: values("test-app: event ")
                .iter()
                .map(|values| Event {
                    pcr: values[0].parse().unwrap(),
                    kind: values[1].parse().unwrap(),
                    digest: bytes(&values[2]),
                    data: bytes(&values[3]),
                })
                .collect(),
            config_pcr: pcr(CONFIG_PCR),
            command_line_pcr: pcr(COMMAND_LINE_PCR),
        }
    }

    fn events(&self, pcr: u32, kind: u32) -> Vec<&Event> {
        self.events
            .iter()
            .filter(|event| event.pcr == pcr && event.kind == kind)
            .collect()
    }

    /// The value of a register after all logged events.
    fn replay(&self, pcr: u32) -> Vec<u8> {
        self.events
            .iter()
            .filter(|event| event.pcr == pcr && event.kind != EV_NO_ACTION)
            .fold(vec![0; 32], |value, event| extend(&value, &event.digest))
    }
}

fn bytes(hex: &str) -> Vec<u8> {
    hex.trim()
        .as_bytes()
        .chunks(2)
        .map(|digits| u8::from_str_radix(str::from_utf8(digits).unwrap(), 16))
        .collect::<Result<_, _>>()
        .unwrap_or_else(|_| panic!("the test app printed no hex value but: {hex}"))
}

fn sha256(data: &[u8]) -> Vec<u8> {
    Sha256::digest(data).to_vec()
}

fn extend(value: &[u8], digest: &[u8]) -> Vec<u8> {
    sha256(&[value, digest].concat())
}

/// UTF-16 with a terminating zero.
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn assert_command_line_recorded(recorded: &Recorded, options: &str) {
    let expected = utf16(options);
    let events = recorded.events(COMMAND_LINE_PCR, EV_IPL);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].data, expected);
    assert_eq!(events[0].digest, sha256(&expected));
    assert_eq!(
        recorded.command_line_pcr,
        extend(&[0; 32], &sha256(&expected))
    );
}

#[test]
fn records_the_command_line() {
    let mut machine = boot_with_tpm("tpm-options", &[APP]);
    let recorded = Recorded::read(&mut machine);
    assert_command_line_recorded(&recorded, "root=/dev/sda1");
}

#[test]
fn records_the_edited_command_line() {
    let files = [APP, (CONFIG, &b"timeout menu-force\n"[..])];
    let mut machine = boot_with_tpm("tpm-edited", &files);
    expect(&mut machine, &["> App", "Select"]);
    machine.send("e").unwrap();
    expect(&mut machine, &["Edit the command line"]);
    machine.send(" init=/bin/sh").unwrap();
    machine.send(ENTER).unwrap();
    let recorded = Recorded::read(&mut machine);
    assert_command_line_recorded(&recorded, "root=/dev/sda1 init=/bin/sh");
}

#[test]
fn records_no_emptied_command_line() {
    let entry = (
        "loader/entries/app.conf",
        &b"title App\nefi /test/app.efi\noptions ab\n"[..],
    );
    let files = [entry, (CONFIG, b"timeout menu-force\n")];
    let mut machine = boot_with_tpm("tpm-emptied", &files);
    expect(&mut machine, &["> App", "Select"]);
    machine.send("e").unwrap();
    expect(&mut machine, &["Edit the command line"]);
    machine.send(&BACKSPACE.repeat(2)).unwrap();
    machine.send(ENTER).unwrap();
    expect(&mut machine, &["no command line"]);
    let recorded = Recorded::read(&mut machine);
    assert_eq!(recorded.command_line_pcr, [0; 32]);
}

#[test]
fn records_the_configuration() {
    let config = b"# comment\r\ntimeout 0\n\xff";
    let mut machine = boot_with_tpm("tpm-config", &[APP, (CONFIG, config)]);
    let recorded = Recorded::read(&mut machine);

    let description = utf16("loader.conf");
    let mut expected = 0xf5bc_582a_u32.to_le_bytes().to_vec();
    expected.extend(u32::try_from(description.len()).unwrap().to_le_bytes());
    expected.extend(description);
    let events = recorded.events(CONFIG_PCR, EV_EVENT_TAG);
    assert_eq!(events.len(), 1, "{events:?}");
    assert_eq!(events[0].data, expected);
    assert_eq!(events[0].digest, sha256(config));
    assert_eq!(recorded.config_pcr, recorded.replay(CONFIG_PCR));
}

#[test]
fn records_nothing_that_is_missing() {
    let entry = ("loader/entries/app.conf", &b"efi /test/app.efi\n"[..]);
    let mut machine = boot_with_tpm("tpm-nothing", &[entry]);
    let recorded = Recorded::read(&mut machine);
    assert!(recorded.events(CONFIG_PCR, EV_EVENT_TAG).is_empty());
    assert_eq!(recorded.command_line_pcr, [0; 32]);
}

#[test]
fn boots_the_default_entry_when_recording_fails() {
    let files = [APP, BREAKER, (CONFIG, b"timeout 5\ndefault app.conf\n")];
    let mut machine = boot_with_tpm("tpm-broken-default", &files);
    expect(&mut machine, &["> App", "Booting in"]);
    machine.send(UP).unwrap();
    expect(&mut machine, &["> Breaker"]);
    machine.send(ENTER).unwrap();
    expect(
        &mut machine,
        &[
            "break-tpm",
            "warning: could not record loader.conf in the TPM",
            "test-app: command line [root=/dev/sda1]",
        ],
    );
}

#[test]
fn boots_with_a_warning_when_recording_fails() {
    let files = [APP, BREAKER, (CONFIG, &b"timeout menu-force\n"[..])];
    let mut machine = boot_with_tpm("tpm-broken", &files);
    expect(&mut machine, &["> Breaker", "Select"]);
    assert!(!machine.output().contains("warning"));
    machine.send(ENTER).unwrap();
    expect(
        &mut machine,
        &[
            "break-tpm",
            "> Breaker",
            "Select",
            "warning: could not record loader.conf in the TPM",
        ],
    );
    machine.send(DOWN).unwrap();
    expect(&mut machine, &["> App", "Select"]);
    machine.send(ENTER).unwrap();
    expect(
        &mut machine,
        &[
            "warning: could not record the command line in the TPM",
            "test-app: command line [root=/dev/sda1]",
            "App exited",
            "warning: could not record the command line in the TPM",
            "warning: could not record loader.conf in the TPM",
        ],
    );
}

#[test]
fn boots_silently_without_a_tpm() {
    let mut machine = boot("tpm-none", &[APP, (CONFIG, b"timeout 0\n")]);
    expect(&mut machine, &["test-app: command line [root=/dev/sda1]"]);
    assert!(!machine.output().contains("warning"));
}
