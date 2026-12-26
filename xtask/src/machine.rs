use std::{
    borrow::Cow,
    fs,
    io::{self, Write},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result};

use crate::{
    console::Console,
    firmware::Firmware,
    tpm::{self, Tpm},
};

/// Where firmware looks for a boot program on a disk it has no boot option for.
pub const DEFAULT_BOOT_PATH: &str = "EFI/BOOT/BOOTX64.EFI";

const QEMU: &str = "qemu-system-x86_64";

/// A running virtual machine, stopped when dropped.
pub struct Machine {
    child: Child,
    console: Console,
    _tpm: Option<Tpm>,
}

impl Machine {
    /// Boots from a disk with `files`. `directory` is replaced and holds the
    /// files of the machine.
    pub fn boot(directory: &Path, files: &[(&str, &[u8])]) -> Result<Self> {
        Self::run(prepare(directory, files)?, None)
    }

    /// Like `boot`, on a machine that has a new TPM.
    pub fn boot_with_tpm(directory: &Path, files: &[(&str, &[u8])]) -> Result<Self> {
        let mut command = prepare(directory, files)?;
        command.args(tpm::QEMU_ARGUMENTS);
        Self::run(command, Some(Tpm::start(directory)?))
    }

    fn run(mut command: Command, tpm: Option<Tpm>) -> Result<Self> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not run {QEMU}"))?;
        let output = child.stdout.take().context("QEMU has no stdout")?;
        Ok(Self {
            child,
            console: Console::new(output),
            _tpm: tpm,
        })
    }

    pub fn expect(&mut self, marker: &str, timeout: Duration) -> Result<()> {
        self.console.expect(marker, timeout)
    }

    /// Everything received from the machine, at least up to the last expected
    /// marker.
    #[must_use]
    pub fn output(&self) -> Cow<'_, str> {
        self.console.text()
    }

    /// Types on the serial console.
    pub fn send(&mut self, keys: &str) -> Result<()> {
        let mut input = self.child.stdin.as_ref().context("QEMU has no stdin")?;
        input.write_all(keys.as_bytes())?;
        Ok(())
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Replaces `directory` with a machine that has `files`, given as path and
/// content, on its disk. Returns the QEMU command that starts it.
pub fn prepare(directory: &Path, files: &[(&str, &[u8])]) -> Result<Command> {
    let firmware = Firmware::locate()?;
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(error).with_context(|| format!("could not clear {}", directory.display()));
        }
        _ => {}
    }
    for (path, content) in files {
        write(&directory.join("esp").join(path), content)?;
    }
    // Unlike a plain copy, this drops a read-only flag. QEMU writes to vars.fd.
    for (from, to) in [(&firmware.code, "code.fd"), (&firmware.vars, "vars.fd")] {
        let content =
            fs::read(from).with_context(|| format!("could not read {}", from.display()))?;
        write(&directory.join(to), &content)?;
    }

    // Relative paths, because QEMU gives commas and colons in paths a meaning.
    let mut command = Command::new(QEMU);
    command
        .current_dir(directory)
        .args(["-nodefaults", "-no-reboot", "-display", "none"])
        // With the interrupt controller of KVM, the firmware sometimes hangs
        // when the machine has a TPM.
        .args(["-machine", "q35"])
        .args(["-accel", "kvm,kernel-irqchip=split", "-accel", "tcg"])
        .args(["-m", "512M"])
        .args(["-serial", "mon:stdio"])
        .args(["-drive", "if=pflash,format=raw,readonly=on,file=code.fd"])
        .args(["-drive", "if=pflash,format=raw,file=vars.fd"])
        // With the default SATA disk, the firmware sometimes waits forever before it
        // looks for a boot program, mostly when several machines start at once.
        .args(["-drive", "if=virtio,format=raw,file=fat:rw:esp"]);
    Ok(command)
}

fn write(path: &Path, content: &[u8]) -> Result<()> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, content))
        .with_context(|| format!("could not write {}", path.display()))
}
