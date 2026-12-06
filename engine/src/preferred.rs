// SPDX-License-Identifier: Apache-2.0
//! Preferred parts and their alternates. A part is preferred when the organisation says so and
//! the facts let it: package checked against its datasheet without a conflict, lifecycle active,
//! two sources at least or an approved drop-in alternate. What is missing is said.

use crate::catalog::{numbers, text, Catalog};
use crate::json::Json;

/// The kinds of alternate, most interchangeable first.
pub const KINDS: [&str; 3] = ["drop-in", "pin-compatible", "functional"];

/// An approved alternate: a maker's number and how far it can stand in.
#[derive(Clone, Debug, PartialEq)]
pub struct Alternate {
    pub mpn: String,
    /// One of `KINDS`; empty for an alternate written before kinds were kept.
    pub kind: String,
    pub note: String,
}

/// The part's alternates. An old plain number is read as one of unknown kind.
pub fn alternates(p: &Json) -> Vec<Alternate> {
    p.get("alternates")
        .map(|a| a.as_arr())
        .unwrap_or(&[])
        .iter()
        .filter_map(|a| match a.as_str() {
            Some(s) => Some(Alternate { mpn: s.to_string(), kind: String::new(), note: String::new() }),
            None => {
                let mpn = text(a, "mpn");
                (!mpn.is_empty()).then(|| Alternate { mpn, kind: text(a, "kind"), note: text(a, "note") })
            }
        })
        .collect()
}

/// Has the part an alternate that may be fitted without a review? One of unknown kind counts, as
/// it did before kinds were kept.
pub fn has_drop_in(p: &Json) -> bool {
    alternates(p).iter().any(|a| a.kind.is_empty() || a.kind == "drop-in")
}

/// Is the person's wish set?
pub fn wished(p: &Json) -> bool {
    p.get("preferred").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// The public facts of the part, by any of its numbers.
pub fn fact_of<'a>(p: &Json, facts: &'a [Json]) -> Option<&'a Json> {
    let nums = numbers(p);
    facts.iter().find(|f| nums.iter().any(|n| n.eq_ignore_ascii_case(&text(f, "mpn"))))
}

/// How bad a lifecycle word is: `bad` for gone, `warn` for going, none for active or unknown.
pub fn life_level(life: &str) -> Option<&'static str> {
    let l = life.to_lowercase();
    if l.contains("obsolete") || l.contains("discontinued") {
        Some("bad")
    } else if l.contains("last time") || l.contains("last-time") || l.contains("nrnd") || l.contains("not recommended") || l.contains("not for new") {
        Some("warn")
    } else {
        None
    }
}

/// The part's lifecycle: the catalogue's word (from the sellers), else the public facts'.
pub fn lifecycle(p: &Json, fact: Option<&Json>) -> String {
    let own = text(p, "lifecycle");
    if own.is_empty() {
        fact.map(|f| text(f, "lifecycle")).unwrap_or_default()
    } else {
        own
    }
}

/// The words and numbers of a package name, in any order: `48-LQFP` and `LQFP-48` are the same.
fn tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for c in s.to_uppercase().chars() {
        let same = cur.chars().last().is_some_and(|l| l.is_ascii_digit() == c.is_ascii_digit());
        if (!c.is_ascii_alphanumeric() || !same) && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        if c.is_ascii_alphanumeric() {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Do two names of a package disagree? Only names with a number in them are compared (a seller's
/// `SMD` says too little), and one may say more than the other (`LQFP-48 7x7`).
pub fn packages_differ(a: &str, b: &str) -> bool {
    let (x, y) = (tokens(a), tokens(b));
    let numbered = |t: &[String]| t.iter().any(|w| w.chars().any(|c| c.is_ascii_digit()));
    if !numbered(&x) || !numbered(&y) {
        return false;
    }
    let within = |s: &[String], t: &[String]| s.iter().all(|w| t.contains(w));
    !within(&x, &y) && !within(&y, &x)
}

/// What keeps the part from being preferred, as the facts have it; empty when nothing does. Asked
/// of any part, wished or not.
pub fn gaps(p: &Json, facts: &[Json]) -> Vec<String> {
    let mut out = Vec::new();
    let generic = p.get("generic").and_then(|v| v.as_bool()).unwrap_or(false);
    let fact = fact_of(p, facts);
    if !generic {
        match fact.and_then(|f| f.get("package")) {
            None => out.push("not checked against its datasheet".to_string()),
            Some(pk) => {
                let (own, read) = (text(p, "package"), text(pk, "name"));
                if packages_differ(&own, &read) {
                    out.push(format!("package: the catalogue says {own}, its datasheet {read}"));
                }
            }
        }
    }
    let life = lifecycle(p, fact);
    if generic {
        // Any of its makers' numbers will do: no lifecycle of its own.
    } else if life.is_empty() {
        out.push("lifecycle not known".into());
    } else if life_level(&life).is_some() || !life.to_lowercase().contains("active") {
        out.push(format!("lifecycle {life}"));
    }
    let sources = p.get("sources").map(|s| s.as_arr()).unwrap_or(&[]);
    let stocked = sources.iter().filter(|s| s.get("stock").and_then(|v| v.as_f64()).unwrap_or(0.0) > 0.0).count();
    if stocked == 0 {
        out.push(if sources.is_empty() { "no seller known".into() } else { "no seller has any".into() });
    } else if stocked == 1 && !has_drop_in(p) {
        out.push("single source, no drop-in alternate".into());
    }
    out
}

/// Preferred, as the list marks it: `*` wished and nothing missing, `?` wished with something
/// missing, blank not wished.
pub fn mark(p: &Json, facts: &[Json]) -> char {
    if !wished(p) {
        ' '
    } else if gaps(p, facts).is_empty() {
        '*'
    } else {
        '?'
    }
}

/// Set or clear the wish. Returns the part as saved.
pub fn set_wish(cat: &Catalog, word: &str, on: bool) -> Result<Json, String> {
    let mut p = cat.find(word).ok_or_else(|| format!("no part {word} in {}", cat.org))?;
    p.set("preferred", on.into());
    cat.save(&p)?;
    Ok(p)
}

/// Approve an alternate of a part (or change its kind), or take it away with `kind` None.
pub fn set_alternate(cat: &Catalog, word: &str, mpn: &str, kind: Option<&str>, note: Option<&str>) -> Result<Json, String> {
    if let Some(k) = kind {
        if !KINDS.contains(&k) {
            return Err(format!("--kind {k}: one of {}", KINDS.join(", ")));
        }
    }
    let mut p = cat.find(word).ok_or_else(|| format!("no part {word} in {}", cat.org))?;
    if mpn.eq_ignore_ascii_case(&text(&p, "mpn")) {
        return Err(format!("{mpn} is the part itself"));
    }
    let mut alts = alternates(&p);
    let was = alts.iter().position(|a| a.mpn.eq_ignore_ascii_case(mpn));
    match (kind, was) {
        (None, None) => return Err(format!("{mpn} is no alternate of {}", text(&p, "id"))),
        (None, Some(i)) => {
            alts.remove(i);
        }
        (Some(k), Some(i)) => {
            alts[i].kind = k.into();
            if let Some(n) = note {
                alts[i].note = n.into();
            }
        }
        (Some(k), None) => alts.push(Alternate { mpn: mpn.into(), kind: k.into(), note: note.unwrap_or("").into() }),
    }
    let arr = alts
        .iter()
        .map(|a| {
            let mut v = vec![("mpn", a.mpn.as_str().into()), ("kind", a.kind.as_str().into())];
            if !a.note.is_empty() {
                v.push(("note", a.note.as_str().into()));
            }
            Json::obj(v)
        })
        .collect();
    p.set("alternates", Json::Arr(arr));
    cat.save(&p)?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(sources: &str) -> Json {
        let sources = if sources.is_empty() { r#"[{"seller":"digikey","stock":100},{"seller":"jlcpcb","stock":5}]"# } else { sources };
        Json::parse(&format!(r#"{{"id":"P0001","mpn":"USBLC6-4SC6","package":"SOT-23-6","lifecycle":"Active","preferred":true,"alternates":[],"sources":{sources}}}"#)).unwrap()
    }
    fn facts() -> Vec<Json> {
        vec![Json::parse(r#"{"mpn":"USBLC6-4SC6","package":{"name":"SOT-23-6","pins":6}}"#).unwrap()]
    }

    #[test]
    fn a_checked_active_part_with_two_sources_is_preferred() {
        assert!(gaps(&part(""), &facts()).is_empty());
        assert_eq!(mark(&part(""), &facts()), '*');
    }

    #[test]
    fn what_is_missing_is_said() {
        let p = Json::parse(r#"{"id":"P0002","mpn":"X1","package":"QFN-16","lifecycle":"Not For New Designs","preferred":true,"sources":[{"seller":"digikey","stock":3}]}"#).unwrap();
        let g = gaps(&p, &facts());
        assert_eq!(g, vec!["not checked against its datasheet", "lifecycle Not For New Designs", "single source, no drop-in alternate"], "{g:?}");
        assert_eq!(mark(&p, &facts()), '?');
    }

    #[test]
    fn a_package_the_datasheet_does_not_give_is_a_conflict() {
        let mut p = part("");
        p.set("package", "SOT-363".into());
        assert_eq!(gaps(&p, &facts()), vec!["package: the catalogue says SOT-363, its datasheet SOT-23-6"]);
    }

    #[test]
    fn package_names_compare_by_their_words() {
        assert!(!packages_differ("48-LQFP", "LQFP-48"));
        assert!(!packages_differ("LQFP-48 (7x7)", "LQFP-48"));
        assert!(!packages_differ("SMD", "PTS647 SMT"));
        assert!(packages_differ("SOT-363", "SOT-23-6"));
    }

    #[test]
    fn a_drop_in_alternate_stands_for_a_second_source() {
        let mut p = part(r#"[{"seller":"digikey","stock":100}]"#);
        assert!(gaps(&p, &facts()).iter().any(|g| g.starts_with("single source")));
        p.set("alternates", Json::parse(r#"[{"mpn":"Y","kind":"functional"}]"#).unwrap());
        assert!(gaps(&p, &facts()).iter().any(|g| g.starts_with("single source")));
        p.set("alternates", Json::parse(r#"[{"mpn":"Y","kind":"drop-in"}]"#).unwrap());
        assert!(gaps(&p, &facts()).is_empty());
        p.set("alternates", Json::parse(r#"["Z"]"#).unwrap());
        assert!(gaps(&p, &facts()).is_empty(), "an old plain number counts as before");
    }
}
