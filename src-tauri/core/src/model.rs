// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! What a job is made of. These types are stored and are also what the window sees.

use crate::units::{MM, Nm, Unit};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Sheet,
    /// Timber, pipe, trim: only the length is cut.
    Length,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Finish {
    #[default]
    Birch,
    Oak,
    Walnut,
    Pine,
    Mdf,
    White,
    Metal,
}

/// Which way the grain of a sheet runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SheetGrain {
    #[default]
    Length,
    Width,
    None,
}

/// Which side of a part must follow the grain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PartGrain {
    Length,
    Width,
    #[default]
    Any,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Objective {
    #[default]
    Waste,
    Sheets,
    Cost,
    Easy,
}

/// Direction of the first cut across a whole sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FirstCut {
    #[default]
    Either,
    /// Rip: the saw runs along the length.
    Along,
    /// Crosscut: the saw runs across the width.
    Across,
}

/// Taken off each edge before the first part, saw cut included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Trim {
    /// Start of the length.
    pub left: Nm,
    pub right: Nm,
    pub top: Nm,
    pub bottom: Nm,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    pub id: String,
    pub name: String,
    pub length: Nm,
    /// 0 for materials sold by length.
    pub width: Nm,
    /// Price of one, in the smallest unit of the currency.
    pub cost: i64,
    pub on_hand: u32,
    /// Whether more can be bought once those on hand are used.
    pub buy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub finish: Finish,
    pub thickness: Nm,
    pub grain: SheetGrain,
    pub kerf: Nm,
    pub trim: Trim,
    /// Leftovers at least this big are worth keeping.
    pub keep_length: Nm,
    pub keep_width: Nm,
    pub sizes: Vec<Size>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: Kind::Sheet,
            finish: Finish::Birch,
            thickness: 18 * MM,
            grain: SheetGrain::Length,
            kerf: 3 * MM,
            trim: Trim::default(),
            keep_length: 300 * MM,
            keep_width: 150 * MM,
            sizes: vec![],
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Offcut {
    pub id: String,
    pub material_id: String,
    /// Short number written on the piece itself, such as `K12`.
    pub tag: String,
    pub length: Nm,
    pub width: Nm,
    /// Where it came from.
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Edges {
    /// Tape on the two long sides and the two short sides, by tape id.
    pub l1: Option<String>,
    pub l2: Option<String>,
    pub w1: Option<String>,
    pub w2: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Tape {
    pub id: String,
    pub name: String,
    pub thickness: Nm,
    /// Price of one metre, in the smallest unit of the currency.
    pub cost_per_m: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Part {
    pub id: String,
    pub label: String,
    /// Cabinet or assembly it belongs to.
    pub group: String,
    pub qty: u32,
    /// Finished size, tape included.
    pub length: Nm,
    pub width: Nm,
    pub material_id: String,
    pub grain: PartGrain,
    pub edges: Edges,
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    pub objective: Objective,
    pub first_cut: FirstCut,
    pub use_offcuts: bool,
    /// Cut parts smaller by the thickness of their tape.
    pub deduct_tape: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            objective: Objective::Waste,
            first_cut: FirstCut::Either,
            use_offcuts: true,
            deduct_tape: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Extra {
    pub id: String,
    pub name: String,
    pub qty: u32,
    pub cost: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Costing {
    pub extras: Vec<Extra>,
    pub minutes: u32,
    /// Per hour, in the smallest unit of the currency.
    pub rate: i64,
    /// Hundredths of a percent.
    pub markup: u32,
    pub tax: u32,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct Job {
    pub name: String,
    pub client: String,
    pub unit: Unit,
    pub parts: Vec<Part>,
    pub options: Options,
    pub costing: Costing,
}

/// The size the saw has to make: the finished size less the tape.
pub fn cut_size(p: &Part, tapes: &[Tape], deduct: bool) -> (Nm, Nm) {
    if !deduct {
        return (p.length, p.width);
    }
    let t = |id: &Option<String>| {
        id.as_ref()
            .and_then(|id| tapes.iter().find(|t| &t.id == id))
            .map_or(0, |t| t.thickness)
    };
    // Tape on a long side makes the part narrower, tape on a short side shorter.
    (
        p.length - t(&p.edges.w1) - t(&p.edges.w2),
        p.width - t(&p.edges.l1) - t(&p.edges.l2),
    )
}
