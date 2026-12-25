//! Writes archives in the "newc" format the kernel unpacks as initrd.

pub const DIRECTORY: u32 = 0o040_755;
pub const PROGRAM: u32 = 0o100_755;
pub const FILE: u32 = 0o100_644;

const MAGIC: &str = "070701";
const ALIGNMENT: usize = 4;

/// Builds an archive from the mode, path and content of its files.
pub fn archive(files: &[(u32, &str, &[u8])]) -> Vec<u8> {
    let mut archive = Vec::new();
    for (mode, path, content) in files {
        append(&mut archive, *mode, path, content);
    }
    append(&mut archive, 0, "TRAILER!!!", b"");
    archive
}

fn append(archive: &mut Vec<u8>, mode: u32, path: &str, content: &[u8]) {
    let size = u32::try_from(content.len()).expect("the format limits files to 4 GiB");
    let path_size = u32::try_from(path.len() + 1).expect("paths are short");
    let (inode, owner, group, links, modified) = (0, 0, 0, 1, 0);
    let (device_major, device_minor, special_major, special_minor) = (0, 0, 0, 0);
    let checksum = 0;
    archive.extend(MAGIC.bytes());
    for field in [
        inode,
        mode,
        owner,
        group,
        links,
        modified,
        size,
        device_major,
        device_minor,
        special_major,
        special_minor,
        path_size,
        checksum,
    ] {
        archive.extend(format!("{field:08x}").bytes());
    }
    archive.extend(path.bytes());
    archive.push(0);
    align(archive);
    archive.extend(content);
    align(archive);
}

fn align(archive: &mut Vec<u8>) {
    archive.resize(archive.len().next_multiple_of(ALIGNMENT), 0);
}
