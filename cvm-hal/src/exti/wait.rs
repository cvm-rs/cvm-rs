//! Private wait engine. Hardware operations are separated for host-side race tests.
use core::cell::Cell;
use core::future::Future;
use core::marker::PhantomData;
use core::pin::Pin;
use core::task::{Context, Poll, Waker};

use critical_section::Mutex;
use embassy_sync::waitqueue::AtomicWaker;

use crate::gpio::PinNumber;

#[derive(Copy, Clone)]
pub(super) enum TriggerEdge {
    Rising,
    Falling,
    Any,
}

impl TriggerEdge {
    fn irq_cfg(self) -> u8 {
        // SDK CVM012x pins_drv.h, PinsDrv_InterruptConfigType.
        match self {
            Self::Rising => 0x9,
            Self::Falling => 0xa,
            Self::Any => 0xb,
        }
    }
}

pub(super) trait Hardware {
    fn pending(port: u8) -> u32;
    fn set_trigger(pin: PinNumber, config: u8);
    fn clear_pending(pin: PinNumber);
    fn is_high(pin: PinNumber) -> bool;
}

#[derive(Clone, Copy, Default)]
struct Flags {
    armed: [u16; 3],
    fired: [u16; 3],
}

pub(super) struct State {
    flags: Mutex<Cell<Flags>>,
    // 48 indexing slots, NOT a claim that 48 pins are bonded out.
    wakers: [AtomicWaker; 48],
}

impl State {
    pub(super) const fn new() -> Self {
        Self {
            flags: Mutex::new(Cell::new(Flags {
                armed: [0; 3],
                fired: [0; 3],
            })),
            wakers: [const { AtomicWaker::new() }; 48],
        }
    }

    fn arm<H: Hardware>(&self, pin: PinNumber, edge: TriggerEdge) {
        critical_section::with(|cs| {
            H::set_trigger(pin, 0);
            H::clear_pending(pin);
            let mut flags = self.flags.borrow(cs).get();
            let port = usize::from(pin.port());
            let mask = pin.mask() as u16;
            flags.fired[port] &= !mask;
            flags.armed[port] |= mask;
            self.flags.borrow(cs).set(flags);
            H::set_trigger(pin, edge.irq_cfg());
        });
    }

    pub(super) fn cancel<H: Hardware>(&self, pin: PinNumber) {
        critical_section::with(|cs| {
            H::set_trigger(pin, 0);
            H::clear_pending(pin);
            let mut flags = self.flags.borrow(cs).get();
            let port = usize::from(pin.port());
            let mask = pin.mask() as u16;
            flags.armed[port] &= !mask;
            flags.fired[port] &= !mask;
            self.flags.borrow(cs).set(flags);
            // AtomicWaker 0.7.2 retains its waker after wake(). Replacing it
            // releases the cancelled/completed task without waking it.
            self.wakers[pin.index()].register(Waker::noop());
        });
    }

    pub(super) fn on_interrupt<H: Hardware>(&self) {
        for port in 0..3u8 {
            let ready = critical_section::with(|cs| {
                let mut flags = self.flags.borrow(cs).get();
                let index = usize::from(port);
                let armed = flags.armed[index];
                // An unused port may have its clock disabled. Do not read it.
                if armed == 0 {
                    return 0;
                }
                let ready = H::pending(port) as u16 & armed;
                let mut remaining = ready;
                while remaining != 0 {
                    let bit = remaining.trailing_zeros() as u8;
                    let pin = PinNumber::new(port * 16 + bit);
                    H::set_trigger(pin, 0);
                    H::clear_pending(pin);
                    remaining &= remaining - 1;
                }
                flags.armed[index] &= !ready;
                flags.fired[index] |= ready;
                self.flags.borrow(cs).set(flags);
                ready
            });
            // Wake only after publishing completion and releasing state access.
            let mut remaining = ready;
            while remaining != 0 {
                let bit = remaining.trailing_zeros() as usize;
                self.wakers[usize::from(port) * 16 + bit].wake();
                remaining &= remaining - 1;
            }
        }
    }

    fn poll(&self, pin: PinNumber, cx: &mut Context<'_>) -> Poll<()> {
        // Register BEFORE checking completion: covers IRQ before registration,
        // between registration/check, and after returning Pending.
        self.wakers[pin.index()].register(cx.waker());
        let fired = critical_section::with(|cs| {
            self.flags.borrow(cs).get().fired[usize::from(pin.port())] & pin.mask() as u16 != 0
        });
        if fired {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }
}

#[must_use = "waits must be awaited or polled"]
pub(super) struct WaitFuture<'a, H: Hardware> {
    state: &'a State,
    pin: PinNumber,
    already_at_level: bool,
    // The constructor ties this to the driver's exclusive borrow. H is a
    // stateless hardware implementation, not an owned or pinned value.
    _borrow: PhantomData<&'a mut ()>,
    _hardware: PhantomData<fn() -> H>,
}

impl<'a, H: Hardware> WaitFuture<'a, H> {
    pub(super) fn new(
        state: &'a State,
        pin: PinNumber,
        _owner: &'a mut impl Sized,
        edge: TriggerEdge,
        level: Option<bool>,
    ) -> Self {
        state.arm::<H>(pin, edge);
        Self {
            state,
            pin,
            // Arm first, sample second: do not lose a change between sampling
            // and enabling the interrupt. A short pulse remains in fired/ISFR.
            already_at_level: level.is_some_and(|level| H::is_high(pin) == level),
            _borrow: PhantomData,
            _hardware: PhantomData,
        }
    }
}

impl<H: Hardware> Future for WaitFuture<'_, H> {
    type Output = ();
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.already_at_level {
            Poll::Ready(())
        } else {
            self.state.poll(self.pin, cx)
        }
    }
}

impl<H: Hardware> Drop for WaitFuture<'_, H> {
    fn drop(&mut self) {
        self.state.cancel::<H>(self.pin);
    }
}

#[cfg(all(test, not(target_os = "none")))]
#[path = "wait/tests.rs"]
mod tests;
