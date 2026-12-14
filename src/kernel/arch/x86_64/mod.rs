core::arch::global_asm!(include_str!("entry.S"));

unsafe extern "efiapi" {
    fn domi_x86_out8(port: u16, value: u8);
}

pub fn reboot() -> ! {
    // SAFETY: Domi is executing at x86_64 ring 0; these chipset reset ports
    // are the documented QEMU/PC-compatible fallback.
    unsafe {
        domi_x86_out8(0x0cf9, 0x06);
        domi_x86_out8(0x0064, 0xfe);
    }

    crate::kernel::halt()
}
