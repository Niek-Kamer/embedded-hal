//! Per-variant overhead measurements for the SPI device wrappers.
//!
//! Goal: quantify the *wrapper* cost — locking, CS toggling, dispatch — not
//! the bus cost itself. So the inner `SpiBus` is a no-op (returns `Ok(())`
//! immediately for every method) and the CS pin is a no-op too. Whatever
//! shows up in the timings is overhead added by the variant.
//!
//! These benches exist primarily as a **regression gate**: don't get slower.
//! Use:
//!     cargo bench -p embedded-hal-bus --bench devices -- --save-baseline before
//!     # ... make changes ...
//!     cargo bench -p embedded-hal-bus --bench devices -- --baseline before
//!
//! Criterion will print `regressed` / `improved` / `no change` per measurement.

use core::cell::RefCell;
use std::sync::Mutex;

use core::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};
use embedded_hal::digital::{ErrorKind as DigErrKind, ErrorType as DigErrType, OutputPin};
use embedded_hal::spi::{ErrorKind, ErrorType, Operation, SpiBus, SpiDevice};
use embedded_hal_bus::spi::{
    AtomicDevice, CriticalSectionDevice, ExclusiveDevice, MutexDevice, RcDevice, RefCellDevice,
};

// ---- no-op bus ----

struct NoopBus;
impl ErrorType for NoopBus {
    type Error = ErrorKind;
}
impl SpiBus<u8> for NoopBus {
    fn read(&mut self, _: &mut [u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn write(&mut self, _: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn transfer(&mut self, _: &mut [u8], _: &[u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn transfer_in_place(&mut self, _: &mut [u8]) -> Result<(), Self::Error> {
        Ok(())
    }
    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

// ---- no-op CS pin ----

struct NoopPin;
impl DigErrType for NoopPin {
    type Error = DigErrKind;
}
impl OutputPin for NoopPin {
    fn set_low(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

// One full transaction: one byte written, one trailing flush. The slice
// passed in is `black_box`-ed so the optimizer can't constant-fold the
// whole thing into a no-op.
fn one_write_transaction<D: SpiDevice<u8>>(dev: &mut D) {
    let payload = [0xAAu8];
    dev.transaction(&mut [Operation::Write(black_box(&payload))]).unwrap();
}

fn bench_exclusive(c: &mut Criterion) {
    let mut dev = ExclusiveDevice::new_no_delay(NoopBus, NoopPin).unwrap();
    c.bench_function("exclusive/transaction", |b| {
        b.iter(|| one_write_transaction(&mut dev));
    });
}

fn bench_refcell(c: &mut Criterion) {
    let bus = RefCell::new(NoopBus);
    let mut dev = RefCellDevice::new_no_delay(&bus, NoopPin).unwrap();
    c.bench_function("refcell/transaction", |b| {
        b.iter(|| one_write_transaction(&mut dev));
    });
}

fn bench_critical_section(c: &mut Criterion) {
    let bus = critical_section::Mutex::new(RefCell::new(NoopBus));
    let mut dev = CriticalSectionDevice::new_no_delay(&bus, NoopPin).unwrap();
    c.bench_function("critical_section/transaction", |b| {
        b.iter(|| one_write_transaction(&mut dev));
    });
}

fn bench_mutex(c: &mut Criterion) {
    let bus = Mutex::new(NoopBus);
    let mut dev = MutexDevice::new_no_delay(&bus, NoopPin).unwrap();
    c.bench_function("mutex/transaction", |b| {
        b.iter(|| one_write_transaction(&mut dev));
    });
}

fn bench_atomic(c: &mut Criterion) {
    let bus = embedded_hal_bus::util::AtomicCell::new(NoopBus);
    let mut dev = AtomicDevice::new_no_delay(&bus, NoopPin).unwrap();
    c.bench_function("atomic/transaction", |b| {
        b.iter(|| one_write_transaction(&mut dev));
    });
}

fn bench_rc(c: &mut Criterion) {
    use std::rc::Rc;
    let bus = Rc::new(RefCell::new(NoopBus));
    let mut dev = RcDevice::new_no_delay(bus, NoopPin).unwrap();
    c.bench_function("rc/transaction", |b| {
        b.iter(|| one_write_transaction(&mut dev));
    });
}

// ---- 1000-call batches ----
//
// Per-call cost is the meaningful number, but when the variant wraps the
// transaction in something cheap (Exclusive, RefCell) the per-call cost
// can be sub-nanosecond and dominated by criterion's measurement floor.
// Batching 1000 calls amortizes that and gives a stable per-call number.

fn batch_1000<D: SpiDevice<u8>>(dev: &mut D) {
    for _ in 0..1000 {
        one_write_transaction(dev);
    }
}

fn bench_batch(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_1000");
    group.throughput(criterion::Throughput::Elements(1000));

    {
        let mut dev = ExclusiveDevice::new_no_delay(NoopBus, NoopPin).unwrap();
        group.bench_function("exclusive", |b| b.iter(|| batch_1000(&mut dev)));
    }
    {
        let bus = RefCell::new(NoopBus);
        let mut dev = RefCellDevice::new_no_delay(&bus, NoopPin).unwrap();
        group.bench_function("refcell", |b| b.iter(|| batch_1000(&mut dev)));
    }
    {
        let bus = critical_section::Mutex::new(RefCell::new(NoopBus));
        let mut dev = CriticalSectionDevice::new_no_delay(&bus, NoopPin).unwrap();
        group.bench_function("critical_section", |b| b.iter(|| batch_1000(&mut dev)));
    }
    {
        let bus = Mutex::new(NoopBus);
        let mut dev = MutexDevice::new_no_delay(&bus, NoopPin).unwrap();
        group.bench_function("mutex", |b| b.iter(|| batch_1000(&mut dev)));
    }
    {
        let bus = embedded_hal_bus::util::AtomicCell::new(NoopBus);
        let mut dev = AtomicDevice::new_no_delay(&bus, NoopPin).unwrap();
        group.bench_function("atomic", |b| b.iter(|| batch_1000(&mut dev)));
    }

    group.finish();
}

criterion_group!(
    benches,
    bench_exclusive,
    bench_refcell,
    bench_critical_section,
    bench_mutex,
    bench_atomic,
    bench_rc,
    bench_batch
);
criterion_main!(benches);
