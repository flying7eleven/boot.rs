use std::{
    fs, io,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use anyhow::{Context, Result};

use crate::{console::Console, firmware::Firmware};

const QEMU: &str = "qemu-system-x86_64";

/// A running virtual machine, stopped when dropped.
pub struct Machine {
    child: Child,
    console: Console,
}

impl Machine {
    /// Boots `image` as the default boot program of an otherwise empty disk.
    /// `directory` is replaced and holds the files of the machine.
    pub fn boot(directory: &Path, image: &Path) -> Result<Self> {
        let mut child = prepare(directory, image)?
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .with_context(|| format!("could not run {QEMU}"))?;
        let output = child.stdout.take().context("QEMU has no stdout")?;
        Ok(Self {
            child,
            console: Console::new(output),
        })
    }

    pub fn expect(&mut self, marker: &str, timeout: Duration) -> Result<()> {
        self.console.expect(marker, timeout)
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Replaces `directory` with the files of a machine that boots `image`, and
/// returns the QEMU command that starts it.
pub fn prepare(directory: &Path, image: &Path) -> Result<Command> {
    let firmware = Firmware::locate()?;
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(error).with_context(|| format!("could not clear {}", directory.display()));
        }
        _ => {}
    }
    let boot = directory.join("esp/EFI/BOOT");
    fs::create_dir_all(&boot).with_context(|| format!("could not create {}", boot.display()))?;
    for (from, to) in [
        (image, boot.join("BOOTX64.EFI")),
        (&firmware.code, directory.join("code.fd")),
        (&firmware.vars, directory.join("vars.fd")),
    ] {
        // Unlike fs::copy, this drops a read-only flag. QEMU writes to vars.fd.
        fs::read(from)
            .and_then(|content| fs::write(&to, content))
            .with_context(|| format!("could not copy {} to {}", from.display(), to.display()))?;
    }

    // Relative paths, because QEMU gives commas and colons in paths a meaning.
    let mut command = Command::new(QEMU);
    command
        .current_dir(directory)
        .args(["-nodefaults", "-no-reboot", "-display", "none"])
        .args(["-machine", "q35", "-accel", "kvm", "-accel", "tcg"])
        .args(["-m", "256M"])
        .args(["-serial", "mon:stdio"])
        .args(["-drive", "if=pflash,format=raw,readonly=on,file=code.fd"])
        .args(["-drive", "if=pflash,format=raw,file=vars.fd"])
        .args(["-drive", "format=raw,file=fat:rw:esp"]);
    Ok(command)
}
