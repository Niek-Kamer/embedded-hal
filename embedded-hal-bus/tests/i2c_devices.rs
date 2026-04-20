//! Per-variant tests for I2C device wrappers in `embedded_hal_bus::i2c`.
//!
//! Same shape as the SPI tests but I2C devices have no CS pin. Two devices
//! on the shared bus, each addressing a different slave; the script
//! captures both transactions in order.

#![cfg(feature = "std")]

use core::cell::RefCell;
use std::sync::Mutex;

use embedded_hal::i2c::I2c;
use embedded_hal_bus::i2c::{
    AtomicDevice, CriticalSectionDevice, MutexDevice, RcDevice, RefCellDevice,
};
use test_support::i2c::{I2cOp, MockI2c};

#[test]
fn refcell_device_two_devices() {
    let bus = RefCell::new(MockI2c::new([
        I2cOp::write(0x20, [0x01]),
        I2cOp::write(0x42, [0x02]),
    ]));
    {
        let mut dev_a = RefCellDevice::new(&bus);
        let mut dev_b = RefCellDevice::new(&bus);
        dev_a.write(0x20, &[0x01]).unwrap();
        dev_b.write(0x42, &[0x02]).unwrap();
    }
    bus.into_inner().done();
}

#[test]
fn critical_section_device_two_devices() {
    let bus = critical_section::Mutex::new(RefCell::new(MockI2c::new([
        I2cOp::read(0x10, [0xAA]),
        I2cOp::write_read(0x11, [0x01], [0xBB, 0xCC]),
    ])));
    {
        let mut dev_a = CriticalSectionDevice::new(&bus);
        let mut dev_b = CriticalSectionDevice::new(&bus);
        let mut r = [0u8; 1];
        dev_a.read(0x10, &mut r).unwrap();
        assert_eq!(r, [0xAA]);
        let mut r2 = [0u8; 2];
        dev_b.write_read(0x11, &[0x01], &mut r2).unwrap();
        assert_eq!(r2, [0xBB, 0xCC]);
    }
    critical_section::with(|cs| {
        let taken = std::mem::replace(&mut *bus.borrow(cs).borrow_mut(), MockI2c::new([]));
        taken.done();
    });
}

#[test]
fn mutex_device_two_devices() {
    let bus = Mutex::new(MockI2c::new([
        I2cOp::write(0x30, [0xDE, 0xAD]),
        I2cOp::write(0x31, [0xBE, 0xEF]),
    ]));
    {
        let mut dev_a = MutexDevice::new(&bus);
        let mut dev_b = MutexDevice::new(&bus);
        dev_a.write(0x30, &[0xDE, 0xAD]).unwrap();
        dev_b.write(0x31, &[0xBE, 0xEF]).unwrap();
    }
    bus.into_inner().unwrap().done();
}

#[test]
fn atomic_device_two_devices() {
    let bus = embedded_hal_bus::util::AtomicCell::new(MockI2c::new([
        I2cOp::write(0x01, [0xCA]),
        I2cOp::write(0x02, [0xFE]),
    ]));
    let mut dev_a = AtomicDevice::new(&bus);
    let mut dev_b = AtomicDevice::new(&bus);
    dev_a.write(0x01, &[0xCA]).unwrap();
    dev_b.write(0x02, &[0xFE]).unwrap();
}

#[test]
fn rc_device_two_devices() {
    use std::rc::Rc;
    let bus = Rc::new(RefCell::new(MockI2c::new([
        I2cOp::write(0x40, [0x10]),
        I2cOp::write(0x41, [0x20]),
    ])));
    {
        let mut dev_a = RcDevice::new(bus.clone());
        let mut dev_b = RcDevice::new(bus.clone());
        dev_a.write(0x40, &[0x10]).unwrap();
        dev_b.write(0x41, &[0x20]).unwrap();
    }
    Rc::try_unwrap(bus).expect("bus still shared").into_inner().done();
}

#[test]
fn read_write_write_read_all_route_through_bus() {
    let bus = RefCell::new(MockI2c::new([
        I2cOp::read(0x20, [0xAA]),
        I2cOp::write(0x20, [0xBB]),
        I2cOp::write_read(0x20, [0x01], [0xCC]),
    ]));
    {
        let mut dev = RefCellDevice::new(&bus);
        let mut r = [0u8; 1];
        dev.read(0x20, &mut r).unwrap();
        assert_eq!(r, [0xAA]);
        dev.write(0x20, &[0xBB]).unwrap();
        let mut r2 = [0u8; 1];
        dev.write_read(0x20, &[0x01], &mut r2).unwrap();
        assert_eq!(r2, [0xCC]);
    }
    bus.into_inner().done();
}
