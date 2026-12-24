// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

use super::text::{self, F, shape, width, wrap};
use crate::costs::{Costs, money};
use crate::model::*;
use crate::plan::{Axis, MaterialPlan, Placed, Plan, Sheet, grain_runs_across};
use crate::units::{MM, Nm, Unit, show};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Transform};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke, StrokeDash};
use serde::{Deserialize, Serialize};
use specta::Type;

type Rgb = (u8, u8, u8);
const INK: Rgb = (0x24, 0x23, 0x21);
const PENCIL: Rgb = (0x5e, 0x5b, 0x55);
const RULE: Rgb = (0xbe, 0xbc, 0xb5);
const CHALK: Rgb = (0x1a, 0x55, 0x9b);
const PLY: Rgb = (0xf4, 0xe9, 0xd6);
const MM_PT: f32 = 72.0 / 25.4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Papers {
    #[default]
    A4,
    Letter,
}

/// What to print. Several can go into one file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Print {
    pub paper: Papers,
    pub diagrams: bool,
    pub cut_list: bool,
    pub quote: bool,
    pub shopping: bool,
    /// Id of a label format. Labels are never mixed with other pages.
    pub labels: Option<String>,
    /// Labels already used on the first sheet.
    pub skip: u32,
}

/// Shown on quotes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Shop {
    pub name: String,
    pub address: String,
    pub contact: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LabelKind {
    pub id: String,
    pub name: String,
    pub cols: u32,
    pub rows: u32,
}

/// Sizes in millimetres.
pub struct Label {
    id: &'static str,
    name: &'static str,
    page: (f32, f32),
    grid: (u32, u32),
    size: (f32, f32),
    /// Left and top margin, then the step from label to label.
    from: (f32, f32),
    step: (f32, f32),
}

const LABELS: [Label; 6] = [
    Label { id: "a4-24", name: "A4 sheet, 24 labels of 70 × 37 mm", page: (210.0, 297.0), grid: (3, 8), size: (70.0, 37.0), from: (0.0, 0.5), step: (70.0, 37.0) },
    Label { id: "a4-21", name: "A4 sheet, 21 labels of 63.5 × 38.1 mm", page: (210.0, 297.0), grid: (3, 7), size: (63.5, 38.1), from: (7.25, 15.15), step: (66.0, 38.1) },
    Label { id: "letter-30", name: "Letter sheet, 30 labels of 2 5/8 × 1 in", page: (215.9, 279.4), grid: (3, 10), size: (66.675, 25.4), from: (4.7625, 12.7), step: (69.85, 25.4) },
    Label { id: "letter-10", name: "Letter sheet, 10 labels of 4 × 2 in", page: (215.9, 279.4), grid: (2, 5), size: (101.6, 50.8), from: (3.96875, 12.7), step: (106.3625, 50.8) },
    Label { id: "roll-62", name: "Roll, 62 × 38 mm each", page: (62.0, 38.0), grid: (1, 1), size: (62.0, 38.0), from: (0.0, 0.0), step: (62.0, 38.0) },
    Label { id: "roll-100", name: "Roll, 100 × 50 mm each", page: (100.0, 50.0), grid: (1, 1), size: (100.0, 50.0), from: (0.0, 0.0), step: (100.0, 50.0) },
];

pub fn label_kinds() -> Vec<LabelKind> {
    LABELS.iter().map(|l| LabelKind { id: l.id.into(), name: l.name.into(), cols: l.grid.0, rows: l.grid.1 }).collect()
}

enum Op {
    /// Baseline start, size, colour, and whether it reads upwards.
    Text(f32, f32, f32, Rgb, text::Shaped, bool),
    Rect(f32, f32, f32, f32, Rgb),
    Line { from: (f32, f32), to: (f32, f32), width: f32, colour: Rgb, dash: Option<[f32; 2]> },
    Frame(f32, f32, f32, f32, f32, Rgb),
    Dot(f32, f32, f32, Rgb),
}

struct Page {
    w: f32,
    h: f32,
    ops: Vec<Op>,
}

impl Page {
    fn new(w: f32, h: f32) -> Self {
        Self { w, h, ops: vec![] }
    }
    fn left(&mut self, x: f32, y: f32, f: F, size: f32, c: Rgb, t: &str) -> f32 {
        let g = shape(f, t);
        let w = g.width * size;
        self.ops.push(Op::Text(x, y, size, c, g, false));
        w
    }
    fn right(&mut self, x: f32, y: f32, f: F, size: f32, c: Rgb, t: &str) {
        self.left(x - width(f, size, t), y, f, size, c, t);
    }
    fn centre(&mut self, x: f32, y: f32, f: F, size: f32, c: Rgb, t: &str) {
        self.left(x - width(f, size, t) / 2.0, y, f, size, c, t);
    }
    /// Reads from the bottom up, centred on a point.
    fn up(&mut self, x: f32, y: f32, f: F, size: f32, c: Rgb, t: &str) {
        let g = shape(f, t);
        let w = g.width * size;
        self.ops.push(Op::Text(x, y + w / 2.0, size, c, g, true));
    }
    fn rule(&mut self, x0: f32, x1: f32, y: f32, w: f32, c: Rgb) {
        self.line((x0, y), (x1, y), w, c, None);
    }
    fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, colour: Rgb, dash: Option<[f32; 2]>) {
        self.ops.push(Op::Line { from, to, width, colour, dash });
    }
}

/// The text, or as much of it as fits, ending in an ellipsis.
fn fit(f: F, size: f32, t: &str, max: f32) -> String {
    if width(f, size, t) <= max {
        return t.to_owned();
    }
    let mut s: Vec<char> = t.chars().collect();
    while s.pop().is_some() {
        let cut: String = s.iter().collect::<String>().trim_end().to_owned() + "…";
        if width(f, size, &cut) <= max {
            return if s.is_empty() { String::new() } else { cut };
        }
    }
    String::new()
}

struct Ctx<'a> {
    job: &'a Job,
    plan: &'a Plan,
    unit: Unit,
    date: &'a str,
    paper: (f32, f32),
}

impl Ctx<'_> {
    fn part(&self, id: &str) -> Option<&Part> {
        self.plan.parts.iter().find(|p| p.id == id)
    }
    fn size(&self, l: Nm, w: Nm, linear: bool) -> String {
        let (a, b) = (show(l, self.unit), show(w, self.unit));
        match self.unit {
            _ if linear => a,
            Unit::Mm => format!("{a}×{b}"),
            // Fractions hold spaces themselves, so the sign needs some around it.
            Unit::In => format!("{a} × {b}"),
        }
    }
    fn suffix(&self) -> &'static str {
        match self.unit {
            Unit::Mm => "mm",
            Unit::In => "in",
        }
    }
    /// Size as the part is cut, length first.
    fn cut(&self, p: &Placed, linear: bool) -> String {
        let r = p.rect;
        if p.turned { self.size(r.w, r.l, linear) } else { self.size(r.l, r.w, linear) }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    what: &Print,
    job: &Job,
    plan: &Plan,
    costs: &Costs,
    shop: &Shop,
    currency: &str,
    date: &str,
) -> Result<Vec<u8>, String> {
    let paper = match what.paper {
        Papers::A4 => (595.28, 841.89),
        Papers::Letter => (612.0, 792.0),
    };
    let c = Ctx { job, plan, unit: job.unit, date, paper };
    let mut pages = vec![];
    if let Some(id) = &what.labels {
        let kind = LABELS.iter().find(|l| l.id == id).ok_or("Choose a label format.")?;
        labels(&c, kind, what.skip, &mut pages);
    } else {
        if what.quote {
            quote(&c, costs, shop, currency, &mut pages);
        }
        if what.shopping {
            shopping(&c, costs, currency, &mut pages);
        }
        if what.cut_list {
            cut_list(&c, &mut pages);
        }
        if what.diagrams {
            for m in &plan.materials {
                if m.material.kind == Kind::Length {
                    bars(&c, m, &mut pages);
                } else {
                    for n in 0..m.sheets.len() {
                        diagram(&c, m, n, &mut pages);
                    }
                }
            }
        }
    }
    if pages.is_empty() {
        return Err("There is nothing to print yet. Plan the cuts first, or choose something to print.".into());
    }
    write(pages, &job.name)
}

/// Title block along the bottom, as on any workshop drawing.
fn title_block(p: &mut Page, c: &Ctx, cells: &[(&str, String)], m: f32) -> f32 {
    let (y0, y1) = (p.h - m - 30.0, p.h - m);
    let w = p.w - 2.0 * m;
    p.ops.push(Op::Frame(m, y0, w, 30.0, 0.9, INK));
    let name = if c.job.name.is_empty() { "Job" } else { &c.job.name };
    let mut all = vec![("Job", name.to_owned())];
    all.extend(cells.iter().map(|(a, b)| (*a, b.clone())));
    all.push(("Date", c.date.to_owned()));
    // The job name gets what the others leave.
    let need: Vec<f32> = all[1..].iter().map(|(a, b)| width(F::Semi, 9.0, b).max(width(F::Sans, 6.5, a)) + 14.0).collect();
    let sum: f32 = need.iter().sum();
    let squeeze = ((w - 90.0) / sum).min(1.0);
    let mut x = m;
    for (i, (label, value)) in all.iter().enumerate() {
        let cw = if i == 0 { w - sum * squeeze } else { need[i - 1] * squeeze };
        if i > 0 {
            p.line((x, y0), (x, y1), 0.5, INK, None);
        }
        p.left(x + 6.0, y0 + 10.0, F::Sans, 6.5, PENCIL, label);
        let t = fit(F::Semi, 9.0, value, cw - 10.0);
        p.left(x + 6.0, y0 + 22.5, F::Semi, 9.0, INK, &t);
        x += cw;
    }
    y0
}

fn grain_arrow(p: &mut Page, x: f32, y: f32, len: f32, across: bool) {
    let (a, b) = if across { ((x, y - len / 2.0), (x, y + len / 2.0)) } else { ((x - len / 2.0, y), (x + len / 2.0, y)) };
    p.line(a, b, 0.6, PENCIL, None);
    for (tip, s) in [(a, 1.0), (b, -1.0)] {
        for side in [-1.6, 1.6] {
            let to = if across { (tip.0 + side, tip.1 + 3.2 * s) } else { (tip.0 + 3.2 * s, tip.1 + side) };
            p.line(tip, to, 0.6, PENCIL, None);
        }
    }
}

/// Name and size inside a part, as large as fits; `false` when nothing fits.
fn caption(p: &mut Page, (x, y, w, h): (f32, f32, f32, f32), name: &str, size: &str) -> bool {
    let tall = h > w * 1.25;
    let (long, short) = if tall { (h, w) } else { (w, h) };
    for s in [9.5, 8.5, 7.5, 6.5, 5.5] {
        let room = long - 8.0;
        let two = short >= s * 2.0 + 7.0;
        if !two && short < s + 4.0 {
            continue;
        }
        let whole = width(F::Semi, s, name).max(width(F::Mono, s - 0.7, size));
        let joined = format!("{name}  {size}");
        if two && (whole <= room || s == 5.5) {
            if width(F::Mono, s - 0.7, size) > room {
                return false;
            }
            let n = fit(F::Semi, s, name, room);
            if tall {
                let cx = x + w / 2.0;
                p.up(cx - 1.0, y + h / 2.0, F::Semi, s, INK, &n);
                p.up(cx + s, y + h / 2.0, F::Mono, s - 0.7, INK, size);
            } else {
                let cy = y + h / 2.0;
                p.centre(x + w / 2.0, cy - 1.0, F::Semi, s, INK, &n);
                p.centre(x + w / 2.0, cy + s, F::Mono, s - 0.7, INK, size);
            }
            return true;
        }
        if !two && width(F::Semi, s, &joined) <= room {
            if tall {
                p.up(x + w / 2.0 + s * 0.35, y + h / 2.0, F::Semi, s, INK, &joined);
            } else {
                p.centre(x + w / 2.0, y + h / 2.0 + s * 0.35, F::Semi, s, INK, &joined);
            }
            return true;
        }
    }
    false
}

fn hatch(p: &mut Page, x: f32, y: f32, w: f32, h: f32) {
    let step = 7.0;
    let mut d = step;
    while d < w + h {
        let (x0, y0) = if d <= h { (0.0, d) } else { (d - h, h) };
        let (x1, y1) = if d <= w { (d, 0.0) } else { (w, d - w) };
        p.line((x + x0, y + y0), (x + x1, y + y1), 0.35, RULE, None);
        d += step;
    }
}

fn diagram(c: &Ctx, m: &MaterialPlan, n: usize, pages: &mut Vec<Page>) {
    let s = &m.sheets[n];
    let margin = 28.0;
    let mut p = Page::new(c.paper.1, c.paper.0);
    let used: i128 = s.placed.iter().map(|p| p.rect.l as i128 * p.rect.w as i128).sum();
    let yield_ = used * 1000 / (s.length as i128 * s.width as i128).max(1);
    let what = if let Some(q) = &s.piece {
        format!("Piece {}, {}", q.tag, c.size(s.length, s.width, false))
    } else if s.offcut.is_empty() {
        c.size(s.length, s.width, false)
    } else {
        format!("Offcut {}, {}", s.offcut, c.size(s.length, s.width, false))
    };
    let bottom = title_block(
        &mut p,
        c,
        &[
            ("Material", m.material.name.clone()),
            ("Stock", format!("{what} {}", c.suffix())),
            ("Saw cut", format!("{} {}", show(m.material.kerf, c.unit), c.suffix())),
            ("Used", format!("{}.{}%", yield_ / 10, yield_ % 10)),
            ("Sheet", format!("{} of {}", n + 1, m.sheets.len())),
        ],
        margin,
    );
    // The list of cuts stands on the right.
    let list = 176.0;
    let area = (margin + 16.0, margin + 14.0, p.w - 2.0 * margin - list - 32.0, bottom - margin - 30.0);
    let k = (area.2 / s.length as f32).min(area.3 / s.width as f32);
    let (w, h) = (s.length as f32 * k, s.width as f32 * k);
    let (x0, y0) = (area.0, area.1);
    let px = |v: Nm| x0 + v as f32 * k;
    let py = |v: Nm| y0 + v as f32 * k;
    p.ops.push(Op::Rect(x0, y0, w, h, (0xf0, 0xef, 0xeb)));
    for l in &s.left {
        let r = l.rect;
        let (lw, lh) = (r.l as f32 * k, r.w as f32 * k);
        if l.keep {
            p.ops.push(Op::Rect(px(r.x), py(r.y), lw, lh, (0xff, 0xff, 0xff)));
            hatch(&mut p, px(r.x), py(r.y), lw, lh);
            // A clear patch keeps the text readable over the hatching.
            let t = format!("Offcut  {}", c.size(r.l, r.w, false));
            let tw = width(F::Semi, 7.5, &t);
            if tw + 12.0 < lw && lh > 16.0 {
                p.ops.push(Op::Rect(px(r.x) + (lw - tw) / 2.0 - 4.0, py(r.y) + lh / 2.0 - 7.0, tw + 8.0, 13.0, (0xff, 0xff, 0xff)));
                p.centre(px(r.x) + lw / 2.0, py(r.y) + lh / 2.0 + 2.5, F::Semi, 7.5, PENCIL, &t);
            } else if tw + 12.0 < lh && lw > 16.0 {
                p.ops.push(Op::Rect(px(r.x) + lw / 2.0 - 7.0, py(r.y) + (lh - tw) / 2.0 - 4.0, 13.0, tw + 8.0, (0xff, 0xff, 0xff)));
                p.up(px(r.x) + lw / 2.0 + 2.5, py(r.y) + lh / 2.0, F::Semi, 7.5, PENCIL, &t);
            }
        }
    }
    // Pieces that went on, and wood that was lost.
    for (r, text) in s
        .moved
        .iter()
        .map(|x| (x.rect, format!("Piece {}", x.id.trim_start_matches("bench-"))))
        .chain(s.ruined.iter().map(|r| (*r, "Spoiled".to_owned())))
    {
        let b = (px(r.x), py(r.y), r.l as f32 * k, r.w as f32 * k);
        p.ops.push(Op::Rect(b.0, b.1, b.2, b.3, (0xff, 0xff, 0xff)));
        p.ops.push(Op::Frame(b.0, b.1, b.2, b.3, 0.5, RULE));
        caption(&mut p, b, &text, "");
    }
    let mut small: Vec<(char, String)> = vec![];
    for q in &s.placed {
        let r = q.rect;
        let b = (px(r.x), py(r.y), r.l as f32 * k, r.w as f32 * k);
        p.ops.push(Op::Rect(b.0, b.1, b.2, b.3, PLY));
        p.ops.push(Op::Frame(b.0, b.1, b.2, b.3, 0.7, INK));
        let Some(part) = c.part(&q.part_id) else { continue };
        if !caption(&mut p, b, &part.label, &c.cut(q, false)) {
            let text = format!("{}  {}", part.label, c.cut(q, false));
            let at = small.iter().position(|x| x.1 == text).unwrap_or_else(|| {
                small.push((char::from(b'a' + (small.len() % 26) as u8), text));
                small.len() - 1
            });
            let size = b.2.min(b.3).clamp(4.0, 8.0);
            p.centre(b.0 + b.2 / 2.0, b.1 + b.3 / 2.0 + size * 0.3, F::Bold, size, INK, &small[at].0.to_string());
        }
        for (side, tape) in tape_sides(part, q.turned).into_iter().enumerate() {
            if tape {
                let i = 2.0;
                let (a, z) = match side {
                    0 => ((b.0 + i, b.1 + i), (b.0 + b.2 - i, b.1 + i)),
                    1 => ((b.0 + i, b.1 + b.3 - i), (b.0 + b.2 - i, b.1 + b.3 - i)),
                    2 => ((b.0 + i, b.1 + i), (b.0 + i, b.1 + b.3 - i)),
                    _ => ((b.0 + b.2 - i, b.1 + i), (b.0 + b.2 - i, b.1 + b.3 - i)),
                };
                p.line(a, z, 1.6, PENCIL, Some([4.0, 1.5]));
            }
        }
        if part.grain != PartGrain::Any && b.2.min(b.3) > 34.0 {
            let len = 13.0;
            grain_arrow(&mut p, b.0 + b.2 - 12.0, b.1 + b.3 - 11.0, len, grain_runs_across(q, part));
        }
    }
    p.ops.push(Op::Frame(x0, y0, w, h, 1.3, INK));
    // Cuts as chalk lines, each with its number where the blade goes in.
    let mut taken: Vec<(f32, f32)> = vec![];
    for (i, cut) in s.cuts.iter().enumerate() {
        let mid = cut.at + m.material.kerf / 2;
        let (a, b) = match cut.axis {
            Axis::Across => ((px(mid), py(cut.piece.y)), (px(mid), py(cut.piece.y + cut.piece.w))),
            Axis::Along => ((px(cut.piece.x), py(mid)), (px(cut.piece.x + cut.piece.l), py(mid))),
        };
        p.line(a, b, 0.9, CHALK, Some([5.0, 2.5]));
        // Slide along the cut until the number has room.
        let len = (b.0 - a.0).abs() + (b.1 - a.1).abs();
        let dir = if cut.axis == Axis::Along { (1.0, 0.0) } else { (0.0, 1.0) };
        let mut at = a;
        let mut t = 0.0;
        while t < len - 6.0 && taken.iter().any(|q| (q.0 - at.0).hypot(q.1 - at.1) < 9.5) {
            t += 3.0;
            at = (a.0 + dir.0 * t, a.1 + dir.1 * t);
        }
        taken.push(at);
        p.ops.push(Op::Dot(at.0, at.1, 4.7, CHALK));
        let num = (i + 1).to_string();
        p.centre(at.0, at.1 + 2.0, F::Bold, if num.len() > 2 { 4.6 } else { 5.8 }, (255, 255, 255), &num);
    }
    // Outside sizes.
    p.centre(x0 + w / 2.0, y0 - 8.0, F::Mono, 8.0, INK, &show(s.length, c.unit));
    p.up(x0 - 8.0, y0 + h / 2.0, F::Mono, 8.0, INK, &show(s.width, c.unit));
    if m.material.grain != SheetGrain::None {
        let t = "Grain";
        p.left(x0, y0 + h + 13.0, F::Sans, 7.5, PENCIL, t);
        grain_arrow(&mut p, x0 + 40.0, y0 + h + 10.5, 24.0, m.material.grain == SheetGrain::Width);
    }
    let mut y = y0 + h + 13.0;
    let mut x = x0 + 70.0;
    for (l, t) in &small {
        let t = format!("{l} = {t}");
        let tw = width(F::Sans, 7.5, &t) + 14.0;
        if x + tw > x0 + area.2 {
            x = x0 + 70.0;
            y += 10.0;
        }
        if y > bottom - 4.0 {
            break;
        }
        p.left(x, y, F::Sans, 7.5, PENCIL, &t);
        x += tw;
    }

    // Cuts that do not fit beside the drawing go on, on pages of their own.
    let lx = p.w - margin - list;
    let mut page = p;
    let mut y = margin + 10.0;
    let head = |p: &mut Page, y: &mut f32| {
        p.left(lx, *y, F::Bold, 10.0, INK, "Cuts in order");
        *y += 8.0;
        p.rule(lx, lx + list, *y, 0.9, INK);
        *y += 4.0;
    };
    head(&mut page, &mut y);
    for i in 0..s.cuts.len() {
        if y + 13.0 > bottom - 6.0 {
            let mut next = Page::new(page.w, page.h);
            title_block(&mut next, c, &[("Material", m.material.name.clone()), ("Sheet", format!("{} of {}, cuts continued", n + 1, m.sheets.len()))], margin);
            pages.push(std::mem::replace(&mut page, next));
            y = margin + 10.0;
            head(&mut page, &mut y);
        }
        y += 11.0;
        cut_row(&mut page, c, s, i, lx, y, list);
        y += 3.0;
        page.rule(lx, lx + list, y, 0.3, RULE);
    }
    if s.cuts.is_empty() {
        page.left(lx, y + 12.0, F::Sans, 8.0, PENCIL, "No cuts. The part is the whole sheet.");
    }
    pages.push(page);
}

/// Tape on top, bottom, left and right as the part lies on the sheet.
fn tape_sides(p: &Part, turned: bool) -> [bool; 4] {
    let e = &p.edges;
    let [l1, l2, w1, w2] = [e.l1.is_some(), e.l2.is_some(), e.w1.is_some(), e.w2.is_some()];
    if turned { [w1, w2, l1, l2] } else { [l1, l2, w1, w2] }
}

fn cut_row(p: &mut Page, c: &Ctx, s: &Sheet, i: usize, x: f32, y: f32, w: f32) {
    let k = &s.cuts[i];
    p.ops.push(Op::Frame(x, y - 7.0, 7.5, 7.5, 0.7, PENCIL));
    p.right(x + 24.0, y, F::Mono, 8.0, INK, &(i + 1).to_string());
    let word = match (k.trim, k.axis) {
        (true, _) => "Trim",
        (_, Axis::Along) => "Rip",
        (_, Axis::Across) => "Cross",
    };
    p.left(x + 30.0, y, F::Sans, 8.0, INK, word);
    p.right(x + 102.0, y, F::MonoBold, 8.0, INK, &show(k.fence, c.unit));
    let done = frees(c, s, i);
    let t = fit(F::Sans, 7.5, &done, w - 108.0);
    p.left(x + 108.0, y, F::Sans, 7.5, PENCIL, &t);
}

fn frees(c: &Ctx, s: &Sheet, i: usize) -> String {
    let names: Vec<&str> = s.cuts[i]
        .frees
        .iter()
        .filter_map(|&n| s.placed.get(n as usize))
        .filter_map(|p| c.part(&p.part_id))
        .map(|p| p.label.as_str())
        .collect();
    names.join(" + ")
}

/// All bars of one material, one under the other.
fn bars(c: &Ctx, m: &MaterialPlan, pages: &mut Vec<Page>) {
    let margin = 28.0;
    let longest = m.sheets.iter().map(|s| s.length).max().unwrap_or(1);
    let mut page: Option<(Page, f32, f32)> = None;
    for (n, s) in m.sheets.iter().enumerate() {
        let (mut p, y, bottom) = match page.take() {
            Some(x) if x.1 + 58.0 < x.2 => x,
            old => {
                pages.extend(old.map(|x| x.0));
                let mut p = Page::new(c.paper.1, c.paper.0);
                let bottom = title_block(
                    &mut p,
                    c,
                    &[
                        ("Material", m.material.name.clone()),
                        ("Saw cut", format!("{} {}", show(m.material.kerf, c.unit), c.suffix())),
                        ("Pieces", m.sheets.len().to_string()),
                    ],
                    margin,
                );
                (p, margin + 6.0, bottom)
            }
        };
        let k = (p.w - 2.0 * margin) / longest as f32;
        let px = |v: Nm| margin + v as f32 * k;
        let what = if let Some(q) = &s.piece { format!(", piece {}", q.tag) } else if s.offcut.is_empty() { String::new() } else { format!(", offcut {}", s.offcut) };
        p.left(margin, y + 8.0, F::Semi, 8.5, INK, &format!("{}{what}", n + 1));
        let head = format!("{} {}", show(s.length, c.unit), c.suffix());
        p.right(px(s.length), y + 8.0, F::Mono, 8.0, PENCIL, &head);
        let (top, high) = (y + 12.0, 26.0);
        p.ops.push(Op::Rect(margin, top, s.length as f32 * k, high, (0xf0, 0xef, 0xeb)));
        for q in &s.placed {
            let b = (px(q.rect.x), top, q.rect.l as f32 * k, high);
            p.ops.push(Op::Rect(b.0, b.1, b.2, b.3, PLY));
            p.ops.push(Op::Frame(b.0, b.1, b.2, b.3, 0.7, INK));
            if let Some(part) = c.part(&q.part_id)
                && !caption(&mut p, b, &part.label, &show(q.rect.l, c.unit))
            {
                caption(&mut p, b, "", &show(q.rect.l, c.unit));
            }
        }
        for l in s.left.iter().filter(|l| l.keep) {
            let r = l.rect;
            p.ops.push(Op::Rect(px(r.x), top, r.l as f32 * k, high, (0xff, 0xff, 0xff)));
            hatch(&mut p, px(r.x), top, r.l as f32 * k, high);
        }
        p.ops.push(Op::Frame(margin, top, s.length as f32 * k, high, 1.1, INK));
        // Marks from the end of the bar, so that errors do not add up.
        for cut in &s.cuts {
            let x = px(cut.at + m.material.kerf / 2);
            p.line((x, top - 2.0), (x, top + high + 2.0), 0.9, CHALK, Some([3.0, 1.5]));
        }
        page = Some((p, y + 50.0, bottom));
    }
    pages.extend(page.map(|x| x.0));
}

/// A table that runs over as many pages as it needs.
struct Flow<'a, 'b> {
    c: &'a Ctx<'b>,
    title: String,
    page: Page,
    y: f32,
    pages: &'a mut Vec<Page>,
    columns: Vec<(f32, bool, &'static str)>,
}

const M: f32 = 42.0;

impl<'a, 'b> Flow<'a, 'b> {
    fn new(c: &'a Ctx<'b>, title: &str, pages: &'a mut Vec<Page>) -> Self {
        let mut f = Flow { c, title: title.into(), page: Page::new(c.paper.0, c.paper.1), y: 0.0, pages, columns: vec![] };
        f.top();
        f
    }
    fn top(&mut self) {
        self.page.left(M, M + 14.0, F::Bold, 17.0, INK, &self.title);
        let job = if self.c.job.name.is_empty() { "Job" } else { &self.c.job.name };
        let t = fit(F::Sans, 9.0, &format!("{job}, {}", self.c.date), 260.0);
        self.page.right(self.page.w - M, M + 13.0, F::Sans, 9.0, PENCIL, &t);
        self.page.rule(M, self.page.w - M, M + 22.0, 1.2, INK);
        self.y = M + 40.0;
    }
    fn room(&mut self, need: f32) {
        if self.y + need > self.page.h - M - 14.0 {
            let next = Page::new(self.c.paper.0, self.c.paper.1);
            let old = std::mem::replace(&mut self.page, next);
            self.pages.push(old);
            self.top();
            if !self.columns.is_empty() {
                self.heads();
            }
        }
    }
    fn heads(&mut self) {
        let mut x = M;
        for (w, right, t) in &self.columns {
            if *right {
                self.page.right(x + w - 6.0, self.y, F::Sans, 7.5, PENCIL, t);
            } else {
                self.page.left(x, self.y, F::Sans, 7.5, PENCIL, t);
            }
            x += w;
        }
        self.y += 5.0;
        self.page.rule(M, self.page.w - M, self.y, 0.6, INK);
        self.y += 12.0;
    }
    /// Widths are shares of the page.
    fn columns(&mut self, c: &[(f32, bool, &'static str)]) {
        let sum: f32 = c.iter().map(|c| c.0).sum();
        let k = (self.page.w - 2.0 * M) / sum;
        self.columns = c.iter().map(|c| (c.0 * k, c.1, c.2)).collect();
        self.room(40.0);
        self.heads();
    }
    fn row(&mut self, cells: &[&str]) {
        self.room(16.0);
        let mut x = M;
        for ((w, right, _), t) in self.columns.iter().zip(cells) {
            let f = if *right { F::Mono } else { F::Sans };
            let t = fit(f, 8.8, t, w - 6.0);
            if *right {
                self.page.right(x + w - 6.0, self.y, f, 8.8, INK, &t);
            } else {
                self.page.left(x, self.y, f, 8.8, INK, &t);
            }
            x += w;
        }
        self.y += 5.0;
        self.page.rule(M, self.page.w - M, self.y, 0.3, RULE);
        self.y += 11.0;
    }
    fn heading(&mut self, t: &str) {
        self.columns.clear();
        self.y += 8.0;
        self.room(60.0);
        self.page.left(M, self.y, F::Bold, 11.0, INK, t);
        self.y += 16.0;
    }
    fn paragraph(&mut self, t: &str) {
        self.columns.clear();
        for l in wrap(F::Sans, 9.0, t, self.page.w - 2.0 * M) {
            self.room(13.0);
            self.page.left(M, self.y, F::Sans, 9.0, INK, &l);
            self.y += 13.0;
        }
    }
    fn end(self) {
        self.pages.push(self.page);
    }
}

fn cut_list(c: &Ctx, pages: &mut Vec<Page>) {
    let mut f = Flow::new(c, "Parts list", pages);
    for m in &c.plan.materials {
        let linear = m.material.kind == Kind::Length;
        let parts: Vec<&Part> =
            c.plan.parts.iter().filter(|p| p.qty > 0 && p.material_id == m.material.id).collect();
        if parts.is_empty() && m.unplaced.is_empty() {
            continue;
        }
        f.heading(&m.material.name);
        f.columns(&[
            (30.0, true, "Qty"),
            (130.0, false, "Part"),
            (70.0, false, "Cabinet"),
            (105.0, true, "Finished size"),
            (105.0, true, "Cut size"),
            (50.0, false, "Tape"),
            (80.0, false, "Note"),
        ]);
        for p in parts {
            let (l, w) = cut_size(p, &c.plan.tapes, c.plan.options.deduct_tape && !linear);
            let long = u8::from(p.edges.l1.is_some()) + u8::from(p.edges.l2.is_some());
            let short = u8::from(p.edges.w1.is_some()) + u8::from(p.edges.w2.is_some());
            let tape = match (long, short) {
                (0, 0) => String::new(),
                (a, 0) => format!("{a} long"),
                (0, b) => format!("{b} short"),
                (2, 2) => "all".into(),
                (a, b) => format!("{a} l, {b} s"),
            };
            f.row(&[&p.qty.to_string(), &p.label, &p.group, &c.size(p.length, p.width, linear), &c.size(l, w, linear), &tape, &p.note]);
        }
        for u in &m.unplaced {
            let name = c.part(&u.part_id).map(|p| p.label.clone()).unwrap_or_default();
            f.paragraph(&format!("Not in the plan: {} × {name}. {}", u.qty, u.reason));
        }
    }
    f.end();
}

fn quote(c: &Ctx, k: &Costs, shop: &Shop, currency: &str, pages: &mut Vec<Page>) {
    let mut f = Flow::new(c, "Quote", pages);
    let top = f.y;
    let mut y = top;
    if !shop.name.is_empty() {
        f.page.left(M, y, F::Semi, 10.0, INK, &fit(F::Semi, 10.0, &shop.name, 240.0));
        y += 13.0;
    }
    for l in shop.address.lines().chain(shop.contact.lines()).take(8) {
        f.page.left(M, y, F::Sans, 9.0, PENCIL, &fit(F::Sans, 9.0, l, 240.0));
        y += 12.0;
    }
    if !c.job.client.is_empty() {
        let x = f.page.w / 2.0 + 20.0;
        f.page.left(x, top, F::Sans, 9.0, PENCIL, "For");
        for (i, l) in c.job.client.lines().take(6).enumerate() {
            f.page.left(x, top + 13.0 + 12.0 * i as f32, F::Semi, 10.0, INK, &fit(F::Semi, 10.0, l, 220.0));
            y = y.max(top + 25.0 + 12.0 * i as f32);
        }
    }
    f.y = y + 14.0;
    let m = |n: i64| money(n, currency);
    // The client sees what is delivered, not what each sheet costs.
    f.columns(&[(40.0, true, "Qty"), (250.0, false, "Item"), (160.0, true, "Finished size")]);
    let mut groups: Vec<&str> = vec![];
    for p in c.plan.parts.iter().filter(|p| p.qty > 0) {
        if !groups.contains(&p.group.as_str()) {
            groups.push(&p.group);
        }
    }
    for g in groups {
        for p in c.plan.parts.iter().filter(|p| p.qty > 0 && p.group == g) {
            let linear = c.plan.materials.iter().any(|m| m.material.id == p.material_id && m.material.kind == Kind::Length);
            let name = if g.is_empty() { p.label.clone() } else { format!("{g}: {}", p.label) };
            f.row(&[&p.qty.to_string(), &name, &format!("{} {}", c.size(p.length, p.width, linear), c.suffix())]);
        }
    }
    for e in c.job.costing.extras.iter().filter(|e| e.qty > 0) {
        f.row(&[&e.qty.to_string(), &e.name, ""]);
    }
    f.columns.clear();
    f.y += 14.0;
    f.room(80.0);
    let x = f.page.w - M;
    let mut rows = vec![("Materials and work".to_string(), k.net)];
    if c.job.costing.tax > 0 {
        let t = c.job.costing.tax;
        let rate = format!("{}.{:02}", t / 100, t % 100);
        rows.push((format!("Tax {}%", rate.trim_end_matches('0').trim_end_matches('.')), k.tax));
    }
    for (l, v) in rows {
        f.page.right(x - 100.0, f.y, F::Sans, 9.5, INK, &l);
        f.page.right(x, f.y, F::Mono, 9.5, INK, &m(v));
        f.y += 15.0;
    }
    f.page.rule(x - 210.0, x, f.y - 8.0, 0.9, INK);
    f.y += 8.0;
    f.page.right(x - 100.0, f.y, F::Bold, 12.0, INK, "Total");
    f.page.right(x, f.y, F::MonoBold, 12.0, INK, &m(k.total));
    f.y += 28.0;
    if !c.job.costing.note.trim().is_empty() {
        f.paragraph(c.job.costing.note.trim());
    }
    f.end();
}

fn shopping(c: &Ctx, k: &Costs, currency: &str, pages: &mut Vec<Page>) {
    let mut f = Flow::new(c, "Shopping list", pages);
    f.heading("Stock");
    f.columns(&[(26.0, false, ""), (45.0, true, "Buy"), (150.0, false, "Material"), (120.0, true, "Size"), (60.0, true, "Needed"), (60.0, true, "On hand"), (75.0, true, "Amount")]);
    let mut total = 0;
    for s in &k.stock {
        total += s.amount;
        let y = f.y;
        let size = format!("{} {}", c.size(s.length, s.width, s.width == 0), c.suffix());
        f.row(&["", &s.buy.to_string(), &s.material, &size, &s.need.to_string(), &s.on_hand.to_string(), &money(s.amount, currency)]);
        if s.buy > 0 {
            // A box to tick. A new page moves the row to its top.
            let at = if f.y < y { f.y - 16.0 } else { y };
            f.page.ops.push(Op::Frame(M, at - 7.5, 8.5, 8.5, 0.8, INK));
        }
    }
    if k.offcuts_used > 0 {
        f.paragraph(&format!("The plan also uses {} from the rack.", if k.offcuts_used == 1 { "1 offcut".into() } else { format!("{} offcuts", k.offcuts_used) }));
    }
    if !k.tapes.is_empty() {
        f.heading("Edge tape");
        f.columns(&[(200.0, false, "Tape"), (120.0, true, "On the edges"), (120.0, true, "With 10% extra"), (90.0, true, "Amount")]);
        for t in &k.tapes {
            total += t.amount;
            f.row(&[&t.name, &metres(t.net, c.unit), &metres(t.gross, c.unit), &money(t.amount, currency)]);
        }
    }
    let extras: Vec<&Extra> = c.job.costing.extras.iter().filter(|e| e.qty > 0).collect();
    if !extras.is_empty() {
        f.heading("Hardware and other");
        f.columns(&[(45.0, true, "Qty"), (280.0, false, "Item"), (100.0, true, "Each"), (100.0, true, "Amount")]);
        for e in extras {
            total += e.cost * e.qty as i64;
            f.row(&[&e.qty.to_string(), &e.name, &money(e.cost, currency), &money(e.cost * e.qty as i64, currency)]);
        }
    }
    f.columns.clear();
    f.y += 10.0;
    f.room(20.0);
    let x = f.page.w - M;
    f.page.right(x - 100.0, f.y, F::Bold, 11.0, INK, "To buy");
    f.page.right(x, f.y, F::MonoBold, 11.0, INK, &money(total, currency));
    f.end();
}

fn metres(n: Nm, unit: Unit) -> String {
    match unit {
        Unit::Mm => format!("{}.{:02} m", n / (1000 * MM), n % (1000 * MM) / (10 * MM)),
        // Tenths of a foot, rounded up: tape is never too long.
        Unit::In => {
            let t = (n as i128 * 10 + 304_799_999) / 304_800_000;
            format!("{}.{} ft", t / 10, t % 10)
        }
    }
}

fn labels(c: &Ctx, kind: &Label, skip: u32, pages: &mut Vec<Page>) {
    let per = kind.grid.0 * kind.grid.1;
    let mut at = if per > 1 { skip % per } else { 0 };
    let mut page: Option<Page> = None;
    for m in &c.plan.materials {
        for (n, s) in m.sheets.iter().enumerate() {
            for q in &s.placed {
                let Some(part) = c.part(&q.part_id) else { continue };
                let mut p = page.take().unwrap_or_else(|| Page::new(kind.page.0 * MM_PT, kind.page.1 * MM_PT));
                let (col, row) = (at % kind.grid.0, at / kind.grid.0);
                let x = (kind.from.0 + col as f32 * kind.step.0) * MM_PT;
                let y = (kind.from.1 + row as f32 * kind.step.1) * MM_PT;
                one_label(&mut p, c, m, n, q, part, (x, y, kind.size.0 * MM_PT, kind.size.1 * MM_PT));
                at += 1;
                if at == per {
                    at = 0;
                    pages.push(p);
                } else {
                    page = Some(p);
                }
            }
        }
    }
    pages.extend(page);
}

#[allow(clippy::too_many_arguments)]
fn one_label(p: &mut Page, c: &Ctx, m: &MaterialPlan, sheet: usize, q: &Placed, part: &Part, (x, y, w, h): (f32, f32, f32, f32)) {
    let linear = m.material.kind == Kind::Length;
    // Home printers cannot print to the edge of a sheet, so keep clear of it.
    let pad = (h * 0.085).clamp(6.0, 14.0) + if w > 180.0 && w < 200.0 { 5.0 } else { 0.0 };
    let (x, y, w, h) = (x + pad, y + pad * 0.8, w - 2.0 * pad, h - 1.6 * pad);
    let k = h / 60.0;
    let pic = if linear { 0.0 } else { (h * 0.62).min(w * 0.26) };
    let tw = w - pic - if linear { 0.0 } else { 8.0 };
    let big = (11.5 * k).clamp(8.5, 17.0);
    p.left(x, y + big * 0.8, F::Bold, big, INK, &fit(F::Bold, big, &part.label, tw));
    let mid = (11.0 * k).clamp(8.0, 16.0);
    let mut size = format!("{} {}", c.size(part.length, part.width, linear), c.suffix());
    let mut ms = mid;
    while width(F::MonoBold, ms, &size) > tw && ms > 6.0 {
        ms -= 0.5;
    }
    size = fit(F::MonoBold, ms, &size, tw);
    let s2 = y + big * 0.8 + mid * 1.25;
    p.left(x, s2, F::MonoBold, ms, INK, &size);
    let sm = (7.4 * k).clamp(6.0, 10.0);
    let tail = [
        [part.group.as_str(), c.job.name.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", "),
        m.material.name.clone(),
        if part.note.is_empty() { format!("Sheet {}", sheet + 1) } else { format!("Sheet {}. {}", sheet + 1, part.note) },
    ];
    let mut ty = s2 + sm * 1.5;
    for t in tail.iter().filter(|t| !t.is_empty()) {
        if ty > y + h + 1.0 {
            break;
        }
        p.left(x, ty, F::Sans, sm, INK, &fit(F::Sans, sm, t, tw));
        ty += sm * 1.28;
    }
    let count = format!("{} of {}", q.copy, part.qty);
    p.right(x + w, y + h, F::Semi, sm, INK, &count);
    if !linear {
        // The part, with thick lines where tape goes and the grain in the middle.
        let (bw, bh) = (part.length.max(1) as f32, part.width.max(1) as f32);
        let ph = h - sm * 1.9;
        let s = (pic / bw).min(ph / bh);
        let (bw, bh) = ((bw * s).max(6.0), (bh * s).max(5.0));
        let (px, py) = (x + w - bw, y);
        p.ops.push(Op::Frame(px, py, bw, bh, 0.6, INK));
        let e = &part.edges;
        for (on, a, b) in [
            (&e.l1, (px, py), (px + bw, py)),
            (&e.l2, (px, py + bh), (px + bw, py + bh)),
            (&e.w1, (px, py), (px, py + bh)),
            (&e.w2, (px + bw, py), (px + bw, py + bh)),
        ] {
            if on.is_some() {
                p.line(a, b, 2.4, INK, None);
            }
        }
        if part.grain != PartGrain::Any && bw.min(bh) > 9.0 {
            let across = part.grain == PartGrain::Width;
            grain_arrow(p, px + bw / 2.0, py + bh / 2.0, (if across { bh } else { bw }) * 0.55, across);
        }
    }
}

fn write(pages: Vec<Page>, title: &str) -> Result<Vec<u8>, String> {
    let bad = "The page size is not valid.";
    let paint = |c: Rgb| rgb::Color::new(c.0, c.1, c.2).into();
    let fill = |c: Rgb| Some(Fill { paint: paint(c), opacity: NormalizedF32::ONE, rule: Default::default() });
    let mut doc = krilla::Document::new();
    doc.set_metadata(krilla::metadata::Metadata::new().title(title.to_owned()).creator("Kerfline".into()));
    for page in pages {
        let mut out = doc.start_page_with(PageSettings::from_wh(page.w, page.h).ok_or(bad)?);
        let mut s = out.surface();
        for op in page.ops {
            match op {
                Op::Text(x, y, size, c, g, up) => {
                    s.set_stroke(None);
                    s.set_fill(fill(c));
                    let mut at = 0.0;
                    if up {
                        s.push_transform(&Transform::from_row(0.0, -1.0, 1.0, 0.0, x, y));
                    } else {
                        s.push_transform(&Transform::from_translate(x, y));
                    }
                    for run in g.runs {
                        if let Some(sub) = text::subsets(g.font).get(run.sub) {
                            s.draw_glyphs(Point::from_xy(at, 0.0), &run.glyphs, sub.font.clone(), &run.text, size, false);
                        }
                        at += run.width * size;
                    }
                    s.pop();
                }
                Op::Rect(x, y, w, h, c) => {
                    let mut b = PathBuilder::new();
                    if let Some(r) = Rect::from_xywh(x, y, w, h) {
                        b.push_rect(r);
                    }
                    if let Some(path) = b.finish() {
                        s.set_stroke(None);
                        s.set_fill(fill(c));
                        s.draw_path(&path);
                    }
                }
                Op::Frame(x, y, w, h, width, c) => {
                    let mut b = PathBuilder::new();
                    if let Some(r) = Rect::from_xywh(x, y, w, h) {
                        b.push_rect(r);
                    }
                    if let Some(path) = b.finish() {
                        s.set_fill(None);
                        s.set_stroke(Some(Stroke { paint: paint(c), width, ..Default::default() }));
                        s.draw_path(&path);
                    }
                }
                Op::Line { from, to, width, colour, dash } => {
                    let mut b = PathBuilder::new();
                    b.move_to(from.0, from.1);
                    b.line_to(to.0, to.1);
                    if let Some(path) = b.finish() {
                        let dash = dash.map(|d| StrokeDash { array: d.to_vec(), offset: 0.0 });
                        s.set_fill(None);
                        s.set_stroke(Some(Stroke { paint: paint(colour), width, dash, ..Default::default() }));
                        s.draw_path(&path);
                    }
                }
                Op::Dot(x, y, r, c) => {
                    let k = r * 0.5523;
                    let mut b = PathBuilder::new();
                    b.move_to(x + r, y);
                    b.cubic_to(x + r, y + k, x + k, y + r, x, y + r);
                    b.cubic_to(x - k, y + r, x - r, y + k, x - r, y);
                    b.cubic_to(x - r, y - k, x - k, y - r, x, y - r);
                    b.cubic_to(x + k, y - r, x + r, y - k, x + r, y);
                    b.close();
                    if let Some(path) = b.finish() {
                        s.set_stroke(None);
                        s.set_fill(fill(c));
                        s.draw_path(&path);
                    }
                }
            }
        }
        s.finish();
        out.finish();
    }
    doc.finish().map_err(|_| "The PDF could not be made. Try again with fewer pages.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_that_is_too_long_is_shortened() {
        let t = fit(F::Sans, 10.0, "A very long name for a small part", 60.0);
        assert!(t.ends_with('…') && width(F::Sans, 10.0, &t) <= 60.0);
        assert_eq!(fit(F::Sans, 10.0, "A", 0.1), "");
    }

    #[test]
    fn labels_stay_on_their_paper() {
        for l in &LABELS {
            let right = l.from.0 + (l.grid.0 - 1) as f32 * l.step.0 + l.size.0;
            let bottom = l.from.1 + (l.grid.1 - 1) as f32 * l.step.1 + l.size.1;
            assert!(right <= l.page.0 + 0.01 && bottom <= l.page.1 + 0.01, "{}", l.id);
        }
    }
}
