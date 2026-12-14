use crate::kernel::halt;

unsafe extern "efiapi" {
    fn domi_uart_initialize();
    fn domi_uart_write_byte(value: u8) -> i32;
    fn domi_uart_try_read() -> i32;
}

pub fn initialize_serial() {
    // SAFETY: The UEFI application and kernel run at x86_64 ring 0.
    unsafe { domi_uart_initialize() };
}

pub fn write_serial_byte(value: u8) {
    // SAFETY: The linked C driver uses the COM1 UART and x86 I/O port helpers.
    if unsafe { domi_uart_write_byte(value) } == 0 {
        halt();
    }
}

pub fn try_read_serial_byte() -> Option<u8> {
    // SAFETY: The linked C driver polls the COM1 receive-ready bit.
    match unsafe { domi_uart_try_read() } {
        -1 => None,
        value => Some(value as u8),
    }
}
