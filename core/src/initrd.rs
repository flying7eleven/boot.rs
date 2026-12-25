use alloc::vec::Vec;

/// The kernel only finds an archive that starts at a multiple of this.
const ALIGNMENT: usize = 4;

/// Several initrd files, presented to the kernel as one.
pub struct Initrd {
    files: Vec<Vec<u8>>,
}

impl Initrd {
    #[must_use]
    pub fn new(files: Vec<Vec<u8>>) -> Self {
        Self { files }
    }

    #[must_use]
    pub fn size(&self) -> usize {
        self.parts().map(<[u8]>::len).sum()
    }

    /// The files, each followed by its padding.
    pub fn parts(&self) -> impl Iterator<Item = &[u8]> {
        self.files.iter().flat_map(|file| {
            let padding = file.len().next_multiple_of(ALIGNMENT) - file.len();
            [file.as_slice(), &[0; ALIGNMENT][..padding]]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(files: &[&[u8]]) -> Vec<u8> {
        let initrd = Initrd::new(files.iter().map(|file| file.to_vec()).collect());
        let joined: Vec<_> = initrd.parts().flatten().copied().collect();
        assert_eq!(initrd.size(), joined.len());
        joined
    }

    #[test]
    fn a_single_aligned_file_is_unchanged() {
        assert_eq!(joined(&[b"abcdefgh"]), b"abcdefgh");
    }

    #[test]
    fn every_file_starts_at_a_multiple_of_four() {
        assert_eq!(
            joined(&[b"a", b"bb", b"ccc", b"dddd", b"e"]),
            b"a\0\0\0bb\0\0ccc\0dddde\0\0\0"
        );
    }

    #[test]
    fn empty_files_take_no_space() {
        assert_eq!(joined(&[b"", b"a", b""]), b"a\0\0\0");
        assert_eq!(joined(&[]), b"");
    }
}
