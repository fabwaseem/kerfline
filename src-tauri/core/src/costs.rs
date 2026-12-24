// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! What a job costs, in whole cents throughout.

use crate::model::*;
use crate::plan::Plan;
use crate::units::Nm;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Buy {
    pub material: String,
    pub name: String,
    pub length: Nm,
    pub width: Nm,
    pub need: u32,
    pub on_hand: u32,
    pub buy: u32,
    pub cost: i64,
    /// Price of what is bought.
    pub amount: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TapeUse {
    pub name: String,
    /// Along the finished edges, before the allowance.
    pub net: Nm,
    /// With the allowance.
    pub gross: Nm,
    pub cost_per_m: i64,
    pub amount: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Costs {
    pub stock: Vec<Buy>,
    pub offcuts_used: u32,
    pub tapes: Vec<TapeUse>,
    /// Every sheet the plan uses, whether bought or on hand.
    pub material: i64,
    pub tape: i64,
    pub extras: i64,
    pub labour: i64,
    pub subtotal: i64,
    pub markup: i64,
    pub net: i64,
    pub tax: i64,
    pub total: i64,
    /// Stock by cabinet: each carries the part of every sheet that its parts take, waste included.
    pub groups: Vec<Group>,
    /// Sheets or tapes without a price, so the sum is too low.
    pub unpriced: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub name: String,
    pub parts: u32,
    pub stock: i64,
}

/// Tape glued on is a little longer than the edge and trimmed flush.
pub const TAPE_EXTRA_PERCENT: i128 = 10;

/// `a * b / c`, halves rounded up.
fn share(a: i64, b: i128, c: i128) -> i64 {
    ((a as i128 * b * 2 + c) / (2 * c)) as i64
}

/// `on_hand` comes from the stock room as it is now, not from the day of the plan.
pub fn costs(costing: &Costing, plan: &Plan, now: &[Material], tapes: &[Tape]) -> Costs {
    let mut c = Costs::default();
    for mp in &plan.materials {
        let mut used: BTreeMap<&str, u32> = BTreeMap::new();
        for s in &mp.sheets {
            if s.piece.is_some() {
                // Paid for with the sheet it came from.
            } else if s.offcut.is_empty() {
                *used.entry(&s.stock_id).or_default() += 1;
            } else {
                c.offcuts_used += 1;
            }
        }
        let live = now.iter().find(|m| m.id == mp.material.id);
        for z in &mp.material.sizes {
            let Some(&need) = used.get(z.id.as_str()) else { continue };
            // Prices follow the stock room, so a late price reaches an old plan.
            let live = live.and_then(|m| m.sizes.iter().find(|x| x.id == z.id));
            let (on_hand, cost) = live.map_or((0, z.cost), |x| (x.on_hand, x.cost));
            let buy = need.saturating_sub(on_hand);
            if cost == 0 {
                c.unpriced.push(format!("{} {}", mp.material.name, z.name).trim().to_owned());
            }
            c.material += cost * need as i64;
            c.stock.push(Buy {
                material: mp.material.name.clone(),
                name: z.name.clone(),
                length: z.length,
                width: z.width,
                need,
                on_hand,
                buy,
                cost,
                amount: cost * buy as i64,
            });
        }
    }
    c.groups = groups(plan, now);
    let mut lengths: BTreeMap<&str, i128> = BTreeMap::new();
    for p in &plan.parts {
        for (edge, along) in
            [(&p.edges.l1, p.length), (&p.edges.l2, p.length), (&p.edges.w1, p.width), (&p.edges.w2, p.width)]
        {
            if let Some(id) = edge {
                *lengths.entry(id).or_default() += along as i128 * p.qty as i128;
            }
        }
    }
    for (id, net) in lengths {
        let Some(t) = tapes.iter().chain(&plan.tapes).find(|t| t.id == id) else { continue };
        let gross = net * (100 + TAPE_EXTRA_PERCENT) / 100;
        let amount = share(t.cost_per_m, gross, 1_000_000_000);
        if t.cost_per_m == 0 {
            c.unpriced.push(t.name.clone());
        }
        c.tape += amount;
        c.tapes.push(TapeUse { name: t.name.clone(), net: net as Nm, gross: gross as Nm, cost_per_m: t.cost_per_m, amount });
    }
    c.extras = costing.extras.iter().map(|e| e.cost * e.qty as i64).sum();
    c.labour = share(costing.rate, costing.minutes as i128, 60);
    c.subtotal = c.material + c.tape + c.extras + c.labour;
    c.markup = share(c.subtotal, costing.markup as i128, 10_000);
    c.net = c.subtotal + c.markup;
    c.tax = share(c.net, costing.tax as i128, 10_000);
    c.total = c.net + c.tax;
    c
}

fn groups(plan: &Plan, now: &[Material]) -> Vec<Group> {
    let mut out: Vec<Group> = vec![];
    for p in plan.parts.iter().filter(|p| p.qty > 0) {
        match out.iter_mut().find(|g| g.name == p.group) {
            Some(g) => g.parts += p.qty,
            None => out.push(Group { name: p.group.clone(), parts: p.qty, stock: 0 }),
        }
    }
    for mp in &plan.materials {
        let live = now.iter().find(|m| m.id == mp.material.id);
        let price = |id: &str| live.unwrap_or(&mp.material).sizes.iter().find(|z| z.id == id).map_or(0, |z| z.cost);
        let cost: i64 = mp.sheets.iter().filter(|s| s.fresh()).map(|s| price(&s.stock_id)).sum();
        let mut area = vec![0i128; out.len()];
        for q in mp.sheets.iter().flat_map(|s| &s.placed) {
            if let Some(p) = plan.parts.iter().find(|p| p.id == q.part_id)
                && let Some(i) = out.iter().position(|g| g.name == p.group)
            {
                area[i] += q.rect.l as i128 * q.rect.w as i128;
            }
        }
        // Rounded along the running sum, so that the shares add up to the cent.
        let whole = area.iter().sum::<i128>().max(1);
        let (mut sum, mut given) = (0i128, 0i64);
        for (g, a) in out.iter_mut().zip(area) {
            sum += a;
            let to = share(cost, sum, whole);
            g.stock += to - given;
            given = to;
        }
    }
    out
}

/// `1234.50`, without a currency.
pub fn plain(cents: i64, digits: u32) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let n = cents.unsigned_abs();
    if digits == 0 {
        return format!("{sign}{n}");
    }
    let ten = 10u64.pow(digits);
    format!("{sign}{}.{:0w$}", n / ten, n % ten, w = digits as usize)
}

/// Yen and a few others have no smaller unit.
pub fn digits(currency: &str) -> u32 {
    if matches!(currency, "JPY" | "KRW" | "CLP" | "ISK" | "VND") { 0 } else { 2 }
}

pub fn money(cents: i64, currency: &str) -> String {
    let p = plain(cents.abs(), digits(currency));
    let (w, f) = p.split_once('.').map_or((p.as_str(), String::new()), |(w, f)| (w, format!(".{f}")));
    let mut g = String::new();
    for (i, c) in w.chars().enumerate() {
        if i > 0 && (w.len() - i) % 3 == 0 {
            g.push(',');
        }
        g.push(c);
    }
    let sign = if cents < 0 { "-" } else { "" };
    match currency {
        "USD" => format!("{sign}${g}{f}"),
        "EUR" => format!("{sign}€{g}{f}"),
        "GBP" => format!("{sign}£{g}{f}"),
        c => format!("{sign}{c} {g}{f}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{MaterialPlan, Sheet};
    use crate::units::MM;

    #[test]
    fn a_quote_worked_out_by_hand() {
        // 3 sheets at 84.95, one of them on hand. Tape: 2 × 2.4 m + 10% = 5.28 m at 0.85 = 4.488.
        // Hinges 4 × 3.20. 90 minutes at 45.00. Markup 15%, tax 19%.
        let m = Material {
            id: "m".into(),
            name: "Birch".into(),
            sizes: vec![Size { id: "s".into(), cost: 8495, on_hand: 1, buy: true, ..Default::default() }],
            ..Default::default()
        };
        let sheet = |id: &str, off: &str| Sheet {
            stock_id: id.into(),
            offcut: off.into(),
            ..Default::default()
        };
        let tapes = [Tape { id: "t".into(), name: "Birch tape".into(), thickness: 0, cost_per_m: 85 }];
        let plan = Plan {
            options: Options::default(),
            parts: vec![Part {
                qty: 2,
                length: 2400 * MM,
                width: 300 * MM,
                edges: Edges { l1: Some("t".into()), ..Default::default() },
                ..Default::default()
            }],
            tapes: vec![],
            materials: vec![MaterialPlan {
                material: m.clone(),
                sheets: vec![sheet("s", ""), sheet("s", ""), sheet("s", ""), sheet("o", "K1")],
                unplaced: vec![],
                proven: false,
            }],
            made_at: String::new(),
            rounds: 0,
        };
        let k = Costing {
            extras: vec![Extra { qty: 4, cost: 320, ..Default::default() }],
            minutes: 90,
            rate: 4500,
            markup: 1500,
            tax: 1900,
            ..Default::default()
        };
        let c = costs(&k, &plan, &[m], &tapes);
        assert_eq!((c.material, c.tape, c.extras, c.labour), (25485, 449, 1280, 6750));
        assert_eq!(c.subtotal, 33964);
        assert_eq!(c.markup, 5095); // 5094.6
        assert_eq!(c.net, 39059);
        assert_eq!(c.tax, 7421); // 7421.21
        assert_eq!(c.total, 46480);
        assert_eq!((c.stock[0].need, c.stock[0].on_hand, c.stock[0].buy, c.stock[0].amount), (3, 1, 2, 16990));
        assert_eq!(c.offcuts_used, 1);
        assert!(c.unpriced.is_empty());
    }

    #[test]
    fn money_reads_well() {
        assert_eq!(money(123456789, "USD"), "$1,234,567.89");
        assert_eq!(money(-5, "EUR"), "-€0.05");
        assert_eq!(money(1500, "JPY"), "JPY 1,500");
        assert_eq!(money(100000, "CHF"), "CHF 1,000.00");
    }
}
