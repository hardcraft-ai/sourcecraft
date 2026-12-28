// SPDX-License-Identifier: Apache-2.0
//! Every setting in one place: what it is, what it is now, where it is kept and how it is changed.
//!
//! Three homes: the **catalogue's** settings (`catalogue`, shared by everyone who uses the catalogue:
//! the currency and its rates, the watch's limits), **this machine's** (`<home>/settings.json` and
//! the environment: which catalogue, the database, the sellers' keys) and the **built-in** limits
//! a catalogue has not changed. `sourcecraft settings` lists them all and `sourcecraft settings set`
//! changes those of the catalogue; the pages show the same list, and `sourcecraft serve` lets them
//! be changed there too.

use crate::catalog::{self, text, Catalog};
use crate::json::Json;
use std::sync::RwLock;

/// The watch's limits a catalogue may change: key, built-in value, what it means.
pub const WATCH: &[(&str, f64, &str)] = &[
    ("out_soon_days", 30.0, "every seller out within this many days is warned, and drawn red"),
    ("running_out_days", 60.0, "a part out within this many days gets a Running out card"),
    ("notice_days", 30.0, "a seller's notice is shown in the watch this many days"),
    ("pcn_news_days", 90.0, "a maker's notice of change younger than this is news on its first reading"),
    ("long_lead_days", 270.0, "a lead time longer than this raises the risk of an end of life"),
    ("exemption_warn_days", 365.0, "a RoHS exemption ending within this many days is warned"),
    ("cost_step", 0.001, "a product's parts cost moving by more than this share is a new point on its line"),
];

static CURRENT: RwLock<Vec<(String, f64)>> = RwLock::new(Vec::new());

/// The catalogue's own limits taken into use (Catalog::open does it).
pub fn use_catalogue(cat: &Catalog) {
    let mine = cat.doc("catalogue").and_then(|k| k.get("watch").cloned());
    let vals = WATCH.iter().filter_map(|(k, _, _)| mine.as_ref().and_then(|w| w.get(k)).and_then(|v| v.as_f64()).map(|v| (k.to_string(), v))).collect();
    if let Ok(mut c) = CURRENT.write() {
        *c = vals;
    }
}

/// A watch limit: the catalogue's, else the built-in one.
pub fn watch(key: &str) -> f64 {
    CURRENT.read().ok().and_then(|c| c.iter().find(|(k, _)| k == key).map(|(_, v)| *v)).or_else(|| WATCH.iter().find(|w| w.0 == key).map(|w| w.1)).unwrap_or(0.0)
}

/// All the limits now, for the pages.
pub fn watch_json() -> Json {
    Json::Obj(WATCH.iter().map(|(k, _, _)| (k.to_string(), Json::from(watch(k)))).collect())
}

/// A database address told without its password or its query.
pub fn safe_address(a: &str) -> String {
    let (scheme, rest) = a.split_once("://").unwrap_or(("", a));
    let rest = rest.split('?').next().unwrap_or("");
    let rest = match rest.split_once('@') {
        Some((user, host)) => format!("{}@{host}", user.split(':').next().unwrap_or("")),
        None => rest.to_string(),
    };
    if scheme.is_empty() { rest } else { format!("{scheme}://{rest}") }
}

fn item(group: &str, key: &str, value: String, from: &str, what: &str, change: &str, edit: &str) -> Json {
    Json::obj(vec![("group", group.into()), ("key", key.into()), ("value", value.into()), ("from", from.into()), ("what", what.into()), ("change", change.into()), ("edit", edit.into())])
}

fn env_or(var: &str) -> Option<String> {
    std::env::var(var).ok().filter(|v| !v.is_empty())
}

/// Every setting: group, key, value, from (catalogue, built in, this machine, environment), what it
/// does, the command that changes it and, for those the pages may change, the kind of value.
pub fn list(cat: &Catalog) -> Vec<Json> {
    let k = cat.doc("catalogue").unwrap_or_else(|| Json::obj(vec![]));
    let mut out = Vec::new();
    // Money.
    let cur = text(&k, "currency");
    out.push(item("Money", "currency", if cur.is_empty() { "none: prices are summed as they are".into() } else { cur.clone() }, if cur.is_empty() { "built in" } else { "catalogue" }, "the catalogue's own currency: prices are compared and summed in it", "sourcecraft currency EUR", "currency"));
    let rates: Vec<String> = k.get("rates").map(|r| match r {
        Json::Obj(v) => v.iter().filter(|(c, _)| ["USD", "EUR", "GBP", "SEK", "CNY", "JPY"].contains(&c.as_str())).map(|(c, x)| format!("{c} {}", x.as_f64().unwrap_or(0.0))).collect(),
        _ => vec![],
    }).unwrap_or_default();
    let from = text(&k, "rates_from");
    out.push(item("Money", "rates", if rates.is_empty() { "none".into() } else { format!("{} ({}, {})", rates.join(", "), if from == "ECB" { "the ECB's, taken again daily" } else { "your own" }, text(&k, "rates_on")) }, if rates.is_empty() { "built in" } else { "catalogue" }, "one unit of each other currency in the catalogue's own", "sourcecraft currency EUR --rates USD=0.92,..   (without --rates: the ECB's)", "rates"));
    // The watch.
    for (key, dflt, what) in WATCH {
        let mine = k.get("watch").and_then(|w| w.get(key)).and_then(|v| v.as_f64());
        out.push(item("Watch", key, format!("{}", mine.unwrap_or(*dflt)), if mine.is_some() { "catalogue" } else { "built in" }, what, &format!("sourcecraft settings set {key} N   (default {dflt})"), "number"));
    }
    // Sellers.
    for s in catalog::SELLER_LIST {
        let (value, change) = match (s.how, catalog::seller_ready(s.id)) {
            ("key", Some(true)) => ("key found".to_string(), format!("the key: {}", s.key)),
            ("key", _) => ("no key: not asked".to_string(), format!("give the key: {}", s.key)),
            ("open", _) => ("asked without a key".to_string(), String::new()),
            _ => ("links kept, offers not read yet".to_string(), String::new()),
        };
        let what = if s.daily > 0 { format!("{} questions a day: a whole refresh asks it only about the parts of active products not on hold", s.daily) } else { String::new() };
        out.push(item("Sellers", s.id, value, "this machine", &what, &change, ""));
    }
    out.push(item("Sellers", "digikey sign-in", if crate::sellers::digikey_signed_in() { "signed in: notices of change read" } else { "not signed in: no notices of change" }.into(), "this machine", "DigiKey's notices of change (PCN) are given only to a person signed in", "sourcecraft seller digikey sign-in", ""));
    for (var, what) in [("DIGIKEY_SITE", "DigiKey's country site (prices and stock as it gives them)"), ("DIGIKEY_CURRENCY", "the currency DigiKey answers in"), ("DIGIKEY_REDIRECT_URI", "the OAuth callback of your DigiKey application (https://localhost when not set)")] {
        out.push(item("Sellers", var, env_or(var).unwrap_or_else(|| "not set".into()), "environment", what, &format!("{var}=.. in the environment"), ""));
    }
    // Where a part's drawings come from.
    let only = crate::partslib::only(cat);
    out.push(item("Parts", "drawings", if only { "library" } else { "any" }.into(), if only { "catalogue" } else { "built in" }, "library: a part comes into use only with the parts library's symbol, footprint and 3D model, and a new one waits until it is drawn there (sourcecraft parts wanted); any: KiCad's and the organisation's own do too", "sourcecraft settings set drawings library   (or any)", ""));
    // This machine.
    out.push(item("This machine", "catalogue", cat.org.clone(), if env_or("SOURCECRAFT_ORG").is_some() { "environment" } else { "this machine" }, "the catalogue used when none is named", "SOURCECRAFT_ORG, or \"org\" in settings.json; --org ORG for one command", ""));
    out.push(item("This machine", "home", crate::home().display().to_string(), if env_or("SOURCECRAFT_HOME").is_some() { "environment" } else { "built in" }, "where settings.json and the catalogues' files are", "SOURCECRAFT_HOME", ""));
    out.push(item("This machine", "database", crate::db::address().map(|a| safe_address(&a)).unwrap_or_else(|| "none: plain files".into()), if env_or("SOURCECRAFT_DB").is_some() { "environment" } else { "this machine" }, "where the catalogues are kept (the password is never shown)", "SOURCECRAFT_DB, or \"db\" in settings.json; then sourcecraft db init", ""));
    out.push(item("This machine", "facts", crate::facts::dir().display().to_string(), if env_or("SOURCECRAFT_FACTS").is_some() { "environment" } else { "built in" }, "the shared facts of parts", "SOURCECRAFT_FACTS", ""));
    let parts = match (crate::partslib::address(), crate::partslib::kept()) {
        (None, _) => "none: not used".to_string(),
        (Some(at), None) => format!("{at}, not asked yet"),
        (Some(at), Some(j)) => format!("{at}, {} parts, asked {}", j.get("parts").map(|p| p.as_arr().len()).unwrap_or(0), text(&j, "on")),
    };
    out.push(item("This machine", "parts library", parts, if env_or("SOURCECRAFT_PARTS").is_some() { "environment" } else { "this machine" }, "the public library of symbols, footprints and 3D models; its index is searched here, nothing of the catalogue is sent out", "SOURCECRAFT_PARTS, or \"parts\" in settings.json (an address, or none); sourcecraft parts sync", ""));
    out.push(item("This machine", "version", crate::version(), "built in", "this sourcecraft", "the install script again, with SOURCECRAFT_VERSION", ""));
    out.push(item("This machine", "publish", crate::publish::target(&cat.org).unwrap_or_else(|| "nowhere".into()), "this machine", "where the catalogue's pages are published (over ssh), at once after a change made from them or a candidate chosen", "sourcecraft settings set publish host:/folder (none: nowhere); sourcecraft publish", ""));
    out
}

/// Change one of the catalogue's settings: `currency` (EUR), `rates` (USD=0.92,.. or `ecb`) or a
/// watch limit (a number; `default` gives back the built-in one).
pub fn set(cat: &Catalog, key: &str, value: &str) -> Result<String, String> {
    let value = value.trim();
    match key {
        "publish" => crate::publish::set_target(&cat.org, value),
        "drawings" => {
            if !["library", "any"].contains(&value) {
                return Err("drawings: library, or any".into());
            }
            if value == "library" && crate::partslib::address().is_none() {
                return Err("the parts library is turned off here (SOURCECRAFT_PARTS, or \"parts\" in settings.json, is none)".into());
            }
            let mut k = cat.doc("catalogue").unwrap_or_else(|| Json::obj(vec![]));
            k.set("drawings", value.into());
            cat.put_doc("catalogue", &k)?;
            cat.commit(&format!("Setting drawings {value}"))?;
            Ok(format!("drawings {value}"))
        }
        "currency" => {
            let k = crate::money::set_currency(cat, value, &[])?;
            Ok(format!("currency {} at the ECB's rates of {}", text(&k, "currency"), text(&k, "rates_on")))
        }
        "rates" => {
            let home = cat.doc("catalogue").map(|k| text(&k, "currency")).filter(|c| !c.is_empty()).ok_or("set the currency first: sourcecraft currency EUR")?;
            let mut own = Vec::new();
            if !value.eq_ignore_ascii_case("ecb") {
                for r in value.split(',').map(str::trim).filter(|r| !r.is_empty()) {
                    let (c, v) = r.split_once('=').ok_or("rates as USD=0.92,GBP=1.17, or ecb")?;
                    let v: f64 = v.trim().parse().map_err(|_| format!("{r}: not a rate"))?;
                    if v <= 0.0 {
                        return Err(format!("{r}: a rate is more than 0"));
                    }
                    own.push((c.trim().to_string(), v));
                }
            }
            let k = crate::money::set_currency(cat, &home, &own)?;
            Ok(format!("rates {} of {}", text(&k, "rates_from"), text(&k, "rates_on")))
        }
        _ => {
            let key = key.strip_prefix("watch.").unwrap_or(key);
            let (_, dflt, _) = WATCH.iter().find(|w| w.0 == key).ok_or_else(|| format!("no setting {key}: sourcecraft settings lists them"))?;
            let mut k = cat.doc("catalogue").unwrap_or_else(|| Json::obj(vec![]));
            let mut w = k.get("watch").cloned().unwrap_or_else(|| Json::obj(vec![]));
            let said = if value == "default" {
                if let Json::Obj(v) = &mut w {
                    v.retain(|(x, _)| x != key);
                }
                format!("{key} {dflt} (built in)")
            } else {
                let v: f64 = value.parse().map_err(|_| format!("{key}: a number, or default"))?;
                if v <= 0.0 || !v.is_finite() {
                    return Err(format!("{key}: more than 0"));
                }
                w.set(key, v.into());
                format!("{key} {v}")
            };
            k.set("watch", w);
            cat.put_doc("catalogue", &k)?;
            cat.commit(&format!("Setting {said}"))?;
            // Tests run side by side: the limits in use are left alone there.
            #[cfg(not(test))]
            use_catalogue(cat);
            Ok(said)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_database_address_is_told_without_its_password() {
        assert_eq!(safe_address("postgresql://sc:secret@pg.example/sc?sslmode=verify-full&sslrootcert=/x"), "postgresql://sc@pg.example/sc");
        assert_eq!(safe_address("postgresql://pg.example/sc"), "postgresql://pg.example/sc");
    }

    #[test]
    fn a_watch_limit_is_the_catalogues_or_the_built_in_one() {
        let dir = std::env::temp_dir().join(format!("sourcecraft-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("parts")).unwrap();
        let cat = Catalog { org: "t".into(), dir: dir.clone() };
        for a in [vec!["init", "-q"], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
            let _ = std::process::Command::new("git").arg("-C").arg(&dir).args(&a).output();
        }
        assert!(set(&cat, "no_such", "3").is_err() && set(&cat, "long_lead_days", "-1").is_err());
        set(&cat, "long_lead_days", "200").unwrap();
        assert_eq!(cat.doc("catalogue").unwrap().get("watch").and_then(|w| w.get("long_lead_days")).and_then(|v| v.as_f64()), Some(200.0));
        set(&cat, "watch.long_lead_days", "default").unwrap();
        assert!(cat.doc("catalogue").unwrap().get("watch").and_then(|w| w.get("long_lead_days")).is_none());
        let all = list(&cat);
        assert!(all.iter().any(|i| text(i, "key") == "long_lead_days" && text(i, "value") == "270" && text(i, "from") == "built in"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
