// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Printed pages: cutting diagrams, cut list, labels, quote and shopping list.

mod pages;
mod text;

pub use pages::{Label, LabelKind, Papers, Print, Shop, label_kinds, render};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::Pixmap;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

fn draw(pdf: Vec<u8>, index: usize, scale: f32) -> Result<Pixmap, String> {
    let pdf = Pdf::new(pdf).map_err(|_| "This page could not be drawn.")?;
    let page = pdf.pages().get(index).ok_or("That page does not exist.")?;
    let (w, h) = page.render_dimensions();
    let scale = scale.clamp(0.1, 12.0).min(9000.0 / w.max(h).max(1.0));
    Ok(hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE },
    ))
}

/// One page as PNG at `scale` pixels per point.
pub fn page_png(pdf: Vec<u8>, index: usize, scale: f32) -> Result<Vec<u8>, String> {
    draw(pdf, index, scale)?.into_png().map_err(|_| "This page could not be drawn.".into())
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    /// Red, green, blue, unused; rows from the top.
    pub rgba: Vec<u8>,
}

/// One page as plain pixels, for a printer.
pub fn page_pixels(pdf: Vec<u8>, index: usize, scale: f32) -> Result<Picture, String> {
    let p = draw(pdf, index, scale)?;
    Ok(Picture { w: p.width() as usize, h: p.height() as usize, rgba: p.data_as_u8_slice().to_vec() })
}

pub fn page_sizes(pdf: Vec<u8>) -> Result<Vec<(f32, f32)>, String> {
    let pdf = Pdf::new(pdf).map_err(|_| "This page could not be drawn.")?;
    Ok(pdf.pages().iter().map(|p| p.render_dimensions()).collect())
}
