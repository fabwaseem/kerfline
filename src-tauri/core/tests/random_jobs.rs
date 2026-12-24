// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Thousands of invented jobs, each planned and then sawn on paper by the checker.
//! `KERFLINE_PLANS=<file>` also writes them out for `scripts/check_plans.py`, which
//! repeats the check in another language.

mod common;

use common::*;
use kerfline_core::check::check;
use kerfline_core::model::*;
use kerfline_core::plan::*;
use kerfline_core::solve::Budget;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn plan(c: &Case, rounds: u64, seed: u64) -> Plan {
    let r = Request { job: &c.0, materials: &c.1, offcuts: &c.2, tapes: &c.3 };
    let b = Budget { time: Duration::from_secs(60), rounds: Some(rounds), threads: 1, seed };
    make(&r, b, &AtomicBool::new(false), &|_, _, _| {})
}

fn jobs() -> u64 {
    std::env::var("KERFLINE_JOBS").ok().and_then(|s| s.parse().ok()).unwrap_or(4000)
}

#[test]
fn every_plan_can_really_be_cut() {
    let out = std::env::var_os("KERFLINE_PLANS").map(|f| Mutex::new(std::io::BufWriter::new(std::fs::File::create(f).unwrap())));
    let total = Mutex::new((0usize, 0usize, 0usize));
    std::thread::scope(|s| {
        for t in 0..4 {
            let (out, total) = (&out, &total);
            s.spawn(move || {
                for seed in (t..jobs()).step_by(4) {
                    let c = case(seed);
                    let p = plan(&c, if seed % 50 == 0 { 3000 } else { 250 }, seed);
                    match check(&c.0, &c.1, &c.2, &c.3, &p) {
                        Ok(r) => {
                            let mut t = total.lock().unwrap();
                            *t = (t.0 + r.sheets, t.1 + r.cuts, t.2 + r.parts);
                        }
                        Err(e) => panic!("job {seed}: {e:#?}"),
                    }
                    if let Some(o) = out {
                        let line = serde_json::json!({"seed": seed, "job": c.0, "materials": c.1, "offcuts": c.2, "tapes": c.3, "plan": p});
                        writeln!(o.lock().unwrap(), "{line}").unwrap();
                    }
                }
            });
        }
    });
    let t = total.into_inner().unwrap();
    println!("{} jobs: {} sheets, {} cuts, {} parts, all possible", jobs(), t.0, t.1, t.2);
    assert!(t.2 > 1000);
}

/// A checker that never complains proves nothing, so damage good plans in every way.
#[test]
fn the_checker_catches_every_kind_of_damage() {
    let mut caught = [0; 11];
    for seed in 0..400 {
        let c = case(seed);
        let good = plan(&c, 60, seed);
        assert!(check(&c.0, &c.1, &c.2, &c.3, &good).is_ok());
        for (kind, seen) in caught.iter_mut().enumerate() {
            let mut p = good.clone();
            let mut job = c.0.clone();
            let Some(s) = p.materials.iter_mut().flat_map(|m| m.sheets.iter_mut()).find(|s| s.placed.len() > 1 && s.cuts.len() > 1)
            else {
                continue;
            };
            match kind {
                0 => s.placed[0].rect.x += 1,
                1 => s.placed[0].rect.l -= 1,
                2 => s.cuts[0].at += 1,
                3 => {
                    s.cuts.pop();
                }
                4 => {
                    s.placed.pop();
                }
                5 => {
                    let again = s.placed[0].clone();
                    s.placed.push(again);
                }
                6 => {
                    let n = s.cuts.len();
                    if s.cuts[0].piece == s.cuts[n - 1].piece {
                        continue;
                    }
                    s.cuts.swap(0, n - 1);
                }
                7 => s.length += 1,
                8 => s.placed[0].turned = !s.placed[0].turned,
                9 => {
                    let part = job.parts.iter_mut().find(|x| x.id == s.placed[0].part_id).unwrap();
                    part.length += 1;
                }
                _ => {
                    if s.left.is_empty() {
                        continue;
                    }
                    s.left.remove(0);
                }
            }
            if kind == 8 {
                let q = job.parts.iter().find(|x| x.id == s.placed[0].part_id).unwrap();
                if s.placed[0].rect.l == s.placed[0].rect.w && q.grain == PartGrain::Any {
                    continue;
                }
            }
            assert!(check(&job, &c.1, &c.2, &c.3, &p).is_err(), "damage {kind} of job {seed} went unnoticed");
            *seen += 1;
        }
    }
    println!("caught: {caught:?}");
    assert!(caught.iter().all(|n| *n > 50), "{caught:?}");
}

fn one(length: i64, width: i64, kerf: i64, parts: &[(i64, i64, u32)]) -> Case {
    let m = Material {
        id: "m".into(),
        kerf,
        sizes: vec![Size { id: "s".into(), length, width, buy: true, ..Default::default() }],
        ..Default::default()
    };
    let parts = parts
        .iter()
        .enumerate()
        .map(|(i, p)| Part { id: format!("{i}"), qty: p.2, length: p.0, width: p.1, material_id: "m".into(), ..Default::default() })
        .collect();
    (Job { parts, ..Default::default() }, vec![m], vec![], vec![])
}

#[test]
fn exact_fits_to_the_last_nanometre() {
    // Four parts and three saw cuts fill the sheet exactly.
    let k = 3_175_000;
    let part = 609_600_000 - k;
    let length = 4 * part + 3 * k;
    for (extra, sheets) in [(0, 1), (-1, 2)] {
        let c = one(length + extra, part, k, &[(part, part, 4)]);
        let p = plan(&c, 200, 1);
        check(&c.0, &c.1, &c.2, &c.3, &p).unwrap();
        assert_eq!(p.materials[0].sheets.len(), sheets, "{extra} nm");
        assert!(p.materials[0].unplaced.is_empty());
    }
    // A part of exactly the sheet needs no cut at all.
    let c = one(part, part, k, &[(part, part, 1)]);
    let p = plan(&c, 50, 1);
    assert!(p.materials[0].sheets[0].cuts.is_empty() && p.materials[0].proven);
    // One nanometre larger does not fit, and the plan says so.
    let c = one(part, part, k, &[(part + 1, part, 1)]);
    let p = plan(&c, 50, 1);
    assert!(p.materials[0].sheets.is_empty());
    assert!(p.materials[0].unplaced[0].reason.contains("larger than every piece"));
    check(&c.0, &c.1, &c.2, &c.3, &p).unwrap();
}

#[test]
fn easy_plans_change_direction_at_most_twice() {
    for seed in 0..300 {
        let mut c = case(seed);
        c.0.options.objective = Objective::Easy;
        let p = plan(&c, 150, seed);
        for s in p.materials.iter().flat_map(|m| &m.sheets) {
            // Follow each piece through the cuts that made it.
            for r in s.placed.iter().map(|p| p.rect) {
                let mut turns = 0;
                let mut last = None;
                for c in s.cuts.iter().filter(|c| !c.trim) {
                    let q = c.piece;
                    let inside = q.x <= r.x && q.y <= r.y && q.x + q.l >= r.x + r.l && q.y + q.w >= r.y + r.w;
                    if inside && last != Some(c.axis) {
                        turns += 1;
                        last = Some(c.axis);
                    }
                }
                assert!(turns <= 3, "job {seed}");
            }
        }
    }
}
