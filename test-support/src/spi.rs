//! Record-and-replay mocks for `embedded_hal::spi`.
//!
//! - [`MockSpiBus`] implements [`SpiBus<u8>`].
//! - [`MockSpiDevice`] implements [`SpiDevice<u8>`] and only routes through
//!   `transaction()`; the default `read`/`write`/`transfer` methods exercise
//!   the same script.

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use embedded_hal::spi::{ErrorKind, ErrorType, Operation, SpiBus, SpiDevice};

/// One scripted bus-level operation (no CS handling).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusOp {
    /// Mock fills the caller's buffer with these bytes.
    Read(Vec<u8>),
    /// Mock asserts these exact bytes were written.
    Write(Vec<u8>),
    /// Mock asserts `write` was sent and fills `read` with `returns`.
    Transfer { write: Vec<u8>, returns: Vec<u8> },
    /// Mock asserts these bytes appeared in the in-place buffer; then writes
    /// `returns` into it.
    TransferInPlace { send: Vec<u8>, returns: Vec<u8> },
    Flush,
    Err(ErrorKind),
}

#[derive(Debug)]
pub struct MockSpiBus {
    script: VecDeque<BusOp>,
}

impl MockSpiBus {
    pub fn new<I: IntoIterator<Item = BusOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockSpiBus: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }

    fn pop(&mut self, op_name: &str) -> BusOp {
        self.script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSpiBus: unexpected `{op_name}`; script exhausted"))
    }
}

impl ErrorType for MockSpiBus {
    type Error = ErrorKind;
}

impl SpiBus<u8> for MockSpiBus {
    fn read(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        match self.pop("read") {
            BusOp::Read(bytes) => {
                assert_eq!(bytes.len(), words.len(), "MockSpiBus: read length mismatch");
                words.copy_from_slice(&bytes);
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBus: expected {other:?}, got read({})", words.len()),
        }
    }

    fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        match self.pop("write") {
            BusOp::Write(bytes) => {
                assert_eq!(bytes.as_slice(), words, "MockSpiBus: write payload mismatch");
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBus: expected {other:?}, got write({words:?})"),
        }
    }

    fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        match self.pop("transfer") {
            BusOp::Transfer { write: w, returns } => {
                assert_eq!(w.as_slice(), write, "MockSpiBus: transfer write mismatch");
                assert_eq!(returns.len(), read.len(), "MockSpiBus: transfer read len mismatch");
                read.copy_from_slice(&returns);
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBus: expected {other:?}, got transfer(...)"),
        }
    }

    fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        match self.pop("transfer_in_place") {
            BusOp::TransferInPlace { send, returns } => {
                assert_eq!(send.as_slice(), &*words, "MockSpiBus: in-place send mismatch");
                assert_eq!(
                    returns.len(),
                    words.len(),
                    "MockSpiBus: in-place returns len mismatch"
                );
                words.copy_from_slice(&returns);
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBus: expected {other:?}, got transfer_in_place(...)"),
        }
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        match self.pop("flush") {
            BusOp::Flush => Ok(()),
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBus: expected {other:?}, got flush()"),
        }
    }
}

// ---- Device-level mock ----

/// One scripted operation inside an `SpiDevice::transaction`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevTxOp {
    Read(Vec<u8>),
    Write(Vec<u8>),
    Transfer { write: Vec<u8>, returns: Vec<u8> },
    TransferInPlace { send: Vec<u8>, returns: Vec<u8> },
    DelayNs(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceOp {
    Transaction(Vec<DevTxOp>),
    Err(ErrorKind),
}

#[derive(Debug)]
pub struct MockSpiDevice {
    script: VecDeque<DeviceOp>,
}

impl MockSpiDevice {
    pub fn new<I: IntoIterator<Item = DeviceOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockSpiDevice: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

impl ErrorType for MockSpiDevice {
    type Error = ErrorKind;
}

impl SpiDevice<u8> for MockSpiDevice {
    fn transaction(&mut self, operations: &mut [Operation<'_, u8>]) -> Result<(), Self::Error> {
        let next = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSpiDevice: unexpected transaction; script exhausted"));

        match next {
            DeviceOp::Err(e) => Err(e),
            DeviceOp::Transaction(ops) => {
                assert_eq!(
                    ops.len(),
                    operations.len(),
                    "MockSpiDevice: op count mismatch (expected {}, got {})",
                    ops.len(),
                    operations.len()
                );
                for (expected, actual) in ops.iter().zip(operations.iter_mut()) {
                    match (expected, actual) {
                        (DevTxOp::Read(bytes), Operation::Read(buf)) => {
                            assert_eq!(bytes.len(), buf.len());
                            buf.copy_from_slice(bytes);
                        }
                        (DevTxOp::Write(bytes), Operation::Write(buf)) => {
                            assert_eq!(bytes.as_slice(), *buf);
                        }
                        (DevTxOp::Transfer { write, returns }, Operation::Transfer(read, w)) => {
                            assert_eq!(write.as_slice(), *w);
                            assert_eq!(returns.len(), read.len());
                            read.copy_from_slice(returns);
                        }
                        (
                            DevTxOp::TransferInPlace { send, returns },
                            Operation::TransferInPlace(buf),
                        ) => {
                            assert_eq!(send.as_slice(), &**buf);
                            assert_eq!(returns.len(), buf.len());
                            buf.copy_from_slice(returns);
                        }
                        (DevTxOp::DelayNs(ns), Operation::DelayNs(actual_ns)) => {
                            assert_eq!(ns, actual_ns, "MockSpiDevice: delay mismatch");
                        }
                        (e, a) => panic!("MockSpiDevice: op mismatch — expected {e:?}, got {a:?}"),
                    }
                }
                Ok(())
            }
        }
    }
}
