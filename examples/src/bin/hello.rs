//! CVM0128 Flash bring-up. Use the reset clock and an uncalibrated RTT loop.

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use cvm_pac as _; // Link the device interrupt vectors even without peripheral access.
use defmt_rtt as _;
use panic_halt as _;

// Match the SDK's Flash startup interrupt mask. Even an empty Rust
// function can push registers before zero-init-ram initializes SRAM ECC.
core::arch::global_asm!(
    ".section .text.__pre_init,\"ax\",%progbits",
    ".thumb_func",
    ".global __pre_init",
    "__pre_init:",
    "cpsid i",
    "bx lr",
);

#[entry]
fn main() -> ! {
    // SAFETY: Reset has initialized SRAM and copied .data. This pairs with
    // the mask in __pre_init, before any application critical section.
    unsafe { cortex_m::interrupt::enable() };
    defmt::println!("Hello from CVM0128!");

    let mut ticks: u32 = 0;
    loop {
        for _ in 0..2_000_000 {
            cortex_m::asm::nop();
        }
        ticks = ticks.wrapping_add(1);
        defmt::println!("tick {}", ticks);
    }
}
