//! HAL and Embassy drivers for the CVA CHIP (曦华科技) CVM01 family of
//! automotive MCUs.
//!
//! Work in progress: CVM012x register access is available through `pac` after
//! generation (see the workspace README). No HAL drivers are implemented yet.
//!
//! # Planned layout
//!
//! - `clock`, `gpio`: clock configuration and synchronous GPIO bring-up.
//! - `interrupt`: typed interrupt bindings, after completing the PAC IRQ data.
//! - `time_driver`: Embassy time driver using a verified CVM012x timer.
//! - `uart`, `spi`, `i2c`, `adc`: peripheral drivers, adding async support later.

#![no_std]

pub use cvm_pac as pac;
