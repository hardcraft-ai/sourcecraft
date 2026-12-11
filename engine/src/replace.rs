// SPDX-License-Identifier: Apache-2.0
//! Candidates to take a part's place, found before the part is gone: what DigiKey names as its
//! substitutes, and what its parameter search finds doing the same job, in the same package or
//! another, from the same maker or another. Each is judged against the part by DigiKey's
//! parameters: the same package and nothing that differs is a drop-in, the same package with
//! something different is pin-compatible at best, another package is functional (the board must
//! change). The judgement is a proposal: the pinout and the datasheet are read before a candidate
//! is approved as an alternate (`sourcecraft alternate`).

use crate::catalog::{num, text, Catalog};
use crate::json::Json;

/// Parameters that tell how a part is packed, sold or tested, not the job it does: never searched by.
const NOT_FUNCTION: [&str; 19] = [
    "Packaging",
    "Part Status",
    "Features",
    "Mounting Type",
    "Package / Case",
    "Supplier Device Package",
    "Operating Temperature",
    "Grade",
    "Qualification",
    "Test Condition",
    "Ratings",
    "Applications",
    "Base Product Number",
    "Height - Seated (Max)",
    "Thickness (Max)",
    "Size / Dimension",
    "Lead Spacing",
    "Lead Style",
    "Failure Rate",
];

/// The parameters that name the package.
const PACKAGE: [&str; 2] = ["Package / Case", "Supplier Device Package"];

/// What is compared but not told as a difference: how it is packed and sold.
const NOT_TOLD: [&str; 3] = ["Packaging", "Part Status", "Base Product Number"];

/// The kinds a candidate is proposed as, most interchangeable first (those of `preferred::KINDS`).
fn rank(kind: &str) -> usize {
    crate::preferred::KINDS.iter().position(|k| *k == kind).unwrap_or(9)
}

/// A parameter of a product: (id, name, value id, value).
pub type Param = (f64, String, String, String);

/// A parameter searched by: (id, value id).
pub type Filter = (f64, String);

/// A product's parameters.
pub fn params(p: &Json) -> Vec<Param> {
    p.get("Parameters").map(|l| l.as_arr().iter().map(|x| (num(x, "ParameterId"), text(x, "ParameterText"), text(x, "ValueId"), text(x, "ValueText"))).collect()).unwrap_or_default()
}

/// The narrowest category a product is filed under.
pub fn leaf_category(c: &Json) -> Option<String> {
    let mut at = c;
    loop {
        match at.get("ChildCategories").and_then(|k| k.as_arr().first()) {
            Some(child) => at = child,
            None => return at.get("CategoryId").and_then(|x| x.as_f64()).map(|x| format!("{x:.0}")),
        }
    }
}

/// What to search by: the parameters that say the part's job (one value each, no ranges, none
/// empty), and those of its package.
pub fn filters(ps: &[Param]) -> (Vec<Filter>, Vec<Filter>) {
    let job = ps
        .iter()
        .filter(|(_, n, v, t)| !NOT_FUNCTION.contains(&n.as_str()) && !n.starts_with("Accuracy") && !v.is_empty() && t != "-" && !t.contains('~') && t.len() <= 40)
        .map(|(i, _, v, _)| (*i, v.clone()))
        .collect();
    let package = ps.iter().filter(|(_, n, v, t)| PACKAGE.contains(&n.as_str()) && !v.is_empty() && t != "-").map(|(i, _, v, _)| (*i, v.clone())).collect();
    (job, package)
}

/// The question to DigiKey: active products in stock of the category with these parameter values,
/// the most in stock first.
pub fn question(category: &str, by: &[(f64, String)], limit: usize) -> Json {
    let pf: Vec<Json> = by.iter().map(|(i, v)| Json::obj(vec![("ParameterId", (*i).into()), ("FilterValues", Json::Arr(vec![Json::obj(vec![("Id", v.as_str().into())])]))])).collect();
    let mut fo = vec![
        ("CategoryFilter", Json::Arr(vec![Json::obj(vec![("Id", category.into())])])),
        ("StatusFilter", Json::Arr(vec![Json::obj(vec![("Id", 0.0.into())])])),
        ("SearchOptions", Json::Arr(vec!["InStock".into()])),
    ];
    if !pf.is_empty() {
        fo.push(("ParameterFilterRequest", Json::obj(vec![("CategoryFilter", Json::obj(vec![("Id", category.into())])), ("ParameterFilters", Json::Arr(pf))])));
    }
    Json::obj(vec![
        ("Keywords", "".into()),
        ("Limit", (limit as f64).into()),
        ("Offset", 0.0.into()),
        ("FilterOptionsRequest", Json::obj(fo)),
        ("SortOptions", Json::obj(vec![("Field", "QuantityAvailable".into()), ("SortOrder", "Descending".into())])),
    ])
}

fn param(ps: &[Param], name: &str) -> String {
    ps.iter().find(|x| x.1 == name).map(|x| x.3.clone()).filter(|v| v != "-").unwrap_or_default()
}

/// Whether two products share a package: DigiKey's own name of the case (`SC-74A, SOT-753` for every
/// maker's SOT-23-5), or the maker's name when DigiKey gives none.
fn same_package(a: &[Param], b: &[Param]) -> bool {
    let same = |n: &str| {
        let (x, y) = (param(a, n), param(b, n));
        (!x.is_empty() && !y.is_empty()).then(|| x.eq_ignore_ascii_case(&y))
    };
    same("Package / Case").or_else(|| same("Supplier Device Package")).unwrap_or(false)
}

/// A product found, judged against the part: its kind as proposed, what differs, what to check.
pub fn judge(part: &Json, cand: &Json, via: &str, currency: &str) -> Json {
    let (mine, theirs) = (params(part), params(cand));
    let ck = Some(param(&theirs, "Supplier Device Package")).filter(|s| !s.is_empty()).unwrap_or_else(|| param(&theirs, "Package / Case"));
    let same_package = same_package(&mine, &theirs);
    let cut = |s: &str| if s.chars().count() > 60 { format!("{}…", s.chars().take(59).collect::<String>()) } else { s.to_string() };
    let differs: Vec<String> = mine
        .iter()
        .filter(|(_, n, _, t)| !NOT_TOLD.contains(&n.as_str()) && !PACKAGE.contains(&n.as_str()) && t != "-")
        .filter_map(|(_, n, _, t)| {
            // What DigiKey does not say of the candidate is not known to differ.
            let other = theirs.iter().find(|x| &x.1 == n).map(|x| x.3.clone()).filter(|v| v != "-")?;
            (!other.eq_ignore_ascii_case(t)).then(|| format!("{n}: {} → {}", cut(t), cut(&other)))
        })
        .collect();
    let base = |p: &Json| p.path(&["BaseProductNumber", "Name"]).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let maker = |p: &Json| p.path(&["Manufacturer", "Name"]).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let same_base = !base(part).is_empty() && base(part) == base(cand) && maker(part) == maker(cand);
    let kind = match (same_package, differs.is_empty()) {
        (true, true) if same_base => "equal",
        (true, true) => "drop-in",
        (true, false) => "pin-compatible",
        _ => "functional",
    };
    let mut check: Vec<&str> = Vec::new();
    if same_package && !same_base {
        check.push("its pinout against the part's");
    }
    if kind == "functional" {
        check.push("a footprint and symbol of its own: the board must change");
    }
    let vars = cand.get("ProductVariations").map(|v| v.as_arr().to_vec()).unwrap_or_default();
    let dk = vars.iter().max_by(|a, b| num(a, "QuantityAvailableforPackageType").total_cmp(&num(b, "QuantityAvailableforPackageType"))).map(|v| text(v, "DigiKeyProductNumber")).unwrap_or_default();
    let mut v = vec![
        ("mpn", text(cand, "ManufacturerProductNumber").into()),
        ("maker", maker(cand).into()),
        ("other_maker", (maker(cand) != maker(part)).into()),
        ("kind", kind.into()),
        ("package", ck.into()),
        ("stock", num(cand, "QuantityAvailable").into()),
        ("price", num(cand, "UnitPrice").into()),
        ("currency", currency.into()),
        ("status", cand.path(&["ProductStatus", "Status"]).and_then(|x| x.as_str()).unwrap_or("").into()),
        ("via", via.into()),
        ("description", text(cand.get("Description").unwrap_or(&Json::Null), "ProductDescription").into()),
        ("url", text(cand, "ProductUrl").into()),
        ("differs", Json::Arr(differs.into_iter().map(Json::from).collect())),
    ];
    if !dk.is_empty() {
        v.push(("digikey", dk.into()));
    }
    if !check.is_empty() {
        v.push(("check", Json::Arr(check.into_iter().map(Json::from).collect())));
    }
    Json::obj(v)
}

/// The order candidates are told in: the most interchangeable first, another maker before the
/// same one (a second source), the most in stock first. At most `per_kind` of each kind.
pub fn order(mut list: Vec<Json>, per_kind: usize) -> Vec<Json> {
    list.sort_by(|a, b| {
        rank(&text(a, "kind"))
            .cmp(&rank(&text(b, "kind")))
            .then((a.get("other_maker") != Some(&Json::Bool(true))).cmp(&(b.get("other_maker") != Some(&Json::Bool(true)))))
            .then(num(b, "stock").total_cmp(&num(a, "stock")))
    });
    let mut out: Vec<Json> = Vec::new();
    for c in list {
        if out.iter().filter(|x| text(x, "kind") == text(&c, "kind")).count() < per_kind {
            out.push(c);
        }
    }
    out
}

/// The part as DigiKey has it, by its DigiKey code or its maker's number.
fn digikey_of(p: &Json) -> Result<Option<Json>, String> {
    let code = p.get("sources").map(|s| s.as_arr().to_vec()).unwrap_or_default().into_iter().find(|s| text(s, "seller") == "digikey").map(|s| text(&s, "code")).filter(|c| !c.is_empty());
    let mpn = text(p, "mpn");
    for c in code.iter().chain(std::iter::once(&mpn)).filter(|c| !c.is_empty()) {
        if let Some((j, _)) = crate::sellers::digikey_product(c, 1.0)? {
            if let Some(one) = j.get("Product") {
                return Ok(Some(one.clone()));
            }
            let maker = text(p, "maker").to_lowercase();
            if let Some(one) = j.get("Products").and_then(|l| l.as_arr().iter().find(|x| x.path(&["Manufacturer", "Name"]).and_then(|m| m.as_str()).is_some_and(|m| m.to_lowercase().contains(&maker) || maker.contains(&m.to_lowercase())))) {
                return Ok(Some(one.clone()));
            }
        }
    }
    Ok(None)
}

/// Search with the filters given, leaving out the last of the job's parameters one by one while
/// nothing is found (three times at most).
fn search(category: &str, job: &[(f64, String)], package: &[(f64, String)]) -> Result<(Vec<Json>, usize), String> {
    let mut n = job.len();
    loop {
        let mut by: Vec<(f64, String)> = job[..n].to_vec();
        by.extend(package.iter().cloned());
        let a = crate::sellers::digikey_search(&question(category, &by, 20), 1.0)?;
        let found = a.get("Products").map(|l| l.as_arr().to_vec()).unwrap_or_default();
        if !found.is_empty() || n == 0 || job.len() - n >= 3 {
            return Ok((found, job.len() - n));
        }
        n -= 1;
    }
}

/// Find the candidates of a part. Returns them in order and what was said on the way.
pub fn find(cat: &Catalog, p: &Json) -> Result<(Vec<Json>, Vec<String>), String> {
    let mut said = Vec::new();
    let Some(me) = digikey_of(p)? else {
        return Ok((vec![], vec!["DigiKey does not have the part: no parameters to search by".into()]));
    };
    let currency = crate::sellers::digikey_currency();
    let mine = params(&me);
    let (job, package) = filters(&mine);
    let mut found: Vec<Json> = Vec::new();
    let own = text(p, "mpn");
    let taken: Vec<String> = crate::preferred::alternates(p).into_iter().map(|a| a.mpn.to_uppercase()).collect();
    let add = |c: Json, found: &mut Vec<Json>| {
        let m = text(&c, "mpn");
        if m.is_empty() || num(&c, "stock") <= 0.0 || m.eq_ignore_ascii_case(&own) || taken.contains(&m.to_uppercase()) || found.iter().any(|x| text(x, "mpn").eq_ignore_ascii_case(&m)) {
            return;
        }
        found.push(c);
    };
    if let Some(category) = me.get("Category").and_then(leaf_category) {
        let (same, loosened) = search(&category, &job, &package)?;
        if loosened > 0 {
            said.push(format!("in its package: found only with {loosened} of its parameters left out"));
        }
        for c in &same {
            add(judge(&me, c, "digikey: parameters, same package", &currency), &mut found);
        }
        let (any, loosened) = search(&category, &job, &[])?;
        if loosened > 0 {
            said.push(format!("in any package: found only with {loosened} of its parameters left out"));
        }
        for c in &any {
            add(judge(&me, c, "digikey: parameters", &currency), &mut found);
        }
    } else {
        said.push("DigiKey files the part under no category".into());
    }
    // What DigiKey itself names in its place, judged by its own parameters.
    let dk = me.get("ProductVariations").and_then(|v| v.as_arr().first()).map(|v| text(v, "DigiKeyProductNumber")).unwrap_or_default();
    if !dk.is_empty() {
        let mut n = 0;
        for s in crate::sellers::digikey_substitutes(&dk).unwrap_or_default() {
            let m = text(&s, "ManufacturerProductNumber");
            if n >= 5 || m.is_empty() || found.iter().any(|x| text(x, "mpn").eq_ignore_ascii_case(&m)) {
                continue;
            }
            n += 1;
            let via = format!("digikey: substitute ({})", text(&s, "SubstituteType"));
            if let Some((j, _)) = crate::sellers::digikey_product(&m, 7.0)? {
                if let Some(c) = j.get("Product").or_else(|| j.get("Products").and_then(|l| l.as_arr().first())) {
                    add(judge(&me, c, &via, &currency), &mut found);
                }
            }
        }
    }
    let mut list = order(found, 4);
    for c in list.iter_mut() {
        if let Some(x) = cat.find(&text(c, "mpn")) {
            c.set("part", text(&x, "id").into());
        }
    }
    Ok((list, said))
}

/// Keep the candidates with the part (`candidates`: found, why, list).
pub fn keep(cat: &Catalog, p: &Json, list: &[Json], why: &[String]) -> Result<(), String> {
    let mut q = p.clone();
    q.set(
        "candidates",
        Json::obj(vec![
            ("found", crate::time::now_iso().into()),
            ("from", "digikey".into()),
            ("why", Json::Arr(why.iter().map(|w| w.as_str().into()).collect())),
            ("list", Json::Arr(list.to_vec())),
        ]),
    );
    cat.save(&q)
}

/// Choose a kept candidate to take the part's place, or take the choice back (`on` false): chosen, it
/// becomes a part of the catalogue (only considered, not preferred) and an approved alternate of the
/// kind it was judged, what differs written with it, so that its stock is followed like the part's.
/// Returns what was done, in words.
pub fn choose(cat: &Catalog, word: &str, mpn: &str, on: bool) -> Result<String, String> {
    let p = cat.find(word).ok_or_else(|| format!("no part {word} in {}", cat.org))?;
    let id = text(&p, "id");
    let mut c = p.get("candidates").cloned().ok_or_else(|| format!("no candidates kept for {id}: sourcecraft candidates find {id}"))?;
    let mut list = c.get("list").map(|l| l.as_arr().to_vec()).unwrap_or_default();
    let i = list.iter().position(|x| text(x, "mpn").eq_ignore_ascii_case(mpn)).ok_or_else(|| format!("{mpn} is not among {id}'s candidates"))?;
    let x = list[i].clone();
    let said = if on {
        // By DigiKey's code when there is one: the part comes in with its offer and parameters.
        let code = Some(text(&x, "digikey")).filter(|d| !d.is_empty()).unwrap_or_else(|| text(&x, "mpn"));
        let added = crate::catalog::add(cat, &code, Some(&text(&x, "mpn")), Some(&text(&x, "maker")), Some(&format!("a candidate in place of {id} {}", text(&p, "mpn"))))?;
        let mut alt = added.part.clone();
        if !added.existing {
            alt.set("preferred", false.into());
            cat.save(&alt)?;
        }
        let differs: Vec<String> = x.get("differs").map(|d| d.as_arr().iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        let checks: Vec<String> = x.get("check").map(|d| d.as_arr().iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        let note = format!("chosen from the candidates on {}{}", crate::time::now_iso().get(..10).unwrap_or(""), if checks.is_empty() { String::new() } else { format!(": check {}", checks.join("; ")) });
        let joined = differs.join("; ");
        let said = crate::preferred::Said { differs: (!joined.is_empty()).then_some(joined.as_str()), needs: None, note: Some(&note) };
        crate::preferred::set_alternate(cat, &id, &text(&alt, "id"), Some(&text(&x, "kind")), &said)?;
        list[i].set("chosen", true.into());
        list[i].set("part", text(&alt, "id").into());
        format!("{} ({}) is now a {} alternate of {id}", text(&x, "mpn"), text(&alt, "id"), text(&x, "kind"))
    } else {
        let alt = Some(text(&x, "part")).filter(|s| !s.is_empty()).unwrap_or_else(|| text(&x, "mpn"));
        if crate::preferred::alternates(&p).iter().any(|a| a.part == alt || a.mpn.eq_ignore_ascii_case(mpn)) {
            crate::preferred::set_alternate(cat, &id, &alt, None, &crate::preferred::Said::default())?;
        }
        list[i].set("chosen", false.into());
        format!("{} is no longer an alternate of {id}", text(&x, "mpn"))
    };
    c.set("list", Json::Arr(list));
    let mut q = cat.find(&id).unwrap_or(p);
    q.set("candidates", c);
    cat.save(&q)?;
    cat.commit(&format!("Candidate {}: {said}", text(&x, "mpn")))?;
    Ok(said)
}

/// How old the kept candidates are, in days; None when there are none.
pub fn age(p: &Json) -> Option<f64> {
    let at = p.get("candidates").map(|c| text(c, "found"))?;
    crate::time::days_until(at.get(..10)?).map(|d| -(d as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(mpn: &str, maker: &str, base: &str, ps: &[(f64, &str, &str, &str)]) -> Json {
        let ps: Vec<Json> = ps.iter().map(|(i, n, v, t)| Json::obj(vec![("ParameterId", (*i).into()), ("ParameterText", (*n).into()), ("ValueId", (*v).into()), ("ValueText", (*t).into())])).collect();
        Json::obj(vec![
            ("ManufacturerProductNumber", mpn.into()),
            ("Manufacturer", Json::obj(vec![("Name", maker.into())])),
            ("BaseProductNumber", Json::obj(vec![("Name", base.into())])),
            ("QuantityAvailable", 100.0.into()),
            ("Parameters", Json::Arr(ps)),
        ])
    }

    const OUT: (f64, &str, &str, &str) = (41.0, "Output Type", "1", "I2C");
    const RES: (f64, &str, &str, &str) = (688.0, "Resolution", "2", "16 b");
    const SUPPLY: (f64, &str, &str, &str) = (276.0, "Voltage - Supply", "3", "1.8V ~ 5.5V");
    const WSON: (f64, &str, &str, &str) = (1291.0, "Supplier Device Package", "4", "6-WSON (2x2)");
    const PACKING: (f64, &str, &str, &str) = (7.0, "Packaging", "5", "Tape & Reel (TR)");

    #[test]
    fn the_job_is_searched_by_its_single_values_and_the_package_apart() {
        let p = product("TMP117AIDRVR", "TI", "TMP117", &[OUT, RES, SUPPLY, WSON, PACKING, (1848.0, "Sensing Temperature - Remote", "1", "-")]);
        let (job, package) = filters(&params(&p));
        assert_eq!(job, vec![(41.0, "1".to_string()), (688.0, "2".to_string())]);
        assert_eq!(package, vec![(1291.0, "4".to_string())]);
        let q = question("518", &job, 20).write();
        assert!(q.contains("\"ParameterId\":41") && q.contains("\"InStock\"") && q.contains("\"Id\":\"518\""));
    }

    #[test]
    fn a_candidate_is_judged_by_its_package_and_what_differs() {
        let me = product("TMP117AIDRVR", "TI", "TMP117", &[OUT, RES, SUPPLY, WSON]);
        let packing = judge(&me, &product("TMP117AIDRVT", "TI", "TMP117", &[OUT, RES, SUPPLY, WSON, PACKING]), "x", "EUR");
        assert_eq!(text(&packing, "kind"), "equal");
        let other = judge(&me, &product("XY117", "Other", "XY117", &[OUT, RES, SUPPLY, WSON]), "x", "EUR");
        assert_eq!(text(&other, "kind"), "drop-in");
        assert_eq!(other.get("check").unwrap().as_arr()[0].as_str(), Some("its pinout against the part's"));
        let lesser = judge(&me, &product("XY118", "Other", "XY118", &[OUT, (688.0, "Resolution", "9", "12 b"), SUPPLY, WSON]), "x", "EUR");
        assert_eq!(text(&lesser, "kind"), "pin-compatible");
        assert_eq!(lesser.get("differs").unwrap().as_arr()[0].as_str(), Some("Resolution: 16 b → 12 b"));
        let elsewhere = judge(&me, &product("STTS22HTR", "ST", "STTS22", &[OUT, RES, SUPPLY, (1291.0, "Supplier Device Package", "8", "6-UDFN (2x2)")]), "x", "EUR");
        assert_eq!(text(&elsewhere, "kind"), "functional");
        let listed = order(vec![elsewhere, lesser, other, packing], 4);
        let kinds: Vec<String> = listed.iter().map(|c| text(c, "kind")).collect();
        assert_eq!(kinds, ["equal", "drop-in", "pin-compatible", "functional"]);
    }

    #[test]
    fn the_narrowest_category_is_searched() {
        let c = Json::parse(r#"{"CategoryId":25,"ChildCategories":[{"CategoryId":2075,"ChildCategories":[{"CategoryId":518,"ChildCategories":[]}]}]}"#).unwrap();
        assert_eq!(leaf_category(&c).as_deref(), Some("518"));
    }
}
