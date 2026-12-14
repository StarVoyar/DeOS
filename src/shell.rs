#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command<'a> {
    About,
    Cat(&'a [u8]),
    Clear,
    Help,
    List,
    Memory,
    Reboot,
    Version,
    Write { path: &'a [u8], contents: &'a [u8] },
    Unknown,
}

pub fn parse_command(input: &[u8]) -> Command<'_> {
    let input = trim_ascii(input);
    let (name, arguments) = split_word(input);

    if name.eq_ignore_ascii_case(b"about") && arguments.is_empty() {
        Command::About
    } else if name.eq_ignore_ascii_case(b"cat") && !arguments.is_empty() {
        Command::Cat(arguments)
    } else if name.eq_ignore_ascii_case(b"clear") && arguments.is_empty() {
        Command::Clear
    } else if name.eq_ignore_ascii_case(b"help") && arguments.is_empty() {
        Command::Help
    } else if name.eq_ignore_ascii_case(b"ls") && arguments.is_empty() {
        Command::List
    } else if name.eq_ignore_ascii_case(b"mem") && arguments.is_empty() {
        Command::Memory
    } else if name.eq_ignore_ascii_case(b"reboot") && arguments.is_empty() {
        Command::Reboot
    } else if name.eq_ignore_ascii_case(b"version") && arguments.is_empty() {
        Command::Version
    } else if name.eq_ignore_ascii_case(b"write") {
        let (path, contents) = split_word(arguments);
        if path.is_empty() || contents.is_empty() {
            Command::Unknown
        } else {
            Command::Write { path, contents }
        }
    } else {
        Command::Unknown
    }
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
    use super::{Command, parse_command};

    #[test]
    fn parses_kernel_commands_and_arguments() {
        assert_eq!(parse_command(b"  HeLp \t"), Command::Help);
        assert_eq!(parse_command(b"mem"), Command::Memory);
        assert_eq!(parse_command(b"ls"), Command::List);
        assert_eq!(
            parse_command(b"cat /README.TXT"),
            Command::Cat(b"/README.TXT")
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
        assert_eq!(parse_command(b"write /note"), Command::Unknown);
        assert_eq!(parse_command(b"write /note "), Command::Unknown);
    }
}
