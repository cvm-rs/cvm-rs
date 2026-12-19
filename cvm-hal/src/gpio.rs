use cvm_pac::Reg;
use embassy_hal_internal::PeripheralType;

use crate::pac;

#[derive(Copy, Clone)]
pub(crate) enum GpioBlock {
    A,
    B,
    C,
}

impl GpioBlock {
    #[inline]
    fn ptr(self) -> *const pac::gpioa_inst::RegisterBlock {
        match self {
            GpioBlock::A => pac::GPIOA_INST::ptr() as *const _,
            GpioBlock::B => pac::GPIOB_INST::ptr() as *const _,
            GpioBlock::C => pac::GPIOC_INST::ptr() as *const _,
        }
    }
}

/// PORT 模块：负责复用、上下拉、开漏
#[derive(Copy, Clone)]
pub(crate) enum PortBlock {
    A,
    B,
    C,
}

impl PortBlock {
    #[inline]
    fn ptr(self) -> *const pac::porta_inst::RegisterBlock {
        match self {
            PortBlock::A => pac::PORTA_INST::ptr() as *const _,
            PortBlock::B => pac::PORTB_INST::ptr() as *const _,
            PortBlock::C => pac::PORTC_INST::ptr() as *const _,
        }
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Pull {
    None,
    Up,
    Down,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum OutputType {
    PushPull,
    OpenDrain,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum SlewRate {
    Slow,
    Fast,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DriveStrength {
    Low,
    High,
}

#[derive(Copy, Clone)]
pub struct AfType {
    pub pull: Pull,
    pub output_type: OutputType,
    pub slew_rate: SlewRate,
    pub drive_strength: DriveStrength,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PinNumber(u8);

impl PinNumber {
    #[inline]
    pub(crate) const fn new(pin_port: u8) -> Self {
        Self(pin_port)
    }

    // Number of the pin within the port (0..15)
    #[inline]
    pub(crate) const fn pin(self) -> u8 {
        self.0 % 16
    }

    #[inline]
    pub(crate) const fn port(self) -> u8 {
        self.0 / 16
    }

    #[inline]
    pub(crate) fn gpio_block(self) -> GpioBlock {
        unsafe {
            match self.port() {
                0 => GpioBlock::A,
                1 => GpioBlock::B,
                2 => GpioBlock::C,
                _ => unreachable!("invalid GPIO port"),
            }
        }
    }

    #[inline]
    pub(crate) fn port_block(self) -> PortBlock {
        match self.port() {
            0 => PortBlock::A,
            1 => PortBlock::B,
            2 => PortBlock::C,
            _ => unreachable!("invalid PORT"),
        }
    }

    #[inline]
    pub(crate) fn set_high(self) {
        let mask = 1u32 << self.pin();
        let gpio = unsafe { &*self.gpio_block().ptr() };
        gpio.psor().write(|w| unsafe { w.bits(mask) });
    }

    #[inline]
    pub(crate) fn set_low(self) {
        let mask = 1u32 << self.pin();
        let gpio = unsafe { &*self.gpio_block().ptr() };
        gpio.pcor().write(|w| unsafe { w.bits(mask) });
    }

    #[inline(never)]
    pub(crate) fn set_as_af(self, mux: u8, af_type: AfType) {
        debug_assert!(mux <= 7, "PORT PCR MUX is a 3-bit field");

        let n: usize = self.pin() as usize;
        let b = self.port_block().ptr();

        let pcr = unsafe { &*core::ptr::from_ref((*b).pcr()).add(n) };

        pcr.modify(|_, w| {
            w.isf().clear_bit();
            unsafe {
                w.mux().bits(mux);
            }

            w.aen().clear_bit(); // clear IRQ status
            w.ode() // PushPull 0 OpenDrain 1
                .bit(matches!(af_type.output_type, OutputType::OpenDrain));
            w.drv_str() // High 1
                .bit(matches!(af_type.drive_strength, DriveStrength::High));
            w.sr().bit(matches!(af_type.slew_rate, SlewRate::Fast)); // Fast 1
            w.pue().bit(matches!(af_type.pull, Pull::Up)); // Pull Up 1
            w.pde().bit(matches!(af_type.pull, Pull::Down)); // Pull Down 1

            w
        });
    }

    #[inline(never)]
    pub(crate) fn set_as_angle(self) {
        let n = self.pin() as usize;
        let b = self.port_block().ptr();

        let pcr = unsafe { &*core::ptr::from_ref((*b).pcr()).add(n) };

        pcr.modify(|_, w| {
            w.pde().clear_bit();
            w.pue().clear_bit();
            w.ode().clear_bit();
            w.aen().clear_bit();

            unsafe {
                w.mux().bits(0);
            }
            w
        });
    }

    #[inline(never)]
    fn get_pull(self) -> Pull {
        let n = self.pin() as usize;
        let b = self.port_block().ptr();

        let pcr = unsafe { &*core::ptr::from_ref((*b).pcr()).add(n) };

        let pcr = pcr.read();
        match (pcr.pue().bit(), pcr.pde().bit()) {
            (true, false) => Pull::Up,
            (false, true) => Pull::Down,
            _ => Pull::None,
        }
    }

    #[inline]
    pub(crate) fn sete_as_disconnect(self) {
        self.set_as_angle();
    }

    #[allow(unused)]
    #[inline]
    pub(crate) fn pull(self) -> Pull {
        critical_section::with(|_| self.get_pull())
    }
}

impl core::fmt::Display for PinNumber {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let port = char::from(b'A' + self.port());
        let pin = self.pin();
        write!(f, "P{port}{pin}")
    }
}

#[cfg(feature = "defmt")]
impl defmt::Format for PinNumber {
    fn format(&self, fmt: defmt::Formatter) {
        let port = char::from(b'A' + self.port());
        let pin = self.pin();
        defmt::write!(fmt, "P{}{}", port, pin)
    }
}

pub(crate) trait SealedPin {
    fn pin_number(&self) -> PinNumber;
}

// #[allow(private_bounds)]
// pub trait ExtiPin: PeripheralType + SealedPin {
//     todo!()
// }

#[allow(dead_code)]
pub trait Pin: PeripheralType + SealedPin + Sized + 'static {
    #[inline]
    fn pin(&self) -> u8 {
        self.pin_number().pin()
    }

    #[inline]
    fn port(&self) -> u8 {
        self.pin_number().port()
    }
}
