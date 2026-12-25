use alloc::string::String;
use core::{error::Error, fmt};

#[derive(Debug, PartialEq, Eq)]
pub enum PathError {
    Empty,
    ParentDirectory,
}

impl fmt::Display for PathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Empty => "the path names no file",
            Self::ParentDirectory => "the path contains \"..\"",
        })
    }
}

impl Error for PathError {}

/// Converts a path of a boot entry to a normalized, absolute EFI path.
pub fn to_efi(path: &str) -> Result<String, PathError> {
    let mut converted = String::with_capacity(path.len() + 1);
    for component in path.split(['/', '\\']) {
        match component {
            "" | "." => {}
            ".." => return Err(PathError::ParentDirectory),
            name => {
                converted.push('\\');
                converted.push_str(name);
            }
        }
    }
    if converted.is_empty() {
        return Err(PathError::Empty);
    }
    Ok(converted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_separators() {
        assert_eq!(to_efi("/EFI/Linux/a b.efi").unwrap(), r"\EFI\Linux\a b.efi");
    }

    #[test]
    fn the_leading_separator_is_optional() {
        assert_eq!(to_efi("vmlinuz").unwrap(), r"\vmlinuz");
    }

    #[test]
    fn normalizes_redundant_components() {
        assert_eq!(to_efi("//a/./b///c/").unwrap(), r"\a\b\c");
    }

    #[test]
    fn accepts_efi_separators() {
        assert_eq!(to_efi(r"\a\b/c").unwrap(), r"\a\b\c");
    }

    #[test]
    fn dots_inside_names_are_ordinary() {
        assert_eq!(to_efi("/..a/b..").unwrap(), r"\..a\b..");
    }

    #[test]
    fn rejects_parent_directories() {
        for path in ["..", "/a/../b", r"a\..\b", "/a/.."] {
            assert_eq!(to_efi(path), Err(PathError::ParentDirectory), "{path}");
        }
    }

    #[test]
    fn rejects_paths_without_a_name() {
        for path in ["", "/", "/./"] {
            assert_eq!(to_efi(path), Err(PathError::Empty), "{path}");
        }
    }
}
