# Plan: boot.rs, a UEFI boot manager in Rust

A test-driven UEFI boot manager for x86_64 that starts Linux through its EFI stub. Built to learn how UEFI and booting work.

## Problem

Booting is a black box when you only use finished bootloaders. systemd-boot and Limine already solve the practical problem, so this project is justified by what is learned building it.

## Users

The author, on x86_64 UEFI machines. The repository is public, but supporting other users is not a goal.

## Scope

### In scope

- Boot Loader Specification Type #1 entries from `loader/entries/*.conf` on the partition the loader was started from
- Linux via `LoadImage`/`StartImage`, with command line and one or more initrds (initrd passed through the `LoadFile2` protocol)
- Text menu with timeout and default entry (`loader/loader.conf`, a small subset of the systemd-boot keys)
- Editing the command line in the menu, for one boot only
- Starting other EFI programs through explicit entries with the `efi` key
- Measured boot: `loader.conf` into PCR 5, command line into PCR 12, using systemd-boot's event formats. No TPM: skip. Failed measurement: warn and boot

### Out of scope

- Secure Boot, Unified Kernel Images, boot counting, graphical menu
- Own kernel format, BIOS boot, architectures other than x86_64
- XBOOTLDR partition, automatic detection of Windows or the UEFI shell
- An installer; installation on real machines

## Success

- One command runs all host and QEMU tests, locally and in GitHub Actions
- In QEMU, a real Linux kernel started by boot.rs runs a minimal initrd that prints a known marker and the expected command line on the serial console
- PCR 5 and 12 match values computed independently by the test
- Parser fuzz targets run in CI without a crash

## Architecture

- `core`: `no_std` library with parsing, sorting, menu and editor state. No UEFI dependency, tested on the host
- `loader`: thin UEFI application on the `uefi` crate, tested in QEMU
- `test-app`: EFI program that prints the command line and initrd it received
- `init`: the only program of the Linux system that tests boot, prints the command line and a file from the initrd
- `xtask`: builds the boot partition, runs QEMU, checks serial output
- `fuzz`: `cargo-fuzz` targets, the only part that needs nightly

## Milestones

Work stops for review after each milestone.

1. **Harness:** workspace, pinned stable toolchain, QEMU test that sees a greeting from the loader, CI
2. **Boot one entry:** entry parser with fuzz target, path conversion, `test-app` started with command line and initrd, then the real Linux kernel
3. **Choose an entry:** discovery, filtering, version sorting, `loader.conf` parser with fuzz target, menu, timeout, default, readable errors on failure
4. **Command-line editor**
5. **Other EFI programs,** returning to the menu when they exit
6. **Measured boot,** tested with a software TPM (`swtpm`)

## Working agreement

- Red, green, refactor. A commit holds a test and the code that makes it pass, so every commit is green
- Commits go directly to `main`, format `:sparkles: (efi): message`, GPG-signed, no co-author attribution
- Pushes only after the milestone review
- License: MIT OR Apache-2.0

## Risks and unknowns

- Arch (local) and Ubuntu (CI) ship different QEMU and firmware versions, in different paths. A test can pass in one and fail in the other
- With KVM's own interrupt controller, OVMF sometimes hangs on machines with a TPM. The tests use QEMU's split one instead; the fault behind it is unknown
- Without KVM the tests run under slow emulation, which matters most for the Linux test
- Providing `LoadFile2` means firmware calls back into our unsafe code, and the provider must outlive the kernel's use of it
- OVMF is well-behaved. Passing in QEMU does not prove real firmware works

## Open questions

- What would make this not worth continuing?
- When Secure Boot returns: own keys only, and how is the initrd protected? Already decided: the command-line editor is disabled while it is active
