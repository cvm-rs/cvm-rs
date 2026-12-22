//! Asynchronous CVM012x GPIO interrupts, dispatched through the shared PORT IRQ.
//!
//! Each pin has its own PCR interrupt configuration: PA00 and PB00 can wait
//! independently. There are no STM32-style EXTI channel tokens. Waits are
//! one-shot notifications, not edge counters; cancellation disables only the
//! waiting pin. The shared NVIC vector remains enabled.

use core::convert::Infallible;

use crate::gpio::{Input, Level, Pin, PinNumber, Pull};
use crate::interrupt::typelevel::{Binding, Handler, Interrupt, PORT};
use crate::Peri;

mod wait;
use wait::{Hardware, State, TriggerEdge, WaitFuture};

static STATE: State = State::new();

struct PortHardware;

impl Hardware for PortHardware {
    fn pending(port: u8) -> u32 {
        PinNumber::new(port * 16)
            .port_block()
            .regs()
            .isfr()
            .read()
            .bits()
    }

    fn set_trigger(pin: PinNumber, config: u8) {
        // Caller holds the critical section. PAC has no W1C metadata for ISF,
        // so explicitly write zero while modifying IRQ_CFG.
        pin.pcr().modify(|_, w| {
            w.isf().clear_bit();
            unsafe { w.irq_cfg().bits(config) }
        });
    }

    fn clear_pending(pin: PinNumber) {
        let port = pin.port_block().regs();
        // ISFR is W1C: direct write, never read/modify/write other pins' flags.
        port.isfr().write(|w| unsafe { w.bits(pin.mask()) });
        let _ = port.isfr().read(); // Same readback as SDK PortReg_SetIsfrIsf.
    }

    fn is_high(pin: PinNumber) -> bool {
        pin.is_high()
    }
}

/// Handler for all async GPIO inputs sharing the PORT vector.
///
/// Bind once with `bind_interrupts!`, then pass the binding to each input.
/// Only pins with an armed wait are serviced. Other sources on the shared
/// vector must be serviced by their own handler.
pub struct InterruptHandler;

impl Handler<PORT> for InterruptHandler {
    unsafe fn on_interrupt() {
        STATE.on_interrupt::<PortHardware>();
    }
}

/// GPIO input supporting `embedded_hal_async::digital::Wait`.
///
/// The pin's `Peri` is the ownership token; no extra channel is required.
/// Each wait borrows `&mut self`, preventing concurrent waits on the same pin.
/// A wait starts when its future is first polled. Edges between waits are not
/// buffered, and multiple edges before service may collapse into one event.
pub struct ExtiInput<'d> {
    pin: Input<'d>,
}

impl<'d> ExtiInput<'d> {
    /// Configure a GPIO input and enable the bound PORT vector in the NVIC.
    ///
    /// See [`Input::new`] for clock, pin mux, package and lock requirements.
    /// This does not arm an interrupt until a wait is polled.
    pub fn new(
        pin: Peri<'d, impl Pin>,
        pull: Pull,
        irq: impl Binding<PORT, InterruptHandler>,
    ) -> Self {
        Self::from_input(Input::new(pin, pull), irq)
    }

    /// Upgrade an existing input, retaining its pull configuration.
    pub fn from_input(pin: Input<'d>, _irq: impl Binding<PORT, InterruptHandler>) -> Self {
        STATE.cancel::<PortHardware>(pin.number());
        // SAFETY: Binding proves the handler is installed. Do not unpend the
        // shared vector: another pin may already be waiting for service.
        unsafe { PORT::enable() };
        Self { pin }
    }

    /// Read the current input level.
    pub fn is_high(&self) -> bool {
        self.pin.is_high()
    }

    /// Read whether the current input is low.
    pub fn is_low(&self) -> bool {
        self.pin.is_low()
    }

    /// Read the current input level.
    pub fn level(&self) -> Level {
        self.pin.level()
    }

    async fn wait(&mut self, edge: TriggerEdge, level: Option<bool>) {
        let number = self.pin.number();
        WaitFuture::<PortHardware>::new(&STATE, number, &mut self.pin, edge, level).await;
    }

    /// Wait for high, returning immediately if already high when polled.
    pub async fn wait_for_high(&mut self) {
        self.wait(TriggerEdge::Rising, Some(true)).await;
    }

    /// Wait for low, returning immediately if already low when polled.
    pub async fn wait_for_low(&mut self) {
        self.wait(TriggerEdge::Falling, Some(false)).await;
    }

    /// Wait for a new rising edge, even if the pin is currently high.
    pub async fn wait_for_rising_edge(&mut self) {
        self.wait(TriggerEdge::Rising, None).await;
    }

    /// Wait for a new falling edge, even if the pin is currently low.
    pub async fn wait_for_falling_edge(&mut self) {
        self.wait(TriggerEdge::Falling, None).await;
    }

    /// Wait for a new edge in either direction.
    pub async fn wait_for_any_edge(&mut self) {
        self.wait(TriggerEdge::Any, None).await;
    }
}

impl Drop for ExtiInput<'_> {
    fn drop(&mut self) {
        STATE.cancel::<PortHardware>(self.pin.number());
    }
}

impl embedded_hal::digital::ErrorType for ExtiInput<'_> {
    type Error = Infallible;
}

impl embedded_hal::digital::InputPin for ExtiInput<'_> {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        Ok(ExtiInput::is_high(self))
    }
    fn is_low(&mut self) -> Result<bool, Self::Error> {
        Ok(ExtiInput::is_low(self))
    }
}

impl embedded_hal_async::digital::Wait for ExtiInput<'_> {
    async fn wait_for_high(&mut self) -> Result<(), Self::Error> {
        self.wait_for_high().await;
        Ok(())
    }
    async fn wait_for_low(&mut self) -> Result<(), Self::Error> {
        self.wait_for_low().await;
        Ok(())
    }
    async fn wait_for_rising_edge(&mut self) -> Result<(), Self::Error> {
        self.wait_for_rising_edge().await;
        Ok(())
    }
    async fn wait_for_falling_edge(&mut self) -> Result<(), Self::Error> {
        self.wait_for_falling_edge().await;
        Ok(())
    }
    async fn wait_for_any_edge(&mut self) -> Result<(), Self::Error> {
        self.wait_for_any_edge().await;
        Ok(())
    }
}
