//! Async record-only mock for `embedded_hal_async::delay::DelayNs`.

extern crate alloc;
use alloc::vec::Vec;

use embedded_hal_async::delay::DelayNs;

#[derive(Debug, Default)]
pub struct MockDelayAsync {
    log: Vec<u32>,
}

impl MockDelayAsync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn log(&self) -> &[u32] {
        &self.log
    }
}

impl DelayNs for MockDelayAsync {
    async fn delay_ns(&mut self, ns: u32) {
        self.log.push(ns);
    }
}
