// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Published benchmarks: `cargo run --release --example bench -- <what> <seconds per case> <cases at once>`
use kerfline_core::solve::*;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

fn numbers(t: &str) -> Vec<i64> {
    t.split_whitespace().filter_map(|w| w.parse().ok()).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let what = a.first().map(String::as_str).unwrap_or("fixed");
    let secs: f64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let at_once: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let every: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.fixtures/bench");
    // name, best known (0: none), problem
    let mut cases: Vec<(String, i64, Problem)> = vec![];
    if what == "bars" {
        for f in 1..=8 {
            let t = std::fs::read_to_string(dir.join(format!("orlib/binpack{f}.txt"))).expect("binpack file");
            let mut w = t.split_whitespace();
            let count: usize = w.next().unwrap().parse().unwrap();
            for _ in 0..count {
                let name = w.next().unwrap().to_string();
                let mut num = || (w.next().unwrap().parse::<f64>().unwrap() * 10.0).round() as i64;
                let (cap, n, best) = (num(), num() / 10, num() / 10);
                let items = (0..n).map(|_| Item { w: num(), h: 1, qty: 1, upright: true, turned: false }).collect();
                let p = Problem { bins: vec![Bin { w: cap, h: 1, qty: None, weight: 1, free: false }], items, kerf: 0, first: None, levels: 99 };
                cases.push((name, best, p));
            }
        }
    } else {
        let mut files: Vec<_> = std::fs::read_dir(dir.join("class/CLASS/CLASS")).expect("class files").flatten().map(|f| f.path()).collect();
        files.sort();
        for f in files.iter().filter(|f| f.extension().is_some_and(|e| e == "ins2D")) {
            let v = numbers(&std::fs::read_to_string(f).unwrap());
            let items = v[3..]
                .chunks(6)
                .map(|c| Item { w: c[1], h: c[2], qty: c[3] as u32, upright: true, turned: what == "turn" && c[1] != c[2] })
                .collect();
            let p = Problem { bins: vec![Bin { w: v[1], h: v[2], qty: None, weight: 1, free: false }], items, kerf: 0, first: None, levels: 99 };
            cases.push((f.file_stem().unwrap().to_string_lossy().into(), 0, p));
        }
    }
    let cases: Vec<_> = cases.into_iter().step_by(every).collect();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(vec![(0i64, false, 0u64); cases.len()]);
    std::thread::scope(|s| {
        for _ in 0..at_once {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some((_, _, p)) = cases.get(i) else { return };
                    let b = Budget { time: Duration::from_secs_f64(secs), rounds: None, threads: 1, seed: 7 };
                    let r = solve(p, b, &AtomicBool::new(false), &|_, _, _| {});
                    assert!(r.out.is_empty());
                    done.lock().unwrap()[i] = (r.weight as i64, r.proven, r.rounds);
                }
            });
        }
    });
    let done = done.into_inner().unwrap();
    let group = |n: &str| n.rsplit_once('_').map_or(n, |x| x.0).to_string();
    let mut at = 0;
    while at < cases.len() {
        let g = group(&cases[at].0);
        let end = (at..cases.len()).find(|&i| group(&cases[i].0) != g).unwrap_or(cases.len());
        let sum: i64 = done[at..end].iter().map(|d| d.0).sum();
        let known: i64 = cases[at..end].iter().map(|c| c.1).sum();
        let proven = done[at..end].iter().filter(|d| d.1).count();
        let rounds: u64 = done[at..end].iter().map(|d| d.2).sum::<u64>() / (end - at) as u64;
        println!("{g:12} {sum:5} known {known:5} proven {proven:3}/{} rounds {rounds}", end - at);
        at = end;
    }
    println!("TOTAL {} known {} proven {}", done.iter().map(|d| d.0).sum::<i64>(), cases.iter().map(|c| c.1).sum::<i64>(), done.iter().filter(|d| d.1).count());
}
