use std::{
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};

const SWTPM: &str = "swtpm";
/// Relative to the directory of the machine, because the path of a socket must
/// be shorter than about 100 characters.
const SOCKET: &str = "tpm.sock";
const START_TIMEOUT: Duration = Duration::from_secs(10);

/// The QEMU arguments that connect a machine to its `Tpm`.
pub const QEMU_ARGUMENTS: [&str; 6] = [
    "-chardev",
    "socket,id=tpm,path=tpm.sock",
    "-tpmdev",
    "emulator,id=tpm,chardev=tpm",
    "-device",
    "tpm-crb,tpmdev=tpm",
];

/// An emulated TPM 2.0, stopped when dropped.
pub struct Tpm(Child);

impl Tpm {
    pub fn start(directory: &Path) -> Result<Self> {
        let child = Command::new(SWTPM)
            .current_dir(directory)
            .args(["socket", "--tpm2", "--terminate", "--tpmstate", "dir=."])
            .args(["--ctrl", &format!("type=unixio,path={SOCKET}")])
            .stdin(Stdio::null())
            .spawn()
            .with_context(|| format!("could not run {SWTPM}"))?;
        let mut tpm = Self(child);
        let deadline = Instant::now() + START_TIMEOUT;
        while !directory.join(SOCKET).exists() {
            let status = tpm.0.try_wait()?;
            ensure!(status.is_none(), "{SWTPM} failed to start");
            ensure!(Instant::now() < deadline, "{SWTPM} opened no socket");
            thread::sleep(Duration::from_millis(5));
        }
        Ok(tpm)
    }
}

impl Drop for Tpm {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
