//! HAL and Embassy drivers for the CVA CHIP (曦华科技) CVM01 family of
//! automotive MCUs.
//!
//! Work in progress: CVM012x register access is available through `pac` after
//! generation (see the workspace README). GPIO input and asynchronous PORT
//! interrupts are implemented, but have not been tested on hardware.
//!
//! # Planned layout
//!
//! - `clock`: system clock configuration (not yet implemented).
//! - `gpio`, `exti`: synchronous inputs and asynchronous edge/level waits.
//! - `interrupt`: typed PORT interrupt bindings on top of the PAC IRQ data.
//! - `time_driver`: Embassy time driver using a verified CVM012x timer.
//! - `uart`, `spi`, `i2c`, `adc`: peripheral drivers, adding async support later.

#![no_std]

pub use embassy_hal_internal::{Peri, PeripheralType};

#[cfg(feature = "cvm012x")]
include!("peripherals.rs");

pub use cvm_pac as pac;

/// Acquire the HAL resources once, reserving the underlying PAC singletons.
///
/// Currently exposes the CVM012x LQFP-48 pin list and UART0. This only acquires
/// ownership; it does not configure clocks, pin multiplexing, or peripherals.
/// GPIO input configuration is performed by the input driver constructors.
///
/// # Panics
///
/// Panics if HAL or PAC resources have already been taken.
#[cfg(feature = "cvm012x")]
pub fn init() -> Peripherals {
    critical_section::with(|_| {
        let _pac = pac::Peripherals::take().expect("CVM PAC peripherals already taken");
        Peripherals::take()
    })
}

#[cfg(feature = "cvm012x")]
pub mod exti;
#[cfg(feature = "cvm012x")]
pub mod gpio;

#[cfg(feature = "cvm012x")]
#[allow(clippy::missing_safety_doc)] // Safety documentation in the upstream 0.5.0 macro.
mod interrupt_types {
    embassy_hal_internal::interrupt_mod!(PORT);
}
#[cfg(feature = "cvm012x")]
pub use interrupt_types::*;

#[cfg(all(feature = "cvm012x", feature = "rt"))]
mod interrupt_binding;
