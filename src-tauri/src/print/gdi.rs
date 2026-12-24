// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Printing through any Windows printer. Pages are drawn at the printer's own resolution
//! and placed in true size, because labels and scales have to match.

use super::Printer;
use crate::error::{AppError, Res};
use kerfline_core::pdf::{page_pixels, page_sizes};
use std::path::Path;
use windows::Win32::Foundation::{ERROR_CANCELLED, GetLastError};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Printing::*;
use windows::Win32::Storage::Xps::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

fn gone(name: &str) -> AppError {
    AppError::new(format!(
        "Windows cannot reach the printer “{name}”. Check that it is switched on and connected, or choose another one."
    ))
}
fn failed(what: impl std::fmt::Debug) -> AppError {
    tracing::warn!("print: {what:?}");
    AppError::new("The printer did not accept the job. Check the printer and its queue in Windows Settings, then print again.")
}

pub fn printers() -> Res<Vec<Printer>> {
    // SAFETY: the buffer is sized by the first call and outlives every string read from it.
    unsafe {
        let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
        let (mut need, mut n) = (0, 0);
        let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut need, &mut n);
        if need == 0 {
            return Ok(vec![]);
        }
        let mut b = vec![0u64; (need as usize).div_ceil(8)];
        let bytes = std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<u8>(), b.len() * 8);
        EnumPrintersW(flags, PCWSTR::null(), 4, Some(bytes), &mut need, &mut n).map_err(|e| {
            tracing::warn!("printers: {e}");
            AppError::new("Windows could not list your printers. Check that the Print Spooler service is running, then try again.")
        })?;
        let (mut len, mut d) = (260, [0u16; 260]);
        let default = if GetDefaultPrinterW(Some(PWSTR(d.as_mut_ptr())), &mut len).as_bool() {
            String::from_utf16_lossy(&d[..d.iter().position(|c| *c == 0).unwrap_or(0)])
        } else {
            String::new()
        };
        let all = std::slice::from_raw_parts(b.as_ptr().cast::<PRINTER_INFO_4W>(), n as usize);
        let mut v: Vec<Printer> = all
            .iter()
            .filter(|p| !p.pPrinterName.is_null())
            .filter_map(|p| p.pPrinterName.to_string().ok())
            .map(|name| Printer { default: name == default, name })
            .collect();
        v.sort_by_key(|p| (!p.default, p.name.to_lowercase()));
        Ok(v)
    }
}

struct Handle(PRINTER_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: opened once, closed once.
        let _ = unsafe { ClosePrinter(self.0) };
    }
}
struct Dc(HDC);
impl Drop for Dc {
    fn drop(&mut self) {
        // SAFETY: created by us, deleted once.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// The printer's settings block with its private tail. `u64` keeps it aligned.
struct Mode(Vec<u64>);
impl Mode {
    fn new(printer: &str, copies: u32, landscape: bool, paper: Option<i16>) -> Res<Mode> {
        let name = HSTRING::from(printer);
        // SAFETY: sizes come from the driver itself; buffers are that long and live through each call.
        unsafe {
            let mut h = PRINTER_HANDLE::default();
            OpenPrinterW(&name, &mut h, None).map_err(|_| gone(printer))?;
            let h = Handle(h);
            let n = DocumentPropertiesW(None, h.0, &name, None, None, 0);
            if n < size_of::<DEVMODEW>() as i32 {
                return Err(gone(printer));
            }
            let mut m = vec![0u64; (n as usize).div_ceil(8) + 8];
            if DocumentPropertiesW(None, h.0, &name, Some(m.as_mut_ptr().cast()), None, DM_OUT_BUFFER.0) < 0 {
                return Err(gone(printer));
            }
            let d = &mut *m.as_mut_ptr().cast::<DEVMODEW>();
            let p = &mut d.Anonymous1.Anonymous1;
            p.dmOrientation = if landscape { DMORIENT_LANDSCAPE } else { DMORIENT_PORTRAIT } as i16;
            p.dmCopies = copies.clamp(1, 99) as i16;
            d.dmFields |= DM_ORIENTATION | DM_COPIES;
            if let Some(id) = paper {
                p.dmPaperSize = id;
                d.dmFields |= DM_PAPERSIZE;
                d.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH | DM_FORMNAME);
            }
            let mut out = Mode(vec![0; m.len()]);
            let both = (DM_IN_BUFFER | DM_OUT_BUFFER).0;
            if DocumentPropertiesW(None, h.0, &name, Some(out.0.as_mut_ptr().cast()), Some(m.as_ptr().cast()), both) < 0 {
                return Err(failed("settings refused"));
            }
            Ok(out)
        }
    }
    fn ptr(&self) -> *const DEVMODEW {
        self.0.as_ptr().cast()
    }
}

struct Doc(Dc, bool);
impl Drop for Doc {
    fn drop(&mut self) {
        if !self.1 {
            // SAFETY: cancels the started document and removes it from the queue.
            unsafe { AbortDoc(self.0.0) };
        }
    }
}

/// `output` names the file for printers that print to one; tests use it.
pub fn print(printer: &str, title: &str, pdf: Vec<u8>, copies: u32, output: Option<&Path>) -> Res<()> {
    let sizes = page_sizes(pdf.clone())?;
    let paper = |(w, h): (f32, f32)| {
        let (a, b) = (w.min(h), w.max(h));
        if (a - 595.3).abs() < 3.0 && (b - 841.9).abs() < 3.0 {
            Some(DMPAPER_A4 as i16)
        } else if (a - 612.0).abs() < 3.0 && (b - 792.0).abs() < 3.0 {
            Some(DMPAPER_LETTER as i16)
        } else {
            // Label rolls: whatever is loaded.
            None
        }
    };
    let first = sizes.first().copied().ok_or("There is nothing to print.")?;
    let wide = |s: (f32, f32)| s.0 > s.1 && paper(s).is_some();
    let mode = Mode::new(printer, copies, wide(first), paper(first))?;
    let (name, doc) = (HSTRING::from(printer), HSTRING::from(title));
    let out = output.map(|p| HSTRING::from(p.as_os_str()));
    // SAFETY: strings, settings and pixel buffers outlive the calls that read them.
    unsafe {
        let dc = Dc(CreateDCW(PCWSTR::null(), &name, PCWSTR::null(), Some(mode.ptr())));
        if dc.0.is_invalid() {
            return Err(gone(printer));
        }
        let info = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(doc.as_ptr()),
            lpszOutput: out.as_ref().map_or(PCWSTR::null(), |o| PCWSTR(o.as_ptr())),
            ..Default::default()
        };
        if StartDocW(dc.0, &info) <= 0 {
            let e = GetLastError();
            return Err(if e == ERROR_CANCELLED {
                AppError::coded("stopped", "Printing was cancelled.")
            } else {
                failed(e)
            });
        }
        let mut doc = Doc(dc, false);
        let mut lying = wide(first);
        for (i, s) in sizes.iter().enumerate() {
            if wide(*s) != lying {
                lying = wide(*s);
                let m = Mode::new(printer, copies, lying, paper(*s))?;
                if ResetDCW(doc.0.0, m.ptr()).is_invalid() {
                    return Err(failed("ResetDC"));
                }
            }
            let dc = doc.0.0;
            let ask = |i| GetDeviceCaps(Some(dc), i);
            let (dx, dy) = (ask(LOGPIXELSX).max(72) as f32, ask(LOGPIXELSY).max(72) as f32);
            // Small labels get every dot the printer has; large pages 300 to the inch.
            let dpi = if s.0.max(s.1) < 320.0 { dx.min(600.0) } else { dx.min(300.0) };
            let mut pic = page_pixels(pdf.clone(), i, dpi / 72.0)?;
            // Windows wants blue first.
            for p in pic.rgba.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            if StartPage(dc) <= 0 {
                return Err(failed(GetLastError()));
            }
            let head = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pic.w as i32,
                    // Negative: rows run from the top.
                    biHeight: -(pic.h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            SetStretchBltMode(dc, HALFTONE);
            let drawn = StretchDIBits(
                dc,
                -ask(PHYSICALOFFSETX),
                -ask(PHYSICALOFFSETY),
                (s.0 / 72.0 * dx).round() as i32,
                (s.1 / 72.0 * dy).round() as i32,
                0,
                0,
                pic.w as i32,
                pic.h as i32,
                Some(pic.rgba.as_ptr().cast()),
                &head,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            if drawn == 0 || EndPage(dc) <= 0 {
                return Err(failed(GetLastError()));
            }
        }
        let code = EndDoc(doc.0.0);
        doc.1 = true;
        if code <= 0 {
            return Err(failed(GetLastError()));
        }
    }
    Ok(())
}
