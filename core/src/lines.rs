/// Splits a configuration file into its keys and values.
///
/// A comment comes out as a key that starts with "#".
pub fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|line| line.trim().split_once([' ', '\t']))
        .map(|(key, value)| (key, value.trim_start()))
}
