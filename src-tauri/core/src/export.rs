// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! CSV for spreadsheets and DXF for CAD and CNC programs.

use crate::costs::Costs;
use crate::model::*;
use crate::plan::{Axis, Plan, Rect};
use crate::units::{MM, Nm, Unit, show};
use std::fmt::Write;

/// Spreadsheets run cells that start with these as formulas.
fn cell(s: &str) -> String {
    let risky = s.starts_with(['=', '+', '-', '@', '\t', '\r']) && s.parse::<f64>().is_err();
    if risky { format!("'{s}") } else { s.to_owned() }
}

fn write(rows: Vec<Vec<String>>) -> Result<Vec<u8>, String> {
    let bad = |_| "The table could not be written.".to_string();
    let mut w = csv::WriterBuilder::new().flexible(true).from_writer(b"\xEF\xBB\xBF".to_vec());
    for r in rows {
        w.write_record(r.iter().map(|c| cell(c))).map_err(bad)?;
    }
    w.into_inner().map_err(|_| "The table could not be written.".to_string())
}

fn head(h: &[&str]) -> Vec<String> {
    h.iter().map(|s| s.to_string()).collect()
}

fn name(u: Unit) -> &'static str {
    match u {
        Unit::Mm => "mm",
        Unit::In => "in",
    }
}

/// The parts list, in the same columns that the import understands.
pub fn parts_csv(job: &Job, materials: &[Material], tapes: &[Tape]) -> Result<Vec<u8>, String> {
    let u = name(job.unit);
    let (l, w) = (format!("Length ({u})"), format!("Width ({u})"));
    let mut rows = vec![head(&[
        "Part", "Qty", &l, &w, "Material", "Grain", "L1", "L2", "W1", "W2", "Cabinet", "Note", "Cut length", "Cut width",
    ])];
    for p in &job.parts {
        let m = materials.iter().find(|m| m.id == p.material_id);
        let linear = m.is_some_and(|m| m.kind == Kind::Length);
        let tape = |id: &Option<String>| {
            id.as_ref().and_then(|i| tapes.iter().find(|t| &t.id == i)).map(|t| t.name.clone()).unwrap_or_default()
        };
        let (cl, cw) = cut_size(p, tapes, job.options.deduct_tape && !linear);
        let wide = |n: Nm| if linear { String::new() } else { show(n, job.unit) };
        rows.push(vec![
            p.label.clone(),
            p.qty.to_string(),
            show(p.length, job.unit),
            wide(p.width),
            m.map(|m| m.name.clone()).unwrap_or_default(),
            match p.grain {
                PartGrain::Any => "any",
                PartGrain::Length => "length",
                PartGrain::Width => "width",
            }
            .into(),
            tape(&p.edges.l1),
            tape(&p.edges.l2),
            tape(&p.edges.w1),
            tape(&p.edges.w2),
            p.group.clone(),
            p.note.clone(),
            show(cl, job.unit),
            wide(cw),
        ]);
    }
    write(rows)
}

/// Every cut of a plan, in order.
pub fn cuts_csv(plan: &Plan, unit: Unit) -> Result<Vec<u8>, String> {
    let u = name(unit);
    let mut rows = vec![head(&[
        "Material", "Sheet", "Cut", "Kind", &format!("Fence ({u})"), &format!("Piece length ({u})"), &format!("Piece width ({u})"), "Finishes",
    ])];
    for m in &plan.materials {
        let linear = m.material.kind == Kind::Length;
        for (n, s) in m.sheets.iter().enumerate() {
            for (c, k) in s.cuts.iter().enumerate() {
                let done: Vec<String> = k
                    .frees
                    .iter()
                    .filter_map(|&i| s.placed.get(i as usize))
                    .filter_map(|p| plan.parts.iter().find(|x| x.id == p.part_id))
                    .map(|p| p.label.clone())
                    .collect();
                rows.push(vec![
                    m.material.name.clone(),
                    (n + 1).to_string(),
                    (c + 1).to_string(),
                    match (k.trim, k.axis) {
                        (true, _) => "trim",
                        (_, Axis::Along) => "rip",
                        (_, Axis::Across) => "crosscut",
                    }
                    .into(),
                    show(k.fence, unit),
                    show(k.piece.l, unit),
                    if linear { String::new() } else { show(k.piece.w, unit) },
                    done.join("; "),
                ]);
            }
        }
    }
    write(rows)
}

/// One page for a phone or tablet at the saw. It holds everything it needs and asks the network for nothing.
pub fn workshop(job: &Job, plan: &Plan, done: &dyn Fn(&str, usize) -> u32) -> String {
    let u = job.unit;
    let mm = |n: Nm| n as f64 / MM as f64;
    let four = |r: Rect| [mm(r.x), mm(r.y), mm(r.l), mm(r.w)];
    let mut sheets = vec![];
    for m in &plan.materials {
        let linear = m.material.kind == Kind::Length;
        let size = |l: Nm, w: Nm| if linear { show(l, u) } else { format!("{} × {}", show(l, u), show(w, u)) };
        for (n, s) in m.sheets.iter().enumerate().filter(|(_, s)| !s.closed && !s.cuts.is_empty()) {
            let name = |i: usize| -> String {
                let Some(p) = s.placed.get(i) else { return String::new() };
                let Some(q) = plan.parts.iter().find(|q| q.id == p.part_id) else { return String::new() };
                let label = if q.label.is_empty() { "Part" } else { &q.label };
                if q.qty > 1 { format!("{label}, {} of {}", p.copy, q.qty) } else { label.to_owned() }
            };
            let from = match (&s.piece, s.offcut.is_empty()) {
                (Some(p), _) => format!(", piece {}", p.tag),
                (_, false) => format!(", offcut {}", s.offcut),
                _ => String::new(),
            };
            let cuts: Vec<_> = s
                .cuts
                .iter()
                .map(|c| {
                    let k = m.material.kerf;
                    let at = match c.axis {
                        Axis::Across => Rect { x: c.at, l: k.min(s.length - c.at), ..c.piece },
                        Axis::Along => Rect { y: c.at, w: k.min(s.width - c.at), ..c.piece },
                    };
                    let frees: Vec<String> = c.frees.iter().map(|i| name(*i as usize)).collect();
                    let word = match (c.trim, linear, c.axis) {
                        (true, ..) => "Trim",
                        (_, true, _) => "Cut",
                        (_, _, Axis::Along) => "Rip",
                        _ => "Crosscut",
                    };
                    serde_json::json!({"w": word, "f": show(c.fence, u), "p": four(c.piece), "at": four(at), "x": c.axis == Axis::Across, "g": frees.join(" and ")})
                })
                .collect();
            let parts: Vec<_> = s
                .placed
                .iter()
                .enumerate()
                .map(|(i, p)| serde_json::json!({"r": four(p.rect), "n": name(i), "s": size(p.rect.l, p.rect.w)}))
                .collect();
            sheets.push(serde_json::json!({
                "no": format!("{} {} of {}{from}", if linear { "Length" } else { "Sheet" }, n + 1, m.sheets.len()),
                "title": format!("{}, {}", m.material.name, size(s.length, s.width)),
                "l": mm(s.length), "w": mm(s.width), "parts": parts, "cuts": cuts,
                "done": done(&m.material.id, n),
            }));
        }
    }
    let name = if job.name.is_empty() { "Cutting plan" } else { &job.name };
    let data = serde_json::json!({"name": name, "key": format!("kerfline {} {name}", plan.made_at), "sheets": sheets});
    // Names come from people. None of them may end the script or start a tag.
    let safe = data.to_string().replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    include_str!("workshop.html").replacen("/*DATA*/", &safe, 1)
}

pub fn shopping_csv(c: &Costs, unit: Unit, currency: &str) -> Result<Vec<u8>, String> {
    let u = name(unit);
    let d = crate::costs::digits(currency);
    let p = |n| crate::costs::plain(n, d);
    let mut rows = vec![head(&[
        "Item", "Size", &format!("Length ({u})"), &format!("Width ({u})"), "Needed", "On hand", "To buy", &format!("Price ({currency})"), &format!("Amount ({currency})"),
    ])];
    for s in &c.stock {
        rows.push(vec![
            s.material.clone(),
            s.name.clone(),
            show(s.length, unit),
            if s.width > 0 { show(s.width, unit) } else { String::new() },
            s.need.to_string(),
            s.on_hand.to_string(),
            s.buy.to_string(),
            p(s.cost),
            p(s.amount),
        ]);
    }
    for t in &c.tapes {
        let metres = format!("{}.{:02} m", t.gross / (1000 * MM), t.gross % (1000 * MM) / (10 * MM));
        rows.push(vec![t.name.clone(), "Edge tape".into(), String::new(), String::new(), metres.clone(), String::new(), metres, p(t.cost_per_m), p(t.amount)]);
    }
    write(rows)
}

/// AutoCAD R12 text, which every CAD and CNC program reads. Sheets lie side by side.
pub fn dxf(plan: &Plan, unit: Unit) -> String {
    // Whole nanometres written out exactly, never through floating point.
    let num = |n: Nm| {
        let per = match unit {
            Unit::Mm => MM,
            Unit::In => 25_400_000,
        };
        let sign = if n < 0 { "-" } else { "" };
        let n = n.unsigned_abs() as u128;
        let micro = (n * 1_000_000 + per as u128 / 2) / per as u128;
        format!("{sign}{}.{:06}", micro / 1_000_000, micro % 1_000_000)
    };
    let ascii = |s: &str| -> String {
        // R12 knows no Unicode; the \U+ form is what newer programs read back.
        s.chars()
            .filter(|c| !c.is_control())
            .map(|c| if c.is_ascii() { c.to_string() } else { format!("\\U+{:04X}", c as u32) })
            .collect()
    };
    let mut o = String::new();
    let mut tag = |code: u32, v: &str| {
        let _ = write!(o, "{code}\r\n{v}\r\n");
    };
    let units = if unit == Unit::Mm { "4" } else { "1" };
    for (c, v) in [(0, "SECTION"), (2, "HEADER"), (9, "$ACADVER"), (1, "AC1009"), (9, "$INSUNITS"), (70, units), (0, "ENDSEC")] {
        tag(c, v);
    }
    let layers = [("SHEET", "8"), ("PARTS", "7"), ("CUTS", "5"), ("OFFCUTS", "3"), ("LABELS", "2")];
    for (c, v) in [(0, "SECTION"), (2, "TABLES"), (0, "TABLE"), (2, "LTYPE"), (70, "1"), (0, "LTYPE"), (2, "CONTINUOUS"), (70, "0"), (3, "Solid line"), (72, "65"), (73, "0"), (40, "0.0"), (0, "ENDTAB"), (0, "TABLE"), (2, "LAYER"), (70, "5")] {
        tag(c, v);
    }
    for (n, colour) in layers {
        for (c, v) in [(0, "LAYER"), (2, n), (70, "0"), (62, colour), (6, "CONTINUOUS")] {
            tag(c, v);
        }
    }
    for (c, v) in [(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] {
        tag(c, v);
    }
    let mut x0 = 0;
    for m in &plan.materials {
        let linear = m.material.kind == Kind::Length;
        for (n, s) in m.sheets.iter().enumerate() {
            // Bars are one nanometre wide inside; draw them 40 mm wide.
            let high = if linear { 40 * MM } else { s.width };
            let y = |v: Nm, up: bool| if linear { if up { 0 } else { high } } else { s.width - v };
            let rect = |tag: &mut dyn FnMut(u32, &str), layer: &str, x: Nm, l: Nm, top: Nm, bottom: Nm| {
                tag(0, "POLYLINE");
                tag(8, layer);
                tag(66, "1");
                tag(70, "1");
                for (px, py) in [(x, bottom), (x + l, bottom), (x + l, top), (x, top)] {
                    tag(0, "VERTEX");
                    tag(8, layer);
                    tag(10, &num(x0 + px));
                    tag(20, &num(py));
                    tag(30, "0.0");
                }
                tag(0, "SEQEND");
            };
            let text = |tag: &mut dyn FnMut(u32, &str), x: Nm, y: Nm, h: Nm, t: &str| {
                tag(0, "TEXT");
                tag(8, "LABELS");
                tag(10, &num(x0 + x));
                tag(20, &num(y));
                tag(30, "0.0");
                tag(40, &num(h));
                tag(1, &ascii(t));
            };
            rect(&mut tag, "SHEET", 0, s.length, high, 0);
            text(&mut tag, 0, high + 20 * MM, 40 * MM, &format!("{} - sheet {} of {}", m.material.name, n + 1, m.sheets.len()));
            for p in &s.placed {
                let r = p.rect;
                rect(&mut tag, "PARTS", r.x, r.l, y(r.y, false), y(r.y + r.w, true));
                if let Some(part) = plan.parts.iter().find(|x| x.id == p.part_id) {
                    let h = (r.l.min(if linear { high } else { r.w }) / 6).clamp(4 * MM, 30 * MM);
                    text(&mut tag, r.x + h / 2, y(r.y, false) - h * 3 / 2, h, &part.label);
                }
            }
            for l in s.left.iter().filter(|l| l.keep) {
                let r = l.rect;
                rect(&mut tag, "OFFCUTS", r.x, r.l, y(r.y, false), y(r.y + r.w, true));
            }
            for k in &s.cuts {
                let half = m.material.kerf / 2;
                let (a, b) = match k.axis {
                    Axis::Across => ((k.at + half, y(k.piece.y, false)), (k.at + half, y(k.piece.y + k.piece.w, true))),
                    Axis::Along => ((k.piece.x, y(k.at + half, false)), (k.piece.x + k.piece.l, y(k.at + half, false))),
                };
                tag(0, "LINE");
                tag(8, "CUTS");
                for (c, v) in [(10, num(x0 + a.0)), (20, num(a.1)), (30, "0.0".into()), (11, num(x0 + b.0)), (21, num(b.1)), (31, "0.0".into())] {
                    tag(c, &v);
                }
            }
            x0 += s.length + 300 * MM;
        }
    }
    tag(0, "ENDSEC");
    tag(0, "EOF");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_cannot_become_formulas() {
        assert_eq!(cell("=cmd|' /C calc'!A0"), "'=cmd|' /C calc'!A0");
        assert_eq!(cell("-12.5"), "-12.5");
        assert_eq!(cell("Side"), "Side");
    }

    #[test]
    fn exported_parts_come_back_the_same() {
        let materials = [Material { id: "a".into(), name: "Oak, \"rustic\"".into(), ..Default::default() }];
        let tapes = [Tape { id: "t".into(), name: "Oak tape".into(), thickness: MM, ..Default::default() }];
        for unit in [Unit::Mm, Unit::In] {
            let job = Job {
                unit,
                parts: vec![Part {
                    label: "Side; left".into(),
                    group: "K1".into(),
                    qty: 3,
                    length: 603_250_000,
                    width: 19_050_000,
                    material_id: "a".into(),
                    grain: PartGrain::Width,
                    edges: Edges { l1: Some("t".into()), ..Default::default() },
                    note: "=1+1".into(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            let csv = parts_csv(&job, &materials, &tapes).unwrap();
            let t = crate::table::read(&crate::table::decode(&csv)).unwrap();
            let back = crate::table::parts(&t, t.unit.unwrap(), &materials, &tapes, "");
            assert!(back.problems.is_empty(), "{:?}", back.problems);
            assert_eq!(back.parts[0], Part { note: "'=1+1".into(), ..job.parts[0].clone() });
        }
    }
}
