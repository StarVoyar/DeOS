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
const DEFAULT_DIRECTORY: &[u8] = b"/home/user";

pub struct TerminalTask<'a> {
    filesystem: &'a mut RamFs,
    pages: &'a PageAllocator,
    line: [u8; LINE_CAPACITY],
    length: usize,
    prompted: bool,
    current_directory: [u8; SCRIPT_PATH_CAPACITY],
    current_directory_len: usize,
}

impl<'a> TerminalTask<'a> {
    pub fn new(filesystem: &'a mut RamFs, pages: &'a PageAllocator) -> Self {
        Self {
            filesystem,
            pages,
            line: [0; LINE_CAPACITY],
            length: 0,
            prompted: false,
            current_directory: {
                let mut path = [0; SCRIPT_PATH_CAPACITY];
                path[..DEFAULT_DIRECTORY.len()].copy_from_slice(DEFAULT_DIRECTORY);
                path
            },
            current_directory_len: DEFAULT_DIRECTORY.len(),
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
            Command::Cat(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                match self.resolve_path(path, &mut resolved) {
                    Ok(path) => match self.filesystem.read(path) {
                        Ok(contents) => {
                            write_bytes(contents);
                            crate::kprint!("\n");
                            true
                        }
                        Err(error) => {
                            print_path_error("cat", error);
                            !in_script
                        }
                    },
                    Err(error) => {
                        print_path_error("cat", error);
                        !in_script
                    }
                }
            }
            Command::ChangeDirectory(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                let target = match path {
                    Some(path) => self.resolve_path(path, &mut resolved),
                    None => Ok(DEFAULT_DIRECTORY),
                };
                match target {
                    Ok(path) if self.filesystem.is_dir(path) => {
                        self.current_directory[..path.len()].copy_from_slice(path);
                        self.current_directory_len = path.len();
                        true
                    }
                    Ok(_) => {
                        crate::kprint!("cd: directory not found\n");
                        !in_script
                    }
                    Err(error) => {
                        print_path_error("cd", error);
                        !in_script
                    }
                }
            }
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
            Command::CreateDirectory(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                match self.resolve_path(path, &mut resolved) {
                    Ok(path) => match self.filesystem.mkdir(path) {
                        Ok(()) => true,
                        Err(error) => {
                            print_path_error("mkdir", error);
                            !in_script
                        }
                    },
                    Err(error) => {
                        print_path_error("mkdir", error);
                        !in_script
                    }
                }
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
            Command::List(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                let directory = match path {
                    Some(path) => self.resolve_path(path, &mut resolved),
                    None => Ok(&self.current_directory[..self.current_directory_len]),
                };
                match directory.and_then(|path| self.filesystem.entries(path)) {
                    Ok(entries) => {
                        for entry in entries {
                            write_bytes(entry.name);
                            if entry.kind == crate::filesystem::EntryKind::Directory {
                                crate::kprint!("/");
                            }
                            crate::kprint!("\n");
                        }
                        true
                    }
                    Err(error) => {
                        print_path_error("ls", error);
                        !in_script
                    }
                }
            }
            Command::Memory => {
                crate::kprint!(
                    "{} free pages ({} MiB)\n",
                    self.pages.free_pages(),
                    self.pages.free_pages() * 4 / 1024
                );
                true
            }
            Command::PrintWorkingDirectory => {
                write_bytes(&self.current_directory[..self.current_directory_len]);
                crate::kprint!("\n");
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
            Command::RemoveDirectory(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                match self.resolve_path(path, &mut resolved) {
                    Ok(path) => match self.filesystem.rmdir(path) {
                        Ok(()) => true,
                        Err(error) => {
                            print_path_error("rmdir", error);
                            !in_script
                        }
                    },
                    Err(error) => {
                        print_path_error("rmdir", error);
                        !in_script
                    }
                }
            }
            Command::RemoveFile(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                match self.resolve_path(path, &mut resolved) {
                    Ok(path) => match self.filesystem.remove_file(path) {
                        Ok(()) => true,
                        Err(error) => {
                            print_path_error("rm", error);
                            !in_script
                        }
                    },
                    Err(error) => {
                        print_path_error("rm", error);
                        !in_script
                    }
                }
            }
            Command::Touch(path) => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                match self.resolve_path(path, &mut resolved) {
                    Ok(path) => match self.filesystem.touch(path) {
                        Ok(()) => true,
                        Err(error) => {
                            print_path_error("touch", error);
                            !in_script
                        }
                    },
                    Err(error) => {
                        print_path_error("touch", error);
                        !in_script
                    }
                }
            }
            Command::Version => {
                crate::kprint!("Domi kernel {}\n", env!("CARGO_PKG_VERSION"));
                true
            }
            Command::Write { path, contents } => {
                let mut resolved = [0; SCRIPT_PATH_CAPACITY];
                match self.resolve_path(path, &mut resolved) {
                    Ok(path) => match self.filesystem.write(path, contents) {
                        Ok(()) => {
                            crate::kprint!("wrote {} bytes\n", contents.len());
                            true
                        }
                        Err(error) => {
                            print_path_error("write", error);
                            !in_script
                        }
                    },
                    Err(error) => {
                        print_path_error("write", error);
                        !in_script
                    }
                }
            }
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

    fn resolve_path<'b>(
        &self,
        path: &[u8],
        output: &'b mut [u8; SCRIPT_PATH_CAPACITY],
    ) -> Result<&'b [u8], FsError> {
        if path.is_empty() {
            return Err(FsError::InvalidPath);
        }

        let absolute = path.starts_with(b"/");
        output[0] = b'/';
        let mut length = 1;
        if !absolute {
            let directory = &self.current_directory[..self.current_directory_len];
            output[..directory.len()].copy_from_slice(directory);
            length = directory.len();
        }

        for component in path.split(|byte| *byte == b'/') {
            match component {
                b"" | b"." => continue,
                b".." => {
                    if length > 1 {
                        length = output[..length]
                            .iter()
                            .rposition(|byte| *byte == b'/')
                            .unwrap_or(0)
                            .max(1);
                    }
                }
                component => {
                    let separator = usize::from(length > 1);
                    let new_length = length
                        .checked_add(separator)
                        .and_then(|length| length.checked_add(component.len()))
                        .ok_or(FsError::PathTooLong)?;
                    if new_length > output.len() {
                        return Err(FsError::PathTooLong);
                    }
                    if separator != 0 {
                        output[length] = b'/';
                        length += 1;
                    }
                    output[length..new_length].copy_from_slice(component);
                    length = new_length;
                }
            }
        }

        if output[..length]
            .iter()
            .any(|byte| *byte < 0x20 || *byte == 0x7f)
        {
            return Err(FsError::InvalidPath);
        }
        Ok(&output[..length])
    }

    fn authorize_script(&self, script_path: &[u8]) {
        let mut path_buffer = [0; SCRIPT_PATH_CAPACITY];
        let filesystem_path = match self.resolve_path(script_path, &mut path_buffer) {
            Ok(path) => path,
            Err(error) => {
                print_path_error("auth", error);
                return;
            }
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
        let filesystem_path = match self.resolve_path(script_path, &mut path_buffer) {
            Ok(path) => path,
            Err(error) => {
                print_path_error("domiscript", error);
                return;
            }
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
            crate::kprint!("domi:");
            write_bytes(&this.current_directory[..this.current_directory_len]);
            crate::kprint!("$ ");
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
    crate::kprint!("  ls [path]             list directory contents\n");
    crate::kprint!("  cd [path]             change directory\n");
    crate::kprint!("  pwd                   show current directory\n");
    crate::kprint!("  mkdir <path>          create a directory\n");
    crate::kprint!("  mem                   show free physical pages\n");
    crate::kprint!("  cat <path>            print a file\n");
    crate::kprint!("  touch <path>          create an empty file\n");
    crate::kprint!("  write <path> <text>   create or replace a RAM file\n");
    crate::kprint!("  rm <path>             remove a file\n");
    crate::kprint!("  rmdir <path>          remove an empty directory\n");
    crate::kprint!("  domiscript ./file.ds  run a Domi script\n");
    crate::kprint!("  ./file.ds             run a Domi script\n");
    crate::kprint!("  auth ./file.ds        admin script authorization (unavailable)\n");
    crate::kprint!("  version               show the kernel version\n");
    crate::kprint!("  reboot                restart the machine\n");
}

fn print_path_error(operation: &str, error: FsError) {
    match (operation, error) {
        (_, FsError::InvalidPath | FsError::PathTooLong) => {
            crate::kprint!("{}: invalid or overlong path\n", operation)
        }
        (_, FsError::FileTooLarge) => crate::kprint!("{}: file is too large\n", operation),
        (_, FsError::NoSpace) => crate::kprint!("{}: filesystem capacity reached\n", operation),
        (_, FsError::NotFound) => crate::kprint!("{}: path not found\n", operation),
        (_, FsError::NotDirectory) => crate::kprint!("{}: path is not a directory\n", operation),
        (_, FsError::IsDirectory) => crate::kprint!("{}: path is a directory\n", operation),
        ("rmdir", FsError::DirectoryNotEmpty) => {
            crate::kprint!("rmdir: directory is not empty\n")
        }
        (_, FsError::DirectoryNotEmpty) => {
            crate::kprint!("{}: directory is not empty\n", operation)
        }
        (_, FsError::AlreadyExists) => crate::kprint!("{}: path already exists\n", operation),
    }
}
