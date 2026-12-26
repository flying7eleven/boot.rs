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
/// Appears once swtpm accepts connections, unlike the socket, which appears
/// slightly earlier.
const PID_FILE: &str = "tpm.pid";
const START_TIMEOUT: Duration = Duration::from_secs(10);

/// An emulated TPM 2.0, stopped when dropped.
pub struct Tpm(Child);

impl Tpm {
    pub fn start(directory: &Path) -> Result<Self> {
        let child = Command::new(SWTPM)
            .current_dir(directory)
            .args(["socket", "--tpm2", "--terminate", "--tpmstate", "dir=."])
            .args(["--ctrl", &format!("type=unixio,path={SOCKET}")])
            .args(["--pid", &format!("file={PID_FILE}")])
            .stdin(Stdio::null())
            .spawn()
            .with_context(|| format!("could not run {SWTPM}"))?;
        let mut tpm = Self(child);
        let deadline = Instant::now() + START_TIMEOUT;
        while !directory.join(PID_FILE).exists() {
            let status = tpm.0.try_wait()?;
            ensure!(status.is_none(), "{SWTPM} failed to start");
            ensure!(Instant::now() < deadline, "{SWTPM} did not get ready");
            thread::sleep(Duration::from_millis(5));
        }
        Ok(tpm)
    }

    /// Connects the machine that `qemu` starts in the same directory.
    pub fn connect(qemu: &mut Command) {
        qemu.args(["-chardev", &format!("socket,id=tpm,path={SOCKET}")])
            .args(["-tpmdev", "emulator,id=tpm,chardev=tpm"])
            .args(["-device", "tpm-crb,tpmdev=tpm"]);
    }
}

impl Drop for Tpm {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
