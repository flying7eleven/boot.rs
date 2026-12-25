use alloc::{string::String, vec::Vec};
use core::{error::Error, fmt};

/// A Type #1 entry of the Boot Loader Specification.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub linux: String,
    pub initrds: Vec<String>,
    pub options: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    MissingLinux,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingLinux => formatter.write_str("the entry has no linux key"),
        }
    }
}

impl Error for ParseError {}

impl Entry {
    pub fn parse(text: &str) -> Result<Self, ParseError> {
        let mut linux = None;
        let mut initrds = Vec::new();
        let mut options = String::new();
        for line in text.lines().map(str::trim) {
            // A comment is a key that starts with "#", so it matches nothing below.
            let Some((key, value)) = line.split_once([' ', '\t']) else {
                continue;
            };
            let value = value.trim_start();
            match key {
                "linux" => linux = Some(value),
                "initrd" => initrds.push(value.into()),
                "options" => {
                    if !options.is_empty() {
                        options.push(' ');
                    }
                    options.push_str(value);
                }
                _ => {}
            }
        }
        Ok(Self {
            linux: linux.ok_or(ParseError::MissingLinux)?.into(),
            initrds,
            options,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(linux: &str, initrds: &[&str], options: &str) -> Entry {
        Entry {
            linux: linux.into(),
            initrds: initrds.iter().copied().map(String::from).collect(),
            options: options.into(),
        }
    }

    #[test]
    fn reads_the_example_of_the_specification() {
        let text = "\
# /boot/loader/entries/6a9857a393724b7a981ebb5b8495b9ea-3.8.0-2.fc19.x86_64.conf
title        Fedora 19 (Rawhide)
sort-key     fedora
machine-id   6a9857a393724b7a981ebb5b8495b9ea
version      3.8.0-2.fc19.x86_64
options      root=UUID=6d3376e4-fc93-4509-95ec-a21d68011da2 quiet
architecture x64
linux        /6a98/3.8.0-2.fc19.x86_64/linux
initrd       /6a98/3.8.0-2.fc19.x86_64/initrd
extra        /6a98/3.8.0-2.fc19.x86_64/somedata.cred
";
        assert_eq!(
            Entry::parse(text),
            Ok(entry(
                "/6a98/3.8.0-2.fc19.x86_64/linux",
                &["/6a98/3.8.0-2.fc19.x86_64/initrd"],
                "root=UUID=6d3376e4-fc93-4509-95ec-a21d68011da2 quiet",
            ))
        );
    }

    #[test]
    fn keeps_repeated_initrds_and_options_in_order() {
        let text = "initrd /b\noptions one  two\nlinux /l\ninitrd /a\noptions three\n";
        assert_eq!(
            Entry::parse(text),
            Ok(entry("/l", &["/b", "/a"], "one  two three"))
        );
    }

    #[test]
    fn initrd_and_options_are_optional() {
        assert_eq!(Entry::parse("linux /l"), Ok(entry("/l", &[], "")));
    }

    #[test]
    fn accepts_tabs_indentation_and_windows_line_endings() {
        let text = "\tlinux\t /l \r\n  options\ta b\t\r\n\r\n";
        assert_eq!(Entry::parse(text), Ok(entry("/l", &[], "a b")));
    }

    #[test]
    fn ignores_comments_unknown_keys_and_keys_without_a_value() {
        let text = "#linux /x\n  # linux /x\nlinuxx /x\nlinux /l\nlinux\ninitrd \noptions\n";
        assert_eq!(Entry::parse(text), Ok(entry("/l", &[], "")));
    }

    #[test]
    fn an_entry_needs_a_linux_key() {
        for text in ["", "title Fedora\ninitrd /i\n", "linux\n", "LINUX /l"] {
            assert_eq!(Entry::parse(text), Err(ParseError::MissingLinux), "{text}");
        }
    }
}
