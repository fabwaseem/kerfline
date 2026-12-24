// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Simple cabinets, shelves and drawers. Every part also gets its place in the finished
//! piece, so the sizes can be drawn and proven to fit together.

use crate::model::*;
use crate::units::{MM, Nm, SIXTY_FOURTH, Unit};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    #[default]
    Base,
    Wall,
    Bookcase,
    Drawer,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Spec {
    pub shape: Shape,
    pub name: String,
    pub qty: u32,
    /// Outside sizes, doors and back included.
    pub width: Nm,
    pub height: Nm,
    pub depth: Nm,
    pub material_id: String,
    pub back_id: String,
    pub front_id: String,
    pub shelves: u32,
    pub doors: u32,
    pub kick: Nm,
    /// Space around and between doors.
    pub gap: Nm,
    /// Tape for front edges, or none.
    pub tape_id: Option<String>,
}

/// Where a part sits: `x` to the right, `y` up, `z` from the front to the back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Block {
    pub part: u32,
    pub x: Nm,
    pub y: Nm,
    pub z: Nm,
    pub w: Nm,
    pub h: Nm,
    pub d: Nm,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Built {
    pub parts: Vec<Part>,
    pub blocks: Vec<Block>,
}

struct Make<'a> {
    s: &'a Spec,
    out: Built,
}

impl Make<'_> {
    #[allow(clippy::too_many_arguments)]
    fn part(&mut self, label: &str, m: &Material, length: Nm, width: Nm, grain: PartGrain, edges: &str, at: &[Block]) {
        let tape = |c: char| edges.contains(c).then(|| self.s.tape_id.clone()).flatten();
        let id = self.out.parts.len() as u32;
        self.out.parts.push(Part {
            id: String::new(),
            label: label.into(),
            group: self.s.name.clone(),
            qty: at.len() as u32 * self.s.qty,
            length,
            width,
            material_id: m.id.clone(),
            grain,
            // a, b: the long sides; c, d: the short ones.
            edges: Edges { l1: tape('a'), l2: tape('b'), w1: tape('c'), w2: tape('d') },
            note: String::new(),
        });
        self.out.blocks.extend(at.iter().map(|b| Block { part: id, ..*b }));
    }
}

fn block(x: Nm, y: Nm, z: Nm, w: Nm, h: Nm, d: Nm) -> Block {
    Block { part: 0, x, y, z, w, h, d }
}

pub fn build(s: &Spec, materials: &[Material], unit: Unit) -> Result<Built, String> {
    let find = |id: &str, what: &str| {
        materials
            .iter()
            .find(|m| m.id == id && m.kind == Kind::Sheet)
            .ok_or(format!("Choose a sheet material for the {what}."))
    };
    let body = find(&s.material_id, "body")?;
    let back = find(&s.back_id, if s.shape == Shape::Drawer { "bottom" } else { "back" })?;
    let (t, b) = (body.thickness, back.thickness);
    if t <= 0 || b <= 0 {
        return Err("Give the material a thickness in the stock room first.".into());
    }
    if s.qty == 0 || s.qty > 100 {
        return Err("Make between 1 and 100 of them.".into());
    }
    if s.shelves > 20 || s.doors > 4 {
        return Err("Use up to 20 shelves and 4 doors.".into());
    }
    let (w, h, d) = (s.width, s.height, s.depth);
    // Round down to something a tape measure shows.
    let (step, slack, setback, rail) = match unit {
        Unit::Mm => (MM / 2, MM, 20 * MM, 100 * MM),
        Unit::In => (2 * SIXTY_FOURTH, 2 * SIXTY_FOURTH, 48 * SIXTY_FOURTH, 256 * SIXTY_FOURTH),
    };
    let mut m = Make { s, out: Built::default() };
    let inner = w - 2 * t;
    if inner <= 4 * t {
        return Err("It is too narrow for this material. Make it wider.".into());
    }
    if s.shape == Shape::Drawer {
        let side = h - b;
        if side <= t || d <= 4 * t {
            return Err("It is too small for this material. Make it higher or deeper.".into());
        }
        m.part("Drawer side", body, d, side, PartGrain::Length, "a", &[block(0, b, 0, t, side, d), block(w - t, b, 0, t, side, d)]);
        m.part("Drawer front and back", body, inner, side, PartGrain::Length, "a", &[
            block(t, b, 0, inner, side, t),
            block(t, b, d - t, inner, side, t),
        ]);
        let (l, across) = if d >= w { (d, w) } else { (w, d) };
        m.part("Drawer bottom", back, l, across, PartGrain::Any, "", &[block(0, 0, 0, w, b, d)]);
        return Ok(m.out);
    }
    let front = if s.doors > 0 { Some(find(&s.front_id, "doors")?) } else { None };
    let z = front.map_or(0, |f| f.thickness);
    let kick = if s.shape == Shape::Wall { 0 } else { s.kick };
    let deep = d - z - b;
    if deep <= setback + 2 * t {
        return Err("It is not deep enough. Make it deeper.".into());
    }
    let clear = h - kick - 2 * t;
    if clear <= 2 * t {
        return Err("It is not high enough. Make it higher.".into());
    }
    m.part("Side", body, h, deep, PartGrain::Length, "a", &[block(0, 0, z, t, h, deep), block(w - t, 0, z, t, h, deep)]);
    m.part("Bottom", body, inner, deep, PartGrain::Length, "a", &[block(t, kick, z, inner, t, deep)]);
    if s.shape == Shape::Base {
        let r = rail.min(deep / 3 / step * step);
        m.part("Top rail", body, inner, r, PartGrain::Length, "a", &[
            block(t, h - t, z, inner, t, r),
            block(t, h - t, z + deep - r, inner, t, r),
        ]);
    } else {
        m.part("Top", body, inner, deep, PartGrain::Length, "a", &[block(t, h - t, z, inner, t, deep)]);
    }
    if s.shelves > 0 {
        let n = s.shelves as Nm;
        let space = clear - n * t;
        if space / (n + 1) < 2 * t {
            return Err("There is no room for that many shelves. Use fewer.".into());
        }
        let at: Vec<Block> = (1..=n)
            .map(|i| {
                let y = kick + t + space * i / (n + 1) + t * (i - 1);
                block(t + slack, y, z + setback, inner - 2 * slack, t, deep - setback)
            })
            .collect();
        m.part("Shelf", body, inner - 2 * slack, deep - setback, PartGrain::Length, "a", &at);
    }
    if kick > 0 {
        if kick < 2 * t {
            return Err("The plinth is too low for this material. Make it higher or leave it out.".into());
        }
        let z = z + setback * 2;
        m.part("Plinth", body, inner, kick, PartGrain::Length, "", &[block(t, 0, z, inner, kick, t)]);
    }
    let bh = h - kick;
    m.part("Back", back, bh, w, PartGrain::Length, "", &[block(0, kick, d - b, w, bh, b)]);
    if let Some(f) = front {
        let n = s.doors as Nm;
        let dw = (w - (n + 1) * s.gap) / n / step * step;
        let dh = bh - 2 * s.gap;
        if dw <= 0 || dh <= 0 {
            return Err("The doors have no width left. Use fewer doors or a smaller gap.".into());
        }
        // What rounding leaves over goes to the outer gaps.
        let start = (w - n * dw - (n - 1) * s.gap) / 2;
        let at: Vec<Block> =
            (0..n).map(|i| block(start + i * (dw + s.gap), kick + s.gap, 0, dw, dh, f.thickness)).collect();
        m.part("Door", f, dh, dw, PartGrain::Length, "abcd", &at);
    }
    Ok(m.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mats(t: Nm, b: Nm) -> Vec<Material> {
        vec![
            Material { id: "ply".into(), thickness: t, ..Default::default() },
            Material { id: "back".into(), thickness: b, ..Default::default() },
        ]
    }
    fn spec(shape: Shape) -> Spec {
        Spec {
            shape,
            name: "K1".into(),
            qty: 1,
            width: 600 * MM,
            height: 720 * MM,
            depth: 560 * MM,
            material_id: "ply".into(),
            back_id: "back".into(),
            front_id: "ply".into(),
            shelves: 2,
            doors: 2,
            kick: 100 * MM,
            gap: 3 * MM,
            tape_id: Some("t".into()),
        }
    }

    /// The parts fill the outside sizes, never share the same space, and are as thick as
    /// their material in exactly one direction.
    fn fits(s: &Spec, m: &[Material], b: &Built) {
        let end = |f: fn(&Block) -> Nm| b.blocks.iter().map(f).max().unwrap();
        assert_eq!((end(|b| b.x + b.w), end(|b| b.y + b.h), end(|b| b.z + b.d)), (s.width, s.height, s.depth));
        assert!(b.blocks.iter().all(|b| b.x >= 0 && b.y >= 0 && b.z >= 0));
        for (i, p) in b.blocks.iter().enumerate() {
            for q in &b.blocks[..i] {
                let apart = p.x + p.w <= q.x
                    || q.x + q.w <= p.x
                    || p.y + p.h <= q.y
                    || q.y + q.h <= p.y
                    || p.z + p.d <= q.z
                    || q.z + q.d <= p.z;
                assert!(apart, "{:?}: {p:?} and {q:?} share space", s.shape);
            }
            let part = &b.parts[p.part as usize];
            let t = m.iter().find(|m| m.id == part.material_id).unwrap().thickness;
            let mut a = [p.w, p.h, p.d];
            let mut c = [part.length, part.width, t];
            a.sort();
            c.sort();
            assert_eq!(a, c, "{}", part.label);
        }
        for (i, p) in b.parts.iter().enumerate() {
            assert_eq!(p.qty as usize, b.blocks.iter().filter(|b| b.part == i as u32).count() * s.qty as usize);
        }
    }

    #[test]
    fn a_base_cabinet_by_hand() {
        let b = build(&spec(Shape::Base), &mats(18 * MM, 6 * MM), Unit::Mm).unwrap();
        let get = |l: &str| b.parts.iter().find(|p| p.label == l).map(|p| (p.qty, p.length / MM, p.width / MM)).unwrap();
        assert_eq!(get("Side"), (2, 720, 536)); // 560 - 18 door - 6 back
        assert_eq!(get("Bottom"), (1, 564, 536));
        assert_eq!(get("Top rail"), (2, 564, 100));
        assert_eq!(get("Shelf"), (2, 562, 516));
        assert_eq!(get("Plinth"), (1, 564, 100));
        assert_eq!(get("Back"), (1, 620, 600));
        assert_eq!(get("Door"), (2, 614, 295)); // (600 - 3 × 3) / 2 = 295.5
        assert_eq!(b.parts.last().unwrap().width, 295_500_000);
    }

    #[test]
    fn everything_fits_together_at_many_sizes() {
        let mut made = 0;
        for shape in [Shape::Base, Shape::Wall, Shape::Bookcase, Shape::Drawer] {
            for (unit, t, b) in [(Unit::Mm, 18 * MM, 6 * MM), (Unit::In, 48 * SIXTY_FOURTH, 16 * SIXTY_FOURTH), (Unit::Mm, 12_300_000, 3_175_000)] {
                for w in [150, 333, 600, 1201] {
                    for h in [90, 250, 720, 2000] {
                        for n in 0..5 {
                            let s = Spec {
                                width: w * MM + n as i64 * SIXTY_FOURTH,
                                height: h * MM,
                                depth: (200 + 90 * n as i64) * MM,
                                shelves: n,
                                doors: n % 4,
                                kick: [0, 80 * MM][n as usize % 2],
                                qty: 1 + n,
                                ..spec(shape)
                            };
                            let m = mats(t, b);
                            if let Ok(b) = build(&s, &m, unit) {
                                fits(&s, &m, &b);
                                made += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(made > 400, "{made}");
    }

    #[test]
    fn impossible_ones_say_why() {
        let m = mats(18 * MM, 6 * MM);
        for (s, word) in [
            (Spec { width: 60 * MM, ..spec(Shape::Base) }, "narrow"),
            (Spec { depth: 40 * MM, ..spec(Shape::Wall) }, "deep"),
            (Spec { height: 120 * MM, ..spec(Shape::Base) }, "high"),
            (Spec { shelves: 15, ..spec(Shape::Base) }, "shelves"),
            (Spec { back_id: "?".into(), ..spec(Shape::Base) }, "back"),
            (Spec { kick: 10 * MM, ..spec(Shape::Base) }, "plinth"),
        ] {
            let e = build(&s, &m, Unit::Mm).unwrap_err();
            assert!(e.contains(word), "{e}");
        }
    }
}
