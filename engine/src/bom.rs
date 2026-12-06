// SPDX-License-Identifier: Apache-2.0
//! A board's bill of materials seen through the catalogue: each line of `pcbcraft bom --json` with
//! the catalogue's part for it (found by the maker's number or a seller's code, never added), the
//! sellers' offers, the pieces on the shelf, the watch's warnings and the public facts. Nothing is
//! written; this is what a view of the bill of materials shows.

use crate::catalog::{numbers, text, Catalog};
use crate::json::Json;
use crate::products::Warning;

fn s(l: &Json, k: &str) -> String {
    l.get(k).map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.as_f64().map(|n| n.to_string()).unwrap_or_default())).unwrap_or_default()
}

/// The bill of materials with what the catalogue knows. `cat` is None when there is no catalogue:
/// the facts are still looked up.
pub fn enrich(bom: &Json, cat: Option<&Catalog>, facts: &[Json], watch: &[Warning]) -> Json {
    let parts = cat.map(|c| c.parts()).unwrap_or_default();
    let fact_for = |nums: &[String]| facts.iter().find(|f| nums.iter().any(|n| !n.is_empty() && n.eq_ignore_ascii_case(&text(f, "mpn")))).cloned();
    let mut lines = Vec::new();
    for l in bom.get("lines").map(|l| l.as_arr()).unwrap_or(&[]) {
        let (mpn, code) = (s(l, "manufacturer_number"), s(l, "number"));
        let mut line = l.clone();
        let want: Vec<String> = [mpn.to_lowercase(), code.to_lowercase()].into_iter().filter(|n| !n.is_empty()).collect();
        let part = parts.iter().find(|p| numbers(p).iter().any(|n| want.contains(&n.to_lowercase())));
        match part {
            Some(p) => {
                let id = text(p, "id");
                let mut j = Json::obj(vec![]);
                for k in ["id", "mpn", "maker", "description", "lifecycle", "datasheet"] {
                    j.set(k, text(p, k).into());
                }
                for k in ["preferred", "generic"] {
                    j.set(k, p.get(k).and_then(|v| v.as_bool()).unwrap_or(false).into());
                }
                j.set("alternates", p.get("alternates").cloned().unwrap_or(Json::Arr(vec![])));
                j.set("gaps", Json::Arr(crate::preferred::gaps(p, facts).into_iter().map(Json::from).collect()));
                j.set("sources", p.get("sources").cloned().unwrap_or(Json::Arr(vec![])));
                j.set("on_shelf", cat.map(|c| c.on_shelf(&id)).unwrap_or(0.0).into());
                line.set("part", j);
                line.set("warnings", Json::Arr(watch.iter().filter(|w| w.part == id).map(|w| w.to_json()).collect()));
                line.set("facts", fact_for(&numbers(p)).or_else(|| fact_for(&[s(l, "value")])).unwrap_or(Json::Null));
            }
            None => {
                line.set("part", Json::Null);
                line.set("warnings", Json::Arr(vec![]));
                // A part valued by its own number (USBLC6-4SC6) is found by its value.
                line.set("facts", fact_for(&[mpn, code, s(l, "value")]).unwrap_or(Json::Null));
            }
        }
        lines.push(line);
    }
    let settings = cat.and_then(|c| std::fs::read_to_string(c.dir.join("catalogue.json")).ok()).and_then(|t| Json::parse(&t).ok());
    let mut out = bom.clone();
    out.set("lines", Json::Arr(lines));
    out.set("org", cat.map(|c| Json::from(c.org.as_str())).unwrap_or(Json::Null));
    out.set("currency", settings.as_ref().and_then(|s| s.get("currency")).cloned().unwrap_or(Json::Null));
    out.set("rates", settings.as_ref().and_then(|s| s.get("rates")).cloned().unwrap_or(Json::Null));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_finds_its_part_by_a_sellers_code_and_its_facts_without_a_catalogue() {
        let bom = Json::parse(r#"{"boards":10,"lines":[{"qty":"1","number":"C80488","manufacturer_number":"STM32F072C8T6","supplier":"JLCPCB"},{"qty":"2","number":"","manufacturer_number":""},{"qty":"3","value":"stm32f072c8t6","number":""}]}"#).unwrap();
        let facts = vec![Json::parse(r#"{"mpn":"STM32F072C8T6","marking":"STM32 | F072C8T6"}"#).unwrap()];
        let out = enrich(&bom, None, &facts, &[]);
        let lines = out.get("lines").unwrap().as_arr();
        assert_eq!(text(lines[0].get("facts").unwrap(), "marking"), "STM32 | F072C8T6");
        assert_eq!(lines[1].get("facts"), Some(&Json::Null));
        assert_eq!(text(lines[2].get("facts").unwrap(), "mpn"), "STM32F072C8T6", "found by its value");
        assert_eq!(out.get("boards").and_then(|b| b.as_f64()), Some(10.0));
    }
}
