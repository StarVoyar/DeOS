use core::future::Future;
use core::pin::Pin;
use core::task::{Context, Poll};

use crate::filesystem::{FsError, RamFs};
use crate::memory::PageAllocator;
use crate::shell::{Command, parse_command};

use super::drivers;

const LINE_CAPACITY: usize = 128;

pub struct TerminalTask<'a> {
    filesystem: &'a mut RamFs,
    pages: &'a PageAllocator,
    line: [u8; LINE_CAPACITY],
    length: usize,
    prompted: bool,
}

impl<'a> TerminalTask<'a> {
    pub fn new(filesystem: &'a mut RamFs, pages: &'a PageAllocator) -> Self {
        Self {
            filesystem,
            pages,
            line: [0; LINE_CAPACITY],
            length: 0,
            prompted: false,
        }
    }

    fn receive(&mut self, byte: u8) {
        match byte {
            b'\r' | b'\n' => {
                crate::kprint!("\n");
                self.execute();
                self.length = 0;
                self.prompted = false;
            }
            0x08 | 0x7f if self.length > 0 => {
                self.length -= 1;
                crate::kprint!("\x08 \x08");
            }
            0x20..=0x7e if self.length < self.line.len() => {
                self.line[self.length] = byte;
                self.length += 1;
                drivers::write_serial_byte(byte);
            }
            _ => {}
        }
    }

    fn execute(&mut self) {
        match parse_command(&self.line[..self.length]) {
            Command::About => {
                crate::kprint!("Domi is a standalone x86_64 kernel with an original Rust core.\n")
            }
            Command::Cat(path) => match self.filesystem.read(path) {
                Ok(contents) => {
                    for byte in contents {
                        drivers::write_serial_byte(*byte);
                    }
                    crate::kprint!("\n");
                }
                Err(FsError::NotFound) => crate::kprint!("cat: file not found\n"),
                Err(_) => crate::kprint!("cat: invalid path\n"),
            },
            Command::Clear => crate::kprint!("\x1b[2J\x1b[H"),
            Command::Help => print_help(),
            Command::List => {
                for path in self.filesystem.files() {
                    for byte in path {
                        drivers::write_serial_byte(*byte);
                    }
                    crate::kprint!("\n");
                }
            }
            Command::Memory => crate::kprint!(
                "{} free pages ({} MiB)\n",
                self.pages.free_pages(),
                self.pages.free_pages() * 4 / 1024
            ),
            Command::Reboot => super::arch::x86_64::reboot(),
            Command::Version => {
                crate::kprint!("Domi kernel {}\n", env!("CARGO_PKG_VERSION"));
            }
            Command::Write { path, contents } => match self.filesystem.write(path, contents) {
                Ok(()) => crate::kprint!("wrote {} bytes\n", contents.len()),
                Err(error) => print_fs_error(error),
            },
            Command::Unknown => crate::kprint!("Unknown command. Type 'help'.\n"),
        }
    }
}

impl Future for TerminalTask<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        if !this.prompted {
            crate::kprint!("domi> ");
            this.prompted = true;
        }

        for _ in 0..256 {
            let Some(byte) = drivers::try_read_serial_byte() else {
                break;
            };
            this.receive(byte);
        }

        Poll::Pending
    }
}

fn print_help() {
    crate::kprint!("Commands:\n");
    crate::kprint!("  about                 describe this kernel\n");
    crate::kprint!("  clear                 clear the terminal\n");
    crate::kprint!("  help                  show commands\n");
    crate::kprint!("  ls                    list RAM files\n");
    crate::kprint!("  mem                   show free physical pages\n");
    crate::kprint!("  cat <path>            print a file\n");
    crate::kprint!("  write <path> <text>   create or replace a RAM file\n");
    crate::kprint!("  version               show the kernel version\n");
    crate::kprint!("  reboot                restart the machine\n");
}

fn print_fs_error(error: FsError) {
    match error {
        FsError::InvalidPath | FsError::PathTooLong => crate::kprint!("write: invalid path\n"),
        FsError::FileTooLarge => crate::kprint!("write: file exceeds the 1024-byte limit\n"),
        FsError::NoSpace => crate::kprint!("write: RAM filesystem is full\n"),
        FsError::NotFound => crate::kprint!("write: file not found\n"),
    }
}
