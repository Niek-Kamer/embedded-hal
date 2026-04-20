//! Compile-time verification that every blanket impl in `embedded-hal-async` resolves.

use test_support::{
    delay_async::MockDelayAsync,
    digital_async::{MockInputPinAsync, MockOutputPinAsync, MockWait},
    harness,
    i2c::MockI2c,
    i2c_async::MockI2cAsync,
    spi_async::{MockSpiBusAsync, MockSpiDeviceAsync},
};

#[test]
fn async_blanket_impls_resolve() {
    let _ = std::any::type_name::<MockI2c>(); // silence unused-import for the shared MockI2c symbol
    harness::assert_input_pin_async_blanket::<MockInputPinAsync>();
    harness::assert_output_pin_async_blanket::<MockOutputPinAsync>();
    harness::assert_stateful_output_pin_async_blanket::<MockOutputPinAsync>();
    harness::assert_wait_blanket::<MockWait>();
    harness::assert_delay_ns_async_blanket::<MockDelayAsync>();
    harness::assert_i2c_async_blanket::<MockI2cAsync, embedded_hal::i2c::SevenBitAddress>();
    harness::assert_spi_bus_async_blanket::<MockSpiBusAsync, u8>();
    harness::assert_spi_device_async_blanket::<MockSpiDeviceAsync, u8>();
}
