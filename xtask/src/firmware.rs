use std::{
    env,
    path::{Path, PathBuf},
};

use anyhow::{Result, bail, ensure};

use crate::build::WORKSPACE_ROOT;

const PACKAGED: [(&str, &str); 2] = [
    (
        "/usr/share/edk2/x64/OVMF_CODE.4m.fd",
        "/usr/share/edk2/x64/OVMF_VARS.4m.fd",
    ),
    (
        "/usr/share/OVMF/OVMF_CODE_4M.fd",
        "/usr/share/OVMF/OVMF_VARS_4M.fd",
    ),
];

#[derive(Debug, PartialEq, Eq)]
pub struct Firmware {
    pub code: PathBuf,
    pub vars: PathBuf,
}

impl Firmware {
    pub fn locate() -> Result<Self> {
        Self::locate_with(|name| env::var_os(name).map(PathBuf::from), Path::is_file)
    }

    /// Relative overrides start at the workspace root, because `cargo test` and
    /// `cargo xtask` run in different directories.
    fn overridden(path: &Path) -> PathBuf {
        Path::new(WORKSPACE_ROOT).join(path)
    }

    fn locate_with(
        env: impl Fn(&str) -> Option<PathBuf>,
        exists: impl Fn(&Path) -> bool,
    ) -> Result<Self> {
        match (env("OVMF_CODE"), env("OVMF_VARS")) {
            (Some(code), Some(vars)) => {
                let (code, vars) = (Self::overridden(&code), Self::overridden(&vars));
                for path in [&code, &vars] {
                    ensure!(exists(path), "{} does not exist", path.display());
                }
                Ok(Self { code, vars })
            }
            (None, None) => Self::packaged(exists),
            _ => bail!("OVMF_CODE and OVMF_VARS must be set together"),
        }
    }

    fn packaged(exists: impl Fn(&Path) -> bool) -> Result<Self> {
        for (code, vars) in PACKAGED {
            if exists(Path::new(code)) && exists(Path::new(vars)) {
                return Ok(Self {
                    code: code.into(),
                    vars: vars.into(),
                });
            }
        }
        let searched = PACKAGED.map(|(code, vars)| format!("{code} and {vars}"));
        bail!(
            "no OVMF firmware found, install it or set OVMF_CODE and OVMF_VARS; searched {}",
            searched.join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARCH_CODE: &str = "/usr/share/edk2/x64/OVMF_CODE.4m.fd";
    const ARCH_VARS: &str = "/usr/share/edk2/x64/OVMF_VARS.4m.fd";
    const UBUNTU_CODE: &str = "/usr/share/OVMF/OVMF_CODE_4M.fd";
    const UBUNTU_VARS: &str = "/usr/share/OVMF/OVMF_VARS_4M.fd";

    fn locate(env: &[(&str, &str)], files: &[&str]) -> Result<Firmware> {
        Firmware::locate_with(
            |name| {
                env.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| PathBuf::from(value))
            },
            |path| files.iter().any(|file| Path::new(file) == path),
        )
    }

    fn firmware(code: &str, vars: &str) -> Firmware {
        Firmware {
            code: code.into(),
            vars: vars.into(),
        }
    }

    #[test]
    fn finds_the_arch_package() {
        let found = locate(&[], &[ARCH_CODE, ARCH_VARS]).unwrap();
        assert_eq!(found, firmware(ARCH_CODE, ARCH_VARS));
    }

    #[test]
    fn finds_the_ubuntu_package() {
        let found = locate(&[], &[UBUNTU_CODE, UBUNTU_VARS]).unwrap();
        assert_eq!(found, firmware(UBUNTU_CODE, UBUNTU_VARS));
    }

    #[test]
    fn never_mixes_files_of_two_packages() {
        assert!(locate(&[], &[ARCH_CODE, UBUNTU_VARS]).is_err());
    }

    #[test]
    fn environment_overrides_installed_packages() {
        let env = [("OVMF_CODE", "/fw/code"), ("OVMF_VARS", "/fw/vars")];
        let found = locate(&env, &[ARCH_CODE, ARCH_VARS, "/fw/code", "/fw/vars"]).unwrap();
        assert_eq!(found, firmware("/fw/code", "/fw/vars"));
    }

    #[test]
    fn relative_overrides_start_at_the_workspace_root() {
        let root = Path::new(WORKSPACE_ROOT);
        let (code, vars) = (root.join("fw/code"), root.join("fw/vars"));
        let (code, vars) = (code.to_str().unwrap(), vars.to_str().unwrap());
        let env = [("OVMF_CODE", "fw/code"), ("OVMF_VARS", "fw/vars")];
        assert_eq!(locate(&env, &[code, vars]).unwrap(), firmware(code, vars));
    }

    #[test]
    fn rejects_an_override_that_does_not_exist() {
        let env = [("OVMF_CODE", "/fw/code"), ("OVMF_VARS", "/fw/vars")];
        let error = locate(&env, &[ARCH_CODE, ARCH_VARS, "/fw/code"]).unwrap_err();
        assert!(error.to_string().contains("/fw/vars"), "{error}");
    }

    #[test]
    fn rejects_half_an_override() {
        let files = [ARCH_CODE, ARCH_VARS, "/fw/code"];
        for name in ["OVMF_CODE", "OVMF_VARS"] {
            assert!(locate(&[(name, "/fw/code")], &files).is_err(), "{name}");
        }
    }

    #[test]
    fn missing_firmware_error_lists_the_searched_paths() {
        let error = locate(&[], &[]).unwrap_err().to_string();
        assert!(error.contains(ARCH_CODE), "{error}");
        assert!(error.contains(UBUNTU_CODE), "{error}");
    }
}
