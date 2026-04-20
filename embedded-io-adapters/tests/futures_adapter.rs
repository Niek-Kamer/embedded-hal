//! Round-trip tests for `FromFutures` (futures::io traits →
//! embedded_io_async).
//!
//! Driven via `pollster::block_on` — futures' `Cursor` doesn't need an
//! external runtime, just a way to drive the future to completion.
//!
//! Note: there is no `ToFutures` adapter (see TODO in `futures_03.rs`).

use embedded_io::SeekFrom;
use embedded_io_adapters::futures_03::FromFutures;
use embedded_io_async::{BufRead as _, Read as _, Seek as _, Write as _};
use futures::io::{BufReader, Cursor};
use pollster::block_on;

#[test]
fn from_futures_read_round_trips() {
    let mut a = FromFutures::new(Cursor::new(b"hello".to_vec()));
    let mut out = [0u8; 5];
    let n = block_on(a.read(&mut out)).unwrap();
    assert_eq!(n, 5);
    assert_eq!(&out, b"hello");
}

#[test]
fn from_futures_buf_read_returns_chunks() {
    let mut a = FromFutures::new(BufReader::new(Cursor::new(b"abcdef".to_vec())));
    assert_eq!(block_on(a.fill_buf()).unwrap(), b"abcdef");
    a.consume(3);
    assert_eq!(block_on(a.fill_buf()).unwrap(), b"def");
}

#[test]
fn from_futures_write_round_trips() {
    let mut a = FromFutures::new(Cursor::new(Vec::new()));
    block_on(a.write(b"xyz")).unwrap();
    block_on(a.flush()).unwrap();
    assert_eq!(a.inner().get_ref(), b"xyz");
}

#[test]
fn from_futures_seek_round_trips() {
    let mut a = FromFutures::new(Cursor::new(b"0123456789".to_vec()));
    assert_eq!(block_on(a.seek(SeekFrom::Start(4))).unwrap(), 4);
    assert_eq!(block_on(a.seek(SeekFrom::Current(2))).unwrap(), 6);
    assert_eq!(block_on(a.seek(SeekFrom::End(-3))).unwrap(), 7);
}
