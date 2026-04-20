//! Conformance for the concrete `embedded_io_async` impls in `src/impls/`.
//!
//! Mirrors the sync `embedded-io/tests/impls.rs` matrix. Drives every async
//! method via `pollster::block_on`.

#![cfg(feature = "std")]

use std::collections::VecDeque;

use embedded_io_async::{BufRead, Read, Seek, SeekFrom, Write};
use pollster::block_on;

// ---- &[u8] ----

#[test]
fn slice_ref_read_consumes_underlying_slice() {
    let data: &[u8] = b"hello";
    let mut s = data;
    let mut buf = [0u8; 3];
    assert_eq!(block_on(s.read(&mut buf)).unwrap(), 3);
    assert_eq!(&buf, b"hel");
    assert_eq!(s, b"lo");
    assert_eq!(block_on(s.read(&mut buf)).unwrap(), 2);
    assert_eq!(&buf[..2], b"lo");
    assert_eq!(block_on(s.read(&mut buf)).unwrap(), 0);
}

#[test]
fn slice_ref_buf_read_returns_remaining_then_consume_advances() {
    let data: &[u8] = b"abcdef";
    let mut s = data;
    let chunk = block_on(s.fill_buf()).unwrap();
    assert_eq!(chunk, b"abcdef");
    s.consume(3);
    assert_eq!(s, b"def");
}

// ---- &mut [u8] ----

#[test]
fn slice_mut_write_then_full() {
    use embedded_io::SliceWriteError;
    let mut storage = [0u8; 3];
    let mut s: &mut [u8] = &mut storage;
    assert_eq!(block_on(s.write(b"ab")).unwrap(), 2);
    assert_eq!(block_on(s.write(b"cd")).unwrap(), 1);
    let err = block_on(s.write(b"x")).unwrap_err();
    assert_eq!(err, SliceWriteError::Full);
    assert_eq!(&storage, b"abc");
}

#[test]
fn slice_mut_flush_is_noop() {
    let mut storage = [0u8; 1];
    let mut s: &mut [u8] = &mut storage;
    block_on(s.flush()).unwrap();
}

// ---- Vec<u8> ----

#[test]
fn vec_write_appends() {
    let mut v: Vec<u8> = Vec::new();
    block_on(v.write_all(b"hello world")).unwrap();
    assert_eq!(v, b"hello world");
}

#[test]
fn vec_flush_is_noop() {
    let mut v: Vec<u8> = Vec::new();
    block_on(v.flush()).unwrap();
}

// ---- VecDeque<u8> ----

#[test]
fn vec_deque_read_drains_from_front() {
    let mut q: VecDeque<u8> = VecDeque::from(b"hello".to_vec());
    let mut buf = [0u8; 3];
    assert_eq!(block_on(q.read(&mut buf)).unwrap(), 3);
    assert_eq!(&buf, b"hel");
    assert_eq!(q.len(), 2);
}

#[test]
fn vec_deque_write_appends_to_back() {
    let mut q: VecDeque<u8> = VecDeque::new();
    block_on(q.write_all(b"abc")).unwrap();
    assert_eq!(q.iter().copied().collect::<Vec<_>>(), b"abc");
}

#[test]
fn vec_deque_buf_read_fill_buf_then_consume() {
    let mut q: VecDeque<u8> = VecDeque::from(b"abcdef".to_vec());
    let chunk = block_on(q.fill_buf()).unwrap();
    assert_eq!(chunk, b"abcdef");
    q.consume(3);
    assert_eq!(q.len(), 3);
}

#[test]
fn vec_deque_buf_read_after_wraparound_returns_first_segment_only() {
    let mut q: VecDeque<u8> = VecDeque::with_capacity(4);
    q.extend(b"abcd");
    let mut tmp = [0u8; 2];
    block_on(q.read(&mut tmp)).unwrap(); // drains "ab"
    block_on(q.write_all(b"ef")).unwrap(); // wraps
    let len_before = q.len();
    let chunk = block_on(q.fill_buf()).unwrap();
    assert!(!chunk.is_empty());
    assert!(chunk.len() <= len_before);
    assert_eq!(chunk[0], b'c');
}

// ---- Box<T> delegating impl ----
//
// `embedded_io_async::Read`/`Write` are not dyn-compatible (their methods are
// `async fn`). We therefore exercise the `Box<T>` blanket impl through a
// concrete `Box<MockBufferAsync>`, which still resolves the `impl<T> Read for
// Box<T>` blanket but skips the trait object route.

#[test]
fn boxed_concrete_read_delegates_to_inner() {
    use test_support::io_async::MockBufferAsync;
    let mut b: Box<MockBufferAsync> = Box::new(MockBufferAsync::from_bytes(b"xy".to_vec()));
    let mut out = [0u8; 2];
    block_on(b.read(&mut out)).unwrap();
    assert_eq!(&out, b"xy");
}

#[test]
fn boxed_concrete_write_delegates_to_inner() {
    use test_support::io_async::MockBufferAsync;
    let mut b: Box<MockBufferAsync> = Box::new(MockBufferAsync::new());
    block_on(b.write_all(b"payload")).unwrap();
    assert_eq!(b.data(), b"payload");
}

// ---- Seek round-trip via MockBufferAsync ----

#[test]
fn seek_round_trip_on_mock_buffer_async() {
    use test_support::io_async::MockBufferAsync;
    let mut b = MockBufferAsync::new();
    block_on(b.write(b"0123456789")).unwrap();
    assert_eq!(block_on(b.seek(SeekFrom::Start(4))).unwrap(), 4);
    assert_eq!(block_on(b.seek(SeekFrom::Current(2))).unwrap(), 6);
    assert_eq!(block_on(b.seek(SeekFrom::End(-3))).unwrap(), 7);
    assert_eq!(b.position(), 7);
}
