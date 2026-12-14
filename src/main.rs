#![no_main]
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

mod kernel;

use domi::{filesystem, memory, scheduler, shell};
use uefi::boot::{self, AllocateType};
use uefi::mem::memory_map::MemoryType;
use uefi::{Status, cstr16, entry, system};

const KERNEL_STACK_PAGES: usize = 16;
const PAGE_SIZE: usize = 4096;

unsafe extern "efiapi" {
    fn domi_switch_stack(stack_top: usize, memory_map: *const u8) -> !;
}

#[entry]
fn main() -> Status {
    if system::with_stdout(|stdout| {
        stdout.clear()?;
        stdout.output_string(cstr16!("Domi loader: starting.\r\n"))
    })
    .is_err()
    {
        return Status::DEVICE_ERROR;
    }

    kernel::drivers::initialize_serial();
    crate::kprint!("Domi UEFI loader: preparing standalone kernel.\n");

    let stack = match boot::allocate_pages(
        AllocateType::AnyPages,
        MemoryType::LOADER_DATA,
        KERNEL_STACK_PAGES,
    ) {
        Ok(stack) => stack,
        Err(error) => {
            crate::kprint!("Domi: could not allocate the kernel stack.\n");
            return error.status();
        }
    };

    let Some(stack_top) = (stack.as_ptr() as usize).checked_add(KERNEL_STACK_PAGES * PAGE_SIZE)
    else {
        return Status::OUT_OF_RESOURCES;
    };

    // SAFETY: No UEFI protocol references are held, and the assembly handoff
    // immediately switches to the dedicated LOADER_DATA stack.
    let memory_map = unsafe { boot::exit_boot_services(None) };

    // SAFETY: The stack and memory-map storage remain reserved in the final
    // map, and this non-returning handoff stops using the UEFI stack.
    unsafe { domi_switch_stack(stack_top, core::ptr::addr_of!(memory_map).cast::<u8>()) }
}
