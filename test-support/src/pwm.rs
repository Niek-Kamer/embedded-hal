//! Record-and-replay mock for `embedded_hal::pwm::SetDutyCycle`.

extern crate alloc;
use alloc::vec::Vec;

use embedded_hal::pwm::{ErrorKind, ErrorType, SetDutyCycle};

#[derive(Debug)]
pub struct MockPwm {
    max: u16,
    log: Vec<u16>,
    fail_next: Option<ErrorKind>,
}

impl MockPwm {
    pub fn new(max_duty: u16) -> Self {
        Self { max: max_duty, log: Vec::new(), fail_next: None }
    }

    /// Configure the next call to `set_duty_cycle` to return this error.
    pub fn fail_next(&mut self, err: ErrorKind) {
        self.fail_next = Some(err);
    }

    pub fn log(&self) -> &[u16] {
        &self.log
    }
}

impl ErrorType for MockPwm {
    type Error = ErrorKind;
}

impl SetDutyCycle for MockPwm {
    fn max_duty_cycle(&self) -> u16 {
        self.max
    }

    fn set_duty_cycle(&mut self, duty: u16) -> Result<(), Self::Error> {
        if let Some(e) = self.fail_next.take() {
            return Err(e);
        }
        assert!(duty <= self.max, "MockPwm: duty {duty} > max {}", self.max);
        self.log.push(duty);
        Ok(())
    }
}
