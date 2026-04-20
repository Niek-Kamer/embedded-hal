//! Round-trip + error-mapping tests for `embedded_io_adapters::std`.
//!
//! Two directions:
//! - `FromStd<T>` lets a `std::io::*` reader/writer act as `embedded_io::*`.
//! - `ToStd<T>` lets an `embedded_io::*` reader/writer act as `std::io::*`.
//!
//! The adapter forwards data and translates error kinds. These tests pin
//! both behaviours so dep bumps that change the std API surface get caught.

use std::io::{self, BufReader, Cursor, Read as _, Seek as _, SeekFrom as StdSeekFrom, Write as _};

use embedded_io::{
    BufRead as _, ErrorKind as EioKind, Read as EioRead, Seek as EioSeek, SeekFrom as EioSeekFrom,
    Write as EioWrite,
};
use embedded_io_adapters::std::{to_std_error, FromStd, ToStd};
use test_support::io::MockBuffer;

// ---- FromStd: std::io::* → embedded_io::* ----

#[test]
fn from_std_read_round_trips_bytes() {
    let mut a = FromStd::new(Cursor::new(b"abc".to_vec()));
    let mut buf = [0u8; 3];
    assert_eq!(EioRead::read(&mut a, &mut buf).unwrap(), 3);
    assert_eq!(&buf, b"abc");
    assert_eq!(EioRead::read(&mut a, &mut buf).unwrap(), 0); // EOF
}

#[test]
fn from_std_read_exact_short_returns_unexpected_eof() {
    let mut a = FromStd::new(Cursor::new(b"hi".to_vec()));
    let mut buf = [0u8; 5];
    let err = a.read_exact(&mut buf).unwrap_err();
    assert!(matches!(err, embedded_io::ReadExactError::UnexpectedEof));
}

#[test]
fn from_std_write_grows_inner_vec() {
    let mut a = FromStd::new(Cursor::new(Vec::new()));
    EioWrite::write(&mut a, b"hello").unwrap();
    EioWrite::write(&mut a, b" world").unwrap();
    assert_eq!(a.inner().get_ref(), b"hello world");
}

#[test]
fn from_std_write_zero_on_full_inner_slice_becomes_write_zero_error() {
    // A bare slice writer accepts only as many bytes as fit; once empty it
    // returns Ok(0). FromStd must convert that to WriteZero per its impl.
    let mut buf = [0u8; 3];
    let cursor = Cursor::new(&mut buf[..]);
    let mut a = FromStd::new(cursor);
    EioWrite::write(&mut a, b"abc").unwrap();
    let err = EioWrite::write(&mut a, b"x").unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::WriteZero);
}

#[test]
fn from_std_seek_works_with_eio_seek_from() {
    let mut a = FromStd::new(Cursor::new(b"0123456789".to_vec()));
    assert_eq!(EioSeek::seek(&mut a, EioSeekFrom::Start(4)).unwrap(), 4);
    assert_eq!(EioSeek::seek(&mut a, EioSeekFrom::Current(2)).unwrap(), 6);
    assert_eq!(EioSeek::seek(&mut a, EioSeekFrom::End(-3)).unwrap(), 7);
}

#[test]
fn from_std_buf_read_via_buf_reader() {
    let mut a = FromStd::new(BufReader::new(Cursor::new(b"foo".to_vec())));
    let chunk = a.fill_buf().unwrap();
    assert_eq!(chunk, b"foo");
    a.consume(2);
    assert_eq!(a.fill_buf().unwrap(), b"o");
}

// ---- ToStd: embedded_io::* → std::io::* ----

#[test]
fn to_std_read_forwards_to_eio_read() {
    let inner = MockBuffer::from_bytes(b"abc".to_vec());
    let mut a = ToStd::new(inner);
    let mut out = [0u8; 3];
    a.read_exact(&mut out).unwrap();
    assert_eq!(&out, b"abc");
}

#[test]
fn to_std_write_round_trips() {
    let mut a = ToStd::new(MockBuffer::new());
    a.write_all(b"payload").unwrap();
    assert_eq!(a.inner().data(), b"payload");
}

#[test]
fn to_std_write_zero_eio_error_becomes_ok_zero() {
    // The reverse of the FromStd test — a `WriteZero` from the inner
    // embedded_io::Write must become `Ok(0)` on the std side, NOT a hard error.
    let mut inner = MockBuffer::new();
    inner.fail_next = Some(EioKind::WriteZero);
    let mut a = ToStd::new(inner);
    let n = a.write(b"x").unwrap();
    assert_eq!(n, 0);
}

#[test]
fn to_std_seek_round_trips() {
    let mut inner = MockBuffer::new();
    EioWrite::write(&mut inner, b"0123456789").unwrap();
    let mut a = ToStd::new(inner);
    assert_eq!(a.seek(StdSeekFrom::Start(3)).unwrap(), 3);
    assert_eq!(a.stream_position().unwrap(), 3);
    a.rewind().unwrap();
    assert_eq!(a.stream_position().unwrap(), 0);
}

// ---- Error-kind mapping ----
//
// embedded_io::ErrorKind ↔ std::io::ErrorKind is bidirectional via `From`
// impls in embedded-io. These tests pin a representative cross-section so
// bumping rustc / std doesn't silently change the mapping.

#[test]
fn error_kind_mapping_round_trips() {
    use embedded_io::ErrorKind as E;
    use std::io::ErrorKind as S;

    let pairs = [
        (E::NotFound, S::NotFound),
        (E::PermissionDenied, S::PermissionDenied),
        (E::ConnectionRefused, S::ConnectionRefused),
        (E::ConnectionReset, S::ConnectionReset),
        (E::ConnectionAborted, S::ConnectionAborted),
        (E::NotConnected, S::NotConnected),
        (E::AddrInUse, S::AddrInUse),
        (E::AddrNotAvailable, S::AddrNotAvailable),
        (E::BrokenPipe, S::BrokenPipe),
        (E::AlreadyExists, S::AlreadyExists),
        (E::InvalidInput, S::InvalidInput),
        (E::InvalidData, S::InvalidData),
        (E::TimedOut, S::TimedOut),
        (E::Interrupted, S::Interrupted),
        (E::Unsupported, S::Unsupported),
        (E::OutOfMemory, S::OutOfMemory),
        (E::WriteZero, S::WriteZero),
    ];

    for (eio, std) in pairs {
        let to_std: S = eio.into();
        assert_eq!(to_std, std, "eio → std mapping for {eio:?}");
        let to_eio: E = std.into();
        assert_eq!(to_eio, eio, "std → eio mapping for {std:?}");
    }
}

#[test]
fn unknown_std_error_kind_maps_to_other() {
    use std::io::ErrorKind as S;
    let to_eio: EioKind = S::UnexpectedEof.into();
    assert_eq!(to_eio, EioKind::Other);
}

#[test]
fn to_std_error_preserves_kind_from_eio_error() {
    let err = to_std_error(EioKind::TimedOut);
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}
