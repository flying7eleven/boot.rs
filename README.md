# boot.rs

A UEFI boot manager for x86_64 in Rust, built to learn how UEFI and booting work. [PLAN.md](PLAN.md) describes scope and milestones.

It reads its boot entries from `loader/entries/*.conf` on the partition it was started from. The files follow the [Boot Loader Specification](https://uapi-group.org/specifications/specs/boot_loader_specification/). They start Linux kernels (`linux`) or any other EFI program (`efi`), such as the UEFI shell:

```
title UEFI shell
efi /EFI/tools/shellx64.efi
```

The program must be on the same partition. When it exits, the menu opens, unless it is disabled. Entries for other architectures or unified kernel images are hidden, broken ones are reported in the menu.

`loader/loader.conf` takes these settings of [systemd-boot](https://www.freedesktop.org/software/systemd/man/latest/loader.conf.html):

- `timeout`: seconds until the default entry boots, `menu-force` to wait for a choice, or `menu-disabled` to never show the menu. Without it, the default entry boots at once unless a key is pressed during startup.
- `default`: a pattern such as `arch-*.conf` for the file name of the default entry. Without a match, the first entry is the default.
- `editor`: `no` turns off editing the command line. It is on by default, which lets anyone at the keyboard start a root shell on an unencrypted system.

In the menu, the arrow keys, Home and End select an entry and Enter boots it. `e` edits its command line first. The change applies to that boot only. On a serial console, the firmware may not understand the Home, End and Delete keys of your terminal and take them for Esc.

When a boot fails, the menu opens and shows the error, unless it is disabled.

On machines with a TPM 2.0, boot.rs records what decides about the boot, with the same events as systemd-boot: `loader.conf` in PCR 5 and the command line, as edited, in PCR 12. An empty command line is neither passed on nor recorded. If recording fails, it shows a warning and boots anyway.

## Development

You need [rustup](https://rustup.rs), a C compiler for linking, QEMU, the OVMF firmware, the TPM emulator swtpm and a Linux kernel for the tests to boot:

- Arch: `pacman -S gcc qemu-system-x86 edk2-ovmf swtpm`. The installed `linux` package provides the kernel.
- Ubuntu: `apt install gcc qemu-system-x86 ovmf swtpm`. Installed kernels are readable by root only, so copy `/boot/vmlinuz` to a readable file and point `LINUX_KERNEL` to it. AppArmor may keep swtpm from talking to QEMU, [ci.yml](.github/workflows/ci.yml) has the missing rule.

`LINUX_KERNEL` selects another kernel image. `OVMF_CODE` and `OVMF_VARS`, set together, select another firmware. Relative paths start at the repository root.

- `cargo test` runs all tests, including those that boot QEMU
- `cargo xtask run` boots a minimal Linux on your terminal, by way of the menu; quit with `Ctrl-A X`
- `cargo clippy` only checks the packages that run on the host, [ci.yml](.github/workflows/ci.yml) has the commands for the others

QEMU uses KVM when `/dev/kvm` is accessible and slower emulation otherwise.

The parsers, the order of boot entries and the command-line editor are fuzzed with a nightly compiler and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```sh
mkdir -p fuzz/corpus/entry
cargo +nightly fuzz run entry fuzz/corpus/entry fuzz/seeds/entry
cargo +nightly fuzz run config
cargo +nightly fuzz run order
cargo +nightly fuzz run editor
```

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
