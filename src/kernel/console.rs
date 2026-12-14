use core::fmt::{self, Write};

use super::drivers;

pub struct SerialWriter;

impl Write for SerialWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            if byte == b'\n' {
                drivers::write_serial_byte(b'\r');
            }
            drivers::write_serial_byte(byte);
        }
        Ok(())
    }
}

pub fn print(arguments: fmt::Arguments<'_>) {
    if fmt::write(&mut SerialWriter, arguments).is_err() {
        super::halt();
    }
}

#[macro_export]
macro_rules! kprint {
    ($($argument:tt)*) => {
        $crate::kernel::console::print(core::format_args!($($argument)*))
    };
}
