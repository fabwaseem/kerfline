// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The second pair of eyes. This file shares no code with the search: it takes the job
//! and the finished plan, saws every sheet on paper in the order given, and compares the
//! pieces that fall out with the parts that were asked for. A plan that does not pass is
//! never shown.

use crate::model::{Job, Kind, Material, Offcut, Part, PartGrain, SheetGrain, Tape, Trim};
use crate::plan::{Axis, Plan, Rect};
use std::collections::HashMap;

/// Pieces on the bench, exact to the nanometre.
struct Bench(Vec<Rect>);

impl Bench {
    /// One pass of the blade, edge to edge through one piece.
    fn saw(&mut self, piece: Rect, axis: Axis, at: i64, kerf: i64) -> Result<(), String> {
        let i = self
            .0
            .iter()
            .position(|p| *p == piece)
            .ok_or_else(|| format!("no piece {piece:?} is lying on the bench"))?;
        self.0.swap_remove(i);
        let (from, to) = match axis {
            Axis::Across => (piece.x, piece.x + piece.l),
            Axis::Along => (piece.y, piece.y + piece.w),
        };
        // The blade has to touch the wood.
        if at >= to || at + kerf < from || (kerf == 0 && at <= from) {
            return Err(format!("the cut at {at} misses the piece {piece:?}"));
        }
        for (a, b) in [(from, at), (at + kerf, to)] {
            if b > a {
                let mut r = piece;
                match axis {
                    Axis::Across => (r.x, r.l) = (a, b - a),
                    Axis::Along => (r.y, r.w) = (a, b - a),
                }
                self.0.push(r);
            }
        }
        Ok(())
    }
    fn take(&mut self, r: Rect) -> bool {
        match self.0.iter().position(|p| *p == r) {
            Some(i) => {
                self.0.swap_remove(i);
                true
            }
            None => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub sheets: usize,
    pub cuts: usize,
    pub parts: usize,
}

fn expected(p: &Part, tapes: &[Tape], deduct: bool) -> (i64, i64) {
    let mut size = (p.length, p.width);
    if deduct {
        for (edge, long) in [(&p.edges.l1, true), (&p.edges.l2, true), (&p.edges.w1, false), (&p.edges.w2, false)] {
            for t in tapes {
                if edge.as_deref() == Some(t.id.as_str()) {
                    if long {
                        size.1 -= t.thickness;
                    } else {
                        size.0 -= t.thickness;
                    }
                    break;
                }
            }
        }
    }
    size
}

/// Everything wrong with a plan, or what was checked.
pub fn check(job: &Job, materials: &[Material], offcuts: &[Offcut], tapes: &[Tape], plan: &Plan) -> Result<Report, Vec<String>> {
    let mut bad = vec![];
    let mut done = Report::default();
    let mut made: HashMap<&str, u32> = HashMap::new();
    let mut stock: HashMap<&str, u32> = HashMap::new();
    let parts: HashMap<&str, &Part> = job.parts.iter().map(|p| (p.id.as_str(), p)).collect();
    for mp in &plan.materials {
        let linear = mp.material.kind == Kind::Length;
        if mp.sheets.is_empty() {
            continue;
        }
        let Some(m) = materials.iter().find(|m| m.id == mp.material.id) else {
            bad.push(format!("material {} is unknown", mp.material.name));
            continue;
        };
        if *m != mp.material {
            bad.push(format!("{}: the plan was made for other settings", m.name));
        }
        // Raw edges still on each piece, followed from the sheet it was sawn from.
        let mut raw: Vec<Trim> = vec![];
        let mut onward: HashMap<&str, u32> = HashMap::new();
        for (n, s) in mp.sheets.iter().enumerate() {
            let at = format!("{}, sheet {}", m.name, n + 1);
            if s.piece.is_none() {
                *stock.entry(&s.stock_id).or_default() += 1;
            }
            let mut edge = m.trim;
            if let Some(p) = &s.piece {
                // It must be lying there, sawn from an earlier sheet, and be no larger than it was.
                let from = p.sheet as usize;
                let parent = mp.sheets[..n].get(from);
                let gone = parent.and_then(|q| q.moved.iter().find(|x| x.id == s.stock_id));
                let (Some(parent), Some(gone)) = (parent, gone) else {
                    bad.push(format!("{at}: nobody knows where this piece came from"));
                    raw.push(edge);
                    continue;
                };
                let (r, e) = (gone.rect, raw[from]);
                edge = Trim {
                    left: (e.left - r.x).max(0),
                    right: (r.x + r.l - (parent.length - e.right)).max(0),
                    top: if linear { 0 } else { (e.top - r.y).max(0) },
                    bottom: if linear { 0 } else { (r.y + r.w - (parent.width - e.bottom)).max(0) },
                };
                let fits = gone.length > 0 && gone.width > 0 && gone.length <= r.l && gone.width <= r.w;
                if !fits || edge != p.trim || !s.offcut.is_empty() || s.cost != 0 {
                    bad.push(format!("{at}: the piece is not the one that was put aside"));
                }
                *onward.entry(&s.stock_id).or_default() += 1;
            }
            raw.push(edge);            // The sheet must be one that exists, in its real size.
            let real = if let Some(p) = &s.piece {
                let from = mp.sheets.get(p.sheet as usize);
                from.and_then(|q| q.moved.iter().find(|x| x.id == s.stock_id)).map(|x| (x.length, x.width))
            } else if s.offcut.is_empty() {
                m.sizes.iter().find(|z| z.id == s.stock_id).map(|z| (z.length, z.width))
            } else {
                offcuts
                    .iter()
                    .find(|o| o.id == s.stock_id && o.material_id == m.id)
                    .map(|o| (o.length, o.width))
            };
            let real = real.map(|(l, w)| (l, if linear { 1 } else { w }));
            if real != Some((s.length, s.width)) {
                bad.push(format!("{at}: stock is {real:?}, the plan says {} by {}", s.length, s.width));
                continue;
            }
            let mut bench = Bench(vec![Rect { x: 0, y: 0, l: s.length, w: s.width }]);
            for (c, cut) in s.cuts.iter().enumerate() {
                if let Err(e) = bench.saw(cut.piece, cut.axis, cut.at, m.kerf) {
                    bad.push(format!("{at}, cut {}: {e}", c + 1));
                }
                done.cuts += 1;
            }
            for p in &s.placed {
                done.parts += 1;
                *made.entry(&p.part_id).or_default() += 1;
                let Some(part) = parts.get(p.part_id.as_str()) else {
                    bad.push(format!("{at}: part {} is not in the job", p.part_id));
                    continue;
                };
                if part.material_id != m.id {
                    bad.push(format!("{at}: {} is of another material", part.label));
                }
                let (l, w) = expected(part, tapes, job.options.deduct_tape && !linear);
                let w = if linear { 1 } else { w };
                let lies = if p.turned { (p.rect.w, p.rect.l) } else { (p.rect.l, p.rect.w) };
                if lies != (l, w) {
                    bad.push(format!("{at}: {} is {lies:?} instead of {l} by {w}", part.label));
                }
                if !linear && m.grain != SheetGrain::None && part.grain != PartGrain::Any {
                    // Along which sheet direction does the grain side of the part lie?
                    let along_sheet_length = (part.grain == PartGrain::Length) ^ p.turned;
                    if along_sheet_length != (m.grain == SheetGrain::Length) {
                        bad.push(format!("{at}: the grain of {} runs the wrong way", part.label));
                    }
                }
                let r = p.rect;
                let inside = r.x >= edge.left
                    && r.x + r.l <= s.length - edge.right
                    && (linear || (r.y >= edge.top && r.y + r.w <= s.width - edge.bottom));
                if !inside {
                    bad.push(format!("{at}: {} reaches into the trimmed edge", part.label));
                }
                if !bench.take(r) {
                    bad.push(format!("{at}: no cut leaves {} at {r:?}", part.label));
                }
            }
            for l in &s.left {
                if !bench.take(l.rect) {
                    bad.push(format!("{at}: no cut leaves the leftover {:?}", l.rect));
                }
            }
            for x in s.moved.iter().map(|x| x.rect).chain(s.ruined.iter().copied()) {
                if !bench.take(x) {
                    bad.push(format!("{at}: no cut leaves the piece put aside {x:?}"));
                }
            }
            // What is still on the bench can only be strips from trimming.
            for r in &bench.0 {
                let strip = r.x + r.l <= edge.left
                    || r.x >= s.length - edge.right
                    || (!linear && (r.y + r.w <= edge.top || r.y >= s.width - edge.bottom));
                if !strip {
                    bad.push(format!("{at}: the piece {r:?} is not accounted for"));
                }
            }
            if !linear && !s.placed.is_empty() && s.piece.is_none() && !s.closed {
                let first = s.cuts.iter().find(|c| !c.trim).map(|c| c.axis);
                let wrong = match job.options.first_cut {
                    crate::model::FirstCut::Either => None,
                    crate::model::FirstCut::Along => Some(Axis::Across),
                    crate::model::FirstCut::Across => Some(Axis::Along),
                };
                if first.is_some() && first == wrong {
                    bad.push(format!("{at}: the first cut goes the wrong way"));
                }
            }
            done.sheets += 1;
        }
        for x in mp.sheets.iter().flat_map(|s| &s.moved) {
            if onward.remove(x.id.as_str()) != Some(1) {
                bad.push(format!("{}: a piece put aside is not sawn exactly once", m.name));
            }
        }
        for z in m.sizes.iter().filter(|z| !z.buy) {
            if stock.get(z.id.as_str()).is_some_and(|n| *n > z.on_hand) {
                bad.push(format!("{}: more sheets of {} are used than there are", m.name, z.name));
            }
        }
    }
    for o in offcuts {
        if stock.get(o.id.as_str()).is_some_and(|n| *n > 1) {
            bad.push(format!("offcut {} is used twice", o.tag));
        }
    }
    for u in plan.materials.iter().flat_map(|m| &m.unplaced) {
        *made.entry(&u.part_id).or_default() += u.qty;
    }
    for p in &job.parts {
        let n = made.get(p.id.as_str()).copied().unwrap_or(0);
        if n != p.qty {
            bad.push(format!("{}: {n} of {} are accounted for", p.label, p.qty));
        }
    }
    if bad.is_empty() { Ok(done) } else { Err(bad) }
}
