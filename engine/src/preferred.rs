// SPDX-License-Identifier: Apache-2.0
//! Preferred parts and their alternates. A part is preferred when the organisation says so and
//! the facts let it: package checked against its datasheet without a conflict, lifecycle active,
//! two sources at least or an approved alternate that may be fitted without a review (equal or
//! drop-in). What is missing is said. An alternate is a link from a part to another part of the
//! catalogue, of one of four kinds.

use crate::catalog::{numbers, text, Catalog};
use crate::json::Json;

/// The kinds of alternate, most interchangeable first: **equal** (the same part under another
/// number: another packing, a grade as good or better), **drop-in** (another part with the same
/// package, pins and ratings: nothing else changes), **pin-compatible** (fits the board, but does
/// not do quite the same: what differs is written with it), **functional** (does the job on
/// another footprint or pinout: the board must change).
pub const KINDS: [&str; 4] = ["equal", "drop-in", "pin-compatible", "functional"];

/// May an alternate of this kind be fitted on the board as it is? All but a functional one; one
/// written before kinds were kept counts as drop-in, as it did.
pub fn fits_board(kind: &str) -> bool {
    kind != "functional"
}

/// An approved alternate: a link from a part to another part of the catalogue, and how far that
/// one can stand in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alternate {
    /// The id of the alternate's own part; empty for one written before alternates were parts.
    pub part: String,
    pub mpn: String,
    /// One of `KINDS`; empty for an alternate written before kinds were kept.
    pub kind: String,
    /// What it does not do as the part does (a pin-compatible one must say).
    pub differs: String,
    /// What else must change with it: firmware, a value on the board, the test.
    pub needs: Vec<String>,
    pub note: String,
}

impl Alternate {
    pub fn to_json(&self) -> Json {
        let mut v = vec![("mpn", self.mpn.as_str().into()), ("kind", self.kind.as_str().into())];
        if !self.part.is_empty() {
            v.insert(0, ("part", self.part.as_str().into()));
        }
        if !self.differs.is_empty() {
            v.push(("differs", self.differs.as_str().into()));
        }
        if !self.needs.is_empty() {
            v.push(("needs", Json::Arr(self.needs.iter().map(|n| n.as_str().into()).collect())));
        }
        if !self.note.is_empty() {
            v.push(("note", self.note.as_str().into()));
        }
        Json::obj(v)
    }

    /// The conditions of fitting it, in words: what differs, what else must change. Empty when
    /// there are none.
    pub fn conditions(&self) -> String {
        let mut out = Vec::new();
        if !self.differs.is_empty() {
            out.push(format!("differs: {}", self.differs));
        }
        if !self.needs.is_empty() {
            out.push(format!("needs {}", self.needs.join(", ")));
        }
        if self.kind == "functional" {
            out.push("needs a new revision of the board".to_string());
        }
        out.join("; ")
    }
}

/// The part's alternates. An old plain number is read as one of unknown kind.
pub fn alternates(p: &Json) -> Vec<Alternate> {
    p.get("alternates")
        .map(|a| a.as_arr())
        .unwrap_or(&[])
        .iter()
        .filter_map(|a| match a.as_str() {
            Some(s) => Some(Alternate { mpn: s.to_string(), ..Default::default() }),
            None => {
                let mpn = text(a, "mpn");
                let needs = a.get("needs").map(|n| n.as_arr().iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                (!mpn.is_empty()).then(|| Alternate { part: text(a, "part"), mpn, kind: text(a, "kind"), differs: text(a, "differs"), needs, note: text(a, "note") })
            }
        })
        .collect()
}

/// Has the part an alternate that may be fitted without a review? One of unknown kind counts, as
/// it did before kinds were kept.
pub fn has_drop_in(p: &Json) -> bool {
    alternates(p).iter().any(|a| matches!(a.kind.as_str(), "" | "equal" | "drop-in"))
}

/// What the sellers have of a part, all together.
pub fn seller_stock(p: &Json) -> f64 {
    p.get("sources").map(|s| s.as_arr()).unwrap_or(&[]).iter().map(|s| s.get("stock").and_then(|v| v.as_f64()).unwrap_or(0.0)).sum()
}

/// The part's alternates, each with what the sellers have of it (None for one that is not a part
/// of the catalogue: nobody has been asked), the most interchangeable first.
pub fn standing(p: &Json, parts: &[Json]) -> Vec<(Alternate, Option<f64>)> {
    let rank = |k: &str| KINDS.iter().position(|x| *x == k).unwrap_or(1);
    let mut all: Vec<(Alternate, Option<f64>)> = alternates(p)
        .into_iter()
        .map(|a| {
            let stock = parts.iter().find(|x| !a.part.is_empty() && text(x, "id") == a.part).map(seller_stock);
            (a, stock)
        })
        .collect();
    all.sort_by_key(|(a, _)| rank(&a.kind));
    all
}

/// The parts this one is an alternate of: each with the link as that part has it.
pub fn stands_for(id: &str, parts: &[Json]) -> Vec<(String, String, Alternate)> {
    parts.iter().flat_map(|p| alternates(p).into_iter().filter(|a| a.part == id).map(|a| (text(p, "id"), text(p, "mpn"), a)).collect::<Vec<_>>()).collect()
}

/// Is the person's wish set?
pub fn wished(p: &Json) -> bool {
    p.get("preferred").and_then(|v| v.as_bool()).unwrap_or(false)
}

/// The public facts of the part, by any of its numbers.
pub fn fact_of<'a>(p: &Json, facts: &'a [Json]) -> Option<&'a Json> {
    let nums = numbers(p);
    facts.iter().find(|f| nums.iter().any(|n| n.eq_ignore_ascii_case(&text(f, "mpn"))) && !crate::makers::differ(&text(f, "maker"), &text(p, "maker")))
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
    let mut p = cat.one(word)?;
    if on {
        crate::partslib::gate(cat, &p)?;
    }
    p.set("preferred", on.into());
    cat.save(&p)?;
    Ok(p)
}

/// What is said of an alternate beside its kind.
#[derive(Default)]
pub struct Said<'a> {
    pub differs: Option<&'a str>,
    /// What else must change, as given: `firmware`, `firmware,test`.
    pub needs: Option<&'a str>,
    pub note: Option<&'a str>,
}

/// Approve an alternate of a part (or change its kind or what is said of it), or take it away
/// with `kind` None. The alternate is a part of the catalogue itself (`alt`: its id, its maker's
/// number or a seller's code), so that its stock and price are followed like any part's.
pub fn set_alternate(cat: &Catalog, word: &str, alt: &str, kind: Option<&str>, said: &Said) -> Result<Json, String> {
    if let Some(k) = kind {
        if !KINDS.contains(&k) {
            return Err(format!("--kind {k}: one of {}", KINDS.join(", ")));
        }
    }
    let mut p = cat.one(word)?;
    let other = cat.find(alt);
    if other.as_ref().is_some_and(|o| text(o, "id") == text(&p, "id")) {
        return Err(format!("{alt} is the part itself"));
    }
    let mut alts = alternates(&p);
    let is = |a: &Alternate| a.mpn.eq_ignore_ascii_case(alt) || other.as_ref().is_some_and(|o| a.part == text(o, "id") || a.mpn.eq_ignore_ascii_case(&text(o, "mpn")));
    let was = alts.iter().position(is);
    let Some(k) = kind else {
        let i = was.ok_or_else(|| format!("{alt} is no alternate of {}", text(&p, "id")))?;
        alts.remove(i);
        p.set("alternates", Json::Arr(alts.iter().map(|a| a.to_json()).collect()));
        cat.save(&p)?;
        return Ok(p);
    };
    let other = other.ok_or_else(|| format!("{alt} is not in the catalogue: sourcecraft add {alt} first (an alternate is a part, followed like any other)"))?;
    let mut a = was.map(|i| alts[i].clone()).unwrap_or_default();
    a.part = text(&other, "id");
    a.mpn = text(&other, "mpn");
    a.kind = k.into();
    if let Some(d) = said.differs {
        a.differs = d.trim().into();
    }
    if let Some(n) = said.needs {
        a.needs = n.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    }
    if let Some(n) = said.note {
        a.note = n.trim().into();
    }
    if k == "pin-compatible" && a.differs.is_empty() {
        return Err(format!("--differs: say what {} does not do as {} does (a pin-compatible part fits the board but is not the same; one that is the same in all that matters is a drop-in)", a.mpn, text(&p, "mpn")));
    }
    match was {
        Some(i) => alts[i] = a,
        None => alts.push(a),
    }
    p.set("alternates", Json::Arr(alts.iter().map(|a| a.to_json()).collect()));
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
        p.set("alternates", Json::parse(r#"[{"part":"P0009","mpn":"Y","kind":"pin-compatible","differs":"16-bit"}]"#).unwrap());
        assert!(gaps(&p, &facts()).iter().any(|g| g.starts_with("single source")), "it fits the board, but not without a review");
        p.set("alternates", Json::parse(r#"[{"part":"P0009","mpn":"Y","kind":"equal"}]"#).unwrap());
        assert!(gaps(&p, &facts()).is_empty());
    }

    #[test]
    fn an_alternate_is_read_with_its_conditions_and_its_stock() {
        let mut p = part("");
        p.set("alternates", Json::parse(r#"[{"part":"P0003","mpn":"F","kind":"functional"},{"part":"P0002","mpn":"Y","kind":"pin-compatible","differs":"16-bit (was 20)","needs":["firmware"]},"OLD"]"#).unwrap());
        let parts = vec![p.clone(), Json::parse(r#"{"id":"P0002","mpn":"Y","sources":[{"seller":"jlcpcb","stock":9000},{"seller":"digikey","stock":798}]}"#).unwrap()];
        let s = standing(&p, &parts);
        // The most interchangeable first; an old plain number counts as drop-in.
        assert_eq!(s.iter().map(|(a, n)| (a.mpn.as_str(), *n)).collect::<Vec<_>>(), vec![("OLD", None), ("Y", Some(9798.0)), ("F", None)]);
        assert_eq!(s[1].0.conditions(), "differs: 16-bit (was 20); needs firmware");
        assert_eq!(s[2].0.conditions(), "needs a new revision of the board");
        assert!(fits_board("pin-compatible") && fits_board("") && !fits_board("functional"));
        assert_eq!(stands_for("P0002", &parts).iter().map(|(id, _, a)| (id.as_str(), a.kind.as_str())).collect::<Vec<_>>(), vec![("P0001", "pin-compatible")]);
        // Written back as read, the old plain number as a record.
        let again = Json::Arr(alternates(&p).iter().map(|a| a.to_json()).collect());
        assert_eq!(alternates(&Json::obj(vec![("alternates", again)])), alternates(&p));
    }
}
