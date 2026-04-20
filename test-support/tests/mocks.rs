//! Self-tests for the test-support mocks.
//!
//! Each mock is exercised via its own trait surface to confirm the
//! record-and-replay logic and panic-on-mismatch behaviour are correct
//! BEFORE downstream crates start depending on them.

use pollster::block_on;
use test_support::{
    can::{CanOp, MockCan, MockFrame},
    delay::MockDelay,
    delay_async::MockDelayAsync,
    digital::{InputOp, MockInputPin, MockOutputPin, OutputOp},
    digital_async::{MockInputPinAsync, MockOutputPinAsync, MockWait, WaitOp},
    i2c::{I2cOp, MockI2c},
    i2c_async::MockI2cAsync,
    io::{MockBuffer, MockChunks},
    io_async::{MockBufferAsync, MockChunksAsync},
    pwm::MockPwm,
    serial::{FullDuplexOp, MockFullDuplex, MockSerialReader, MockSerialWriter, ReadOp, WriteOp},
    spi::{BusOp, DevTxOp, DeviceOp, MockSpiBus, MockSpiDevice},
    spi_async::{MockSpiBusAsync, MockSpiDeviceAsync},
};

// ---- digital (sync) ----

#[test]
fn output_pin_records_sequence() {
    // toggle uses default impl: is_set_low → set_state → set_high/set_low.
    use embedded_hal::digital::{OutputPin, StatefulOutputPin};
    let mut pin = MockOutputPin::new([
        OutputOp::SetHigh,
        OutputOp::SetLow,
        OutputOp::IsSetHigh(true),
        OutputOp::IsSetLow(true), // toggle: was_low=true
        OutputOp::SetHigh,        // toggle: set_state(High) → set_high
    ]);
    pin.set_high().unwrap();
    pin.set_low().unwrap();
    assert!(pin.is_set_high().unwrap());
    pin.toggle().unwrap();
    pin.done();
}

#[test]
#[should_panic(expected = "script exhausted")]
fn output_pin_panics_on_extra_call() {
    use embedded_hal::digital::OutputPin;
    let mut pin = MockOutputPin::new([OutputOp::SetHigh]);
    pin.set_high().unwrap();
    pin.set_high().unwrap(); // boom
}

#[test]
fn input_pin_returns_scripted_value() {
    use embedded_hal::digital::InputPin;
    let mut pin = MockInputPin::new([InputOp::IsHigh(true), InputOp::IsLow(false)]);
    assert!(pin.is_high().unwrap());
    assert!(!pin.is_low().unwrap());
    pin.done();
}

// ---- delay ----

#[test]
fn delay_records_each_call() {
    use embedded_hal::delay::DelayNs;
    let mut d = MockDelay::new();
    d.delay_ns(100);
    d.delay_us(2); // 2_000 ns via default impl
    d.delay_ms(1); // 1_000_000 ns
    assert_eq!(d.log(), &[100, 2_000, 1_000_000]);
}

// ---- pwm ----

#[test]
fn pwm_records_duty_and_enforces_max() {
    use embedded_hal::pwm::SetDutyCycle;
    let mut p = MockPwm::new(1000);
    p.set_duty_cycle(250).unwrap();
    p.set_duty_cycle_fully_on().unwrap();
    p.set_duty_cycle_fully_off().unwrap();
    assert_eq!(p.log(), &[250, 1000, 0]);
}

#[test]
#[should_panic(expected = "duty 2000 > max 1000")]
fn pwm_panics_on_overrange() {
    use embedded_hal::pwm::SetDutyCycle;
    let mut p = MockPwm::new(1000);
    p.set_duty_cycle(2000).unwrap();
}

// ---- i2c (sync) ----

#[test]
fn i2c_default_methods_route_through_transaction() {
    use embedded_hal::i2c::I2c;
    let mut bus = MockI2c::new([
        I2cOp::write(0x42, [0x10]),
        I2cOp::read(0x42, [0xAA, 0xBB]),
        I2cOp::write_read(0x42, [0x01], [0xCC]),
    ]);
    bus.write(0x42, &[0x10]).unwrap();
    let mut received = [0u8; 2];
    bus.read(0x42, &mut received).unwrap();
    assert_eq!(received, [0xAA, 0xBB]);
    let mut one = [0u8; 1];
    bus.write_read(0x42, &[0x01], &mut one).unwrap();
    assert_eq!(one, [0xCC]);
    bus.done();
}

// ---- spi (sync) ----

#[test]
fn spi_bus_round_trips() {
    use embedded_hal::spi::SpiBus;
    let mut bus = MockSpiBus::new([
        BusOp::Write(vec![0x01, 0x02]),
        BusOp::Read(vec![0xAA]),
        BusOp::Transfer { write: vec![0x10], returns: vec![0x20] },
        BusOp::Flush,
    ]);
    bus.write(&[0x01, 0x02]).unwrap();
    let mut r = [0u8; 1];
    bus.read(&mut r).unwrap();
    assert_eq!(r, [0xAA]);
    let mut t = [0u8; 1];
    bus.transfer(&mut t, &[0x10]).unwrap();
    assert_eq!(t, [0x20]);
    bus.flush().unwrap();
    bus.done();
}

#[test]
fn spi_device_runs_transaction() {
    use embedded_hal::spi::{Operation, SpiDevice};
    let mut dev = MockSpiDevice::new([DeviceOp::Transaction(vec![
        DevTxOp::Write(vec![0xAB]),
        DevTxOp::Read(vec![0xCD]),
        DevTxOp::DelayNs(50),
    ])]);
    let mut r = [0u8; 1];
    dev.transaction(&mut [
        Operation::Write(&[0xAB]),
        Operation::Read(&mut r),
        Operation::DelayNs(50),
    ])
    .unwrap();
    assert_eq!(r, [0xCD]);
    dev.done();
}

// ---- embedded-io ----

#[test]
fn buffer_round_trips_bytes() {
    use embedded_io::{Read, Seek, SeekFrom, Write};
    let mut b = MockBuffer::new();
    b.write(b"abcdef").unwrap();
    b.seek(SeekFrom::Start(0)).unwrap();
    let mut out = [0u8; 6];
    let n = b.read(&mut out).unwrap();
    assert_eq!(n, 6);
    assert_eq!(&out, b"abcdef");
}

#[test]
fn chunks_advance_through_consume() {
    use embedded_io::BufRead;
    let mut c = MockChunks::new(vec![b"foo".to_vec(), b"bar".to_vec()]);
    assert_eq!(c.fill_buf().unwrap(), b"foo");
    c.consume(3);
    assert_eq!(c.fill_buf().unwrap(), b"bar");
}

// ---- digital (async) ----

#[test]
fn output_pin_async_records() {
    use embedded_hal_async::digital::OutputPin;
    let mut pin = MockOutputPinAsync::new([OutputOp::SetHigh, OutputOp::SetLow]);
    block_on(pin.set_high()).unwrap();
    block_on(pin.set_low()).unwrap();
    pin.done();
}

#[test]
fn input_pin_async_records() {
    use embedded_hal_async::digital::InputPin;
    let mut pin = MockInputPinAsync::new([InputOp::IsHigh(false)]);
    assert!(!block_on(pin.is_high()).unwrap());
    pin.done();
}

#[test]
fn wait_records_edges() {
    use embedded_hal_async::digital::Wait;
    let mut w = MockWait::new([WaitOp::RisingEdge, WaitOp::AnyEdge]);
    block_on(w.wait_for_rising_edge()).unwrap();
    block_on(w.wait_for_any_edge()).unwrap();
    w.done();
}

// ---- delay (async) ----

#[test]
fn delay_async_records() {
    use embedded_hal_async::delay::DelayNs;
    let mut d = MockDelayAsync::new();
    block_on(d.delay_ns(42));
    block_on(d.delay_ms(1));
    assert_eq!(d.log(), &[42, 1_000_000]);
}

// ---- i2c / spi async ----

#[test]
fn i2c_async_round_trip() {
    use embedded_hal_async::i2c::I2c;
    let mut bus = MockI2cAsync::new([I2cOp::write(0x10, [0xAB, 0xCD])]);
    block_on(bus.write(0x10, &[0xAB, 0xCD])).unwrap();
    bus.done();
}

#[test]
fn spi_bus_async_round_trip() {
    use embedded_hal_async::spi::SpiBus;
    let mut bus = MockSpiBusAsync::new([BusOp::Read(vec![0x55])]);
    let mut r = [0u8; 1];
    block_on(bus.read(&mut r)).unwrap();
    assert_eq!(r, [0x55]);
    bus.done();
}

#[test]
fn spi_device_async_transaction() {
    use embedded_hal_async::spi::SpiDevice;
    use embedded_hal::spi::Operation;
    let mut dev = MockSpiDeviceAsync::new([DeviceOp::Transaction(vec![DevTxOp::Read(vec![0x99])])]);
    let mut r = [0u8; 1];
    block_on(dev.transaction(&mut [Operation::Read(&mut r)])).unwrap();
    assert_eq!(r, [0x99]);
    dev.done();
}

// ---- embedded-io-async ----

#[test]
fn buffer_async_round_trips() {
    use embedded_io_async::{Read, Seek, SeekFrom, Write};
    let mut b = MockBufferAsync::new();
    block_on(b.write(b"xyz")).unwrap();
    block_on(b.seek(SeekFrom::Start(0))).unwrap();
    let mut out = [0u8; 3];
    block_on(b.read(&mut out)).unwrap();
    assert_eq!(&out, b"xyz");
}

#[test]
fn chunks_async_consume() {
    use embedded_io_async::BufRead;
    let mut c = MockChunksAsync::new(vec![b"hi".to_vec()]);
    assert_eq!(block_on(c.fill_buf()).unwrap(), b"hi");
    c.consume(2);
    assert_eq!(block_on(c.fill_buf()).unwrap(), b"");
}

// ---- nb serial / fullduplex ----

#[test]
fn serial_reader_yields_wouldblock_then_byte() {
    use embedded_hal_nb::serial::Read;
    let mut r = MockSerialReader::new([
        ReadOp::Byte { value: 0x55, would_block: 2 },
        ReadOp::Byte { value: 0x66, would_block: 0 },
    ]);
    // Two WouldBlocks, then the byte.
    assert!(matches!(r.read(), Err(nb::Error::WouldBlock)));
    assert!(matches!(r.read(), Err(nb::Error::WouldBlock)));
    assert_eq!(r.read().unwrap(), 0x55);
    assert_eq!(r.read().unwrap(), 0x66);
    r.done();
}

#[test]
fn serial_writer_accepts_byte_after_wouldblock() {
    use embedded_hal_nb::serial::Write;
    let mut w = MockSerialWriter::new([
        WriteOp::Byte { value: 0xAA, would_block: 1 },
        WriteOp::Flush { would_block: 0 },
    ]);
    assert!(matches!(w.write(0xAA), Err(nb::Error::WouldBlock)));
    w.write(0xAA).unwrap();
    w.flush().unwrap();
    w.done();
}

#[test]
fn full_duplex_round_trips() {
    use embedded_hal_nb::spi::FullDuplex;
    let mut s = MockFullDuplex::new([
        FullDuplexOp::Write { value: 0x10, would_block: 0 },
        FullDuplexOp::Read { value: 0x20, would_block: 1 },
    ]);
    s.write(0x10).unwrap();
    assert!(matches!(s.read(), Err(nb::Error::WouldBlock)));
    assert_eq!(s.read().unwrap(), 0x20);
    s.done();
}

// ---- can ----

#[test]
fn can_frame_constructors_validate_dlc() {
    use embedded_can::{Frame, StandardId};
    let id = StandardId::new(0x123).unwrap();
    let f = MockFrame::new(id, &[1, 2, 3]).unwrap();
    assert_eq!(f.dlc(), 3);
    assert!(!f.is_remote_frame());

    let r = MockFrame::new_remote(id, 4).unwrap();
    assert!(r.is_remote_frame());
    assert_eq!(r.dlc(), 4);

    assert!(MockFrame::new(id, &[0; 9]).is_none()); // > MAX_DLC
    assert!(MockFrame::new_remote(id, 9).is_none());
}

#[test]
fn can_blocking_round_trip() {
    use embedded_can::{blocking::Can, Frame, StandardId};
    let id = StandardId::new(0x1).unwrap();
    let outgoing = MockFrame::new(id, &[0xAA]).unwrap();
    let incoming = MockFrame::new(id, &[0xBB]).unwrap();
    let mut bus = MockCan::new([
        CanOp::Transmit(outgoing.clone()),
        CanOp::Receive(incoming.clone()),
    ]);
    bus.transmit(&outgoing).unwrap();
    assert_eq!(bus.receive().unwrap(), incoming);
    bus.done();
}

#[test]
fn can_nb_round_trip() {
    use embedded_can::{nb::Can, Frame, StandardId};
    let id = StandardId::new(0x2).unwrap();
    let outgoing = MockFrame::new(id, &[0xCC]).unwrap();
    let incoming = MockFrame::new(id, &[0xDD]).unwrap();
    let mut bus = MockCan::new([
        CanOp::Transmit(outgoing.clone()),
        CanOp::Receive(incoming.clone()),
    ]);
    assert!(bus.transmit(&outgoing).unwrap().is_none());
    assert_eq!(bus.receive().unwrap(), incoming);
    bus.done();
}

// ---- harness blanket assertions (compile-only) ----

#[test]
fn all_blanket_assertions_compile() {
    use embedded_hal::i2c::SevenBitAddress;
    use test_support::harness;

    // sync
    harness::assert_input_pin_blanket::<MockInputPin>();
    harness::assert_output_pin_blanket::<MockOutputPin>();
    harness::assert_stateful_output_pin_blanket::<MockOutputPin>();
    harness::assert_delay_ns_blanket::<MockDelay>();
    harness::assert_i2c_blanket::<MockI2c, SevenBitAddress>();
    harness::assert_spi_bus_blanket::<MockSpiBus, u8>();
    harness::assert_spi_device_blanket::<MockSpiDevice, u8>();
    harness::assert_set_duty_cycle_blanket::<MockPwm>();

    // async
    harness::assert_input_pin_async_blanket::<MockInputPinAsync>();
    harness::assert_output_pin_async_blanket::<MockOutputPinAsync>();
    harness::assert_stateful_output_pin_async_blanket::<MockOutputPinAsync>();
    harness::assert_wait_blanket::<MockWait>();
    harness::assert_delay_ns_async_blanket::<MockDelayAsync>();
    harness::assert_i2c_async_blanket::<MockI2cAsync, SevenBitAddress>();
    harness::assert_spi_bus_async_blanket::<MockSpiBusAsync, u8>();
    harness::assert_spi_device_async_blanket::<MockSpiDeviceAsync, u8>();

    // nb
    harness::assert_serial_read_blanket::<MockSerialReader, u8>();
    harness::assert_serial_write_blanket::<MockSerialWriter, u8>();
    harness::assert_full_duplex_blanket::<MockFullDuplex, u8>();

    // io
    harness::assert_read_blanket::<MockBuffer>();
    harness::assert_write_blanket::<MockBuffer>();
    harness::assert_seek_blanket::<MockBuffer>();
    harness::assert_buf_read_blanket::<MockChunks>();
    harness::assert_read_async_blanket::<MockBufferAsync>();
    harness::assert_write_async_blanket::<MockBufferAsync>();
    harness::assert_seek_async_blanket::<MockBufferAsync>();
    harness::assert_buf_read_async_blanket::<MockChunksAsync>();
}
