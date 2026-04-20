#![doc = include_str!("../README.md")]
#![warn(missing_docs)]
#![cfg_attr(not(feature = "std"), no_std)]
#![cfg_attr(docsrs, feature(doc_cfg))]

// (Previously this file imported `defmt_03 as defmt` to make the
// derive-macro-emitted `defmt::Format` resolve when the back-compat
// `defmt-03` feature was used. With `defmt-03` removed in patch 011,
// the dependency is named `defmt` directly and the derive resolves
// without an explicit `use`.)

pub mod i2c;
pub mod spi;
pub mod util;
