//! Behavioural conformance for `embedded-hal-async` traits.
//!
//! Mirrors `embedded-hal`'s `tests/conformance.rs` against the async mocks.
//! All futures are driven via `pollster::block_on`.

use embedded_hal_async::{
    delay::DelayNs,
    digital::{InputPin, OutputPin, StatefulOutputPin, Wait},
    i2c::I2c,
    spi::{SpiBus, SpiDevice},
};
use embedded_hal::{
    digital::PinState,
    spi::Operation as SpiOp,
};
use pollster::block_on;
use test_support::{
    delay_async::MockDelayAsync,
    digital::{InputOp as Pin, OutputOp as Out},
    digital_async::{MockInputPinAsync, MockOutputPinAsync, MockWait, WaitOp},
    i2c::I2cOp as I2cExpected,
    i2c_async::MockI2cAsync,
    spi::{BusOp, DevTxOp, DeviceOp},
    spi_async::{MockSpiBusAsync, MockSpiDeviceAsync},
};

// ---- DelayNs default routing ----

#[test]
fn delay_us_routes_to_delay_ns() {
    let mut d = MockDelayAsync::new();
    block_on(d.delay_us(1));
    assert_eq!(d.log(), &[1_000]);
}

#[test]
fn delay_ms_routes_to_delay_ns() {
    let mut d = MockDelayAsync::new();
    block_on(d.delay_ms(2));
    assert_eq!(d.log(), &[2_000_000]);
}

// ---- Digital ----

#[test]
fn output_pin_set_state_routes_to_set_high_low() {
    let mut pin = MockOutputPinAsync::new([Out::SetHigh, Out::SetLow]);
    block_on(pin.set_state(PinState::High)).unwrap();
    block_on(pin.set_state(PinState::Low)).unwrap();
    pin.done();
}

#[test]
fn stateful_toggle_default_routes_correctly() {
    let mut pin = MockOutputPinAsync::new([Out::IsSetLow(true), Out::SetHigh]);
    block_on(pin.toggle()).unwrap();
    pin.done();
}

#[test]
fn input_pin_returns_high_and_low_independently() {
    let mut pin = MockInputPinAsync::new([Pin::IsHigh(true), Pin::IsLow(false)]);
    assert!(block_on(pin.is_high()).unwrap());
    assert!(!block_on(pin.is_low()).unwrap());
    pin.done();
}

// ---- Wait ----

#[test]
fn wait_for_each_edge_kind() {
    let mut w = MockWait::new([
        WaitOp::High,
        WaitOp::Low,
        WaitOp::RisingEdge,
        WaitOp::FallingEdge,
        WaitOp::AnyEdge,
    ]);
    block_on(w.wait_for_high()).unwrap();
    block_on(w.wait_for_low()).unwrap();
    block_on(w.wait_for_rising_edge()).unwrap();
    block_on(w.wait_for_falling_edge()).unwrap();
    block_on(w.wait_for_any_edge()).unwrap();
    w.done();
}

// ---- I2C default-method routing ----

#[test]
fn i2c_read_routes_through_transaction() {
    let mut bus = MockI2cAsync::new([I2cExpected::read(0x42, [0xAA])]);
    let mut buf = [0u8; 1];
    block_on(bus.read(0x42, &mut buf)).unwrap();
    assert_eq!(buf, [0xAA]);
    bus.done();
}

#[test]
fn i2c_write_routes_through_transaction() {
    let mut bus = MockI2cAsync::new([I2cExpected::write(0x42, [0xCC])]);
    block_on(bus.write(0x42, &[0xCC])).unwrap();
    bus.done();
}

#[test]
fn i2c_write_read_routes_through_transaction() {
    let mut bus = MockI2cAsync::new([I2cExpected::write_read(0x42, [0x01], [0x02])]);
    let mut r = [0u8; 1];
    block_on(bus.write_read(0x42, &[0x01], &mut r)).unwrap();
    assert_eq!(r, [0x02]);
    bus.done();
}

// ---- SpiBus ----

#[test]
fn spi_bus_read_write_transfer_flush_all_dispatch() {
    let mut bus = MockSpiBusAsync::new([
        BusOp::Write(vec![0x01]),
        BusOp::Read(vec![0xAA]),
        BusOp::Transfer { write: vec![0x02], returns: vec![0xBB] },
        BusOp::TransferInPlace { send: vec![0x03], returns: vec![0xCC] },
        BusOp::Flush,
    ]);
    block_on(bus.write(&[0x01])).unwrap();
    let mut r = [0u8; 1];
    block_on(bus.read(&mut r)).unwrap();
    assert_eq!(r, [0xAA]);
    let mut r2 = [0u8; 1];
    block_on(bus.transfer(&mut r2, &[0x02])).unwrap();
    assert_eq!(r2, [0xBB]);
    let mut buf = [0x03u8; 1];
    block_on(bus.transfer_in_place(&mut buf)).unwrap();
    assert_eq!(buf, [0xCC]);
    block_on(bus.flush()).unwrap();
    bus.done();
}

// ---- SpiDevice default routing ----

#[test]
fn spi_device_read_routes_through_transaction() {
    let mut dev = MockSpiDeviceAsync::new([DeviceOp::Transaction(vec![DevTxOp::Read(vec![0xCD])])]);
    let mut r = [0u8; 1];
    block_on(dev.read(&mut r)).unwrap();
    assert_eq!(r, [0xCD]);
    dev.done();
}

#[test]
fn spi_device_explicit_transaction_with_delay_op() {
    let mut dev = MockSpiDeviceAsync::new([DeviceOp::Transaction(vec![
        DevTxOp::Write(vec![0x01]),
        DevTxOp::DelayNs(100),
        DevTxOp::Read(vec![0x02]),
    ])]);
    let mut r = [0u8; 1];
    block_on(
        dev.transaction(&mut [SpiOp::Write(&[0x01]), SpiOp::DelayNs(100), SpiOp::Read(&mut r)]),
    )
    .unwrap();
    assert_eq!(r, [0x02]);
    dev.done();
}
