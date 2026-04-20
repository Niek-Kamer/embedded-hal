//! Record-and-replay mock for `embedded_hal::delay::DelayNs`.
//!
//! Records each `delay_*` call into an internal log so tests can assert the
//! sequence of nanosecond delays the device-under-test requested.

extern crate alloc;
use alloc::vec::Vec;

use embedded_hal::delay::DelayNs;

#[derive(Debug, Default)]
pub struct MockDelay {
    log: Vec<u32>,
}

impl MockDelay {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns every nanosecond-equivalent value passed through `delay_*`.
    /// `delay_us` and `delay_ms` are recorded as their nanosecond value.
    pub fn log(&self) -> &[u32] {
        &self.log
    }
}

impl DelayNs for MockDelay {
    fn delay_ns(&mut self, ns: u32) {
        self.log.push(ns);
    }
}
