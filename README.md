# Domi

Domi is an original x86_64 operating-system project built around a small Rust
kernel, explicit hardware boundaries, and a serial-first terminal. It is not a
Linux-derived distribution or a Linux source-code clone.

## What boots today

The UEFI application allocates a dedicated kernel stack, exits UEFI boot
services, then transfers control through x86_64 assembly. The kernel no longer
uses UEFI console or memory-allocation services. Its current subsystems are:

- **Memory:** a physical page allocator initialized from the final UEFI memory
  map. It reuses conventional and reclaimed boot-services pages and reserves
  the first MiB.
- **Hardware:** a freestanding C 16550 COM1 driver with x86 port I/O. Assembly
  switches to the dedicated kernel stack during handoff.
- **Scheduling:** a fixed-capacity cooperative Future executor. Tasks yield at
  poll boundaries; this milestone does not provide preemption.
- **Files:** a bounded, hierarchical RAM filesystem with directories, nested
  paths, and familiar `ls`, `cd`, `pwd`, `mkdir`, `touch`, `cat`, `write`,
  `rm`, and `rmdir` commands. It starts with `/bin`, `/dev`, `/etc`, `/home`,
  `/tmp`, `/usr`, and `/var`; files are volatile and are lost on reboot.
- **Shell:** a text-only serial terminal with built-in commands and the
  Domiscript interpreter. `auth` fails closed until Domi has users and
  privilege isolation.

This is a real post-UEFI kernel foundation, not a finished general-purpose OS.
The kernel currently inherits UEFI page tables, is single-core, has no
interrupt-driven scheduling, user mode, process isolation, persistent block
filesystem, or non-serial keyboard/display driver. These are explicit
engineering milestones, not features claimed as complete.

## Source layout

```text
build.rs                         Freestanding C-to-UEFI object build
src/
  main.rs                        UEFI loader and ExitBootServices handoff
  filesystem.rs                  Bounded in-memory filesystem
  memory.rs                      Physical page allocator
  scheduler.rs                   Cooperative task executor
  shell.rs                       Command parsing
  kernel/
    mod.rs                       Kernel entry and memory-map adoption
    console.rs                   Kernel formatting over serial
    shell.rs                     Terminal task
    arch/x86_64/
      entry.S                    Kernel stack handoff
    drivers/uart.c               Polled 16550 serial driver
scripts/                          Disk image and QEMU helpers
```

## Files and Domiscript

The RAM filesystem starts the terminal in `/home/user`. Paths can be absolute
or relative; `.` and `..` are normalized, and files can only be created inside
existing directories. For example:

```text
mkdir projects
cd projects
touch notes.txt
write notes.txt My first Domi file
cat notes.txt
pwd
cd ..
ls
```

The filesystem is intentionally small: it supports 16 files and 16
directories, paths up to 64 bytes, and files up to 1 KiB. It is an in-memory
filesystem, not a Linux disk format; all files reset on reboot. The GPT/FAT EFI
partition is currently used only to load the bootloader.

Domiscript runs small `.ds` files from the volatile RAM filesystem. Commands
are separated by newlines or semicolons; blank lines and lines beginning with
`#` are ignored. For example:

```text
write example.ds echo Hello from Domi; version
./example.ds
domiscript ./example.ds
```

Scripts are limited to 1 KiB, 64 commands, and 128 bytes per command. They can
use Domi's built-in commands, but do not yet support shell variables, loops,
processes, or pipelines. `reboot`, nested scripts, and `auth` are rejected
inside scripts. The `auth ./example.ds` command intentionally does not run the
script: it fails closed until Domi has real user accounts and privilege
isolation. This kernel currently runs its terminal in ring 0, so a password
prompt alone would not provide a genuine `sudo`-like security boundary.

## Requirements

- Rust 1.95 or newer and the `x86_64-unknown-uefi` target
- Clang for the freestanding C driver
- GNU Make
- For disk images: `gdisk`, `dosfstools`, and `mtools`
- For emulation: QEMU for x86_64 and OVMF

```sh
rustup target add x86_64-unknown-uefi
```

System packages are intentionally not installed by project scripts.

## Build, test, and boot

```sh
make check
make test
make fmt
make lint
make build
make image
make run
```

`make image` creates `build/Domi.img` with an EFI System Partition and
`EFI/BOOT/BOOTX64.EFI`. `make run` starts QEMU in text/serial mode. Set
`OVMF_CODE` and `OVMF_VARS` if OVMF is installed outside
`/usr/share/OVMF/OVMF_CODE_4M.fd` and
`/usr/share/OVMF/OVMF_VARS_4M.fd`.

Host-side unit tests cover page-range accounting, hierarchical filesystem
operations and bounds, command parsing, and executor task lifecycle. The
target build links the C driver and assembly handoff into the UEFI-loadable
kernel image.

## Design direction

Domi aims to explore a compact, auditable kernel architecture rather than
reproduce Linux's interfaces or implementation. Claims of being “better than
Linux” would require defined workloads and measurements; this repository makes
no such claim. The next major milestones are owned page tables, interrupts and
preemption, persistent storage, and hardware-independent driver interfaces.
