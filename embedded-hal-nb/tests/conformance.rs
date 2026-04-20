//! Behavioural conformance for `embedded-hal-nb` traits.
//!
//! Focuses on the WouldBlock-priming pattern that the `nb` ecosystem is
//! built around: hardware peripherals return `Err(WouldBlock)` until ready,
//! and the consumer either polls (with `nb::block!`) or yields. These tests
//! pin both directions.

use embedded_hal_nb::{
    serial::{Read, Write},
    spi::FullDuplex,
};
use test_support::serial::{
    FullDuplexOp, MockFullDuplex, MockSerialReader, MockSerialWriter, ReadOp, WriteOp,
};

// ---- serial::Read ----

#[test]
fn serial_read_emits_byte_immediately_when_no_block() {
    let mut r = MockSerialReader::new([ReadOp::Byte { value: 0x42, would_block: 0 }]);
    assert_eq!(r.read().unwrap(), 0x42);
    r.done();
}

#[test]
fn serial_read_yields_n_wouldblocks_then_byte() {
    let mut r = MockSerialReader::new([ReadOp::Byte { value: 0x55, would_block: 3 }]);
    for _ in 0..3 {
        assert!(matches!(r.read(), Err(nb::Error::WouldBlock)));
    }
    assert_eq!(r.read().unwrap(), 0x55);
    r.done();
}

#[test]
fn serial_read_under_nb_block_macro() {
    // The canonical "blocking adapter" pattern: drive an nb-style API to
    // completion via nb::block!.
    let mut r = MockSerialReader::new([ReadOp::Byte { value: 0xAB, would_block: 5 }]);
    let byte = nb::block!(r.read()).unwrap();
    assert_eq!(byte, 0xAB);
    r.done();
}

#[test]
fn serial_read_propagates_other_error_after_blocks() {
    use embedded_hal_nb::serial::ErrorKind;
    let mut r = MockSerialReader::new([ReadOp::Err { kind: ErrorKind::Overrun, would_block: 2 }]);
    assert!(matches!(r.read(), Err(nb::Error::WouldBlock)));
    assert!(matches!(r.read(), Err(nb::Error::WouldBlock)));
    let err = r.read().unwrap_err();
    assert!(matches!(err, nb::Error::Other(ErrorKind::Overrun)));
    r.done();
}

// ---- serial::Write ----

#[test]
fn serial_write_accepts_byte_after_wouldblocks() {
    let mut w = MockSerialWriter::new([WriteOp::Byte { value: 0x10, would_block: 2 }]);
    assert!(matches!(w.write(0x10), Err(nb::Error::WouldBlock)));
    assert!(matches!(w.write(0x10), Err(nb::Error::WouldBlock)));
    w.write(0x10).unwrap();
    w.done();
}

#[test]
fn serial_write_then_flush() {
    let mut w = MockSerialWriter::new([
        WriteOp::Byte { value: 0xAA, would_block: 0 },
        WriteOp::Flush { would_block: 1 },
    ]);
    w.write(0xAA).unwrap();
    assert!(matches!(w.flush(), Err(nb::Error::WouldBlock)));
    w.flush().unwrap();
    w.done();
}

#[test]
fn serial_write_buffer_via_nb_block() {
    // Same blocking pattern as on the read side, applied to a multi-byte
    // payload — the canonical "send a string over UART" snippet.
    let mut w = MockSerialWriter::new([
        WriteOp::Byte { value: b'H', would_block: 0 },
        WriteOp::Byte { value: b'i', would_block: 1 },
    ]);
    for &byte in b"Hi" {
        nb::block!(w.write(byte)).unwrap();
    }
    w.done();
}

// ---- spi::FullDuplex ----

#[test]
fn full_duplex_round_trip_immediate() {
    let mut s = MockFullDuplex::new([
        FullDuplexOp::Write { value: 0x10, would_block: 0 },
        FullDuplexOp::Read { value: 0x20, would_block: 0 },
    ]);
    s.write(0x10).unwrap();
    assert_eq!(s.read().unwrap(), 0x20);
    s.done();
}

#[test]
fn full_duplex_yields_then_completes_via_nb_block() {
    let mut s = MockFullDuplex::new([
        FullDuplexOp::Write { value: 0xAA, would_block: 2 },
        FullDuplexOp::Read { value: 0xBB, would_block: 3 },
    ]);
    nb::block!(s.write(0xAA)).unwrap();
    let r = nb::block!(s.read()).unwrap();
    assert_eq!(r, 0xBB);
    s.done();
}

#[test]
fn full_duplex_error_propagates_after_blocks() {
    use embedded_hal_nb::spi::ErrorKind;
    let mut s = MockFullDuplex::new([FullDuplexOp::Err { kind: ErrorKind::Overrun, would_block: 1 }]);
    assert!(matches!(s.read(), Err(nb::Error::WouldBlock)));
    let err = s.read().unwrap_err();
    assert!(matches!(err, nb::Error::Other(ErrorKind::Overrun)));
    s.done();
}
