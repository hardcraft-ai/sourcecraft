// SPDX-License-Identifier: Apache-2.0
//! Public facts about parts: what is the same for everyone who uses a part. Its package as the
//! datasheet gives it, the marking printed on it, the footprints that fit it, its lifecycle, and for
//! each where it was read. One file per part, `facts/<maker>/<number>.json`, written in our own words
//! and measures: never text, tables or figures copied from a datasheet.
//!
//! ```json
//! {
//!   "mpn": "STM32F072C8T6",
//!   "maker": "STMicroelectronics",
//!   "description": "32-bit Arm Cortex-M0 microcontroller, 64 KB flash, USB device without a crystal",
//!   "package": { "name": "LQFP-48", "pins": 48, "pitch": 0.5, "body": [7, 7] },
//!   "marking": "STM32 | F072C8T6 | {Y}{WW} | {R}",
//!   "footprints": ["Package_QFP:LQFP-48_7x7mm_P0.5mm"],
//!   "symbols": ["MCU_ST_STM32F0:STM32F072C8Tx"],
//!   "design": ["2.0 to 3.6 V supply; 100 nF at every VDD pin and 4.7 µF for the lot"],
//!   "lifecycle": "active",
//!   "read": [{ "facts": ["package", "marking"], "doc": "https://…", "where": "package and marking sections", "on": "2026-12-05" }]
//! }
//! ```
//!
//! The marking is its lines from top to bottom, ` | ` between them; a part that changes from piece to
//! piece (date code, lot, plant) is in braces with a letter for it. Measures are millimetres.

use crate::json::Json;
use std::path::{Path, PathBuf};

/// Lifecycle words a fact may say.
pub const LIFECYCLES: &[&str] = &["active", "nrnd", "last-time-buy", "obsolete", "preview"];

/// Where the facts are: `SOURCECRAFT_FACTS`, else `<home>/facts`.
pub fn dir() -> PathBuf {
    match std::env::var("SOURCECRAFT_FACTS") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => crate::home().join("facts"),
    }
}

/// A file name for a maker or a number: letters, digits, - . _ kept, the rest as -.
pub fn slug(s: &str) -> String {
    s.trim().chars().map(|c| if c.is_ascii_alphanumeric() || "-._".contains(c) { c } else { '-' }).collect()
}

/// The folder of a maker: the one that is there already for it, whatever a seller calls the
/// maker (`Diodes` for "Diodes Incorporated", `Texas-Instruments` for "Texas Instruments Inc."),
/// else the maker's name as a file name. Looked for in each of `dirs` in turn.
pub fn maker_folder(dirs: &[&Path], maker: &str) -> String {
    let want = slug(maker);
    let low = want.to_lowercase();
    for d in dirs {
        let names: Vec<String> = crate::store::subdirs(d).into_iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
        // The same name, or one that is the other's first words.
        let same = |n: &String| {
            let n = n.to_lowercase();
            n == low || low.strip_prefix(&n).is_some_and(|r| r.starts_with('-')) || n.strip_prefix(&low).is_some_and(|r| r.starts_with('-'))
        };
        if let Some(n) = names.into_iter().find(same) {
            return n;
        }
    }
    want
}

/// Every fact file under a directory, with what was read from it.
pub fn load(dir: &Path) -> Vec<(PathBuf, Result<Json, String>)> {
    let mut out = Vec::new();
    for m in crate::store::subdirs(dir) {
        for (f, t) in crate::store::read_all(&m, "json") {
            let j = Json::parse(&t);
            out.push((f, j));
        }
    }
    out
}

fn of_number(dir: &Path, mpn: &str) -> Vec<Json> {
    load(dir).into_iter().filter_map(|(_, j)| j.ok()).filter(|j| word(j, "mpn").eq_ignore_ascii_case(mpn)).collect()
}

fn word(j: &Json, k: &str) -> String {
    j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

/// The facts of one part by its number (case ignored): the maker's when it is named, as a number
/// may be several makers' part, else the first there are.
pub fn find(dir: &Path, mpn: &str, maker: Option<&str>) -> Option<Json> {
    of_number(dir, mpn).into_iter().find(|j| !crate::makers::differ(&word(j, "maker"), maker.unwrap_or("")))
}

/// The makers with facts of a number.
pub fn makers(dir: &Path, mpn: &str) -> Vec<String> {
    of_number(dir, mpn).iter().map(|j| word(j, "maker")).collect()
}

/// What is wrong with a fact file; empty when nothing.
pub fn check(file: &Path, j: &Json) -> Vec<String> {
    let mut bad = Vec::new();
    let s = |k: &str| j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    for k in ["mpn", "maker", "description"] {
        if s(k).trim().is_empty() {
            bad.push(format!("no {k}"));
        }
    }
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if !s("mpn").is_empty() && slug(&s("mpn")) != stem {
        bad.push(format!("the file is {stem}.json, the number {}: name it {}.json", s("mpn"), slug(&s("mpn"))));
    }
    let maker_dir = file.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if !s("maker").is_empty() && slug(&s("maker")) != maker_dir {
        bad.push(format!("the folder is {maker_dir}, the maker {}: put it in {}/", s("maker"), slug(&s("maker"))));
    }
    match j.get("package") {
        Some(p) => {
            if p.get("name").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                bad.push("the package has no name".into());
            }
            for k in ["pins", "pitch"] {
                if let Some(v) = p.get(k) {
                    if !v.as_f64().is_some_and(|n| n > 0.0) {
                        bad.push(format!("package {k} is not a positive number"));
                    }
                }
            }
            if let Some(b) = p.get("body") {
                if b.as_arr().len() != 2 || !b.as_arr().iter().all(|n| n.as_f64().is_some_and(|n| n > 0.0)) {
                    bad.push("package body is not [width, length] in mm".into());
                }
            }
        }
        None => bad.push("no package".into()),
    }
    let m = s("marking");
    if !m.is_empty() {
        let mut depth = 0i32;
        for c in m.chars() {
            depth += match c {
                '{' => 1,
                '}' => -1,
                _ => 0,
            };
            if !(0..=1).contains(&depth) {
                break;
            }
        }
        if depth != 0 {
            bad.push(format!("the marking's braces do not pair: {m}"));
        }
        if m.split('|').any(|l| l.trim().is_empty()) {
            bad.push(format!("an empty line in the marking: {m}"));
        }
    }
    // Symbols and footprints are named as KiCad names them: LIBRARY:NAME.
    for k in ["footprints", "symbols"] {
        for v in j.get(k).map(|v| v.as_arr()).unwrap_or(&[]) {
            let name = v.as_str().unwrap_or("");
            if !name.split_once(':').is_some_and(|(l, n)| !l.is_empty() && !n.is_empty()) {
                bad.push(format!("{k}: '{name}' is not LIBRARY:NAME"));
            }
        }
    }
    // What a designer must know: a few short lines of our own, not the datasheet retold.
    let design = j.get("design").map(|v| v.as_arr()).unwrap_or(&[]);
    if design.len() > 16 {
        bad.push(format!("design has {} lines: the 16 that matter most", design.len()));
    }
    for d in design {
        let t = d.as_str().unwrap_or("").trim();
        if t.is_empty() || t.chars().count() > 240 {
            bad.push(format!("design: a line is one short sentence (1 to 240 letters): '{}'", t.chars().take(40).collect::<String>()));
        }
    }
    let life = s("lifecycle");
    if !life.is_empty() && !LIFECYCLES.contains(&life.as_str()) {
        bad.push(format!("lifecycle '{life}': one of {}", LIFECYCLES.join(", ")));
    }
    let read = j.get("read").map(|r| r.as_arr()).unwrap_or(&[]);
    if read.is_empty() {
        bad.push("no read: where each fact was read (read: [{doc, where, facts, on}])".into());
    }
    for r in read {
        let t = |k: &str| r.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        if !t("doc").starts_with("http") {
            bad.push("a read without the document's address (doc: https://…)".into());
        }
        if t("on").len() != 10 {
            bad.push("a read without its date (on: YYYY-MM-DD)".into());
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_fact_passes_and_a_bad_one_says_why() {
        let good = Json::parse(r#"{"mpn":"BSS123","maker":"Diodes","description":"n-channel MOSFET","package":{"name":"SOT-23","pins":3,"pitch":0.95},"marking":"K23 | {Y}{M}","lifecycle":"active","read":[{"facts":["package"],"doc":"https://x","on":"2026-12-05"}]}"#).unwrap();
        assert!(check(Path::new("facts/Diodes/BSS123.json"), &good).is_empty());
        let bad = Json::parse(r#"{"mpn":"BSS123","maker":"Diodes","package":{"name":"SOT-23","pitch":0},"marking":"K23 {Y","lifecycle":"dead"}"#).unwrap();
        let why = check(Path::new("facts/Diodes/BSS12.json"), &bad).join("; ");
        let odd = Json::parse(r#"{"mpn":"BSS123","maker":"Diodes","description":"n-channel MOSFET","package":{"name":"SOT-23"},"symbols":["Q_NMOS_GSD"],"design":[""],"read":[{"doc":"https://x","on":"2026-12-05"}]}"#).unwrap();
        let why = check(Path::new("facts/Diodes/BSS123.json"), &odd).join("; ") + "; " + &why;
        for w in ["no description", "name it BSS123.json", "pitch", "braces", "lifecycle", "no read", "'Q_NMOS_GSD' is not LIBRARY:NAME", "design: a line"] {
            assert!(why.contains(w), "{w} in {why}");
        }
        assert_eq!(slug("Texas Instruments"), "Texas-Instruments");
        let d = std::env::temp_dir().join(format!("sourcecraft-makers-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Diodes")).unwrap();
        assert_eq!(maker_folder(&[&d], "Diodes Incorporated"), "Diodes");
        assert_eq!(maker_folder(&[&d], "DiodesZetex"), "DiodesZetex");
        assert_eq!(maker_folder(&[&d], "Nexperia"), "Nexperia");
    }
}
