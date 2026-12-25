# boot.rs

A UEFI boot manager for x86_64 in Rust, built to learn how UEFI and booting work. [PLAN.md](PLAN.md) describes scope and milestones.

## Development

You need [rustup](https://rustup.rs), QEMU and the OVMF firmware:

- Arch: `pacman -S qemu-system-x86 edk2-ovmf`
- Ubuntu: `apt install qemu-system-x86 ovmf`

For firmware in other places, set both `OVMF_CODE` and `OVMF_VARS` to the paths of the image files. Relative paths start at the repository root.

- `cargo test` runs all tests, including those that boot QEMU
- `cargo xtask run` boots the loader on your terminal; quit with `Ctrl-A X`
- `cargo clippy -p loader --target x86_64-unknown-uefi` checks the loader, which plain `cargo clippy` skips

QEMU uses KVM when `/dev/kvm` is accessible and slower emulation otherwise.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
