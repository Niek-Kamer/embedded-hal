//! Behavioural conformance for `embedded-hal` traits.
//!
//! Drives every default method body through a mock and asserts the routing.
//! Catches accidental changes to default-method implementations during
//! refactors or version bumps.

use embedded_hal::{
    delay::DelayNs,
    digital::{InputPin, OutputPin, PinState, StatefulOutputPin},
    i2c::I2c,
    pwm::SetDutyCycle,
    spi::{Operation as SpiOp, SpiBus, SpiDevice},
};
use test_support::{
    delay::MockDelay,
    digital::{InputOp as Pin, MockInputPin, MockOutputPin, OutputOp as Out},
    i2c::{I2cOp as I2cExpected, MockI2c},
    pwm::MockPwm,
    spi::{BusOp, DevTxOp, DeviceOp, MockSpiBus, MockSpiDevice},
};

// ---- DelayNs default routing ----

#[test]
fn delay_us_routes_to_delay_ns() {
    let mut d = MockDelay::new();
    d.delay_us(1);
    assert_eq!(d.log(), &[1_000]);
}

#[test]
fn delay_ms_routes_to_delay_ns() {
    let mut d = MockDelay::new();
    d.delay_ms(2);
    assert_eq!(d.log(), &[2_000_000]);
}

#[test]
fn delay_us_handles_overflow_via_chunking() {
    // delay_us internal MAX_MICROS = u32::MAX / 1000. Asking for more
    // forces the loop in the default impl. Pick a value > MAX_MICROS.
    let mut d = MockDelay::new();
    let max_micros = u32::MAX / 1_000;
    d.delay_us(max_micros + 5);
    // Two calls expected: one full chunk, one remainder.
    assert_eq!(d.log().len(), 2);
}

// ---- Digital ----

#[test]
fn output_pin_set_state_routes_to_set_high_low() {
    // The default `set_state` impl maps PinState::High → set_high, Low → set_low.
    let mut pin = MockOutputPin::new([Out::SetHigh, Out::SetLow]);
    pin.set_state(PinState::High).unwrap();
    pin.set_state(PinState::Low).unwrap();
    pin.done();
}

#[test]
fn output_pin_set_state_via_blanket_mut_ref() {
    let mut underlying = MockOutputPin::new([Out::SetHigh]);
    let r: &mut dyn OutputPin<Error = embedded_hal::digital::ErrorKind> = &mut underlying;
    r.set_state(PinState::High).unwrap();
    underlying.done();
}

#[test]
fn stateful_toggle_default_routes_through_is_set_low_and_set_high() {
    // Default toggle:
    //   let was_low: bool = self.is_set_low()?;
    //   self.set_state(PinState::from(was_low))
    // PinState::from(true) == High, and the default `set_state` routes High → set_high.
    // So the script is exactly [IsSetLow(true), SetHigh].
    let mut pin = MockOutputPin::new([Out::IsSetLow(true), Out::SetHigh]);
    pin.toggle().unwrap();
    pin.done();
}

#[test]
fn stateful_toggle_when_high_routes_to_set_low() {
    // Same path with was_low=false → set_state(Low) → set_low.
    let mut pin = MockOutputPin::new([Out::IsSetLow(false), Out::SetLow]);
    pin.toggle().unwrap();
    pin.done();
}

#[test]
fn input_pin_returns_high_and_low_independently() {
    // is_high and is_low are separate required methods; verify both work.
    let mut pin = MockInputPin::new([Pin::IsHigh(true), Pin::IsLow(false)]);
    assert!(pin.is_high().unwrap());
    assert!(!pin.is_low().unwrap());
    pin.done();
}

// ---- PWM SetDutyCycle defaults ----

#[test]
fn set_duty_cycle_fully_off_writes_zero() {
    let mut p = MockPwm::new(1000);
    p.set_duty_cycle_fully_off().unwrap();
    assert_eq!(p.log(), &[0]);
}

#[test]
fn set_duty_cycle_fully_on_writes_max() {
    let mut p = MockPwm::new(1000);
    p.set_duty_cycle_fully_on().unwrap();
    assert_eq!(p.log(), &[1000]);
}

#[test]
fn set_duty_cycle_percent_translates_to_fraction_of_max() {
    let mut p = MockPwm::new(1000);
    p.set_duty_cycle_percent(50).unwrap();
    p.set_duty_cycle_percent(25).unwrap();
    p.set_duty_cycle_percent(100).unwrap();
    assert_eq!(p.log(), &[500, 250, 1000]);
}

#[test]
fn set_duty_cycle_fraction_uses_u32_math_no_overflow() {
    // 65535 * 65535 / 65535 = 65535 — exercises the u32 widening path.
    let mut p = MockPwm::new(u16::MAX);
    p.set_duty_cycle_fraction(u16::MAX, u16::MAX).unwrap();
    assert_eq!(p.log(), &[u16::MAX]);
}

// ---- I2C default-method routing ----

#[test]
fn i2c_read_routes_through_transaction() {
    let mut bus = MockI2c::new([I2cExpected::read(0x42, [0xAA, 0xBB])]);
    let mut buf = [0u8; 2];
    bus.read(0x42, &mut buf).unwrap();
    assert_eq!(buf, [0xAA, 0xBB]);
    bus.done();
}

#[test]
fn i2c_write_routes_through_transaction() {
    let mut bus = MockI2c::new([I2cExpected::write(0x42, [0xCC, 0xDD])]);
    bus.write(0x42, &[0xCC, 0xDD]).unwrap();
    bus.done();
}

#[test]
fn i2c_write_read_routes_through_transaction_with_two_ops() {
    let mut bus = MockI2c::new([I2cExpected::write_read(0x42, [0x01], [0x02, 0x03])]);
    let mut r = [0u8; 2];
    bus.write_read(0x42, &[0x01], &mut r).unwrap();
    assert_eq!(r, [0x02, 0x03]);
    bus.done();
}

#[test]
fn i2c_transaction_supports_mixed_read_write() {
    use embedded_hal::i2c::Operation;
    let mut bus = MockI2c::new([I2cExpected::Transaction {
        addr: 0x42,
        ops: vec![
            test_support::i2c::TxOp::ExpectWrite(vec![0x10]),
            test_support::i2c::TxOp::ProvideRead(vec![0x20, 0x21]),
            test_support::i2c::TxOp::ExpectWrite(vec![0x30]),
        ],
    }]);
    let mut r = [0u8; 2];
    bus.transaction(
        0x42,
        &mut [
            Operation::Write(&[0x10]),
            Operation::Read(&mut r),
            Operation::Write(&[0x30]),
        ],
    )
    .unwrap();
    assert_eq!(r, [0x20, 0x21]);
    bus.done();
}

// ---- SpiBus required methods ----

#[test]
fn spi_bus_read_write_transfer_flush_all_dispatch() {
    let mut bus = MockSpiBus::new([
        BusOp::Write(vec![0x01]),
        BusOp::Read(vec![0xAA]),
        BusOp::Transfer { write: vec![0x02], returns: vec![0xBB] },
        BusOp::TransferInPlace { send: vec![0x03], returns: vec![0xCC] },
        BusOp::Flush,
    ]);
    bus.write(&[0x01]).unwrap();
    let mut r = [0u8; 1];
    bus.read(&mut r).unwrap();
    assert_eq!(r, [0xAA]);
    let mut r2 = [0u8; 1];
    bus.transfer(&mut r2, &[0x02]).unwrap();
    assert_eq!(r2, [0xBB]);
    let mut buf = [0x03u8; 1];
    bus.transfer_in_place(&mut buf).unwrap();
    assert_eq!(buf, [0xCC]);
    bus.flush().unwrap();
    bus.done();
}

// ---- SpiDevice default-method routing ----

#[test]
fn spi_device_read_routes_through_transaction() {
    let mut dev = MockSpiDevice::new([DeviceOp::Transaction(vec![DevTxOp::Read(vec![0xCD])])]);
    let mut r = [0u8; 1];
    dev.read(&mut r).unwrap();
    assert_eq!(r, [0xCD]);
    dev.done();
}

#[test]
fn spi_device_write_routes_through_transaction() {
    let mut dev = MockSpiDevice::new([DeviceOp::Transaction(vec![DevTxOp::Write(vec![0xAB])])]);
    dev.write(&[0xAB]).unwrap();
    dev.done();
}

#[test]
fn spi_device_transfer_routes_through_transaction() {
    let mut dev = MockSpiDevice::new([DeviceOp::Transaction(vec![DevTxOp::Transfer {
        write: vec![0x10],
        returns: vec![0x20],
    }])]);
    let mut r = [0u8; 1];
    dev.transfer(&mut r, &[0x10]).unwrap();
    assert_eq!(r, [0x20]);
    dev.done();
}

#[test]
fn spi_device_transfer_in_place_routes_through_transaction() {
    let mut dev = MockSpiDevice::new([DeviceOp::Transaction(vec![DevTxOp::TransferInPlace {
        send: vec![0xAA],
        returns: vec![0x55],
    }])]);
    let mut buf = [0xAAu8; 1];
    dev.transfer_in_place(&mut buf).unwrap();
    assert_eq!(buf, [0x55]);
    dev.done();
}

#[test]
fn spi_device_explicit_transaction_with_delay_op() {
    let mut dev = MockSpiDevice::new([DeviceOp::Transaction(vec![
        DevTxOp::Write(vec![0x01]),
        DevTxOp::DelayNs(100),
        DevTxOp::Read(vec![0x02]),
    ])]);
    let mut r = [0u8; 1];
    dev.transaction(&mut [SpiOp::Write(&[0x01]), SpiOp::DelayNs(100), SpiOp::Read(&mut r)])
        .unwrap();
    assert_eq!(r, [0x02]);
    dev.done();
}

// ---- I2c via &mut blanket ----

#[test]
fn i2c_works_through_blanket_mut_ref() {
    let mut underlying = MockI2c::new([I2cExpected::write(0x10, [0x55])]);
    let r: &mut dyn I2c<embedded_hal::i2c::SevenBitAddress, Error = embedded_hal::i2c::ErrorKind> =
        &mut underlying;
    r.write(0x10, &[0x55]).unwrap();
    underlying.done();
}
