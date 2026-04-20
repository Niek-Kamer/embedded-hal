//! Mocks for `embedded_can`.
//!
//! Provides:
//! - [`MockFrame`] — a simple owned [`Frame`] impl backed by a heap `Vec<u8>`.
//! - [`MockCan`] — implements both blocking and `nb` `Can` traits via a
//!   single transmit/receive script.
//!
//! Existing unit tests in `embedded-can/src/id.rs` cover `StandardId` /
//! `ExtendedId` validation; these mocks layer the bus traits on top.

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use embedded_can::{ErrorKind, Frame, Id};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockFrame {
    id: Id,
    data: Vec<u8>,
    /// Remote frames carry no data, only a DLC.
    remote_dlc: Option<usize>,
}

impl MockFrame {
    /// Maximum CAN 2.0 data length.
    pub const MAX_DLC: usize = 8;
}

impl Frame for MockFrame {
    fn new(id: impl Into<Id>, data: &[u8]) -> Option<Self> {
        if data.len() > Self::MAX_DLC {
            return None;
        }
        Some(Self { id: id.into(), data: data.to_vec(), remote_dlc: None })
    }

    fn new_remote(id: impl Into<Id>, dlc: usize) -> Option<Self> {
        if dlc > Self::MAX_DLC {
            return None;
        }
        Some(Self { id: id.into(), data: Vec::new(), remote_dlc: Some(dlc) })
    }

    fn is_extended(&self) -> bool {
        matches!(self.id, Id::Extended(_))
    }

    fn is_remote_frame(&self) -> bool {
        self.remote_dlc.is_some()
    }

    fn id(&self) -> Id {
        self.id
    }

    fn dlc(&self) -> usize {
        self.remote_dlc.unwrap_or(self.data.len())
    }

    fn data(&self) -> &[u8] {
        &self.data
    }
}

// ---- bus mock ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanOp {
    /// Expect `transmit()` to be called with this frame.
    Transmit(MockFrame),
    /// Have the next `receive()` return this frame.
    Receive(MockFrame),
    /// Force the next call to fail.
    Err(ErrorKind),
}

#[derive(Debug)]
pub struct MockCan {
    script: VecDeque<CanOp>,
}

impl MockCan {
    pub fn new<I: IntoIterator<Item = CanOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockCan: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }

    fn pop(&mut self, op_name: &str) -> CanOp {
        self.script
            .pop_front()
            .unwrap_or_else(|| panic!("MockCan: unexpected `{op_name}`; script exhausted"))
    }
}

impl embedded_can::blocking::Can for MockCan {
    type Frame = MockFrame;
    type Error = ErrorKind;

    fn transmit(&mut self, frame: &Self::Frame) -> Result<(), Self::Error> {
        match self.pop("transmit") {
            CanOp::Transmit(expected) => {
                assert_eq!(&expected, frame, "MockCan(blocking): transmit frame mismatch");
                Ok(())
            }
            CanOp::Err(e) => Err(e),
            other @ CanOp::Receive(_) => {
                panic!("MockCan(blocking): expected {other:?}, got transmit({frame:?})")
            }
        }
    }

    fn receive(&mut self) -> Result<Self::Frame, Self::Error> {
        match self.pop("receive") {
            CanOp::Receive(frame) => Ok(frame),
            CanOp::Err(e) => Err(e),
            other @ CanOp::Transmit(_) => {
                panic!("MockCan(blocking): expected {other:?}, got receive()")
            }
        }
    }
}

impl embedded_can::nb::Can for MockCan {
    type Frame = MockFrame;
    type Error = ErrorKind;

    fn transmit(
        &mut self,
        frame: &Self::Frame,
    ) -> nb::Result<Option<Self::Frame>, Self::Error> {
        match self.pop("transmit (nb)") {
            CanOp::Transmit(expected) => {
                assert_eq!(&expected, frame, "MockCan(nb): transmit frame mismatch");
                Ok(None)
            }
            CanOp::Err(e) => Err(nb::Error::Other(e)),
            other @ CanOp::Receive(_) => {
                panic!("MockCan(nb): expected {other:?}, got transmit({frame:?})")
            }
        }
    }

    fn receive(&mut self) -> nb::Result<Self::Frame, Self::Error> {
        match self.pop("receive (nb)") {
            CanOp::Receive(frame) => Ok(frame),
            CanOp::Err(e) => Err(nb::Error::Other(e)),
            other @ CanOp::Transmit(_) => {
                panic!("MockCan(nb): expected {other:?}, got receive()")
            }
        }
    }
}
