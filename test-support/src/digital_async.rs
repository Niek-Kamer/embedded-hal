//! Record-and-replay mocks for `embedded_hal_async::digital`.
//!
//! Mirrors the sync [`crate::digital`] module: same script enums (`OutputOp`,
//! `InputOp`), same `done()` consume-check. Adds [`MockWait`] for the
//! async-only `Wait` trait.

extern crate alloc;
use alloc::collections::VecDeque;

use embedded_hal::digital::{ErrorKind, ErrorType};
use embedded_hal_async::digital::{InputPin, OutputPin, StatefulOutputPin, Wait};

pub use crate::digital::{InputOp, OutputOp};

#[derive(Debug)]
pub struct MockOutputPinAsync {
    script: VecDeque<OutputOp>,
}

#[derive(Debug)]
pub struct MockInputPinAsync {
    script: VecDeque<InputOp>,
}

impl MockOutputPinAsync {
    pub fn new<I: IntoIterator<Item = OutputOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }
    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockOutputPinAsync: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
    fn pop(&mut self, op_name: &str) -> OutputOp {
        self.script.pop_front().unwrap_or_else(|| {
            panic!("MockOutputPinAsync: unexpected `{op_name}`; script exhausted")
        })
    }
}

impl MockInputPinAsync {
    pub fn new<I: IntoIterator<Item = InputOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }
    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockInputPinAsync: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
    fn pop(&mut self, op_name: &str) -> InputOp {
        self.script.pop_front().unwrap_or_else(|| {
            panic!("MockInputPinAsync: unexpected `{op_name}`; script exhausted")
        })
    }
}

impl ErrorType for MockOutputPinAsync {
    type Error = ErrorKind;
}

impl ErrorType for MockInputPinAsync {
    type Error = ErrorKind;
}

impl OutputPin for MockOutputPinAsync {
    async fn set_low(&mut self) -> Result<(), Self::Error> {
        match self.pop("set_low") {
            OutputOp::SetLow => Ok(()),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPinAsync: expected {other:?}, got set_low()"),
        }
    }

    async fn set_high(&mut self) -> Result<(), Self::Error> {
        match self.pop("set_high") {
            OutputOp::SetHigh => Ok(()),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPinAsync: expected {other:?}, got set_high()"),
        }
    }

    // `set_state` intentionally omitted — default routes through set_low/set_high.
}

impl StatefulOutputPin for MockOutputPinAsync {
    async fn is_set_high(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_set_high") {
            OutputOp::IsSetHigh(v) => Ok(v),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPinAsync: expected {other:?}, got is_set_high()"),
        }
    }

    async fn is_set_low(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_set_low") {
            OutputOp::IsSetLow(v) => Ok(v),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPinAsync: expected {other:?}, got is_set_low()"),
        }
    }

    // `toggle` intentionally omitted — default routes through is_set_low + set_state.
}

impl InputPin for MockInputPinAsync {
    async fn is_high(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_high") {
            InputOp::IsHigh(v) => Ok(v),
            InputOp::Err(e) => Err(e),
            other @ InputOp::IsLow(_) => {
                panic!("MockInputPinAsync: expected {other:?}, got is_high()")
            }
        }
    }

    async fn is_low(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_low") {
            InputOp::IsLow(v) => Ok(v),
            InputOp::Err(e) => Err(e),
            other @ InputOp::IsHigh(_) => {
                panic!("MockInputPinAsync: expected {other:?}, got is_low()")
            }
        }
    }
}

// ---- Wait (async-only) ----

/// Scripted operation for the `Wait` trait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitOp {
    High,
    Low,
    RisingEdge,
    FallingEdge,
    AnyEdge,
    Err(ErrorKind),
}

#[derive(Debug)]
pub struct MockWait {
    script: VecDeque<WaitOp>,
}

impl MockWait {
    pub fn new<I: IntoIterator<Item = WaitOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }
    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockWait: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
    fn pop(&mut self, op_name: &str) -> WaitOp {
        self.script
            .pop_front()
            .unwrap_or_else(|| panic!("MockWait: unexpected `{op_name}`; script exhausted"))
    }
}

impl ErrorType for MockWait {
    type Error = ErrorKind;
}

impl Wait for MockWait {
    async fn wait_for_high(&mut self) -> Result<(), Self::Error> {
        match self.pop("wait_for_high") {
            WaitOp::High => Ok(()),
            WaitOp::Err(e) => Err(e),
            other => panic!("MockWait: expected {other:?}, got wait_for_high()"),
        }
    }

    async fn wait_for_low(&mut self) -> Result<(), Self::Error> {
        match self.pop("wait_for_low") {
            WaitOp::Low => Ok(()),
            WaitOp::Err(e) => Err(e),
            other => panic!("MockWait: expected {other:?}, got wait_for_low()"),
        }
    }

    async fn wait_for_rising_edge(&mut self) -> Result<(), Self::Error> {
        match self.pop("wait_for_rising_edge") {
            WaitOp::RisingEdge => Ok(()),
            WaitOp::Err(e) => Err(e),
            other => panic!("MockWait: expected {other:?}, got wait_for_rising_edge()"),
        }
    }

    async fn wait_for_falling_edge(&mut self) -> Result<(), Self::Error> {
        match self.pop("wait_for_falling_edge") {
            WaitOp::FallingEdge => Ok(()),
            WaitOp::Err(e) => Err(e),
            other => panic!("MockWait: expected {other:?}, got wait_for_falling_edge()"),
        }
    }

    async fn wait_for_any_edge(&mut self) -> Result<(), Self::Error> {
        match self.pop("wait_for_any_edge") {
            WaitOp::AnyEdge => Ok(()),
            WaitOp::Err(e) => Err(e),
            other => panic!("MockWait: expected {other:?}, got wait_for_any_edge()"),
        }
    }
}
