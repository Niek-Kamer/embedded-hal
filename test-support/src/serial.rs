//! Mocks for `embedded_hal_nb::serial`.
//!
//! `nb`-style traits return `nb::Result<T, E>` — `Err(nb::Error::WouldBlock)`
//! means "not ready, try again". The mocks let you script how many
//! `WouldBlock` cycles each operation takes before completion, so you can
//! exercise the blocking-bridge pattern that pid-core / firmware use.

extern crate alloc;
use alloc::collections::VecDeque;

use embedded_hal_nb::serial::{ErrorKind, ErrorType, Read, Write};

/// One scripted serial-read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadOp {
    /// Yield `n` `WouldBlock`s, then return this byte.
    Byte { value: u8, would_block: u32 },
    /// Yield `would_block` `WouldBlock`s, then this hard error.
    Err { kind: ErrorKind, would_block: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOp {
    /// Expect this byte; yield `would_block` `WouldBlock`s before accepting it.
    Byte { value: u8, would_block: u32 },
    /// Expect `flush()`; yield `would_block` `WouldBlock`s before completing.
    Flush { would_block: u32 },
    Err { kind: ErrorKind, would_block: u32 },
}

#[derive(Debug)]
pub struct MockSerialReader {
    script: VecDeque<ReadOp>,
    /// `WouldBlock` cycles remaining for the head-of-script op.
    pending: u32,
}

#[derive(Debug)]
pub struct MockSerialWriter {
    script: VecDeque<WriteOp>,
    pending: u32,
}

impl MockSerialReader {
    pub fn new<I: IntoIterator<Item = ReadOp>>(script: I) -> Self {
        let script: VecDeque<_> = script.into_iter().collect();
        let pending = script.front().map_or(0, initial_read_block_count);
        Self { script, pending }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockSerialReader: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

impl MockSerialWriter {
    pub fn new<I: IntoIterator<Item = WriteOp>>(script: I) -> Self {
        let script: VecDeque<_> = script.into_iter().collect();
        let pending = script.front().map_or(0, initial_write_block_count);
        Self { script, pending }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockSerialWriter: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

fn initial_read_block_count(op: &ReadOp) -> u32 {
    match op {
        ReadOp::Byte { would_block, .. } | ReadOp::Err { would_block, .. } => *would_block,
    }
}

fn initial_write_block_count(op: &WriteOp) -> u32 {
    match op {
        WriteOp::Byte { would_block, .. }
        | WriteOp::Flush { would_block }
        | WriteOp::Err { would_block, .. } => *would_block,
    }
}

impl ErrorType for MockSerialReader {
    type Error = ErrorKind;
}

impl ErrorType for MockSerialWriter {
    type Error = ErrorKind;
}

impl Read<u8> for MockSerialReader {
    fn read(&mut self) -> nb::Result<u8, Self::Error> {
        if self.pending > 0 {
            self.pending -= 1;
            return Err(nb::Error::WouldBlock);
        }
        let op = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSerialReader: unexpected read; script exhausted"));
        // Prime pending count for the next op.
        self.pending = self.script.front().map_or(0, initial_read_block_count);
        match op {
            ReadOp::Byte { value, .. } => Ok(value),
            ReadOp::Err { kind, .. } => Err(nb::Error::Other(kind)),
        }
    }
}

impl Write<u8> for MockSerialWriter {
    fn write(&mut self, word: u8) -> nb::Result<(), Self::Error> {
        if self.pending > 0 {
            self.pending -= 1;
            return Err(nb::Error::WouldBlock);
        }
        let op = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSerialWriter: unexpected write; script exhausted"));
        self.pending = self.script.front().map_or(0, initial_write_block_count);
        match op {
            WriteOp::Byte { value, .. } => {
                assert_eq!(value, word, "MockSerialWriter: byte mismatch");
                Ok(())
            }
            WriteOp::Err { kind, .. } => Err(nb::Error::Other(kind)),
            other @ WriteOp::Flush { .. } => {
                panic!("MockSerialWriter: expected {other:?}, got write({word:#x})")
            }
        }
    }

    fn flush(&mut self) -> nb::Result<(), Self::Error> {
        if self.pending > 0 {
            self.pending -= 1;
            return Err(nb::Error::WouldBlock);
        }
        let op = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockSerialWriter: unexpected flush; script exhausted"));
        self.pending = self.script.front().map_or(0, initial_write_block_count);
        match op {
            WriteOp::Flush { .. } => Ok(()),
            WriteOp::Err { kind, .. } => Err(nb::Error::Other(kind)),
            other @ WriteOp::Byte { .. } => {
                panic!("MockSerialWriter: expected {other:?}, got flush()")
            }
        }
    }
}

// ---- nb FullDuplex SPI ----

/// Per-call expectation for [`MockFullDuplex`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FullDuplexOp {
    /// `read()` returns this word after `would_block` block cycles.
    Read { value: u8, would_block: u32 },
    /// `write(w)` expects `value` after `would_block` block cycles.
    Write { value: u8, would_block: u32 },
    Err { kind: embedded_hal_nb::spi::ErrorKind, would_block: u32 },
}

#[derive(Debug)]
pub struct MockFullDuplex {
    script: VecDeque<FullDuplexOp>,
    pending: u32,
}

impl MockFullDuplex {
    pub fn new<I: IntoIterator<Item = FullDuplexOp>>(script: I) -> Self {
        let script: VecDeque<_> = script.into_iter().collect();
        let pending = script.front().map_or(0, initial_fullduplex_block_count);
        Self { script, pending }
    }

    pub fn done(self) {
        assert!(
            self.script.is_empty(),
            "MockFullDuplex: {} unconsumed expectations: {:?}",
            self.script.len(),
            self.script
        );
    }
}

fn initial_fullduplex_block_count(op: &FullDuplexOp) -> u32 {
    match op {
        FullDuplexOp::Read { would_block, .. }
        | FullDuplexOp::Write { would_block, .. }
        | FullDuplexOp::Err { would_block, .. } => *would_block,
    }
}

impl embedded_hal_nb::spi::ErrorType for MockFullDuplex {
    type Error = embedded_hal_nb::spi::ErrorKind;
}

impl embedded_hal_nb::spi::FullDuplex<u8> for MockFullDuplex {
    fn read(&mut self) -> nb::Result<u8, Self::Error> {
        if self.pending > 0 {
            self.pending -= 1;
            return Err(nb::Error::WouldBlock);
        }
        let op = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockFullDuplex: unexpected read; script exhausted"));
        self.pending = self.script.front().map_or(0, initial_fullduplex_block_count);
        match op {
            FullDuplexOp::Read { value, .. } => Ok(value),
            FullDuplexOp::Err { kind, .. } => Err(nb::Error::Other(kind)),
            other @ FullDuplexOp::Write { .. } => {
                panic!("MockFullDuplex: expected {other:?}, got read()")
            }
        }
    }

    fn write(&mut self, word: u8) -> nb::Result<(), Self::Error> {
        if self.pending > 0 {
            self.pending -= 1;
            return Err(nb::Error::WouldBlock);
        }
        let op = self
            .script
            .pop_front()
            .unwrap_or_else(|| panic!("MockFullDuplex: unexpected write; script exhausted"));
        self.pending = self.script.front().map_or(0, initial_fullduplex_block_count);
        match op {
            FullDuplexOp::Write { value, .. } => {
                assert_eq!(value, word, "MockFullDuplex: byte mismatch");
                Ok(())
            }
            FullDuplexOp::Err { kind, .. } => Err(nb::Error::Other(kind)),
            other @ FullDuplexOp::Read { .. } => {
                panic!("MockFullDuplex: expected {other:?}, got write({word:#x})")
            }
        }
    }
}
