pub mod arch;
pub mod console;
pub mod drivers;
mod shell;

use uefi::mem::memory_map::{MemoryMap, MemoryMapOwned, MemoryType};

use crate::filesystem::RamFs;
use crate::memory::{PAGE_SIZE, PageAllocator};
use crate::scheduler::Executor;

const RESERVED_LOW_MEMORY_END: u64 = 0x10_0000;

#[unsafe(no_mangle)]
extern "efiapi" fn domi_kernel_main(memory_map: *const u8) -> ! {
    // SAFETY: The assembly handoff passes a pointer to the live memory-map
    // object on the still-reserved UEFI application stack.
    let Some(memory_map) = (unsafe { memory_map.cast::<MemoryMapOwned>().as_ref() }) else {
        halt();
    };

    start(memory_map)
}

fn start(memory_map: &MemoryMapOwned) -> ! {
    let mut pages = PageAllocator::new();
    for descriptor in memory_map.entries() {
        let reclaimable = descriptor.ty == MemoryType::CONVENTIONAL
            || descriptor.ty == MemoryType::BOOT_SERVICES_CODE
            || descriptor.ty == MemoryType::BOOT_SERVICES_DATA;
        if !reclaimable || descriptor.page_count == 0 {
            continue;
        }

        let skipped = if descriptor.phys_start < RESERVED_LOW_MEMORY_END {
            (RESERVED_LOW_MEMORY_END - descriptor.phys_start).div_ceil(PAGE_SIZE)
        } else {
            0
        };
        if skipped >= descriptor.page_count {
            continue;
        }

        let start = descriptor.phys_start + skipped * PAGE_SIZE;
        if pages
            .add_region(start, descriptor.page_count - skipped)
            .is_err()
        {
            crate::kprint!("Domi: invalid or excessively fragmented UEFI memory map.\n");
            halt();
        }
    }

    if pages.free_pages() == 0 {
        crate::kprint!("Domi: no usable physical memory was reported.\n");
        halt();
    }

    crate::kprint!(
        "\nDomi kernel {} - UEFI boot services exited\n",
        env!("CARGO_PKG_VERSION")
    );
    crate::kprint!(
        "Physical page allocator: {} MiB free\n",
        pages.free_pages() * 4 / 1024
    );
    crate::kprint!("Console driver: 16550 COM1 | Scheduler: cooperative\n");
    crate::kprint!("Filesystem: bounded RAMFS | Type 'help' for commands.\n\n");

    let mut filesystem = RamFs::new();
    for path in [
        b"/bin".as_slice(),
        b"/dev",
        b"/etc",
        b"/home",
        b"/tmp",
        b"/usr",
        b"/var",
        b"/home/user",
    ] {
        if filesystem.mkdir(path).is_err() {
            crate::kprint!("Domi: could not initialize the RAM filesystem.\n");
            halt();
        }
    }

    if filesystem
        .write(
            b"/README.TXT",
            b"Domi is an original Rust operating-system kernel.\nTry ls, cd /home/user, mkdir projects, touch note.txt, and pwd.\nThis RAM filesystem is volatile and resets on reboot.",
        )
        .is_err()
    {
        halt();
    }

    let mut terminal = shell::TerminalTask::new(&mut filesystem, &pages);
    let mut executor = Executor::<4>::new();
    if executor.spawn(core::pin::Pin::new(&mut terminal)).is_err() {
        halt();
    }
    executor.run()
}

pub fn halt() -> ! {
    loop {
        // SAFETY: This kernel runs in ring 0; disabling interrupts and halting
        // is the terminal failure path until an interrupt controller is added.
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack));
        }
    }
}
