// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Lengths of timber, pipe and trim. With one dimension each bar can be filled as well as
//! is possible at all, so the search empties a few bars and fills them again exactly.

use crate::solve::{Best, Budget, Dir, Problem, Rng, Shared, Tree};
use crate::units::Nm;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

#[derive(Clone)]
struct Bar {
    bin: usize,
    rest: Nm,
    items: Vec<u32>,
}

#[derive(Clone)]
struct State {
    bars: Vec<Bar>,
    used: Vec<u32>,
    weight: i128,
    /// How many of each item are not placed.
    out: Vec<u32>,
}

struct Fill<'a> {
    size: &'a [Nm],
    /// Items by falling size.
    order: &'a [u32],
    left: usize,
    pick: Vec<u32>,
    best: Vec<u32>,
    best_rest: Nm,
}

impl Fill<'_> {
    /// Largest items first; stops at a perfect fit or when the allowance is used up.
    fn go(&mut self, from: usize, rest: Nm, out: &mut [u32]) -> bool {
        if rest < self.best_rest {
            self.best_rest = rest;
            self.best.clone_from(&self.pick);
        }
        if rest == 0 || self.left == 0 {
            return true;
        }
        for i in from..self.order.len() {
            let it = self.order[i] as usize;
            if out[it] == 0 || self.size[it] > rest {
                continue;
            }
            self.left = self.left.saturating_sub(1);
            out[it] -= 1;
            self.pick.push(it as u32);
            let stop = self.go(i, rest - self.size[it], out);
            self.pick.pop();
            out[it] += 1;
            if stop {
                return true;
            }
        }
        false
    }
}

struct Search<'a> {
    p: &'a Problem,
    rng: Rng,
    size: Vec<Nm>,
    order: Vec<u32>,
    unit: f64,
}

impl Search<'_> {
    fn blank(&self) -> State {
        State {
            bars: vec![],
            used: vec![0; self.p.bins.len()],
            weight: 0,
            out: self.p.items.iter().map(|i| i.qty).collect(),
        }
    }

    fn fill(&mut self, s: &mut State, at: usize) {
        // Now and then start with a random part, so that awkward ones get their turn.
        if self.rng.unit() < 0.5 {
            let n = self.rng.below(self.order.len());
            let it = (0..self.order.len()).map(|i| self.order[(i + n) % self.order.len()] as usize);
            if let Some(it) = it.into_iter().find(|&i| s.out[i] > 0 && self.size[i] <= s.bars[at].rest) {
                s.out[it] -= 1;
                s.bars[at].rest -= self.size[it];
                s.bars[at].items.push(it as u32);
            }
        }
        let rest = s.bars[at].rest;
        let mut f = Fill {
            size: &self.size,
            order: &self.order,
            left: 400 + self.rng.below(1600),
            pick: vec![],
            best: vec![],
            best_rest: rest,
        };
        f.go(0, rest, &mut s.out);
        s.bars[at].rest = f.best_rest;
        for i in &f.best {
            s.out[*i as usize] -= 1;
        }
        s.bars[at].items.extend(f.best);
    }

    fn open(&mut self, s: &mut State, limit: Option<i128>) -> bool {
        let p = self.p;
        let Some(&big) = self.order.iter().find(|&&i| s.out[i as usize] > 0) else {
            return false;
        };
        let need = self.size[big as usize];
        let good: Vec<usize> = (0..p.bins.len())
            .filter(|&i| {
                let b = &p.bins[i];
                b.w >= need
                    && b.qty.is_none_or(|q| s.used[i] < q)
                    && limit.is_none_or(|l| s.weight + b.weight <= l)
            })
            .collect();
        if good.is_empty() {
            return false;
        }
        let i = if self.rng.unit() < 0.5 {
            good[self.rng.below(good.len())]
        } else {
            let per = |i: usize| p.bins[i].weight as f64 / p.bins[i].w as f64;
            good.into_iter().min_by(|&a, &b| per(a).total_cmp(&per(b))).unwrap_or(0)
        };
        s.used[i] += 1;
        s.weight += p.bins[i].weight;
        s.bars.push(Bar { bin: i, rest: p.bins[i].w, items: vec![] });
        true
    }

    fn close(&self, s: &mut State, at: usize) {
        let b = s.bars.swap_remove(at);
        for i in b.items {
            s.out[i as usize] += 1;
        }
        s.used[b.bin] -= 1;
        s.weight -= self.p.bins[b.bin].weight;
    }

    fn all_placed(s: &State) -> bool {
        s.out.iter().all(|n| *n == 0)
    }

    fn build(&mut self, s: &mut State, limit: Option<i128>) {
        while !Self::all_placed(s) && self.open(s, limit) {
            let at = s.bars.len() - 1;
            self.fill(s, at);
        }
    }

    fn step(&mut self, s: &mut State, limit: Option<i128>) {
        if s.bars.is_empty() {
            return self.build(s, limit);
        }
        let n = 1 + self.rng.below(5.min(s.bars.len()));
        // Empty some bars, sometimes giving one up for another size.
        let mut picked: Vec<usize> = vec![];
        for _ in 0..n {
            let mut i = self.rng.below(s.bars.len());
            if s.bars[i].rest == 0 && self.rng.unit() < 0.5 {
                i = self.rng.below(s.bars.len());
            }
            if !picked.contains(&i) {
                picked.push(i);
            }
        }
        let trade = self.p.bins.len() > 1 && self.rng.unit() < 0.4;
        if trade {
            picked.sort_unstable();
            for i in picked.into_iter().rev() {
                self.close(s, i);
            }
        } else {
            for &i in &picked {
                for it in std::mem::take(&mut s.bars[i].items) {
                    s.out[it as usize] += 1;
                }
                s.bars[i].rest = self.p.bins[s.bars[i].bin].w;
            }
            for i in picked {
                self.fill(s, i);
            }
        }
        self.build(s, limit);
        while let Some(i) = s.bars.iter().position(|b| b.items.is_empty()) {
            self.close(s, i);
        }
    }

    fn missing(&self, s: &State) -> f64 {
        s.out.iter().zip(&self.size).map(|(n, l)| *n as f64 * *l as f64 / self.unit).sum()
    }
    fn quality(&self, s: &State) -> f64 {
        -s.bars.iter().filter(|b| !self.p.bins[b.bin].free).map(|b| (b.rest as f64 / self.unit).powi(2)).sum::<f64>()
    }

    fn keep(&self, s: &State, shared: &Shared) {
        let (missing, quality) = (self.missing(s), self.quality(s));
        let mut b = shared.best.lock().unwrap_or_else(|p| p.into_inner());
        if b.as_ref().is_some_and(|b| b.beats(missing, s.weight, quality)) {
            return;
        }
        let trees = s
            .bars
            .iter()
            .map(|b| {
                let bin = &self.p.bins[b.bin];
                let items = b.items.iter().map(|&i| (i, self.size[i as usize]));
                Tree::row(b.bin, bin.w, bin.h, Dir::X, items)
            })
            .collect();
        let out = s.out.iter().enumerate().flat_map(|(i, n)| std::iter::repeat_n(i as u32, *n as usize));
        *b = Some(Best { trees, out: out.collect(), missing, weight: s.weight, quality });
    }

    fn take(&self, shared: &Shared) -> State {
        let mut s = self.blank();
        let b = shared.best.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(b) = b.as_ref() {
            for t in &b.trees {
                let items = t.items();
                let used: Nm = items.iter().map(|i| self.size[*i as usize]).sum();
                for i in &items {
                    s.out[*i as usize] -= 1;
                }
                s.used[t.bin] += 1;
                s.weight += self.p.bins[t.bin].weight;
                s.bars.push(Bar { bin: t.bin, rest: self.p.bins[t.bin].w - used, items });
            }
        }
        s
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn worker(
    p: &Problem,
    seed: u64,
    budget: Budget,
    start: Instant,
    least: i128,
    shared: &Shared,
    cancel: &AtomicBool,
    seen: Option<&(dyn Fn(f64, i128, usize) + Sync)>,
) -> u64 {
    let size: Vec<Nm> = p.items.iter().map(|i| i.w).collect();
    let mut order: Vec<u32> = (0..size.len() as u32).collect();
    order.sort_by_key(|i| std::cmp::Reverse(size[*i as usize]));
    let unit = p.bins.iter().map(|b| b.w as f64).fold(1.0, f64::max);
    let mut s = Search { p, rng: Rng(seed), size, order, unit };
    let share = |n: u64| match budget.rounds {
        Some(r) => n as f64 / r.max(1) as f64,
        None => start.elapsed().as_secs_f64() / budget.time.as_secs_f64().max(1e-3),
    };
    let mut n = 0;
    for _ in 0..12 {
        let mut fresh = s.blank();
        s.build(&mut fresh, None);
        s.keep(&fresh, shared);
        n += 1;
        if cancel.load(Relaxed) {
            return n;
        }
    }
    let report = |n: u64, w: i128, c: usize| {
        if let Some(f) = seen
            && n.is_multiple_of(256)
        {
            f(share(n).min(1.0), w, c);
        }
    };
    while !cancel.load(Relaxed) && share(n) < 0.8 {
        let mut now = s.take(shared);
        let whole = Search::all_placed(&now);
        if whole && now.weight <= least {
            break;
        }
        let limit = whole.then(|| now.weight - 1);
        while limit.is_some_and(|l| now.weight > l) {
            let i = s.rng.below(now.bars.len());
            s.close(&mut now, i);
        }
        let score = |s: &Search, x: &State| s.missing(x) + 0.02 * s.quality(x);
        let mut at = score(&s, &now);
        let mut memory = [at; 200];
        let mut least_missing = f64::INFINITY;
        loop {
            n += 1;
            if n.is_multiple_of(16) {
                if cancel.load(Relaxed) || share(n) >= 0.8 {
                    break;
                }
                let b = shared.best.lock().unwrap_or_else(|p| p.into_inner());
                if let Some(b) = b.as_ref() {
                    report(n, b.weight, b.trees.len());
                    if b.out.is_empty() && limit.is_none_or(|l| b.weight <= l) {
                        break;
                    }
                }
            }
            let mut next = now.clone();
            s.step(&mut next, limit);
            if Search::all_placed(&next) {
                s.keep(&next, shared);
                break;
            }
            let m = s.missing(&next);
            if limit.is_none() && m < least_missing {
                least_missing = m;
                s.keep(&next, shared);
            }
            let sc = score(&s, &next);
            let slot = (n % 200) as usize;
            if sc <= at || sc <= memory[slot] {
                now = next;
                at = sc;
            }
            memory[slot] = memory[slot].min(at);
        }
    }
    let mut now = s.take(shared);
    if Search::all_placed(&now) {
        let limit = Some(now.weight);
        let mut at = s.quality(&now);
        let from = share(n);
        loop {
            n += 1;
            if n.is_multiple_of(16) {
                let t = share(n);
                if cancel.load(Relaxed) || t >= 1.0 || (budget.rounds.is_none() && now.weight <= least && t > from + 0.3) {
                    break;
                }
                report(n, now.weight, now.bars.len());
            }
            let mut next = now.clone();
            s.step(&mut next, limit);
            if !Search::all_placed(&next) {
                continue;
            }
            let q = s.quality(&next);
            if next.weight < now.weight || q <= at || s.rng.unit() < 0.01 * (1.0 - share(n)) {
                now = next;
                at = q;
                s.keep(&now, shared);
            }
        }
    }
    n
}
