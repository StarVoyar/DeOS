use core::future::Future;
use core::pin::Pin;
use core::task::{Context, Poll};

use crate::filesystem::{FsError, RamFs};
use crate::memory::PageAllocator;
use crate::shell::{Command, ScriptLines, parse_command};

use super::drivers;

const LINE_CAPACITY: usize = 128;
const SCRIPT_PATH_CAPACITY: usize = 64;
const SCRIPT_SIZE_LIMIT: usize = 1024;
const SCRIPT_COMMAND_LIMIT: usize = 64;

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
        let mut line = [0; LINE_CAPACITY];
        line[..self.length].copy_from_slice(&self.line[..self.length]);
        let length = self.length;
        self.execute_command(parse_command(&line[..length]), false);
    }

    fn execute_command(&mut self, command: Command<'_>, in_script: bool) -> bool {
        match command {
            Command::About => {
                crate::kprint!("Domi is a standalone x86_64 kernel with an original Rust core.\n");
                true
            }
            Command::Cat(path) => match self.filesystem.read(path) {
                Ok(contents) => {
                    write_bytes(contents);
                    crate::kprint!("\n");
                    true
                }
                Err(FsError::NotFound) => {
                    crate::kprint!("cat: file not found\n");
                    !in_script
                }
                Err(_) => {
                    crate::kprint!("cat: invalid path\n");
                    !in_script
                }
            },
            Command::Auth(_) if in_script => {
                crate::kprint!("domiscript: auth is not allowed inside scripts\n");
                false
            }
            Command::Auth(path) => {
                self.authorize_script(path);
                true
            }
            Command::Clear => {
                crate::kprint!("\x1b[2J\x1b[H");
                true
            }
            Command::Echo(text) => {
                write_bytes(text);
                crate::kprint!("\n");
                true
            }
            Command::Help => {
                print_help();
                true
            }
            Command::List => {
                for path in self.filesystem.files() {
                    write_bytes(path);
                    crate::kprint!("\n");
                }
                true
            }
            Command::Memory => {
                crate::kprint!(
                    "{} free pages ({} MiB)\n",
                    self.pages.free_pages(),
                    self.pages.free_pages() * 4 / 1024
                );
                true
            }
            Command::Reboot if in_script => {
                crate::kprint!("domiscript: reboot is not allowed inside scripts\n");
                false
            }
            Command::Reboot => super::arch::x86_64::reboot(),
            Command::RunScript(_) if in_script => {
                crate::kprint!("domiscript: nested scripts are not allowed\n");
                false
            }
            Command::RunScript(path) => {
                self.run_script(path);
                true
            }
            Command::Version => {
                crate::kprint!("Domi kernel {}\n", env!("CARGO_PKG_VERSION"));
                true
            }
            Command::Write { path, contents } => match self.filesystem.write(path, contents) {
                Ok(()) => {
                    crate::kprint!("wrote {} bytes\n", contents.len());
                    true
                }
                Err(error) => {
                    print_fs_error(error);
                    !in_script
                }
            },
            Command::Unknown if in_script => {
                crate::kprint!("domiscript: unsupported command; script stopped\n");
                false
            }
            Command::Unknown => {
                crate::kprint!("Unknown command. Type 'help'.\n");
                true
            }
        }
    }

    fn authorize_script(&self, script_path: &[u8]) {
        let mut path_buffer = [0; SCRIPT_PATH_CAPACITY];
        let Some(filesystem_path) = resolve_script_path(script_path, &mut path_buffer) else {
            crate::kprint!("auth: invalid script path\n");
            return;
        };

        match self.filesystem.read(filesystem_path) {
            Ok(_) => crate::kprint!(
                "auth: unavailable until Domi has users and privilege isolation; script not run\n"
            ),
            Err(FsError::NotFound) => crate::kprint!("auth: script not found\n"),
            Err(_) => crate::kprint!("auth: invalid script path\n"),
        }
    }

    fn run_script(&mut self, script_path: &[u8]) {
        let mut path_buffer = [0; SCRIPT_PATH_CAPACITY];
        let Some(filesystem_path) = resolve_script_path(script_path, &mut path_buffer) else {
            crate::kprint!("domiscript: invalid script path\n");
            return;
        };

        let mut script = [0; SCRIPT_SIZE_LIMIT];
        let script_length = match self.filesystem.read(filesystem_path) {
            Ok(contents) => {
                let length = contents.len();
                script[..length].copy_from_slice(contents);
                length
            }
            Err(FsError::NotFound) => {
                crate::kprint!("domiscript: script not found\n");
                return;
            }
            Err(_) => {
                crate::kprint!("domiscript: could not read script\n");
                return;
            }
        };

        for (index, line) in ScriptLines::new(&script[..script_length]).enumerate() {
            if index >= SCRIPT_COMMAND_LIMIT {
                crate::kprint!("domiscript: command limit exceeded\n");
                return;
            }
            if line.len() > LINE_CAPACITY {
                crate::kprint!("domiscript: command line is too long\n");
                return;
            }
            if !self.execute_command(parse_command(line), true) {
                return;
            }
        }
    }
}

fn resolve_script_path<'a>(
    script_path: &[u8],
    path_buffer: &'a mut [u8; SCRIPT_PATH_CAPACITY],
) -> Option<&'a [u8]> {
    let relative_path = script_path.strip_prefix(b"./")?;
    let path_length = relative_path.len().checked_add(1)?;
    if path_length > path_buffer.len() {
        return None;
    }

    path_buffer[0] = b'/';
    path_buffer[1..path_length].copy_from_slice(relative_path);
    Some(&path_buffer[..path_length])
}

fn write_bytes(bytes: &[u8]) {
    for byte in bytes {
        drivers::write_serial_byte(*byte);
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
    crate::kprint!("  echo <text>           print text\n");
    crate::kprint!("  help                  show commands\n");
    crate::kprint!("  ls                    list RAM files\n");
    crate::kprint!("  mem                   show free physical pages\n");
    crate::kprint!("  cat <path>            print a file\n");
    crate::kprint!("  write <path> <text>   create or replace a RAM file\n");
    crate::kprint!("  domiscript ./file.ds  run a Domi script\n");
    crate::kprint!("  ./file.ds             run a Domi script\n");
    crate::kprint!("  auth ./file.ds        admin script authorization (unavailable)\n");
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
