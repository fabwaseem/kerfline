// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Writes one of everything into `.fixtures/pages`, for looking at and for outside checks.
use kerfline_core::{costs, export, model::*, pdf, plan, solve::Budget, templates::*, units::*};
use std::sync::atomic::AtomicBool;

fn main() -> Result<(), String> {
    let mat = |id: &str, name: &str, t: i64, cost: i64| Material {
        id: id.into(),
        name: name.into(),
        thickness: t * MM,
        kerf: 3_200_000,
        trim: Trim { left: 10 * MM, right: 10 * MM, top: 10 * MM, bottom: 10 * MM },
        sizes: vec![Size { id: format!("{id}1"), name: "Full sheet".into(), length: 2440 * MM, width: 1220 * MM, cost, on_hand: 1, buy: true }],
        ..Default::default()
    };
    let mut pine = mat("pine", "Pine 45 × 70", 45, 890);
    pine.kind = Kind::Length;
    pine.sizes[0].length = 3000 * MM;
    pine.sizes[0].width = 0;
    let materials = [mat("ply", "Birch plywood 18 mm", 18, 8495), mat("back", "Birch plywood 6 mm", 6, 3450), pine];
    let tapes = [Tape { id: "t".into(), name: "Birch tape 22 mm".into(), thickness: MM / 2, cost_per_m: 85 }];
    let mut parts = vec![];
    for (shape, name, w, h, d, shelves, doors, qty) in [
        (Shape::Base, "Sink base", 900, 720, 560, 0, 2, 1),
        (Shape::Base, "Drawer base", 600, 720, 560, 1, 1, 2),
        (Shape::Wall, "Wall unit", 800, 700, 320, 2, 2, 2),
        (Shape::Drawer, "Drawer", 550, 140, 500, 0, 0, 4),
    ] {
        let s = Spec {
            shape, name: name.into(), qty, width: w * MM, height: h * MM, depth: d * MM,
            material_id: "ply".into(), back_id: "back".into(), front_id: "ply".into(),
            shelves, doors, kick: 100 * MM, gap: 3 * MM, tape_id: Some("t".into()),
        };
        parts.extend(build(&s, &materials, Unit::Mm)?.parts);
    }
    parts.push(Part { label: "Spacer".into(), qty: 6, length: 60 * MM, width: 40 * MM, material_id: "ply".into(), ..Default::default() });
    for (l, q) in [(820, 6), (1140, 4), (365, 9)] {
        parts.push(Part { label: format!("Stud {l}"), qty: q, length: l * MM, material_id: "pine".into(), ..Default::default() });
    }
    for (i, p) in parts.iter_mut().enumerate() {
        p.id = i.to_string();
    }
    let job = Job {
        name: "Larsen kitchen".into(),
        client: "M. Larsen\n12 Harbour Road".into(),
        parts,
        costing: Costing { extras: vec![Extra { id: "1".into(), name: "Hinge, soft close".into(), qty: 12, cost: 320 }], minutes: 900, rate: 4500, markup: 1500, tax: 1900, note: "Valid for 30 days.".into() },
        ..Default::default()
    };
    let r = plan::Request { job: &job, materials: &materials, offcuts: &[], tapes: &tapes };
    let b = Budget { time: std::time::Duration::from_secs(2), rounds: None, threads: 4, seed: 1 };
    let p = plan::make(&r, b, &AtomicBool::new(false), &|_, _, _| {});
    let done = kerfline_core::check::check(&job, &materials, &[], &tapes, &p).map_err(|e| e.join("\n"))?;
    println!("{done:?}");
    let c = costs::costs(&job.costing, &p, &materials, &tapes);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.fixtures/pages");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let save = |n: &str, b: &[u8]| std::fs::write(dir.join(n), b).map_err(|e| e.to_string());
    let shop = pdf::Shop { name: "Hollis Joinery".into(), address: "Unit 4, Mill Lane\nStroud GL5 1AA".into(), contact: "hello@hollis.example".into() };
    let all = pdf::Print { diagrams: true, cut_list: true, quote: true, shopping: true, ..Default::default() };
    let mut files = vec![("all".to_string(), all)];
    for k in pdf::label_kinds() {
        files.push((format!("labels-{}", k.id), pdf::Print { labels: Some(k.id), skip: 2, ..Default::default() }));
    }
    for (n, w) in files {
        let bytes = pdf::render(&w, &job, &p, &c, &shop, "GBP", "24 Dec 2026")?;
        save(&format!("{n}.pdf"), &bytes)?;
        for i in 0..pdf::page_sizes(bytes.clone())?.len().min(if n == "all" { 14 } else { 1 }) {
            save(&format!("{n}-{}.png", i + 1), &pdf::page_png(bytes.clone(), i, 1.5)?)?;
        }
    }
    for (n, u) in [("mm", Unit::Mm), ("in", Unit::In)] {
        save(&format!("plan-{n}.dxf"), export::dxf(&p, u).as_bytes())?;
    }
    save("parts.csv", &export::parts_csv(&job, &materials, &tapes)?)?;
    save("cuts.csv", &export::cuts_csv(&p, Unit::Mm)?)?;
    save("shopping.csv", &export::shopping_csv(&c, Unit::Mm, "GBP")?)?;
    save("plan.json", serde_json::to_string(&p).map_err(|e| e.to_string())?.as_bytes())
}
