//! Compile-time verification of `embedded-io-async` blanket impls.

use test_support::{harness, io_async::{MockBufferAsync, MockChunksAsync}};

#[test]
fn async_blanket_impls_resolve() {
    harness::assert_read_async_blanket::<MockBufferAsync>();
    harness::assert_write_async_blanket::<MockBufferAsync>();
    harness::assert_seek_async_blanket::<MockBufferAsync>();
    harness::assert_buf_read_async_blanket::<MockChunksAsync>();
}
