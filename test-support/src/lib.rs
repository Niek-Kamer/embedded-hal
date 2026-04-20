//! Internal test fixtures for the embedded-hal workspace.
//!
//! Provides record-and-replay mock implementations of every trait in the
//! workspace, plus compile-time assertions that blanket impls remain intact.
//!
//! This crate is `publish = false` and exists only to back the per-crate
//! `tests/` suites. It is std-only by design — the test binaries always have
//! std available, even when the crate under test is `no_std`.

pub mod can;
pub mod delay;
pub mod delay_async;
pub mod digital;
pub mod digital_async;
pub mod harness;
pub mod i2c;
pub mod i2c_async;
pub mod io;
pub mod io_async;
pub mod pwm;
pub mod serial;
pub mod spi;
pub mod spi_async;
