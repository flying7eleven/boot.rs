use alloc::{string::String, vec::Vec};
use core::{cmp::Ordering, error::Error, fmt};

use crate::{lines, version};

const SUFFIX: &str = ".conf";

/// A Type #1 entry of the Boot Loader Specification.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// The file name.
    pub id: String,
    pub title: Option<String>,
    pub version: Option<String>,
    pub machine_id: Option<String>,
    pub sort_key: Option<String>,
    /// The path of the Linux kernel or other EFI program to start.
    pub program: String,
    pub initrds: Vec<String>,
    pub options: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The entry names nothing to start.
    MissingProgram,
    /// The entry is valid, but starts something this loader does not support.
    Unsupported,
    /// The entry is valid, but for another kind of machine.
    OtherArchitecture,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MissingProgram => "the entry has neither a linux nor an efi key",
            Self::Unsupported => "the entry starts a unified kernel image",
            Self::OtherArchitecture => "the entry is for another architecture",
        })
    }
}

impl Error for ParseError {}

impl Entry {
    pub fn parse(id: &str, text: &str) -> Result<Self, ParseError> {
        let mut entry = Self {
            id: id.into(),
            ..Self::default()
        };
        let (mut linux, mut efi) = (None, None);
        let mut unsupported = false;
        for (key, value) in lines::pairs(text) {
            match key {
                "title" => entry.title = Some(value.into()),
                "version" => entry.version = Some(value.into()),
                "machine-id" => entry.machine_id = Some(value.into()),
                "sort-key" => entry.sort_key = Some(value.into()),
                "linux" => linux = Some(value),
                "efi" => efi = Some(value),
                "initrd" => entry.initrds.push(value.into()),
                "options" => {
                    if !entry.options.is_empty() {
                        entry.options.push(' ');
                    }
                    entry.options.push_str(value);
                }
                "uki" | "uki-url" => unsupported = true,
                "architecture" if !value.eq_ignore_ascii_case("x64") => {
                    return Err(ParseError::OtherArchitecture);
                }
                _ => {}
            }
        }
        match linux.or(efi) {
            Some(program) => {
                entry.program = program.into();
                Ok(entry)
            }
            None if unsupported => Err(ParseError::Unsupported),
            None => Err(ParseError::MissingProgram),
        }
    }

    /// Whether a file name in the entry directory names an entry.
    #[must_use]
    pub fn is_entry_name(name: &str) -> bool {
        !name.starts_with('.') && strip_suffix(name).is_some()
    }

    /// The file name without its suffix.
    #[must_use]
    pub fn name(&self) -> &str {
        strip_suffix(&self.id).unwrap_or(&self.id)
    }

    /// The order in the menu, best entry first.
    #[must_use]
    pub fn order(&self, other: &Self) -> Ordering {
        let by_sort_key = match (&self.sort_key, &other.sort_key) {
            (Some(own), Some(others)) => own
                .cmp(others)
                .then_with(|| self.machine_id.cmp(&other.machine_id))
                .then_with(|| {
                    version::compare(
                        other.version.as_deref().unwrap_or_default(),
                        self.version.as_deref().unwrap_or_default(),
                    )
                }),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        by_sort_key.then_with(|| version::compare(other.name(), self.name()))
    }
}

fn strip_suffix(name: &str) -> Option<&str> {
    let (name, suffix) = name.split_at_checked(name.len().checked_sub(SUFFIX.len())?)?;
    suffix.eq_ignore_ascii_case(SUFFIX).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "test.conf";

    fn entry(program: &str, initrds: &[&str], options: &str) -> Entry {
        Entry {
            id: ID.into(),
            program: program.into(),
            initrds: initrds.iter().copied().map(String::from).collect(),
            options: options.into(),
            ..Entry::default()
        }
    }

    #[test]
    fn starts_any_efi_program() {
        assert_eq!(
            Entry::parse(ID, "efi /shell.efi\noptions -nostartup"),
            Ok(entry("/shell.efi", &[], "-nostartup"))
        );
    }

    #[test]
    fn prefers_linux_over_other_programs() {
        for (text, program) in [
            ("linux /l\nefi /e\nuki /u", "/l"),
            ("uki /u\nefi /e\nlinux /l", "/l"),
            ("efi /e\nuki /u", "/e"),
        ] {
            assert_eq!(Entry::parse(ID, text), Ok(entry(program, &[], "")));
        }
    }

    #[test]
    fn hides_what_it_cannot_start() {
        for key in ["uki", "uki-url"] {
            let text = [key, " /x"].concat();
            assert_eq!(Entry::parse(ID, &text), Err(ParseError::Unsupported));
        }
        assert_eq!(
            Entry::parse(ID, "linux /l\narchitecture aa64"),
            Err(ParseError::OtherArchitecture)
        );
        assert!(Entry::parse(ID, "linux /l\narchitecture X64").is_ok());
    }

    #[test]
    fn recognizes_entry_names() {
        for name in ["a.conf", "A.CONF", "a+3-0.conf", "ä.conf"] {
            assert!(Entry::is_entry_name(name), "{name}");
        }
        for name in [".conf", ".a.conf", "a.conf~", "conf", "a", "", "€€"] {
            assert!(!Entry::is_entry_name(name), "{name}");
        }
    }

    fn sorted(entries: &[(&str, &str)]) -> Vec<String> {
        let mut entries: Vec<_> = entries
            .iter()
            .map(|(id, text)| Entry::parse(id, &["linux /l\n", text].concat()).unwrap())
            .collect();
        entries.sort_by(Entry::order);
        entries.into_iter().map(|entry| entry.id).collect()
    }

    #[test]
    fn sorts_file_names_by_descending_version() {
        assert_eq!(
            sorted(&[
                ("arch-6.9.conf", ""),
                ("arch-6.10.conf", ""),
                ("arch-6.10~rc1.conf", ""),
            ]),
            ["arch-6.10.conf", "arch-6.10~rc1.conf", "arch-6.9.conf"]
        );
    }

    #[test]
    fn ignores_the_suffix_when_sorting_file_names() {
        assert_eq!(
            sorted(&[("arch.conf", ""), ("arch-1.conf", "")]),
            ["arch-1.conf", "arch.conf"]
        );
    }

    #[test]
    fn sorts_by_sort_key_then_machine_then_descending_version() {
        assert_eq!(
            sorted(&[
                ("9.conf", ""),
                ("1.conf", "sort-key b\nversion 9"),
                ("2.conf", "sort-key a\nmachine-id 2\nversion 9"),
                ("3.conf", "sort-key a\nmachine-id 1"),
                ("4.conf", "sort-key a\nmachine-id 1\nversion 1.9"),
                ("5.conf", "sort-key a\nmachine-id 1\nversion 1.10"),
                ("6.conf", "sort-key a\nversion 1"),
                ("7.conf", "sort-key a\nversion 1"),
            ]),
            [
                "7.conf", "6.conf", "5.conf", "4.conf", "3.conf", "2.conf", "1.conf", "9.conf"
            ]
        );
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
            Entry::parse(ID, text),
            Ok(Entry {
                title: Some("Fedora 19 (Rawhide)".into()),
                version: Some("3.8.0-2.fc19.x86_64".into()),
                machine_id: Some("6a9857a393724b7a981ebb5b8495b9ea".into()),
                sort_key: Some("fedora".into()),
                ..entry(
                    "/6a98/3.8.0-2.fc19.x86_64/linux",
                    &["/6a98/3.8.0-2.fc19.x86_64/initrd"],
                    "root=UUID=6d3376e4-fc93-4509-95ec-a21d68011da2 quiet",
                )
            })
        );
    }

    #[test]
    fn keeps_repeated_initrds_and_options_in_order() {
        let text = "initrd /b\noptions one  two\nlinux /l\ninitrd /a\noptions three\n";
        assert_eq!(
            Entry::parse(ID, text),
            Ok(entry("/l", &["/b", "/a"], "one  two three"))
        );
    }

    #[test]
    fn initrd_and_options_are_optional() {
        assert_eq!(Entry::parse(ID, "linux /l"), Ok(entry("/l", &[], "")));
    }

    #[test]
    fn accepts_tabs_indentation_and_windows_line_endings() {
        let text = "\tlinux\t /l \r\n  options\ta b\t\r\n\r\n";
        assert_eq!(Entry::parse(ID, text), Ok(entry("/l", &[], "a b")));
    }

    #[test]
    fn ignores_comments_unknown_keys_and_keys_without_a_value() {
        let text = "#linux /x\n  # linux /x\nlinuxx /x\nlinux /l\nlinux\ninitrd \noptions\n";
        assert_eq!(Entry::parse(ID, text), Ok(entry("/l", &[], "")));
    }

    #[test]
    fn an_entry_needs_a_program() {
        for text in [
            "",
            "title Fedora\ninitrd /i\n",
            "linux\n",
            "efi",
            "LINUX /l",
        ] {
            assert_eq!(
                Entry::parse(ID, text),
                Err(ParseError::MissingProgram),
                "{text}"
            );
        }
    }
}
