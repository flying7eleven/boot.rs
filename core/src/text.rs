use alloc::string::String;

/// Replaces characters the firmware console rejects or that would control it.
#[must_use]
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|character| {
            // The firmware uses U+FFF0 and U+FFF1 to switch the character width.
            if character.is_control()
                || matches!(character, '\u{fff0}' | '\u{fff1}' | '\u{10000}'..)
            {
                '?'
            } else {
                character
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_the_console_can_print() {
        assert_eq!(printable("Größe 漢 \\a"), "Größe 漢 \\a");
    }

    #[test]
    fn replaces_everything_else() {
        assert_eq!(
            printable("a\u{1f600}b\x1b[2J\n\t\0\u{fff0}\u{fff1}"),
            "a?b?[2J?????"
        );
    }
}
