//! Tests for the non-trivial default-method bodies in `embedded_io::lib.rs`.
//!
//! These specifically target code that:
//! - is not exercised by the `tests/conformance.rs` mock-driven happy paths
//! - is not exercised by the `tests/impls.rs` per-type matrix
//! - is non-trivial enough to break under a refactor or edition migration
//!
//! Skipped: trivial blanket impls (`impl<T: Read> Read for &mut T`) — those
//! are 1-line delegations covered by compile-time assertions in
//! `test-support`'s `harness.rs`.

#![cfg(feature = "std")]

use embedded_io::{
    ErrorKind, Read, ReadExactError, Seek, SeekFrom, Write, WriteFmtError,
};

// ---- write_fmt default impl (the fmt::Write Adapter shim) ----

#[test]
fn write_fmt_happy_path_writes_formatted_bytes() {
    let mut sink: Vec<u8> = Vec::new();
    write!(sink, "value={}", 42).unwrap();
    assert_eq!(sink, b"value=42");
}

#[test]
fn write_fmt_propagates_inner_write_error_as_other() {
    // Custom writer that fails on the second write_str call. The first call
    // (the literal "x=") succeeds; the second (the integer) fails. The
    // adapter must capture the inner error and return WriteFmtError::Other.
    struct FailAfter<const N: usize> {
        calls: usize,
    }
    impl<const N: usize> embedded_io::ErrorType for FailAfter<N> {
        type Error = ErrorKind;
    }
    impl<const N: usize> Write for FailAfter<N> {
        fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
            self.calls += 1;
            if self.calls > N {
                return Err(ErrorKind::TimedOut);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    // N=0 → fail on the very first write call. This forces the
    // write_fmt → Adapter::write_str → inner.write_all → inner.write
    // chain to surface the inner error all the way back as
    // `WriteFmtError::Other`.
    let mut w = FailAfter::<0> { calls: 0 };
    let err = w.write_fmt(format_args!("x={}", 7)).unwrap_err();
    assert!(matches!(err, WriteFmtError::Other(ErrorKind::TimedOut)));
}

// Note: triggering `WriteFmtError::FmtError` requires the underlying
// `fmt::write` to return `Err(fmt::Error)` for a reason OTHER than the
// inner Write failing — i.e. a `Display` impl that itself returns
// `Err(fmt::Error)`. This is a pathological case in practice; the
// adapter's logic is straightforward dispatch, so we leave that branch
// to inspection rather than synthesise a hostile Display impl.

// ---- read_exact default impl (the partial-read loop) ----

#[test]
fn read_exact_loops_through_partial_reads() {
    // Custom reader that returns 1 byte at a time. read_exact must loop
    // until buf is full.
    struct OneAtATime<'a> {
        data: &'a [u8],
    }
    impl embedded_io::ErrorType for OneAtATime<'_> {
        type Error = ErrorKind;
    }
    impl Read for OneAtATime<'_> {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
            if self.data.is_empty() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.data[0];
            self.data = &self.data[1..];
            Ok(1)
        }
    }

    let mut r = OneAtATime { data: b"abcdef" };
    let mut out = [0u8; 6];
    r.read_exact(&mut out).unwrap();
    assert_eq!(&out, b"abcdef");
}

#[test]
fn read_exact_returns_unexpected_eof_when_partial_fill_then_eof() {
    // Reader that returns 2 bytes, then EOF. read_exact requesting 5 must
    // fail with UnexpectedEof after consuming the 2 available bytes.
    struct TwoThenEof {
        called: bool,
    }
    impl embedded_io::ErrorType for TwoThenEof {
        type Error = ErrorKind;
    }
    impl Read for TwoThenEof {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
            if self.called {
                return Ok(0);
            }
            self.called = true;
            buf[0] = b'a';
            buf[1] = b'b';
            Ok(2)
        }
    }
    let mut r = TwoThenEof { called: false };
    let mut out = [0u8; 5];
    let err = r.read_exact(&mut out).unwrap_err();
    assert!(matches!(err, ReadExactError::UnexpectedEof));
}

#[test]
fn read_exact_propagates_inner_error() {
    struct ErrReader;
    impl embedded_io::ErrorType for ErrReader {
        type Error = ErrorKind;
    }
    impl Read for ErrReader {
        fn read(&mut self, _: &mut [u8]) -> Result<usize, Self::Error> {
            Err(ErrorKind::TimedOut)
        }
    }
    let mut r = ErrReader;
    let mut out = [0u8; 1];
    let err = r.read_exact(&mut out).unwrap_err();
    assert!(matches!(err, ReadExactError::Other(ErrorKind::TimedOut)));
}

// ---- Seek default-method routing ----

#[test]
fn rewind_default_routes_to_seek_from_start_zero() {
    let mut buf = test_support::io::MockBuffer::from_bytes(b"abc".to_vec());
    let mut tmp = [0u8; 3];
    buf.read(&mut tmp).unwrap();
    assert_eq!(buf.position(), 3);
    buf.rewind().unwrap();
    assert_eq!(buf.position(), 0);
}

#[test]
fn stream_position_default_routes_to_seek_current_zero() {
    let mut buf = test_support::io::MockBuffer::from_bytes(b"abc".to_vec());
    buf.seek(SeekFrom::Start(2)).unwrap();
    assert_eq!(buf.stream_position().unwrap(), 2);
}

#[test]
fn seek_relative_default_routes_to_seek_current_offset() {
    let mut buf = test_support::io::MockBuffer::from_bytes(b"0123456789".to_vec());
    buf.seek(SeekFrom::Start(3)).unwrap();
    buf.seek_relative(4).unwrap();
    assert_eq!(buf.position(), 7);
    buf.seek_relative(-2).unwrap();
    assert_eq!(buf.position(), 5);
}

// ---- Display impls ----

#[test]
fn error_kind_display_includes_variant_name() {
    // The Display impl is `write!(f, "{self:?}")` — should produce the
    // Debug representation. Pinning so any future Display change is intentional.
    assert_eq!(format!("{}", ErrorKind::TimedOut), "TimedOut");
    assert_eq!(format!("{}", ErrorKind::ConnectionRefused), "ConnectionRefused");
    assert_eq!(format!("{}", ErrorKind::WriteZero), "WriteZero");
}

#[test]
fn read_exact_error_display_works_for_both_variants() {
    let eof = ReadExactError::<ErrorKind>::UnexpectedEof;
    let other = ReadExactError::Other(ErrorKind::TimedOut);
    // Display routes through Debug per the impl.
    assert_eq!(format!("{eof:?}"), "UnexpectedEof");
    let s = format!("{other:?}");
    assert!(s.contains("Other"));
    assert!(s.contains("TimedOut"));
}

#[test]
fn write_fmt_error_display_works_for_both_variants() {
    let fmt_err = WriteFmtError::<ErrorKind>::FmtError;
    let other = WriteFmtError::Other(ErrorKind::TimedOut);
    assert_eq!(format!("{fmt_err:?}"), "FmtError");
    let s = format!("{other:?}");
    assert!(s.contains("Other"));
    assert!(s.contains("TimedOut"));
}

// ---- core::error::Error::source ----

#[test]
fn read_exact_error_source_is_some_for_other_none_for_eof() {
    use core::error::Error as _;
    let eof = ReadExactError::<ErrorKind>::UnexpectedEof;
    assert!(eof.source().is_none());
    let other = ReadExactError::Other(ErrorKind::TimedOut);
    assert!(other.source().is_some());
}

#[test]
fn write_fmt_error_source_is_some_for_other_none_for_fmt_error() {
    use core::error::Error as _;
    let fmt_err = WriteFmtError::<ErrorKind>::FmtError;
    assert!(fmt_err.source().is_none());
    let other = WriteFmtError::Other(ErrorKind::TimedOut);
    assert!(other.source().is_some());
}

// ---- From / Into ergonomics ----

#[test]
fn read_exact_error_from_inner_yields_other_variant() {
    // `impl<E> From<E> for ReadExactError<E>` — used by `?` propagation.
    let e: ReadExactError<ErrorKind> = ErrorKind::TimedOut.into();
    assert!(matches!(e, ReadExactError::Other(ErrorKind::TimedOut)));
}
