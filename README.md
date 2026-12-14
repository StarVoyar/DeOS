# Domi

Domi is an experimental, text-only operating-system project written in Rust.
The current bootable release is a native x86_64 UEFI application that provides
an interactive terminal using the firmware's text input and output protocols.
It does not include a graphical interface.

> **Current scope:** Domi runs as a UEFI application and still relies on
> firmware boot services. It is not yet a standalone kernel and does not
> provide its own memory manager, scheduler, filesystem, or hardware drivers.

## Requirements

- Rust 1.95 or newer, with the `x86_64-unknown-uefi` target installed
- GNU Make
- For disk images: `gdisk`, `dosfstools`, and `mtools`
- For emulation: QEMU for x86_64 and OVMF

Install the Rust target with:

```sh
rustup target add x86_64-unknown-uefi
```

The project does not install system packages automatically.

## Build and test

```sh
make check
make test
make fmt
make lint
make build
```

The UEFI executable is written to
`target/x86_64-unknown-uefi/release/domi.efi`. Unit tests run on the host
target and cover the terminal command parser.

## Create and boot a disk image

```sh
make image
make run
```

`make image` creates `build/Domi.img` with a GPT EFI System Partition and the
removable-media boot path `EFI/BOOT/BOOTX64.EFI`. `make run` starts it with
QEMU and OVMF. The default firmware paths are
`/usr/share/OVMF/OVMF_CODE_4M.fd` and `/usr/share/OVMF/OVMF_VARS_4M.fd`; set
`OVMF_CODE` and `OVMF_VARS` if your distribution uses different paths.

The image is intended for virtual machines and test media. Verify the target
device before writing it to physical storage.

## Terminal commands

The Domi shell accepts `help`, `about`, `version`, `clear`, `reboot`, `shutdown`,
and `exit`. Commands are case-insensitive; input is limited to 128 printable
ASCII characters per line.

## Project layout

- `src/lib.rs` contains the no-std command parser and its host-side tests.
- `src/main.rs` is the UEFI application and terminal loop.
- `scripts/` contains the disk-image and QEMU launch helpers.
- `.github/workflows/ci.yml` checks formatting, tests, lint, and the UEFI build.

## Next milestone

The next architectural step is a separate Rust kernel loaded by a UEFI
bootloader. That work requires a defined boot-information contract, memory-map
ownership, page-table setup, and a kernel-owned console before firmware boot
services can be safely exited.
