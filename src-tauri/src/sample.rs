// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! The stock a new workshop starts with, and the sample workspace: a small kitchen, a
//! bookcase in inches and a workbench, planned and ready to look at.

use crate::commands::{search, verify};
use crate::db::{Setup, Store, new_id};
use crate::error::Res;
use kerfline_core::model::*;
use kerfline_core::pdf::Shop;
use kerfline_core::plan::{Plan, Request};
use kerfline_core::templates::{Shape, Spec, build};
use kerfline_core::units::{INCH, MM, Nm, SIXTY_FOURTH, Unit};
use std::sync::atomic::AtomicBool;

const TICK: Nm = SIXTY_FOURTH;

fn sheet(id: &str, name: &str, finish: Finish, thickness: Nm, sizes: &[(&str, Nm, Nm)], unit: Unit) -> Material {
    let (kerf, trim, keep) = match unit {
        Unit::Mm => (3_200_000, 5 * MM, (300 * MM, 120 * MM)),
        Unit::In => (8 * TICK, 16 * TICK, (12 * INCH, 4 * INCH)),
    };
    Material {
        id: id.into(),
        name: name.into(),
        kind: Kind::Sheet,
        finish,
        thickness,
        grain: if matches!(finish, Finish::Mdf | Finish::White) { SheetGrain::None } else { SheetGrain::Length },
        kerf,
        trim: Trim { left: trim, right: trim, top: trim, bottom: trim },
        keep_length: keep.0,
        keep_width: keep.1,
        sizes: sizes
            .iter()
            .enumerate()
            .map(|(i, s)| Size {
                id: format!("{id}-{}", i + 1),
                name: s.0.into(),
                length: s.1,
                width: s.2,
                buy: true,
                ..Default::default()
            })
            .collect(),
    }
}

fn bar(id: &str, name: &str, finish: Finish, thickness: Nm, sizes: &[(&str, Nm)], unit: Unit) -> Material {
    let all: Vec<(&str, Nm, Nm)> = sizes.iter().map(|s| (s.0, s.1, 0)).collect();
    let end = if unit == Unit::Mm { 5 * MM } else { 16 * TICK };
    Material {
        kind: Kind::Length,
        grain: SheetGrain::Length,
        trim: Trim { left: end, ..Default::default() },
        ..sheet(id, name, finish, thickness, &all, unit)
    }
}

/// Common sizes, without prices: those are the workshop's own.
pub fn starter(unit: Unit) -> Vec<Material> {
    match unit {
        Unit::Mm => vec![
            sheet("ply18", "Birch plywood 18 mm", Finish::Birch, 18 * MM, &[("Full sheet", 2440 * MM, 1220 * MM), ("Large sheet", 3050 * MM, 1525 * MM)], unit),
            sheet("ply6", "Birch plywood 6 mm", Finish::Birch, 6 * MM, &[("Full sheet", 2440 * MM, 1220 * MM)], unit),
            sheet("mdf18", "MDF 18 mm", Finish::Mdf, 18 * MM, &[("Full sheet", 2440 * MM, 1220 * MM)], unit),
            sheet("white18", "White melamine 18 mm", Finish::White, 18 * MM, &[("Full sheet", 2800 * MM, 2070 * MM)], unit),
            bar("pine4570", "Pine 45 × 70", Finish::Pine, 45 * MM, &[("2.4 m", 2400 * MM), ("3 m", 3000 * MM)], unit),
        ],
        Unit::In => vec![
            sheet("ply34", "Birch plywood 3/4", Finish::Birch, 48 * TICK, &[("4 × 8 sheet", 96 * INCH, 48 * INCH)], unit),
            sheet("ply14", "Birch plywood 1/4", Finish::Birch, 16 * TICK, &[("4 × 8 sheet", 96 * INCH, 48 * INCH)], unit),
            sheet("mdf34", "MDF 3/4", Finish::Mdf, 48 * TICK, &[("49 × 97 sheet", 97 * INCH, 49 * INCH)], unit),
            sheet("white34", "White melamine 3/4", Finish::White, 48 * TICK, &[("49 × 97 sheet", 97 * INCH, 49 * INCH)], unit),
            bar("two4", "Pine 2 × 4", Finish::Pine, 3 * INCH / 2, &[("8 ft", 96 * INCH), ("12 ft", 144 * INCH)], unit),
        ],
    }
}

pub fn tapes(unit: Unit) -> Vec<Tape> {
    let (thin, thick) = if unit == Unit::Mm { (MM / 2, MM) } else { (TICK, 2 * TICK) };
    vec![
        Tape { id: "birch".into(), name: "Birch tape".into(), thickness: thin, cost_per_m: 0 },
        Tape { id: "white".into(), name: "White ABS tape".into(), thickness: thick, cost_per_m: 0 },
    ]
}

/// Invented names and prices, in the unit and currency the user already chose.
pub fn fill(st: &Store, own: &Setup) -> Res<()> {
    let mm = Unit::Mm;
    let mut materials = starter(mm);
    materials[0].sizes[0].cost = 8495;
    materials[0].sizes[0].on_hand = 2;
    materials[0].sizes[1].cost = 13900;
    materials[0].sizes[1].buy = false;
    materials[1].sizes[0].cost = 3650;
    materials[1].sizes[0].on_hand = 1;
    materials[2].sizes[0].cost = 4200;
    materials[3].sizes[0].cost = 7650;
    materials[4].sizes[0].cost = 690;
    materials[4].sizes[1].cost = 865;
    materials[4].sizes[1].on_hand = 4;
    let mut oak = sheet("oak", "Oak veneer 19 mm", Finish::Oak, 19 * MM, &[("Full sheet", 2500 * MM, 1250 * MM)], mm);
    oak.sizes[0].cost = 14800;
    let mut walnut = sheet("walnut", "Walnut veneer 3/4", Finish::Walnut, 48 * TICK, &[("4 × 8 sheet", 96 * INCH, 48 * INCH)], Unit::In);
    walnut.sizes[0].cost = 18900;
    let mut quarter = sheet("walnut14", "Walnut plywood 1/4", Finish::Walnut, 16 * TICK, &[("4 × 8 sheet", 96 * INCH, 48 * INCH)], Unit::In);
    quarter.sizes[0].cost = 6400;
    materials.extend([oak, walnut, quarter]);
    let mut all_tapes = tapes(mm);
    all_tapes[0].cost_per_m = 85;
    all_tapes[1].cost_per_m = 60;
    all_tapes.push(Tape { id: "oak".into(), name: "Oak tape".into(), thickness: MM / 2, cost_per_m: 140 });
    all_tapes.push(Tape { id: "walnut".into(), name: "Walnut tape".into(), thickness: TICK, cost_per_m: 190 });
    let offcuts = [
        ("K1", "ply18", 1130, 402, "Hall bench"),
        ("K2", "ply18", 640, 610, "Hall bench"),
        ("K3", "ply6", 1220, 380, "Tool chest"),
        ("K4", "pine4570", 1385, 0, "Pergola"),
        ("K5", "oak", 910, 300, "Reading desk"),
    ]
    .map(|(tag, m, l, w, note)| Offcut {
        id: new_id(),
        material_id: m.into(),
        tag: tag.into(),
        length: l * MM,
        width: w * MM,
        note: note.into(),
    });
    for m in &materials {
        st.put("material", &m.id, m)?;
    }
    for t in &all_tapes {
        st.put("tape", &t.id, t)?;
    }
    for o in &offcuts {
        st.put("offcut", &o.id, o)?;
    }
    let setup = Setup {
        ready: true,
        currency: own.currency.clone(),
        unit: own.unit,
        paper: own.paper,
        label: own.label.clone(),
        shop: Shop { name: "Millpond Joinery (sample)".into(), address: "Unit 4, Mill Lane".into(), contact: "workshop@millpond.example".into() },
        rate: 4200,
        markup: 1500,
        tax: 2000,
        tag: 5,
        ..Default::default()
    };
    st.save_setup(&setup)?;

    let mut bench = vec![];
    for (label, qty, l) in [("Leg", 4, 840), ("Long rail", 4, 1410), ("Short rail", 6, 560), ("Shelf slat", 9, 600), ("Brace", 4, 385)] {
        bench.push(part(label, "Workbench", qty, l * MM, 0, "pine4570", PartGrain::Any));
    }
    bench.push(part("Top", "Workbench", 2, 1500 * MM, 600 * MM, "mdf18", PartGrain::Any));
    bench.push(part("Shelf", "Workbench", 1, 1180 * MM, 560 * MM, "mdf18", PartGrain::Any));
    let bench = Job {
        name: "Workbench".into(),
        parts: bench,
        costing: Costing { rate: 4200, ..Default::default() },
        ..Default::default()
    };

    let mut parts = vec![];
    let mut add = |shape, name: &str, (w, h, d): (Nm, Nm, Nm), shelves, doors, kick, qty, ids: [&str; 3], tape: &str, unit| -> Res<()> {
        let s = Spec {
            shape,
            name: name.into(),
            qty,
            width: w,
            height: h,
            depth: d,
            material_id: ids[0].into(),
            back_id: ids[1].into(),
            front_id: ids[2].into(),
            shelves,
            doors,
            kick,
            gap: if unit == mm { 3 * MM } else { 8 * TICK },
            tape_id: Some(tape.into()),
        };
        parts.extend(build(&s, &materials, unit)?.parts);
        Ok(())
    };
    let e = Unit::In;
    add(Shape::Bookcase, "Bookcase", (36 * INCH, 72 * INCH, 12 * INCH), 4, 0, 4 * INCH, 1, ["walnut", "walnut14", "walnut"], "walnut", e)?;
    add(Shape::Drawer, "Drawer", (33 * INCH, 6 * INCH, 10 * INCH), 0, 0, 0, 2, ["walnut", "walnut14", "walnut"], "walnut", e)?;
    let bookcase = Job {
        name: "Walnut bookcase".into(),
        client: "R. Okafor".into(),
        unit: e,
        parts: std::mem::take(&mut parts),
        costing: Costing { minutes: 780, rate: 4200, markup: 1500, tax: 2000, ..Default::default() },
        ..Default::default()
    };

    let mut add = |shape, name: &str, (w, h, d): (Nm, Nm, Nm), shelves, doors, kick, qty| -> Res<()> {
        let s = Spec {
            shape,
            name: name.into(),
            qty,
            width: w * MM,
            height: h * MM,
            depth: d * MM,
            material_id: "ply18".into(),
            back_id: "ply6".into(),
            front_id: "oak".into(),
            shelves,
            doors,
            kick: kick * MM,
            gap: 3 * MM,
            tape_id: Some("birch".into()),
        };
        let made = build(&s, &materials, mm)?.parts;
        parts.extend(made.into_iter().map(|mut p| {
            if p.material_id == "oak" {
                let t = Some("oak".to_string());
                p.edges = Edges { l1: t.clone(), l2: t.clone(), w1: t.clone(), w2: t };
            }
            p
        }));
        Ok(())
    };
    add(Shape::Base, "Sink base", (900, 760, 580), 0, 2, 100, 1)?;
    add(Shape::Base, "Corner base", (600, 760, 580), 1, 1, 100, 2)?;
    add(Shape::Wall, "Wall unit", (800, 640, 330), 2, 2, 0, 2)?;
    add(Shape::Drawer, "Cutlery drawer", (540, 110, 480), 0, 0, 0, 2)?;
    let kitchen = Job {
        name: "Harbour Lane kitchen".into(),
        client: "M. Larsen, 12 Harbour Lane".into(),
        parts,
        costing: Costing {
            extras: vec![
                Extra { id: new_id(), name: "Soft-close hinge".into(), qty: 16, cost: 340 },
                Extra { id: new_id(), name: "Drawer runner, pair".into(), qty: 2, cost: 1890 },
                Extra { id: new_id(), name: "Bar handle, 160 mm".into(), qty: 10, cost: 625 },
            ],
            minutes: 1980,
            rate: 4200,
            markup: 1500,
            tax: 2000,
            note: "Includes fitting. Worktop and appliances are not part of this quote. Valid for 30 days.".into(),
        },
        ..Default::default()
    };
    // The last one added is listed first.
    let mut jobs = [(bench, 0.6), (bookcase, 0.9), (kitchen, 1.4)];
    for p in jobs.iter_mut().flat_map(|(j, _)| &mut j.parts) {
        p.id = new_id();
    }
    // All three at once: someone is waiting to see them.
    let plans: Vec<Res<Plan>> = std::thread::scope(|t| {
        let runs: Vec<_> = jobs
            .iter()
            .map(|(j, seconds)| {
                let r = Request { job: j, materials: &materials, offcuts: &offcuts, tapes: &all_tapes };
                t.spawn(move || {
                    let p = search(&r, *seconds, &AtomicBool::new(false), &|_, _, _| {})?;
                    verify(&r, &p)?;
                    Ok(p)
                })
            })
            .collect();
        runs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("The sample could not be planned.".into()))).collect()
    });
    for ((j, _), p) in jobs.iter().zip(plans) {
        let id = st.add_job(j)?;
        st.save_plan(&id, Some(&p?))?;
    }
    Ok(())
}

fn part(label: &str, group: &str, qty: u32, length: Nm, width: Nm, material: &str, grain: PartGrain) -> Part {
    Part {
        label: label.into(),
        group: group.into(),
        qty,
        length,
        width,
        material_id: material.into(),
        grain,
        ..Default::default()
    }
}
