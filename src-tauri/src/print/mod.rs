// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Windows printers are reached directly, so that labels keep their true size. Elsewhere the pages
//! open as a PDF in the system's own viewer, which prints them.

#[cfg(windows)]
mod gdi;
#[cfg(windows)]
pub use gdi::{print, printers};

/// The only printer automated tests may use.
pub const PDF_PRINTER: &str = "Microsoft Print to PDF";

#[derive(Clone, Debug, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Printer {
    pub name: String,
    pub default: bool,
}

#[cfg(not(windows))]
pub fn printers() -> crate::error::Res<Vec<Printer>> {
    Ok(vec![])
}

#[cfg(not(windows))]
pub fn print(_: &str, _: &str, _: Vec<u8>, _: u32, _: Option<&std::path::Path>) -> crate::error::Res<()> {
    crate::error::fail("Kerfline does not reach printers itself on this system. Open the pages as a PDF and print them from there.")
}
