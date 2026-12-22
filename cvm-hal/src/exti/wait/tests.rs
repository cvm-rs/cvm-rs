extern crate std;

use core::sync::atomic::{AtomicUsize, Ordering};
use std::cell::RefCell;
use std::sync::Arc;
use std::task::Wake;
use std::vec::Vec;

use super::*;

struct Mock {
    config: [u8; 48],
    pending: [u32; 3],
    high: [bool; 48],
    reads: Vec<u8>,
    clears: Vec<usize>,
    // A pulse after arming, just before the level sample, can end before poll.
    pulse_on_sample: bool,
}

std::thread_local! {
    static HW: RefCell<Mock> = const { RefCell::new(Mock {
        config: [0; 48], pending: [0; 3], high: [false; 48],
        reads: Vec::new(), clears: Vec::new(), pulse_on_sample: false,
    }) };
}

struct TestHardware;
impl Hardware for TestHardware {
    fn pending(port: u8) -> u32 {
        HW.with_borrow_mut(|hw| {
            hw.reads.push(port);
            hw.pending[usize::from(port)]
        })
    }
    fn set_trigger(pin: PinNumber, config: u8) {
        HW.with_borrow_mut(|hw| hw.config[pin.index()] = config);
    }
    fn clear_pending(pin: PinNumber) {
        HW.with_borrow_mut(|hw| {
            assert_eq!(hw.config[pin.index()], 0, "disable before clearing");
            hw.pending[usize::from(pin.port())] &= !pin.mask();
            hw.clears.push(pin.index());
        });
    }
    fn is_high(pin: PinNumber) -> bool {
        HW.with_borrow_mut(|hw| {
            if hw.pulse_on_sample {
                assert_ne!(hw.config[pin.index()], 0, "arm before sampling");
                hw.pending[usize::from(pin.port())] |= pin.mask();
                hw.pulse_on_sample = false;
            }
            hw.high[pin.index()]
        })
    }
}

#[derive(Default)]
struct WakeCount(AtomicUsize);
impl Wake for WakeCount {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn raise(pin: PinNumber) {
    HW.with_borrow_mut(|hw| hw.pending[usize::from(pin.port())] |= pin.mask());
}

#[test]
fn event_before_first_poll_is_retained() {
    let state = State::new();
    let mut owner = ();
    let pin = PinNumber::new(0);
    let mut fut =
        WaitFuture::<TestHardware>::new(&state, pin, &mut owner, TriggerEdge::Rising, None);
    raise(pin);
    state.on_interrupt::<TestHardware>();
    assert!(Pin::new(&mut fut)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready());
}

#[test]
fn same_bit_on_different_ports_and_unowned_flags_are_independent() {
    let state = State::new();
    let (mut a, mut b) = ((), ());
    let pa = PinNumber::new(0);
    let pb = PinNumber::new(16);
    let mut fa = WaitFuture::<TestHardware>::new(&state, pa, &mut a, TriggerEdge::Rising, None);
    let mut fb = WaitFuture::<TestHardware>::new(&state, pb, &mut b, TriggerEdge::Falling, None);
    let wa = Arc::new(WakeCount::default());
    let wb = Arc::new(WakeCount::default());
    let (wka, wkb) = (Waker::from(wa.clone()), Waker::from(wb.clone()));
    assert!(Pin::new(&mut fa)
        .poll(&mut Context::from_waker(&wka))
        .is_pending());
    assert!(Pin::new(&mut fb)
        .poll(&mut Context::from_waker(&wkb))
        .is_pending());
    raise(pa);
    raise(PinNumber::new(1)); // Not managed by this driver.
    state.on_interrupt::<TestHardware>();
    assert_eq!(wa.0.load(Ordering::SeqCst), 1);
    assert_eq!(wb.0.load(Ordering::SeqCst), 0);
    assert!(Pin::new(&mut fa)
        .poll(&mut Context::from_waker(&wka))
        .is_ready());
    assert!(Pin::new(&mut fb)
        .poll(&mut Context::from_waker(&wkb))
        .is_pending());
    HW.with_borrow(|hw| {
        assert_eq!(hw.pending[0], 2);
        assert_eq!(hw.config[16], 0xa);
        assert!(!hw.reads.contains(&2)); // PORTC could be clock gated.
    });
    raise(pb);
    state.on_interrupt::<TestHardware>();
    assert!(Pin::new(&mut fb)
        .poll(&mut Context::from_waker(&wkb))
        .is_ready());
}

#[test]
fn shared_vector_services_all_armed_pending_pins() {
    let state = State::new();
    let (mut a, mut b, mut c) = ((), (), ());
    let mut fa =
        WaitFuture::<TestHardware>::new(&state, PinNumber::new(0), &mut a, TriggerEdge::Any, None);
    let mut fb =
        WaitFuture::<TestHardware>::new(&state, PinNumber::new(1), &mut b, TriggerEdge::Any, None);
    let mut fc =
        WaitFuture::<TestHardware>::new(&state, PinNumber::new(32), &mut c, TriggerEdge::Any, None);
    for n in [0, 1, 32] {
        raise(PinNumber::new(n));
    }
    state.on_interrupt::<TestHardware>();
    let mut cx = Context::from_waker(Waker::noop());
    assert!(Pin::new(&mut fa).poll(&mut cx).is_ready());
    assert!(Pin::new(&mut fb).poll(&mut cx).is_ready());
    assert!(Pin::new(&mut fc).poll(&mut cx).is_ready());
}

#[test]
fn cancellation_clears_only_its_pin_and_allows_rearming() {
    let state = State::new();
    let (mut a, mut b) = ((), ());
    let pa = PinNumber::new(0);
    let pb = PinNumber::new(1);
    let mut fa = WaitFuture::<TestHardware>::new(&state, pa, &mut a, TriggerEdge::Rising, None);
    let mut fb = WaitFuture::<TestHardware>::new(&state, pb, &mut b, TriggerEdge::Rising, None);
    let count = Arc::new(WakeCount::default());
    let waker = Waker::from(count.clone());
    let _ = Pin::new(&mut fa).poll(&mut Context::from_waker(&waker));
    assert_eq!(Arc::strong_count(&count), 3);
    raise(pa);
    raise(pb);
    drop(fa);
    assert_eq!(Arc::strong_count(&count), 2); // Cancel releases the stored task.
    HW.with_borrow(|hw| {
        assert_eq!(hw.config[0], 0);
        assert_eq!(hw.config[1], 0x9);
        assert_eq!(hw.pending[0], 2);
    });
    state.on_interrupt::<TestHardware>();
    assert_eq!(count.0.load(Ordering::SeqCst), 0);
    assert!(Pin::new(&mut fb)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready());
    let mut next = WaitFuture::<TestHardware>::new(&state, pa, &mut a, TriggerEdge::Falling, None);
    assert!(Pin::new(&mut next)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_pending());
    raise(pa);
    state.on_interrupt::<TestHardware>();
    assert!(Pin::new(&mut next)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready());
}

#[test]
fn level_wait_is_immediate_but_edge_wait_is_not() {
    for level in [false, true] {
        let state = State::new();
        let mut owner = ();
        let pin = PinNumber::new(0);
        HW.with_borrow_mut(|hw| hw.high[0] = level);
        let edge = if level {
            TriggerEdge::Rising
        } else {
            TriggerEdge::Falling
        };
        let mut fut = WaitFuture::<TestHardware>::new(&state, pin, &mut owner, edge, Some(level));
        assert!(Pin::new(&mut fut)
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_ready());
        drop(fut);
        HW.with_borrow(|hw| assert_eq!(hw.config[0], 0));
        let mut fut = WaitFuture::<TestHardware>::new(&state, pin, &mut owner, edge, None);
        assert!(Pin::new(&mut fut)
            .poll(&mut Context::from_waker(Waker::noop()))
            .is_pending());
    }
}

#[test]
fn short_pulse_between_arm_and_sample_completes_level_wait() {
    let state = State::new();
    let mut owner = ();
    HW.with_borrow_mut(|hw| hw.pulse_on_sample = true);
    let mut fut = WaitFuture::<TestHardware>::new(
        &state,
        PinNumber::new(0),
        &mut owner,
        TriggerEdge::Rising,
        Some(true),
    );
    state.on_interrupt::<TestHardware>();
    assert!(Pin::new(&mut fut)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready());
}

#[test]
fn rearming_does_not_complete_from_previous_event_or_stale_pending() {
    let state = State::new();
    let mut owner = ();
    let pin = PinNumber::new(0);
    let fut = WaitFuture::<TestHardware>::new(&state, pin, &mut owner, TriggerEdge::Rising, None);
    raise(pin);
    state.on_interrupt::<TestHardware>();
    drop(fut);
    raise(pin); // Pending from outside this new wait must be discarded.
    let mut fut = WaitFuture::<TestHardware>::new(&state, pin, &mut owner, TriggerEdge::Any, None);
    state.on_interrupt::<TestHardware>();
    assert!(Pin::new(&mut fut)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_pending());
    HW.with_borrow(|hw| assert_eq!(hw.config[0], 0xb));
}

#[test]
fn spurious_vector_does_not_complete_or_touch_unused_ports() {
    let state = State::new();
    state.on_interrupt::<TestHardware>();
    HW.with_borrow(|hw| assert!(hw.reads.is_empty()));
    let mut owner = ();
    let mut fut = WaitFuture::<TestHardware>::new(
        &state,
        PinNumber::new(32),
        &mut owner,
        TriggerEdge::Any,
        None,
    );
    state.on_interrupt::<TestHardware>();
    assert!(Pin::new(&mut fut)
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_pending());
    HW.with_borrow(|hw| assert_eq!(hw.reads, [2]));
}
