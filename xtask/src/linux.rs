use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

use crate::{
    build::{from_root, static_program},
    cpio::{self, DIRECTORY, FILE, PROGRAM},
};

const PACKAGED: [&str; 2] = ["/boot/vmlinuz-linux", "/boot/vmlinuz"];

pub const OPTIONS: &str = "console=ttyS0 quiet";
const VERBOSE_OPTIONS: &str = "console=ttyS0";
pub const MESSAGE: &str = "from the second initrd";

/// A minimal Linux system, split across two initrds.
pub struct Linux {
    entry: String,
    verbose_entry: String,
    kernel: Vec<u8>,
    program: Vec<u8>,
    message: Vec<u8>,
}

impl Linux {
    pub fn build() -> Result<Self> {
        let kernel = locate_kernel(|name| env::var_os(name).map(PathBuf::from), Path::is_file)?;
        let kernel = fs::read(&kernel).with_context(|| {
            format!(
                "could not read the kernel {}, set LINUX_KERNEL to a readable copy",
                kernel.display()
            )
        })?;
        let init = fs::read(static_program("init")?)?;
        Ok(Self {
            entry: entry("Minimal Linux", 1, OPTIONS),
            verbose_entry: entry("Minimal Linux with kernel messages", 2, VERBOSE_OPTIONS),
            kernel,
            program: cpio::archive(&[(DIRECTORY, "proc", b""), (PROGRAM, "init", &init)]),
            message: cpio::archive(&[(FILE, "message", MESSAGE.as_bytes())]),
        })
    }

    /// The files to put on the disk of a machine.
    #[must_use]
    pub fn files(&self) -> [(&str, &[u8]); 5] {
        [
            ("loader/entries/linux.conf", self.entry.as_bytes()),
            ("loader/entries/verbose.conf", self.verbose_entry.as_bytes()),
            ("linux/vmlinuz", &self.kernel),
            ("linux/program.img", &self.program),
            ("linux/message.img", &self.message),
        ]
    }
}

fn entry(title: &str, sort_key: u32, options: &str) -> String {
    format!(
        "title {title}\n\
         sort-key {sort_key}\n\
         linux /linux/vmlinuz\n\
         initrd /linux/program.img\n\
         initrd /linux/message.img\n\
         options {options}\n"
    )
}

fn locate_kernel(
    env: impl Fn(&str) -> Option<PathBuf>,
    exists: impl Fn(&Path) -> bool,
) -> Result<PathBuf> {
    if let Some(kernel) = env("LINUX_KERNEL") {
        let kernel = from_root(&kernel);
        ensure!(exists(&kernel), "{} does not exist", kernel.display());
        return Ok(kernel);
    }
    PACKAGED
        .into_iter()
        .map(PathBuf::from)
        .find(|kernel| exists(kernel))
        .with_context(|| {
            format!(
                "no kernel found, set LINUX_KERNEL; searched {}",
                PACKAGED.join(", ")
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::WORKSPACE_ROOT;

    fn locate(kernel: Option<&str>, files: &[&str]) -> Result<PathBuf> {
        locate_kernel(
            |name| kernel.filter(|_| name == "LINUX_KERNEL").map(PathBuf::from),
            |path| files.iter().any(|file| Path::new(file) == path),
        )
    }

    #[test]
    fn finds_the_kernels_of_arch_and_ubuntu() {
        for kernel in ["/boot/vmlinuz-linux", "/boot/vmlinuz"] {
            assert_eq!(locate(None, &[kernel]).unwrap(), Path::new(kernel));
        }
    }

    #[test]
    fn environment_overrides_the_installed_kernel() {
        let kernel = Path::new(WORKSPACE_ROOT).join("my/kernel");
        let files = ["/boot/vmlinuz", kernel.to_str().unwrap()];
        assert_eq!(locate(Some("my/kernel"), &files).unwrap(), kernel);
    }

    #[test]
    fn rejects_an_override_that_does_not_exist() {
        let error = locate(Some("/my/kernel"), &["/boot/vmlinuz"]).unwrap_err();
        assert!(error.to_string().contains("/my/kernel"), "{error}");
    }

    #[test]
    fn missing_kernel_error_names_the_variable() {
        let error = locate(None, &[]).unwrap_err();
        assert!(error.to_string().contains("LINUX_KERNEL"), "{error}");
    }
}
