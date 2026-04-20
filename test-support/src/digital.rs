//! Record-and-replay mocks for `embedded_hal::digital`.
//!
//! Construct with a script of expected operations; each trait call pops the
//! next entry and asserts it matches. Call [`MockOutputPin::done`] /
//! [`MockInputPin::done`] at the end of a test to verify the script was fully
//! consumed.

use embedded_hal::digital::{ErrorKind, ErrorType, InputPin, OutputPin, StatefulOutputPin};

/// A scripted operation on a digital output pin.
///
/// Only the trait's *required* methods (`set_low`, `set_high`, `is_set_high`,
/// `is_set_low`) appear here. `set_state` and `toggle` have default impls that
/// route through these — keeping the mock minimal lets tests observe the
/// routing instead of intercepting it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputOp {
    SetLow,
    SetHigh,
    /// Stateful: returns `true` if the pin is currently driving high.
    IsSetHigh(bool),
    /// Stateful: returns `true` if the pin is currently driving low.
    IsSetLow(bool),
    /// Force the next operation to fail with this kind.
    Err(ErrorKind),
}

/// A scripted operation on a digital input pin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputOp {
    /// Returns `true` if the line is high.
    IsHigh(bool),
    /// Returns `true` if the line is low.
    IsLow(bool),
    /// Force the next operation to fail with this kind.
    Err(ErrorKind),
}

#[derive(Debug)]
pub struct MockOutputPin {
    script: alloc::collections::VecDeque<OutputOp>,
}

#[derive(Debug)]
pub struct MockInputPin {
    script: alloc::collections::VecDeque<InputOp>,
}

extern crate alloc;

impl MockOutputPin {
    pub fn new<I: IntoIterator<Item = OutputOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    /// Assert the script was fully consumed.
    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockOutputPin: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }

    fn pop(&mut self, op_name: &str) -> OutputOp {
        self.script
            .pop_front()
            .unwrap_or_else(|| panic!("MockOutputPin: unexpected `{op_name}`; script exhausted"))
    }
}

impl MockInputPin {
    pub fn new<I: IntoIterator<Item = InputOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockInputPin: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }

    fn pop(&mut self, op_name: &str) -> InputOp {
        self.script
            .pop_front()
            .unwrap_or_else(|| panic!("MockInputPin: unexpected `{op_name}`; script exhausted"))
    }
}

impl ErrorType for MockOutputPin {
    type Error = ErrorKind;
}

impl ErrorType for MockInputPin {
    type Error = ErrorKind;
}

impl OutputPin for MockOutputPin {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        match self.pop("set_low") {
            OutputOp::SetLow => Ok(()),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPin: expected {other:?}, got set_low()"),
        }
    }

    fn set_high(&mut self) -> Result<(), Self::Error> {
        match self.pop("set_high") {
            OutputOp::SetHigh => Ok(()),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPin: expected {other:?}, got set_high()"),
        }
    }

    // `set_state` intentionally omitted — let the default impl route through
    // `set_low`/`set_high` so tests can observe the routing.
}

impl StatefulOutputPin for MockOutputPin {
    fn is_set_high(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_set_high") {
            OutputOp::IsSetHigh(v) => Ok(v),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPin: expected {other:?}, got is_set_high()"),
        }
    }

    fn is_set_low(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_set_low") {
            OutputOp::IsSetLow(v) => Ok(v),
            OutputOp::Err(e) => Err(e),
            other => panic!("MockOutputPin: expected {other:?}, got is_set_low()"),
        }
    }

    // `toggle` intentionally omitted — default impl: was_low=is_set_low(),
    // then set_state(was_low). Both route through MockOutputPin's other
    // method impls.
}

impl InputPin for MockInputPin {
    fn is_high(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_high") {
            InputOp::IsHigh(v) => Ok(v),
            InputOp::Err(e) => Err(e),
            other @ InputOp::IsLow(_) => {
                panic!("MockInputPin: expected {other:?}, got is_high()")
            }
        }
    }

    fn is_low(&mut self) -> Result<bool, Self::Error> {
        match self.pop("is_low") {
            InputOp::IsLow(v) => Ok(v),
            InputOp::Err(e) => Err(e),
            other @ InputOp::IsHigh(_) => {
                panic!("MockInputPin: expected {other:?}, got is_low()")
            }
        }
    }
}
