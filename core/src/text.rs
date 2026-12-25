use alloc::string::String;

/// Replaces characters the firmware console rejects or that would control it.
#[must_use]
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() || character > '\u{ffff}' {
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
        assert_eq!(printable("a\u{1f600}b\x1b[2J\n\t\0"), "a?b?[2J???");
    }
}
