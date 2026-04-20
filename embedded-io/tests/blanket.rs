//! Compile-time verification of `embedded-io` blanket impls.

use test_support::{harness, io::MockBuffer};

#[test]
fn blanket_impls_resolve() {
    harness::assert_read_blanket::<MockBuffer>();
    harness::assert_write_blanket::<MockBuffer>();
    harness::assert_seek_blanket::<MockBuffer>();
    // BufRead is only implemented by MockChunks in our mocks.
    harness::assert_buf_read_blanket::<test_support::io::MockChunks>();
}
