use core::cmp::Ordering;

/// Compares two versions as defined by the UAPI Version Format Specification.
pub fn compare(mut a: &str, mut b: &str) -> Ordering {
    loop {
        a = a.trim_start_matches(is_ignored);
        b = b.trim_start_matches(is_ignored);

        match strip_mark(&mut a, &mut b, '~') {
            Ordering::Equal => {}
            order => return order,
        }
        if a.is_empty() || b.is_empty() {
            return a.len().cmp(&b.len());
        }
        for mark in ['-', '^', '.'] {
            match strip_mark(&mut a, &mut b, mark) {
                Ordering::Equal => {}
                order => return order,
            }
        }

        let is_digit = |character: char| character.is_ascii_digit();
        let order = if a.starts_with(is_digit) || b.starts_with(is_digit) {
            let a = take_prefix(&mut a, is_digit).trim_start_matches('0');
            let b = take_prefix(&mut b, is_digit).trim_start_matches('0');
            // Without leading zeroes, the longer number is the bigger one.
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        } else {
            let is_letter = |character: char| character.is_ascii_alphabetic();
            take_prefix(&mut a, is_letter).cmp(take_prefix(&mut b, is_letter))
        };
        if order.is_ne() {
            return order;
        }
    }
}

fn is_ignored(character: char) -> bool {
    !character.is_ascii_alphanumeric() && !matches!(character, '-' | '.' | '~' | '^')
}

/// Skips `mark` if both versions start with it. If only one does, it is lower.
fn strip_mark(a: &mut &str, b: &mut &str, mark: char) -> Ordering {
    match (a.strip_prefix(mark), b.strip_prefix(mark)) {
        (Some(rest_of_a), Some(rest_of_b)) => {
            (*a, *b) = (rest_of_a, rest_of_b);
            Ordering::Equal
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn take_prefix<'a>(text: &mut &'a str, belongs: impl Fn(char) -> bool) -> &'a str {
    let end = text
        .find(|character| !belongs(character))
        .unwrap_or(text.len());
    let (prefix, rest) = text.split_at(end);
    *text = rest;
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_order(a: &str, b: &str, order: Ordering) {
        assert_eq!(compare(a, b), order, "{a:?} {b:?}");
        assert_eq!(compare(b, a), order.reverse(), "{b:?} {a:?}");
    }

    #[test]
    fn follows_the_examples_of_the_specification() {
        for (a, b) in [
            ("11", "11"),
            ("systemd-123", "systemd-123"),
            ("11α", "11β"),
            ("1_", "1"),
            ("_1", "1"),
            ("1+", "1"),
            ("+1", "1"),
        ] {
            assert_order(a, b, Ordering::Equal);
        }
        for (lower, higher) in [
            ("bar-123", "foo-123"),
            ("123", "123a"),
            ("123", "123.a"),
            ("123.a", "123.b"),
            ("123.a", "123a"),
            ("B", "a"),
            ("", "0"),
            ("0", "0."),
            ("0", "0.0"),
            ("~", "0"),
            ("~", ""),
            ("1_", "1.2"),
            ("1+", "1.2"),
        ] {
            assert_order(lower, higher, Ordering::Less);
        }
    }

    #[test]
    fn orders_the_example_sequence_of_the_specification() {
        let versions = [
            "122.1",
            "123~rc1-1",
            "123",
            "123-a",
            "123-a.1",
            "123-1",
            "123-1.1",
            "123^post1",
            "123.a-1",
            "123.1-1",
            "123a-1",
            "124-1",
        ];
        for (index, lower) in versions.iter().enumerate() {
            for higher in &versions[index + 1..] {
                assert_order(lower, higher, Ordering::Less);
            }
        }
    }

    #[test]
    fn compares_numbers_by_value() {
        assert_order("6.9.1", "6.10.0", Ordering::Less);
        assert_order("007", "7", Ordering::Equal);
        assert_order(
            "99999999999999999999998",
            "99999999999999999999999",
            Ordering::Less,
        );
    }

    #[test]
    fn a_letter_prefix_is_lower_than_the_longer_word() {
        assert_order("ab", "abc", Ordering::Less);
        assert_order("ab1", "abc", Ordering::Less);
    }
}
