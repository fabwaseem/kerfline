// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum

//! Lengths are whole nanometres. A millimetre, a thousandth of an inch and a 64th of
//! an inch are all whole numbers of them, so nothing is ever rounded on the way in.

use serde::{Deserialize, Serialize};

pub type Nm = i64;
pub const MM: Nm = 1_000_000;
pub const INCH: Nm = 25_400_000;
pub const SIXTY_FOURTH: Nm = INCH / 64;
/// 100 m. Longer entries are typing mistakes.
pub const MAX: Nm = 100_000 * MM;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    #[default]
    Mm,
    In,
}

/// Reads `600`, `23,5`, `23 3/4`, `23-3/4`, `2' 3 1/2"`, `60 cm`, `1/2 in`.
/// `Err` says in plain words what is wrong.
pub fn parse(text: &str, unit: Unit) -> Result<Nm, String> {
    let no = || format!("“{}” is not a size.", text.trim());
    let mut s = text
        .trim()
        .to_lowercase()
        .replace(['”', '“', '″'], "\"")
        .replace(['’', '‘', '′'], "'")
        .replace("''", "\"")
        .replace(['\u{a0}', '\u{202f}', '\t'], " ")
        .replace('⁄', "/");
    for (c, f) in [
        ('½', "1/2"),
        ('¼', "1/4"),
        ('¾', "3/4"),
        ('⅛', "1/8"),
        ('⅜', "3/8"),
        ('⅝', "5/8"),
        ('⅞', "7/8"),
    ] {
        s = s.replace(c, &format!(" {f}"));
    }
    let s = s.trim();
    if s.is_empty() {
        return Err("Enter a size.".into());
    }
    if s.starts_with('-') {
        return Err("A size cannot be negative.".into());
    }
    let mut total = 0;
    let mut rest = s;
    if let Some((feet, more)) = s.split_once('\'') {
        total = number(feet, 12 * INCH).ok_or_else(no)??;
        rest = more.trim();
        if rest.is_empty() {
            return in_range(total);
        }
        rest = rest.trim_end_matches('"').trim_end_matches("in").trim();
        total += number(rest.trim_start_matches('-'), INCH).ok_or_else(no)??;
        return in_range(total);
    }
    for (suffix, scale) in [
        ("inches", INCH),
        ("inch", INCH),
        ("mm", MM),
        ("cm", 10 * MM),
        ("in", INCH),
        ("ft", 12 * INCH),
        ("\"", INCH),
        ("m", 1000 * MM),
    ] {
        if let Some(n) = rest.strip_suffix(suffix) {
            return in_range(total + number(n, scale).ok_or_else(no)??);
        }
    }
    let scale = match unit {
        Unit::Mm => MM,
        Unit::In => INCH,
    };
    in_range(total + number(rest, scale).ok_or_else(no)??)
}

fn in_range(n: Nm) -> Result<Nm, String> {
    if n > MAX {
        return Err("That is longer than 100 m. Check the size and its unit.".into());
    }
    Ok(n)
}

/// `None`: not a number. `Err`: a number finer than Kerfline keeps exactly.
fn number(s: &str, scale: Nm) -> Option<Result<Nm, String>> {
    let fine = || {
        Err("That is finer than Kerfline keeps exactly. Use up to three decimals, or 64ths of an inch.".to_string())
    };
    let s = s.trim();
    let digits = |t: &str| -> Option<i128> {
        if t.is_empty() || t.len() > 12 || !t.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        t.parse().ok()
    };
    if let Some((left, den)) = s.split_once('/') {
        let left = left.trim_end();
        let (whole, num) = match left.rfind([' ', '-']) {
            Some(i) => (digits(left[..i].trim())?, digits(left[i + 1..].trim())?),
            None => (0, digits(left)?),
        };
        let den = digits(den.trim())?;
        if den == 0 {
            return None;
        }
        let top = (whole * den + num) * scale as i128;
        if top % den != 0 {
            return Some(fine());
        }
        return Some(Ok(i64::try_from(top / den).ok()?));
    }
    // One separator, comma or point, is a decimal mark.
    let marks = s.matches([',', '.']).count();
    if marks > 1 {
        return None;
    }
    let (a, b) = s.split_once([',', '.']).unwrap_or((s, ""));
    let whole = if a.is_empty() && !b.is_empty() { 0 } else { digits(a)? };
    if marks == 1 && b.is_empty() {
        return Some(Ok(i64::try_from(whole * scale as i128).ok()?));
    }
    let b = b.trim_end_matches('0');
    let (frac, ten) = if b.is_empty() { (0, 1) } else { (digits(b)?, 10i128.pow(b.len() as u32)) };
    let top = (whole * ten + frac) * scale as i128;
    if top % ten != 0 {
        return Some(fine());
    }
    Some(Ok(i64::try_from(top / ten).ok()?))
}

/// The bare number, without a unit. `≈` marks a value that had to be rounded.
pub fn show(n: Nm, unit: Unit) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let n = n.unsigned_abs() as i64;
    match unit {
        Unit::Mm => {
            let micro = (n + 500) / 1000;
            let approx = if n % 1000 == 0 { "" } else { "≈" };
            let (w, f) = (micro / 1000, micro % 1000);
            if f == 0 {
                format!("{approx}{sign}{w}")
            } else {
                format!("{approx}{sign}{w}.{}", format!("{f:03}").trim_end_matches('0'))
            }
        }
        Unit::In => {
            let ticks = (n + SIXTY_FOURTH / 2) / SIXTY_FOURTH;
            let approx = if n % SIXTY_FOURTH == 0 { "" } else { "≈" };
            let (w, mut num, mut den) = (ticks / 64, ticks % 64, 64);
            while num != 0 && num % 2 == 0 {
                num /= 2;
                den /= 2;
            }
            match (w, num) {
                (w, 0) => format!("{approx}{sign}{w}"),
                (0, _) => format!("{approx}{sign}{num}/{den}"),
                _ => format!("{approx}{sign}{w} {num}/{den}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same cases run against the TypeScript twin of this file.
    #[test]
    fn shared_cases() {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../../../src/lib/units.cases.json")).unwrap();
        for c in v["parse"].as_array().unwrap() {
            let unit = if c[1] == "in" { Unit::In } else { Unit::Mm };
            let got = parse(c[0].as_str().unwrap(), unit).ok();
            assert_eq!(got, c[2].as_i64(), "{c}");
        }
        for c in v["show"].as_array().unwrap() {
            let unit = if c[1] == "in" { Unit::In } else { Unit::Mm };
            assert_eq!(show(c[0].as_i64().unwrap(), unit), c[2].as_str().unwrap(), "{c}");
        }
    }

    #[test]
    fn every_64th_and_every_thousandth_survives() {
        for i in 0..=64 * 120 {
            let n = i * SIXTY_FOURTH;
            assert_eq!(parse(&show(n, Unit::In), Unit::In), Ok(n));
        }
        for i in 0..50_000 {
            let n = i * 1000;
            assert_eq!(parse(&show(n, Unit::Mm), Unit::Mm), Ok(n));
        }
    }

    #[test]
    fn odd_text_never_panics() {
        for t in ["", "'", "\"", "/", "1/", "/2", "1/0", "--", "1..2", "999999999999999", "🦀", "1 2 3", "' \"", "-", "- 1/2"] {
            for u in [Unit::Mm, Unit::In] {
                let _ = parse(t, u);
            }
        }
    }
}
