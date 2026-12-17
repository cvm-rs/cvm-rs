//! Minimal bring-up example.
//!
//! Prints over RTT and busy-loops. It touches no peripheral, so it is the first
//! thing to run once `examples/memory.x` is filled in and the debug probe is
//! set up. The delay is a raw loop because the system clock is not configured
//! yet.

#![no_std]
#![no_main]

use cortex_m_rt::entry;
use defmt_rtt as _;
use panic_halt as _;

#[entry]
fn main() -> ! {
    defmt::println!("Hello from CVM012x!");

    let mut ticks: u32 = 0;
    loop {
        for _ in 0..2_000_000 {
            cortex_m::asm::nop();
        }
        ticks = ticks.wrapping_add(1);
        defmt::println!("tick {}", ticks);
    }
}
