//! Compile-time verification that every blanket impl in `embedded-hal` resolves.
//!
//! These functions are never called — they only need to type-check. If a
//! workspace blanket impl regresses (e.g. someone removes
//! `impl<T: I2c<A>> I2c<A> for &mut T`), this file fails to build.

use test_support::{
    digital::{MockInputPin, MockOutputPin},
    delay::MockDelay,
    harness,
    i2c::MockI2c,
    pwm::MockPwm,
    spi::{MockSpiBus, MockSpiDevice},
};

#[test]
fn blanket_impls_resolve() {
    harness::assert_input_pin_blanket::<MockInputPin>();
    harness::assert_output_pin_blanket::<MockOutputPin>();
    harness::assert_stateful_output_pin_blanket::<MockOutputPin>();
    harness::assert_delay_ns_blanket::<MockDelay>();
    harness::assert_i2c_blanket::<MockI2c, embedded_hal::i2c::SevenBitAddress>();
    harness::assert_spi_bus_blanket::<MockSpiBus, u8>();
    harness::assert_spi_device_blanket::<MockSpiDevice, u8>();
    harness::assert_set_duty_cycle_blanket::<MockPwm>();
}
