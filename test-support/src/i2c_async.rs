//! Async record-and-replay mock for `embedded_hal_async::i2c::I2c<SevenBitAddress>`.
//!
//! Reuses the [`crate::i2c::I2cOp`] / [`crate::i2c::TxOp`] script vocabulary.

extern crate alloc;
use alloc::collections::VecDeque;

use embedded_hal::i2c::{ErrorKind, ErrorType, Operation, SevenBitAddress};
use embedded_hal_async::i2c::I2c;

pub use crate::i2c::{I2cOp, TxOp};

#[derive(Debug)]
pub struct MockI2cAsync {
    script: VecDeque<I2cOp>,
}

impl MockI2cAsync {
    pub fn new<I: IntoIterator<Item = I2cOp>>(script: I) -> Self {
        Self { script: script.into_iter().collect() }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockI2cAsync: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

impl ErrorType for MockI2cAsync {
    type Error = ErrorKind;
}

impl I2c<SevenBitAddress> for MockI2cAsync {
    async fn transaction(
        &mut self,
        address: SevenBitAddress,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        let next = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockI2cAsync: unexpected transaction; script exhausted"));

        match next {
            I2cOp::Err(e) => Err(e),
            I2cOp::Transaction { addr, ops } => {
                assert_eq!(addr, address, "MockI2cAsync: address mismatch");
                assert_eq!(
                    ops.len(),
                    operations.len(),
                    "MockI2cAsync: operation count mismatch (expected {}, got {})",
                    ops.len(),
                    operations.len()
                );
                for (expected, actual) in ops.iter().zip(operations.iter_mut()) {
                    match (expected, actual) {
                        (TxOp::ProvideRead(bytes), Operation::Read(buf)) => {
                            assert_eq!(bytes.len(), buf.len(), "MockI2cAsync: read length mismatch");
                            buf.copy_from_slice(bytes);
                        }
                        (TxOp::ExpectWrite(bytes), Operation::Write(buf)) => {
                            assert_eq!(
                                bytes.as_slice(),
                                *buf,
                                "MockI2cAsync: write payload mismatch"
                            );
                        }
                        (e, a) => panic!("MockI2cAsync: op kind mismatch — expected {e:?}, got {a:?}"),
                    }
                }
                Ok(())
            }
        }
    }
}
