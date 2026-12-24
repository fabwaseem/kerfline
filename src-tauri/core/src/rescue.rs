// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! When a cut goes wrong, a part is spoiled or the job changes with the saw already
//! running: work out what is really lying on the bench, keep every good part, and plan
//! what is still missing from those pieces before a new sheet is touched.

use crate::model::*;
use crate::plan::{Axis, Bench, Cut, Left, Loose, MaterialPlan, Moved, Piece, Placed, Plan, Rect, Request, Sheet, one, worth};
use crate::solve::Budget;
use crate::units::Nm;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::AtomicBool;

/// Cuts made on each sheet, by `material id/sheet number`.
pub type Progress = BTreeMap<String, u32>;

pub fn key(material: &str, sheet: usize) -> String {
    format!("{material}/{}", sheet + 1)
}

/// The last cut made on a sheet went to another place than planned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Wrong {
    pub material: String,
    pub sheet: u32,
    /// Size that really came off at the fence.
    pub fence: Nm,
}

/// What became of one piece.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub material: String,
    pub sheet: u32,
    pub rect: Rect,
    /// What is still good of it; nothing at all if either is 0.
    pub length: Nm,
    pub width: Nm,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Trouble {
    pub wrong: Option<Wrong>,
    pub marks: Vec<Mark>,
}

/// One piece on the bench.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Lying {
    pub material: String,
    pub sheet: u32,
    pub rect: Rect,
    /// The finished part it is, as a place in `placed`.
    pub part: Option<u32>,
    /// More cuts are planned on it.
    pub busy: bool,
}

/// How to go on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Rescue {
    pub plan: Plan,
    pub progress: Progress,
    /// Parts that were finished and have to be made again.
    pub again: u32,
    /// Pieces from the bench that are sawn again.
    pub pieces: u32,
    /// New sheets and money, compared with the plan before. Less than zero is a saving.
    pub sheets: i32,
    pub cost: i64,
    /// Parts that find no wood.
    pub missing: u32,
    /// Sheets not begun yet that are cut in another way than before.
    pub changed: u32,
    /// Material and place of the first sheet to go on with.
    pub next: Option<(u32, u32)>,
}

/// Saw the first `n` cuts on paper, the last one where it really went.
fn saw(s: &Sheet, n: usize, kerf: Nm, wrong: Option<Nm>) -> Result<(Vec<Cut>, Vec<Rect>), String> {
    let mut lying = vec![Rect { x: 0, y: 0, l: s.length, w: s.width }];
    let mut cuts = s.cuts[..n].to_vec();
    for (i, c) in cuts.iter_mut().enumerate() {
        let at = lying.iter().position(|r| *r == c.piece).ok_or("The plan does not match its own cuts. Plan the job again.")?;
        let p = lying.swap_remove(at);
        let (from, size) = if c.axis == Axis::Across { (p.x, p.l) } else { (p.y, p.w) };
        if let Some(f) = wrong.filter(|_| i + 1 == n) {
            if f <= 0 || f >= size {
                return Err("That measure is not on this piece. Measure the piece that came off at the fence.".into());
            }
            // Trimming measures from the edge that is taken off.
            c.at = match (c.trim, c.at < from + size / 2) {
                (true, true) => from + f - kerf,
                (true, false) => from + size - f,
                _ => from + f,
            };
            c.fence = f;
            c.frees.clear();
        }
        for (a, b) in [(from, c.at), (c.at + kerf, from + size)] {
            if b > a {
                let mut r = p;
                if c.axis == Axis::Across {
                    (r.x, r.l) = (a, b - a);
                } else {
                    (r.y, r.w) = (a, b - a);
                }
                lying.push(r);
            }
        }
    }
    // Pieces that went on already cannot change their size any more.
    if s.moved.iter().map(|x| &x.rect).chain(&s.ruined).any(|x| !lying.contains(x)) {
        return Err(SETTLED.into());
    }
    Ok((cuts, lying))
}

/// Said when the last cut was made before the plan was last changed.
pub const SETTLED: &str = "The pieces of that cut are already part of the new plan. Mark the pieces themselves instead.";

/// Everything on the bench. Pieces that went on or were thrown away are not there any more.
pub fn bench(plan: &Plan, progress: &Progress, wrong: Option<&Wrong>) -> Result<Vec<Lying>, String> {
    let mut out = vec![];
    for mp in &plan.materials {
        for (n, s) in mp.sheets.iter().enumerate() {
            let done = made(mp, n, progress);
            if done == 0 && !touched(s) {
                continue;
            }
            let wrong = wrong.filter(|w| w.material == mp.material.id && w.sheet as usize == n);
            let (_, lying) = saw(s, done, mp.material.kerf, wrong.map(|w| w.fence))?;
            for rect in lying {
                if s.moved.iter().any(|x| x.rect == rect) || s.ruined.contains(&rect) {
                    continue;
                }
                out.push(Lying {
                    material: mp.material.id.clone(),
                    sheet: n as u32,
                    rect,
                    part: s.placed.iter().position(|p| p.rect == rect).map(|i| i as u32),
                    busy: s.cuts[done..].iter().any(|c| c.piece == rect),
                });
            }
        }
    }
    Ok(out)
}

/// Something happened to it besides ticked cuts.
fn touched(s: &Sheet) -> bool {
    s.closed || !s.moved.is_empty() || !s.ruined.is_empty()
}

fn made(mp: &MaterialPlan, n: usize, progress: &Progress) -> usize {
    let s = &mp.sheets[n];
    if s.closed {
        return s.cuts.len();
    }
    progress.get(&key(&mp.material.id, n)).map_or(0, |d| *d as usize).min(s.cuts.len())
}

/// How many of each part are still to be made.
struct Want<'a> {
    r: &'a Request<'a>,
    m: &'a Material,
    left: HashMap<&'a str, u32>,
}

impl Want<'_> {
    /// Is this the size and the grain the job asks for today?
    fn right(&self, p: &Placed) -> bool {
        let Some(q) = self.r.job.parts.iter().find(|q| q.id == p.part_id && q.material_id == self.m.id) else {
            return false;
        };
        let linear = self.m.kind == Kind::Length;
        let (l, w) = cut_size(q, self.r.tapes, self.r.job.options.deduct_tape && !linear);
        let w = if linear { 1 } else { w };
        let lies = if p.turned { (p.rect.w, p.rect.l) } else { (p.rect.l, p.rect.w) };
        let along = (q.grain == PartGrain::Length) ^ p.turned;
        let grain = linear
            || self.m.grain == SheetGrain::None
            || q.grain == PartGrain::Any
            || along == (self.m.grain == SheetGrain::Length);
        lies == (l, w) && grain
    }
    /// Take one off the list if it is right and still wanted.
    fn take(&mut self, p: &Placed) -> bool {
        if !self.right(p) {
            return false;
        }
        match self.left.get_mut(p.part_id.as_str()) {
            Some(n) if *n > 0 => {
                *n -= 1;
                true
            }
            _ => false,
        }
    }
    /// All of them or none.
    fn take_all<'p>(&mut self, all: impl Iterator<Item = &'p Placed>) -> bool {
        let before = self.left.clone();
        let mut all = all;
        if all.all(|p| self.take(p)) {
            return true;
        }
        self.left = before;
        false
    }
}

/// Wood that can be sawn again, before it is known whether it will be.
struct Free {
    from: usize,
    rect: Rect,
    length: Nm,
    width: Nm,
}

/// Plan what is missing. With `anew` every sheet not begun is planned again as well;
/// without it, sheets stay as they are wherever they still make sense.
#[allow(clippy::too_many_arguments)]
pub fn rescue(
    r: &Request,
    old: &Plan,
    progress: &Progress,
    trouble: &Trouble,
    anew: bool,
    budget: Budget,
    cancel: &AtomicBool,
    seen: &(dyn Fn(f64, &str, usize) + Sync),
) -> Result<Rescue, String> {
    let mut out = Rescue {
        plan: Plan { options: r.job.options, parts: r.job.parts.clone(), tapes: r.tapes.to_vec(), materials: vec![], ..old.clone() },
        progress: Progress::new(),
        again: 0,
        pieces: 0,
        sheets: 0,
        cost: 0,
        missing: 0,
        changed: 0,
        next: None,
    };
    // Materials in the order of the plan, then those that are new in the job.
    let mut order: Vec<&str> = old.materials.iter().map(|m| m.material.id.as_str()).filter(|i| !i.is_empty()).collect();
    for m in r.materials.iter().filter(|m| r.job.parts.iter().any(|p| p.material_id == m.id && p.qty > 0)) {
        if !order.contains(&m.id.as_str()) {
            order.push(&m.id);
        }
    }
    let hit: Vec<bool> = order.iter().map(|id| concerned(r, old, id, trouble)).collect();
    // Nothing wrong at all: the user wants the rest looked at again.
    let all = !hit.contains(&true);
    let work = hit.iter().filter(|h| **h || all).count().max(1) as f64;
    let mut at = 0.0;
    let blank = MaterialPlan { material: Material::default(), sheets: vec![], unplaced: vec![], proven: false };
    for (id, hit) in order.into_iter().zip(hit) {
        let mp = old.materials.iter().find(|m| m.material.id == id).unwrap_or(&blank);
        let place = out.plan.materials.len() as u32;
        if !hit && !all {
            for n in 0..mp.sheets.len() {
                let done = made(mp, n, progress);
                if done > 0 {
                    out.progress.insert(key(id, n), done as u32);
                }
            }
            out.missing += mp.unplaced.iter().map(|u| u.qty).sum::<u32>();
            out.plan.materials.push(mp.clone());
            continue;
        }
        let Some(m) = r.materials.iter().find(|m| m.id == id) else {
            return Err(format!("{} is no longer in the stock room. Bring it back first.", mp.material.name));
        };
        let o = &mp.material;
        if !mp.sheets.is_empty() && (o.kerf, o.trim, o.kind, o.grain) != (m.kerf, m.trim, m.kind, m.grain) {
            return Err(format!(
                "The saw cut, trim or grain of {} was changed after cutting began. Set it back in the stock room first.",
                m.name
            ));
        }
        let new = material(r, m, mp, progress, trouble, anew, &mut out, budget, cancel, &|t, n| {
            seen((at + t.clamp(0.0, 1.0)) / work, &m.name, n);
        })?;
        at += 1.0;
        out.missing += new.unplaced.iter().map(|u| u.qty).sum::<u32>();
        if out.next.is_none() {
            let open = (0..new.sheets.len()).find(|n| {
                let s = &new.sheets[*n];
                !s.closed && out.progress.get(&key(id, *n)).map_or(0, |d| *d as usize) < s.cuts.len()
            });
            // Pieces from the bench go before sheets from the shelf.
            let piece = (0..new.sheets.len()).find(|n| {
                let s = &new.sheets[*n];
                s.piece.is_some() && !out.progress.contains_key(&key(id, *n)) && !s.cuts.is_empty() && !s.closed
            });
            out.next = piece.or(open).map(|n| (place, n as u32));
        }
        out.plan.materials.push(new);
    }
    // Parts without a known material keep their note.
    let lost: Vec<_> = r
        .job
        .parts
        .iter()
        .filter(|p| p.qty > 0 && !r.materials.iter().any(|m| m.id == p.material_id))
        .map(|p| crate::plan::Unplaced { part_id: p.id.clone(), qty: p.qty, reason: "Choose a material for it.".into() })
        .collect();
    if !lost.is_empty() {
        out.missing += lost.iter().map(|u| u.qty).sum::<u32>();
        out.plan.materials.push(MaterialPlan {
            material: Material { name: "No material".into(), ..Default::default() },
            sheets: vec![],
            unplaced: lost,
            proven: false,
        });
    }
    let sum = |p: &Plan| {
        let s: Vec<&Sheet> = p.materials.iter().flat_map(|m| &m.sheets).collect();
        (s.iter().filter(|s| s.fresh()).count() as i32, s.iter().map(|s| s.cost).sum::<i64>())
    };
    let (before, after) = (sum(old), sum(&out.plan));
    out.sheets = after.0 - before.0;
    out.cost = after.1 - before.1;
    Ok(out)
}

/// Does anything in this material need another look?
fn concerned(r: &Request, old: &Plan, id: &str, t: &Trouble) -> bool {
    if t.wrong.iter().any(|w| w.material == id) || t.marks.iter().any(|m| m.material == id) {
        return true;
    }
    let Some(mp) = old.materials.iter().find(|m| m.material.id == id) else { return true };
    let Some(m) = r.materials.iter().find(|m| m.id == id) else { return false };
    let mut w = wanted(r, m);
    !mp.unplaced.is_empty() || !w.take_all(mp.sheets.iter().flat_map(|s| &s.placed)) || w.left.values().any(|n| *n > 0) || *m != mp.material
}

fn wanted<'a>(r: &'a Request, m: &'a Material) -> Want<'a> {
    let left = r.job.parts.iter().filter(|p| p.material_id == m.id).map(|p| (p.id.as_str(), p.qty)).collect();
    Want { r, m, left }
}

#[allow(clippy::too_many_arguments)]
fn material(
    r: &Request,
    m: &Material,
    mp: &MaterialPlan,
    progress: &Progress,
    trouble: &Trouble,
    anew: bool,
    out: &mut Rescue,
    budget: Budget,
    cancel: &AtomicBool,
    seen: &(dyn Fn(f64, usize) + Sync),
) -> Result<MaterialPlan, String> {
    let mut want = wanted(r, m);
    let marks: Vec<&Mark> = trouble.marks.iter().filter(|x| x.material == m.id).collect();
    let mark = |n: usize, rect: Rect| marks.iter().find(|x| x.sheet as usize == n && x.rect == rect).copied();
    let wrong = |n: usize| trouble.wrong.as_ref().filter(|w| w.material == m.id && w.sheet as usize == n);

    // What lies there from each sheet that was begun.
    struct Begun {
        cuts: Vec<Cut>,
        lying: Vec<Rect>,
        good: Vec<usize>,
        open: bool,
    }
    let mut begun: Vec<Option<Begun>> = vec![];
    for (n, s) in mp.sheets.iter().enumerate() {
        let done = made(mp, n, progress);
        let marked = marks.iter().any(|x| x.sheet as usize == n);
        begun.push(if done > 0 || touched(s) || marked {
            if s.closed && wrong(n).is_some() {
                return Err("No more cuts are made on that sheet. Mark its pieces instead.".into());
            }
            if done == 0 && wrong(n).is_some() {
                return Err("Tick the cut first, then say where it went.".into());
            }
            let (cuts, lying) = saw(s, done, m.kerf, wrong(n).map(|w| w.fence))?;
            Some(Begun { cuts, lying, good: vec![], open: false })
        } else {
            None
        });
    }
    for x in &marks {
        let there = begun.get(x.sheet as usize).and_then(|b| b.as_ref()).is_some_and(|b| b.lying.contains(&x.rect));
        if !there || x.length > x.rect.l || x.width > x.rect.w {
            return Err("One of the pieces is not on the bench as described. Look at them again.".into());
        }
    }
    // Good parts are kept, whatever happens around them.
    for (n, b) in begun.iter_mut().enumerate() {
        let Some(b) = b else { continue };
        for (i, p) in mp.sheets[n].placed.iter().enumerate() {
            if !b.lying.contains(&p.rect) {
                continue;
            }
            if mark(n, p.rect).is_none() && want.take(p) {
                b.good.push(i);
            } else if mark(n, p.rect).is_some() {
                out.again += 1;
            }
        }
    }
    // Sheets on the saw go on as planned if nothing on them was touched.
    let mut keep: Vec<bool> = begun.iter().map(|b| b.is_some()).collect();
    for (n, s) in mp.sheets.iter().enumerate() {
        let Some(b) = &mut begun[n] else { continue };
        let rest = &s.cuts[b.cuts.len()..];
        if s.closed || rest.is_empty() && wrong(n).is_none() {
            continue;
        }
        let busy = marks.iter().any(|x| x.sheet as usize == n && rest.iter().any(|c| c.piece == x.rect));
        let to_come = s.placed.iter().filter(|p| !b.lying.contains(&p.rect));
        b.open = !anew && wrong(n).is_none() && !busy && want.take_all(to_come);
    }
    if !anew {
        for (n, s) in mp.sheets.iter().enumerate() {
            keep[n] = keep[n] || want.take_all(s.placed.iter());
        }
    }
    out.changed += keep.iter().filter(|k| !**k).count() as u32;
    // A piece can only stay if the sheet it came from does; those always do, since they were begun.
    let place: Vec<u32> = keep
        .iter()
        .scan(0, |n, k| {
            *n += *k as u32;
            Some(n.wrapping_sub(1))
        })
        .collect();

    // Wood that nobody needs where it is.
    let mut free: Vec<Free> = vec![];
    let stays: HashSet<&str> =
        mp.sheets.iter().zip(&keep).filter(|(s, k)| **k && s.piece.is_some()).map(|(s, _)| s.stock_id.as_str()).collect();
    let mut sheets: Vec<Sheet> = vec![];
    let mut used: HashMap<String, u32> = HashMap::new();
    let mut raw: Vec<Trim> = vec![];
    for (n, s) in mp.sheets.iter().enumerate() {
        let edge = s.piece.as_ref().map_or(m.trim, |p| p.trim);
        if !keep[n] {
            continue;
        }
        if s.piece.is_none() {
            *used.entry(s.stock_id.clone()).or_default() += 1;
        }
        let mut new = s.clone();
        raw.push(edge);
        if let Some(p) = &mut new.piece {
            p.sheet = place[p.sheet as usize];
        }
        let here = sheets.len();
        if let Some(b) = &begun[n] {
            let done = b.cuts.len();
            if !b.open {
                new.cuts = b.cuts.clone();
                new.closed = s.closed || done < s.cuts.len() || wrong(n).is_some() || done == 0;
            }
            if done > 0 {
                out.progress.insert(key(&m.id, here), done as u32);
            }
            // Parts that are good, and on a sheet still being cut those to come.
            let stay: Vec<usize> = (0..s.placed.len())
                .filter(|i| b.good.contains(i) || (b.open && !b.lying.contains(&s.placed[*i].rect)))
                .collect();
            new.placed = stay.iter().map(|i| s.placed[*i].clone()).collect();
            for c in &mut new.cuts {
                c.frees = c.frees.iter().filter_map(|f| stay.iter().position(|i| *i == *f as usize)).map(|i| i as u32).collect();
            }
            new.moved.retain(|x| stays.contains(x.id.as_str()));
            new.left = if b.open {
                s.left.iter().filter(|l| !b.lying.contains(&l.rect)).cloned().collect()
            } else {
                vec![]
            };
            for &rect in &b.lying {
                let taken = b.good.iter().any(|i| s.placed[*i].rect == rect)
                    || new.moved.iter().any(|x| x.rect == rect)
                    || new.ruined.contains(&rect)
                    || (b.open && new.cuts[done..].iter().any(|c| c.piece == rect));
                if taken {
                    continue;
                }
                let (mut length, mut width) = match mark(n, rect) {
                    Some(x) if m.kind == Kind::Length => (x.length, 1),
                    Some(x) => (x.length, x.width),
                    None => (rect.l, rect.w),
                };
                // It was already smaller than it looks when it was put aside before.
                if let Some(x) = s.moved.iter().find(|x| x.rect == rect) {
                    (length, width) = (length.min(x.length), width.min(x.width));
                }
                if length <= 0 || width <= 0 {
                    new.ruined.push(rect);
                } else {
                    free.push(Free { from: here, rect, length, width });
                }
            }
        }
        sheets.push(new);
    }

    // Only pieces that can hold a missing part are worth writing a number on.
    let smallest: Vec<(Nm, Nm)> = r
        .job
        .parts
        .iter()
        .filter(|p| want.left.get(p.id.as_str()).is_some_and(|n| *n > 0) && p.material_id == m.id)
        .map(|p| cut_size(p, r.tapes, r.job.options.deduct_tape && m.kind == Kind::Sheet))
        .collect();
    let mut number = old_numbers(&mp.sheets);
    let mut bench = Bench { loose: vec![], used };
    for f in &free {
        let (s, e, q) = (&sheets[f.from], raw[f.from], f.rect);
        let linear = m.kind == Kind::Length;
        let trim = Trim {
            left: (e.left - q.x).max(0),
            right: (q.x + q.l - (s.length - e.right)).max(0),
            top: if linear { 0 } else { (e.top - q.y).max(0) },
            bottom: if linear { 0 } else { (q.y + q.w - (s.width - e.bottom)).max(0) },
        };
        let (l, w) = (f.length - trim.left - trim.right, f.width - trim.top - trim.bottom);
        let holds = smallest.iter().any(|&(a, b)| if linear { a <= l } else { (a <= l && b <= w) || (a <= w && b <= l) });
        if holds {
            number += 1;
            bench.loose.push(Loose {
                id: format!("bench-{number}"),
                length: f.length,
                width: f.width,
                piece: Piece { sheet: f.from as u32, tag: number.to_string(), trim },
            });
        } else {
            bench.loose.push(Loose::default());
        }
    }
    let mut ids: Vec<String> = bench.loose.iter().map(|b| b.id.clone()).collect();
    bench.loose.retain(|b| !b.id.is_empty());
    let mut unplaced = vec![];
    if want.left.values().any(|n| *n > 0) {
        let mut job = r.job.clone();
        for p in &mut job.parts {
            p.qty = if p.material_id == m.id { want.left.get(p.id.as_str()).copied().unwrap_or(0) } else { 0 };
        }
        let rest = Request { job: &job, materials: r.materials, offcuts: r.offcuts, tapes: r.tapes };
        let (new, rounds) = one(&rest, m, &bench, budget, cancel, seen);
        out.plan.rounds += rounds;
        unplaced = new.unplaced;
        sheets.extend(new.sheets);
    }
    // Pieces that found no use stay where they were.
    let mut tags = HashMap::new();
    let mut next = old_numbers(&mp.sheets);
    for (f, id) in free.iter().zip(&mut ids) {
        let went = !id.is_empty() && sheets.iter().any(|s| s.stock_id == *id);
        let s = &mut sheets[f.from];
        if went {
            out.pieces += 1;
            next += 1;
            tags.insert(id.clone(), next);
            s.moved.push(Moved { rect: f.rect, id: id.clone(), length: f.length, width: f.width });
        } else if (f.length, f.width) != (f.rect.l, f.rect.w) {
            s.ruined.push(f.rect);
        } else if !edge_strip(m, s, raw[f.from], f.rect) {
            s.left.push(Left { rect: f.rect, keep: worth(m, f.rect.l, f.rect.w) });
        }
    }
    // Numbers without gaps: people write them on the wood.
    let rename = |id: &str| tags.get(id).map(|n| format!("bench-{n}"));
    for s in &mut sheets {
        for x in &mut s.moved {
            if let Some(new) = rename(&x.id) {
                x.id = new;
            }
        }
        if let (Some(p), Some(new)) = (&mut s.piece, rename(&s.stock_id)) {
            p.tag = new[6..].to_owned();
            s.stock_id = new;
        }
    }
    number_copies(&mut sheets, r);
    Ok(MaterialPlan { material: m.clone(), sheets, unplaced, proven: false })
}

/// Strips from trimming are not worth a word.
fn edge_strip(m: &Material, s: &Sheet, e: Trim, r: Rect) -> bool {
    r.x + r.l <= e.left
        || r.x >= s.length - e.right
        || (m.kind == Kind::Sheet && (r.y + r.w <= e.top || r.y >= s.width - e.bottom))
}

fn old_numbers(all: &[Sheet]) -> u32 {
    all.iter().flat_map(|s| &s.moved).filter_map(|x| x.id.strip_prefix("bench-")?.parse().ok()).max().unwrap_or(0)
}

/// A part that is made again takes the number of the one it replaces.
fn number_copies(sheets: &mut [Sheet], r: &Request) {
    for p in &r.job.parts {
        let mut all: Vec<&mut Placed> = sheets.iter_mut().flat_map(|s| &mut s.placed).filter(|q| q.part_id == p.id).collect();
        let mut taken: HashSet<u32> = HashSet::new();
        let mut again = vec![];
        for (i, q) in all.iter().enumerate() {
            if q.copy == 0 || q.copy > p.qty || !taken.insert(q.copy) {
                again.push(i);
            }
        }
        let mut free = (1..=p.qty).filter(|n| !taken.contains(n));
        for i in again {
            all[i].copy = free.next().unwrap_or(p.qty);
        }
    }
}
