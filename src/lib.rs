//! Barcodes drawn, labels printed, and what barcodes hold read.
#![cfg_attr(
    all(feature = "label", feature = "scan"),
    doc = include_str!("../README.md")
)]

mod code;
mod draw;
mod error;
mod glyphs;
mod gs1;
#[cfg(feature = "label")]
mod label;
mod linear;
#[cfg(feature = "scan")]
mod lines;
#[cfg(any(feature = "label", feature = "scan"))]
mod picture;
#[cfg(feature = "label")]
mod print;
mod qr;
#[cfg(feature = "scan")]
mod scan;

pub use code::{Code, Kind, Look};
pub use error::{Error, Wrong};
pub use gs1::{Gs1, Part, check_digit, product, title};
#[cfg(feature = "label")]
pub use label::{Align, Area, Fonts, Label, Text};
#[cfg(feature = "scan")]
pub use scan::{Found, scan};
