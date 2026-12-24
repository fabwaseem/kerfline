// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Parts from a spreadsheet: pasted cells or a CSV file.

use crate::model::*;
use crate::units::{Unit, parse};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    Skip,
    Label,
    Qty,
    Length,
    Width,
    Material,
    Grain,
    Group,
    Note,
    /// Tape named for one side each.
    L1,
    L2,
    W1,
    W2,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    /// The first row names the columns.
    pub header: bool,
    pub fields: Vec<Field>,
    /// Unit named in the header, such as "Length (in)".
    pub unit: Option<Unit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// Row as counted in the file, from 1.
    pub row: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    pub parts: Vec<Part>,
    pub problems: Vec<Problem>,
}

pub const MAX_ROWS: usize = 5000;

fn guess(name: &str) -> Field {
    let n = name.trim().to_lowercase();
    let n = n.split(['(', '[']).next().unwrap_or_default().trim().replace(['_', '.', '-'], " ");
    let is = |l: &[&str]| l.contains(&n.as_str());
    if is(&["length", "l", "len", "länge", "longueur", "longitud"]) {
        Field::Length
    } else if is(&["width", "w", "breite", "largeur", "ancho", "height", "h"]) {
        Field::Width
    } else if is(&["qty", "quantity", "q", "pcs", "pieces", "count", "no", "#", "anzahl", "stück", "quantité", "cantidad", "number"]) {
        Field::Qty
    } else if is(&["part", "name", "label", "part name", "description", "teil", "bezeichnung", "pièce", "item", "component"]) {
        Field::Label
    } else if is(&["material", "mat", "sheet", "stock", "board", "matériau", "materialname"]) {
        Field::Material
    } else if is(&["grain", "grain direction", "maserung", "fil"]) {
        Field::Grain
    } else if is(&["cabinet", "group", "assembly", "unit", "korpus", "project"]) {
        Field::Group
    } else if is(&["note", "notes", "comment", "bemerkung", "remark"]) {
        Field::Note
    } else if is(&["edge l1", "l1", "edge length 1", "band l1"]) {
        Field::L1
    } else if is(&["edge l2", "l2", "edge length 2", "band l2"]) {
        Field::L2
    } else if is(&["edge w1", "w1", "edge width 1", "band w1"]) {
        Field::W1
    } else if is(&["edge w2", "w2", "edge width 2", "band w2"]) {
        Field::W2
    } else {
        Field::Skip
    }
}

/// UTF-8, or the Windows code page that older spreadsheets write.
pub fn decode(bytes: &[u8]) -> String {
    let b = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Some(rest) = b.strip_prefix(b"\xFF\xFE") {
        let wide: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        return String::from_utf16_lossy(&wide);
    }
    match std::str::from_utf8(b) {
        Ok(s) => s.to_owned(),
        // Close enough to Windows-1252 for the letters and fractions people use.
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

/// Split into cells and guess what each column holds.
pub fn read(text: &str) -> Result<Table, String> {
    let head: String = text.lines().take(10).collect::<Vec<_>>().join("\n");
    let count = |c: char| head.matches(c).count();
    let sep = if count('\t') > 0 {
        b'\t'
    } else if count(';') > 0 && count(';') >= count(',') / 2 {
        b';'
    } else {
        b','
    };
    // Inch marks look like quotes, so pasted cells are only unquoted when a whole cell is quoted.
    let quoted = text.contains("\n\"") || text.starts_with('"') || text.contains(&format!("{}\"", sep as char));
    let mut rows = vec![];
    let mut r = csv::ReaderBuilder::new()
        .delimiter(sep)
        .has_headers(false)
        .flexible(true)
        .quoting(quoted)
        .from_reader(text.as_bytes());
    for rec in r.records() {
        let rec = rec.map_err(|_| "This table could not be read. Save it as CSV (UTF-8) and try again.")?;
        let row: Vec<String> = rec.iter().map(|c| c.trim().chars().take(200).collect()).collect();
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
        if rows.len() > MAX_ROWS {
            return Err(format!("This table has more than {MAX_ROWS} rows. Split it into smaller ones."));
        }
    }
    if rows.is_empty() {
        return Err("There are no rows in this table. Copy the cells with your parts and paste again.".into());
    }
    let wide = rows.iter().map(Vec::len).max().unwrap_or(0).min(40);
    for r in &mut rows {
        r.resize(wide, String::new());
    }
    let named: Vec<Field> = rows[0].iter().map(|c| guess(c)).collect();
    let header = named.iter().filter(|f| **f != Field::Skip).count() >= 2
        || rows[0].iter().all(|c| !c.chars().any(|c| c.is_ascii_digit()));
    let unit = header
        .then(|| {
            let all = rows[0].join(" ").to_lowercase();
            if all.contains("(mm") || all.contains("[mm") {
                Some(Unit::Mm)
            } else if all.contains("(in") || all.contains("[in") {
                Some(Unit::In)
            } else {
                None
            }
        })
        .flatten();
    let mut fields = if header { named } else { by_content(&rows, wide) };
    // One column can only be used once.
    for i in 0..fields.len() {
        if fields[..i].contains(&fields[i]) {
            fields[i] = Field::Skip;
        }
    }
    Ok(Table { rows, header, fields, unit })
}

/// Without a header: a word is the name; of the numbers, small whole ones are the quantity.
fn by_content(rows: &[Vec<String>], wide: usize) -> Vec<Field> {
    let mut f = vec![Field::Skip; wide];
    let share = |c: usize, ok: &dyn Fn(&str) -> bool| {
        let cells: Vec<&str> = rows.iter().map(|r| r[c].as_str()).filter(|s| !s.is_empty()).collect();
        !cells.is_empty() && cells.iter().filter(|s| ok(s)).count() * 10 >= cells.len() * 8
    };
    let size = |s: &str| parse(s, Unit::Mm).is_ok();
    let numbers: Vec<usize> = (0..wide).filter(|&c| share(c, &size)).collect();
    if let Some(c) = (0..wide).find(|c| !numbers.contains(c) && share(*c, &|s| !s.is_empty())) {
        f[c] = Field::Label;
    }
    let small = |c: usize| share(c, &|s| s.parse::<u32>().is_ok_and(|n| n < 100));
    let sum = |c: usize| rows.iter().filter_map(|r| parse(&r[c], Unit::Mm).ok()).sum::<i64>();
    let qty = (numbers.len() > 2)
        .then(|| numbers.iter().copied().filter(|&c| small(c)).min_by_key(|&c| sum(c)))
        .flatten();
    let mut rest = numbers.into_iter().filter(|c| Some(*c) != qty);
    if let Some(c) = qty {
        f[c] = Field::Qty;
    }
    if let Some(c) = rest.next() {
        f[c] = Field::Length;
    }
    if let Some(c) = rest.next() {
        f[c] = Field::Width;
    }
    f
}

pub fn parts(t: &Table, unit: Unit, materials: &[Material], tapes: &[Tape], fallback: &str) -> Imported {
    let mut out = Imported::default();
    let col = |f: Field| t.fields.iter().position(|x| *x == f);
    if col(Field::Length).is_none() {
        out.problems.push(Problem { row: 0, text: "Choose which column holds the length.".into() });
        return out;
    }
    for (n, r) in t.rows.iter().enumerate().skip(usize::from(t.header)) {
        let cell = |f: Field| col(f).and_then(|c| r.get(c)).map(|s| s.trim()).unwrap_or_default();
        let mut bad = |text: String| out.problems.push(Problem { row: n as u32 + 1, text });
        let length = match parse(cell(Field::Length), unit) {
            Ok(l) if l > 0 => l,
            Ok(_) => {
                bad("The length is zero.".into());
                continue;
            }
            Err(e) => {
                bad(format!("Length: {e}"));
                continue;
            }
        };
        let m = cell(Field::Material);
        let material = if m.is_empty() {
            materials.iter().find(|x| x.id == fallback)
        } else {
            let l = m.to_lowercase();
            materials
                .iter()
                .find(|x| x.name.to_lowercase() == l)
                .or_else(|| materials.iter().find(|x| x.name.to_lowercase().starts_with(&l)))
        };
        if material.is_none() && !m.is_empty() {
            bad(format!("No material is called “{m}”. The part uses the material chosen below."));
        }
        let material = material.or_else(|| materials.iter().find(|x| x.id == fallback));
        let linear = material.is_some_and(|m| m.kind == Kind::Length);
        let mut bad = |text: String| out.problems.push(Problem { row: n as u32 + 1, text });
        let width = if linear {
            0
        } else {
            match parse(cell(Field::Width), unit) {
                Ok(w) if w > 0 => w,
                Ok(_) => {
                    bad("The width is zero.".into());
                    continue;
                }
                Err(e) => {
                    bad(format!("Width: {e}"));
                    continue;
                }
            }
        };
        let q = cell(Field::Qty);
        let qty = if q.is_empty() {
            1
        } else {
            match q.trim_end_matches(['x', 'X', '×']).trim().parse::<f64>() {
                Ok(v) if (0.0..=9999.0).contains(&v) && v.fract() == 0.0 => v as u32,
                _ => {
                    bad(format!("“{q}” is not a quantity."));
                    continue;
                }
            }
        };
        let grain = match cell(Field::Grain).to_lowercase().as_str() {
            "" | "any" | "none" | "no" | "0" | "n" | "-" => PartGrain::Any,
            "w" | "width" | "across" | "short" | "cross" => PartGrain::Width,
            _ => PartGrain::Length,
        };
        let tape = |f: Field| {
            let v = cell(f).to_lowercase();
            if matches!(v.as_str(), "" | "0" | "no" | "n" | "-") {
                return None;
            }
            tapes.iter().find(|t| t.name.to_lowercase() == v).or(tapes.first()).map(|t| t.id.clone())
        };
        let label = cell(Field::Label);
        out.parts.push(Part {
            id: String::new(),
            label: if label.is_empty() { format!("Part {}", out.parts.len() + 1) } else { label.into() },
            group: cell(Field::Group).into(),
            qty,
            length,
            width,
            material_id: material.map(|m| m.id.clone()).unwrap_or_default(),
            grain,
            edges: Edges { l1: tape(Field::L1), l2: tape(Field::L2), w1: tape(Field::W1), w2: tape(Field::W2) },
            note: cell(Field::Note).into(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::MM;

    fn mats() -> Vec<Material> {
        vec![
            Material { id: "a".into(), name: "Birch ply 18".into(), ..Default::default() },
            Material { id: "b".into(), name: "Pine 45 × 70".into(), kind: Kind::Length, ..Default::default() },
        ]
    }
    fn go(text: &str, unit: Unit) -> Imported {
        parts(&read(text).unwrap(), unit, &mats(), &[], "a")
    }

    #[test]
    fn pasted_cells_with_a_header() {
        let i = go("Part\tQty\tLength (mm)\tWidth (mm)\tMaterial\tGrain\nSide\t2\t720\t560\tbirch ply 18\tlength\nRail\t4\t2,5 m\t\tPine 45 × 70\t\n", Unit::Mm);
        assert!(i.problems.is_empty(), "{:?}", i.problems);
        assert_eq!((i.parts[0].qty, i.parts[0].length, i.parts[0].width), (2, 720 * MM, 560 * MM));
        assert_eq!(i.parts[0].grain, PartGrain::Length);
        assert_eq!((i.parts[1].material_id.as_str(), i.parts[1].length), ("b", 2500 * MM));
    }

    #[test]
    fn inches_with_inch_marks_and_no_header() {
        let i = go("Side\t2\t34 1/2\"\t23 3/4\"\nShelf\t3\t30\"\t11 1/4\"\n", Unit::In);
        assert!(i.problems.is_empty(), "{:?}", i.problems);
        assert_eq!(i.parts.len(), 2);
        assert_eq!(i.parts[0].length, 876_300_000);
        assert_eq!(i.parts[1].qty, 3);
    }

    #[test]
    fn german_csv_with_semicolons_and_commas() {
        let t = read("Bezeichnung;Anzahl;Länge;Breite\nSeite;2;720,5;560\n").unwrap();
        assert_eq!(t.fields, [Field::Label, Field::Qty, Field::Length, Field::Width]);
        let i = parts(&t, Unit::Mm, &mats(), &[], "a");
        assert_eq!(i.parts[0].length, 720_500_000);
        let old = decode(b"L\xE4nge;Breite\n1;2\n");
        assert!(old.starts_with("Länge"));
    }

    #[test]
    fn quoted_csv() {
        let i = go("name,qty,length,width\n\"Side, left\",1,\"34 1/2\"\"\",12\n", Unit::In);
        assert_eq!(i.parts[0].label, "Side, left");
        assert_eq!(i.parts[0].length, 876_300_000);
    }

    #[test]
    fn bad_rows_are_named_and_good_ones_kept() {
        let i = go("Part,Qty,Length,Width\nA,1,100,50\nB,x,100,50\nC,1,abc,50\nD,1,100,0\nE,2,100,50\n", Unit::Mm);
        assert_eq!(i.parts.len(), 2);
        assert_eq!(i.problems.iter().map(|p| p.row).collect::<Vec<_>>(), [3, 4, 5]);
        assert!(read("").is_err() && read("\n\n").is_err());
        assert!(!go("just words\nmore words", Unit::Mm).problems.is_empty());
    }
}
