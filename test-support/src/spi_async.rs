//! Async record-and-replay mocks for `embedded_hal_async::spi`.

extern crate alloc;
use alloc::collections::VecDeque;

use embedded_hal::spi::{ErrorKind, ErrorType, Operation};
use embedded_hal_async::spi::{SpiBus, SpiDevice};

pub use crate::spi::{BusOp, DevTxOp, DeviceOp};

#[derive(Debug)]
pub struct MockSpiBusAsync {
    script: VecDeque<BusOp>,
}

impl MockSpiBusAsync {
    pub fn new<I: IntoIterator<Item = BusOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockSpiBusAsync: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }

    fn pop(&mut self, op_name: &str) -> BusOp {
        self.script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSpiBusAsync: unexpected `{op_name}`; script exhausted"))
    }
}

impl ErrorType for MockSpiBusAsync {
    type Error = ErrorKind;
}

impl SpiBus<u8> for MockSpiBusAsync {
    async fn read(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        match self.pop("read") {
            BusOp::Read(bytes) => {
                assert_eq!(bytes.len(), words.len(), "MockSpiBusAsync: read length mismatch");
                words.copy_from_slice(&bytes);
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBusAsync: expected {other:?}, got read({})", words.len()),
        }
    }

    async fn write(&mut self, words: &[u8]) -> Result<(), Self::Error> {
        match self.pop("write") {
            BusOp::Write(bytes) => {
                assert_eq!(bytes.as_slice(), words, "MockSpiBusAsync: write payload mismatch");
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBusAsync: expected {other:?}, got write({words:?})"),
        }
    }

    async fn transfer(&mut self, read: &mut [u8], write: &[u8]) -> Result<(), Self::Error> {
        match self.pop("transfer") {
            BusOp::Transfer { write: w, returns } => {
                assert_eq!(w.as_slice(), write, "MockSpiBusAsync: transfer write mismatch");
                assert_eq!(returns.len(), read.len(), "MockSpiBusAsync: transfer read len mismatch");
                read.copy_from_slice(&returns);
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBusAsync: expected {other:?}, got transfer(...)"),
        }
    }

    async fn transfer_in_place(&mut self, words: &mut [u8]) -> Result<(), Self::Error> {
        match self.pop("transfer_in_place") {
            BusOp::TransferInPlace { send, returns } => {
                assert_eq!(send.as_slice(), &*words, "MockSpiBusAsync: in-place send mismatch");
                assert_eq!(returns.len(), words.len(), "MockSpiBusAsync: in-place returns len mismatch");
                words.copy_from_slice(&returns);
                Ok(())
            }
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBusAsync: expected {other:?}, got transfer_in_place(...)"),
        }
    }

    async fn flush(&mut self) -> Result<(), Self::Error> {
        match self.pop("flush") {
            BusOp::Flush => Ok(()),
            BusOp::Err(e) => Err(e),
            other => panic!("MockSpiBusAsync: expected {other:?}, got flush()"),
        }
    }
}

#[derive(Debug)]
pub struct MockSpiDeviceAsync {
    script: VecDeque<DeviceOp>,
}

impl MockSpiDeviceAsync {
    pub fn new<I: IntoIterator<Item = DeviceOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockSpiDeviceAsync: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

impl ErrorType for MockSpiDeviceAsync {
    type Error = ErrorKind;
}

impl SpiDevice<u8> for MockSpiDeviceAsync {
    async fn transaction(&mut self, operations: &mut [Operation<'_, u8>]) -> Result<(), Self::Error> {
        let next = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSpiDeviceAsync: unexpected transaction; script exhausted"));

        match next {
            DeviceOp::Err(e) => Err(e),
            DeviceOp::Transaction(ops) => {
                assert_eq!(
                    ops.len(),
                    operations.len(),
                    "MockSpiDeviceAsync: op count mismatch (expected {}, got {})",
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
                            assert_eq!(ns, actual_ns, "MockSpiDeviceAsync: delay mismatch");
                        }
                        (e, a) => panic!("MockSpiDeviceAsync: op mismatch — expected {e:?}, got {a:?}"),
                    }
                }
                Ok(())
            }
        }
    }
}
