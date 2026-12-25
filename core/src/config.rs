use alloc::string::String;

use crate::{entry::Entry, glob, lines};

/// When to boot the default entry without being asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Timeout {
    /// At once, unless a key is pressed during startup.
    #[default]
    Hidden,
    /// At once. There is no way to the menu.
    Disabled,
    /// After showing the menu for this long.
    Seconds(u32),
    /// Never, the menu waits for a choice.
    Never,
}

/// The settings of `loader.conf`, a subset of those of systemd-boot.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub timeout: Timeout,
    /// A pattern for the file name of the default entry.
    pub default: Option<String>,
    /// Whether the command line may be edited.
    pub editor: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            timeout: Timeout::default(),
            default: None,
            editor: true,
        }
    }
}

impl Config {
    /// Ignores everything it does not understand, so that a typo does not keep
    /// a machine from booting.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut config = Self::default();
        for (key, value) in lines::pairs(text) {
            let value = unquote(value);
            match key {
                "timeout" => {
                    if let Some(timeout) = parse_timeout(value) {
                        config.timeout = timeout;
                    }
                }
                "default" => config.default = Some(value.into()),
                "editor" => {
                    if let Some(editor) = parse_boolean(value) {
                        config.editor = editor;
                    }
                }
                _ => {}
            }
        }
        config
    }

    /// The index of the default among the sorted entries.
    #[must_use]
    pub fn default_entry(&self, entries: &[Entry]) -> usize {
        self.default
            .as_ref()
            .and_then(|pattern| {
                entries
                    .iter()
                    .position(|entry| glob::matches(pattern, &entry.id))
            })
            .unwrap_or(0)
    }
}

fn parse_boolean(value: &str) -> Option<bool> {
    let is_one_of =
        |values: [&str; 6]| values.iter().any(|other| value.eq_ignore_ascii_case(other));
    if is_one_of(["1", "yes", "y", "true", "t", "on"]) {
        Some(true)
    } else if is_one_of(["0", "no", "n", "false", "f", "off"]) {
        Some(false)
    } else {
        None
    }
}

/// Boot entries keep their quotes, because their values are literal.
fn unquote(value: &str) -> &str {
    ['"', '\'']
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(value)
}

fn parse_timeout(value: &str) -> Option<Timeout> {
    match value {
        "menu-hidden" => Some(Timeout::Hidden),
        "menu-disabled" => Some(Timeout::Disabled),
        "menu-force" => Some(Timeout::Never),
        _ => match value.parse().ok()? {
            0 => Some(Timeout::Hidden),
            seconds => Some(Timeout::Seconds(seconds)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_optional() {
        let expected = Config {
            timeout: Timeout::Hidden,
            default: None,
            editor: true,
        };
        assert_eq!(Config::parse(""), expected);
        assert_eq!(
            Config::parse("#timeout 3\nconsole-mode max\ntimeout\n"),
            expected
        );
    }

    #[test]
    fn reads_timeout_and_default() {
        assert_eq!(
            Config::parse("timeout  5\r\ndefault arch-*.conf\r\n"),
            Config {
                timeout: Timeout::Seconds(5),
                default: Some("arch-*.conf".into()),
                editor: true,
            }
        );
    }

    #[test]
    fn the_editor_can_be_turned_off() {
        assert!(Config::parse("").editor);
        for value in ["no", "No", "n", "false", "f", "off", "0"] {
            let text = ["editor ", value].concat();
            assert!(!Config::parse(&text).editor, "{value}");
        }
        for value in ["yes", "y", "true", "T", "on", "1"] {
            let text = ["editor no\neditor ", value].concat();
            assert!(Config::parse(&text).editor, "{value}");
        }
        assert!(!Config::parse("editor no\neditor maybe").editor);
    }

    #[test]
    fn removes_quotes_like_systemd_boot() {
        for (text, default) in [
            (r#"default "a b""#, "a b"),
            ("default 'a'", "a"),
            (r#"default "a'"#, r#""a'"#),
            (r#"default ""#, r#"""#),
        ] {
            assert_eq!(Config::parse(text).default.as_deref(), Some(default));
        }
        assert_eq!(Config::parse(r#"timeout "5""#).timeout, Timeout::Seconds(5));
    }

    #[test]
    fn understands_the_timeouts_of_systemd_boot() {
        for (value, timeout) in [
            ("0", Timeout::Hidden),
            ("menu-hidden", Timeout::Hidden),
            ("menu-disabled", Timeout::Disabled),
            ("menu-force", Timeout::Never),
            ("1", Timeout::Seconds(1)),
        ] {
            let text = ["timeout ", value].concat();
            assert_eq!(Config::parse(&text).timeout, timeout, "{value}");
        }
    }

    #[test]
    fn ignores_invalid_timeouts() {
        for value in ["-1", "5s", "soon", "99999999999"] {
            let text = ["timeout 3\ntimeout ", value].concat();
            assert_eq!(Config::parse(&text).timeout, Timeout::Seconds(3), "{value}");
        }
    }

    #[test]
    fn default_is_the_first_match_or_else_the_first_entry() {
        let entries =
            ["b.conf", "a-2.conf", "a-1.conf"].map(|id| Entry::parse(id, "linux /l").unwrap());
        for (text, index) in [
            ("default a-*", 1),
            ("default A-1.conf", 2),
            ("default a-1", 0),
            ("default @saved", 0),
            ("", 0),
        ] {
            assert_eq!(Config::parse(text).default_entry(&entries), index, "{text}");
        }
    }
}
