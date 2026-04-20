//! Record-and-replay mock for `embedded_hal::i2c::I2c<SevenBitAddress>`.
//!
//! Only `transaction()` is implemented; the trait's default `read`, `write`,
//! and `write_read` route through it, so a single transaction script catches
//! every code path. Construct with `MockI2c::new([I2cOp::write(...), ...])`.

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, Operation, SevenBitAddress};

/// Per-step expectation inside a single I2C transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TxOp {
    /// Mock writes these bytes into the caller's read buffer.
    ProvideRead(Vec<u8>),
    /// Mock asserts the caller wrote these exact bytes.
    ExpectWrite(Vec<u8>),
}

/// One scripted I2C operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum I2cOp {
    Transaction { addr: SevenBitAddress, ops: Vec<TxOp> },
    /// Force the next call to fail with this error kind.
    Err(ErrorKind),
}

impl I2cOp {
    pub fn read(addr: SevenBitAddress, returns: impl Into<Vec<u8>>) -> Self {
        Self::Transaction { addr, ops: alloc::vec![TxOp::ProvideRead(returns.into())] }
    }

    pub fn write(addr: SevenBitAddress, data: impl Into<Vec<u8>>) -> Self {
        Self::Transaction { addr, ops: alloc::vec![TxOp::ExpectWrite(data.into())] }
    }

    pub fn write_read(
        addr: SevenBitAddress,
        data: impl Into<Vec<u8>>,
        returns: impl Into<Vec<u8>>,
    ) -> Self {
        Self::Transaction {
            addr,
            ops: alloc::vec![
                TxOp::ExpectWrite(data.into()),
                TxOp::ProvideRead(returns.into()),
            ],
        }
    }
}

#[derive(Debug)]
pub struct MockI2c {
    script: VecDeque<I2cOp>,
}

impl MockI2c {
    pub fn new<I: IntoIterator<Item = I2cOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockI2c: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

impl ErrorType for MockI2c {
    type Error = ErrorKind;
}

impl I2c<SevenBitAddress> for MockI2c {
    fn transaction(
        &mut self,
        address: SevenBitAddress,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        let next = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockI2c: unexpected transaction; script exhausted"));

        match next {
            I2cOp::Err(e) => Err(e),
            I2cOp::Transaction { addr, ops } => {
                assert_eq!(addr, address, "MockI2c: address mismatch");
                assert_eq!(
                    ops.len(),
                    operations.len(),
                    "MockI2c: operation count mismatch (expected {}, got {})",
                    ops.len(),
                    operations.len()
                );
                for (expected, actual) in ops.iter().zip(operations.iter_mut()) {
                    match (expected, actual) {
                        (TxOp::ProvideRead(bytes), Operation::Read(buf)) => {
                            assert_eq!(
                                bytes.len(),
                                buf.len(),
                                "MockI2c: read length mismatch"
                            );
                            buf.copy_from_slice(bytes);
                        }
                        (TxOp::ExpectWrite(bytes), Operation::Write(buf)) => {
                            assert_eq!(bytes.as_slice(), *buf, "MockI2c: write payload mismatch");
                        }
                        (e, a) => panic!("MockI2c: op kind mismatch — expected {e:?}, got {a:?}"),
                    }
                }
                Ok(())
            }
        }
    }
}
