// SPDX-License-Identifier: Apache-2.0
//! Everything known about one part in one answer: what the organisation's catalogue holds (the
//! sellers and their codes, the datasheet's address, the shelf, the organisation's own symbol and
//! footprint) and what the public facts hold (package, footprints and symbols of KiCad's
//! libraries, what a designer must know), and what is still missing. A part looked up once is
//! looked up for every board after it.

use crate::catalog::{self, num, text, Catalog};
use crate::facts;
use crate::json::Json;
use std::path::Path;

/// The fields of a part's own CAD choice in the catalogue (`cad`), by their names.
pub const CAD: &[&str] = &["symbol", "footprint", "model"];

fn first(j: Option<&Json>, list: &str) -> String {
    j.and_then(|j| j.get(list)).and_then(|l| l.as_arr().first()).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

/// A word of a command line as a shell takes it: as it is when plain, in single quotes when it
/// has a character a shell reads (the ? and & of an address, a space, a bracket).
fn word_of(s: &str) -> String {
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// What is known of the part `word` stands for: an id, a maker's number or a seller's code of the
/// catalogue, or a maker's number the facts know. `cat` is the catalogue looked in, when there is
/// one to look in.
pub fn lookup(cat: Option<&Catalog>, facts_dir: &Path, digests: &Path, word: &str, maker: Option<&str>) -> Json {
    // A number two makers have is two parts: the one named, else the first, and the others told.
    let all = cat.map(|c| c.all_of(word)).unwrap_or_default();
    let part = all.iter().find(|p| !crate::makers::differ(&text(p, "maker"), maker.unwrap_or(""))).cloned();
    let mpn = part.as_ref().map(|p| text(p, "mpn")).filter(|m| !m.is_empty()).unwrap_or_else(|| word.trim().to_string());
    let maker = maker.map(String::from).or_else(|| part.as_ref().map(|p| text(p, "maker"))).filter(|m| !m.is_empty());
    let fact = facts::find(facts_dir, &mpn, maker.as_deref());
    // What is told of the part is of one maker's: the facts', when nothing else says whose it is.
    let maker = maker.or_else(|| fact.as_ref().map(|f| text(f, "maker")));
    let mut others: Vec<(String, String)> = cat.map(|c| c.all_of(&mpn)).unwrap_or_default().iter().filter(|p| part.as_ref().is_none_or(|q| text(q, "id") != text(p, "id"))).map(|p| (text(p, "maker"), text(p, "id"))).collect();
    for m in facts::makers(facts_dir, &mpn).into_iter().chain(crate::digest::makers(digests, &mpn)) {
        if crate::makers::differ(&m, maker.as_deref().unwrap_or("")) && !others.iter().any(|(o, _)| crate::makers::same(o, &m)) {
            others.push((m, String::new()));
        }
    }
    // The number as its maker writes it, whatever was typed.
    let mpn = fact.as_ref().map(|f| text(f, "mpn")).filter(|m| !m.is_empty()).unwrap_or(mpn);
    // Where parts come into use only through the parts library, no other drawing is offered.
    let only = cat.is_some_and(crate::partslib::only);
    let cad = |k: &str| part.as_ref().and_then(|p| p.get("cad")).map(|c| text(c, k)).unwrap_or_default();
    // The organisation's own choice first, then KiCad's libraries as the facts name them.
    let pick = |own: String, public: String| if own.is_empty() { public } else { own };
    let symbol = if only { String::new() } else { pick(cad("symbol"), first(fact.as_ref(), "symbols")) };
    let footprint = if only { String::new() } else { pick(cad("footprint"), first(fact.as_ref(), "footprints")) };
    // The datasheet: where the facts were read, else what a seller gave.
    let read = fact.as_ref().and_then(|f| f.get("read")).and_then(|r| r.as_arr().last()).map(|r| text(r, "doc")).unwrap_or_default();
    // The public parts library, as this machine has its index: nobody is asked here.
    let library = crate::partslib::kept().and_then(|i| crate::partslib::find(&i, &mpn, maker.as_deref()).or_else(|| part.as_ref().and_then(|p| crate::partslib::held(&i, p))).map(crate::partslib::brief));
    let datasheet = pick(pick(read, part.as_ref().map(|p| text(p, "datasheet")).unwrap_or_default()), library.as_ref().and_then(|l| l.get("source")).map(|s| text(s, "url")).unwrap_or_default());
    let sources: Vec<&Json> = part.as_ref().and_then(|p| p.get("sources")).map(|s| s.as_arr().iter().collect()).unwrap_or_default();
    let lcsc = sources.iter().find(|s| matches!(text(s, "seller").as_str(), "jlcpcb" | "lcsc")).map(|s| text(s, "code")).unwrap_or_default();

    // A generic part (a resistor, a capacitor: any approved maker's will do) has no datasheet of
    // its own to read: what it needs is the organisation's symbol and footprint.
    let generic = part.as_ref().and_then(|p| p.get("generic")).and_then(|v| v.as_bool()).unwrap_or(false);
    let id = part.as_ref().map(|p| text(p, "id")).unwrap_or_default();
    let mut missing: Vec<String> = Vec::new();
    match (cat, &part) {
        (Some(c), None) => missing.push(format!("not in the catalogue of {}: sourcecraft add {mpn}", c.org)),
        (Some(_), Some(p)) if sources.is_empty() => missing.push(format!("no seller's offer: sourcecraft refresh {}", text(p, "id"))),
        _ => {}
    }
    if datasheet.is_empty() && !generic {
        missing.push("no datasheet address: find the maker's own document".into());
    }
    match &fact {
        None if generic => {}
        None => missing.push("no public facts: read the datasheet, write them in a file and sourcecraft facts put FILE.json".into()),
        Some(f) => {
            if f.get("design").map(|d| d.as_arr().is_empty()).unwrap_or(true) {
                missing.push("the facts say nothing for a designer (design): supply, pins that need something, the parts it needs around it".into());
            }
        }
    }
    // The datasheet read once and written down, for whoever needs more than the facts say.
    let digest = crate::digest::find(digests, &mpn, maker.as_deref());
    if digest.is_none() && !generic {
        missing.push("no digest of the datasheet: read it once, write it down in a file and sourcecraft digest put FILE.md".into());
    }
    if only && library.is_none() {
        missing.push(crate::partslib::NOT_YET.into());
    }
    if !only && symbol.is_empty() && library.is_none() {
        missing.push(if generic { format!("no symbol: sourcecraft cad {id} --symbol LIBRARY:NAME (a resistor is Device:R, a capacitor Device:C)") } else { "no symbol: a symbol of KiCad's libraries into the facts (symbols), or the organisation's own with sourcecraft cad".into() });
    }
    if !only && footprint.is_empty() && library.is_none() {
        missing.push(if generic { format!("no footprint: sourcecraft cad {id} --footprint LIBRARY:NAME (the one of its size, as Resistor_SMD:R_0402_1005Metric)") } else { "no footprint: a footprint of KiCad's libraries into the facts (footprints), or the organisation's own with sourcecraft cad".into() });
    }

    let mut j = Json::obj(vec![("number", mpn.as_str().into()), ("symbol", symbol.as_str().into()), ("footprint", footprint.as_str().into()), ("datasheet", datasheet.as_str().into()), ("lcsc", lcsc.as_str().into())]);
    if let (Some(c), Some(p)) = (cat, &part) {
        let mut k = Json::obj(vec![("org", c.org.as_str().into()), ("shelf", c.on_shelf(&id).into()), ("preferred", crate::preferred::wished(p).into())]);
        if generic {
            k.set("generic", true.into());
        }
        for f in ["id", "mpn", "maker", "description", "lifecycle", "note"] {
            k.set(f, text(p, f).into());
        }
        k.set("cad", p.get("cad").cloned().unwrap_or_else(|| Json::obj(vec![])));
        k.set("alternates", p.get("alternates").cloned().unwrap_or(Json::Arr(Vec::new())));
        k.set(
            "sellers",
            Json::Arr(
                sources
                    .iter()
                    .map(|s| {
                        let one = s.get("breaks").and_then(|b| b.as_arr().first()).and_then(|b| b.as_arr().get(1)).and_then(|v| v.as_f64()).unwrap_or(0.0);
                        Json::obj(vec![("seller", text(s, "seller").into()), ("code", text(s, "code").into()), ("stock", num(s, "stock").into()), ("price", one.into()), ("currency", text(s, "currency").into())])
                    })
                    .collect(),
            ),
        );
        if let Some((seller, code, price, cur)) = catalog::best(p, 1.0) {
            k.set("best", Json::obj(vec![("seller", seller.into()), ("code", code.into()), ("price", price.into()), ("currency", cur.into())]));
        }
        j.set("catalogue", k);
    }
    if !others.is_empty() {
        j.set("others", Json::Arr(others.iter().map(|(m, id)| Json::obj(vec![("maker", m.as_str().into()), ("id", id.as_str().into())])).collect()));
    }
    let unread = fact.is_none() && digest.is_none();
    if let Some(f) = fact {
        j.set("facts", f);
    }
    if let Some(d) = &digest {
        let t = crate::store::read(d).unwrap_or_default();
        j.set("digest", Json::obj(vec![("file", crate::store::where_is(d).into()), ("lines", t.lines().count().into()), ("read", crate::digest::head(&t, "Read").into()), ("datasheet", crate::digest::head(&t, "Datasheet").into())]));
    }
    // The part as a schematic takes it, when a symbol is known: nothing more to look for.
    if !symbol.is_empty() {
        let mut line = format!("pcbcraft schematic add FILE {}", word_of(&symbol));
        if !footprint.is_empty() {
            line += &format!(" --footprint {}", word_of(&footprint));
        }
        line += &format!(" --field {}", word_of(&format!("MPN={mpn}")));
        if !lcsc.is_empty() {
            line += &format!(" --field {}", word_of(&format!("LCSC={lcsc}")));
        }
        if !datasheet.is_empty() {
            line += &format!(" --field {}", word_of(&format!("Datasheet={datasheet}")));
        }
        j.set("use", line.into());
    } else if let Some(l) = &library {
        j.set("use", format!("sourcecraft parts add PROJECT {}", word_of(&text(l, "id"))).into());
    }
    if let Some(l) = library {
        j.set("library", l);
    }
    // A part of the catalogue nobody has read a datasheet for, of a kind that may need none.
    let kind = part.as_ref().map(|p| format!("{} {}", text(p, "category"), text(p, "description")).to_lowercase()).unwrap_or_default();
    if !generic && unread && ["resistor", "capacitor", "inductor", "ferrite"].iter().any(|w| kind.contains(w)) {
        j.set("hint", format!("a plain resistor, capacitor or the like, where any maker's of the same value will do, needs no facts or digest: sourcecraft generic {id}").into());
    }
    j.set("missing", Json::Arr(missing.into_iter().map(Json::Str).collect()));
    j
}

/// Mark a part generic (any approved maker's of the same kind and value will do: it has no
/// datasheet of its own to read), or take the mark away. The part as it is after.
pub fn set_generic(cat: &Catalog, word: &str, on: bool) -> Result<Json, String> {
    let mut p = cat.one(word)?;
    p.set("generic", on.into());
    cat.save(&p)?;
    Ok(p)
}

/// Set the organisation's own symbol, footprint or 3D model of a part (`cad`); an empty value
/// takes one away. The part as it is after.
pub fn set_cad(cat: &Catalog, word: &str, values: &[(&str, &str)]) -> Result<Json, String> {
    let mut p = cat.one(word)?;
    // A generic part's footprint tells its size, by which the library's own is found.
    let generic = p.get("generic").and_then(|v| v.as_bool()).unwrap_or(false);
    if crate::partslib::only(cat) && !generic && values.iter().any(|v| !v.1.trim().is_empty()) {
        return Err(format!("{}: this catalogue's drawings come from the parts library (settings: drawings library): sourcecraft parts add PROJECT {}", text(&p, "id"), text(&p, "mpn")));
    }
    let mut cad = p.get("cad").cloned().filter(|c| matches!(c, Json::Obj(_))).unwrap_or_else(|| Json::obj(vec![]));
    for (k, v) in values {
        if !CAD.contains(k) {
            return Err(format!("cad: symbol, footprint or model, not {k}"));
        }
        let v = v.trim();
        if matches!(*k, "symbol" | "footprint") && !v.is_empty() && !v.split_once(':').is_some_and(|(l, n)| !l.is_empty() && !n.is_empty()) {
            return Err(format!("--{k} {v}: a library and a name, LIBRARY:NAME"));
        }
        if let Json::Obj(kv) = &mut cad {
            kv.retain(|(name, _)| name.as_str() != *k);
        }
        if !v.is_empty() {
            cad.set(k, v.into());
        }
    }
    p.set("cad", cad);
    cat.save(&p)?;
    cat.commit(&format!("Symbol and footprint of {}", text(&p, "id")))?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("sourcecraft-lookup-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("facts/Acme")).unwrap();
        d
    }

    #[test]
    fn a_part_known_in_full_needs_no_more_looking_and_one_half_known_says_what() {
        let d = home("full");
        std::fs::write(
            d.join("facts/Acme/REG33.json"),
            r#"{"mpn":"REG33","maker":"Acme","description":"3.3 V regulator","package":{"name":"SOT-23-5","pins":5},"footprints":["Package_TO_SOT_SMD:SOT-23-5"],"symbols":["Regulator_Linear:AP2112K-3.3"],"design":["1 µF on the output, close"],"read":[{"facts":["package","design"],"doc":"https://acme.example/reg33.pdf","on":"2026-12-07"}]}"#,
        )
        .unwrap();
        let digests = d.join("digests");
        let f = crate::digest::path(&digests, "Acme", "REG33");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "# REG33 (Acme)\nDatasheet: https://acme.example/reg33.pdf\nRead: 2026-12-07\n").unwrap();
        let j = lookup(None, &d.join("facts"), &digests, "reg33", None);
        assert_eq!(j.get("digest").map(|g| text(g, "read")), Some("2026-12-07".into()));
        assert_eq!(j.get("missing").unwrap().as_arr().len(), 0, "{}", j.pretty());
        assert_eq!(text(&j, "use"), "pcbcraft schematic add FILE Regulator_Linear:AP2112K-3.3 --footprint Package_TO_SOT_SMD:SOT-23-5 --field MPN=REG33 --field Datasheet=https://acme.example/reg33.pdf");
        // A resistor of the catalogue marked generic: its own symbol and footprint are all it needs.
        std::fs::create_dir_all(d.join("acme/parts")).unwrap();
        std::fs::write(d.join("acme/parts/P0001.json"), r#"{"id":"P0001","mpn":"RES10K","maker":"Acme","description":"10 kOhm chip resistor 0402","sources":[{"seller":"jlcpcb","code":"C1","stock":5,"breaks":[[1,0.01]],"currency":"USD"}],"cad":{}}"#).unwrap();
        let cat = Catalog { org: "acme".into(), dir: d.join("acme") };
        let j = lookup(Some(&cat), &d.join("facts"), &digests, "RES10K", None);
        assert!(text(&j, "hint").contains("sourcecraft generic P0001") && j.get("missing").unwrap().as_arr().len() == 5, "{}", j.pretty());
        set_generic(&cat, "P0001", true).unwrap();
        let j = lookup(Some(&cat), &d.join("facts"), &digests, "RES10K", None);
        let missing: Vec<String> = j.get("missing").unwrap().as_arr().iter().map(|m| m.as_str().unwrap().to_string()).collect();
        assert!(missing.len() == 2 && missing[0].contains("cad P0001 --symbol") && j.get("hint").is_none(), "{missing:?}");
        let mut p = cat.find("P0001").unwrap();
        p.set("cad", Json::obj(vec![("symbol", "Device:R".into()), ("footprint", "Resistor_SMD:R_0402_1005Metric".into())]));
        cat.save(&p).unwrap();
        let j = lookup(Some(&cat), &d.join("facts"), &digests, "RES10K", None);
        assert!(j.get("missing").unwrap().as_arr().is_empty() && text(&j, "use").starts_with("pcbcraft schematic add FILE Device:R --footprint Resistor_SMD:R_0402_1005Metric --field MPN=RES10K --field LCSC=C1"), "{}", j.pretty());
        assert_eq!(word_of("Datasheet=https://acme.example/doc?id=1&rev=B"), "'Datasheet=https://acme.example/doc?id=1&rev=B'");
        // A part nobody looked up: everything is missing, and nothing is made up.
        let j = lookup(None, &d.join("facts"), &digests, "NOPE1", None);
        let missing: Vec<String> = j.get("missing").unwrap().as_arr().iter().map(|m| m.as_str().unwrap().to_string()).collect();
        assert!(j.get("use").is_none() && missing.len() == 5 && missing[1].contains("facts put") && missing[2].contains("digest put"), "{missing:?}");
    }
}
