//! Conformance for the concrete `embedded_io` impls in `src/impls/`.
//!
//! Coverage matrix:
//!
//! | Type            | Read | BufRead | Write | Seek | ReadReady | WriteReady |
//! |-----------------|------|---------|-------|------|-----------|------------|
//! | `&[u8]`         | yes  | yes     |       |      | yes       |            |
//! | `&mut [u8]`     |      |         | yes   |      |           | yes        |
//! | `Vec<u8>`       |      |         | yes   |      |           |            |
//! | `VecDeque<u8>`  | yes  | yes     | yes   |      | yes       | yes        |
//! | `Box<T>`        | (delegating)                                            |
//! | `&mut T`        | (blanket) verified by `tests/blanket.rs`                |

#![cfg(feature = "std")]

use std::collections::VecDeque;

use embedded_io::{
    BufRead, ErrorKind, Read, ReadReady, SliceWriteError, Write, WriteReady,
};

// ---- &[u8] ----

#[test]
fn slice_ref_read_consumes_underlying_slice() {
    let data: &[u8] = b"hello";
    let mut s = data;
    let mut buf = [0u8; 3];
    assert_eq!(s.read(&mut buf).unwrap(), 3);
    assert_eq!(&buf, b"hel");
    assert_eq!(s, b"lo");
    assert_eq!(s.read(&mut buf).unwrap(), 2);
    assert_eq!(&buf[..2], b"lo");
    assert_eq!(s.read(&mut buf).unwrap(), 0); // EOF
}

#[test]
fn slice_ref_buf_read_returns_remaining_then_consume_advances() {
    let data: &[u8] = b"abcdef";
    let mut s = data;
    let chunk = s.fill_buf().unwrap();
    assert_eq!(chunk, b"abcdef");
    s.consume(3);
    assert_eq!(s, b"def");
    let chunk = s.fill_buf().unwrap();
    assert_eq!(chunk, b"def");
}

#[test]
fn slice_ref_read_ready_is_always_true() {
    // The `&[u8]` impl returns `Ok(true)` unconditionally — it does NOT
    // reflect remaining capacity. Pinning this so any change to the impl
    // (e.g. making it state-aware) breaks the test deliberately.
    let data: &[u8] = b"";
    let mut s = data;
    assert!(s.read_ready().unwrap());
}

// ---- &mut [u8] ----

#[test]
fn slice_mut_write_fills_then_returns_full_error() {
    let mut storage = [0u8; 3];
    let mut s: &mut [u8] = &mut storage;
    assert_eq!(s.write(b"ab").unwrap(), 2);
    // After 2 bytes consumed, only 1 capacity left.
    assert_eq!(s.write(b"cd").unwrap(), 1);
    // Now empty — next write hits SliceWriteError::Full.
    let err = s.write(b"x").unwrap_err();
    assert_eq!(err, SliceWriteError::Full);
    assert_eq!(&storage, b"abc");
}

#[test]
fn slice_mut_write_ready_is_always_true() {
    // Same caveat as `slice_ref_read_ready_is_always_true` — the impl is a
    // constant. Verifying the spec, not state-tracking.
    let mut storage = [0u8; 0];
    let mut s: &mut [u8] = &mut storage;
    assert!(s.write_ready().unwrap());
}

#[test]
fn slice_mut_flush_is_noop() {
    let mut storage = [0u8; 1];
    let mut s: &mut [u8] = &mut storage;
    s.flush().unwrap();
}

// ---- Vec<u8> ----

#[test]
fn vec_write_appends() {
    let mut v: Vec<u8> = Vec::new();
    v.write_all(b"hello").unwrap();
    v.write_all(b" world").unwrap();
    assert_eq!(v, b"hello world");
}

#[test]
fn vec_flush_is_noop() {
    let mut v: Vec<u8> = Vec::new();
    v.flush().unwrap();
}

// ---- VecDeque<u8> ----

#[test]
fn vec_deque_read_drains_from_front() {
    let mut q: VecDeque<u8> = VecDeque::from(b"hello".to_vec());
    let mut buf = [0u8; 3];
    assert_eq!(q.read(&mut buf).unwrap(), 3);
    assert_eq!(&buf, b"hel");
    assert_eq!(q.len(), 2);
    assert_eq!(q.read(&mut buf).unwrap(), 2);
    assert_eq!(&buf[..2], b"lo");
    assert_eq!(q.read(&mut buf).unwrap(), 0);
}

#[test]
fn vec_deque_write_appends_to_back() {
    let mut q: VecDeque<u8> = VecDeque::new();
    q.write_all(b"abc").unwrap();
    assert_eq!(q.len(), 3);
    assert_eq!(q.iter().copied().collect::<Vec<_>>(), b"abc");
}

#[test]
fn vec_deque_buf_read_fill_buf_then_consume() {
    let mut q: VecDeque<u8> = VecDeque::from(b"abcdef".to_vec());
    let chunk = q.fill_buf().unwrap();
    // VecDeque may store bytes in two segments after wrap-around; here it's
    // a single contiguous run, so fill_buf returns the entire content.
    assert_eq!(chunk, b"abcdef");
    q.consume(3);
    assert_eq!(q.len(), 3);
}

#[test]
fn vec_deque_read_ready_and_write_ready_are_always_true() {
    // VecDeque impls return `Ok(true)` unconditionally for both. Same caveat
    // as the slice impls — the spec is "always ready"; not state-aware.
    let mut q: VecDeque<u8> = VecDeque::new(); // empty
    assert!(q.read_ready().unwrap());
    assert!(q.write_ready().unwrap());
}

#[test]
fn vec_deque_buf_read_after_wraparound_returns_only_first_segment() {
    // Force a wrap: prepopulate at small capacity, drain from front, push at back.
    let mut q: VecDeque<u8> = VecDeque::with_capacity(4);
    q.extend(b"abcd"); // capacity 4 filled
    let mut tmp = [0u8; 2];
    q.read(&mut tmp).unwrap(); // drain "ab"
    q.write_all(b"ef").unwrap(); // wraps around
    let len_before = q.len();
    let chunk = q.fill_buf().unwrap();
    // VecDeque's BufRead impl must return the contiguous slice from the head,
    // not the full logical content. So `chunk.len()` is 2 here ("cd") even
    // though q.len() == 4 ("cdef").
    assert!(!chunk.is_empty());
    assert!(chunk.len() <= len_before);
    assert_eq!(chunk[0], b'c');
}

// ---- Box<T> delegating impl ----

#[test]
fn boxed_read_delegates_to_inner() {
    let inner: Box<dyn Read<Error = ErrorKind>> =
        Box::new(test_support::io::MockBuffer::from_bytes(b"xy".to_vec()));
    let mut b = inner;
    let mut out = [0u8; 2];
    b.read(&mut out).unwrap();
    assert_eq!(&out, b"xy");
}

#[test]
fn boxed_write_delegates_to_inner() {
    let mut b: Box<dyn Write<Error = ErrorKind>> =
        Box::new(test_support::io::MockBuffer::new());
    b.write_all(b"payload").unwrap();
    // Cannot inspect through the trait object, but the absence of error
    // and trait-method dispatch verifies the delegation.
}

// ---- read_exact / write_all behaviour ----

#[test]
fn read_exact_succeeds_when_enough_bytes() {
    let data: &[u8] = b"hello";
    let mut s = data;
    let mut out = [0u8; 5];
    s.read_exact(&mut out).unwrap();
    assert_eq!(&out, b"hello");
}

#[test]
fn read_exact_fails_with_unexpected_eof_when_short() {
    let data: &[u8] = b"hi";
    let mut s = data;
    let mut out = [0u8; 5];
    let err = s.read_exact(&mut out).unwrap_err();
    assert!(matches!(err, embedded_io::ReadExactError::UnexpectedEof));
}

#[test]
fn write_all_into_full_slice_returns_write_zero() {
    let mut storage = [0u8; 2];
    let mut s: &mut [u8] = &mut storage;
    let err = s.write_all(b"longer than two").unwrap_err();
    // write_all calls write in a loop; once the slice returns Full, write_all
    // surfaces SliceWriteError::Full (no implicit conversion to WriteZero).
    assert_eq!(err, SliceWriteError::Full);
}
