// SPDX-License-Identifier: Apache-2.0
//! The web view: the catalogue, the shelf, the needs and the public facts as pages in a browser.
//! The pages are files of their own (`web/`, built into the command) that read one bundle,
//! `data/catalogue.json`. `sourcecraft serve` answers it from the catalogue on every request, on this
//! machine only; `sourcecraft web DIR` writes the pages and the bundle as plain files, for a demo or
//! any web server.

use crate::catalog::{self, text, Catalog};
use crate::facts;
use crate::json::Json;
use crate::time::now_iso;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;

/// The pages, by the path they are served at.
pub const FILES: &[(&str, &str, &str)] = &[
    ("index.html", "text/html; charset=utf-8", include_str!("../../web/index.html")),
    ("app.js", "text/javascript; charset=utf-8", include_str!("../../web/app.js")),
    ("style.css", "text/css; charset=utf-8", include_str!("../../web/style.css")),
    ("icon.svg", "image/svg+xml", include_str!("../../web/icon.svg")),
    // FormCraft's table library, fetched and checked by build.rs (web/formcraft.pin).
    ("formcraft-table.js", "text/javascript; charset=utf-8", include_str!(concat!(env!("OUT_DIR"), "/formcraft-table.js"))),
    ("formcraft-table.css", "text/css; charset=utf-8", include_str!(concat!(env!("OUT_DIR"), "/formcraft-table.css"))),
];

/// Everything the pages show, in one value. `demo` marks a made-up organisation.
pub fn bundle(cat: &Catalog, facts_dir: &Path, demo: bool) -> Json {
    let all_facts: Vec<Json> = facts::load(facts_dir).into_iter().filter_map(|(_, j)| j.ok()).collect();
    let watch = crate::products::watch(cat, &all_facts);
    let library = if demo { None } else { crate::partslib::kept() };
    let only = crate::partslib::only(cat);
    let fact_of = |p: &Json| -> Json {
        crate::preferred::fact_of(p, &all_facts).cloned().unwrap_or(Json::Null)
    };
    // The history of each part as the pages draw it, and where each seller's stock and price are going.
    let histories = cat.histories();
    let today = crate::trend::day_of(&now_iso()).unwrap_or(0.0);
    let orders_need = crate::products::order_needs(cat);
    let parts: Vec<Json> = cat
        .parts()
        .into_iter()
        .map(|p| {
            let mut j = p.clone();
            // An offer for another maker's part of the number is marked.
            let maker = text(&p, "maker");
            if let Some(mut l) = p.get("sources").map(|l| l.as_arr().to_vec()) {
                for s in l.iter_mut().filter(|s| crate::makers::differ(&text(s, "maker"), &maker)) {
                    s.set("other_maker", true.into());
                }
                j.set("sources", Json::Arr(l));
            }
            if let Some(h) = histories.get(&text(&p, "id")) {
                j.set("history", Json::Arr(crate::trend::thinned(h, today, 180.0)));
                let t = crate::trend::trends(h, today);
                if !t.is_empty() {
                    j.set("trends", Json::Arr(t.iter().map(|t| t.to_json()).collect()));
                }
                // How fast each seller's stock goes this week, since its last restock.
                let burns: Vec<Json> = p.get("sources").map(|s| s.as_arr()).unwrap_or(&[]).iter().filter_map(|s| {
                    let seller = text(s, "seller");
                    let b = crate::trend::burn(h, &seller, today)?;
                    Some(Json::obj(vec![("seller", seller.as_str().into()), ("per_day", ((b * 10.0).round() / 10.0).into())]))
                }).collect();
                if !burns.is_empty() {
                    j.set("burns", Json::Arr(burns));
                }
                // When every seller is out at this week's rate.
                if let Some((days, last)) = crate::products::forecast(&p, h, today) {
                    j.set("forecast", Json::obj(vec![("gone_in_days", ((days * 10.0).round() / 10.0).into()), ("last", last.as_str().into())]));
                }
            }
            if let Some(n) = orders_need.get(&text(&p, "id")) {
                let shelf = cat.on_shelf(&text(&p, "id"));
                j.set("order_need", Json::obj(vec![("qty", n.qty.into()), ("short", (n.qty - shelf).max(0.0).into()), ("on", n.on.as_str().into()), ("days", (n.days as f64).into()), ("products", Json::Arr(n.products.iter().map(|x| x.as_str().into()).collect()))]));
            }
            j.set("on_shelf", cat.on_shelf(&text(&p, "id")).into());
            let fact = fact_of(&p);
            j.set("life", crate::life::estimate(&p, if matches!(fact, Json::Null) { None } else { Some(&fact) }).to_json());
            j.set("compliance_findings", Json::Arr(crate::life::compliance(&p).iter().map(|f| Json::obj(vec![("level", f.level.into()), ("what", f.what.as_str().into())])).collect()));
            j.set("facts", fact_of(&p));
            if let Some(l) = library.as_ref().filter(|_| !text(&p, "mpn").is_empty()).and_then(|i| crate::partslib::held(i, &p)) {
                j.set("library", crate::partslib::brief(l));
            } else if only && library.is_some() {
                j.set("waits", true.into());
            }
            j.set("gaps", Json::Arr(crate::preferred::gaps(&p, &all_facts).into_iter().map(Json::from).collect()));
            j
        })
        .collect();
    let (needs, orders) = catalog::needs_of(cat);
    let settings = cat.doc("catalogue");
    let name = settings.as_ref().and_then(|s| s.get("name")).and_then(|v| v.as_str()).unwrap_or(&cat.org).to_string();
    Json::obj(vec![
        ("org", cat.org.as_str().into()),
        ("name", name.into()),
        ("demo", demo.into()),
        ("currency", settings.as_ref().and_then(|s| s.get("currency")).cloned().unwrap_or(Json::Null)),
        ("rates", settings.as_ref().and_then(|s| s.get("rates")).cloned().unwrap_or(Json::Null)),
        ("generated", now_iso().into()),
        ("version", crate::version().into()),
        ("rules", crate::life::rules()),
        ("limits", crate::settings::watch_json()),
        // What this machine has (keys, the database) is not shown by a demo.
        ("settings", Json::Arr(if demo { vec![] } else { crate::settings::list(cat) })),
        ("parts", Json::Arr(parts)),
        ("lots", Json::Arr(cat.stock())),
        ("needs", Json::Arr(needs)),
        ("orders", Json::Arr(orders)),
        ("products", Json::Arr(crate::products::load(cat))),
        ("watch", Json::Arr(watch.iter().map(|w| w.to_json()).collect())),
        ("facts", Json::Arr(all_facts)),
        ("fabs", Json::Arr(fabs())),
        ("sellers", Json::Arr(catalog::sellers_json())),
    ])
}

/// The board fabs as the pages show them: the profile with its build-ups. Public data, the same for
/// every organisation.
fn fabs() -> Vec<Json> {
    crate::fabs::names()
        .into_iter()
        .filter_map(|n| crate::fabs::load(n).ok())
        .map(|f| {
            let mut j = f.profile.clone();
            j.set("id", f.id.as_str().into());
            j.set("stackups", Json::Arr(f.stackups));
            j
        })
        .collect()
}

/// The library documents the parts of a bundle name (`view`): footprint and symbol, by document name.
pub fn lib_docs(bundle: &Json) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in bundle.get("parts").map(|p| p.as_arr()).unwrap_or(&[]) {
        if let Some(v) = p.get("view") {
            for (k, kind) in [("footprint", "fp"), ("symbol", "sym")] {
                let n = crate::catalog::text(v, k);
                if !n.is_empty() {
                    let d = crate::cadlib::doc_name(kind, &n);
                    if !out.contains(&d) {
                        out.push(d);
                    }
                }
            }
        }
    }
    out
}

/// Write the library the parts use beside the pages: `data/lib/<document>.json`.
pub fn export_lib(dir: &Path, cat: &crate::catalog::Catalog, bundle: &Json) -> Result<usize, String> {
    let lib = dir.join("data").join("lib");
    std::fs::create_dir_all(&lib).map_err(|e| e.to_string())?;
    let mut n = 0;
    for d in lib_docs(bundle) {
        if let Some(j) = cat.doc(&d) {
            std::fs::write(lib.join(format!("{d}.json")), j.write()).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// Write the pages and the bundle into a folder.
pub fn export(dir: &Path, bundle: &Json) -> Result<(), String> {
    std::fs::create_dir_all(dir.join("data")).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, _, body) in FILES {
        std::fs::write(dir.join(name), body).map_err(|e| format!("{name}: {e}"))?;
    }
    std::fs::write(dir.join("data").join("catalogue.json"), bundle.write()).map_err(|e| e.to_string())
}

/// Serve the pages on this machine (127.0.0.1), the bundle made anew for every request.
///
/// `POST /api/<what>` with a JSON body changes the catalogue (`settings`: `{"key": .., "value": ..}`;
/// `candidates`: `{"part": .., "mpn": .., "on": true}`). It is taken only with the header
/// `X-SourceCraft: 1`, which a page of another site cannot send without asking first (and is not
/// answered), so that only these pages change the catalogue.
pub fn serve(port: u16, make: impl Fn() -> Result<Json, String>, lib: impl Fn(&str) -> Option<Json>, act: impl Fn(&str, &Json) -> Result<String, String>, mut said: impl FnMut(&str)) -> Result<(), String> {
    let l = TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("port {port}: {e}"))?;
    said(&format!("http://127.0.0.1:{port}/"));
    for s in l.incoming() {
        let Ok(mut s) = s else { continue };
        let mut first = String::new();
        let mut r = BufReader::new(match s.try_clone() {
            Ok(c) => c,
            Err(_) => continue,
        });
        if r.read_line(&mut first).is_err() {
            continue;
        }
        // Of the rest of the request head, only the body's length and our own header are used.
        let (mut length, mut ours) = (0usize, false);
        let mut line = String::new();
        while r.read_line(&mut line).map(|n| n > 2).unwrap_or(false) {
            let l = line.to_ascii_lowercase();
            if let Some(v) = l.strip_prefix("content-length:") {
                length = v.trim().parse().unwrap_or(0);
            }
            if l.starts_with("x-sourcecraft:") {
                ours = true;
            }
            line.clear();
        }
        let mut words = first.split_whitespace();
        let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or("/"));
        let path = path.split('?').next().unwrap_or("/").trim_start_matches('/');
        let path = if path.is_empty() { "index.html" } else { path };
        let (code, kind, body): (&str, &str, Vec<u8>) = if let Some(what) = path.strip_prefix("api/").filter(|_| method == "POST") {
            let mut b = vec![0u8; length.min(16 * 1024)];
            let asked = std::io::Read::read_exact(&mut r, &mut b).ok().and_then(|_| Json::parse(&String::from_utf8_lossy(&b)).ok());
            match asked {
                _ if !ours => ("403 Forbidden", "text/plain", b"from these pages only".to_vec()),
                None => ("400 Bad Request", "text/plain", b"a JSON body".to_vec()),
                Some(j) => match act(what, &j) {
                    Ok(said) => ("200 OK", "text/plain", said.into_bytes()),
                    Err(e) => ("400 Bad Request", "text/plain", e.into_bytes()),
                },
            }
        } else if method != "GET" {
            ("405 Method Not Allowed", "text/plain", b"GET only".to_vec())
        } else if path == "data/catalogue.json" {
            match make() {
                Ok(j) => ("200 OK", "application/json", j.write().into_bytes()),
                Err(e) => ("500 Internal Server Error", "text/plain", e.into_bytes()),
            }
        } else if let Some(name) = path.strip_prefix("data/lib/").and_then(|n| n.strip_suffix(".json")).filter(|n| n.starts_with("lib-") && n.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c))) {
            match lib(name) {
                Some(j) => ("200 OK", "application/json", j.write().into_bytes()),
                None => ("404 Not Found", "text/plain", b"not here".to_vec()),
            }
        } else if let Some((_, k, b)) = FILES.iter().find(|f| f.0 == path) {
            ("200 OK", k, b.as_bytes().to_vec())
        } else {
            ("404 Not Found", "text/plain", b"not here".to_vec())
        };
        let head = format!("HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len());
        let _ = s.write_all(head.as_bytes()).and_then(|_| s.write_all(&body));
    }
    Ok(())
}
