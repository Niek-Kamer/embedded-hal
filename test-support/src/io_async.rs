//! Async mocks for `embedded_io_async`.
//!
//! Mirrors [`crate::io::MockBuffer`] / [`crate::io::MockChunks`] with async
//! method bodies. Internally identical state — async fn just wraps the same
//! cursor/chunk logic, so behaviour stays consistent across sync and async.

extern crate alloc;
use alloc::collections::VecDeque;
use alloc::vec::Vec;

use embedded_io::ErrorKind;
use embedded_io_async::{BufRead, ErrorType, Read, Seek, SeekFrom, Write};

#[derive(Debug, Default)]
pub struct MockBufferAsync {
    data: Vec<u8>,
    pos: usize,
    pub fail_next: Option<ErrorKind>,
    pub flushes: usize,
}

impl MockBufferAsync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_bytes(data: impl Into<Vec<u8>>) -> Self {
        Self { data: data.into(), ..Self::default() }
    }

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

impl ErrorType for MockBufferAsync {
    type Error = ErrorKind;
}

impl Read for MockBufferAsync {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        self.take_fail()?;
        let remaining = self.data.len().saturating_sub(self.pos);
        let n = remaining.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Write for MockBufferAsync {
    async fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        self.take_fail()?;
        let end = self.pos + buf.len();
        if end > self.data.len() {
            self.data.resize(end, 0);
        }
        self.data[self.pos..end].copy_from_slice(buf);
        self.pos = end;
        Ok(buf.len())
    }

    async fn flush(&mut self) -> Result<(), Self::Error> {
        self.take_fail()?;
        self.flushes += 1;
        Ok(())
    }
}

impl Seek for MockBufferAsync {
    async fn seek(&mut self, pos: SeekFrom) -> Result<u64, Self::Error> {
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

#[derive(Debug)]
pub struct MockChunksAsync {
    chunks: VecDeque<Vec<u8>>,
    current: Vec<u8>,
}

impl MockChunksAsync {
    pub fn new<I: IntoIterator<Item = Vec<u8>>>(chunks: I) -> Self {
        Self { chunks: chunks.into_iter().collect(), current: Vec::new() }
    }
}

impl ErrorType for MockChunksAsync {
    type Error = ErrorKind;
}

impl Read for MockChunksAsync {
    async fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        let avail = self.fill_buf().await?;
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl BufRead for MockChunksAsync {
    async fn fill_buf(&mut self) -> Result<&[u8], Self::Error> {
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
