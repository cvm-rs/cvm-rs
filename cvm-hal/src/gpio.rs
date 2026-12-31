//! CVM012x GPIO inputs. Pin numbers are port bits, not package pin numbers.
//!
//! Constructors select ALT1 and can replace reset/debug/crystal functions.
//! The caller must select a pin appropriate for the actual board and package.
use core::{convert::Infallible, marker::PhantomData};

use embassy_hal_internal::PeripheralType;

use crate::{pac, Peri};

mod pin_number;
pub(crate) use pin_number::PinNumber;

#[derive(Debug)]
pub struct Flex<'d> {
    pub(crate) pin: PinNumber,
    _phantom: PhantomData<&'d mut ()>,
}

impl<'d> Flex<'d> {
    #[inline]
    pub fn new(pin: Peri<'d, impl Pin>) -> Self {
        Self {
            pin: pin.pin_number(),
            _phantom: PhantomData,
        }
    }

    pub const unsafe fn clone_unchecked(&self) -> Flex<'d> {
        Flex {
            pin: self.pin,
            _phantom: PhantomData,
        }
    }

    #[inline(never)]
    pub fn set_as_input(&mut self, pull: Pull) {
        critical_section::with(|_| {
            let gpio = unsafe { &*self.pin.gpio_block().ptr() };
            let mask = self.pin.mask();
            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            gpio.pidr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            assert!(
                !self.pin.pcr().read().lock().bit(),
                "GPIO PCR is locked until reset"
            );
            self.pin.pcr().modify(|_, w| {
                w.isf().clear_bit();
                unsafe {
                    w.irq_cfg().bits(0);
                    w.mux().bits(1);
                }
                w.aen().clear_bit();
                w.ode().clear_bit();
                w.pas_flt().clear_bit();
                w.pue().bit(matches!(pull, Pull::Up));
                w.pde().bit(matches!(pull, Pull::Down));
                w
            });
            let port = self.pin.port_block().regs();
            port.dfer()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            port.isfr().write(|w| unsafe { w.bits(mask) });
            let _ = port.isfr().read();
        })
    }

    #[inline(never)]
    pub fn set_as_output(&mut self, drv_str: DriveStrength, slew_rate: SlewRate) {
        critical_section::with(|_| {
            let gpio = unsafe { &*self.pin.gpio_block().ptr() };
            let mask = self.pin.mask();

            gpio.pidr()
                .modify(|r, w| unsafe { w.bits(r.bits() | mask) });
            assert!(
                !self.pin.pcr().read().lock().bit(),
                "GPIO PCR is locked until reset"
            );
            self.pin.pcr().modify(|_, w| {
                w.isf().clear_bit();
                unsafe {
                    w.irq_cfg().bits(0);
                    w.mux().bits(1);
                }
                w.pue().clear_bit();
                w.pde().clear_bit();
                w.aen().clear_bit();
                w.ode().clear_bit();
                w.pas_flt().clear_bit();
                w.sr().bit(matches!(slew_rate, SlewRate::High));
                w.drv_str().bit(matches!(drv_str, DriveStrength::High));
                w
            });
            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() | mask) });
        })
    }

    #[inline(never)]
    pub fn set_as_input_output(&mut self, drv_str: DriveStrength, slew_rate: SlewRate) {
        critical_section::with(|_| {
            let gpio = unsafe { &*self.pin.gpio_block().ptr() };
            let port = self.pin.port_block().regs();
            let mask = self.pin.mask();

            assert!(
                !self.pin.pcr().read().lock().bit(),
                "GPIO PCR is locked until reset"
            );

            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });

            gpio.pidr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            self.pin.pcr().modify(|r, w| {
                w.isf().clear_bit();
                unsafe {
                    w.irq_cfg().bits(0);
                    w.mux().bits(1);
                }

                w.aen().clear_bit();
                w.ode().set_bit();
                w.pas_flt().clear_bit();
                w.drv_str().bit(matches!(drv_str, DriveStrength::High));
                w.sr().bit(matches!(slew_rate, SlewRate::High));

                w
            });

            port.dfer()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            port.isfr().write(|w| unsafe { w.bits(mask) });
            let _ = port.isfr().read();

            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() | mask) });
        })
    }

    #[inline(never)]
    pub fn set_as_input_output_pull(
        &mut self,
        drv_str: DriveStrength,
        slew_rate: SlewRate,
        pull: Pull,
    ) {
        critical_section::with(|_| {
            let gpio = unsafe { &*self.pin.gpio_block().ptr() };
            let port = self.pin.port_block().regs();
            let mask = self.pin.mask();

            assert!(
                !self.pin.pcr().read().lock().bit(),
                "GPIO PCR is locked until reset"
            );

            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });

            gpio.pidr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            self.pin.pcr().modify(|_, w| {
                w.isf().clear_bit();
                unsafe {
                    w.irq_cfg().bits(0);
                    w.mux().bits(1);
                }

                w.aen().clear_bit();
                w.ode().set_bit();
                w.pas_flt().clear_bit();
                w.drv_str().bit(matches!(drv_str, DriveStrength::High));
                w.sr().bit(matches!(slew_rate, SlewRate::High));
                w.pue().bit(matches!(pull, Pull::Up));
                w.pde().bit(matches!(pull, Pull::Down));

                w
            });

            port.dfer()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });

            port.isfr().write(|w| unsafe { w.bits(mask) });
            let _ = port.isfr().read();

            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() | mask) });
        });
    }

    #[inline]
    pub fn set_as_analog(&mut self) {
        critical_section::with(|_| {
            let gpio = unsafe { &*self.pin.gpio_block().ptr() };
            let port = self.pin.port_block().regs();
            let mask = self.pin.mask();

            assert!(
                !self.pin.pcr().read().lock().bit(),
                "GPIO PCR is locked until reset"
            );

            gpio.pidr()
                .modify(|r, w| unsafe { w.bits(r.bits() | mask) });

            self.pin.pcr().modify(|_, w| {
                w.isf().clear_bit();
                unsafe {
                    w.irq_cfg().bits(0);
                    w.mux().bits(0);
                }

                w.pde().clear_bit();
                w.pue().clear_bit();
                w.pas_flt().clear_bit();
                w.aen().set_bit();
                w.ode().clear_bit();

                w
            });

            port.dfer()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });

            port.isfr().write(|w| unsafe { w.bits(mask) });
            let _ = port.isfr().read();

            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() | mask) });
        })
    }

    #[inline]
    pub fn set_as_disconnected(&mut self) {
        self.set_as_analog();
    }

    #[inline]
    pub fn set_drv_strength(&mut self, drv_str: DriveStrength) {
        self.pin.set_drv_strength(drv_str);
    }

    #[inline]
    pub fn set_slew_rate(&mut self, slew_rate: SlewRate) {
        self.pin.set_slew_rate(slew_rate);
    }

    #[inline]
    pub fn persist(self) {
        core::mem::forget(self);
    }

    #[inline]
    pub fn set_as_af_unchecked(&mut self, mux: u8, af_type: AfType) {
        critical_section::with(|_| {
            self.pin.set_as_af(mux, af_type);
        });
    }

    #[inline]
    pub fn set_as_af(&mut self, mux: u8, af_type: AfType) {
        self.pin.set_as_af(mux, af_type);
    }

    #[inline]
    pub fn is_output(&self) -> bool {
        let gpio = unsafe { &*self.pin.gpio_block().ptr() };
        let mask = self.pin.mask();

        let pcr = self.pin.pcr().read();

        pcr.mux().bits() == 1 && !pcr.aen().bit() && (gpio.pddr().read().bits() & mask) != 0
    }

    #[inline]
    pub fn is_input(&self) -> bool {
        let gpio = unsafe { &*self.pin.gpio_block().ptr() };
        let mask = self.pin.mask();

        let pcr = self.pin.pcr().read();

        pcr.mux().bits() == 1 && !pcr.aen().bit() && (gpio.pidr().read().bits() & mask) == 0
    }

    /// Get whether the pin is configured in analog mode.
    #[inline]
    pub fn is_disconnected(&self) -> bool {
        let pcr = self.pin.pcr().read();

        pcr.mux().bits() == 0 && pcr.aen().bit()
    }

    #[inline]
    pub fn is_high(&self) -> bool {
        self.pin.is_high()
    }

    #[inline]
    pub fn is_low(&self) -> bool {
        self.pin.is_low()
    }

    #[inline]
    pub fn level(&self) -> Level {
        self.is_high().into()
    }

    #[inline]
    pub fn is_set_high(&self) -> bool {
        !self.is_set_low()
    }

    #[inline]
    pub fn is_set_low(&self) -> bool {
        let gpio = unsafe { &*self.pin.gpio_block().ptr() };
        gpio.pdor().read().bits() & self.pin.mask() == 0
    }

    #[inline]
    pub fn output_level(&self) -> Level {
        self.is_set_high().into()
    }

    #[inline]
    pub fn set_high(&self) {
        self.pin.set_high();
    }

    #[inline]
    pub fn set_low(&self) {
        self.pin.set_low();
    }

    #[inline]
    pub fn set_level(&mut self, level: Level) {
        match level {
            Level::High => self.set_high(),
            Level::Low => self.set_low(),
        }
    }

    #[inline]
    pub fn toggle(&mut self) {
        if self.is_set_low() {
            self.set_high();
        } else {
            self.set_low();
        }
    }
}

impl<'d> Drop for Flex<'d> {
    #[inline]
    fn drop(&mut self) {
        self.set_as_disconnected();
    }
}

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

    pub(crate) fn regs(self) -> &'static pac::porta_inst::RegisterBlock {
        // SAFETY: CVM012x PORTA/B/C have the same register layout in the SVD
        // and SDK port_reg.h. All accesses are volatile through PAC registers.
        unsafe { &*self.ptr() }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DriveStrength {
    Low,
    High,
}

impl DriveStrength {
    const fn to_drv_str(self) -> bool {
        match self {
            Self::Low => false,
            Self::High => true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum SlewRate {
    Low,
    High,
}

impl SlewRate {
    const fn to_sr(self) -> bool {
        match self {
            Self::Low => false,
            Self::High => true,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Pull {
    None,
    Up,
    Down,
}

/// Current digital input level.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Level {
    Low,
    High,
}

impl From<bool> for Level {
    fn from(value: bool) -> Self {
        match value {
            true => Level::High,
            false => Level::Low,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum OutputType {
    PushPull,
    OpenDrain,
}

#[derive(Copy, Clone)]
pub struct AfType {
    pub pull: Pull,
    pub output_type: OutputType,
    pub slew_rate: SlewRate,
    pub drive_strength: DriveStrength,
}

impl PinNumber {
    #[inline]
    pub(crate) fn gpio_block(self) -> GpioBlock {
        match self.port() {
            0 => GpioBlock::A,
            1 => GpioBlock::B,
            2 => GpioBlock::C,
            _ => unreachable!("invalid GPIO port"),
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

    #[allow(dead_code)] // Retained for the future output driver.
    #[inline]
    pub(crate) fn set_high(self) {
        let mask = 1u32 << self.pin();
        let gpio = unsafe { &*self.gpio_block().ptr() };
        gpio.psor().write(|w| unsafe { w.bits(mask) });
    }

    #[allow(dead_code)] // Retained for the future output driver.
    #[inline]
    pub(crate) fn set_low(self) {
        let mask = 1u32 << self.pin();
        let gpio = unsafe { &*self.gpio_block().ptr() };
        gpio.pcor().write(|w| unsafe { w.bits(mask) });
    }

    pub(crate) fn pcr(self) -> &'static pac::porta_inst::PCR {
        // SAFETY: sealed pin mappings restrict this to A/B/C bits 0..15.
        // SDK PCR[n] and SVD PCR/PCR_1..PCR_15 are 32-bit registers at
        // PORT base + 4*n, with identical fields. The SVD does not model an
        // array. Derive the pointer from the whole block, not a reference to
        // the first field; never use this view's reset value on another PCR.
        let ptr = self.port_block().ptr().cast::<u8>();
        unsafe { &*ptr.wrapping_add(4 * usize::from(self.pin())).cast() }
    }

    pub(crate) fn is_high(self) -> bool {
        // SAFETY: GPIOA/B/C share the SDK/SVD layout; only read PDIR here.
        let gpio = unsafe { &*self.gpio_block().ptr() };
        gpio.pdir().read().bits() & self.mask() != 0
    }

    pub(crate) fn is_low(self) -> bool {
        !self.is_high()
    }

    fn configure_input(self, pull: Pull) {
        critical_section::with(|_| {
            // SAFETY: the HAL reserves PAC singletons; shared register RMWs
            // are protected by this critical section. Never reset a port.
            let pcc = unsafe { &*pac::PCC0_INST::ptr() };
            macro_rules! enable_port {
                ($reg:ident) => {
                    pcc.$reg()
                        .modify(|_, w| w.swr().clear_bit().cken().set_bit());
                    let _ = pcc.$reg().read();
                };
            }
            match self.port() {
                0 => {
                    enable_port!(porta);
                }
                1 => {
                    enable_port!(portb);
                }
                2 => {
                    enable_port!(portc);
                }
                _ => unreachable!("invalid GPIO port"),
            }
            let pcc1 = unsafe { &*pac::PCC1_INST::ptr() };
            pcc1.gpio().modify(|_, w| w.swr().clear_bit());
            let _ = pcc1.gpio().read();

            let gpio = unsafe { &*self.gpio_block().ptr() };
            let mask = self.mask();
            // Switch off output before selecting GPIO, including default
            // output functions such as PB04. Enable the digital input path.
            gpio.pddr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            gpio.pidr()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            assert!(
                !self.pcr().read().lock().bit(),
                "GPIO PCR is locked until reset"
            );
            self.pcr().modify(|_, w| {
                // ISF is W1C: write 0 while updating configuration.
                w.isf().clear_bit();
                unsafe {
                    w.irq_cfg().bits(0);
                    w.mux().bits(1);
                }
                w.aen().clear_bit();
                w.ode().clear_bit();
                w.pas_flt().clear_bit();
                w.pue().bit(matches!(pull, Pull::Up));
                w.pde().bit(matches!(pull, Pull::Down));
                w
            });
            let port = self.port_block().regs();
            port.dfer()
                .modify(|r, w| unsafe { w.bits(r.bits() & !mask) });
            port.isfr().write(|w| unsafe { w.bits(mask) });
            let _ = port.isfr().read(); // SDK performs a readback after W1C.
        });
    }

    #[allow(dead_code)] // Existing alternate-function support for future drivers.
    #[inline(never)]
    pub(crate) fn set_as_af(self, mux: u8, af_type: AfType) {
        debug_assert!(mux <= 7, "PORT PCR MUX is a 3-bit field");

        let pcr = self.pcr();

        pcr.modify(|_, w| {
            w.isf().clear_bit();
            unsafe {
                w.mux().bits(mux);
            }

            w.aen().clear_bit(); // Disable analog mode for digital functions.
            w.ode() // PushPull 0 OpenDrain 1
                .bit(matches!(af_type.output_type, OutputType::OpenDrain));
            w.drv_str() // High 1
                .bit(matches!(af_type.drive_strength, DriveStrength::High));
            w.sr().bit(matches!(af_type.slew_rate, SlewRate::High)); // Fast 1
            w.pue().bit(matches!(af_type.pull, Pull::Up)); // Pull Up 1
            w.pde().bit(matches!(af_type.pull, Pull::Down)); // Pull Down 1

            w
        });
    }

    #[inline(never)]
    pub(crate) fn set_drv_strength(self, drv_str: DriveStrength) {
        self.pcr().modify(|_, w| {
            w.isf().clear_bit();
            w.drv_str().bit(matches!(drv_str, DriveStrength::High));
            w
        });
    }

    #[inline(never)]
    pub(crate) fn set_slew_rate(self, slew_rate: SlewRate) {
        self.pcr().modify(|_, w| {
            w.isf().clear_bit();
            w.sr().bit(matches!(slew_rate, SlewRate::High));
            w
        });
    }

    #[allow(dead_code)]
    #[inline(never)]
    pub(crate) fn set_as_analog(self) {
        let pcr = self.pcr();

        pcr.modify(|_, w| {
            w.isf().clear_bit(); // Preserve W1C status while changing pin mode.
            w.pde().clear_bit();
            w.pue().clear_bit();
            w.ode().clear_bit();
            w.aen().set_bit();

            unsafe {
                w.mux().bits(0);
            }
            w
        });
    }

    #[inline(never)]
    fn get_pull(self) -> Pull {
        let pcr = self.pcr();

        let pcr = pcr.read();
        match (pcr.pue().bit(), pcr.pde().bit()) {
            (true, false) => Pull::Up,
            (false, true) => Pull::Down,
            _ => Pull::None,
        }
    }

    #[allow(dead_code)]
    #[inline]
    pub(crate) fn sete_as_disconnect(self) {
        self.set_as_analog();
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
        write!(f, "P{port}{pin:02}")
    }
}

#[cfg(feature = "defmt")]
impl defmt::Format for PinNumber {
    fn format(&self, fmt: defmt::Formatter) {
        let port = char::from(b'A' + self.port());
        let pin = self.pin();
        defmt::write!(fmt, "P{}{=u8:02}", port, pin)
    }
}

pub(crate) trait SealedPin {
    fn pin_number(&self) -> PinNumber;
}

/// A pin from the reviewed CVM012x LQFP-48 resource list.
#[allow(private_bounds)]
pub trait Pin: PeripheralType + SealedPin + Into<AnyPin> + Sized + 'static {
    #[inline]
    fn pin(&self) -> u8 {
        self.pin_number().pin()
    }

    #[inline]
    fn port(&self) -> u8 {
        self.pin_number().port()
    }
}

/// A type-erased pin marker. Ownership is carried by `Peri<AnyPin>`.
#[derive(Copy, Clone, Debug)]
pub struct AnyPin {
    number: PinNumber,
}

impl PeripheralType for AnyPin {}
impl SealedPin for AnyPin {
    fn pin_number(&self) -> PinNumber {
        self.number
    }
}
impl Pin for AnyPin {}

macro_rules! impl_pin {
    ($port:expr; $($name:ident: $bit:expr),+ $(,)?) => { $(
        impl SealedPin for crate::peripherals::$name {
            fn pin_number(&self) -> PinNumber { PinNumber::new($port * 16 + $bit) }
        }
        impl Pin for crate::peripherals::$name {}
        impl From<crate::peripherals::$name> for AnyPin {
            fn from(pin: crate::peripherals::$name) -> Self {
                Self { number: pin.pin_number() }
            }
        }
    )+ };
}

// CVM012x PinMux V1.2, PinMux worksheet: ALT1 is GPIO for each of these pins.
impl_pin!(0; PA00: 0, PA01: 1, PA02: 2, PA03: 3, PA04: 4, PA05: 5, PA06: 6,
    PA07: 7, PA08: 8, PA09: 9, PA10: 10, PA11: 11, PA12: 12);
impl_pin!(1; PB00: 0, PB01: 1, PB02: 2, PB03: 3, PB04: 4, PB05: 5, PB06: 6,
    PB07: 7, PB08: 8, PB09: 9, PB10: 10, PB11: 11, PB12: 12, PB13: 13, PB14: 14, PB15: 15);
impl_pin!(2; PC00: 0, PC01: 1, PC02: 2, PC03: 3, PC04: 4, PC05: 5, PC06: 6,
    PC07: 7, PC08: 8, PC09: 9, PC10: 10, PC11: 11, PC12: 12, PC13: 13);

/// A synchronous GPIO input with exclusive ownership of its pin.
///
/// Dropping an input leaves its input configuration in place. A later driver
/// must configure the pin for its own use; no reset/debug function is restored.
pub struct Input<'d> {
    pub(crate) pin: Flex<'d>,
}

impl<'d> Input<'d> {
    /// Select ALT1 GPIO input, configure pull, and enable the port clock.
    ///
    /// This disables this pin's IRQ/DMA requests and filters. It does not set
    /// up the system clock. Check the actual package and board before using
    /// reset, debug or crystal pins (PA04..PA08, PB03..PB05).
    ///
    /// # Panics
    /// Panics if this pin's PCR configuration is locked until reset.
    #[inline]
    pub fn new(pin: Peri<'d, impl Pin>, pull: Pull) -> Self {
        let mut pin = Flex::new(pin);
        pin.set_as_input(pull);
        Self { pin }
    }

    pub(crate) fn number(&self) -> PinNumber {
        self.pin.pin
    }

    #[inline]
    pub const fn from_flex(pin: Flex<'d>) -> Self {
        Self { pin }
    }

    /// Read the digital input level.
    pub fn is_high(&self) -> bool {
        self.pin.is_high()
    }

    /// Read whether the input is low.
    pub fn is_low(&self) -> bool {
        !self.is_high()
    }

    /// Read the digital input level.
    pub fn level(&self) -> Level {
        self.pin.level()
    }

    #[inline]
    pub fn persist(self) {
        self.pin.persist();
    }
}

pub struct Output<'d> {
    pub(crate) pin: Flex<'d>,
}

impl<'d> Output<'d> {
    #[inline]
    pub fn new(
        pin: Peri<'d, impl Pin>,
        initial_output: Level,
        drv_str: DriveStrength,
        slew_rate: SlewRate,
    ) -> Self {
        let mut pin = Flex::new(pin);
        match initial_output {
            Level::High => pin.set_high(),
            Level::Low => pin.set_low(),
        }
        pin.set_as_output(drv_str, slew_rate);
        Self { pin }
    }

    #[inline]
    pub fn set_high(&mut self) {
        self.pin.set_high();
    }

    #[inline]
    pub fn set_low(&mut self) {
        self.pin.set_low();
    }

    #[inline]
    pub fn set_level(&mut self, level: Level) {
        self.pin.set_level(level);
    }

    #[inline]
    pub fn is_set_high(&self) -> bool {
        self.pin.is_set_high()
    }

    #[inline]
    pub fn is_set_low(&self) -> bool {
        self.pin.is_set_low()
    }

    #[inline]
    pub fn output_level(&self) -> Level {
        self.pin.output_level()
    }

    #[inline]
    pub fn toggle(&mut self) {
        self.pin.toggle();
    }

    #[inline]
    pub fn persist(self) {
        self.pin.persist();
    }
}

pub struct OutputOpenDrain<'d> {
    pub(crate) pin: Flex<'d>,
}

impl<'d> OutputOpenDrain<'d> {
    #[inline]
    pub fn new(
        pin: Peri<'d, impl Pin>,
        initial_output: Level,
        drv_str: DriveStrength,
        slew_rate: SlewRate,
    ) -> Self {
        let mut pin = Flex::new(pin);
        match initial_output {
            Level::High => pin.set_high(),
            Level::Low => pin.set_low(),
        }
        pin.set_as_input_output(drv_str, slew_rate);
        Self { pin }
    }

    #[inline]
    pub fn new_pull(
        pin: Peri<'d, impl Pin>,
        initial_output: Level,
        drv_str: DriveStrength,
        slew_rate: SlewRate,
        pull: Pull,
    ) -> Self {
        let mut pin = Flex::new(pin);
        match initial_output {
            Level::High => pin.set_high(),
            Level::Low => pin.set_low(),
        }
        pin.set_as_input_output_pull(drv_str, slew_rate, pull);
        Self { pin }
    }

    #[inline]
    pub fn is_high(&self) -> bool {
        !self.is_low()
    }

    #[inline]
    pub fn is_low(&self) -> bool {
        self.pin.is_low()
    }

    #[inline]
    pub fn set_high(&self) {
        self.pin.set_high();
    }

    #[inline]
    pub fn set_low(&self) {
        self.pin.set_low();
    }

    #[inline]
    pub fn level(&self) -> Level {
        self.pin.level()
    }

    #[inline]
    pub fn is_set_high(&self) -> bool {
        self.pin.is_set_high()
    }

    #[inline]
    pub fn is_set_low(&self) -> bool {
        self.pin.is_set_low()
    }

    #[inline]
    pub fn output_level(&self) -> Level {
        self.pin.output_level()
    }

    #[inline]
    pub fn toggle(&mut self) {
        self.pin.toggle();
    }

    #[inline]
    pub fn persist(self) {
        self.pin.persist();
    }
}

impl embedded_hal::digital::ErrorType for Input<'_> {
    type Error = Infallible;
}

impl<'d> embedded_hal::digital::InputPin for Input<'_> {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(Input::is_high(self))
    }
    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(Input::is_low(self))
    }
}

impl embedded_hal::digital::ErrorType for OutputOpenDrain<'_> {
    type Error = Infallible;
}

impl embedded_hal::digital::OutputPin for OutputOpenDrain<'_> {
    #[inline]
    fn set_high(&mut self) -> Result<(), Self::Error> {
        OutputOpenDrain::set_high(self);
        Ok(())
    }

    #[inline]
    fn set_low(&mut self) -> Result<(), Self::Error> {
        OutputOpenDrain::set_low(self);
        Ok(())
    }
}

impl embedded_hal::digital::StatefulOutputPin for OutputOpenDrain<'_> {
    #[inline]
    fn is_set_high(&mut self) -> Result<bool, Self::Error> {
        Ok(OutputOpenDrain::is_set_high(self))
    }

    #[inline]
    fn is_set_low(&mut self) -> Result<bool, Self::Error> {
        Ok(OutputOpenDrain::is_set_low(self))
    }
}

impl embedded_hal::digital::ErrorType for Flex<'_> {
    type Error = Infallible;
}

impl embedded_hal::digital::InputPin for Flex<'_> {
    #[inline]
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(Flex::is_high(self))
    }

    #[inline]
    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(Flex::is_low(self))
    }
}

impl embedded_hal::digital::OutputPin for Flex<'_> {
    #[inline]
    fn set_high(&mut self) -> Result<(), Self::Error> {
        Ok(Flex::set_high(self))
    }

    #[inline]
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(Flex::set_low(self))
    }
}

impl embedded_hal::digital::StatefulOutputPin for Flex<'_> {
    #[inline]
    fn is_set_high(&mut self) -> Result<bool, Self::Error> {
        Ok(Flex::is_set_high(self))
    }

    #[inline]
    fn is_set_low(&mut self) -> Result<bool, Self::Error> {
        Ok(Flex::is_set_low(self))
    }
}
