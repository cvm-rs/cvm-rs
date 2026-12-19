//! HAL and Embassy drivers for the CVA CHIP (曦华科技) CVM01 family of
//! automotive MCUs.
//!
//! Work in progress: CVM012x register access is available through `pac` after
//! generation (see the workspace README). No HAL drivers are implemented yet.
//!
//! # Planned layout
//!
//! - `clock`, `gpio`: clock configuration and synchronous GPIO bring-up.
//! - `interrupt`: typed interrupt bindings on top of the PAC IRQ data.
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
/// GPIO and other hardware initialization will be added with their drivers.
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

pub mod gpio;
