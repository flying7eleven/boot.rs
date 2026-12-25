# boot.rs

A UEFI boot manager for x86_64 in Rust, built to learn how UEFI and booting work. [PLAN.md](PLAN.md) describes scope and milestones.

It boots the entry `loader/entries/linux.conf` on the partition it was started from. The file follows the [Boot Loader Specification](https://uapi-group.org/specifications/specs/boot_loader_specification/), of which the keys `linux`, `initrd` and `options` are supported.

## Development

You need [rustup](https://rustup.rs), a C compiler for linking, QEMU, the OVMF firmware and a Linux kernel for the tests to boot:

- Arch: `pacman -S gcc qemu-system-x86 edk2-ovmf`. The installed `linux` package provides the kernel.
- Ubuntu: `apt install gcc qemu-system-x86 ovmf`. Installed kernels are readable by root only, so copy `/boot/vmlinuz` to a readable file and point `LINUX_KERNEL` to it.

`LINUX_KERNEL` selects another kernel image. `OVMF_CODE` and `OVMF_VARS`, set together, select another firmware. Relative paths start at the repository root.

- `cargo test` runs all tests, including those that boot QEMU
- `cargo xtask run` boots a minimal Linux on your terminal; quit with `Ctrl-A X`
- `cargo clippy` only checks the packages that run on the host, [ci.yml](.github/workflows/ci.yml) has the commands for the others

QEMU uses KVM when `/dev/kvm` is accessible and slower emulation otherwise.

The parser of boot entries is fuzzed with a nightly compiler and [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz):

```sh
mkdir -p fuzz/corpus/entry
cargo +nightly fuzz run entry fuzz/corpus/entry fuzz/seeds/entry
```

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
