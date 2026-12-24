// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! From a job to a cutting plan and back to things a person can saw.

use crate::model::*;
use crate::solve::{self, Bin, Budget, Dir, Item, Problem, Tree, What};
use crate::units::Nm;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::AtomicBool;

/// A rectangle on a sheet. `x` runs along the length, `y` along the width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
pub struct Rect {
    pub x: Nm,
    pub y: Nm,
    pub l: Nm,
    pub w: Nm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    /// The saw runs across the width, at a place along the length.
    Across,
    /// The saw runs along the length, at a place along the width.
    Along,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Cut {
    pub trim: bool,
    pub axis: Axis,
    /// Where the blade starts on the sheet. It takes one kerf from here.
    pub at: Nm,
    /// The piece on the saw.
    pub piece: Rect,
    /// Fence setting: size of the piece that comes off.
    pub fence: Nm,
    /// Parts that are finished by this cut, as places in `placed`.
    pub frees: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Placed {
    pub part_id: String,
    /// Third of four, counted over the whole plan.
    pub copy: u32,
    pub rect: Rect,
    /// The part's length lies across the sheet.
    pub turned: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Left {
    pub rect: Rect,
    /// Big enough to go back on the rack.
    pub keep: bool,
}

/// A piece that was lying on the bench and is sawn again in place of a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    /// Place of the sheet it was sawn from, in the same material.
    pub sheet: u32,
    /// Number to write on it.
    pub tag: String,
    /// Raw edges it still has.
    pub trim: Trim,
}

/// A piece that went on to be sawn again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Moved {
    pub rect: Rect,
    /// `stock_id` of the sheet it became.
    pub id: String,
    /// What is still good of it.
    pub length: Nm,
    pub width: Nm,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Sheet {
    /// Size or offcut it is cut from.
    pub stock_id: String,
    /// Tag of the offcut, or empty for a new sheet.
    pub offcut: String,
    pub length: Nm,
    pub width: Nm,
    pub cost: i64,
    pub placed: Vec<Placed>,
    pub left: Vec<Left>,
    pub cuts: Vec<Cut>,
    /// Set when this is not a sheet from the shelf but a piece from the bench.
    pub piece: Option<Piece>,
    /// Cutting stopped here, and the rest was planned anew.
    pub closed: bool,
    pub moved: Vec<Moved>,
    /// Spoiled wood.
    pub ruined: Vec<Rect>,
}

impl Sheet {
    /// Comes off the shelf, and not from the rack or the bench.
    pub fn fresh(&self) -> bool {
        self.offcut.is_empty() && self.piece.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Unplaced {
    pub part_id: String,
    pub qty: u32,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MaterialPlan {
    /// As it was when the plan was made.
    pub material: Material,
    pub sheets: Vec<Sheet>,
    pub unplaced: Vec<Unplaced>,
    /// Nothing can use less stock.
    pub proven: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub options: Options,
    /// The parts as they were, so that later edits do not disturb a plan being cut.
    pub parts: Vec<Part>,
    pub tapes: Vec<Tape>,
    pub materials: Vec<MaterialPlan>,
    pub made_at: String,
    pub rounds: u64,
}

pub struct Request<'a> {
    pub job: &'a Job,
    pub materials: &'a [Material],
    pub offcuts: &'a [Offcut],
    pub tapes: &'a [Tape],
}

/// A piece on the bench that may be sawn again.
#[derive(Clone, Debug, Default)]
pub(crate) struct Loose {
    pub id: String,
    pub length: Nm,
    pub width: Nm,
    pub piece: Piece,
}

/// Stock besides the shelf and the rack, and what is already gone from those.
#[derive(Default)]
pub(crate) struct Bench {
    pub loose: Vec<Loose>,
    pub used: std::collections::HashMap<String, u32>,
}

/// One bin, and the sheet it stands for.
struct Stock {
    id: String,
    tag: String,
    l: Nm,
    w: Nm,
    cost: i64,
    trim: Trim,
    piece: Option<Piece>,
}

/// What the search needs to know about one material, with the way back to the job.
struct Setup {
    problem: Problem,
    /// The stock behind each bin.
    stock: Vec<Stock>,
    /// Part index for each item.
    parts: Vec<usize>,
    unplaced: Vec<Unplaced>,
}

/// Sheets that are not limited in number.
fn setup(r: &Request, m: &Material, bench: &Bench) -> Setup {
    let k = m.kerf;
    let linear = m.kind == Kind::Length;
    let o = r.job.options;
    let mut stock = vec![];
    let mut bins = vec![];
    let mut add = |s: Stock, qty: Option<u32>| {
        let Stock { l, w, trim, cost, .. } = s;
        let (ty, tx) = (if linear { 0 } else { trim.top + trim.bottom }, trim.left + trim.right);
        if qty == Some(0) || l - tx <= 0 || w - ty <= 0 {
            return;
        }
        let area = l as i128 * w as i128;
        // The second figure only decides between plans that are equal in the first.
        let big = 1i128 << 74;
        let weight = match o.objective {
            // Wood on the bench is paid for. Free, it is used up before a new sheet is
            // cut into, and the leftover of that sheet stays large.
            _ if s.piece.is_some() => 0,
            Objective::Waste => area,
            Objective::Sheets | Objective::Easy => {
                if s.tag.is_empty() { big + area } else { area }
            }
            Objective::Cost => cost as i128 * (1i128 << 64) + area,
        };
        bins.push(Bin { w: l - tx + k, h: w - ty + k, qty, weight, free: s.piece.is_some() });
        stock.push(s);
    };
    let shelf = |id: &str, tag: &str, l: Nm, w: Nm, cost: i64| Stock {
        id: id.into(),
        tag: tag.into(),
        l,
        w: if linear { 1 } else { w },
        cost,
        trim: m.trim,
        piece: None,
    };
    let gone = |id: &str| bench.used.get(id).copied().unwrap_or(0);
    for s in &m.sizes {
        let qty = if s.buy { None } else { Some(s.on_hand.saturating_sub(gone(&s.id))) };
        add(shelf(&s.id, "", s.length, s.width, s.cost), qty);
    }
    for b in &bench.loose {
        let trim = b.piece.trim;
        add(Stock { trim, piece: Some(b.piece.clone()), ..shelf(&b.id, "", b.length, b.width, 0) }, Some(1));
    }
    if o.use_offcuts {
        for c in r.offcuts.iter().filter(|c| c.material_id == m.id && gone(&c.id) == 0) {
            // Trimmed edges are already straight on most offcuts, but a clean edge is safer.
            add(shelf(&c.id, if c.tag.is_empty() { "?" } else { &c.tag }, c.length, c.width, 0), Some(1));
        }
    }
    let first = if linear {
        None
    } else {
        match o.first_cut {
            FirstCut::Either => None,
            FirstCut::Along => Some(Dir::Y),
            FirstCut::Across => Some(Dir::X),
        }
    };
    let levels = if o.objective == Objective::Easy { 3 } else { 99 };
    let mut out = Setup {
        problem: Problem { bins, items: vec![], kerf: k, first, levels },
        stock,
        parts: vec![],
        unplaced: vec![],
    };
    for (n, p) in r.job.parts.iter().enumerate() {
        if p.material_id != m.id || p.qty == 0 {
            continue;
        }
        let (l, w) = cut_size(p, r.tapes, o.deduct_tape && !linear);
        let w = if linear { 1 } else { w };
        let mut refuse = |reason: &str| {
            out.unplaced.push(Unplaced { part_id: p.id.clone(), qty: p.qty, reason: reason.into() });
        };
        if p.length <= 0 || (!linear && p.width <= 0) {
            refuse(if linear { "Enter its length." } else { "Enter its length and width." });
            continue;
        }
        if l <= 0 || w <= 0 {
            refuse("It has no size left once the tape is taken off.");
            continue;
        }
        let free = m.grain == SheetGrain::None || p.grain == PartGrain::Any;
        let (upright, turned) = if linear {
            (true, false)
        } else if free {
            (true, l != w)
        } else {
            let lengthwise = (p.grain == PartGrain::Length) == (m.grain == SheetGrain::Length);
            (lengthwise, !lengthwise)
        };
        let item = Item { w: l + k, h: w + k, qty: p.qty, upright, turned };
        let room = |up: bool, over: bool, rule: bool| {
            out.problem.bins.iter().any(|b| {
                let ok = |w: Nm, h: Nm| {
                    w <= b.w
                        && h <= b.h
                        && (!rule
                            || b.free
                            || match first {
                                // A part as long as the sheet cannot start with a crosscut, and so on.
                                Some(Dir::X) => w < b.w || h == b.h,
                                Some(Dir::Y) => h < b.h || w == b.w,
                                None => true,
                            })
                };
                (up && ok(item.w, item.h)) || (over && ok(item.h, item.w))
            })
        };
        if out.problem.bins.is_empty() {
            refuse("There is no stock of this material. Add a sheet size or put some on hand.");
        } else if room(item.upright, item.turned, true) {
            out.problem.items.push(item);
            out.parts.push(n);
        } else if !linear && !free && room(true, true, false) {
            refuse("It is too long for the stock in the direction of the grain.");
        } else if room(item.upright, item.turned, false) {
            refuse("It cannot be made with this first cut. Choose “Either way” as the first cut.");
        } else {
            refuse("It is larger than every piece of stock, after trimming.");
        }
    }
    out
}

/// Problems whose parts are measured in whole units of their largest common divisor.
pub fn problems(r: &Request) -> Vec<Problem> {
    r.materials.iter().map(|m| setup(r, m, &Bench::default()).problem).collect()
}

/// The plan of one material, and how many layouts were tried.
pub(crate) fn one(
    r: &Request,
    m: &Material,
    bench: &Bench,
    budget: Budget,
    cancel: &AtomicBool,
    seen: &(dyn Fn(f64, usize) + Sync),
) -> (MaterialPlan, u64) {
    let mut s = setup(r, m, bench);
    let found = solve::solve(&s.problem, budget, cancel, &|t, _, sheets| seen(t, sheets));
    let mut trees: Vec<&Tree> = found.trees.iter().collect();
    // Pieces from the bench first, then new sheets, fullest first; the one with the big leftover comes last.
    trees.sort_by_cached_key(|t| {
        let k = &s.stock[t.bin];
        (k.piece.is_none(), k.tag.is_empty(), std::cmp::Reverse(k.l as i128 * k.w as i128), biggest_hole(t))
    });
    let mut copies = vec![0u32; s.parts.len()];
    let sheets = trees
        .into_iter()
        .map(|t| {
            let k = &s.stock[t.bin];
            let mut sheet = Sheet {
                stock_id: k.id.clone(),
                offcut: k.tag.clone(),
                length: k.l,
                width: k.w,
                cost: k.cost,
                piece: k.piece.clone(),
                ..Default::default()
            };
            draw(t, m, k.trim, r, &s.parts, &mut copies, &mut sheet);
            sheet
        })
        .collect();
    let mut missing = vec![0u32; s.parts.len()];
    for i in &found.out {
        missing[*i as usize] += 1;
    }
    for (i, qty) in missing.into_iter().enumerate().filter(|m| m.1 > 0) {
        s.unplaced.push(Unplaced {
            part_id: r.job.parts[s.parts[i]].id.clone(),
            qty,
            reason: "The stock on hand is used up. Add more or allow buying.".into(),
        });
    }
    let proven = found.proven && s.unplaced.is_empty();
    (MaterialPlan { material: m.clone(), sheets, proven, unplaced: s.unplaced }, found.rounds)
}

/// Big enough to go back on the rack.
pub(crate) fn worth(m: &Material, l: Nm, w: Nm) -> bool {
    let (kl, kw) = (m.keep_length, m.keep_width);
    if m.kind == Kind::Length { l >= kl } else { (l >= kl && w >= kw) || (l >= kw && w >= kl) }
}

/// `seen(material, share of time, sheets)`.
pub fn make(
    r: &Request,
    budget: Budget,
    cancel: &AtomicBool,
    seen: &(dyn Fn(usize, f64, usize) + Sync),
) -> Plan {
    let mut materials = vec![];
    let mut rounds = 0;
    let used: Vec<&Material> =
        r.materials.iter().filter(|m| r.job.parts.iter().any(|p| p.material_id == m.id && p.qty > 0)).collect();
    for (n, m) in used.iter().enumerate() {
        let (mp, n) = one(r, m, &Bench::default(), budget, cancel, &|t, sheets| seen(n, t, sheets));
        rounds += n;
        materials.push(mp);
    }
    // Parts whose material was deleted.
    let known = |p: &Part| r.materials.iter().any(|m| m.id == p.material_id);
    let lost: Vec<Unplaced> = r
        .job
        .parts
        .iter()
        .filter(|p| p.qty > 0 && !known(p))
        .map(|p| Unplaced { part_id: p.id.clone(), qty: p.qty, reason: "Choose a material for it.".into() })
        .collect();
    if !lost.is_empty() {
        materials.push(MaterialPlan {
            material: Material { name: "No material".into(), ..Default::default() },
            sheets: vec![],
            unplaced: lost,
            proven: false,
        });
    }
    Plan {
        options: r.job.options,
        parts: r.job.parts.clone(),
        tapes: r.tapes.to_vec(),
        materials,
        made_at: String::new(),
        rounds,
    }
}

/// Smaller is better, for two plans of the same parts from the same stock.
pub fn rank(m: &MaterialPlan, o: Objective) -> (u32, i128, i128, i128, usize) {
    let missing = m.unplaced.iter().map(|u| u.qty).sum();
    let area = m.sheets.iter().filter(|s| s.piece.is_none()).map(|s| s.length as i128 * s.width as i128).sum();
    let fresh = m.sheets.iter().filter(|s| s.fresh()).count() as i128;
    let first = match o {
        Objective::Waste => area,
        Objective::Sheets | Objective::Easy => fresh,
        Objective::Cost => m.sheets.iter().map(|s| s.cost as i128).sum(),
    };
    let left = m.sheets.iter().flat_map(|s| &s.left).map(|l| l.rect.l as i128 * l.rect.w as i128).max();
    (missing, first, area, -left.unwrap_or(0), m.sheets.iter().map(|s| s.cuts.len()).sum())
}

fn biggest_hole(t: &Tree) -> i128 {
    let mut stack = vec![0];
    let mut most = 0;
    while let Some(i) = stack.pop() {
        let n = t.node(i);
        if n.what == What::Empty {
            most = most.max(n.w as i128 * n.h as i128);
        }
        stack.extend(t.kids(i));
    }
    most
}

/// Turn a tree into parts, leftovers and saw cuts in the order they are made.
fn draw(t: &Tree, m: &Material, edge: Trim, r: &Request, parts: &[usize], copies: &mut [u32], out: &mut Sheet) {
    let k = m.kerf;
    let linear = m.kind == Kind::Length;
    let mut whole = Rect { x: 0, y: 0, l: out.length, w: out.width };
    let mut trim = |out: &mut Sheet, axis: Axis, near: bool, by: Nm| {
        if by <= 0 {
            return;
        }
        let piece = whole;
        let at = match (axis, near) {
            (Axis::Across, true) => {
                whole.x += by;
                whole.l -= by;
                whole.x - k
            }
            (Axis::Across, false) => {
                whole.l -= by;
                whole.x + whole.l
            }
            (Axis::Along, true) => {
                whole.y += by;
                whole.w -= by;
                whole.y - k
            }
            (Axis::Along, false) => {
                whole.w -= by;
                whole.y + whole.w
            }
        };
        out.cuts.push(Cut { trim: true, axis, at, piece, fence: by, frees: vec![] });
    };
    if !linear {
        trim(out, Axis::Along, true, edge.top);
        trim(out, Axis::Along, false, edge.bottom);
    }
    trim(out, Axis::Across, true, edge.left);
    trim(out, Axis::Across, false, edge.right);
    let mut d = Draw { t, m, r, parts, copies, out };
    d.node(0, whole);
}

struct Draw<'a> {
    t: &'a Tree,
    m: &'a Material,
    r: &'a Request<'a>,
    parts: &'a [usize],
    copies: &'a mut [u32],
    out: &'a mut Sheet,
}

impl Draw<'_> {
    /// Handles one piece; returns the parts it holds if it is already finished.
    fn node(&mut self, i: u32, piece: Rect) -> Option<u32> {
        let k = self.m.kerf;
        match self.t.node(i).what {
            What::Empty => {
                if piece.l > 0 && piece.w > 0 {
                    let keep = worth(self.m, piece.l, piece.w);
                    self.out.left.push(Left { rect: piece, keep });
                }
                None
            }
            What::Item { item, turned } => {
                let item = item as usize;
                self.copies[item] += 1;
                self.out.placed.push(Placed {
                    part_id: self.r.job.parts[self.parts[item]].id.clone(),
                    copy: self.copies[item],
                    rect: piece,
                    turned,
                });
                Some(self.out.placed.len() as u32 - 1)
            }
            What::Split(d) => {
                let mut kids: Vec<u32> = self.t.kids(i).collect();
                let size = |i: u32| {
                    let n = self.t.node(i);
                    if d == Dir::X { n.w } else { n.h }
                };
                // Same fence settings one after the other, the leftover at the far end.
                kids.sort_by_key(|&i| {
                    let n = self.t.node(i);
                    let what = match n.what {
                        What::Empty => (2, 0),
                        What::Split(_) => (0, 0),
                        What::Item { item, .. } => (1, item),
                    };
                    (n.what == What::Empty, std::cmp::Reverse(size(i)), what)
                });
                let mut rest = piece;
                let mut pieces = vec![];
                let first = self.out.cuts.len();
                for (n, &kid) in kids.iter().enumerate() {
                    let real = size(kid) - k;
                    if n + 1 == kids.len() {
                        pieces.push(rest);
                        break;
                    }
                    let (axis, at) = if d == Dir::X {
                        (Axis::Across, rest.x + real)
                    } else {
                        (Axis::Along, rest.y + real)
                    };
                    self.out.cuts.push(Cut { trim: false, axis, at, piece: rest, fence: real, frees: vec![] });
                    let mut off = rest;
                    if d == Dir::X {
                        off.l = real;
                        rest.x += real + k;
                        rest.l -= real + k;
                    } else {
                        off.w = real;
                        rest.y += real + k;
                        rest.w -= real + k;
                    }
                    pieces.push(off);
                }
                let cuts = kids.len() - 1;
                for (n, (&kid, piece)) in kids.iter().zip(pieces).enumerate() {
                    if let Some(part) = self.node(kid, piece) {
                        self.out.cuts[first + n.min(cuts - 1)].frees.push(part);
                    }
                }
                None
            }
        }
    }
}

/// Parts laid out as given lie along the length: used by drawings and the checker's callers.
pub fn grain_runs_across(p: &Placed, part: &Part) -> bool {
    (part.grain == PartGrain::Width) != p.turned
}
