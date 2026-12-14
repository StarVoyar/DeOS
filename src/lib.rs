#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    About,
    Clear,
    Exit,
    Help,
    Reboot,
    Shutdown,
    Version,
    Unknown,
}

pub fn parse_command(input: &[u8]) -> Command {
    let input = trim_ascii(input);

    if input.eq_ignore_ascii_case(b"about") {
        Command::About
    } else if input.eq_ignore_ascii_case(b"clear") {
        Command::Clear
    } else if input.eq_ignore_ascii_case(b"exit") {
        Command::Exit
    } else if input.eq_ignore_ascii_case(b"help") {
        Command::Help
    } else if input.eq_ignore_ascii_case(b"reboot") {
        Command::Reboot
    } else if input.eq_ignore_ascii_case(b"shutdown") {
        Command::Shutdown
    } else if input.eq_ignore_ascii_case(b"version") {
        Command::Version
    } else {
        Command::Unknown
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
    fn parses_commands_without_case_sensitivity_or_padding() {
        assert_eq!(parse_command(b"  HeLp \t"), Command::Help);
        assert_eq!(parse_command(b"ABOUT"), Command::About);
        assert_eq!(parse_command(b"clear"), Command::Clear);
        assert_eq!(parse_command(b"version"), Command::Version);
        assert_eq!(parse_command(b"reboot"), Command::Reboot);
        assert_eq!(parse_command(b"shutdown"), Command::Shutdown);
        assert_eq!(parse_command(b"exit"), Command::Exit);
    }

    #[test]
    fn treats_blank_and_unknown_input_as_unknown_commands() {
        assert_eq!(parse_command(b""), Command::Unknown);
        assert_eq!(parse_command(b" \t "), Command::Unknown);
        assert_eq!(parse_command(b"helpful"), Command::Unknown);
        assert_eq!(parse_command(b"help now"), Command::Unknown);
    }
}
