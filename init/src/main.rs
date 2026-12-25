//! The only program of the Linux system that tests boot. Prints what the
//! loader handed to the kernel.

use std::{fs, io, thread};

use rustix::mount::{MountFlags, mount};

fn main() -> io::Result<()> {
    mount("proc", "/proc", "proc", MountFlags::empty(), None)?;
    let options = fs::read_to_string("/proc/cmdline")?;
    println!("init: command line [{}]", options.trim_end());
    println!("init: message [{}]", fs::read_to_string("/message")?);
    // The kernel panics when its first process exits.
    loop {
        thread::park();
    }
}
