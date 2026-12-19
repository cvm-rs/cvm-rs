//! Register access layer (PAC) for the CVA CHIP (曦华科技) CVM01 family of
//! automotive MCUs.
//!
//! CVM012x registers are generated from the vendor SDK SVD using svd2rust
//! 0.37.1. Run `make -C svd pac` from the repository root before building.
//! Generated files live in `src/gen/cvm012x/` and must not be edited by hand.
//! Override the Make variable `SVD` to select another input SVD.
//!
//! Generation adds 32 IRQ definitions checked against the vendor CMSIS header
//! and startup vector table. `rt` enables their vector table and handler bindings.
//! This does not initialize peripherals or enable their interrupts in the NVIC.
//! CVM011x and CVM014x remain placeholders.
//!
//! The default `critical-section` feature enables `Peripherals::take()`.
//! A critical-section implementation must be provided by the application.
//!
//! The pinout, the memory map and every register address in this project must
//! come from the vendor documentation, never from guesswork.

#![no_std]

#[cfg(feature = "cvm012x")]
#[path = "gen/cvm012x/mod.rs"]
#[allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]
mod cvm012x;

#[cfg(feature = "cvm012x")]
pub use cvm012x::*;

#[cfg(feature = "cvm012x")]
pub use cvm012x::generic::*;

// --make-mod omits the crate-level runtime exports normally emitted by svd2rust.
#[cfg(all(feature = "cvm012x", feature = "rt"))]
pub use cortex_m_rt::interrupt;
#[cfg(all(feature = "cvm012x", feature = "rt"))]
pub use cvm012x::Interrupt as interrupt;

#[cfg(all(feature = "cvm014x", feature = "cvm011x"))]
compile_error!("Enable exactly one chip feature: cvm014x, cvm011x or cvm012x");

#[cfg(all(feature = "cvm014x", feature = "cvm012x"))]
compile_error!("Enable exactly one chip feature: cvm014x, cvm011x or cvm012x");

#[cfg(all(feature = "cvm011x", feature = "cvm012x"))]
compile_error!("Enable exactly one chip feature: cvm014x, cvm011x or cvm012x");

#[cfg(not(any(feature = "cvm014x", feature = "cvm011x", feature = "cvm012x")))]
compile_error!("Enable a chip feature: cvm014x, cvm011x or cvm012x");
