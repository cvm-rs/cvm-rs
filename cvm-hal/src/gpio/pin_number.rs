//! Internal port/bit encoding shared with the host interrupt tests.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PinNumber(u8);

impl PinNumber {
    pub(crate) const fn new(pin_port: u8) -> Self {
        Self(pin_port)
    }

    pub(crate) const fn pin(self) -> u8 {
        self.0 % 16
    }

    pub(crate) const fn port(self) -> u8 {
        self.0 / 16
    }

    pub(crate) fn index(self) -> usize {
        usize::from(self.0)
    }

    pub(crate) fn mask(self) -> u32 {
        1 << self.pin()
    }
}
