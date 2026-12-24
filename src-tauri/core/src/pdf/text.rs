// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Font loading, shaping and line breaking.

use krilla::text::{Font, GlyphId, KrillaGlyph};
use rustybuzz::{Face, Feature, UnicodeBuffer, ttf_parser::Tag};
use std::sync::LazyLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum F {
    Sans,
    Semi,
    Bold,
    Mono,
    MonoBold,
}

pub struct Sub {
    pub font: Font,
    face: Face<'static>,
}

struct Set([Vec<Sub>; 5]);

macro_rules! subs {
    ($($file:literal),*) => {
        [$(&include_bytes!(concat!("../../assets/fonts/", $file, ".ttf"))[..]),*]
            .into_iter()
            .filter_map(|b| Some(Sub {
                font: Font::new(b.to_vec().into(), 0)?,
                face: Face::from_slice(b, 0)?,
            }))
            .collect()
    };
}

static FONTS: LazyLock<Set> = LazyLock::new(|| {
    Set([
        subs!("chivo-latin-400-normal", "chivo-latin-ext-400-normal", "chivo-vietnamese-400-normal"),
        subs!("chivo-latin-600-normal", "chivo-latin-ext-600-normal", "chivo-vietnamese-600-normal"),
        subs!("chivo-latin-700-normal", "chivo-latin-ext-700-normal", "chivo-vietnamese-700-normal"),
        subs!("chivo-mono-latin-400-normal", "chivo-mono-latin-ext-400-normal", "chivo-mono-vietnamese-400-normal"),
        subs!("chivo-mono-latin-600-normal", "chivo-mono-latin-ext-600-normal", "chivo-mono-vietnamese-600-normal"),
    ])
});

pub fn subsets(f: F) -> &'static [Sub] {
    &FONTS.0[f as usize]
}

/// One stretch of text in one font file.
#[derive(Clone)]
pub struct Run {
    pub sub: usize,
    pub text: String,
    pub glyphs: Vec<KrillaGlyph>,
    /// Width at size 1.
    pub width: f32,
}

#[derive(Clone)]
pub struct Shaped {
    pub font: F,
    pub runs: Vec<Run>,
    pub width: f32,
}

/// Anything the fonts lack becomes a question mark rather than a gap.
fn covered(f: F, c: char) -> (usize, char) {
    let find = |c: char| {
        subsets(f)
            .iter()
            .position(|s| s.face.glyph_index(c).is_some())
    };
    let plain = match c {
        '\u{a0}' | '\u{202f}' | '\u{2009}' | '\t' => ' ',
        '\u{2011}' => '-',
        c => c,
    };
    match find(plain) {
        Some(i) => (i, plain),
        None => (find('?').unwrap_or(0), '?'),
    }
}

pub fn shape(f: F, s: &str) -> Shaped {
    let mut parts: Vec<(usize, String)> = vec![];
    for c in s.chars().filter(|c| !c.is_control() || *c == '\t') {
        let (i, c) = covered(f, c);
        match parts.last_mut() {
            // A space exists in every subset; keep it with its neighbours.
            Some((j, t)) if *j == i || c == ' ' => t.push(c),
            _ => parts.push((i, c.to_string())),
        }
    }
    let features = [
        Feature::new(Tag::from_bytes(b"tnum"), 1, ..),
        Feature::new(Tag::from_bytes(b"lnum"), 1, ..),
    ];
    let runs: Vec<Run> = parts
        .into_iter()
        .filter_map(|(sub, text)| {
            let face = &subsets(f).get(sub)?.face;
            let upem = face.units_per_em() as f32;
            let mut b = UnicodeBuffer::new();
            b.push_str(&text);
            b.guess_segment_properties();
            let out = rustybuzz::shape(face, &features, b);
            let infos = out.glyph_infos();
            let mut glyphs = Vec::with_capacity(infos.len());
            let mut width = 0.0;
            for (i, (g, p)) in infos.iter().zip(out.glyph_positions()).enumerate() {
                let start = g.cluster as usize;
                let end = infos[i + 1..]
                    .iter()
                    .map(|n| n.cluster as usize)
                    .find(|&c| c > start)
                    .unwrap_or(text.len());
                let adv = p.x_advance as f32 / upem;
                width += adv;
                glyphs.push(KrillaGlyph::new(
                    GlyphId::new(g.glyph_id),
                    adv,
                    p.x_offset as f32 / upem,
                    p.y_offset as f32 / upem,
                    0.0,
                    start..end,
                    None,
                ));
            }
            Some(Run {
                sub,
                text,
                glyphs,
                width,
            })
        })
        .collect();
    let width = runs.iter().map(|r| r.width).sum();
    Shaped {
        font: f,
        runs,
        width,
    }
}

pub fn width(f: F, size: f32, s: &str) -> f32 {
    shape(f, s).width * size
}

/// Break into lines no wider than `max`. Words that are too long are split.
pub fn wrap(f: F, size: f32, s: &str, max: f32) -> Vec<String> {
    let mut out = vec![];
    for para in s.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let mut word = word.to_owned();
            loop {
                let joined = if line.is_empty() {
                    word.clone()
                } else {
                    format!("{line} {word}")
                };
                if width(f, size, &joined) <= max {
                    line = joined;
                    break;
                }
                if !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                    continue;
                }
                let mut head = String::new();
                for c in word.chars() {
                    head.push(c);
                    if width(f, size, &head) > max && head.chars().count() > 1 {
                        head.pop();
                        break;
                    }
                }
                let rest = word[head.len()..].to_owned();
                out.push(head);
                if rest.is_empty() {
                    break;
                }
                word = rest;
            }
        }
        out.push(line);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}
