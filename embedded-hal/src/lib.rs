#![doc = include_str!("../README.md")]
#![warn(missing_docs)]
#![no_std]

pub mod delay;
pub mod digital;
pub mod i2c;
pub mod pwm;
pub mod spi;

mod private {
    use crate::i2c::{SevenBitAddress, TenBitAddress};
    pub trait Sealed {}

    impl Sealed for SevenBitAddress {}
    impl Sealed for TenBitAddress {}
}

// (Previously this file imported `defmt_03 as defmt` to make the
// derive-macro-emitted `defmt::Format` resolve when the back-compat
// `defmt-03` feature was used. With `defmt-03` removed in patch 011,
// the dependency is named `defmt` directly and the derive resolves
// without an explicit `use`.)
