use alloc::vec::Vec;

/// Matches the whole name against a pattern with `?`, `*`, `[a-z]` and `\`,
/// ignoring the case of ASCII letters.
pub fn matches(pattern: &str, name: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().map(|c| c.to_ascii_lowercase()).collect();
    let name: Vec<char> = name.chars().map(|c| c.to_ascii_lowercase()).collect();
    let (mut at, mut position) = (0, 0);
    // The last wildcard and where its match ends. Extending only the last one is
    // enough and avoids exponential time.
    let mut wildcard = None;
    loop {
        if pattern.get(at) == Some(&'*') {
            at += 1;
            wildcard = Some((at, position));
            continue;
        }
        if at == pattern.len() && position == name.len() {
            return true;
        }
        let next = name
            .get(position)
            .and_then(|&character| match_one(&pattern[at..], character));
        if let Some(length) = next {
            at += length;
            position += 1;
        } else {
            match wildcard {
                Some((after, end)) if end < name.len() => {
                    (at, position) = (after, end + 1);
                    wildcard = Some((after, end + 1));
                }
                _ => return false,
            }
        }
    }
}

/// Matches a character against the start of a pattern that does not start with
/// `*`. Returns the length of the matching part of the pattern.
fn match_one(pattern: &[char], character: char) -> Option<usize> {
    match pattern {
        ['?', ..] => Some(1),
        ['\\', escaped, ..] => (*escaped == character).then_some(2),
        ['[', set @ ..] => {
            // A "]" right after the "[" belongs to the set.
            let end = 1 + set.iter().skip(1).position(|&c| c == ']')?;
            is_in_set(&set[..end], character).then_some(end + 2)
        }
        ['\\'] | [] => None,
        [literal, ..] => (*literal == character).then_some(1),
    }
}

fn is_in_set(mut set: &[char], character: char) -> bool {
    loop {
        match set {
            [first, '-', last, rest @ ..] => {
                if (*first..=*last).contains(&character) {
                    return true;
                }
                set = rest;
            }
            [member, rest @ ..] => {
                if *member == character {
                    return true;
                }
                set = rest;
            }
            [] => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_patterns() {
        for (pattern, name) in [
            ("arch.conf", "arch.conf"),
            ("ARCH.conf", "arch.CONF"),
            ("*", ""),
            ("*", "arch.conf"),
            ("arch-*.conf", "arch-6.1.conf"),
            ("*-*.conf", "a-b-c.conf"),
            ("**a", "ba"),
            ("arch-?.conf", "arch-6.conf"),
            ("?", "ä"),
            ("[abc]x", "bx"),
            ("[a-c]x", "Bx"),
            ("[0-9a-f]", "e"),
            ("[]]", "]"),
            ("[a-]", "-"),
            (r"\*", "*"),
        ] {
            assert!(matches(pattern, name), "{pattern} {name}");
        }
    }

    #[test]
    fn rejects_other_names() {
        for (pattern, name) in [
            ("", "a"),
            ("arch", "arch.conf"),
            ("arch.conf", "arch"),
            ("?", ""),
            ("*a", "ab"),
            ("[a-c]", "d"),
            ("[abc", "a"),
            ("[", "["),
            (r"\*", "a"),
            (r"a\", "a"),
        ] {
            assert!(!matches(pattern, name), "{pattern} {name}");
        }
    }

    #[test]
    fn many_wildcards_stay_fast() {
        let name = "a".repeat(5_000);
        assert!(!matches(&"*a".repeat(100).replace("*a*a", "*a*b"), &name));
    }
}
