// SPDX-License-Identifier: Apache-2.0
//! The sourcecraft command.

use sourcecraft::catalog::{self, num, text, Catalog};
use sourcecraft::facts;
use sourcecraft::json::Json;
use std::collections::HashMap;
use std::path::Path;

const USAGE: &str = "sourcecraft: component watch, an organisation's parts catalogue and public part facts

The catalogue (one per organisation, a git repository in ~/SourceCraft/<org>, SOURCECRAFT_HOME to move it)
  sourcecraft init ORG                         a new catalogue
  sourcecraft orgs                             the catalogues there are
  sourcecraft add LINK|NUMBER [--mpn N --maker M --note T]
                                               a part from a seller's link or a number; the sellers are asked
  sourcecraft list [WORD] [--qty N] [--json]   parts, the cheapest offer in stock for N, own stock
  sourcecraft show PART [--history] [--json]   one part: links, offers and price breaks, lots on the shelf
  sourcecraft refresh [PART..]                 ask every seller again; changes go to the part's history
  sourcecraft stock [WORD] [--empty]           lots on the shelf
  sourcecraft stock PART --add N [--place P --price X --seller S --order O]
  sourcecraft stock PART --take N              used, oldest lot first
  sourcecraft stock LOT --place P              a lot moved
  sourcecraft stock --import FILE              lots, needs and orders from another record
  sourcecraft need PART|\"WHAT\" --project P [--qty N]
  sourcecraft needs [PROJECT] [--all]          what projects need, with the shelf and the best offer
  Every command takes --org ORG when there are several catalogues (else SOURCECRAFT_ORG).

Public facts (package, marking, footprints, lifecycle, each with where it was read)
  sourcecraft facts [check] [--facts DIR]      check every fact file
  sourcecraft facts show NUMBER [--json]       the facts of one part

The web view (catalogue, shelf, needs, watch, facts)
  sourcecraft serve [--port 8780] [--org ORG]  in a browser on this machine, always up to date
  sourcecraft web DIR [--org ORG] [--demo]     the pages and the data as plain files, for any web server

  sourcecraft version
";

struct Args {
    pos: Vec<String>,
    opts: HashMap<String, Vec<String>>,
}

impl Args {
    /// Options listed in `flags` take no value; every other option takes one.
    fn parse(argv: &[String], flags: &[&str]) -> Result<Args, String> {
        let mut a = Args { pos: Vec::new(), opts: HashMap::new() };
        let mut i = 0;
        while i < argv.len() {
            let s = &argv[i];
            if let Some(name) = s.strip_prefix("--").or_else(|| s.strip_prefix('-').filter(|n| n.len() == 1)) {
                if flags.contains(&name) {
                    a.opts.entry(name.to_string()).or_default().push(String::new());
                } else {
                    i += 1;
                    let v = argv.get(i).ok_or_else(|| format!("option {s} needs a value"))?;
                    a.opts.entry(name.to_string()).or_default().push(v.clone());
                }
            } else {
                a.pos.push(s.clone());
            }
            i += 1;
        }
        Ok(a)
    }
    fn has(&self, name: &str) -> bool {
        self.opts.contains_key(name)
    }
    fn get(&self, name: &str) -> Option<&str> {
        self.opts.get(name).and_then(|v| v.last()).map(|s| s.as_str())
    }
    fn num(&self, name: &str) -> Result<Option<f64>, String> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => v.parse().map(Some).map_err(|_| format!("--{name}: '{v}' is not a number")),
        }
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let cmd = argv.first().map(|s| s.as_str()).unwrap_or("help");
    let r = match cmd {
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            Ok(true)
        }
        "version" | "--version" => {
            println!("sourcecraft {}", env!("CARGO_PKG_VERSION"));
            Ok(true)
        }
        "facts" => facts_cmd(&argv[1..]),
        "serve" | "web" => web_cmd(cmd, &argv[1..]),
        sub => catalogue_cmd(sub, &argv[1..]),
    };
    match r {
        Ok(true) => {}
        Ok(false) => std::process::exit(1),
        Err(e) => {
            eprintln!("sourcecraft: {e}");
            std::process::exit(2);
        }
    }
}

fn web_cmd(cmd: &str, argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["demo"])?;
    let facts_dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(facts::dir);
    let cat = Catalog::open(a.get("org"))?;
    let demo = a.has("demo");
    if cmd == "web" {
        let dir = a.pos.first().ok_or("sourcecraft web DIR")?;
        let b = sourcecraft::web::bundle(&cat, &facts_dir, demo);
        sourcecraft::web::export(Path::new(dir), &b)?;
        println!("web        {} parts of {} in {dir}", b.get("parts").map(|p| p.as_arr().len()).unwrap_or(0), cat.org);
        return Ok(true);
    }
    let port = a.num("port")?.unwrap_or(8780.0) as u16;
    sourcecraft::web::serve(port, || Ok(sourcecraft::web::bundle(&cat, &facts_dir, demo)), |s| println!("serving    {} at {s}", cat.org))?;
    Ok(true)
}

fn facts_cmd(argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["json"])?;
    let dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(facts::dir);
    match a.pos.first().map(|s| s.as_str()).unwrap_or("check") {
        "check" => {
            let all = facts::load(&dir);
            let mut bad = 0;
            for (f, j) in &all {
                let why = match j {
                    Ok(j) => facts::check(f, j),
                    Err(e) => vec![format!("not JSON: {e}")],
                };
                if !why.is_empty() {
                    bad += 1;
                    println!("{}", f.display());
                    for w in why {
                        println!("  {w}");
                    }
                }
            }
            println!("facts      {} parts in {}, {}", all.len(), dir.display(), if bad == 0 { "all good".to_string() } else { format!("{bad} with faults") });
            Ok(bad == 0)
        }
        "show" => {
            let mpn = a.pos.get(1).ok_or("sourcecraft facts show NUMBER")?;
            let j = facts::find(&dir, mpn).ok_or_else(|| format!("no facts for {mpn} in {}", dir.display()))?;
            if a.has("json") {
                println!("{}", j.pretty());
                return Ok(true);
            }
            println!("{}  {}", text(&j, "mpn"), text(&j, "maker"));
            println!("  {}", text(&j, "description"));
            if let Some(p) = j.get("package") {
                let mut s = text(p, "name");
                if let Some(n) = p.get("pins").and_then(|v| v.as_f64()) {
                    s += &format!(", {n} pins");
                }
                if let Some(n) = p.get("pitch").and_then(|v| v.as_f64()) {
                    s += &format!(", pitch {n} mm");
                }
                if let [w, l] = p.get("body").map(|b| b.as_arr()).unwrap_or(&[]) {
                    s += &format!(", body {} × {} mm", w.as_f64().unwrap_or(0.0), l.as_f64().unwrap_or(0.0));
                }
                println!("  package    {s}");
            }
            for k in ["marking", "lifecycle"] {
                if !text(&j, k).is_empty() {
                    println!("  {k:<10} {}", text(&j, k));
                }
            }
            for f in j.get("footprints").map(|f| f.as_arr()).unwrap_or(&[]) {
                println!("  footprint  {}", f.as_str().unwrap_or(""));
            }
            for r in j.get("read").map(|r| r.as_arr()).unwrap_or(&[]) {
                let what: Vec<&str> = r.get("facts").map(|f| f.as_arr()).unwrap_or(&[]).iter().filter_map(|f| f.as_str()).collect();
                println!("  read       {} {}: {} ({})", text(r, "on"), what.join(", "), text(r, "doc"), text(r, "where"));
            }
            Ok(true)
        }
        other => Err(format!("sourcecraft facts: check or show, not '{other}'")),
    }
}

fn catalogue_cmd(sub: &str, argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["json", "history", "empty", "all"])?;
    let words: Vec<String> = a.pos.clone();
    let json = a.has("json");
    let money = |v: f64, cur: &str| if v >= 1.0 { format!("{v:.2} {cur}") } else { format!("{v:.4} {cur}") };
    match sub {
        "init" => {
            let org = words.first().ok_or("sourcecraft init ORG")?;
            let c = Catalog::init(org)?;
            println!("catalogue  {} in {}", c.org, c.dir.display());
            if sourcecraft::default_org().is_none() && catalog::orgs().len() == 1 {
                println!("           the only one, so used when none is named (SOURCECRAFT_ORG or settings.json to change)");
            }
            Ok(true)
        }
        "orgs" => {
            for o in catalog::orgs() {
                println!("{o}");
            }
            Ok(true)
        }
        "add" => {
            let cat = Catalog::open(a.get("org"))?;
            let input = words.first().ok_or("sourcecraft add LINK|NUMBER")?;
            let r = catalog::add(&cat, input, a.get("mpn"), a.get("maker"), a.get("note"))?;
            if json {
                let mut j = r.part.clone();
                j.set("existing", r.existing.into());
                j.set("said", Json::Arr(r.said.iter().map(|(s, w)| Json::obj(vec![("seller", s.as_str().into()), ("said", w.as_str().into())])).collect()));
                println!("{}", j.pretty());
                return Ok(true);
            }
            println!("{} {}  {}  {}", if r.existing { "updated" } else { "added  " }, text(&r.part, "id"), text(&r.part, "mpn"), text(&r.part, "maker"));
            println!("           {}", text(&r.part, "description"));
            for (s, w) in &r.said {
                println!("  {s:<9} {w}");
            }
            Ok(true)
        }
        "list" | "ls" => {
            let cat = Catalog::open(a.get("org"))?;
            let qty = a.num("qty")?.unwrap_or(1.0);
            let want = words.join(" ").to_lowercase();
            let parts: Vec<Json> = cat.parts().into_iter().filter(|p| want.is_empty() || [text(p, "id"), text(p, "description"), text(p, "maker"), text(p, "package")].iter().chain(catalog::numbers(p).iter()).any(|t| t.to_lowercase().contains(&want))).collect();
            if json {
                let rows: Vec<Json> = parts
                    .iter()
                    .map(|p| {
                        let mut j = p.clone();
                        j.set("on_shelf", cat.on_shelf(&text(p, "id")).into());
                        j
                    })
                    .collect();
                println!("{}", Json::Arr(rows).pretty());
                return Ok(true);
            }
            println!("catalogue  {}  {} parts{}", cat.org, parts.len(), if qty > 1.0 { format!(", prices for {qty}") } else { String::new() });
            for p in &parts {
                let id = text(p, "id");
                let best = catalog::best(p, qty).map(|(s, c, v, cur)| format!("{s} {c} {}", money(v, &cur))).unwrap_or_else(|| "no offer in stock".into());
                let shelf = cat.on_shelf(&id);
                let life = text(p, "lifecycle");
                println!(
                    "  {id} {}{:<22} {:<14} {:<36} {}{}",
                    if p.get("preferred").and_then(|v| v.as_bool()).unwrap_or(false) { "*" } else { " " },
                    text(p, "mpn"),
                    text(p, "maker").chars().take(14).collect::<String>(),
                    best,
                    if shelf > 0.0 { format!("shelf {shelf}") } else { String::new() },
                    if life.is_empty() || life == "Active" { String::new() } else { format!("  [{life}]") }
                );
            }
            Ok(true)
        }
        "show" => {
            let cat = Catalog::open(a.get("org"))?;
            let w = words.first().ok_or("sourcecraft show PART")?;
            let p = cat.find(w).ok_or_else(|| format!("no part {w} in {}", cat.org))?;
            let id = text(&p, "id");
            let lots: Vec<Json> = cat.stock().into_iter().filter(|l| text(l, "part") == id).collect();
            if json {
                let mut j = p.clone();
                j.set("lots", Json::Arr(lots));
                j.set("history", Json::Arr(cat.history(&id)));
                println!("{}", j.pretty());
                return Ok(true);
            }
            println!("{id}  {}  {}{}", text(&p, "mpn"), text(&p, "maker"), if p.get("preferred").and_then(|v| v.as_bool()).unwrap_or(false) { "  (preferred)" } else { "" });
            for k in ["description", "package", "category", "lifecycle", "datasheet", "note"] {
                if !text(&p, k).is_empty() {
                    println!("  {k:<11} {}", text(&p, k));
                }
            }
            for l in p.get("links").map(|l| l.as_arr()).unwrap_or(&[]) {
                println!("  link        {}", l.as_str().unwrap_or(""));
            }
            for s in p.get("sources").map(|l| l.as_arr()).unwrap_or(&[]) {
                let breaks: Vec<String> = s.get("breaks").map(|b| b.as_arr()).unwrap_or(&[]).iter().filter_map(|b| Some(format!("{}: {}", b.as_arr().first()?.as_f64()?, b.as_arr().get(1)?.as_f64()?))).collect();
                println!("  {:<9} {:<22} stock {:<9} {} {}  {}", text(s, "seller"), text(s, "code"), num(s, "stock"), text(s, "currency"), breaks.join("  "), text(s, "seen").get(..10).unwrap_or(""));
            }
            for l in &lots {
                println!("  lot {}  {} of {} left  {}  {}", text(l, "id"), num(l, "left"), num(l, "qty"), if text(l, "place").is_empty() { "place unknown".to_string() } else { text(l, "place") }, text(l, "date"));
            }
            if a.has("history") {
                for h in cat.history(&id) {
                    let p1 = h.get("breaks").map(|b| b.as_arr()).and_then(|b| b.first()).and_then(|b| b.as_arr().get(1)).and_then(|v| v.as_f64());
                    println!("  {}  {:<9} {:<20} stock {:<9} {}", text(&h, "at").get(..16).unwrap_or(""), text(&h, "seller"), text(&h, "code"), num(&h, "stock"), p1.map(|v| money(v, &text(&h, "currency"))).unwrap_or_default());
                }
            }
            Ok(true)
        }
        "need" => {
            let cat = Catalog::open(a.get("org"))?;
            let what = words.first().ok_or("sourcecraft need PART|\"WHAT\" --project P [--qty N]")?;
            let project = a.get("project").ok_or("--project: which project needs it")?;
            let n = catalog::add_need(&cat, project, what, a.num("qty")?.unwrap_or(1.0), a.get("note"))?;
            println!("need       {} {} x {} for {}{}", text(&n, "id"), num(&n, "qty"), what, project, if text(&n, "part").is_empty() { "  (not in the catalogue: a description until added)" } else { "" });
            Ok(true)
        }
        "needs" => {
            let cat = Catalog::open(a.get("org"))?;
            let (needs, orders) = catalog::needs_of(&cat);
            let parts = cat.parts();
            let want = words.join(" ").to_lowercase();
            let shown: Vec<&Json> = needs.iter().filter(|n| want.is_empty() || text(n, "project").to_lowercase() == want).filter(|n| a.has("all") || orders.iter().find(|o| text(o, "id") == text(n, "order")).map(|o| !matches!(text(o, "state").as_str(), "received" | "saatu" | "cancelled" | "peruttu")).unwrap_or(true)).collect();
            if json {
                println!("{}", Json::Arr(shown.into_iter().cloned().collect()).pretty());
                return Ok(true);
            }
            println!("needs      {}  {}{}", cat.org, shown.len(), if want.is_empty() { String::new() } else { format!(" for {want}") });
            for n in shown {
                let p = parts.iter().find(|p| text(p, "id") == text(n, "part"));
                let qty = num(n, "qty");
                let shelf = p.map(|p| cat.on_shelf(&text(p, "id"))).unwrap_or(0.0);
                let what = p.map(|p| format!("{} {}", text(p, "id"), text(p, "mpn"))).unwrap_or_else(|| text(n, "description").chars().take(40).collect());
                let best = p.and_then(|p| catalog::best(p, qty)).map(|(s, c, v, cur)| format!("{s} {c} {}", money(v, &cur))).unwrap_or_default();
                let order = orders.iter().find(|o| text(o, "id") == text(n, "order")).map(|o| format!("{} {} {}", text(o, "id"), text(o, "state"), text(o, "number"))).unwrap_or_default();
                println!("  {} {:<14} {:>5} {:<42} {:<14} {:<34} {}", text(n, "id"), text(n, "project"), qty, what, if shelf >= qty && shelf > 0.0 { format!("shelf {shelf} ok") } else if shelf > 0.0 { format!("shelf {shelf}") } else { String::new() }, best, order);
            }
            Ok(true)
        }
        "refresh" => {
            let cat = Catalog::open(a.get("org"))?;
            let changes = catalog::refresh(&cat, &words, |s| eprintln!("  {s}"))?;
            if json {
                println!("{}", Json::Arr(changes.iter().map(|c| Json::obj(vec![("id", c.id.as_str().into()), ("seller", c.seller.as_str().into()), ("code", c.code.as_str().into()), ("what", c.what.as_str().into())])).collect()).pretty());
                return Ok(true);
            }
            println!("refreshed  {}: {} changes", cat.org, changes.len());
            for c in &changes {
                println!("  {} {:<9} {:<20} {}", c.id, c.seller, c.code, c.what);
            }
            Ok(true)
        }
        "stock" => {
            let cat = Catalog::open(a.get("org"))?;
            if let Some(f) = a.get("import") {
                let text_of = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
                if text_of.contains("\"lots\"") {
                    let r = catalog::import_lots(&cat, Path::new(f))?;
                    println!("lots       {} taken in, {} brought up to date, {} skipped (there already or without a number), {} parts new to {}", r.taken, r.updated, r.skipped, r.new_parts, cat.org);
                }
                if text_of.contains("\"needs\"") || text_of.contains("\"orders\"") {
                    let r = catalog::import_needs(&cat, Path::new(f))?;
                    println!("needs      {} taken in, {} brought up to date, {} orders new, {} parts new to {}", r.needs, r.updated, r.orders, r.new_parts, cat.org);
                }
                return Ok(true);
            }
            let mut lots = cat.stock();
            let w = words.first().cloned().unwrap_or_default();
            if let Some(n) = a.num("add")? {
                let p = cat.find(&w).ok_or_else(|| format!("no part {w} in {}: sourcecraft add first", cat.org))?;
                let mut from = Json::obj(vec![]);
                for k in ["place", "seller", "order", "note", "currency"] {
                    if let Some(v) = a.get(k) {
                        from.set(k, v.into());
                    }
                }
                if let Some(v) = a.num("price")? {
                    from.set("price", v.into());
                }
                let l = catalog::lot(&lots, &text(&p, "id"), n, n, &from);
                println!("lot        {} {} x {}  {}", text(&l, "id"), n, text(&p, "mpn"), text(&l, "place"));
                lots.push(l);
                cat.write_stock(&lots)?;
                cat.commit(&format!("Lot for {}: {n}", text(&p, "id")))?;
                return Ok(true);
            }
            if let Some(n) = a.num("take")? {
                let p = cat.find(&w).ok_or_else(|| format!("no part {w} in {}", cat.org))?;
                let got = catalog::take(&mut lots, &text(&p, "id"), n);
                cat.write_stock(&lots)?;
                cat.commit(&format!("Taken {got} of {}", text(&p, "id")))?;
                println!("taken      {got} of {} {}{}", text(&p, "id"), text(&p, "mpn"), if got < n { format!(" (only {got} were left of {n} wanted)") } else { String::new() });
                return Ok(got >= n);
            }
            if let (Some(place), true) = (a.get("place"), w.starts_with('L')) {
                let l = lots.iter_mut().find(|l| text(l, "id").eq_ignore_ascii_case(&w)).ok_or_else(|| format!("no lot {w}"))?;
                l.set("place", place.into());
                cat.write_stock(&lots)?;
                cat.commit(&format!("Lot {w} to {place}"))?;
                println!("lot        {w} -> {place}");
                return Ok(true);
            }
            let parts = cat.parts();
            let want = w.to_lowercase();
            let shown: Vec<&Json> = lots
                .iter()
                .filter(|l| a.has("empty") || num(l, "left") > 0.0)
                .filter(|l| {
                    want.is_empty() || {
                        let p = parts.iter().find(|p| text(p, "id") == text(l, "part"));
                        [text(l, "place"), text(l, "part"), text(l, "code"), p.map(|p| text(p, "mpn")).unwrap_or_default(), p.map(|p| text(p, "description")).unwrap_or_default()].iter().any(|t| t.to_lowercase().contains(&want))
                    }
                })
                .collect();
            if json {
                println!("{}", Json::Arr(shown.into_iter().cloned().collect()).pretty());
                return Ok(true);
            }
            println!("stock      {}  {} lots", cat.org, shown.len());
            for l in shown {
                let p = parts.iter().find(|p| text(p, "id") == text(l, "part"));
                println!("  {} {} {:>7} {:<22} {:<10} {}", text(l, "id"), text(l, "part"), num(l, "left"), p.map(|p| text(p, "mpn")).unwrap_or_default(), if text(l, "place").is_empty() { "?".to_string() } else { text(l, "place") }, p.map(|p| text(p, "description")).unwrap_or_default().chars().take(40).collect::<String>());
            }
            Ok(true)
        }
        other => Err(format!("sourcecraft: no command {other}: sourcecraft help")),
    }
}

