#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command<'a> {
    About,
    Auth(&'a [u8]),
    Cat(&'a [u8]),
    ChangeDirectory(Option<&'a [u8]>),
    Clear,
    CreateDirectory(&'a [u8]),
    Echo(&'a [u8]),
    Help,
    List(Option<&'a [u8]>),
    Memory,
    PrintWorkingDirectory,
    Reboot,
    RemoveDirectory(&'a [u8]),
    RemoveFile(&'a [u8]),
    RunScript(&'a [u8]),
    Touch(&'a [u8]),
    Version,
    Write { path: &'a [u8], contents: &'a [u8] },
    Unknown,
}

pub fn parse_command(input: &[u8]) -> Command<'_> {
    let input = trim_ascii(input);
    let (name, arguments) = split_word(input);

    if name.eq_ignore_ascii_case(b"about") && arguments.is_empty() {
        Command::About
    } else if name.eq_ignore_ascii_case(b"auth") {
        let (path, remainder) = split_word(arguments);
        if remainder.is_empty() && is_script_path(path) {
            Command::Auth(path)
        } else {
            Command::Unknown
        }
    } else if name.eq_ignore_ascii_case(b"cat") && !arguments.is_empty() {
        Command::Cat(arguments)
    } else if name.eq_ignore_ascii_case(b"cd") {
        let (path, remainder) = split_word(arguments);
        if remainder.is_empty() {
            Command::ChangeDirectory((!path.is_empty()).then_some(path))
        } else {
            Command::Unknown
        }
    } else if name.eq_ignore_ascii_case(b"clear") && arguments.is_empty() {
        Command::Clear
    } else if name.eq_ignore_ascii_case(b"mkdir") {
        parse_single_path(arguments).map_or(Command::Unknown, Command::CreateDirectory)
    } else if name.eq_ignore_ascii_case(b"domiscript") {
        let (path, remainder) = split_word(arguments);
        if remainder.is_empty() && is_script_path(path) {
            Command::RunScript(path)
        } else {
            Command::Unknown
        }
    } else if name.eq_ignore_ascii_case(b"echo") {
        Command::Echo(arguments)
    } else if name.eq_ignore_ascii_case(b"help") && arguments.is_empty() {
        Command::Help
    } else if name.eq_ignore_ascii_case(b"ls") {
        let (path, remainder) = split_word(arguments);
        if remainder.is_empty() {
            Command::List((!path.is_empty()).then_some(path))
        } else {
            Command::Unknown
        }
    } else if name.eq_ignore_ascii_case(b"mem") && arguments.is_empty() {
        Command::Memory
    } else if name.eq_ignore_ascii_case(b"pwd") && arguments.is_empty() {
        Command::PrintWorkingDirectory
    } else if name.eq_ignore_ascii_case(b"reboot") && arguments.is_empty() {
        Command::Reboot
    } else if name.eq_ignore_ascii_case(b"rm") {
        parse_single_path(arguments).map_or(Command::Unknown, Command::RemoveFile)
    } else if name.eq_ignore_ascii_case(b"rmdir") {
        parse_single_path(arguments).map_or(Command::Unknown, Command::RemoveDirectory)
    } else if name.eq_ignore_ascii_case(b"touch") {
        parse_single_path(arguments).map_or(Command::Unknown, Command::Touch)
    } else if name.eq_ignore_ascii_case(b"version") && arguments.is_empty() {
        Command::Version
    } else if name.eq_ignore_ascii_case(b"write") {
        let (path, contents) = split_word(arguments);
        if path.is_empty() || contents.is_empty() {
            Command::Unknown
        } else {
            Command::Write { path, contents }
        }
    } else if arguments.is_empty() && is_script_path(name) {
        Command::RunScript(name)
    } else {
        Command::Unknown
    }
}

fn parse_single_path(input: &[u8]) -> Option<&[u8]> {
    let (path, remainder) = split_word(input);
    (!path.is_empty() && remainder.is_empty()).then_some(path)
}

pub struct ScriptLines<'a> {
    remaining: &'a [u8],
}

impl<'a> ScriptLines<'a> {
    pub fn new(script: &'a [u8]) -> Self {
        Self { remaining: script }
    }
}

impl<'a> Iterator for ScriptLines<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.remaining.is_empty() {
                return None;
            }

            let separator = self
                .remaining
                .iter()
                .position(|byte| matches!(*byte, b'\n' | b';'));
            let line = match separator {
                Some(index) => {
                    let line = &self.remaining[..index];
                    self.remaining = &self.remaining[index + 1..];
                    line
                }
                None => {
                    let line = self.remaining;
                    self.remaining = &[];
                    line
                }
            };
            let line = trim_ascii(line);
            if line.is_empty() || line[0] == b'#' {
                continue;
            }
            return Some(line);
        }
    }
}

fn is_script_path(path: &[u8]) -> bool {
    let Some(relative) = path.strip_prefix(b"./") else {
        return false;
    };
    if relative.len() < 4
        || relative.len() + 1 > 64
        || !relative.ends_with(b".ds")
        || relative.iter().any(|byte| *byte <= b' ' || *byte == 0x7f)
        || relative.windows(2).any(|window| window == b"//")
    {
        return false;
    }

    relative
        .split(|byte| *byte == b'/')
        .all(|segment| !segment.is_empty() && segment != b"." && segment != b"..")
}

fn split_word(input: &[u8]) -> (&[u8], &[u8]) {
    let input = trim_ascii(input);
    match input.iter().position(u8::is_ascii_whitespace) {
        Some(index) => (&input[..index], trim_ascii(&input[index..])),
        None => (input, &[]),
    }
}

fn trim_ascii(mut input: &[u8]) -> &[u8] {
    while input.first().is_some_and(u8::is_ascii_whitespace) {
        input = &input[1..];
    }
    while input.last().is_some_and(u8::is_ascii_whitespace) {
        input = &input[..input.len() - 1];
    }
    input
}

#[cfg(test)]
mod tests {
    use super::{Command, ScriptLines, parse_command};

    #[test]
    fn parses_kernel_commands_and_arguments() {
        assert_eq!(parse_command(b"  HeLp \t"), Command::Help);
        assert_eq!(parse_command(b"mem"), Command::Memory);
        assert_eq!(parse_command(b"ls"), Command::List(None));
        assert_eq!(parse_command(b"ls /home"), Command::List(Some(b"/home")));
        assert_eq!(
            parse_command(b"mkdir /home"),
            Command::CreateDirectory(b"/home")
        );
        assert_eq!(
            parse_command(b"cd /home"),
            Command::ChangeDirectory(Some(b"/home"))
        );
        assert_eq!(parse_command(b"cd"), Command::ChangeDirectory(None));
        assert_eq!(parse_command(b"pwd"), Command::PrintWorkingDirectory);
        assert_eq!(
            parse_command(b"touch /home/note"),
            Command::Touch(b"/home/note")
        );
        assert_eq!(
            parse_command(b"rm /home/note"),
            Command::RemoveFile(b"/home/note")
        );
        assert_eq!(
            parse_command(b"rmdir /home"),
            Command::RemoveDirectory(b"/home")
        );
        assert_eq!(
            parse_command(b"echo hello world"),
            Command::Echo(b"hello world")
        );
        assert_eq!(
            parse_command(b"cat /README.TXT"),
            Command::Cat(b"/README.TXT")
        );
        assert_eq!(
            parse_command(b"./example.ds"),
            Command::RunScript(b"./example.ds")
        );
        assert_eq!(
            parse_command(b"domiscript ./example.ds"),
            Command::RunScript(b"./example.ds")
        );
        assert_eq!(
            parse_command(b"auth ./example.ds"),
            Command::Auth(b"./example.ds")
        );
        assert_eq!(
            parse_command(b"write /note hello world"),
            Command::Write {
                path: b"/note",
                contents: b"hello world"
            }
        );
    }

    #[test]
    fn rejects_unknown_commands_and_incomplete_file_operations() {
        assert_eq!(parse_command(b""), Command::Unknown);
        assert_eq!(parse_command(b"help now"), Command::Unknown);
        assert_eq!(parse_command(b"cat"), Command::Unknown);
        assert_eq!(parse_command(b"mkdir"), Command::Unknown);
        assert_eq!(parse_command(b"rm /file extra"), Command::Unknown);
        assert_eq!(parse_command(b"write /note"), Command::Unknown);
        assert_eq!(parse_command(b"write /note "), Command::Unknown);
        assert_eq!(parse_command(b"auth ./../secret.ds"), Command::Unknown);
        assert_eq!(parse_command(b"./example.sh"), Command::Unknown);
        assert_eq!(
            parse_command(b"domiscript ./example.ds extra"),
            Command::Unknown
        );
    }

    #[test]
    fn splits_script_lines_and_ignores_blank_and_comment_lines() {
        let commands = ScriptLines::new(b"#!/usr/bin/domiscript\r\necho hi; version\n\n# done")
            .collect::<std::vec::Vec<_>>();
        assert_eq!(commands, [b"echo hi".as_slice(), b"version".as_slice()]);
    }
}
