// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Finds a cutting plan. The search takes a plan apart a little and rebuilds it, over and
//! over, while the amount of stock it may use is pushed down (after Gardeyn and Wauters,
//! "A goal-driven ruin and recreate heuristic", 2022).
//!
//! Every plan is a tree of straight edge-to-edge cuts, so a layout that a panel saw
//! cannot make cannot be written down here in the first place.
//!
//! The saw cut is handled by making every part and every sheet larger by one kerf. All
//! sizes stay whole numbers; floating point is used only to compare how good plans are.

use crate::units::Nm;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Cuts at places along X (length) or along Y (width).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    X,
    Y,
}

#[derive(Clone, Debug)]
pub struct Bin {
    pub w: Nm,
    pub h: Nm,
    /// `None`: as many as needed.
    pub qty: Option<u32>,
    /// What using one costs. The search makes the sum as small as it can.
    pub weight: i128,
    /// The rule for the first cut does not hold here: a piece that is already cut.
    pub free: bool,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub w: Nm,
    pub h: Nm,
    pub qty: u32,
    /// May lie as given, and turned by 90 degrees.
    pub upright: bool,
    pub turned: bool,
}

#[derive(Clone, Debug)]
pub struct Problem {
    pub bins: Vec<Bin>,
    pub items: Vec<Item>,
    pub kerf: Nm,
    pub first: Option<Dir>,
    /// How many times the cutting direction may change; 3 for easy cutting.
    pub levels: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub time: Duration,
    /// Rounds per thread; for repeatable tests.
    pub rounds: Option<u64>,
    pub threads: usize,
    pub seed: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Empty,
    Item { item: u32, turned: bool },
    Split(Dir),
}

const NIL: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
pub struct Node {
    /// Sizes include one kerf.
    pub w: Nm,
    pub h: Nm,
    pub what: What,
    parent: u32,
    first: u32,
    next: u32,
}

#[derive(Clone, Debug)]
pub struct Tree {
    pub bin: usize,
    nodes: Vec<Node>,
    free: Vec<u32>,
}

impl Tree {
    fn new(bin: usize, w: Nm, h: Nm) -> Self {
        let root = Node { w, h, what: What::Empty, parent: NIL, first: NIL, next: NIL };
        Self { bin, nodes: vec![root], free: vec![] }
    }
    /// One row of items, for bars.
    pub(crate) fn row(bin: usize, w: Nm, h: Nm, d: Dir, items: impl Iterator<Item = (u32, Nm)>) -> Self {
        let mut t = Self::new(bin, w, h);
        for (item, size) in items {
            let Some(hole) = t.hole() else { break };
            let spot = t.slice(hole, d, size);
            t.at(spot).what = What::Item { item, turned: false };
        }
        t
    }
    fn hole(&self) -> Option<u32> {
        if self.node(0).what == What::Empty {
            return Some(0);
        }
        self.kids(0).find(|&k| self.node(k).what == What::Empty)
    }
    pub(crate) fn items(&self) -> Vec<u32> {
        let mut all = vec![];
        self.live(&mut all);
        all.iter()
            .filter_map(|&i| match self.node(i).what {
                What::Item { item, .. } => Some(item),
                _ => None,
            })
            .collect()
    }
    pub fn node(&self, i: u32) -> &Node {
        &self.nodes[i as usize]
    }
    fn at(&mut self, i: u32) -> &mut Node {
        &mut self.nodes[i as usize]
    }
    pub fn kids(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
        let mut k = self.node(i).first;
        std::iter::from_fn(move || {
            let now = k;
            (now != NIL).then(|| {
                k = self.node(now).next;
                now
            })
        })
    }
    fn alloc(&mut self, n: Node) -> u32 {
        if let Some(i) = self.free.pop() {
            self.nodes[i as usize] = n;
            return i;
        }
        self.nodes.push(n);
        self.nodes.len() as u32 - 1
    }
    fn level(&self, mut i: u32) -> u8 {
        let mut n = 0;
        while self.node(i).parent != NIL {
            i = self.node(i).parent;
            n += 1;
        }
        n
    }

    /// Split `size` off the empty node `e` along `d`. Returns the node of exactly that size.
    fn slice(&mut self, e: u32, d: Dir, size: Nm) -> u32 {
        let n = *self.node(e);
        let whole = if d == Dir::X { n.w } else { n.h };
        if whole == size {
            return e;
        }
        let (mut a, mut b) = (n, n);
        if d == Dir::X {
            a.w = size;
            b.w = whole - size;
        } else {
            a.h = size;
            b.h = whole - size;
        }
        if n.parent != NIL && self.node(n.parent).what == What::Split(d) {
            // Same direction as the parent: one more slice of the same row.
            a.next = n.next;
            let new = self.alloc(a);
            b.next = new;
            *self.at(e) = b;
            return new;
        }
        b.parent = e;
        b.next = NIL;
        let rest = self.alloc(b);
        a.parent = e;
        a.next = rest;
        let new = self.alloc(a);
        let e = self.at(e);
        e.what = What::Split(d);
        e.first = new;
        new
    }

    fn insert(&mut self, e: u32, item: u32, w: Nm, h: Nm, turned: bool, first: Dir) {
        let other = if first == Dir::X { Dir::Y } else { Dir::X };
        let along = |d| if d == Dir::X { w } else { h };
        let strip = self.slice(e, first, along(first));
        let spot = self.slice(strip, other, along(other));
        self.at(spot).what = What::Item { item, turned };
    }

    /// Take out a part or a whole branch, and join the hole with its neighbours.
    fn remove(&mut self, i: u32, out: &mut Vec<u32>) {
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            if let What::Item { item, .. } = self.node(j).what {
                out.push(item);
            }
            let mut k = self.node(j).first;
            while k != NIL {
                stack.push(k);
                k = self.node(k).next;
            }
            if j != i {
                self.free.push(j);
            }
        }
        let mut i = i;
        loop {
            self.at(i).what = What::Empty;
            self.at(i).first = NIL;
            let p = self.node(i).parent;
            if p == NIL {
                return;
            }
            // At most one empty neighbour exists; swallow it.
            let (mut k, mut before) = (self.node(p).first, NIL);
            while k != NIL {
                let n = *self.node(k);
                if k != i && n.what == What::Empty {
                    if self.node(p).what == What::Split(Dir::X) {
                        self.at(i).w += n.w;
                    } else {
                        self.at(i).h += n.h;
                    }
                    if before == NIL {
                        self.at(p).first = n.next;
                    } else {
                        self.at(before).next = n.next;
                    }
                    self.free.push(k);
                    break;
                }
                before = k;
                k = n.next;
            }
            let only = self.node(p).first;
            if only != i || self.node(i).next != NIL {
                return;
            }
            self.free.push(i);
            i = p;
        }
    }

    /// Live nodes, by walking down from the root.
    fn live(&self, out: &mut Vec<u32>) {
        out.clear();
        out.push(0);
        let mut at = 0;
        while at < out.len() {
            let mut k = self.node(out[at]).first;
            while k != NIL {
                out.push(k);
                k = self.node(k).next;
            }
            at += 1;
        }
    }
}

#[derive(Clone)]
struct State {
    trees: Vec<Rc<Tree>>,
    used: Vec<u32>,
    weight: i128,
    /// Items not placed yet, one entry each.
    out: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Solution {
    pub trees: Vec<Tree>,
    /// Items that found no place, one entry each.
    pub out: Vec<u32>,
    pub weight: i128,
    /// No plan can use less stock than this one.
    pub proven: bool,
    pub rounds: u64,
}

pub(crate) struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone, Copy)]
struct Hole {
    tree: u32,
    node: u32,
    w: Nm,
    h: Nm,
    level: u8,
    /// The first cut may go either way.
    free: bool,
    /// Direction of the split it sits in.
    dir: Option<Dir>,
    value: f64,
}

struct Search<'a> {
    p: &'a Problem,
    rng: Rng,
    /// Area of the largest sheet, to keep the numbers small.
    unit: f64,
    /// Nothing narrower than this can hold a part.
    least: Nm,
    area: Vec<f64>,
    holes: Vec<Hole>,
    live: Vec<u32>,
    power: f64,
}

pub(crate) struct Shared {
    pub best: Mutex<Option<Best>>,
}
pub(crate) struct Best {
    pub trees: Vec<Tree>,
    pub out: Vec<u32>,
    pub missing: f64,
    pub weight: i128,
    pub quality: f64,
}

impl Best {
    pub fn beats(&self, missing: f64, weight: i128, quality: f64) -> bool {
        const E: f64 = 1e-9;
        if (self.missing - missing).abs() > E {
            return self.missing < missing;
        }
        (self.weight, quality + E) <= (weight, self.quality)
    }
}

impl<'a> Search<'a> {
    fn new(p: &'a Problem, seed: u64) -> Self {
        let unit = p.bins.iter().map(|b| b.w as f64 * b.h as f64).fold(1.0, f64::max);
        Self {
            unit,
            least: p.items.iter().map(|i| i.w.min(i.h)).min().unwrap_or(1),
            area: p.items.iter().map(|i| i.w as f64 * i.h as f64 / unit).collect(),
            p,
            rng: Rng(seed),
            holes: vec![],
            live: vec![],
            power: 1.35,
        }
    }

    fn value(&self, w: Nm, h: Nm) -> f64 {
        if w < self.least || h < self.least {
            return 0.0;
        }
        (w as f64 * h as f64 / self.unit).powf(self.power)
    }

    fn gather(&mut self, s: &State) {
        self.holes.clear();
        for (n, t) in s.trees.iter().enumerate() {
            self.gather_tree(t, n as u32);
        }
    }
    fn gather_tree(&mut self, t: &Tree, at: u32) {
        t.live(&mut self.live);
        for i in 0..self.live.len() {
            let i = self.live[i];
            let n = t.node(i);
            if n.what == What::Empty && n.w >= self.least && n.h >= self.least {
                let dir = (n.parent != NIL).then(|| match t.node(n.parent).what {
                    What::Split(d) => d,
                    _ => Dir::X,
                });
                let level = if self.p.levels < 9 { t.level(i) } else { 0 };
                let value = self.value(n.w, n.h);
                self.holes.push(Hole { tree: at, node: i, w: n.w, h: n.h, level, free: self.p.bins[t.bin].free, dir, value });
            }
        }
    }

    /// Cheapest way to cut `w` × `h` out of a hole: what usable space is lost.
    fn price(&self, o: &Hole, w: Nm, h: Nm) -> Option<(f64, Dir)> {
        let (rx, ry) = (o.w - w, o.h - h);
        if rx < 0 || ry < 0 {
            return None;
        }
        // Splits needed below the hole's own row, against the allowed number.
        let deeper = |first: Dir| {
            let mut n = o.level;
            let mut dir = o.dir;
            let other = if first == Dir::X { Dir::Y } else { Dir::X };
            for d in [first, other] {
                let rest = if d == Dir::X { rx } else { ry };
                if rest > 0 && dir != Some(d) {
                    if n == 0 && !o.free && self.p.first.is_some_and(|f| f != d) {
                        return false;
                    }
                    n += 1;
                    dir = Some(d);
                }
            }
            n <= self.p.levels
        };
        let x = deeper(Dir::X).then(|| self.value(rx, o.h) + self.value(w, ry));
        let y = deeper(Dir::Y).then(|| self.value(o.w, ry) + self.value(rx, h));
        match (x, y) {
            (Some(x), Some(y)) if x >= y => Some((o.value - x, Dir::X)),
            (_, Some(y)) => Some((o.value - y, Dir::Y)),
            (Some(x), None) => Some((o.value - x, Dir::X)),
            _ => None,
        }
    }

    /// Put back what is out, each part where it spoils the least space.
    fn recreate(&mut self, s: &mut State, limit: Option<i128>, blink: f64) {
        let p = self.p;
        let mut todo = std::mem::take(&mut s.out);
        // Parts are placed largest first, by a measure picked anew each time.
        let how = self.rng.below(10);
        let key = |i: u32| {
            let t = &p.items[i as usize];
            match how {
                0..=3 => t.w as f64 * t.h as f64,
                4 | 5 => t.w.max(t.h) as f64,
                6 => t.w as f64,
                7 => t.h as f64,
                8 => t.w.min(t.h) as f64,
                _ => 0.0,
            }
        };
        for i in (1..todo.len()).rev() {
            todo.swap(i, self.rng.below(i + 1));
        }
        if how < 9 {
            todo.sort_by(|a, b| key(*b).total_cmp(&key(*a)));
        }
        // Pieces that cost nothing lie ready from the start.
        let free = p.bins.iter().any(|b| b.free);
        if free {
            for (i, b) in p.bins.iter().enumerate().filter(|(_, b)| b.free) {
                while b.qty.is_some_and(|q| s.used[i] < q) {
                    s.used[i] += 1;
                    s.trees.push(Rc::new(Tree::new(i, b.w, b.h)));
                }
            }
        }
        self.gather(s);
        for item in todo {
            let t = &p.items[item as usize];
            let mut best: Option<(f64, usize, bool, Dir)> = None;
            for (n, o) in self.holes.iter().enumerate() {
                for (allowed, turned, w, h) in [(t.upright, false, t.w, t.h), (t.turned, true, t.h, t.w)] {
                    if !allowed || w > o.w || h > o.h {
                        continue;
                    }
                    if let Some((cost, d)) = self.price(o, w, h)
                        && best.is_none_or(|b| cost < b.0)
                    {
                        if blink > 0.0 && self.rng.unit() < blink {
                            continue;
                        }
                        best = Some((cost, n, turned, d));
                    }
                }
            }
            if best.is_none() {
                let Some(b) = self.open(s, t, limit) else {
                    s.out.push(item);
                    continue;
                };
                let bin = &p.bins[b];
                s.used[b] += 1;
                s.weight += bin.weight;
                s.trees.push(Rc::new(Tree::new(b, bin.w, bin.h)));
                let value = self.value(bin.w, bin.h);
                self.holes.push(Hole {
                    tree: s.trees.len() as u32 - 1,
                    node: 0,
                    w: bin.w,
                    h: bin.h,
                    level: 0,
                    free: bin.free,
                    dir: None,
                    value,
                });
                let n = self.holes.len() - 1;
                for (allowed, turned, w, h) in [(t.upright, false, t.w, t.h), (t.turned, true, t.h, t.w)] {
                    if allowed
                        && let Some((cost, d)) = self.price(&self.holes[n], w, h)
                        && best.is_none_or(|b| cost < b.0)
                    {
                        best = Some((cost, n, turned, d));
                    }
                }
            }
            let Some((_, n, turned, d)) = best else {
                s.out.push(item);
                continue;
            };
            let o = self.holes[n];
            let (w, h) = if turned { (t.h, t.w) } else { (t.w, t.h) };
            Rc::make_mut(&mut s.trees[o.tree as usize]).insert(o.node, item, w, h, turned, d);
            // Refresh the holes of that one sheet.
            self.holes.retain(|x| x.tree != o.tree);
            let tree = s.trees[o.tree as usize].clone();
            self.gather_tree(&tree, o.tree);
        }
        if free {
            let used = &mut s.used;
            s.trees.retain(|t| {
                let idle = p.bins[t.bin].free && t.node(0).what == What::Empty;
                used[t.bin] -= idle as u32;
                !idle
            });
        }
    }

    /// Choose a sheet to open for a part, if the limit allows one more.
    fn open(&mut self, s: &State, t: &Item, limit: Option<i128>) -> Option<usize> {
        let p = self.p;
        let fits = |b: &Bin| {
            let ok = |w: Nm, h: Nm| {
                let whole = Hole { tree: 0, node: 0, w: b.w, h: b.h, level: 0, free: b.free, dir: None, value: 0.0 };
                w <= b.w && h <= b.h && self.price(&whole, w, h).is_some()
            };
            (t.upright && ok(t.w, t.h)) || (t.turned && ok(t.h, t.w))
        };
        let good: Vec<usize> = (0..p.bins.len())
            .filter(|&i| {
                let b = &p.bins[i];
                b.qty.is_none_or(|q| s.used[i] < q)
                    && limit.is_none_or(|l| s.weight + b.weight <= l)
                    && fits(b)
            })
            .collect();
        match good.len() {
            0 => None,
            1 => Some(good[0]),
            n if self.rng.unit() < 0.5 => Some(good[self.rng.below(n)]),
            _ => good.into_iter().min_by(|&a, &b| {
                let per = |i: usize| p.bins[i].weight as f64 / (p.bins[i].w as f64 * p.bins[i].h as f64);
                per(a).total_cmp(&per(b))
            }),
        }
    }

    fn close(s: &mut State, at: usize, p: &Problem) {
        let t = s.trees.swap_remove(at);
        s.used[t.bin] -= 1;
        s.weight -= p.bins[t.bin].weight;
        s.out.extend(t.items());
    }

    fn ruin(&mut self, s: &mut State, much: usize) {
        if s.trees.is_empty() {
            return;
        }
        if s.trees.len() > 1 && self.rng.unit() < 0.04 {
            let at = self.rng.below(s.trees.len());
            Self::close(s, at, self.p);
            return;
        }
        let goal = 1 + self.rng.below(much);
        // Half of the time stay with a few sheets, otherwise take from everywhere.
        let near = if self.rng.unit() < 0.6 { 1 + self.rng.below(3) } else { usize::MAX };
        let mut picked: Vec<u32> = vec![];
        let mut chosen: Vec<usize> = vec![];
        for _ in 0..goal {
            if s.trees.is_empty() {
                break;
            }
            let t = if chosen.len() < near {
                let t = self.rng.below(s.trees.len());
                chosen.push(t);
                t
            } else {
                chosen[self.rng.below(chosen.len())]
            };
            let tree = &s.trees[t];
            tree.live(&mut self.live);
            let full: Vec<u32> =
                self.live.iter().copied().filter(|&i| i != 0 && tree.node(i).what != What::Empty).collect();
            if full.is_empty() {
                // Only the root is left, and it is one part or nothing.
                if matches!(tree.node(0).what, What::Item { .. }) {
                    Rc::make_mut(&mut s.trees[t]).remove(0, &mut picked);
                }
                continue;
            }
            let i = full[self.rng.below(full.len())];
            Rc::make_mut(&mut s.trees[t]).remove(i, &mut picked);
        }
        s.out.extend(picked);
        let mut at = 0;
        while at < s.trees.len() {
            if s.trees[at].node(0).what == What::Empty {
                Self::close(s, at, self.p);
            } else {
                at += 1;
            }
        }
    }

    fn missing(&self, s: &State) -> f64 {
        s.out.iter().map(|&i| self.area[i as usize]).sum()
    }

    /// Lower is better: one large leftover beats many small ones, and fewer cuts help.
    fn quality(&mut self, s: &State) -> f64 {
        let mut q = 0.0;
        for t in &s.trees {
            t.live(&mut self.live);
            for &i in &self.live {
                let n = t.node(i);
                match n.what {
                    // What stays of a piece from the bench is worth less than a large new leftover.
                    What::Empty if self.p.bins[t.bin].free => {}
                    What::Empty => q -= (n.w as f64 * n.h as f64 / self.unit).powi(2),
                    What::Split(_) => {
                        q += 0.0015 * (t.kids(i).count() - 1) as f64;
                        if self.p.levels < 9 {
                            q += 0.004;
                        }
                    }
                    _ => {}
                }
            }
        }
        q
    }

    fn keep(&mut self, s: &State, shared: &Shared) -> bool {
        let (missing, quality) = (self.missing(s), self.quality(s));
        let mut b = shared.best.lock().unwrap_or_else(|p| p.into_inner());
        if b.as_ref().is_some_and(|b| b.beats(missing, s.weight, quality)) {
            return false;
        }
        *b = Some(Best {
            trees: s.trees.iter().map(|t| (**t).clone()).collect(),
            out: s.out.clone(),
            missing,
            weight: s.weight,
            quality,
        });
        true
    }

    fn blank(&self) -> State {
        let mut out = vec![];
        for (i, t) in self.p.items.iter().enumerate() {
            out.extend(std::iter::repeat_n(i as u32, t.qty as usize));
        }
        State { trees: vec![], used: vec![0; self.p.bins.len()], weight: 0, out }
    }
}

/// Least weight any plan needs, from area and from parts too large to share a sheet.
fn bound(p: &Problem) -> i128 {
    let need: i128 = p.items.iter().map(|i| i.w as i128 * i.h as i128 * i.qty as i128).sum();
    let mut bins: Vec<&Bin> = p.bins.iter().collect();
    // Cheapest area first, as if sheets could be used in part.
    let per = |b: &Bin| b.weight as f64 / (b.w as f64 * b.h as f64);
    bins.sort_by(|a, b| per(a).total_cmp(&per(b)));
    if let [b] = bins[..] {
        let area = b.w as i128 * b.h as i128;
        let big: i128 = p
            .items
            .iter()
            .filter(|i| {
                let big = |w: Nm, h: Nm| 2 * w > b.w && 2 * h > b.h;
                (!i.upright || big(i.w, i.h)) && (!i.turned || big(i.h, i.w))
            })
            .map(|i| i.qty as i128)
            .sum();
        return big.max((need + area - 1) / area) * b.weight;
    }
    let (mut left, mut total) = (need, 0.0f64);
    for b in bins {
        let area = b.w as i128 * b.h as i128;
        let have = b.qty.map_or(left, |q| (area * q as i128).min(left));
        total += b.weight as f64 * (have as f64 / area as f64);
        left -= have;
        if left == 0 {
            break;
        }
    }
    // Rounded down, with room for floating point error.
    ((total * (1.0 - 1e-9)) as i128).max(0)
}

/// `seen` is called now and then with the share of the time used and the best weight so far.
pub fn solve(
    p: &Problem,
    budget: Budget,
    cancel: &AtomicBool,
    seen: &(dyn Fn(f64, i128, usize) + Sync),
) -> Solution {
    let shared = Shared { best: Mutex::new(None) };
    let start = Instant::now();
    let least = bound(p);
    let rounds = Mutex::new(0u64);
    let one_row = !p.items.is_empty()
        && p.first.is_none()
        && p.bins.first().is_some_and(|b| {
            p.bins.iter().all(|x| x.h == b.h) && p.items.iter().all(|i| i.h == b.h && i.upright && !i.turned)
        });
    std::thread::scope(|scope| {
        for n in 0..budget.threads.max(1) {
            let (shared, rounds) = (&shared, &rounds);
            scope.spawn(move || {
                let seed = budget.seed.wrapping_add(n as u64 * 0x9E37_79B9);
                let done = if one_row {
                    crate::bars::worker(p, seed, budget, start, least, shared, cancel, (n == 0).then_some(seen))
                } else {
                    worker(&mut Search::new(p, seed), budget, start, least, shared, cancel, n == 0, seen)
                };
                *rounds.lock().unwrap_or_else(|p| p.into_inner()) += done;
            });
        }
    });
    let best = shared.best.into_inner().unwrap_or_else(|p| p.into_inner());
    let rounds = rounds.into_inner().unwrap_or_else(|p| p.into_inner());
    match best {
        Some(b) => Solution {
            proven: b.out.is_empty() && b.weight <= least,
            trees: b.trees,
            out: b.out,
            weight: b.weight,
            rounds,
        },
        None => Solution {
            trees: vec![],
            out: Search::new(p, 0).blank().out,
            weight: 0,
            proven: false,
            rounds,
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn worker(
    s: &mut Search,
    budget: Budget,
    start: Instant,
    least: i128,
    shared: &Shared,
    cancel: &AtomicBool,
    leader: bool,
    seen: &(dyn Fn(f64, i128, usize) + Sync),
) -> u64 {
    let p = s.p;
    if p.items.is_empty() || p.bins.is_empty() {
        return 0;
    }
    let share = |n: u64| match budget.rounds {
        Some(r) => n as f64 / r.max(1) as f64,
        None => start.elapsed().as_secs_f64() / budget.time.as_secs_f64().max(1e-3),
    };
    let pieces: usize = p.items.iter().map(|i| i.qty as usize).sum();
    // A few complete plans from nothing, to start from a good one.
    let mut n = 0u64;
    let tries = (4000 / pieces.max(1)).clamp(4, 120) as u64;
    for t in 0..tries {
        let mut fresh = s.blank();
        s.recreate(&mut fresh, None, if t < 2 { 0.0 } else { 0.03 });
        s.keep(&fresh, shared);
        n += 1;
        if cancel.load(Relaxed) || share(n) > 0.3 {
            break;
        }
    }
    let take = |s: &Search| -> (State, f64) {
        let b = shared.best.lock().unwrap_or_else(|p| p.into_inner());
        let mut st = s.blank();
        if let Some(b) = b.as_ref() {
            st.trees = b.trees.iter().cloned().map(Rc::new).collect();
            for t in &st.trees {
                st.used[t.bin] += 1;
            }
            st.weight = b.weight;
            st.out = b.out.clone();
            return (st, b.quality);
        }
        (st, 0.0)
    };
    let much = (pieces / 6).clamp(4, 14);

    // First: the same parts from less stock.
    const HISTORY: usize = 400;
    while !cancel.load(Relaxed) && share(n) < 0.8 {
        let (mut now, _) = take(s);
        let whole = now.out.is_empty();
        if whole && now.weight <= least {
            break;
        }
        let limit = whole.then(|| now.weight - 1);
        if let Some(limit) = limit {
            while now.weight > limit && !now.trees.is_empty() {
                // Give up the sheet that holds the least, or any one.
                let at = if s.rng.unit() < 0.5 {
                    s.rng.below(now.trees.len())
                } else {
                    let fill = |t: &Tree, live: &mut Vec<u32>| {
                        t.live(live);
                        live.iter()
                            .filter_map(|&i| match t.node(i).what {
                                What::Item { item, .. } => Some(s.area[item as usize]),
                                _ => None,
                            })
                            .sum::<f64>()
                    };
                    let mut live = vec![];
                    let f: Vec<f64> = now.trees.iter().map(|t| fill(t, &mut live)).collect();
                    (0..f.len()).min_by(|&a, &b| f[a].total_cmp(&f[b])).unwrap_or(0)
                };
                Search::close(&mut now, at, p);
            }
        }
        s.recreate(&mut now, limit, 0.0);
        let score = |s: &mut Search, st: &State| {
            // Unplaced area counts; how open the space is breaks ties.
            let open: f64 = {
                s.gather(st);
                s.holes.iter().map(|h| h.value).sum()
            };
            s.missing(st) - 0.02 * open
        };
        let mut at = score(s, &now);
        let mut memory = [at; HISTORY];
        let mut best_missing = f64::INFINITY;
        let mut idle = 0u64;
        loop {
            n += 1;
            idle += 1;
            if n.is_multiple_of(64) {
                if cancel.load(Relaxed) || share(n) >= 0.8 {
                    break;
                }
                let b = shared.best.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(b) = b.as_ref() {
                    if leader && n.is_multiple_of(1024) {
                        seen(share(n).min(1.0), b.weight, b.trees.len());
                    }
                    // Another thread found something better: aim below that.
                    if b.out.is_empty() && limit.is_none_or(|l| b.weight <= l) {
                        break;
                    }
                }
            }
            let mut next = now.clone();
            s.ruin(&mut next, much);
            s.recreate(&mut next, limit, 0.01);
            if next.out.is_empty() {
                s.keep(&next, shared);
                break;
            }
            let m = s.missing(&next);
            if limit.is_none() && m < best_missing {
                best_missing = m;
                s.keep(&next, shared);
            }
            let sc = score(s, &next);
            let slot = (n % HISTORY as u64) as usize;
            if sc <= at || sc <= memory[slot] {
                if sc < at - 1e-12 {
                    idle = 0;
                }
                now = next;
                at = sc;
            }
            if at < memory[slot] {
                memory[slot] = at;
            }
            if idle > 60_000 {
                // Stuck: shake it well and go on.
                for m in memory.iter_mut() {
                    *m = at + 0.05;
                }
                idle = 0;
            }
        }
    }

    // Then: the same stock, with tidier cuts and larger leftovers.
    let (mut now, mut at) = take(s);
    if now.out.is_empty() {
        let limit = Some(now.weight);
        let mut since = 0u32;
        let tidy_from = share(n);
        loop {
            n += 1;
            since += 1;
            if n.is_multiple_of(32) {
                if cancel.load(Relaxed) || share(n) >= 1.0 {
                    break;
                }
                // With the stock proven, a short tidy is enough.
                if budget.rounds.is_none() && now.weight <= least && share(n) > tidy_from + 0.5 {
                    break;
                }
                if leader && n.is_multiple_of(1024) {
                    seen(share(n).min(1.0), now.weight, now.trees.len());
                }
            }
            let mut next = now.clone();
            s.ruin(&mut next, much);
            s.recreate(&mut next, limit, 0.02);
            if !next.out.is_empty() {
                continue;
            }
            let q = s.quality(&next);
            let heat = 0.01 * (1.0 - share(n)).max(0.0);
            if next.weight < now.weight || q <= at || s.rng.unit() < ((at - q) / heat.max(1e-6)).exp() {
                now = next;
                at = q;
                if s.keep(&now, shared) {
                    since = 0;
                }
            }
            if since > 4000 {
                (now, at) = take(s);
                since = 0;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sizes of children always add up to their parent, whatever is done to a tree.
    fn sound(t: &Tree) {
        let mut all = vec![];
        t.live(&mut all);
        assert_eq!(all.len() + t.free.len(), t.nodes.len(), "every node is live or free");
        for &i in &all {
            let n = t.node(i);
            if let What::Split(d) = n.what {
                let kids: Vec<&Node> = t.kids(i).map(|k| t.node(k)).collect();
                assert!(kids.len() > 1);
                assert!(kids.iter().filter(|k| k.what == What::Empty).count() < 2);
                assert!(kids.iter().all(|k| k.parent == i && k.what != What::Split(d)));
                if d == Dir::X {
                    assert_eq!(kids.iter().map(|k| k.w).sum::<Nm>(), n.w);
                    assert!(kids.iter().all(|k| k.h == n.h && k.w > 0));
                } else {
                    assert_eq!(kids.iter().map(|k| k.h).sum::<Nm>(), n.h);
                    assert!(kids.iter().all(|k| k.w == n.w && k.h > 0));
                }
            }
        }
    }

    #[test]
    fn trees_stay_sound_through_random_changes() {
        for seed in 0..60 {
            let mut r = Rng(seed);
            let items = (0..14)
                .map(|_| Item {
                    w: 5 + r.below(60) as Nm,
                    h: 5 + r.below(60) as Nm,
                    qty: 1 + r.below(4) as u32,
                    upright: true,
                    turned: r.unit() < 0.5,
                })
                .collect();
            let p = Problem {
                bins: vec![Bin { w: 110, h: 90, qty: None, weight: 1, free: false }],
                items,
                kerf: 0,
                first: [None, Some(Dir::X), Some(Dir::Y)][r.below(3)],
                levels: [3, 99][r.below(2)],
            };
            let mut s = Search::new(&p, seed);
            let mut st = s.blank();
            let pieces = st.out.len();
            for _ in 0..200 {
                s.recreate(&mut st, None, 0.05);
                for t in &st.trees {
                    sound(t);
                    if let (Some(f), What::Split(d)) = (p.first, t.node(0).what) {
                        assert_eq!(f, d);
                    }
                }
                s.ruin(&mut st, 6);
                let mut all = vec![];
                let mut placed = 0;
                for t in &st.trees {
                    sound(t);
                    t.live(&mut all);
                    placed += all.iter().filter(|&&i| matches!(t.node(i).what, What::Item { .. })).count();
                }
                assert_eq!(placed + st.out.len(), pieces);
            }
        }
    }
}
