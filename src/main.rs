#![no_main]
#![no_std]
#![forbid(unsafe_code)]

use core::fmt::Write;
use core::hint::spin_loop;
use domi::{Command, parse_command};
use uefi::proto::console::text::{Key, ScanCode};
use uefi::{ResultExt, Status, boot, entry, runtime, system};

const INPUT_CAPACITY: usize = 128;

#[entry]
fn main() -> Status {
    match run() {
        Ok(()) => Status::SUCCESS,
        Err(error) => error.status(),
    }
}

fn run() -> uefi::Result<()> {
    system::with_stdout(|stdout| stdout.clear())?;
    write_stdout(|stdout| {
        writeln!(stdout, "Domi {}", env!("CARGO_PKG_VERSION"))?;
        writeln!(stdout, "UEFI text environment | Rust")?;
        writeln!(stdout, "Type 'help' to list available commands.\n")
    })?;

    let mut buffer = [0; INPUT_CAPACITY];

    loop {
        write_stdout(|stdout| write!(stdout, "domi> "))?;
        let length = read_line(&mut buffer)?;

        match parse_command(&buffer[..length]) {
            Command::About => print_about()?,
            Command::Clear => system::with_stdout(|stdout| stdout.clear())?,
            Command::Exit => return Ok(()),
            Command::Help => print_help()?,
            Command::Reboot => {
                runtime::reset(runtime::ResetType::COLD, Status::SUCCESS, None);
                loop {
                    spin_loop();
                }
            }
            Command::Shutdown => {
                runtime::reset(runtime::ResetType::SHUTDOWN, Status::SUCCESS, None);
                loop {
                    spin_loop();
                }
            }
            Command::Version => {
                write_stdout(|stdout| writeln!(stdout, "Domi {}", env!("CARGO_PKG_VERSION")))?
            }
            Command::Unknown => write_stdout(|stdout| {
                writeln!(
                    stdout,
                    "Unknown command. Type 'help' for available commands."
                )
            })?,
        }
    }
}

fn read_line(buffer: &mut [u8]) -> uefi::Result<usize> {
    let mut length = 0;

    loop {
        let key = system::with_stdin(|input| {
            let event = input.wait_for_key_event()?;
            boot::wait_for_event(&[event]).discard_errdata()?;
            input.read_key()
        })?;

        match key {
            Some(Key::Printable(character)) => {
                let code = u16::from(character);
                match code {
                    0x0D | 0x0A => {
                        write_stdout(|stdout| writeln!(stdout))?;
                        return Ok(length);
                    }
                    0x08 | 0x7F if length > 0 => {
                        length -= 1;
                        write_stdout(|stdout| write!(stdout, "\u{8} \u{8}"))?;
                    }
                    0x20..=0x7E if length < buffer.len() => {
                        buffer[length] = code as u8;
                        length += 1;
                        write_stdout(|stdout| write!(stdout, "{}", char::from(code as u8)))?;
                    }
                    _ => {}
                }
            }
            Some(Key::Special(ScanCode::DELETE)) if length > 0 => {
                length -= 1;
                write_stdout(|stdout| write!(stdout, "\u{8} \u{8}"))?;
            }
            _ => {}
        }
    }
}

fn write_stdout<F>(mut write: F) -> uefi::Result<()>
where
    F: FnMut(&mut uefi::proto::console::text::Output) -> core::fmt::Result,
{
    system::with_stdout(|stdout| write(stdout)).map_err(|_| Status::DEVICE_ERROR.into())
}

fn print_about() -> uefi::Result<()> {
    write_stdout(|stdout| {
        writeln!(
            stdout,
            "Domi is a Rust-based, UEFI-native text environment."
        )?;
        writeln!(
            stdout,
            "This release runs as a firmware application; a standalone kernel and hardware drivers are future work."
        )
    })
}

fn print_help() -> uefi::Result<()> {
    write_stdout(|stdout| {
        writeln!(stdout, "Available commands:")?;
        writeln!(stdout, "  about     Describe this Domi release")?;
        writeln!(stdout, "  clear     Clear the terminal")?;
        writeln!(stdout, "  exit      Return to the firmware boot manager")?;
        writeln!(stdout, "  help      Show this command list")?;
        writeln!(stdout, "  reboot    Restart the system")?;
        writeln!(stdout, "  shutdown  Power off the system")?;
        writeln!(stdout, "  version   Show the Domi version")
    })
}
