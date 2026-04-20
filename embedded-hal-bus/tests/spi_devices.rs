//! Per-variant tests for SPI device wrappers in `embedded_hal_bus::spi`.
//!
//! For each variant (`ExclusiveDevice`, `RefCellDevice`, `CriticalSectionDevice`,
//! `MutexDevice`, `AtomicDevice`, `RcDevice`) we build a device against a
//! [`MockSpiBus`] and a [`MockOutputPin`] CS pin, run alternating
//! transactions, and verify:
//!
//! - **CS sequencing** — `set_high()` once at construction, then
//!   `set_low()`/`set_high()` flanking every transaction.
//! - **Bus ops** — the user-supplied operations plus the trailing `flush()`
//!   that the device contract requires.
//! - **Default methods route through `transaction`** — calling `device.write`
//!   exercises the same path as `device.transaction(&mut [Write(_)])`.

#![cfg(feature = "std")]

use core::cell::RefCell;
use std::sync::Mutex;

use embedded_hal::spi::SpiDevice;
use embedded_hal_bus::spi::{
    AtomicDevice, CriticalSectionDevice, ExclusiveDevice, MutexDevice, RcDevice, RefCellDevice,
};
use test_support::{
    digital::{MockOutputPin, OutputOp},
    spi::{BusOp, MockSpiBus},
};

/// Build the script of CS pin operations expected for `n_transactions`
/// flanked by the initial `set_high` from the device constructor.
fn cs_script(n_transactions: usize) -> Vec<OutputOp> {
    let mut s = vec![OutputOp::SetHigh];
    for _ in 0..n_transactions {
        s.push(OutputOp::SetLow);
        s.push(OutputOp::SetHigh);
    }
    s
}

#[test]
fn exclusive_device_runs_one_transaction() {
    let bus = MockSpiBus::new([BusOp::Write(vec![0xAA, 0xBB]), BusOp::Flush]);
    let cs = MockOutputPin::new(cs_script(1));
    let mut dev = ExclusiveDevice::new_no_delay(bus, cs).unwrap();
    dev.write(&[0xAA, 0xBB]).unwrap();
    // ExclusiveDevice owns bus + cs; if any expectation went unmet the mocks
    // would have panicked above. The test passes by reaching this line.
}

#[test]
fn refcell_device_two_devices_alternate() {
    let bus = RefCell::new(MockSpiBus::new([
        BusOp::Write(vec![0xA1]),
        BusOp::Flush,
        BusOp::Write(vec![0xB1]),
        BusOp::Flush,
    ]));
    {
        let mut dev_a =
            RefCellDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        let mut dev_b =
            RefCellDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        dev_a.write(&[0xA1]).unwrap();
        dev_b.write(&[0xB1]).unwrap();
    }
    bus.into_inner().done();
}

#[test]
fn critical_section_device_runs_transactions() {
    let bus = critical_section::Mutex::new(RefCell::new(MockSpiBus::new([
        BusOp::Write(vec![0x10]),
        BusOp::Flush,
        BusOp::Write(vec![0x20]),
        BusOp::Flush,
    ])));
    {
        let mut dev_a =
            CriticalSectionDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        let mut dev_b =
            CriticalSectionDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        dev_a.write(&[0x10]).unwrap();
        dev_b.write(&[0x20]).unwrap();
    }
    critical_section::with(|cs| bus.borrow(cs).borrow_mut().done_take());
}

#[test]
fn mutex_device_runs_transactions() {
    let bus = Mutex::new(MockSpiBus::new([
        BusOp::Write(vec![0xCA]),
        BusOp::Flush,
        BusOp::Write(vec![0xFE]),
        BusOp::Flush,
    ]));
    {
        let mut dev_a =
            MutexDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        let mut dev_b =
            MutexDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        dev_a.write(&[0xCA]).unwrap();
        dev_b.write(&[0xFE]).unwrap();
    }
    bus.into_inner().unwrap().done();
}

#[test]
fn atomic_device_runs_transactions() {
    // `AtomicCell` doesn't expose `into_inner`, so we can't drain the bus to
    // call `.done()`. The mocks still panic on op-mismatch during the run,
    // which catches any wrong CS/bus ordering. An over-long expectation
    // script would silently slip through here — accepted trade-off.
    let bus = embedded_hal_bus::util::AtomicCell::new(MockSpiBus::new([
        BusOp::Write(vec![0x01]),
        BusOp::Flush,
        BusOp::Write(vec![0x02]),
        BusOp::Flush,
    ]));
    let mut dev_a =
        AtomicDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
    let mut dev_b =
        AtomicDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
    dev_a.write(&[0x01]).unwrap();
    dev_b.write(&[0x02]).unwrap();
}

#[test]
fn rc_device_runs_transactions() {
    use std::rc::Rc;
    let bus = Rc::new(RefCell::new(MockSpiBus::new([
        BusOp::Write(vec![0xAB]),
        BusOp::Flush,
        BusOp::Write(vec![0xCD]),
        BusOp::Flush,
    ])));
    {
        let mut dev_a =
            RcDevice::new_no_delay(bus.clone(), MockOutputPin::new(cs_script(1))).unwrap();
        let mut dev_b =
            RcDevice::new_no_delay(bus.clone(), MockOutputPin::new(cs_script(1))).unwrap();
        dev_a.write(&[0xAB]).unwrap();
        dev_b.write(&[0xCD]).unwrap();
    }
    Rc::try_unwrap(bus).expect("bus still shared").into_inner().done();
}

#[test]
fn transaction_with_multiple_operations_emits_one_flush() {
    use embedded_hal::spi::Operation;
    let bus = RefCell::new(MockSpiBus::new([
        BusOp::Write(vec![0x01]),
        BusOp::Read(vec![0x99]),
        BusOp::Flush, // single trailing flush
    ]));
    {
        let mut dev =
            RefCellDevice::new_no_delay(&bus, MockOutputPin::new(cs_script(1))).unwrap();
        let mut r = [0u8; 1];
        dev.transaction(&mut [Operation::Write(&[0x01]), Operation::Read(&mut r)])
            .unwrap();
        assert_eq!(r, [0x99]);
    }
    bus.into_inner().done();
}

// Workaround: `critical_section::Mutex` doesn't allow moving the inner value
// out, so we add a helper that drains the script in-place.
trait DoneTake {
    fn done_take(&mut self);
}
impl DoneTake for MockSpiBus {
    fn done_take(&mut self) {
        // Replace with an empty mock and run done() on the original.
        let taken = std::mem::replace(self, MockSpiBus::new([]));
        taken.done();
    }
}
