#![no_std]
#![allow(dead_code)]

// Compile the production engine and pin encoding, not a copy of their logic.
// No PAC, Cortex-M, or MMIO is linked into the host executable.
#[path = "../../src/gpio/pin_number.rs"]
mod gpio;
#[path = "../../src/exti/wait.rs"]
mod wait;
