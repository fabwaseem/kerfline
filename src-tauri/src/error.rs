// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use serde::Serialize;

/// Every failure reaches the window as a plain sentence with a next step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AppError {
    pub message: String,
    /// Empty, or a word the window acts on: `stopped`.
    pub code: String,
}

pub type Res<T> = Result<T, AppError>;

impl AppError {
    pub fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), code: String::new() }
    }
    pub fn coded(code: &str, message: impl Into<String>) -> Self {
        Self { message: message.into(), code: code.into() }
    }
}

pub fn fail<T>(message: impl Into<String>) -> Res<T> {
    Err(AppError::new(message))
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for AppError {}

impl From<String> for AppError {
    fn from(message: String) -> Self {
        Self::new(message)
    }
}
impl From<&str> for AppError {
    fn from(message: &str) -> Self {
        Self::new(message)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        tracing::error!("database: {e}");
        Self::new(
            "Kerfline could not read or save its records. Check that the drive has free space and that no other program is using the data folder, then try again.",
        )
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        tracing::error!("record: {e}");
        Self::new("A saved record is damaged and could not be read. Restore a backup from Settings, Data.")
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        tracing::error!("file: {e}");
        use std::io::ErrorKind::*;
        Self::new(match e.kind() {
            NotFound => "The file is no longer there. Choose it again.",
            PermissionDenied => {
                "Access to that file was refused. Close it in other programs or choose another folder, then try again."
            }
            StorageFull => "The drive is full. Free some space, then try again.",
            _ => "The file could not be read or written. Check the drive, then try again.",
        })
    }
}
