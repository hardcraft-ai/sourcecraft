// SPDX-License-Identifier: Apache-2.0
//! Products: the boards an organisation makes, each with its state and the bill of materials of its
//! revision, and the watch over the parts they use.
//!
//! The state is the product's, not a single board's: **poc** (a proof of concept, until the board exists
//! and its firmware can be worked on), **dev** (the firmware is being worked on on the board), **pilot** (a first
//! run), **prod** (built and sold), **obsolete** (no longer built). What a product in pilot or prod
//! uses is what must not be lost. `products.json` in the catalogue keeps them:
//!
//! ```json
//! { "products": [ { "id": "sensor-node", "name": "Sensor node", "state": "prod", "rev": "B", "build": 500,
//!     "bom": [ { "part": "P0001", "qty": 1, "refs": "U1" } ], "states": [ { "state": "prod", "at": "…" } ] } ] }
//! ```
//!
//! `build` is how many boards a year are planned: a year of building is what the sellers' stock is
//! measured against.

use crate::catalog::{self, num, text, Catalog};
use crate::json::Json;
use crate::time::now_iso;
use std::collections::BTreeMap;
use std::path::Path;

pub const STATES: &[&str] = &["poc", "dev", "pilot", "prod", "obsolete"];

/// Not yet built for anyone: a proof of concept or a design. A part lost there is a redesign, not a
/// stop.
pub fn early(state: &str) -> bool {
    matches!(state, "poc" | "dev")
}

pub fn load(cat: &Catalog) -> Vec<Json> {
    let mut all = cat.doc("products").and_then(|j| j.get("products").map(|p| p.as_arr().to_vec())).unwrap_or_default();
    for p in &mut all {
        renamed_fab(p);
    }
    all
}

/// Quotes kept before fabs and sellers were told apart named the fab `maker`; the maker is a part's
/// (Texas Instruments), the fab makes the boards. Read so, and written back so at the next change.
fn renamed_fab(p: &mut Json) {
    let Some(qs) = p.get("quotes").map(|q| q.as_arr().to_vec()) else { return };
    if !qs.iter().any(|q| q.get("maker").is_some()) {
        return;
    }
    let qs = qs
        .into_iter()
        .map(|q| match q {
            Json::Obj(v) => Json::Obj(v.into_iter().map(|(k, x)| (if k == "maker" { "fab".to_string() } else { k }, x)).collect()),
            other => other,
        })
        .collect();
    p.set("quotes", Json::Arr(qs));
}

/// What a product's parts cost a board, as the web shows it: each line at the cheapest seller in
/// stock for the year's boards, in the catalogue's own currency through its rates. Lines without an
/// offer are counted, not priced. Only a guide: no shelf, no fab, no shipping.
pub struct Cost {
    pub v: f64,
    pub missing: usize,
    pub lines: usize,
    /// A fingerprint of the bill (part×qty), so that a change in it is seen.
    pub bill: String,
}

pub fn cost(p: &Json, parts: &std::collections::HashMap<String, Json>, rates: Option<&Json>) -> Cost {
    let n = num(p, "build").max(1.0);
    let rate = |cur: &str| rates.and_then(|r| r.get(cur)).and_then(|x| x.as_f64()).unwrap_or(1.0);
    let (mut v, mut missing) = (0.0, 0);
    let mut bill: Vec<String> = Vec::new();
    let lines = p.get("bom").map(|b| b.as_arr().to_vec()).unwrap_or_default();
    for l in &lines {
        let qty = num(l, "qty");
        bill.push(format!("{}x{qty}", text(l, "part")));
        let want = (qty * n).max(1.0);
        let best = parts.get(&text(l, "part")).and_then(|part| {
            part.get("sources")?
                .as_arr()
                .iter()
                .filter(|s| num(s, "stock") >= want)
                .filter_map(|s| {
                    let mut b: Vec<(f64, f64)> = s.get("breaks").map(|b| b.as_arr()).unwrap_or(&[]).iter().filter_map(|b| Some((b.as_arr().first()?.as_f64()?, b.as_arr().get(1)?.as_f64()?))).collect();
                    b.sort_by(|a, c| a.0.total_cmp(&c.0));
                    let at = want.max(num(s, "moq").max(1.0));
                    let price = b.iter().rfind(|x| x.0 <= at).or(b.first())?.1;
                    Some(price * rate(&text(s, "currency")))
                })
                .min_by(|a, c| a.total_cmp(c))
        });
        match best {
            Some(each) => v += each * qty,
            None => missing += 1,
        }
    }
    bill.sort();
    // Kept short with each point: a fingerprint of the bill, not the bill.
    let h = bill.join(" ").bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    Cost { v, missing, lines: lines.len(), bill: format!("{h:016x}") }
}

/// A point on each product's cost line whenever what its parts cost a board moves (by more than a
/// thousandth) or its bill changes. A guide over time, not an account: kept in `costs` as
/// { at, v, currency, lines, missing, why }, the last 1000.
pub fn note_costs(cat: &Catalog) -> Result<usize, String> {
    let mut all = load(cat);
    let parts: std::collections::HashMap<String, Json> = cat.parts().into_iter().map(|p| (text(&p, "id"), p)).collect();
    let settings = cat.doc("catalogue");
    let rates = settings.as_ref().and_then(|s| s.get("rates"));
    let currency = settings.as_ref().map(|s| text(s, "currency")).unwrap_or_default();
    let mut noted = 0;
    for p in all.iter_mut() {
        if p.get("bom").is_none_or(|b| b.as_arr().is_empty()) {
            continue;
        }
        let c = cost(p, &parts, rates);
        let mut costs = p.get("costs").map(|c| c.as_arr().to_vec()).unwrap_or_default();
        let last = costs.last();
        let why = match last {
            None => "first",
            Some(l) if text(l, "bill") != c.bill => "bill",
            Some(l) if num(l, "missing") as usize != c.missing => "offers",
            Some(l) if (num(l, "v") - c.v).abs() > (num(l, "v").abs() * crate::settings::watch("cost_step")).max(1e-6) => "prices",
            Some(_) => continue,
        };
        costs.push(Json::obj(vec![
            ("at", now_iso().into()),
            ("v", ((c.v * 10000.0).round() / 10000.0).into()),
            ("currency", currency.as_str().into()),
            ("lines", (c.lines as f64).into()),
            ("missing", (c.missing as f64).into()),
            ("bill", c.bill.into()),
            ("why", why.into()),
        ]));
        if costs.len() > 1000 {
            costs.drain(..costs.len() - 1000);
        }
        p.set("costs", Json::Arr(costs));
        noted += 1;
    }
    if noted > 0 {
        save(cat, &all)?;
    }
    Ok(noted)
}

pub fn save(cat: &Catalog, products: &[Json]) -> Result<(), String> {
    cat.put_doc("products", &Json::obj(vec![("products", Json::Arr(products.to_vec()))]))
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 60 && id.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c))
}

fn check_state(s: &str) -> Result<(), String> {
    if STATES.contains(&s) {
        Ok(())
    } else {
        Err(format!("state '{s}': one of {}", STATES.join(", ")))
    }
}

/// A new product, in dev unless said.
pub fn add(cat: &Catalog, id: &str, name: Option<&str>, state: Option<&str>, build: Option<f64>) -> Result<Json, String> {
    if !valid_id(id) {
        return Err(format!("'{id}': a product's id is letters, digits, - _ and ."));
    }
    let mut all = load(cat);
    if all.iter().any(|p| text(p, "id") == id) {
        return Err(format!("the product {id} is there already"));
    }
    let state = state.unwrap_or("dev");
    check_state(state)?;
    let p = Json::obj(vec![
        ("id", id.into()),
        ("name", name.unwrap_or(id).into()),
        ("state", state.into()),
        ("rev", "".into()),
        ("build", build.unwrap_or(0.0).into()),
        ("bom", Json::Arr(vec![])),
        ("states", Json::Arr(vec![Json::obj(vec![("state", state.into()), ("at", now_iso().into())])])),
    ]);
    all.push(p.clone());
    save(cat, &all)?;
    cat.commit(&format!("Product {id} ({state})"))?;
    Ok(p)
}

fn find_mut<'a>(all: &'a mut [Json], id: &str) -> Result<&'a mut Json, String> {
    all.iter_mut().find(|p| text(p, "id").eq_ignore_ascii_case(id)).ok_or_else(|| format!("no product {id}: sourcecraft products"))
}

/// A product's state changed; the change is kept with its time.
pub fn set_state(cat: &Catalog, id: &str, state: &str) -> Result<String, String> {
    check_state(state)?;
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let was = text(p, "state");
    if was == state {
        return Ok(was);
    }
    p.set("state", state.into());
    let mut st: Vec<Json> = p.get("states").map(|s| s.as_arr().to_vec()).unwrap_or_default();
    st.push(Json::obj(vec![("state", state.into()), ("at", now_iso().into())]));
    p.set("states", Json::Arr(st));
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid}: {was} -> {state}"))?;
    Ok(was)
}

/// Is the product being worked on or made now: not obsolete, and not put on hold. The parts of
/// active products are the ones a seller with a daily quota is asked about night after night.
pub fn active(p: &Json) -> bool {
    text(p, "state") != "obsolete" && p.get("hold").and_then(|h| h.as_bool()) != Some(true)
}

/// The ids of the parts the active products use, and of those parts' alternates; None when the catalogue has no product at all
/// (then there is nothing to tell the parts apart by).
pub fn active_parts(cat: &Catalog) -> Option<std::collections::HashSet<String>> {
    let all = load(cat);
    if all.is_empty() {
        return None;
    }
    let mut ids: std::collections::HashSet<String> = all.iter().filter(|p| active(p)).flat_map(|p| p.get("bom").map(|b| b.as_arr().to_vec()).unwrap_or_default()).map(|l| text(&l, "part")).filter(|id| !id.is_empty()).collect();
    // What may take a part's place is followed with it: the day the part is gone is the day its
    // alternates' stock is asked for.
    let alts: Vec<String> = cat.parts().iter().filter(|p| ids.contains(&text(p, "id"))).flat_map(crate::preferred::alternates).map(|a| a.part).filter(|id| !id.is_empty()).collect();
    ids.extend(alts);
    Some(ids)
}

/// Put a product on hold (set aside for now), or take it up again. Says whether that changed it.
pub fn set_hold(cat: &Catalog, id: &str, hold: bool) -> Result<bool, String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let was = p.get("hold").and_then(|h| h.as_bool()) == Some(true);
    if was == hold {
        return Ok(false);
    }
    p.set("hold", hold.into());
    let mut st: Vec<Json> = p.get("states").map(|s| s.as_arr().to_vec()).unwrap_or_default();
    st.push(Json::obj(vec![("state", text(p, "state").into()), ("hold", hold.into()), ("at", now_iso().into())]));
    p.set("states", Json::Arr(st));
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid}: {}", if hold { "on hold" } else { "taken up again" }))?;
    Ok(true)
}

pub fn set(cat: &Catalog, id: &str, name: Option<&str>, build: Option<f64>) -> Result<(), String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    if let Some(n) = name {
        p.set("name", n.into());
    }
    if let Some(b) = build {
        p.set("build", b.into());
    }
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid} changed"))
}

/// The product's next order: how many boards, on what day. `None` takes it away. The day is when
/// the boards are ordered from the fab, so the parts must be had by then.
pub fn set_order(cat: &Catalog, id: &str, order: Option<(&str, f64)>) -> Result<(), String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let pid = text(p, "id");
    match order {
        Some((on, boards)) => {
            if crate::time::days_of(on).is_none() || on.len() != 10 {
                return Err(format!("--on {on}: a day as 2027-01-15"));
            }
            if boards <= 0.0 {
                return Err("--boards: how many boards the order is for".into());
            }
            p.set("order", Json::obj(vec![("on", on.into()), ("boards", boards.into())]));
            save(cat, &all)?;
            cat.commit(&format!("Product {pid}: an order of {boards} boards on {on}"))
        }
        None => {
            if p.get("order").is_none() {
                return Err(format!("{pid} has no order"));
            }
            if let Json::Obj(v) = p {
                v.retain(|(k, _)| k != "order");
            }
            save(cat, &all)?;
            cat.commit(&format!("Product {pid}: the order taken away"))
        }
    }
}

/// What the coming orders of the active products need of a part: the pieces, the earliest day,
/// and the products that order them. An order whose day has gone is not coming.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderNeed {
    pub qty: f64,
    pub on: String,
    pub days: i64,
    pub products: Vec<String>,
}

pub fn order_needs(cat: &Catalog) -> BTreeMap<String, OrderNeed> {
    let mut out: BTreeMap<String, OrderNeed> = BTreeMap::new();
    for p in load(cat).iter().filter(|p| active(p)) {
        let Some(o) = p.get("order") else { continue };
        let on = text(o, "on");
        let Some(days) = crate::time::days_until(&on).filter(|d| *d >= 0) else { continue };
        for l in p.get("bom").map(|b| b.as_arr()).unwrap_or(&[]) {
            let part = text(l, "part");
            if part.is_empty() {
                continue;
            }
            let n = out.entry(part).or_default();
            n.qty += num(l, "qty") * num(o, "boards");
            if n.on.is_empty() || days < n.days {
                n.on = on.clone();
                n.days = days;
            }
            let pid = text(p, "id");
            if !n.products.contains(&pid) {
                n.products.push(pid);
            }
        }
    }
    out
}

/// What to do when no seller has enough for an order.
fn what_now(most: f64) -> String {
    if most > 0.0 { format!("buy to the shelf what there is ({most} at the most at one seller) or prepare an alternate") } else { "prepare an alternate".into() }
}

/// `about a day`, `about 12 days`.
fn about_days(d: f64) -> String {
    if d < 1.5 { "about a day".into() } else { format!("about {d:.0} days") }
}

/// One seller's stock of a part now and how fast it goes.
#[derive(Clone, Debug)]
struct Going {
    seller: String,
    stock: f64,
    /// Pieces a day, when known.
    burn: Option<f64>,
    lead: f64,
}

impl Going {
    /// Days until the stock is gone at this rate; None when it is not going.
    fn gone_in(&self) -> Option<f64> {
        self.burn.filter(|b| *b > 0.0).map(|b| self.stock / b)
    }
    /// What it will have on a day `days` ahead, at this rate.
    fn on_day(&self, days: f64) -> f64 {
        (self.stock - self.burn.unwrap_or(0.0) * days).max(0.0)
    }
}

/// When the part is gone from every seller at the rate each one's stock goes this week: the days
/// left and the seller that lasts longest. None when some seller that has it is not going.
pub fn forecast(p: &Json, history: &[Json], today: f64) -> Option<(f64, String)> {
    let g = going(p, history, today);
    let outs: Option<Vec<(f64, String)>> = g.iter().filter(|x| x.stock > 0.0).map(|x| x.gone_in().map(|d| (d, x.seller.clone()))).collect();
    outs?.into_iter().max_by(|a, b| a.0.total_cmp(&b.0))
}

fn going(p: &Json, history: &[Json], today: f64) -> Vec<Going> {
    p.get("sources")
        .map(|s| s.as_arr())
        .unwrap_or(&[])
        .iter()
        .filter(|s| catalog::SELLERS.contains(&text(s, "seller").as_str()))
        .map(|s| {
            let seller = text(s, "seller");
            Going { burn: crate::trend::burn(history, &seller, today), stock: num(s, "stock"), lead: num(s, "lead_days"), seller }
        })
        .collect()
}

/// What the coming order of a part calls for, as warnings: the shelf counted first, then what
/// each seller has now and will have on the order day at the rate its stock is going.
fn order_warnings(id: &str, need: &OrderNeed, shelf: f64, sellers: &[Going], fits: &[(crate::preferred::Alternate, Option<f64>)]) -> Vec<(&'static str, String, Option<f64>)> {
    let short = need.qty - shelf;
    let day = need.days as f64;
    let order = format!("the order of {} ({} days)", need.on, need.days);
    let mut out = Vec::new();
    if short <= 0.0 {
        out.push(("info", format!("the shelf covers {order}: {} needed, {shelf} on the shelf", need.qty), None));
        return out;
    }
    let of = if shelf > 0.0 { format!("{short} ({} less {shelf} on the shelf)", need.qty) } else { format!("{short}") };
    let now: Vec<&Going> = sellers.iter().filter(|g| g.stock >= short).collect();
    let then: Vec<&Going> = now.iter().copied().filter(|g| g.on_day(day) >= short).collect();
    // What may stand in on the board as it is, with enough of it.
    let alt = fits.iter().find(|(a, n)| crate::preferred::fits_board(&a.kind) && n.unwrap_or(0.0) >= short).map(|(a, _)| format!("; {} ({}) will have enough on the day{}", a.mpn, if a.kind.is_empty() { "alternate" } else { &a.kind }, if a.conditions().is_empty() { String::new() } else { format!(": {}", a.conditions()) })).unwrap_or_else(|| {
            // One that fits the board but will not have enough either: said, so that nobody counts on it.
            let short_too: Vec<String> = fits.iter().filter(|(a, _)| crate::preferred::fits_board(&a.kind)).map(|(a, n)| format!("{} {}", a.mpn, n.map(|n| format!("{n:.0}")).unwrap_or_else(|| "?".into()))).collect();
            if short_too.is_empty() { String::new() } else { format!("; what fits the board will not have enough on the day either ({})", short_too.join(", ")) }
        });
    let _ = id;
    if now.is_empty() {
        let lead = sellers.iter().map(|g| g.lead).filter(|l| *l > 0.0).fold(None, |m: Option<f64>, l| Some(m.map_or(l, |m| m.min(l))));
        let most = sellers.iter().map(|g| g.stock).fold(0.0, f64::max);
        match lead {
            Some(l) if l <= day => out.push(("warn", format!("no seller has {of} for {order}; the maker's lead is {l} days, so it may come back in time{alt}"), Some(l - day))),
            Some(l) => out.push(("bad", format!("no seller has {of} for {order}, and the maker's lead of {l} days is past it: {}{alt}", what_now(most)), Some(l - day))),
            None => out.push(("bad", format!("no seller has {of} for {order}: {}{alt}", what_now(most)), Some(-day))),
        }
        return out;
    }
    if then.is_empty() {
        let (g, d) = now.iter().filter_map(|g| Some((*g, g.gone_in()?))).fold(None, |m: Option<(&Going, f64)>, (g, d)| match m { Some((_, md)) if md >= d => m, _ => Some((g, d)) }).map(|(g, d)| (g.seller.clone(), d)).unwrap_or_default();
        out.push(("bad", format!("at the rate it goes, {g} is out of {of} in {}, before {order}: buy to the shelf now{alt}", about_days(d)), Some(d - day)));
        return out;
    }
    // One seller with plenty (ten times the need on the day) is no risk worth a warning: a reel of
    // a common resistor at one seller says nothing.
    if then.len() == 1 && then[0].on_day(day) < 10.0 * short {
        out.push(("warn", format!("only {} will have {of} for {order}{alt}", then[0].seller), then[0].gone_in().map(|d| d - day)));
    }
    let best = then.iter().map(|g| g.stock).fold(0.0, f64::max);
    if best < 3.0 * short {
        let g = then.iter().find(|g| g.stock == best).map(|g| g.seller.clone()).unwrap_or_default();
        out.push(("warn", format!("thin: {best} at {g} for a need of {of}, {order}"), None));
    }
    out
}

/// Parts worth asking about more often than once a day: those of the active products that no
/// seller has, whose stock goes fast enough to be gone within `days`, or that a coming order
/// needs. The sellers' daily limits allow that only for a few.
pub fn risky(cat: &Catalog, days: f64) -> Vec<String> {
    let Some(active) = active_parts(cat) else { return Vec::new() };
    let needs = order_needs(cat);
    let histories = cat.histories();
    let today = crate::trend::day_of(&now_iso()).unwrap_or(0.0);
    let mut out = Vec::new();
    for p in cat.parts() {
        let id = text(&p, "id");
        if !active.contains(&id) {
            continue;
        }
        let g = going(&p, histories.get(&id).map(|h| h.as_slice()).unwrap_or(&[]), today);
        let empty = !g.is_empty() && g.iter().all(|x| x.stock <= 0.0);
        let fast = g.iter().any(|x| x.gone_in().is_some_and(|d| d <= days));
        if empty || fast || needs.contains_key(&id) {
            out.push(id);
        }
    }
    out
}

/// The parts of the active products at risk of being gone, each with why, before any seller is out:
/// going out of production (by the seller's word or by the signs), a last-time buy, no seller or
/// none with stock, a single seller with stock, stock going within `running_out_days` at the rate
/// it goes, less with the sellers than a year of building. A part with an alternate in stock that
/// fits the board is covered and left out, unless `all`.
pub fn at_risk(cat: &Catalog, facts: &[Json], all: bool) -> Vec<(Json, Vec<String>)> {
    let products = load(cat);
    let mut year: BTreeMap<String, f64> = BTreeMap::new();
    for p in products.iter().filter(|p| active(p)) {
        for l in p.get("bom").map(|b| b.as_arr()).unwrap_or(&[]) {
            let id = text(l, "part");
            if !id.is_empty() {
                *year.entry(id).or_default() += num(l, "qty") * num(p, "build");
            }
        }
    }
    let parts = cat.parts();
    let histories = cat.histories();
    let today = crate::trend::day_of(&now_iso()).unwrap_or(0.0);
    let mut out = Vec::new();
    for p in &parts {
        let id = text(p, "id");
        let Some(need) = year.get(&id) else { continue };
        if p.get("generic").and_then(|g| g.as_bool()) == Some(true) {
            continue;
        }
        let mut why: Vec<String> = Vec::new();
        let fact = crate::preferred::fact_of(p, facts);
        let life = crate::preferred::lifecycle(p, fact);
        let est = crate::life::estimate(p, fact);
        if crate::preferred::life_level(&life).is_some() {
            why.push(format!("lifecycle {life}"));
        } else if est.risk == "high" {
            why.push(format!("end of life likely soon ({})", est.why.join("; ")));
        }
        let sources = p.get("sources").map(|s| s.as_arr().to_vec()).unwrap_or_default();
        if let Some(d) = sources.iter().map(|s| text(s, "last_buy")).filter(|d| crate::time::days_until(d).is_some_and(|n| n >= 0)).min() {
            why.push(format!("last-time buy by {d}"));
        }
        let stock: f64 = sources.iter().map(|s| num(s, "stock")).sum();
        let stocked: Vec<String> = sources.iter().filter(|s| num(s, "stock") > 0.0).map(|s| text(s, "seller")).collect();
        if sources.is_empty() {
            why.push("no seller known".into());
        } else if stock <= 0.0 {
            why.push("no seller has any".into());
        } else if stocked.len() == 1 && !crate::preferred::has_drop_in(p) {
            why.push(format!("single source: only {} has it", stocked[0]));
        }
        let g = going(p, histories.get(&id).map(|h| h.as_slice()).unwrap_or(&[]), today);
        let outs: Option<Vec<f64>> = g.iter().filter(|x| x.stock > 0.0).map(|x| x.gone_in()).collect();
        if let Some(d) = outs.filter(|o| !o.is_empty()).map(|o| o.into_iter().fold(0.0, f64::max)) {
            if d <= crate::settings::watch("running_out_days") {
                why.push(format!("at the rate it goes, every seller is out in {}", about_days(d)));
            }
        }
        if *need > 0.0 && stock > 0.0 && stock < *need {
            why.push(format!("sellers have {stock}, a year of building needs {need}"));
        }
        if why.is_empty() {
            continue;
        }
        let covered = crate::preferred::standing(p, &parts).into_iter().any(|(a, n)| crate::preferred::fits_board(&a.kind) && n.unwrap_or(0.0) > 0.0);
        if covered && !all {
            continue;
        }
        out.push((p.clone(), why));
    }
    out
}

/// What taking a bill of materials in did.
#[derive(Debug, Default)]
pub struct BomTaken {
    pub lines: usize,
    pub new_parts: usize,
    pub without_number: usize,
    /// Sellers' codes of lines that were not taken, each with why: the code is another part's.
    pub refused: Vec<String>,
    /// Parts whose footprint, model or symbol changed since the board's last bill: to be checked on
    /// this revision of the board ("P0485 rev 1 → 2: footprint ..").
    pub to_check: Vec<String>,
}

/// Why a seller's code a line carries is not kept for the part of the line's maker's number; None
/// when it is that part's (known so already, or the seller has the number under the code) or comes
/// from a seller that is only recorded. An alternate's code is the alternate's: it is a part of its own.
fn code_misfit(parts: &[Json], mpn: &str, code: &str, seller: &str, number_of: &impl Fn(&str, &str) -> Result<Option<String>, String>) -> Option<String> {
    let has = |p: &Json, n: &str| catalog::numbers(p).iter().any(|x| x.eq_ignore_ascii_case(n));
    let own = parts.iter().find(|p| has(p, mpn));
    if own.is_some_and(|p| has(p, code)) {
        return None;
    }
    if let Some(other) = parts.iter().find(|p| has(p, code)) {
        return Some(format!("is {} {} in the catalogue", text(other, "id"), text(other, "mpn")));
    }
    // The numbers the code may stand for: the part's own.
    let fit: Vec<String> = own.map(catalog::numbers).unwrap_or_else(|| vec![mpn.to_string()]).iter().map(|n| catalog::plain(n)).collect();
    let at = if seller.is_empty() { "the seller" } else { seller };
    match number_of(seller, code) {
        Ok(Some(n)) if fit.contains(&catalog::plain(&n)) => None,
        Ok(Some(n)) => Some(format!("is {n} at {at}")),
        Ok(None) => Some(format!("is not a code {at} has")),
        Err(e) if e.starts_with("not a seller") => None,
        Err(e) => Some(format!("could not be checked ({e})")),
    }
}

/// The bill of materials of a revision, from `pcbcraft bom --json` (or the same shape: `lines` with
/// qty, references, value, footprint, supplier, number, manufacturer_number). Each line is tied to a
/// catalogue part by the maker's number or the seller's code; a part not in the catalogue yet is
/// added (not preferred), to be refreshed. A line without any number stays a line, and is a warning.
///
/// A line that carries both a maker's number and a seller's code new to that part is checked
/// before the code is kept: a field left on a board from the part that was there before would
/// otherwise put another part's code, price and stock on this one. `number_of` tells the maker's
/// number a seller has under a code (`catalog::number_of`). A code that is another part's, or that
/// the seller does not know, is not taken; one that cannot be checked now is not taken either, and
/// `sourcecraft refresh PART --all-sellers` finds the part's own.
pub fn take_bom(cat: &Catalog, id: &str, file: &Path, rev: Option<&str>, number_of: impl Fn(&str, &str) -> Result<Option<String>, String>) -> Result<BomTaken, String> {
    let t = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let j = Json::parse(&t)?;
    let lines = j.get("lines").map(|l| l.as_arr().to_vec()).ok_or("no lines: a file from pcbcraft bom --json")?;
    let mut all = load(cat);
    // The revision of each part the board used until now.
    let used_before: Vec<(String, f64)> = find_mut(&mut all, id)?.get("bom").map(|b| b.as_arr().iter().map(|l| (text(l, "part"), num(l, "part_rev"))).collect()).unwrap_or_default();
    let mut parts = cat.parts();
    let (mut changed, mut made) = (Vec::new(), 0usize);
    let mut r = BomTaken::default();
    let mut bom = Vec::new();
    let s = |l: &Json, k: &str| l.get(k).map(|v| v.as_str().map(String::from).unwrap_or_else(|| v.as_f64().map(|n| n.to_string()).unwrap_or_default())).unwrap_or_default();
    for l in &lines {
        // qty is for one board; for_boards is for the number asked.
        let qty = s(l, "qty").parse::<f64>().unwrap_or(0.0);
        let (mpn, mut code) = (s(l, "manufacturer_number"), s(l, "number"));
        let seller = s(l, "supplier").to_lowercase();
        if !mpn.is_empty() && !code.is_empty() {
            let why = code_misfit(&parts, &mpn, &code, &seller, &number_of);
            if let Some(why) = why {
                r.refused.push(format!("{} {mpn}: {code} {why}", s(l, "references")));
                code = String::new();
            }
        }
        let mut line = Json::obj(vec![("qty", qty.into()), ("refs", s(l, "references").into()), ("value", s(l, "value").into()), ("footprint", s(l, "footprint").into())]);
        if mpn.is_empty() && code.is_empty() {
            r.without_number += 1;
            line.set("part", "".into());
        } else {
            let rec = Json::obj(vec![
                ("mpn", mpn.as_str().into()),
                ("code", code.as_str().into()),
                ("seller", if seller.is_empty() { Json::from("") } else { seller.as_str().into() }),
                ("description", format!("{} {}", s(l, "value"), s(l, "footprint")).trim().into()),
                ("package", s(l, "footprint").into()),
            ]);
            let i = catalog::part_for(&mut parts, &rec, &mut changed, &mut made, cat.retired());
            let pid = text(&parts[i], "id");
            // The board takes the part as it is now: its revision goes with the line.
            let now = num(&parts[i], "rev");
            if now > 0.0 {
                line.set("part_rev", now.into());
                if let Some((_, was)) = used_before.iter().find(|(p, w)| p == &pid && *w > 0.0 && *w < now) {
                    let what: Vec<String> = parts[i].get("revs").map(|r| r.as_arr().iter().filter(|x| num(x, "rev") > *was).map(|x| text(x, "what")).collect()).unwrap_or_default();
                    r.to_check.push(format!("{pid} {} rev {was} → {now}: {}", text(&parts[i], "mpn"), what.join("; ")));
                }
            }
            line.set("part", pid.into());
        }
        bom.push(line);
        r.lines += 1;
    }
    changed.sort();
    changed.dedup();
    for i in changed {
        cat.save(&parts[i])?;
    }
    r.new_parts = made;
    let p = find_mut(&mut all, id)?;
    p.set("bom", Json::Arr(bom));
    if let Some(v) = rev {
        p.set("rev", v.into());
    }
    p.set("bom_from", Json::obj(vec![("file", file.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default().into()), ("at", now_iso().into())]));
    let pid = text(p, "id");
    save(cat, &all)?;
    note_costs(cat)?;
    cat.commit(&format!("Product {pid}: bill of materials{}, {} lines, {} new parts", rev.map(|r| format!(" of rev {r}")).unwrap_or_default(), r.lines, made))?;
    Ok(r)
}

/// What a fab answered: who, the price of all of it, its own lines, and what was chosen on its form.
#[derive(Clone, Copy)]
pub struct Quoted<'a> {
    pub fab: &'a str,
    pub total: f64,
    pub currency: &'a str,
    pub lines: &'a [(String, f64)],
    pub options: &'a [(String, String)],
    pub note: Option<&'a str>,
    pub on: Option<&'a str>,
}

/// A fab's quote as it is kept: what was asked (the board's figures from `pcbcraft quote
/// --json`: size, layers, joints, kinds of part), for how many boards, and what the fab said
/// it costs, in all and line by line as the fab's page shows it (board, assembly, parts,
/// shipping). Quotes kept this way are what a later board is priced from before it is ordered.
pub fn quote_record(asked: &Json, said: &Quoted) -> Result<Json, String> {
    let Quoted { fab, total, currency, lines, options, note, on } = *said;
    let figures = asked.get("figures").filter(|f| f.get("layers").is_some()).ok_or("no figures of the board: the file is what pcbcraft quote BOARD --boards N --json prints")?;
    let boards = asked.get("boards").and_then(|b| b.as_f64()).filter(|b| *b >= 1.0).ok_or("the figures do not say for how many boards")?;
    if fab.trim().is_empty() {
        return Err("--fab NAME: the board fab that quoted (jlcpcb)".into());
    }
    if total.is_nan() || total <= 0.0 {
        return Err("--total PRICE: what the fab asks for all of it".into());
    }
    let today = now_iso();
    let on = date(on, &today)?;
    let mut q = Json::obj(vec![("on", on.into()), ("fab", fab.trim().to_lowercase().into()), ("boards", boards.into()), ("total", total.into()), ("currency", currency.into()), ("a_board", ((total / boards * 100.0).round() / 100.0).into())]);
    if !lines.is_empty() {
        q.set("lines", Json::obj(lines.iter().map(|(k, v)| (k.as_str(), Json::from(*v))).collect()));
    }
    // What was chosen on the order form and the board does not say: finish, colour, kind of assembly.
    if !options.is_empty() {
        q.set("options", Json::obj(options.iter().map(|(k, v)| (k.as_str(), Json::from(v.as_str()))).collect()));
    }
    q.set("board", asked.get("board").cloned().unwrap_or_else(|| "".into()));
    q.set("figures", figures.clone());
    if let Some(p) = asked.get("parts") {
        q.set("parts", p.clone());
    }
    if let Some(n) = note {
        q.set("note", n.into());
    }
    q.set("at", today.into());
    Ok(q)
}

/// Keep a quote with its product. What the lines leave of the total unexplained is told back.
pub fn add_quote(cat: &Catalog, id: &str, quote: Json) -> Result<(Json, f64), String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let mut quote = quote;
    quote.set("rev", text(p, "rev").into());
    let mut quotes: Vec<Json> = p.get("quotes").map(|q| q.as_arr().to_vec()).unwrap_or_default();
    quotes.push(quote.clone());
    p.set("quotes", Json::Arr(quotes));
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid}: a quote from {} for {} boards", text(&quote, "fab"), num(&quote, "boards")))?;
    let lines: f64 = quote.get("lines").map(|l| l.entries().filter_map(|(_, v)| v.as_f64()).sum()).unwrap_or(0.0);
    let rest = if quote.get("lines").is_some() { num(&quote, "total") - lines } else { 0.0 };
    Ok((quote, rest))
}

/// The quotes kept, each with its product's id and its number among that product's quotes (from
/// 1, as they were kept), the oldest first; of one product when named.
pub fn quotes(cat: &Catalog, id: Option<&str>) -> Vec<(String, usize, Json)> {
    let mut v: Vec<(String, usize, Json)> = load(cat)
        .iter()
        .filter(|p| id.is_none_or(|i| text(p, "id").eq_ignore_ascii_case(i)))
        .flat_map(|p| p.get("quotes").map(|q| q.as_arr().to_vec()).unwrap_or_default().into_iter().enumerate().map(|(n, q)| (text(p, "id"), n + 1, q)).collect::<Vec<_>>())
        .collect();
    v.sort_by_key(|(_, _, q)| text(q, "at"));
    v
}

/// Take the product's quote number `n` (as `quotes` numbers them) away: one written down wrong.
pub fn remove_quote(cat: &Catalog, id: &str, n: usize) -> Result<Json, String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let mut quotes: Vec<Json> = p.get("quotes").map(|q| q.as_arr().to_vec()).unwrap_or_default();
    if n == 0 || n > quotes.len() {
        return Err(format!("{} has {} quote(s), no number {n}: sourcecraft product quotes {}", text(p, "id"), quotes.len(), text(p, "id")));
    }
    let gone = quotes.remove(n - 1);
    p.set("quotes", Json::Arr(quotes));
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid}: the quote from {} for {} boards taken away", text(&gone, "fab"), num(&gone, "boards")))?;
    Ok(gone)
}

/// A date as written on the command line, today when none: 2026-12-07.
fn date<'a>(on: Option<&'a str>, today: &'a str) -> Result<&'a str, String> {
    let on = on.unwrap_or(&today[..10]);
    if on.len() != 10 || on.split('-').count() != 3 || on.split('-').any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        return Err(format!("--on {on}: a date, 2026-12-07"));
    }
    Ok(on)
}

/// A production run as it was ordered: which fab, which of its layer build-ups, how many boards and
/// what was chosen on its form.
#[derive(Clone, Copy)]
pub struct Ran<'a> {
    pub fab: &'a str,
    pub want: crate::fabs::Want<'a>,
    pub boards: f64,
    pub options: &'a [(String, String)],
    pub order: Option<&'a str>,
    pub note: Option<&'a str>,
    pub on: Option<&'a str>,
}

/// A production run of the product's boards: the fab, the build-up it made them with as the fab's
/// catalogue had it on the day (every ply, so a later change in the catalogue does not change what
/// was made), the number of boards, the fab's order number and what was chosen on its form. What a
/// board of the run is made of is known from here years after, when it is made again or fails.
pub fn run_record(r: &Ran) -> Result<Json, String> {
    let fab = crate::fabs::load(r.fab).map_err(|e| format!("--fab: {e}"))?;
    if r.boards.is_nan() || r.boards < 1.0 {
        return Err("--boards N: how many boards were ordered".into());
    }
    let mut st = fab.stackup(&r.want)?;
    st.set("fab", fab.id.as_str().into());
    let today = now_iso();
    let on = date(r.on, &today)?;
    let mut run = Json::obj(vec![("on", on.into()), ("fab", fab.id.as_str().into()), ("boards", r.boards.into()), ("layers", num(&st, "layers").into()), ("thickness", num(&st, "thickness").into()), ("stackup", st)]);
    if !r.options.is_empty() {
        run.set("options", Json::obj(r.options.iter().map(|(k, v)| (k.as_str(), Json::from(v.as_str()))).collect()));
    }
    if let Some(o) = r.order.filter(|o| !o.trim().is_empty()) {
        run.set("order", o.trim().into());
    }
    if let Some(n) = r.note {
        run.set("note", n.into());
    }
    run.set("at", today.into());
    Ok(run)
}

/// Keep a run with its product, under the product's revision of the day.
pub fn add_run(cat: &Catalog, id: &str, run: Json) -> Result<Json, String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let mut run = run;
    run.set("rev", text(p, "rev").into());
    let mut runs: Vec<Json> = p.get("runs").map(|q| q.as_arr().to_vec()).unwrap_or_default();
    runs.push(run.clone());
    p.set("runs", Json::Arr(runs));
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid}: a run of {} boards at {} ({})", num(&run, "boards"), text(&run, "fab"), run.path(&["stackup", "name"]).and_then(|n| n.as_str()).unwrap_or("")))?;
    Ok(run)
}

/// The runs kept, each with its product's id and its number among that product's runs, the oldest
/// first; of one product when named.
pub fn runs(cat: &Catalog, id: Option<&str>) -> Vec<(String, usize, Json)> {
    let mut v: Vec<(String, usize, Json)> = load(cat)
        .iter()
        .filter(|p| id.is_none_or(|i| text(p, "id").eq_ignore_ascii_case(i)))
        .flat_map(|p| p.get("runs").map(|q| q.as_arr().to_vec()).unwrap_or_default().into_iter().enumerate().map(|(n, q)| (text(p, "id"), n + 1, q)).collect::<Vec<_>>())
        .collect();
    v.sort_by_key(|(_, _, q)| (text(q, "on"), text(q, "at")));
    v
}

/// Take the product's run number `n` away: one written down wrong.
pub fn remove_run(cat: &Catalog, id: &str, n: usize) -> Result<Json, String> {
    let mut all = load(cat);
    let p = find_mut(&mut all, id)?;
    let mut runs: Vec<Json> = p.get("runs").map(|q| q.as_arr().to_vec()).unwrap_or_default();
    if n == 0 || n > runs.len() {
        return Err(format!("{} has {} run(s), no number {n}: sourcecraft product runs {}", text(p, "id"), runs.len(), text(p, "id")));
    }
    let gone = runs.remove(n - 1);
    p.set("runs", Json::Arr(runs));
    let pid = text(p, "id");
    save(cat, &all)?;
    cat.commit(&format!("Product {pid}: the run of {} boards at {} taken away", num(&gone, "boards"), text(&gone, "fab")))?;
    Ok(gone)
}

/// One warning of the watch.
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    /// bad (a product cannot be built), warn (act soon), info (good to know).
    pub level: &'static str,
    pub part: String,
    pub what: String,
    /// The products in pilot or prod (or dev, said so) and projects that use the part.
    pub used_by: Vec<String>,
    /// What the warning calls for beyond buying: `revision` when only a new revision of the
    /// board helps (the part is gone and what could take its place does not fit the board).
    pub flag: &'static str,
    /// Days of slack: when the stock is gone (or comes back) against the order day. Negative is
    /// too late. The watch puts the least slack first within a level.
    pub slack: Option<f64>,
}

impl Warning {
    pub fn to_json(&self) -> Json {
        let mut j = Json::obj(vec![("level", self.level.into()), ("part", self.part.as_str().into()), ("what", self.what.as_str().into()), ("used_by", Json::Arr(self.used_by.iter().map(|u| u.as_str().into()).collect()))]);
        if !self.flag.is_empty() {
            j.set("flag", self.flag.into());
        }
        if let Some(d) = self.slack {
            j.set("slack_days", d.round().into());
        }
        j
    }
}


/// The parts at risk: those of products in pilot or prod first, then those in dev, then what the
/// projects need and the preferred parts. The worst first.
pub fn watch(cat: &Catalog, facts: &[Json]) -> Vec<Warning> {
    let parts = cat.parts();
    let products = load(cat);
    let (needs, orders) = catalog::needs_of(cat);
    let closed: Vec<String> = orders.iter().filter(|o| matches!(text(o, "state").to_lowercase().as_str(), "received" | "saatu" | "cancelled" | "peruttu")).map(|o| text(o, "id")).collect();
    // Per part: who uses it, and a year of building.
    #[derive(Default)]
    struct Use {
        live: Vec<String>,
        dev: Vec<String>,
        projects: Vec<String>,
        year: f64,
        need: f64,
        /// A product that uses it has its board already (any state after poc): what is fitted
        /// must fit that board.
        board: bool,
    }
    let mut uses: BTreeMap<String, Use> = BTreeMap::new();
    let mut out: Vec<Warning> = Vec::new();
    let orders_need = order_needs(cat);
    let histories = cat.histories();
    let today = crate::trend::day_of(&now_iso()).unwrap_or(0.0);
    for p in &products {
        let state = text(p, "state");
        if state == "obsolete" {
            continue;
        }
        let pid = text(p, "id");
        for l in p.get("bom").map(|b| b.as_arr()).unwrap_or(&[]) {
            let part = text(l, "part");
            if part.is_empty() {
                if !early(&state) {
                    out.push(Warning { level: "warn", part: String::new(), what: format!("{} {} ({}) has no number to buy by", text(l, "value"), text(l, "footprint"), text(l, "refs")), used_by: vec![format!("{pid} ({state})")], flag: "", slack: None });
                }
                continue;
            }
            let u = uses.entry(part).or_default();
            u.board |= state != "poc";
            if early(&state) {
                u.dev.push(format!("{pid} ({state})"));
            } else {
                u.live.push(format!("{pid} ({state})"));
                u.year += num(l, "qty") * num(p, "build");
            }
        }
    }
    for n in &needs {
        if closed.contains(&text(n, "order")) || text(n, "part").is_empty() {
            continue;
        }
        let u = uses.entry(text(n, "part")).or_default();
        u.projects.push(text(n, "project"));
        u.need += num(n, "qty");
    }
    for p in &parts {
        let id = text(p, "id");
        let preferred = p.get("preferred").and_then(|v| v.as_bool()).unwrap_or(false);
        // An offer for another maker's part of the same number: bought by its code, the board gets that one.
        let maker = text(p, "maker");
        for s in p.get("sources").map(|s| s.as_arr()).unwrap_or(&[]).iter().filter(|s| crate::makers::differ(&text(s, "maker"), &maker)) {
            let by = uses.get(&id).map(|u| u.live.iter().chain(&u.dev).chain(&u.projects).cloned().collect()).unwrap_or_default();
            let level = if preferred || uses.contains_key(&id) { "warn" } else { "info" };
            out.push(Warning { level, part: id.clone(), what: format!("{} {} is {}'s part of this number, not {maker}'s", text(s, "seller"), text(s, "code"), text(s, "maker")), used_by: by, flag: "maker", slack: None });
        }
        let Some(u) = uses.get(&id) else {
            if !preferred {
                continue;
            }
            if let Some(level) = crate::preferred::life_level(&text(p, "lifecycle")) {
                out.push(Warning { level, part: id.clone(), what: format!("preferred, but {}", text(p, "lifecycle")), used_by: vec![], flag: "", slack: None });
            }
            continue;
        };
        let live = !u.live.is_empty();
        let mut by: Vec<String> = u.live.clone();
        by.extend(u.dev.iter().cloned());
        let mut projects = u.projects.clone();
        projects.sort();
        projects.dedup();
        by.extend(projects);
        // In dev a lost part is a redesign, not a stop: one step milder.
        let soften = |l: &'static str| if live { l } else if l == "bad" { "warn" } else { "info" };
        let mut flagged = |level: &'static str, what: String, flag: &'static str, slack: Option<f64>| out.push(Warning { level, part: id.clone(), what, used_by: by.clone(), flag, slack });
        macro_rules! warn {
            ($level:expr, $what:expr) => {
                flagged($level, $what, "", None)
            };
        }
        let fact = crate::preferred::fact_of(p, facts);
        let life = crate::preferred::lifecycle(p, fact);
        // Going out of production by the sellers' word, or likely soon by the other signs.
        let est = crate::life::estimate(p, fact);
        let going_out = match crate::preferred::life_level(&life) {
            Some(level) => Some((level, life.clone())),
            None if est.risk == "high" => Some(("warn", format!("end of life likely soon ({})", est.why.join("; ")))),
            None => None,
        };
        if let Some((level, life)) = going_out {
            // Going out of production: what may take its place, or a call to find one now.
            let stand = crate::preferred::standing(p, &parts);
            let fits = stand.iter().find(|(a, n)| crate::preferred::fits_board(&a.kind) && n.unwrap_or(0.0) > 0.0);
            let other = stand.iter().find(|(a, n)| !crate::preferred::fits_board(&a.kind) && n.unwrap_or(0.0) > 0.0);
            match (fits, other) {
                (Some((a, _)), _) => warn!(soften(level), format!("{life}; {} ({}) may take its place", a.mpn, if a.kind.is_empty() { "alternate" } else { &a.kind })),
                (None, Some((a, _))) if u.board => flagged(soften(level), format!("{life}; only {} ({}) is in stock and it does not fit the board: find one that fits, or a new revision", a.mpn, a.kind), "find-alternate", None),
                (None, Some((a, _))) => warn!(soften(level), format!("{life}; {} ({}) is in stock, and the board can still change", a.mpn, a.kind)),
                (None, None) => flagged(soften(level), format!("{life}; no alternate in stock is recorded: find one now"), "find-alternate", None),
            }
        }
        // Compliance: not RoHS, RoHS by an exemption that ends, REACH, PFAS. In dev one step milder.
        for f in crate::life::compliance(p) {
            let flag = if f.what.starts_with("RoHS by exemption") { "rohs-exemption" } else { "compliance" };
            flagged(soften(f.level), f.what, flag, f.days.map(|d| d as f64));
        }
        // What the sellers and makers gave notice of in the last month.
        for n in p.get("notices").map(|l| l.as_arr()).unwrap_or(&[]) {
            if crate::time::days_until(text(n, "at").get(..10).unwrap_or("")).is_some_and(|d| d as f64 >= -crate::settings::watch("notice_days")) && text(n, "kind") != "lifecycle" {
                warn!("info", format!("notice of {}: {}", text(n, "at").get(..10).unwrap_or(""), text(n, "what")));
            }
        }
        let sources = p.get("sources").map(|s| s.as_arr().to_vec()).unwrap_or_default();
        // The seller's last day to order, the earliest one still ahead: half a year or less is a stop
        // for a product built for someone.
        if let Some((d, left)) = sources.iter().filter_map(|s| { let d = text(s, "last_buy"); crate::time::days_until(&d).filter(|&n| n >= 0).map(|n| (d, n)) }).min_by_key(|x| x.1) {
            warn!(soften(if left <= 183 { "bad" } else { "warn" }), format!("last-time buy by {d}, {left} days left"));
        }
        let stock: f64 = sources.iter().map(|s| num(s, "stock")).sum();
        let stocked = sources.iter().filter(|s| num(s, "stock") > 0.0).count();
        let alternates = crate::preferred::has_drop_in(p);
        if sources.is_empty() {
            warn!(soften("warn"), "no seller known".into());
        } else if stock <= 0.0 {
            // What could take its place, and whether that fits the board as it is.
            let stand = crate::preferred::standing(p, &parts);
            let has = |fits: bool| stand.iter().find(|(a, n)| crate::preferred::fits_board(&a.kind) == fits && n.unwrap_or(0.0) > 0.0).map(|(a, _)| a.clone());
            let named = |a: &crate::preferred::Alternate| format!("{} ({})", a.mpn, if a.kind.is_empty() { "alternate" } else { &a.kind });
            // A coming order says the same with its day and its need; the new revision stays said.
            let ordered = orders_need.contains_key(&id);
            if ordered && has(false).is_none() || ordered && has(true).is_some() {
            } else if let Some(a) = has(true) {
                let c = a.conditions();
                // One that is not the same calls for a decision whatever the product's state.
                let level = if a.kind == "pin-compatible" { "warn" } else { soften("warn") };
                warn!(level, format!("no seller has any; {} is in stock{}", named(&a), if c.is_empty() { String::new() } else { format!(": {c}") }));
            } else if let Some(a) = has(false) {
                if u.board {
                    flagged(soften("bad"), format!("no seller has any and nothing that fits the board: a new revision is needed to fit {}", named(&a)), "revision", None);
                } else {
                    warn!(soften("bad"), format!("no seller has any; {} is in stock, and the board can still change", named(&a)));
                }
            } else if stand.is_empty() {
                warn!(soften("bad"), "no seller has any".into());
            } else {
                warn!(soften("bad"), format!("no seller has any, nor any of its alternate{}", if stand.len() == 1 { "" } else { "s" }));
            }
        } else if u.year > 0.0 && stock < u.year {
            warn!("warn", format!("sellers have {stock}, a year of building needs {}", u.year));
        }
        if live && stocked == 1 && !alternates {
            warn!("warn", "single source, no approved alternate".into());
        }
        let shelf = cat.on_shelf(&id);
        if u.need > shelf {
            let short = u.need - shelf;
            warn!(if stock >= short { "warn" } else { "bad" }, format!("short {short} on the shelf for {}{}", u.projects.join(", "), if stock >= short { "" } else { ", no seller has them" }));
        }
        // The coming order: the shelf, the sellers now and on the order day at the rate they go.
        let g = going(p, histories.get(&id).map(|h| h.as_slice()).unwrap_or(&[]), today);
        if let Some(need) = orders_need.get(&id) {
            // An alternate is measured as the part is: what its sellers will have on the order day.
            let fits: Vec<(crate::preferred::Alternate, Option<f64>)> = crate::preferred::standing(p, &parts)
                .into_iter()
                .map(|(a, n)| {
                    let then = parts.iter().find(|x| !a.part.is_empty() && text(x, "id") == a.part).map(|x| {
                        going(x, histories.get(&a.part).map(|h| h.as_slice()).unwrap_or(&[]), today).iter().map(|g| g.on_day(need.days as f64)).fold(0.0, f64::max)
                    });
                    (a, then.or(n))
                })
                .collect();
            for (level, what, slack) in order_warnings(&id, need, shelf, &g, &fits) {
                flagged(level, what, "", slack);
            }
        } else {
            // No order: every seller that has some is going, and the last of them is gone within a month.
            let outs: Option<Vec<(&Going, f64)>> = g.iter().filter(|x| x.stock > 0.0).map(|x| x.gone_in().map(|d| (x, d))).collect();
            if let Some((s, d)) = outs.unwrap_or_default().into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
                if d <= crate::settings::watch("out_soon_days") {
                    flagged(soften("warn"), format!("at the rate it goes, every seller is out in {} ({} the last)", about_days(d), s.seller), "", Some(d));
                }
            }
        }
        // A generic part (a 10 kΩ 0603 resistor, any approved maker) has no datasheet of its own.
        let generic = p.get("generic").and_then(|v| v.as_bool()).unwrap_or(false);
        if live && fact.is_none() && !generic && !text(p, "mpn").is_empty() {
            warn!("info", "not checked against its datasheet (no public facts)".into());
        }
    }
    let rank = |l: &str| match l {
        "bad" => 0,
        "warn" => 1,
        _ => 2,
    };
    let slack = |w: &Warning| w.slack.unwrap_or(f64::MAX);
    // A part whose footprint, model or symbol changed after the board took it: checked on the
    // board's next revision (its new bill takes the part as it is then).
    for (prod, part, used, now, what) in behind(cat) {
        out.push(Warning { level: "info", part, what: format!("{prod} uses rev {used} of it, it is at rev {now} ({what}): check it on the board's next revision"), used_by: vec![prod], flag: "library", slack: None });
    }
    // Where the board's own drawing and its bill differ (sourcecraft cad take --project).
    for prod in load(cat).iter().filter(|p| active(p)) {
        for d in prod.get("board").and_then(|b| b.get("differs")).map(|d| d.as_arr().to_vec()).unwrap_or_default() {
            out.push(Warning { level: "warn", part: text(&d, "part"), what: format!("{}: take the bill anew from the board", text(&d, "what")), used_by: vec![text(prod, "id")], flag: "board", slack: None });
        }
    }
    // Parts at risk before any seller is out: the candidates found to take their place, or a call to look.
    for (p, why) in at_risk(cat, facts, false) {
        let id = text(&p, "id");
        let list = p.get("candidates").and_then(|c| c.get("list")).map(|l| l.as_arr().to_vec());
        let what = match list {
            None => format!("at risk ({}): look for candidates, sourcecraft candidates find {id}", why.join("; ")),
            Some(l) if l.is_empty() => format!("at risk ({}): DigiKey has nothing in stock doing its job, search by hand", why.join("; ")),
            Some(l) => format!(
                "at risk ({}): {} candidate{} kept, {}: sourcecraft candidates {id}",
                why.join("; "),
                l.len(),
                if l.len() == 1 { "" } else { "s" },
                l.iter().take(3).map(|c| format!("{} ({}?)", text(c, "mpn"), text(c, "kind"))).collect::<Vec<_>>().join(", ")
            ),
        };
        out.push(Warning { level: "info", part: id, what, used_by: vec![], flag: "candidates", slack: None });
    }
    out.sort_by(|a, b| rank(a.level).cmp(&rank(b.level)).then(slack(a).total_cmp(&slack(b))).then(b.used_by.iter().any(|u| u.contains("(prod)")).cmp(&a.used_by.iter().any(|u| u.contains("(prod)")))).then(a.part.cmp(&b.part)));
    out
}

/// The watch kept in the catalogue (`watch.json`): the warnings that are new since the last time,
/// and those that went away.
/// The lines of products whose part has a newer revision than the board was made with: the
/// footprint, model or symbol changed after it. [(product, part, used, now, what changed)].
/// Whether what a board took of a part at revision `used` has changed since: a footprint or symbol
/// it had is another now, or at another revision. One added where there was none is not a change
/// to the board. A revision kept without the document's own counts as its first.
fn changed_since(part: &Json, used: f64) -> bool {
    let revs = part.get("revs").map(|r| r.as_arr().to_vec()).unwrap_or_default();
    let (Some(then), Some(now)) = (revs.iter().rfind(|x| num(x, "rev") <= used), revs.last()) else { return true };
    ["footprint", "symbol"].iter().any(|k| {
        let was = text(then, k);
        !was.is_empty() && (was != text(now, k) || num(then, &format!("{k}_rev")).max(1.0) != num(now, &format!("{k}_rev")).max(1.0))
    })
}

pub fn behind(cat: &Catalog) -> Vec<(String, String, f64, f64, String)> {
    let parts: std::collections::HashMap<String, Json> = cat.parts().into_iter().map(|p| (text(&p, "id"), p)).collect();
    let mut out = Vec::new();
    for pr in load(cat).iter().filter(|p| active(p)) {
        for l in pr.get("bom").map(|b| b.as_arr()).unwrap_or(&[]) {
            let Some(part) = parts.get(&text(l, "part")) else { continue };
            let (used, now) = (num(l, "part_rev"), num(part, "rev"));
            if used > 0.0 && now > used && changed_since(part, used) {
                let what: Vec<String> = part.get("revs").map(|r| r.as_arr().iter().filter(|x| num(x, "rev") > used).map(|x| text(x, "what")).collect()).unwrap_or_default();
                out.push((text(pr, "id"), text(part, "id"), used, now, what.join("; ")));
            }
        }
    }
    out
}

/// A board's lines that name no revision of their part take the part's revision now: the library
/// the catalogue first kept is the one the board was made with. Returns how many lines.
pub fn note_part_revs(cat: &Catalog) -> Result<usize, String> {
    let revs: std::collections::HashMap<String, f64> = cat.parts().into_iter().map(|p| (text(&p, "id"), num(&p, "rev"))).filter(|x| x.1 > 0.0).collect();
    let mut all = load(cat);
    let mut n = 0;
    for p in all.iter_mut() {
        let Some(mut bom) = p.get("bom").map(|b| b.as_arr().to_vec()) else { continue };
        let mut changed = false;
        for l in bom.iter_mut() {
            if let Some(r) = revs.get(&text(l, "part")).filter(|_| num(l, "part_rev") == 0.0) {
                l.set("part_rev", (*r).into());
                changed = true;
                n += 1;
            }
        }
        if changed {
            p.set("bom", Json::Arr(bom));
        }
    }
    if n > 0 {
        save(cat, &all)?;
    }
    Ok(n)
}

pub fn keep_watch(cat: &Catalog, now: &[Warning]) -> Result<(Vec<Warning>, Vec<String>), String> {
    let key = |part: &str, what: &str| format!("{part}: {what}");
    let before: Vec<String> = cat
        .doc("watch")
        .and_then(|j| j.get("warnings").map(|w| w.as_arr().iter().map(|w| key(&text(w, "part"), &text(w, "what"))).collect()))
        .unwrap_or_default();
    let new: Vec<Warning> = now.iter().filter(|w| !before.contains(&key(&w.part, &w.what))).cloned().collect();
    let keys: Vec<String> = now.iter().map(|w| key(&w.part, &w.what)).collect();
    let gone: Vec<String> = before.into_iter().filter(|b| !keys.contains(b)).collect();
    cat.put_doc("watch", &Json::obj(vec![("at", now_iso().into()), ("warnings", Json::Arr(now.iter().map(|w| w.to_json()).collect()))]))?;
    cat.commit(&format!("Watch: {} warnings, {} new, {} gone", now.len(), new.len(), gone.len()))?;
    Ok((new, gone))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quote_is_kept_with_what_was_asked_and_what_it_cost() {
        let asked = Json::parse(r#"{"board":"node.kicad_pcb","boards":5,"figures":{"width":40,"height":320,"layers":4,"smd_joints":216,"kinds":27},"parts":{"basic_kinds":1,"extended_kinds":23}}"#).unwrap();
        let lines = vec![("board".to_string(), 30.0), ("assembly".to_string(), 80.5), ("parts".to_string(), 96.2)];
        let options = [("finish".to_string(), "enig".to_string())];
        let said = Quoted { fab: " JLCPCB ", total: 230.0, currency: "USD", lines: &lines, options: &options, note: Some("first try"), on: Some("2026-12-07") };
        let q = quote_record(&asked, &said).unwrap();
        assert_eq!(q.path(&["options", "finish"]).and_then(|v| v.as_str()), Some("enig"));
        assert_eq!((text(&q, "fab").as_str(), num(&q, "boards"), num(&q, "a_board"), text(&q, "on").as_str()), ("jlcpcb", 5.0, 46.0, "2026-12-07"));
        assert_eq!(q.path(&["figures", "smd_joints"]).and_then(|v| v.as_f64()), Some(216.0));
        assert_eq!(q.path(&["lines", "assembly"]).and_then(|v| v.as_f64()), Some(80.5));
        assert_eq!(q.path(&["parts", "extended_kinds"]).and_then(|v| v.as_f64()), Some(23.0));
        // Not a quote: no figures, no price, no fab, a date that is none.
        let plain = Quoted { fab: "jlcpcb", total: 10.0, currency: "USD", lines: &[], options: &[], note: None, on: None };
        assert!(quote_record(&Json::parse(r#"{"lines":[]}"#).unwrap(), &plain).unwrap_err().contains("pcbcraft quote"));
        assert!(quote_record(&asked, &Quoted { total: 0.0, ..plain }).is_err());
        assert!(quote_record(&asked, &Quoted { fab: "", ..plain }).is_err());
        assert!(quote_record(&asked, &Quoted { on: Some("7.12.2026"), ..plain }).is_err());
    }

    #[test]
    fn a_run_keeps_the_build_up_as_the_fab_had_it() {
        use crate::fabs::Want;
        let options = [("finish".to_string(), "enig".to_string())];
        let want = Want { layers: Some(4), thickness: Some(1.6), outer_oz: Some(1.0), inner_oz: Some(0.5), ..Default::default() };
        let r = Ran { fab: "JLCPCB", want, boards: 50.0, options: &options, order: Some(" Y12-345 "), note: None, on: Some("2026-12-09") };
        let run = run_record(&r).unwrap();
        assert_eq!((text(&run, "fab").as_str(), num(&run, "layers"), num(&run, "thickness"), text(&run, "order").as_str()), ("jlcpcb", 4.0, 1.6, "Y12-345"));
        assert_eq!(run.path(&["stackup", "template"]).and_then(|v| v.as_str()), Some("JLC04161H-7628"));
        assert_eq!(run.path(&["stackup", "stack"]).map(|s| s.as_arr().len()), Some(7));
        assert!(run_record(&Ran { fab: "nofab", ..r }).unwrap_err().contains("no fab"));
        assert!(run_record(&Ran { boards: 0.0, ..r }).is_err());
        assert!(run_record(&Ran { want: Want { layers: Some(4), ..Default::default() }, ..r }).unwrap_err().contains("say which"));
        // A named build-up says its own layers and thickness.
        let named = run_record(&Ran { want: Want { name: Some("JLC06161H-1080"), ..Default::default() }, ..r }).unwrap();
        assert_eq!((num(&named, "layers"), num(&named, "thickness")), (6.0, 1.6));
    }

    #[test]
    fn a_quote_kept_with_the_fab_as_maker_reads_as_the_fabs() {
        let mut p = Json::parse(r#"{"id":"x","quotes":[{"maker":"jlcpcb","boards":5},{"fab":"jlcpcb","boards":2}]}"#).unwrap();
        renamed_fab(&mut p);
        let q = p.get("quotes").unwrap().as_arr();
        assert!(q.iter().all(|q| text(q, "fab") == "jlcpcb" && q.get("maker").is_none()));
    }

    #[test]
    fn a_sellers_code_left_from_another_part_is_not_taken_for_the_lines_part() {
        let part = |id: &str, mpn: &str, code: &str| Json::parse(&format!(r#"{{"id":"{id}","mpn":"{mpn}","alternates":[{{"mpn":"{mpn}-ALT","kind":"drop-in"}}],"sources":[{{"seller":"jlcpcb","code":"{code}"}}]}}"#)).unwrap();
        let parts = vec![part("P0001", "RES-0402-4K7", "C1"), part("P0002", "RES-0603-4K7", "C2")];
        // What the seller has under each code.
        let ask = |seller: &str, code: &str| match (seller, code) {
            ("mouser", _) => Err("not a seller that can be asked".to_string()),
            (_, "C3") => Ok(Some("RES 0603-4K7".to_string())),
            (_, "C4") => Ok(Some("RES-0603-4K7-ALT".to_string())),
            (_, "C5") => Ok(Some("CAP-0603-100N".to_string())),
            (_, "C7") => Err("no network".to_string()),
            _ => Ok(None),
        };
        let why = |mpn: &str, code: &str, seller: &str| code_misfit(&parts, mpn, code, seller, &ask);
        // The part's own code, another code of the same number.
        assert_eq!((why("RES-0603-4K7", "C2", "jlcpcb"), why("RES-0603-4K7", "C3", "jlcpcb")), (None, None));
        // A code of its alternate is the alternate's: that is a part of its own.
        assert_eq!(why("RES-0603-4K7", "C4", "jlcpcb").as_deref(), Some("is RES-0603-4K7-ALT at jlcpcb"));
        // The code of the part that was on the board before, a code of something else, one nobody has.
        assert_eq!(why("RES-0603-4K7", "C1", "jlcpcb").as_deref(), Some("is P0001 RES-0402-4K7 in the catalogue"));
        assert_eq!(why("RES-0603-4K7", "C5", "jlcpcb").as_deref(), Some("is CAP-0603-100N at jlcpcb"));
        assert_eq!(why("NEW-PART", "C6", "jlcpcb").as_deref(), Some("is not a code jlcpcb has"));
        assert!(why("NEW-PART", "C7", "jlcpcb").unwrap().starts_with("could not be checked"));
        // A seller that is only recorded keeps its code.
        assert_eq!(why("NEW-PART", "123-456", "mouser"), None);
    }

    #[test]
    fn the_parts_of_active_products_are_told_from_the_rest() {
        let products = r#"{"products":[{"id":"now","state":"poc","bom":[{"part":"P0001","qty":1},{"part":"","value":"10k"}]},
                                        {"id":"aside","state":"dev","hold":true,"bom":[{"part":"P0002","qty":1}]},
                                        {"id":"gone","state":"obsolete","bom":[{"part":"P0003","qty":1}]}]}"#;
        let cat = cat_with(&[r#"{"id":"P0001","mpn":"A","alternates":[{"part":"P0009","mpn":"A2","kind":"pin-compatible","differs":"slower"}]}"#, r#"{"id":"P0009","mpn":"A2"}"#], products, r#"{"needs":[]}"#);
        // A change of a product is a commit of the catalogue's repository.
        for args in [vec!["init", "-q"], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
            let _ = std::process::Command::new("git").arg("-C").arg(&cat.dir).args(&args).output();
        }
        // A part's alternates are followed with it.
        let mut active: Vec<String> = active_parts(&cat).unwrap().into_iter().collect();
        active.sort();
        assert_eq!(active, vec!["P0001".to_string(), "P0009".to_string()]);
        // Taken up again, its parts are asked about; a catalogue without products tells no part from another.
        assert!(set_hold(&cat, "aside", false).unwrap() && !set_hold(&cat, "aside", false).unwrap());
        assert!(active_parts(&cat).unwrap().contains("P0002"));
        assert!(set_hold(&cat, "now", true).unwrap() && !active_parts(&cat).unwrap().contains("P0001"));
        std::fs::write(cat.dir.join("products.json"), r#"{"products":[]}"#).unwrap();
        assert!(active_parts(&cat).is_none());
    }

    #[test]
    fn a_products_cost_is_noted_when_a_price_or_its_bill_changes() {
        let products = r#"{"products":[{"id":"b","state":"prod","build":10,"bom":[{"part":"P0001","qty":2},{"part":"P0002","qty":1}]}]}"#;
        let a = |p: f64| format!(r#"{{"id":"P0001","sources":[{{"seller":"digikey","stock":100,"currency":"USD","breaks":[[1,{p}],[10,0.5]]}},{{"seller":"mouser","stock":100,"currency":"EUR","breaks":[[1,0.6]]}}]}}"#);
        let cat = cat_with(&[&a(1.0), r#"{"id":"P0002","sources":[]}"#], products, r#"{"needs":[]}"#);
        std::fs::write(cat.dir.join("catalogue.json"), r#"{"currency":"EUR","rates":{"USD":0.9}}"#).unwrap();
        let costs = || load(&cat)[0].get("costs").map(|c| c.as_arr().to_vec()).unwrap_or_default();
        // 20 pieces for the year's boards: 0.5 USD is 0.45 EUR, cheaper than 0.6 EUR; P0002 has no offer.
        assert_eq!(note_costs(&cat).unwrap(), 1);
        let c = costs();
        assert_eq!((num(&c[0], "v"), num(&c[0], "missing"), text(&c[0], "why"), text(&c[0], "currency")), (0.9, 1.0, "first".to_string(), "EUR".to_string()));
        // Nothing moved: no point.
        assert_eq!(note_costs(&cat).unwrap(), 0);
        // A price at the quantity bought moves.
        std::fs::write(cat.dir.join("parts/P0001.json"), a(1.0).replace("[10,0.5]", "[10,0.4]")).unwrap();
        note_costs(&cat).unwrap();
        assert_eq!((num(&costs()[1], "v"), text(&costs()[1], "why")), (0.72, "prices".to_string()));
        // A line goes from the bill.
        let kept = costs();
        std::fs::write(cat.dir.join("products.json"), products.replace(r#",{"part":"P0002","qty":1}"#, "")).unwrap();
        let mut all = load(&cat);
        all[0].set("costs", Json::Arr(kept));
        save(&cat, &all).unwrap();
        note_costs(&cat).unwrap();
        assert_eq!((costs().len(), text(&costs()[2], "why"), num(&costs()[2], "missing")), (3, "bill".to_string(), 0.0));
    }

    #[test]
    fn a_board_made_with_an_older_revision_of_a_part_is_told_to_check_it() {
        let products = r#"{"products":[{"id":"b","state":"prod","bom":[{"part":"P0001","qty":1,"part_rev":1},{"part":"P0002","qty":1},{"part":"P0003","qty":1,"part_rev":1}]}]}"#;
        let cat = cat_with(
            &[
                r#"{"id":"P0001","rev":2,"revs":[{"rev":1,"footprint":"A","what":"footprint A"},{"rev":2,"footprint":"B","what":"footprint B"}]}"#,
                r#"{"id":"P0002","rev":1}"#,
                // A symbol added where there was none changes nothing the board took.
                r#"{"id":"P0003","rev":2,"revs":[{"rev":1,"footprint":"A","what":"footprint A"},{"rev":2,"footprint":"A","footprint_rev":1,"symbol":"S","symbol_rev":1,"what":"symbol S"}]}"#,
            ],
            products,
            r#"{"needs":[]}"#,
        );
        let b = behind(&cat);
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].1.as_str(), b[0].2, b[0].3, b[0].4.as_str()), ("P0001", 1.0, 2.0, "footprint B"));
        // A line that names no revision takes the part's own.
        assert_eq!(note_part_revs(&cat).unwrap(), 1);
        assert_eq!(num(&load(&cat)[0].get("bom").unwrap().as_arr()[1], "part_rev"), 1.0);
    }

    fn cat_with(parts: &[&str], products: &str, needs: &str) -> Catalog {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("sourcecraft-products-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("parts")).unwrap();
        for p in parts {
            let j = Json::parse(p).unwrap();
            std::fs::write(dir.join("parts").join(format!("{}.json", text(&j, "id"))), p).unwrap();
        }
        std::fs::write(dir.join("products.json"), products).unwrap();
        std::fs::write(dir.join("needs.json"), needs).unwrap();
        std::fs::write(dir.join("stock.json"), r#"{"lots":[]}"#).unwrap();
        Catalog { org: "t".into(), dir }
    }

    #[test]
    fn a_part_that_is_gone_is_measured_against_what_may_take_its_place() {
        let none = r#""sources":[{"seller":"jlcpcb","code":"x","stock":0}]"#;
        let c = cat_with(
            &[
                &format!(r#"{{"id":"P0001","mpn":"GONE1","lifecycle":"Active",{none},"alternates":[{{"part":"P0006","mpn":"OTHER","kind":"functional"}},{{"part":"P0005","mpn":"FITS","kind":"pin-compatible","differs":"16-bit (was 20)","needs":["firmware"]}}]}}"#),
                &format!(r#"{{"id":"P0002","mpn":"GONE2","lifecycle":"Active",{none},"alternates":[{{"part":"P0006","mpn":"OTHER","kind":"functional"}},{{"part":"P0007","mpn":"EMPTY","kind":"drop-in"}}]}}"#),
                &format!(r#"{{"id":"P0003","mpn":"GONE3","lifecycle":"Active",{none},"alternates":[{{"part":"P0006","mpn":"OTHER","kind":"functional"}}]}}"#),
                &format!(r#"{{"id":"P0004","mpn":"GONE4","lifecycle":"Active",{none},"alternates":[{{"part":"P0007","mpn":"EMPTY","kind":"drop-in"}}]}}"#),
                r#"{"id":"P0005","mpn":"FITS","lifecycle":"Active","sources":[{"seller":"jlcpcb","code":"f","stock":9798}]}"#,
                r#"{"id":"P0006","mpn":"OTHER","lifecycle":"Active","sources":[{"seller":"digikey","code":"o","stock":500}]}"#,
                r#"{"id":"P0007","mpn":"EMPTY","lifecycle":"Active","sources":[{"seller":"digikey","code":"e","stock":0}]}"#,
            ],
            r#"{"products":[{"id":"node","state":"prod","build":0,"bom":[{"part":"P0001","qty":1},{"part":"P0002","qty":1},{"part":"P0004","qty":1}]},
                           {"id":"idea","state":"poc","build":0,"bom":[{"part":"P0003","qty":1}]}]}"#,
            r#"{"needs":[],"orders":[]}"#,
        );
        let w = watch(&c, &[]);
        let of = |id: &str| w.iter().find(|w| w.part == id && w.what.starts_with("no seller")).map(|w| (w.level, w.what.as_str(), w.flag)).unwrap();
        // One that fits the board is in stock: the product can be built, on its conditions.
        assert_eq!(of("P0001"), ("warn", "no seller has any; FITS (pin-compatible) is in stock: differs: 16-bit (was 20); needs firmware", ""));
        // Only one that does not fit: the board exists, so nothing but a new revision helps.
        assert_eq!(of("P0002"), ("bad", "no seller has any and nothing that fits the board: a new revision is needed to fit OTHER (functional)", "revision"));
        assert_eq!(w.iter().find(|x| x.flag == "revision").unwrap().to_json().get("flag").and_then(|f| f.as_str()), Some("revision"));
        // A proof of concept has no board yet: the functional one may be designed in.
        assert_eq!(of("P0003"), ("warn", "no seller has any; OTHER (functional) is in stock, and the board can still change", ""));
        assert_eq!(of("P0004"), ("bad", "no seller has any, nor any of its alternate", ""));
    }

    #[test]
    fn a_coming_order_is_measured_against_the_shelf_and_the_rate_the_sellers_go() {
        use std::time::{Duration, SystemTime};
        let at = |d: i64| crate::time::iso(if d >= 0 { SystemTime::now() + Duration::from_secs(d as u64 * 86400) } else { SystemTime::now() - Duration::from_secs((-d) as u64 * 86400) });
        let on = at(20)[..10].to_string();
        let src = |seller: &str, stock: f64, lead: f64| format!(r#"{{"seller":"{seller}","code":"{seller}-x","stock":{stock},"lead_days":{lead}}}"#);
        let part = |id: &str, sources: &[String]| format!(r#"{{"id":"{id}","mpn":"M{id}","lifecycle":"Active","sources":[{}]}}"#, sources.join(","));
        let c = cat_with(
            &[
                &part("P0001", &[src("jlcpcb", 500.0, 0.0), src("digikey", 0.0, 0.0)]),
                &part("P0002", &[src("jlcpcb", 0.0, 0.0), src("digikey", 0.0, 182.0)]),
                &part("P0003", &[src("jlcpcb", 150.0, 0.0), src("digikey", 20.0, 0.0)]),
                &part("P0004", &[src("jlcpcb", 10000.0, 0.0), src("digikey", 10000.0, 0.0)]),
                &part("P0005", &[src("jlcpcb", 10000.0, 0.0)]),
            ],
            &format!(r#"{{"products":[{{"id":"meter","state":"poc","build":0,"order":{{"on":"{on}","boards":100}},"bom":[{{"part":"P0001","qty":1}},{{"part":"P0002","qty":1}},{{"part":"P0003","qty":1}},{{"part":"P0004","qty":1}},{{"part":"P0005","qty":1}}]}}]}}"#),
            r#"{"needs":[],"orders":[]}"#,
        );
        // JLCPCB's stock of P0001 went from 900 to 500 in a day.
        std::fs::create_dir_all(c.dir.join("prices")).unwrap();
        std::fs::write(c.dir.join("prices/P0001.jsonl"), format!("{{\"at\":\"{}\",\"seller\":\"jlcpcb\",\"code\":\"jlcpcb-x\",\"stock\":900}}\n{{\"at\":\"{}\",\"seller\":\"jlcpcb\",\"code\":\"jlcpcb-x\",\"stock\":500}}\n", at(-1), at(0))).unwrap();
        // The shelf has 100 of P0005: the order is covered.
        std::fs::write(c.dir.join("stock.json"), r#"{"lots":[{"id":"L1","part":"P0005","qty":100,"left":100}]}"#).unwrap();
        let w = watch(&c, &[]);
        let of = |id: &str| w.iter().filter(|x| x.part == id && (x.what.contains("order of") || x.what.contains("thin:"))).map(|x| (x.level, x.what.clone())).collect::<Vec<_>>();
        let p1 = of("P0001");
        assert_eq!(p1.len(), 1, "{w:?}");
        assert_eq!(p1[0].0, "bad");
        assert!(p1[0].1.starts_with("at the rate it goes, jlcpcb is out of 100 in about a day, before the order of "), "{}", p1[0].1);
        let p2 = of("P0002");
        assert!(p2[0].0 == "bad" && p2[0].1.contains("the maker's lead of 182 days is past it"), "{p2:?}");
        let p3 = of("P0003");
        assert_eq!(p3.iter().map(|x| x.0).collect::<Vec<_>>(), vec!["warn", "warn"], "{p3:?}");
        assert!(p3[0].1.starts_with("only jlcpcb will have 100") && p3[1].1.starts_with("thin: 150 at jlcpcb for a need of 100"), "{p3:?}");
        assert!(of("P0004").is_empty(), "{:?}", of("P0004"));
        assert!(w.iter().any(|x| x.part == "P0005" && x.level == "info" && x.what.starts_with("the shelf covers the order of")), "{w:?}");
        // The least slack first: P0001 is gone 19 days before the order day, P0002 comes back half a
        // year after it, which is later but known; what is gone soonest before the day comes first.
        let bad: Vec<&str> = w.iter().filter(|x| x.level == "bad" && x.slack.is_some()).map(|x| x.part.as_str()).collect();
        assert_eq!(bad, vec!["P0001", "P0002"], "{w:?}");
        // At risk: the empty one, the fast one, and every part the order needs.
        for args in [vec!["init", "-q"], vec!["config", "user.email", "t@t"], vec!["config", "user.name", "t"]] {
            let _ = std::process::Command::new("git").arg("-C").arg(&c.dir).args(&args).output();
        }
        assert_eq!(risky(&c, 30.0).len(), 5);
        set_order(&c, "meter", None).unwrap();
        assert_eq!(risky(&c, 30.0), vec!["P0001".to_string(), "P0002".to_string()]);
        assert!(set_order(&c, "meter", Some(("15.1.2027", 5.0))).is_err());
    }

    #[test]
    fn the_watch_puts_what_stops_production_first() {
        let c = cat_with(
            &[
                r#"{"id":"P0001","mpn":"OLD1","lifecycle":"Obsolete","sources":[{"seller":"digikey","code":"a","stock":10}]}"#,
                r#"{"id":"P0002","mpn":"ONE","lifecycle":"Active","sources":[{"seller":"digikey","code":"b","stock":100}]}"#,
                r#"{"id":"P0003","mpn":"DEVONLY","lifecycle":"Obsolete","sources":[{"seller":"digikey","code":"c","stock":5}]}"#,
                r#"{"id":"P0004","mpn":"SHELFOLD","lifecycle":"Obsolete","sources":[]}"#,
                r#"{"id":"P0005","mpn":"OLD2","lifecycle":"Obsolete","sources":[{"seller":"digikey","code":"d","stock":10}],"alternates":[{"part":"P0002","mpn":"ONE","kind":"drop-in"}]}"#,
            ],
            r#"{"products":[{"id":"node","state":"prod","build":500,"bom":[{"part":"P0001","qty":1},{"part":"P0005","qty":1},{"part":"P0002","qty":2},{"part":"","value":"10k","footprint":"R_0603","refs":"R1"}]},
                           {"id":"next","state":"dev","build":0,"bom":[{"part":"P0003","qty":1}]}]}"#,
            r#"{"needs":[],"orders":[]}"#,
        );
        let w = watch(&c, &[]);
        let said: Vec<String> = w.iter().map(|w| format!("{} {} {}", w.level, w.part, w.what)).collect();
        assert_eq!(said[0], "bad P0001 Obsolete; no alternate in stock is recorded: find one now", "{said:?}");
        assert_eq!(w[0].flag, "find-alternate");
        assert!(said.iter().any(|s| s == "warn P0002 sellers have 100, a year of building needs 1000"), "{said:?}");
        assert!(said.iter().any(|s| s == "warn P0002 single source, no approved alternate"), "{said:?}");
        assert!(said.iter().any(|s| s.starts_with("warn  10k R_0603 (R1) has no number")), "{said:?}");
        assert!(said.iter().any(|s| s == "warn P0003 Obsolete; no alternate in stock is recorded: find one now"), "in dev one step milder: {said:?}");
        assert!(said.iter().any(|s| s == "bad P0005 Obsolete; ONE (drop-in) may take its place"), "{said:?}");
        assert!(!said.iter().any(|s| s.contains("P0004")), "nobody uses it: {said:?}");
        let (new, gone) = keep_watch(&c, &w).unwrap_or_else(|_| (w.clone(), vec![]));
        assert_eq!(new.len(), w.len());
        assert!(gone.is_empty());
        let _ = std::fs::remove_dir_all(&c.dir);
    }

    #[test]
    fn a_last_day_to_order_ahead_is_told_and_near_it_stops_production() {
        let soon = crate::time::iso(std::time::SystemTime::now() + std::time::Duration::from_secs(90 * 86400))[..10].to_string();
        let c = cat_with(
            &[
                &format!(r#"{{"id":"P0001","mpn":"LTB1","lifecycle":"Last Time Buy","sources":[{{"seller":"digikey","code":"a","stock":9000,"last_buy":"{soon}"}},{{"seller":"jlcpcb","code":"b","stock":9000}}]}}"#),
                r#"{"id":"P0002","mpn":"LTB2","lifecycle":"Active","sources":[{"seller":"digikey","code":"c","stock":9000,"last_buy":"2099-12-31"},{"seller":"jlcpcb","code":"d","stock":9000}]}"#,
                r#"{"id":"P0003","mpn":"GONE","lifecycle":"Active","sources":[{"seller":"digikey","code":"e","stock":9000,"last_buy":"2001-01-01"},{"seller":"jlcpcb","code":"f","stock":9000}]}"#,
            ],
            r#"{"products":[{"id":"node","state":"prod","build":10,"bom":[{"part":"P0001","qty":1},{"part":"P0002","qty":1},{"part":"P0003","qty":1}]}]}"#,
            r#"{"needs":[],"orders":[]}"#,
        );
        let said: Vec<String> = watch(&c, &[]).iter().map(|w| format!("{} {} {}", w.level, w.part, w.what)).collect();
        assert!(said.iter().any(|s| s.starts_with(&format!("bad P0001 last-time buy by {soon}, "))), "{said:?}");
        assert!(said.iter().any(|s| s.starts_with("warn P0002 last-time buy by 2099-12-31")), "{said:?}");
        assert!(!said.iter().any(|s| s.contains("P0003 last-time")), "a day passed is no warning of its own: {said:?}");
        let _ = std::fs::remove_dir_all(&c.dir);
    }
}
