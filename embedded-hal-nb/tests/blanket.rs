//! Compile-time verification of `embedded-hal-nb` blanket impls.

use test_support::{
    harness,
    serial::{MockFullDuplex, MockSerialReader, MockSerialWriter},
};

#[test]
fn nb_blanket_impls_resolve() {
    harness::assert_serial_read_blanket::<MockSerialReader, u8>();
    harness::assert_serial_write_blanket::<MockSerialWriter, u8>();
    harness::assert_full_duplex_blanket::<MockFullDuplex, u8>();
}
