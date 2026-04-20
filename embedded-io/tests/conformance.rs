//! Reference conformance suite for `embedded-io`.
//!
//! Exercises every method on the core traits via `MockBuffer` / `MockChunks`.
//! Phase 2 will expand this pattern to the rest of the workspace.

use embedded_io::{BufRead, ErrorKind, Read, ReadReady, Seek, SeekFrom, Write, WriteReady};
use test_support::io::{MockBuffer, MockChunks};

#[test]
fn read_returns_bytes_until_eof() {
    let mut buf = MockBuffer::from_bytes(b"hello".to_vec());
    let mut out = [0u8; 3];
    assert_eq!(buf.read(&mut out).unwrap(), 3);
    assert_eq!(&out, b"hel");
    assert_eq!(buf.read(&mut out).unwrap(), 2);
    assert_eq!(&out[..2], b"lo");
    assert_eq!(buf.read(&mut out).unwrap(), 0); // EOF
}

#[test]
fn read_exact_short_returns_unexpected_eof() {
    let mut buf = MockBuffer::from_bytes(b"hi".to_vec());
    let mut out = [0u8; 5];
    let err = buf.read_exact(&mut out).unwrap_err();
    assert!(matches!(err, embedded_io::ReadExactError::UnexpectedEof));
}

#[test]
fn write_grows_buffer_and_returns_bytes_written() {
    let mut buf = MockBuffer::new();
    assert_eq!(buf.write(b"hello").unwrap(), 5);
    assert_eq!(buf.write(b" world").unwrap(), 6);
    assert_eq!(buf.data(), b"hello world");
}

#[test]
fn write_all_writes_everything() {
    let mut buf = MockBuffer::new();
    buf.write_all(b"the entire payload").unwrap();
    assert_eq!(buf.data(), b"the entire payload");
}

#[test]
fn flush_increments_counter() {
    let mut buf = MockBuffer::new();
    buf.flush().unwrap();
    buf.flush().unwrap();
    assert_eq!(buf.flushes, 2);
}

#[test]
fn seek_from_start_current_end() {
    let mut buf = MockBuffer::from_bytes(b"0123456789".to_vec());
    assert_eq!(buf.seek(SeekFrom::Start(4)).unwrap(), 4);
    assert_eq!(buf.position(), 4);
    assert_eq!(buf.seek(SeekFrom::Current(2)).unwrap(), 6);
    assert_eq!(buf.position(), 6);
    assert_eq!(buf.seek(SeekFrom::End(-3)).unwrap(), 7);
    assert_eq!(buf.position(), 7);
}

#[test]
fn seek_negative_position_errors() {
    let mut buf = MockBuffer::from_bytes(b"abc".to_vec());
    assert_eq!(buf.seek(SeekFrom::Current(-100)).unwrap_err(), ErrorKind::InvalidInput);
}

#[test]
fn read_ready_reflects_pending_bytes() {
    let mut buf = MockBuffer::from_bytes(b"x".to_vec());
    assert!(buf.read_ready().unwrap());
    let mut out = [0u8; 1];
    buf.read(&mut out).unwrap();
    assert!(!buf.read_ready().unwrap()); // exhausted
}

#[test]
fn write_ready_honors_block_flag() {
    let mut buf = MockBuffer::new();
    assert!(buf.write_ready().unwrap());
    buf.block_writes = true;
    assert!(!buf.write_ready().unwrap());
}

#[test]
fn fail_next_propagates_error_to_read() {
    let mut buf = MockBuffer::from_bytes(b"x".to_vec());
    buf.fail_next = Some(ErrorKind::TimedOut);
    let mut out = [0u8; 1];
    assert_eq!(buf.read(&mut out).unwrap_err(), ErrorKind::TimedOut);
    // After taking the error, next read succeeds.
    assert_eq!(buf.read(&mut out).unwrap(), 1);
}

#[test]
fn buf_read_returns_chunks_and_consume_advances() {
    let mut chunks = MockChunks::new(vec![b"foo".to_vec(), b"bar".to_vec()]);
    let first = chunks.fill_buf().unwrap();
    assert_eq!(first, b"foo");
    chunks.consume(2);
    let still = chunks.fill_buf().unwrap();
    assert_eq!(still, b"o");
    chunks.consume(1);
    let next = chunks.fill_buf().unwrap();
    assert_eq!(next, b"bar");
}

#[test]
fn buf_read_consume_clamps_to_chunk_length() {
    let mut chunks = MockChunks::new(vec![b"abc".to_vec()]);
    let _ = chunks.fill_buf().unwrap();
    chunks.consume(100); // larger than chunk; must not panic
    let next = chunks.fill_buf().unwrap();
    assert!(next.is_empty());
}

#[test]
fn read_via_blanket_mut_ref_works() {
    let mut underlying = MockBuffer::from_bytes(b"abc".to_vec());
    let r: &mut dyn embedded_io::Read<Error = ErrorKind> = &mut underlying;
    let mut out = [0u8; 3];
    r.read(&mut out).unwrap();
    assert_eq!(&out, b"abc");
}
