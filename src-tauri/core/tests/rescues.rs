// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Jobs that go wrong halfway, replanned from what is left and sawn on paper again.
//! `KERFLINE_PLANS=<file>` also writes them out for `scripts/check_plans.py`.

mod common;

use common::*;
use kerfline_core::check::check;
use kerfline_core::model::*;
use kerfline_core::plan::*;
use kerfline_core::rescue::*;
use kerfline_core::solve::Budget;
use kerfline_core::units::MM;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn budget(rounds: u64, seed: u64) -> Budget {
    Budget { time: Duration::from_secs(60), rounds: Some(rounds), threads: 1, seed }
}
fn ask(c: &Case) -> Request<'_> {
    Request { job: &c.0, materials: &c.1, offcuts: &c.2, tapes: &c.3 }
}
fn first(c: &Case, seed: u64) -> Plan {
    make(&ask(c), budget(150, seed), &AtomicBool::new(false), &|_, _, _| {})
}
fn go(c: &Case, p: &Plan, at: &Progress, t: &Trouble, anew: bool, seed: u64) -> Result<Rescue, String> {
    rescue(&ask(c), p, at, t, anew, budget(150, seed), &AtomicBool::new(false), &|_, _, _| {})
}

/// Saw on for a while: some sheets done, some begun, some not touched.
fn saw_on(r: &mut R, p: &Plan, at: &mut Progress) {
    for m in &p.materials {
        for (n, s) in m.sheets.iter().enumerate() {
            if s.closed || s.cuts.is_empty() || r.yes(35) {
                continue;
            }
            let done = at.entry(key(&m.material.id, n)).or_default();
            *done += r.n(s.cuts.len() as u64 - *done as u64 + 1) as u32;
        }
    }
}

fn mishap(r: &mut R, p: &Plan, at: &Progress) -> Trouble {
    let mut t = Trouble::default();
    if r.yes(50) {
        // A cut in the wrong place, a little or a lot.
        let begun: Vec<(String, u32, Nm)> = p
            .materials
            .iter()
            .flat_map(|m| m.sheets.iter().enumerate().map(move |(n, s)| (m, n, s)))
            .filter(|(_, _, s)| !s.closed)
            .filter_map(|(m, n, s)| {
                let done = *at.get(&key(&m.material.id, n))?;
                let c = s.cuts.get((done as usize).checked_sub(1)?)?;
                let size = if c.axis == Axis::Across { c.piece.l } else { c.piece.w };
                (size > 1).then_some((m.material.id.clone(), n as u32, size))
            })
            .collect();
        if !begun.is_empty() {
            let (material, sheet, size) = begun[r.n(begun.len() as u64) as usize].clone();
            t.wrong = Some(Wrong { material, sheet, fence: 1 + r.n(size as u64 - 1) as i64 });
        }
    }
    let lying = match bench(p, at, t.wrong.as_ref()) {
        Err(e) if e == SETTLED => {
            t.wrong = None;
            bench(p, at, None).unwrap()
        }
        l => l.unwrap(),
    };
    for x in lying {
        if r.yes(12) {
            let some = r.yes(50);
            let part = |r: &mut R, n: i64| if some { 1 + r.n(n as u64) as i64 } else { 0 };
            let (length, width) = (part(r, x.rect.l), part(r, x.rect.w));
            t.marks.push(Mark { material: x.material, sheet: x.sheet, rect: x.rect, length, width });
        }
    }
    t
}
type Nm = i64;

fn change(r: &mut R, c: &mut Case) {
    for p in &mut c.0.parts {
        match r.n(12) {
            0 => p.qty += 1 + r.n(2) as u32,
            1 => p.qty = p.qty.saturating_sub(1),
            2 => p.length += (r.n(80) as i64 - 40) * MM,
            _ => {}
        }
        p.length = p.length.max(10 * MM);
    }
}

#[test]
fn every_rescue_can_really_be_cut() {
    let out = std::env::var_os("KERFLINE_PLANS").map(|f| Mutex::new(std::io::BufWriter::new(std::fs::File::create(f).unwrap())));
    let jobs: u64 = std::env::var("KERFLINE_JOBS").ok().and_then(|s| s.parse().ok()).unwrap_or(2000);
    let total = Mutex::new([0u64; 6]);
    std::thread::scope(|s| {
        for t in 0..4 {
            let (out, total) = (&out, &total);
            s.spawn(move || {
                for seed in (t..jobs).step_by(4) {
                    let mut c = case(seed);
                    let mut r = R(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
                    let mut p = first(&c, seed);
                    let mut at = Progress::new();
                    let mut sum = [0u64; 6];
                    for round in 0..4 {
                        saw_on(&mut r, &p, &mut at);
                        let trouble = mishap(&mut r, &p, &at);
                        if r.yes(30) {
                            change(&mut r, &mut c);
                        }
                        let good: u32 = p.materials.iter().map(|m| m.sheets.len() as u32).sum();
                        let anew = r.yes(50);
                        let x = go(&c, &p, &at, &trouble, anew, seed + round).unwrap_or_else(|e| panic!("job {seed}, round {round}: {e}\n{trouble:?}"));
                        match check(&c.0, &c.1, &c.2, &c.3, &x.plan) {
                            Ok(k) => sum[1] += k.cuts as u64,
                            Err(e) => panic!("job {seed}, round {round}, anew {anew}: {e:#?}\n{trouble:?}"),
                        }
                        // What was sawn stays sawn: no sheet that was begun disappears.
                        let begun = |p: &Plan, at: &Progress| -> usize {
                            p.materials
                                .iter()
                                .flat_map(|m| m.sheets.iter().enumerate().map(move |(n, s)| (m, n, s)))
                                .filter(|(m, n, s)| s.closed || at.get(&key(&m.material.id, *n)).is_some_and(|d| *d > 0))
                                .count()
                        };
                        assert!(begun(&x.plan, &x.progress) >= begun(&p, &at), "job {seed}: a begun sheet was lost ({good})");
                        // Numbers on parts are never given twice.
                        for q in &c.0.parts {
                            let mut n: Vec<u32> = x.plan.materials.iter().flat_map(|m| &m.sheets).flat_map(|s| &s.placed).filter(|y| y.part_id == q.id).map(|y| y.copy).collect();
                            let all = n.len();
                            n.sort_unstable();
                            n.dedup();
                            assert!(n.len() == all && n.iter().all(|k| (1..=q.qty).contains(k)), "job {seed}: numbers {n:?}");
                        }
                        sum[0] += 1;
                        sum[2] += x.pieces as u64;
                        sum[3] += x.again as u64;
                        sum[4] += trouble.wrong.is_some() as u64;
                        sum[5] += x.plan.materials.iter().flat_map(|m| &m.sheets).filter(|s| s.piece.is_some()).map(|s| s.placed.len() as u64).sum::<u64>();
                        (p, at) = (x.plan, x.progress);
                        if let Some(o) = out {
                            let line = serde_json::json!({"seed": seed, "job": c.0, "materials": c.1, "offcuts": c.2, "tapes": c.3, "plan": p});
                            writeln!(o.lock().unwrap(), "{line}").unwrap();
                        }
                    }
                    let mut t = total.lock().unwrap();
                    for (a, b) in t.iter_mut().zip(sum) {
                        *a += b;
                    }
                }
            });
        }
    });
    let t = total.into_inner().unwrap();
    println!(
        "{} rescues of {jobs} jobs: {} cuts, {} pieces sawn again into {} parts, {} spoiled parts, {} wrong cuts, all possible",
        t[0], t[1], t[2], t[5], t[3], t[4]
    );
    assert!(t[2] > 100 && t[3] > 100 && t[4] > 100);
}

/// The checker must notice a rescue that cheats.
#[test]
fn a_cheating_rescue_is_caught() {
    let mut caught = [0; 6];
    for seed in 0..1200 {
        let c = case(seed);
        let mut r = R(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
        let p = first(&c, seed);
        let mut at = Progress::new();
        saw_on(&mut r, &p, &mut at);
        let t = mishap(&mut r, &p, &at);
        let x = go(&c, &p, &at, &t, true, seed).unwrap().plan;
        check(&c.0, &c.1, &c.2, &c.3, &x).unwrap();
        for (kind, seen) in caught.iter_mut().enumerate() {
            let mut p = x.clone();
            let Some(m) = p.materials.iter_mut().find(|m| m.sheets.iter().any(|s| s.piece.is_some())) else { continue };
            let n = m.sheets.iter().position(|s| s.piece.is_some()).unwrap();
            let from = m.sheets[n].piece.as_ref().unwrap().sheet as usize;
            let g = m.sheets[from].moved.iter().position(|x| x.id == m.sheets[n].stock_id).unwrap();
            match kind {
                // A piece larger than it is, from nowhere, sawn twice, or with a raw edge kept quiet.
                0 => {
                    m.sheets[from].moved[g].length += 1;
                    m.sheets[n].length += 1;
                }
                1 => m.sheets[from].moved.clear(),
                2 => {
                    let again = m.sheets[n].clone();
                    m.sheets.push(again);
                }
                3 => {
                    let t = &mut m.sheets[n].piece.as_mut().unwrap().trim;
                    if t.left == 0 {
                        continue;
                    }
                    t.left = 0;
                }
                4 => {
                    let rect = m.sheets[from].moved[g].rect;
                    m.sheets[from].left.push(Left { rect, keep: true });
                }
                _ => m.sheets[n].cost = 1,
            }
            assert!(check(&c.0, &c.1, &c.2, &c.3, &p).is_err(), "trick {kind} of job {seed} went unnoticed");
            *seen += 1;
        }
    }
    println!("caught: {caught:?}");
    assert!(caught.iter().all(|n| *n > 10), "{caught:?}");
}

/// Even when a new sheet is needed anyway, good wood on the bench is used first.
#[test]
fn the_bench_goes_before_a_new_sheet() {
    let m = Material {
        id: "m".into(),
        kerf: 3 * MM,
        grain: SheetGrain::None,
        sizes: vec![Size { id: "s".into(), length: 2400 * MM, width: 1200 * MM, cost: 5000, buy: true, ..Default::default() }],
        ..Default::default()
    };
    let part = |id: &str, l: i64, w: i64, qty: u32| Part { id: id.into(), label: id.into(), qty, length: l * MM, width: w * MM, material_id: "m".into(), ..Default::default() };
    let job = Job { parts: vec![part("side", 1190, 560, 4)], ..Default::default() };
    let c: Case = (job, vec![m], vec![], vec![]);
    let p = first(&c, 1);
    assert_eq!(p.materials[0].sheets.len(), 1);
    // One cut made: two halves lie there, each good for two sides. One of them is spoiled.
    let at = Progress::from([(key("m", 0), 1)]);
    let halves = bench(&p, &at, None).unwrap();
    assert_eq!(halves.len(), 2);
    let marks = vec![Mark { material: "m".into(), sheet: 0, rect: halves[0].rect, length: 0, width: 0 }];
    for anew in [false, true] {
        let x = go(&c, &p, &at, &Trouble { wrong: None, marks: marks.clone() }, anew, 3).unwrap();
        check(&c.0, &c.1, &c.2, &c.3, &x.plan).unwrap();
        assert_eq!((x.sheets, x.pieces), (1, 1), "the good half must be used");
    }
}

/// Worked out by hand: a door cut short, and the shelf that saves the sheet.
#[test]
fn a_door_cut_short() {
    let m = Material {
        id: "m".into(),
        kerf: 3 * MM,
        grain: SheetGrain::None,
        sizes: vec![Size { id: "s".into(), length: 2000 * MM, width: 600 * MM, cost: 5000, buy: true, ..Default::default() }],
        ..Default::default()
    };
    let part = |id: &str, l: i64| Part { id: id.into(), label: id.into(), qty: 1, length: l * MM, width: 600 * MM, material_id: "m".into(), ..Default::default() };
    let job = Job { parts: vec![part("door", 900), part("shelf", 700)], ..Default::default() };
    let c: Case = (job, vec![m], vec![], vec![]);
    let p = first(&c, 1);
    assert_eq!(p.materials[0].sheets.len(), 1);
    assert_eq!(p.materials[0].sheets[0].cuts[0].fence, 900 * MM);
    // The door came off at 800 instead of 900: 800 and 1197 are on the bench.
    let at = Progress::from([(key("m", 0), 1)]);
    let t = Trouble { wrong: Some(Wrong { material: "m".into(), sheet: 0, fence: 800 * MM }), marks: vec![] };
    let x = go(&c, &p, &at, &t, false, 1).unwrap();
    check(&c.0, &c.1, &c.2, &c.3, &x.plan).unwrap();
    assert_eq!((x.sheets, x.cost, x.pieces, x.missing), (0, 0, 2, 0));
    let s = &x.plan.materials[0].sheets;
    assert_eq!(s.len(), 3);
    let made: Vec<(i64, &str)> = s[1..].iter().map(|s| (s.length / MM, s.placed[0].part_id.as_str())).collect();
    assert!(made.contains(&(800, "shelf")) && made.contains(&(1197, "door")), "{made:?}");
}
