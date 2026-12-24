// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! `kf://localhost/page/<token>/<page>?s=200` draws a page of a print preview. Nothing
//! else is reachable.

use crate::state::AppState;
use kerfline_core::pdf::page_png;
use std::borrow::Cow;
use tauri::http::{Response, StatusCode, header};

pub fn serve(s: &AppState, path: &str, query: &str) -> Response<Cow<'static, [u8]>> {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    let page = match parts[..] {
        ["page", token, page] => page.parse().ok().and_then(|page: usize| {
            let scale = query.strip_prefix("s=").and_then(|s| s.parse::<f32>().ok()).unwrap_or(150.0);
            page_png(s.shown(token)?, page, (scale / 100.0).clamp(0.2, 4.0))
                .map_err(|e| tracing::warn!("page: {e}"))
                .ok()
        }),
        _ => None,
    };
    let (status, mime, keep, body) = match page {
        Some(b) => (StatusCode::OK, "image/png", "private, max-age=86400, immutable", b),
        None => (StatusCode::NOT_FOUND, "text/plain", "no-store", b"Not found".to_vec()),
    };
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CACHE_CONTROL, keep)
        .body(Cow::Owned(body))
        .unwrap_or_default()
}
