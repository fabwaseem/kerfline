// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Files and jobs that nobody sane would make must be refused, or handled, quickly.
use kerfline_core::check::check;
use kerfline_core::model::*;
use kerfline_core::plan::{Request, make};
use kerfline_core::solve::Budget;
use kerfline_core::table;
use kerfline_core::units::{MM, Unit};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

#[test]
fn hostile_tables_never_crash() {
    let t0 = Instant::now();
    let long = "A".repeat(3 << 20);
    let quotes = "\"".repeat(1 << 20);
    let wide = vec!["1"; 200_000].join(",");
    let deep = "Side,1,2\n".repeat(200_000);
    let odd = "Name\tQty\tLength\n\u{0}\u{202e}=cmd|' /C calc'!A0\t99999999999999999999\t1/0\nx\t-5\t1e999\n";
    for x in [&long, &quotes, &wide, &deep, odd, "", "\u{feff}", "\r\r\r", ",,,,\n,,,"] {
        if let Ok(t) = table::read(x) {
            for u in [Unit::Mm, Unit::In] {
                for p in table::parts(&t, u, &[], &[], "").parts {
                    assert!(p.length >= 0 && p.width >= 0);
                }
            }
        }
    }
    let _ = table::read(&table::decode(&[0xff, 0xfe, 0x00, 0xd8, 0x41]));
    let _ = table::read(&table::decode(&(0..=255u8).cycle().take(1 << 20).collect::<Vec<_>>()));
    assert!(t0.elapsed().as_secs() < 20, "{:?}", t0.elapsed());
}

/// The largest job that the app accepts still gives a sound plan in reasonable time.
#[test]
fn ten_thousand_parts() {
    let part = |i: usize| Part {
        id: i.to_string(),
        label: format!("P{i}"),
        qty: 20,
        length: (120 + (i as i64 * 37) % 900) * MM,
        width: (60 + (i as i64 * 53) % 500) * MM,
        material_id: "m".into(),
        ..Default::default()
    };
    let job = Job { parts: (0..500).map(part).collect(), ..Default::default() };
    let m = [Material {
        id: "m".into(),
        kerf: 3 * MM,
        sizes: vec![Size { id: "s".into(), length: 2440 * MM, width: 1220 * MM, buy: true, ..Default::default() }],
        ..Default::default()
    }];
    let r = Request { job: &job, materials: &m, offcuts: &[], tapes: &[] };
    let t0 = Instant::now();
    let p = make(&r, Budget { time: Duration::from_secs(3), rounds: None, threads: 2, seed: 1 }, &AtomicBool::new(false), &|_, _, _| {});
    let took = t0.elapsed();
    check(&job, &m, &[], &[], &p).unwrap();
    assert!(p.materials[0].unplaced.is_empty());
    println!("10000 parts on {} sheets in {took:?}, asked for 3 s", p.materials[0].sheets.len());
}
