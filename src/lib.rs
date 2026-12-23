//! Barcodes drawn, labels printed, and what barcodes hold read.
#![cfg_attr(
    all(feature = "label", feature = "scan"),
    doc = include_str!("../README.md")
)]

mod aztec;
#[cfg(feature = "scan")]
mod aztec_read;
#[cfg(feature = "scan")]
mod bars;
mod code;
mod content;
mod correct;
mod databar;
#[cfg(feature = "scan")]
mod databar_read;
mod draw;
mod epc;
mod error;
mod glyphs;
mod gs1;
#[cfg(feature = "label")]
mod label;
mod linear;
#[cfg(feature = "scan")]
mod lines;
mod look;
mod pdf417;
mod pdf417_bars;
mod picture;
mod post;
#[cfg(feature = "label")]
mod print;
mod qr;
mod qr_small;
#[cfg(feature = "scan")]
mod scan;
mod shapes;
#[cfg(feature = "scan")]
mod squares;
#[cfg(feature = "label")]
mod words;

pub use code::{Code, Kind, Level, Make};
pub use content::{Bill, Contact, Content, Event, Fields, Lock, Party, Payment, Place, When, Wifi};
pub use epc::Epc;
pub use error::{Error, Wrong};
pub use gs1::{Gs1, Part, book, check_digit, in_store, product, title};
#[cfg(feature = "label")]
pub use label::{Area, Label};
pub use look::{Look, Middle};
#[cfg(feature = "label")]
pub use print::{After, Paper, Print, Receipt, State};
#[cfg(feature = "scan")]
pub use scan::{Found, Joined, Search, Spot, join, missing, scan, scan_dots};
#[cfg(feature = "label")]
pub use words::{Align, Fonts, Text, Written};
