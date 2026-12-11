// SPDX-License-Identifier: Apache-2.0
//! The catalogue's own currency and the rates prices in other currencies are compared and summed by.
//!
//! Kept in the catalogue's settings (`catalogue`): `currency` (EUR), `rates` (one unit of each currency
//! in the home currency: `{"USD": 0.95}`), `rates_from` (`ECB` or `own`) and `rates_on` (the day of the
//! rates). Rates from the European Central Bank's daily reference list are taken again by a refresh
//! once a day; rates of one's own stay as given.

use crate::catalog::{text, Catalog};
use crate::json::Json;

pub const ECB: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";

/// The ECB's list read: its day and each currency's units for one euro.
pub fn parse_ecb(xml: &str) -> Option<(String, Vec<(String, f64)>)> {
    let attr = |s: &str, name: &str| -> Option<String> {
        let i = s.find(&format!("{name}='")).map(|i| i + name.len() + 2).or_else(|| s.find(&format!("{name}=\"")).map(|i| i + name.len() + 2))?;
        let end = s[i..].find(['\'', '"'])?;
        Some(s[i..i + end].to_string())
    };
    let day = xml.split("<Cube").find_map(|c| attr(c, "time"))?;
    let mut out = vec![("EUR".to_string(), 1.0)];
    for c in xml.split("<Cube").skip(1) {
        if let (Some(cur), Some(rate)) = (attr(c, "currency"), attr(c, "rate").and_then(|r| r.parse::<f64>().ok())) {
            if rate > 0.0 {
                out.push((cur, rate));
            }
        }
    }
    (out.len() > 1).then_some((day, out))
}

/// One unit of each currency in the home currency, from units per euro.
pub fn rates_for(home: &str, per_euro: &[(String, f64)]) -> Result<Json, String> {
    let h = per_euro.iter().find(|(c, _)| c == home).map(|(_, r)| *r).ok_or_else(|| format!("the ECB gives no rate for {home}: give your own with --rates USD=0.95,.."))?;
    Ok(Json::Obj(per_euro.iter().filter(|(c, _)| c != home).map(|(c, r)| (c.clone(), Json::from(((h / r) * 1e6).round() / 1e6))).collect()))
}

fn fetch_ecb() -> Result<(String, Vec<(String, f64)>), String> {
    let out = std::process::Command::new("curl").args(["-s", "-f", "-m", "30", ECB]).output().map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err("the ECB's rates could not be read".into());
    }
    parse_ecb(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| "the ECB's answer had no rates".into())
}

/// Set the home currency: rates from the ECB, or one's own (`USD=0.95`) when given.
pub fn set_currency(cat: &Catalog, home: &str, own: &[(String, f64)]) -> Result<Json, String> {
    let home = home.trim().to_uppercase();
    if home.len() != 3 || !home.chars().all(|c| c.is_ascii_alphabetic()) {
        return Err(format!("{home} is not a currency code (EUR, USD, ..)"));
    }
    let mut k = cat.doc("catalogue").unwrap_or_else(|| Json::obj(vec![]));
    // The products' cost lines were summed in the old currency: they start again in the new one.
    if text(&k, "currency") != home {
        let mut all = crate::products::load(cat);
        if all.iter().any(|p| p.get("costs").is_some()) {
            for p in all.iter_mut() {
                if let Json::Obj(v) = p {
                    v.retain(|(key, _)| key != "costs");
                }
            }
            crate::products::save(cat, &all)?;
        }
    }
    k.set("currency", home.as_str().into());
    if own.is_empty() {
        let (day, per_euro) = fetch_ecb()?;
        k.set("rates", rates_for(&home, &per_euro)?);
        k.set("rates_from", "ECB".into());
        k.set("rates_on", day.into());
    } else {
        k.set("rates", Json::Obj(own.iter().map(|(c, r)| (c.to_uppercase(), Json::from(*r))).collect()));
        k.set("rates_from", "own".into());
        k.set("rates_on", crate::time::now_iso().get(..10).unwrap_or("").into());
    }
    cat.put_doc("catalogue", &k)?;
    crate::products::note_costs(cat)?;
    cat.commit(&format!("Currency {home}, rates {} of {}", text(&k, "rates_from"), text(&k, "rates_on")))?;
    Ok(k)
}

/// The ECB's rates taken again when the day has changed since they were read; nothing else is
/// touched, and a failure leaves the rates as they were.
pub fn keep_fresh(cat: &Catalog) -> Option<String> {
    let mut k = cat.doc("catalogue")?;
    let today = crate::time::now_iso().get(..10)?.to_string();
    if text(&k, "rates_from") != "ECB" || text(&k, "rates_read") == today {
        return None;
    }
    let (day, per_euro) = fetch_ecb().ok()?;
    let rates = rates_for(&text(&k, "currency"), &per_euro).ok()?;
    k.set("rates", rates);
    k.set("rates_on", day.as_str().into());
    k.set("rates_read", today.into());
    cat.put_doc("catalogue", &k).ok()?;
    Some(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ecbs_list_gives_each_currency_in_the_home_one() {
        let xml = "<gesmes:Envelope><Cube><Cube time='2026-12-10'><Cube currency='USD' rate='1.25'/><Cube currency='SEK' rate='10.0'/></Cube></Cube></gesmes:Envelope>";
        let (day, per) = parse_ecb(xml).unwrap();
        assert_eq!(day, "2026-12-10");
        let eur = rates_for("EUR", &per).unwrap();
        assert_eq!((eur.get("USD").and_then(|x| x.as_f64()), eur.get("SEK").and_then(|x| x.as_f64())), (Some(0.8), Some(0.1)));
        // Home in dollars: a euro is 1.25 dollars, a crown 0.125.
        let usd = rates_for("USD", &per).unwrap();
        assert_eq!((usd.get("EUR").and_then(|x| x.as_f64()), usd.get("SEK").and_then(|x| x.as_f64())), (Some(1.25), Some(0.125)));
        assert!(rates_for("XXX", &per).is_err());
    }
}
