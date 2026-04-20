//! Round-trip tests for `FromTokio` (tokio AsyncRead/Write/BufRead/Seek →
//! embedded_io_async).
//!
//! Tokio's async I/O is poll-based; the adapter wraps it in `poll_fn` to
//! produce real `Future`s. These tests run inside `#[tokio::test]` so the
//! adapter's polling logic gets exercised against tokio's actual scheduler.
//!
//! Note: there is no `ToTokio` adapter (see TODO in `tokio_1.rs`).

use embedded_io::SeekFrom;
use embedded_io_adapters::tokio_1::FromTokio;
use embedded_io_async::{BufRead as _, Read as _, Seek as _, Write as _};
use std::io::Cursor;
use tokio::io::BufReader;

#[tokio::test]
async fn from_tokio_read_round_trips() {
    let mut a = FromTokio::new(Cursor::new(b"hello".to_vec()));
    let mut out = [0u8; 5];
    let n = a.read(&mut out).await.unwrap();
    assert_eq!(n, 5);
    assert_eq!(&out, b"hello");
}

#[tokio::test]
async fn from_tokio_read_empty_buf_short_circuits() {
    // The adapter has a hand-coded `if buf.is_empty() { return Ok(0) }`
    // because tokio's poll_read can hang in that case. Pin this behaviour.
    let mut a = FromTokio::new(Cursor::new(b"data".to_vec()));
    let mut empty: [u8; 0] = [];
    let n = a.read(&mut empty).await.unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn from_tokio_buf_read_returns_chunks() {
    let mut a = FromTokio::new(BufReader::new(Cursor::new(b"abcdef".to_vec())));
    let chunk = a.fill_buf().await.unwrap();
    assert_eq!(chunk, b"abcdef");
    a.consume(3);
    assert_eq!(a.fill_buf().await.unwrap(), b"def");
}

#[tokio::test]
async fn from_tokio_write_round_trips() {
    let mut a = FromTokio::new(Cursor::new(Vec::new()));
    a.write(b"abc").await.unwrap();
    a.write(b"def").await.unwrap();
    a.flush().await.unwrap();
    assert_eq!(a.inner().get_ref(), b"abcdef");
}

#[tokio::test]
async fn from_tokio_seek_round_trips() {
    let mut a = FromTokio::new(Cursor::new(b"0123456789".to_vec()));
    assert_eq!(a.seek(SeekFrom::Start(4)).await.unwrap(), 4);
    assert_eq!(a.seek(SeekFrom::Current(2)).await.unwrap(), 6);
    assert_eq!(a.seek(SeekFrom::End(-3)).await.unwrap(), 7);
}
