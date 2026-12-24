// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Everything Kerfline asks of the operating system, behind one trait.

use crate::error::{AppError, Res};
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub trait Desk: Send + Sync {
    fn pick_open(&self, title: &str, kind: &str, extensions: &[&str]) -> Option<PathBuf>;
    fn pick_save(&self, name: &str) -> Option<PathBuf>;
    fn open_url(&self, url: &str) -> Res<()>;
    fn open_path(&self, path: &Path) -> Res<()>;
    fn reveal(&self, path: &Path) -> Res<()>;
    /// A file to print into. Only tests name one.
    fn print_to(&self, _printer: &str) -> Res<Option<PathBuf>> {
        Ok(None)
    }
}

pub fn stay_awake(on: bool) {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::*;
        let what = if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        // SAFETY: takes flags only.
        unsafe { SetThreadExecutionState(what) };
    }
    #[cfg(not(windows))]
    {
        static HELD: std::sync::Mutex<Option<keepawake::KeepAwake>> = std::sync::Mutex::new(None);
        let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
        *held = None;
        if on {
            match keepawake::Builder::default()
                .display(true)
                .idle(true)
                .reason("Workshop mode")
                .app_name("Kerfline")
                .app_reverse_domain("app.kerfline.desktop")
                .create()
            {
                Ok(k) => *held = Some(k),
                Err(e) => tracing::warn!("stay awake: {e}"),
            }
        }
    }
}

pub struct Native(pub AppHandle);

impl Desk for Native {
    fn pick_open(&self, title: &str, kind: &str, extensions: &[&str]) -> Option<PathBuf> {
        self.0
            .dialog()
            .file()
            .set_title(title)
            .add_filter(kind, extensions)
            .blocking_pick_file()?
            .into_path()
            .ok()
    }
    fn pick_save(&self, name: &str) -> Option<PathBuf> {
        let ext = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_owned();
        let mut d = self.0.dialog().file().set_file_name(name);
        if !ext.is_empty() {
            d = d.add_filter(ext.to_uppercase(), &[&ext]);
        }
        d.blocking_save_file()?.into_path().ok()
    }
    fn open_url(&self, url: &str) -> Res<()> {
        self.0.opener().open_url(url, None::<&str>).map_err(|e| {
            tracing::warn!("open url: {e}");
            AppError::new("No browser was found. Set a default browser in the system settings, then try again.")
        })
    }
    fn open_path(&self, path: &Path) -> Res<()> {
        self.0.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| {
            tracing::warn!("open path: {e}");
            AppError::new("No program was found for this kind of file. Save it and open it from there.")
        })
    }
    fn reveal(&self, path: &Path) -> Res<()> {
        self.0.opener().reveal_item_in_dir(path).map_err(|e| {
            tracing::warn!("reveal: {e}");
            AppError::new("The folder could not be opened. It may have been moved.")
        })
    }
}

/// Answers dialogs from `desk.json` and writes down what would have been opened, so
/// automated tests never open anything. Debug builds only.
#[cfg(debug_assertions)]
pub struct Scripted(pub PathBuf);

#[cfg(debug_assertions)]
impl Scripted {
    fn answer(&self, key: &str) -> Option<PathBuf> {
        let v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(self.0.join("desk.json")).ok()?).ok()?;
        v.get(key)?.as_str().map(PathBuf::from)
    }
    fn note(&self, what: &str, arg: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.0.join("desk.log"))
        {
            let _ = writeln!(f, "{what} {arg}");
        }
    }
}

#[cfg(debug_assertions)]
impl Desk for Scripted {
    fn pick_open(&self, _: &str, _: &str, _: &[&str]) -> Option<PathBuf> {
        self.answer("open")
    }
    fn pick_save(&self, name: &str) -> Option<PathBuf> {
        self.answer("save").map(|d| d.join(name))
    }
    fn open_url(&self, url: &str) -> Res<()> {
        self.note("url", url);
        Ok(())
    }
    fn open_path(&self, path: &Path) -> Res<()> {
        self.note("path", &path.to_string_lossy());
        Ok(())
    }
    fn reveal(&self, path: &Path) -> Res<()> {
        self.note("reveal", &path.to_string_lossy());
        Ok(())
    }
    /// Tests never reach a physical printer.
    fn print_to(&self, printer: &str) -> Res<Option<PathBuf>> {
        if printer != crate::print::PDF_PRINTER {
            return crate::error::fail("Tests print to Microsoft Print to PDF only.");
        }
        Ok(self.answer("save").map(|d| d.join("printed.pdf")))
    }
}
