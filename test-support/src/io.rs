//! Mocks for `embedded_io` traits.
//!
//! - [`MockBuffer`] is a `Cursor<Vec<u8>>`-style helper implementing every
//!   blocking trait (`Read`, `Write`, `Seek`, `ReadReady`, `WriteReady`). Use
//!   it for round-trip tests and most adapter coverage.
//! - [`MockChunks`] is a `BufRead` mock that returns a scripted sequence of
//!   chunks, one per `fill_buf` call, so you can verify `consume` / chunk
//!   boundary semantics independently.

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use embedded_io::{
    BufRead, ErrorKind, ErrorType, Read, ReadReady, Seek, SeekFrom, Write, WriteReady,
};

#[derive(Debug, Default)]
pub struct MockBuffer {
    data: Vec<u8>,
    pos: usize,
    /// If true, `read_ready` returns false (would-block) regardless of state.
    pub block_reads: bool,
    /// If true, `write_ready` returns false.
    pub block_writes: bool,
    /// Force the next call to fail.
    pub fail_next: Option<ErrorKind>,
    /// Counts `flush()` calls.
    pub flushes: usize,
}

impl MockBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_bytes(data: impl Into<Vec<u8>>) -> Self {
        Self { data: data.into(), ..Self::default() }
    }

    /// Bytes accumulated so far (whole buffer, including pre-loaded data).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn position(&self) -> usize {
        self.pos
    }

    fn take_fail(&mut self) -> Result<(), ErrorKind> {
        self.fail_next.take().map_or(Ok(()), Err)
    }
}

impl ErrorType for MockBuffer {
    type Error = ErrorKind;
}

impl Read for MockBuffer {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        self.take_fail()?;
        let remaining = self.data.len().saturating_sub(self.pos);
        let n = remaining.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Write for MockBuffer {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        self.take_fail()?;
        // Write at the current position, growing if needed (Cursor semantics).
        let end = self.pos + buf.len();
        if end > self.data.len() {
            self.data.resize(end, 0);
        }
        self.data[self.pos..end].copy_from_slice(buf);
        self.pos = end;
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        self.take_fail()?;
        self.flushes += 1;
        Ok(())
    }
}

impl Seek for MockBuffer {
    fn seek(&mut self, pos: SeekFrom) -> Result<u64, Self::Error> {
        self.take_fail()?;
        let new_pos: i64 = match pos {
            SeekFrom::Start(n) => i64::try_from(n).map_err(|_| ErrorKind::InvalidInput)?,
            SeekFrom::Current(d) => i64::try_from(self.pos)
                .map_err(|_| ErrorKind::InvalidInput)?
                .checked_add(d)
                .ok_or(ErrorKind::InvalidInput)?,
            SeekFrom::End(d) => i64::try_from(self.data.len())
                .map_err(|_| ErrorKind::InvalidInput)?
                .checked_add(d)
                .ok_or(ErrorKind::InvalidInput)?,
        };
        if new_pos < 0 {
            return Err(ErrorKind::InvalidInput);
        }
        self.pos = usize::try_from(new_pos).map_err(|_| ErrorKind::InvalidInput)?;
        u64::try_from(new_pos).map_err(|_| ErrorKind::InvalidInput)
    }
}

impl ReadReady for MockBuffer {
    fn read_ready(&mut self) -> Result<bool, Self::Error> {
        Ok(!self.block_reads && self.pos < self.data.len())
    }
}

impl WriteReady for MockBuffer {
    fn write_ready(&mut self) -> Result<bool, Self::Error> {
        Ok(!self.block_writes)
    }
}

// ---- BufRead-focused mock with scripted chunk boundaries ----

#[derive(Debug)]
pub struct MockChunks {
    chunks: VecDeque<Vec<u8>>,
    /// The chunk currently exposed by `fill_buf`. `consume` shrinks this.
    current: Vec<u8>,
}

impl MockChunks {
    pub fn new<I: IntoIterator<Item = Vec<u8>>>(chunks: I) -> Self {
        Self { chunks: chunks.into_iter().collect(), current: Vec::new() }
    }
}

impl ErrorType for MockChunks {
    type Error = ErrorKind;
}

impl Read for MockChunks {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        let avail = self.fill_buf()?;
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for MockChunks {
    fn fill_buf(&mut self) -> Result<&[u8], Self::Error> {
        if self.current.is_empty() {
            if let Some(next) = self.chunks.pop_front() {
                self.current = next;
            }
        }
        Ok(&self.current)
    }

    fn consume(&mut self, amt: usize) {
        let n = amt.min(self.current.len());
        self.current.drain(..n);
    }
}
