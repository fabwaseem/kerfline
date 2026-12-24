// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Invented jobs with odd sizes, stock and options.

use kerfline_core::model::*;
use kerfline_core::units::{MM, SIXTY_FOURTH, Unit};

pub struct R(pub u64);
impl R {
    pub fn n(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    pub fn yes(&mut self, percent: u64) -> bool {
        self.n(100) < percent
    }
    /// Odd sizes on purpose: tenths and thousandths of a millimetre, or 64ths.
    pub fn size(&mut self, from: u64, to: u64, unit: Unit) -> i64 {
        match unit {
            Unit::Mm => {
                let whole = (from + self.n(to - from)) as i64 * MM;
                whole + if self.yes(25) { self.n(1000) as i64 * 1000 } else { 0 }
            }
            Unit::In => (from as i64 * MM / SIXTY_FOURTH + self.n((to - from) * MM as u64 / SIXTY_FOURTH as u64) as i64) * SIXTY_FOURTH,
        }
    }
}

pub type Case = (Job, Vec<Material>, Vec<Offcut>, Vec<Tape>);

pub fn case(seed: u64) -> Case {
    let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let unit = if r.yes(40) { Unit::In } else { Unit::Mm };
    let tapes: Vec<Tape> = (0..2)
        .map(|i| Tape { id: format!("t{i}"), name: format!("Tape {i}"), thickness: [MM / 2, 2 * MM, SIXTY_FOURTH, MM][r.n(4) as usize], cost_per_m: 90 })
        .collect();
    let mut materials = vec![];
    for m in 0..1 + r.n(3) {
        let linear = r.yes(25);
        let trim = |r: &mut R| if r.yes(50) { 0 } else { r.size(1, 15, unit) };
        materials.push(Material {
            id: format!("m{m}"),
            name: format!("Material {m}"),
            kind: if linear { Kind::Length } else { Kind::Sheet },
            grain: [SheetGrain::Length, SheetGrain::Width, SheetGrain::None][r.n(3) as usize],
            kerf: if r.yes(10) { 0 } else { r.size(1, 6, unit) },
            trim: Trim { left: trim(&mut r), right: trim(&mut r), top: trim(&mut r), bottom: trim(&mut r) },
            sizes: (0..1 + r.n(3))
                .map(|s| Size {
                    id: format!("m{m}s{s}"),
                    name: format!("Size {s}"),
                    length: r.size(1200, 3100, unit),
                    width: if linear { 0 } else { r.size(500, 1600, unit) },
                    cost: r.n(20000) as i64,
                    on_hand: r.n(4) as u32,
                    buy: r.yes(75),
                })
                .collect(),
            ..Default::default()
        });
    }
    let offcuts = (0..r.n(6))
        .map(|i| {
            let m = &materials[r.n(materials.len() as u64) as usize];
            Offcut {
                id: format!("o{i}"),
                material_id: m.id.clone(),
                tag: if r.yes(90) { format!("K{i}") } else { String::new() },
                length: r.size(200, 1500, unit),
                width: if m.kind == Kind::Length { 0 } else { r.size(100, 900, unit) },
                note: String::new(),
            }
        })
        .collect();
    let small = r.yes(30);
    let parts = (0..1 + r.n(14))
        .map(|i| {
            let tape = |r: &mut R| r.yes(30).then(|| format!("t{}", r.n(3)));
            Part {
                id: format!("p{i}"),
                label: format!("Part {i}"),
                group: String::new(),
                qty: r.n(6) as u32,
                length: if small { r.size(20, 300, unit) } else { r.size(60, 2600, unit) },
                width: if small { r.size(10, 200, unit) } else { r.size(30, 900, unit) },
                material_id: if r.yes(98) { materials[r.n(materials.len() as u64) as usize].id.clone() } else { "gone".into() },
                grain: [PartGrain::Any, PartGrain::Length, PartGrain::Width][r.n(3) as usize],
                edges: Edges { l1: tape(&mut r), l2: tape(&mut r), w1: tape(&mut r), w2: tape(&mut r) },
                note: String::new(),
            }
        })
        .collect();
    let options = Options {
        objective: [Objective::Waste, Objective::Sheets, Objective::Cost, Objective::Easy][r.n(4) as usize],
        first_cut: [FirstCut::Either, FirstCut::Along, FirstCut::Across][r.n(3) as usize],
        use_offcuts: r.yes(80),
        deduct_tape: r.yes(70),
    };
    (Job { name: format!("Job {seed}"), unit, parts, options, ..Default::default() }, materials, offcuts, tapes)
}

