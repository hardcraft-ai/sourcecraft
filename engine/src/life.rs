// SPDX-License-Identifier: Apache-2.0
//! A part's life ahead and its compliance, read from what the catalogue holds: the sellers' words
//! (lifecycle, last day to order, "discontinued", a suggested replacement, RoHS and REACH), the
//! notices kept with the part, what the user declared from the maker's papers (the year it came
//! out, the RoHS exemptions it is made under, PFAS), and how long a part of its kind is commonly
//! made (`rules/life.json`). The estimate is no prophecy: every reason behind it is said.

use crate::catalog::{num, text};
use crate::json::Json;

const LIFE: &str = include_str!("../../rules/life.json");
const COMPLIANCE: &str = include_str!("../../rules/compliance.json");

pub fn rules() -> Json {
    Json::parse(COMPLIANCE).unwrap_or(Json::Null)
}

/// An EU RoHS exemption: its entry, what it is for, the last day it may be used.
pub struct Exemption {
    pub id: String,
    pub what: String,
    pub until: String,
    pub unsure: bool,
}

pub fn exemptions() -> Vec<Exemption> {
    rules()
        .get("rohs_exemptions")
        .map(|l| l.as_arr().to_vec())
        .unwrap_or_default()
        .iter()
        .map(|e| Exemption { id: text(e, "id"), what: text(e, "what"), until: text(e, "until"), unsure: e.get("unsure").and_then(|v| v.as_bool()).unwrap_or(false) })
        .collect()
}

pub fn exemption(id: &str) -> Option<Exemption> {
    let want = id.trim().to_lowercase().replace(' ', "");
    exemptions().into_iter().find(|e| e.id.to_lowercase() == want)
}

/// The kind of part and the years such a part is commonly made, by the words of its category and
/// description.
pub fn kind_of(p: &Json) -> (String, f64) {
    let rules = Json::parse(LIFE).unwrap_or(Json::Null);
    let words = format!(" {} {} {} ", text(p, "category"), text(p, "description"), text(p, "mpn")).to_lowercase();
    for k in rules.get("kinds").map(|k| k.as_arr()).unwrap_or(&[]) {
        if k.get("words").map(|w| w.as_arr()).unwrap_or(&[]).iter().filter_map(|w| w.as_str()).any(|w| words.contains(w)) {
            return (text(k, "kind"), num(k, "years"));
        }
    }
    ("part".into(), rules.get("default_years").and_then(|v| v.as_f64()).unwrap_or(12.0))
}

/// What the user declared of the part from the maker's papers.
pub fn declared(p: &Json) -> Json {
    p.get("declared").cloned().unwrap_or_else(|| Json::obj(vec![]))
}

/// The life ahead of a part.
#[derive(Debug, Clone)]
pub struct Life {
    /// ended, high, medium, low
    pub risk: &'static str,
    /// Years left, lowest and highest, when the year it came out is known.
    pub years: Option<(f64, f64)>,
    pub kind: String,
    pub why: Vec<String>,
}

impl Life {
    pub fn to_json(&self) -> Json {
        let mut j = Json::obj(vec![("risk", self.risk.into()), ("kind", self.kind.as_str().into()), ("why", Json::Arr(self.why.iter().map(|w| w.as_str().into()).collect()))]);
        if let Some((lo, hi)) = self.years {
            j.set("years", Json::Arr(vec![lo.into(), hi.into()]));
        }
        j
    }
}

fn this_year() -> f64 {
    crate::time::now_iso().get(..4).and_then(|y| y.parse().ok()).unwrap_or(2026.0)
}

/// How a part's life looks: ended when the sellers say it is gone; high when they say it is going
/// (or a seller suggests what to take in its place, or a notice says it is discontinued); medium
/// when it is old for its kind, not kept in stock, one seller's only, or slow to come from the
/// maker; low otherwise. `stocked`: how many sellers have some.
pub fn estimate(p: &Json, fact: Option<&Json>) -> Life {
    let (kind, typical) = kind_of(p);
    let mut why = Vec::new();
    let life = crate::preferred::lifecycle(p, fact);
    let sources = p.get("sources").map(|s| s.as_arr().to_vec()).unwrap_or_default();
    let mut risk = match crate::preferred::life_level(&life) {
        Some("bad") => "ended",
        Some(_) => "high",
        None => "low",
    };
    if risk != "low" {
        why.push(format!("the sellers say {life}"));
    }
    let raise = |risk: &mut &'static str, to: &'static str| {
        let rank = |r: &str| ["low", "medium", "high", "ended"].iter().position(|x| *x == r).unwrap_or(0);
        if rank(to) > rank(risk) {
            *risk = to;
        }
    };
    for s in &sources {
        let seller = text(s, "seller");
        if !text(s, "last_buy").is_empty() {
            raise(&mut risk, "high");
            why.push(format!("{seller}: last day to order {}", text(s, "last_buy")));
        }
        let r = text(s, "replacement");
        // The same part on another reel (DBVR for DBVT) says nothing of its life.
        if !r.is_empty() && !packing_of(&text(p, "mpn"), &r) {
            raise(&mut risk, "high");
            why.push(format!("{seller} suggests {r} in its place"));
        }
        for sig in s.get("signals").map(|l| l.as_arr()).unwrap_or(&[]).iter().filter_map(|x| x.as_str()) {
            match sig {
                "discontinued" | "end of life" => {
                    raise(&mut risk, "high");
                    why.push(format!("{seller}: {sig}"));
                }
                _ => {
                    raise(&mut risk, "medium");
                    why.push(format!("{seller}: {sig}"));
                }
            }
        }
        if num(s, "lead_days") > crate::settings::watch("long_lead_days") {
            raise(&mut risk, "medium");
            why.push(format!("{seller}: the maker takes {} days to deliver", num(s, "lead_days")));
        }
    }
    for n in p.get("notices").map(|l| l.as_arr()).unwrap_or(&[]) {
        let w = text(n, "what").to_lowercase();
        if ["discontinu", "obsolete", "end of life", "eol", "last time buy", "pdn"].iter().any(|x| w.contains(x)) {
            raise(&mut risk, "high");
            why.push(format!("notice {}: {}", text(n, "at").get(..10).unwrap_or(""), text(n, "what")));
        }
    }
    for n in p.get("pcns").map(|l| l.as_arr()).unwrap_or(&[]) {
        let w = format!("{} {}", text(n, "type"), text(n, "what")).to_lowercase();
        if ["discontinu", "obsolete", "end of life", "eol", "last time buy", "pdn"].iter().any(|x| w.contains(x)) && !why.iter().any(|y| y.contains(&text(n, "what"))) {
            raise(&mut risk, "high");
            why.push(format!("notice of change {}: {} {}", text(n, "date"), text(n, "type"), text(n, "what")));
        }
    }
    let stocked = sources.iter().filter(|s| num(s, "stock") > 0.0).count();
    let generic = p.get("generic").and_then(|v| v.as_bool()).unwrap_or(false);
    if stocked == 1 && sources.len() > 1 && !generic {
        raise(&mut risk, "medium");
        why.push("one seller has it in stock".into());
    }
    let d = declared(p);
    let out = d.get("introduced").and_then(|v| v.as_f64()).or_else(|| fact.and_then(|f| f.get("introduced")).and_then(|v| v.as_f64()));
    let years = out.map(|y| {
        let left = typical - (this_year() - y);
        (((left - typical * 0.3).max(0.0) * 10.0).round() / 10.0, ((left + typical * 0.3).max(0.0) * 10.0).round() / 10.0)
    });
    if let (Some(y), Some((lo, hi))) = (out, years) {
        why.push(format!("came out in {y}; parts of its kind ({kind}) are commonly made some {typical} years: {lo} to {hi} years left"));
        if hi <= 2.0 {
            raise(&mut risk, "high");
        } else if lo <= 2.0 {
            raise(&mut risk, "medium");
        }
    }
    Life { risk, years, kind, why }
}

/// A compliance finding: level, what, and whether it is RoHS by an exemption that ends.
#[derive(Debug, Clone)]
pub struct Finding {
    pub level: &'static str,
    pub what: String,
    /// Days to the end of the exemption it rests on, when one is known.
    pub days: Option<i64>,
}

/// What the part's compliance calls for: not RoHS, RoHS by an exemption (and when that ends),
/// REACH affected, PFAS declared.
pub fn compliance(p: &Json) -> Vec<Finding> {
    let mut out = Vec::new();
    let c = p.get("compliance").cloned().unwrap_or(Json::Null);
    let rohs = text(&c, "rohs");
    let l = rohs.to_lowercase();
    let d = declared(p);
    let named: Vec<String> = d.get("rohs_exemptions").map(|e| e.as_arr().iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if l.contains("non") || l.starts_with("not ") || l == "not rohs" {
        out.push(Finding { level: "bad", what: format!("not RoHS compliant ({rohs})"), days: None });
    } else if l.contains("exemption") || !named.is_empty() {
        if named.is_empty() {
            out.push(Finding { level: "warn", what: "RoHS by an exemption, which one not known: read the maker's declaration and declare it".into(), days: None });
        }
        for id in &named {
            match exemption(id) {
                Some(e) => {
                    let left = crate::time::days_until(&e.until);
                    let level = match left {
                        Some(n) if n < 0 => "bad",
                        Some(n) if n as f64 <= crate::settings::watch("exemption_warn_days") => "warn",
                        _ => "info",
                    };
                    let when = match left {
                        Some(n) if n < 0 => format!("ended {}", e.until),
                        Some(n) => format!("ends {} ({n} days){}", e.until, if e.unsure { ", day not sure" } else { "" }),
                        None => "end not known".into(),
                    };
                    out.push(Finding { level, what: format!("RoHS by exemption {} ({}), which {when}", e.id, e.what), days: left });
                }
                None => out.push(Finding { level: "warn", what: format!("RoHS by exemption {id}, not one of the list: check it"), days: None }),
            }
        }
    }
    let reach = text(&c, "reach").to_lowercase();
    if reach.contains("affected") && !reach.contains("unaffected") {
        out.push(Finding { level: "warn", what: format!("REACH: {} (a substance of very high concern; tell the buyers, SCIP)", text(&c, "reach")), days: None });
    }
    if text(&d, "pfas") == "contains" {
        out.push(Finding { level: "warn", what: "contains PFAS by the maker's declaration: the EU restriction is being decided".into(), days: None });
    }
    out
}

/// Whether a seller's suggestion is the part itself in another packing: the same number but for its
/// last letter or two (`SN74LVC1G00DBVR` and `595-SN74LVC1G00DBVT`, `ADS1220IPWR` and `ADS1220IPW`).
pub fn packing_of(mpn: &str, suggested: &str) -> bool {
    // A seller's own prefix: digits and a dash (Mouser's 595-).
    let r = match suggested.split_once('-') {
        Some((pre, rest)) if !pre.is_empty() && pre.chars().all(|c| c.is_ascii_digit()) => rest,
        _ => suggested,
    };
    let (a, b): (Vec<char>, Vec<char>) = (mpn.to_uppercase().chars().collect(), r.to_uppercase().chars().collect());
    let common = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    // A reel's letter, not a grade's digit (STM32L432KBU6 and ..U3 differ in temperature).
    let letters = |t: &[char]| t[common..].iter().all(|c| c.is_ascii_alphabetic());
    a.len() >= 6 && a.len().abs_diff(b.len()) <= 1 && common + 2 >= a.len().max(b.len()) && common < a.len().max(b.len()) && letters(&a) && letters(&b)
}

#[cfg(test)]
mod tests {
    #[test]
    fn another_reel_of_the_same_part_is_no_sign_of_its_end() {
        assert!(super::packing_of("SN74LVC1G00DBVR", "595-SN74LVC1G00DBVT"));
        assert!(super::packing_of("ADS1220IPWR", "595-ADS1220IPW"));
        assert!(!super::packing_of("TMP117AIDRVR", "TMP119AIDRVR"));
        assert!(!super::packing_of("STM32L432KBU6", "STM32L432KBU3"));
        assert!(!super::packing_of("X", "Y"));
    }

    use super::*;

    #[test]
    fn a_part_going_out_and_an_exemption_that_ends_are_told_with_their_reasons() {
        let p = Json::parse(r#"{"id":"P1","mpn":"X","category":"Integrated Circuits (ICs) / Data Acquisition","description":"IC ADC 24BIT","lifecycle":"Active",
            "sources":[{"seller":"mouser","code":"m","stock":5,"replacement":"Y"},{"seller":"digikey","code":"d","stock":0,"signals":["not normally stocked"]}],
            "compliance":{"rohs":"RoHS Compliant by Exemption","reach":"REACH Affected"},
            "declared":{"introduced":2010,"rohs_exemptions":["7(c)-I"],"pfas":"contains"}}"#).unwrap();
        let l = estimate(&p, None);
        assert_eq!(l.risk, "high", "{l:?}");
        assert!(l.why.iter().any(|w| w == "mouser suggests Y in its place"), "{l:?}");
        assert_eq!(l.kind, "analog or power");
        assert!(l.years.is_some());
        let c = compliance(&p);
        assert!(c.iter().any(|f| f.what.starts_with("RoHS by exemption 7(c)-I")), "{c:?}");
        assert!(c.iter().any(|f| f.what.starts_with("REACH")), "{c:?}");
        assert!(c.iter().any(|f| f.what.contains("PFAS")), "{c:?}");
        let plain = Json::parse(r#"{"id":"P2","mpn":"R","description":"RES 10K 0603","lifecycle":"Active","sources":[{"seller":"jlcpcb","code":"c","stock":9}],"compliance":{"rohs":"ROHS3 Compliant","reach":"REACH Unaffected"}}"#).unwrap();
        assert_eq!(estimate(&plain, None).risk, "low");
        assert!(compliance(&plain).is_empty());
        assert_eq!(kind_of(&plain).0, "passive");
    }
}
