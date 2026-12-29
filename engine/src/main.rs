// SPDX-License-Identifier: Apache-2.0
//! The sourcecraft command.

use sourcecraft::catalog::{self, num, text, Catalog};
use sourcecraft::facts;
use sourcecraft::json::Json;
use std::collections::HashMap;
use std::path::Path;

const USAGE: &str = "sourcecraft: component watch, an organisation's parts catalogue and public part facts

The catalogue (one per organisation, a git repository in ~/SourceCraft/<org>, SOURCECRAFT_HOME to move it;
or the tables of a database, see below)
  sourcecraft init ORG                         a new catalogue
  sourcecraft orgs                             the catalogues there are
  sourcecraft add LINK|NUMBER [--mpn N --maker M --note T --datasheet URL] [--candidate] [--generic]
                                               a part from a seller's link or a number; the sellers are asked.
                                               A part added is one the organisation wishes to use (preferred);
                                               --candidate adds one that is only being considered. --maker says
                                               whose part it is where several makers have one of the number
  sourcecraft generic PART.. [--no]            a part any approved maker's of the same kind and value will do
                                               for (a resistor, a capacitor): it has no datasheet of its own to
                                               read, and lookup asks only for its symbol and footprint (cad)
  sourcecraft list [WORD] [--qty N] [--json]   parts, the cheapest offer in stock for N, own stock
  sourcecraft show PART [--history] [--json]   one part: links, offers and price breaks, lots on the shelf
  sourcecraft refresh [PART..] [--all-sellers] ask every seller again; every answer goes to the part's history.
                                               --all-sellers asks also those a part has no offer from yet,
                                               by the maker's number: a part known from one gets the other's code.
                                               --risky asks only the parts at risk: of active products, no seller
                                               has them, they go fast enough to be gone in a month, or a coming
                                               order needs them (to be asked several times a day)
  sourcecraft offer PART SELLER CODE --remove  take a seller's offer away from a part: a code that was never
                                               this part's
  sourcecraft sellers [--json]                 the sellers: which are asked and how (DigiKey and Mouser with
                                               your own key, JLCPCB's public search), whether this machine has
                                               the key, the questions a day it takes when those are few, and
                                               how many parts have an offer from each
  sourcecraft remove PART [--note WHY]         take a part out that should never have been in (a slip, one
                                               added twice): refused while a lot, a need or a product uses it.
                                               Its id is not given again; the settings keep what it was
  sourcecraft stock [WORD] [--empty]           lots on the shelf
  sourcecraft stock PART --add N [--place P --price X --seller S --order O]
  sourcecraft stock PART --take N              used, oldest lot first
  sourcecraft stock LOT --place P              a lot moved
  sourcecraft stock --import FILE              lots, needs and orders from another record
  sourcecraft prefer PART [--no]               preferred, as the organisation wishes; says what the facts still miss
  sourcecraft preferred [--json]               the wished parts and what each misses (★ nothing, ☆ something)
  sourcecraft alternate PART MPN --kind K [--differs T] [--needs A,B] [--note T]
                                               a part that may take PART's place: equal (the same part
                                               under another number), drop-in (nothing else changes),
                                               pin-compatible (fits the board; --differs says what it
                                               does not do, --needs what else must change: firmware),
                                               functional (another footprint: only in a new revision of
                                               the board). MPN becomes a part of the catalogue and is
                                               followed like any other
  sourcecraft alternate PART MPN --remove
  sourcecraft substitutes PART [--json]     what the sellers suggest in its place (a hint: check it)
  sourcecraft candidates [PART..] [--all] [--json]  the parts at risk (before they are gone) and the candidates kept for them
  sourcecraft candidates find [PART..] [--again]    look for candidates with DigiKey: substitutes and its parameter search, same package or another, other makers first
  sourcecraft publish                        the pages to where this machine publishes them (settings set publish host:/folder);
                                             any command that changes the catalogue publishes them again at its end
  sourcecraft candidates choose PART MPN [--remove]  take a candidate into the catalogue as an alternate of the kind it was judged (or take it back)
  sourcecraft settings [--json]             every setting: what it is now, where it is kept, how it is changed
  sourcecraft settings set KEY VALUE        the catalogue's: currency, rates (USD=0.92,.. or ecb), a watch limit (or default),
                                             drawings (library: a part comes into use only through the parts library; any)
  sourcecraft currency [CODE] [--rates USD=0.95,..]  the catalogue's own currency: prices summed and compared in it,
                                               at the ECB's rates (taken again daily) or your own
  sourcecraft declare PART [--introduced YEAR] [--rohs-exemption ID,..] [--pfas free|contains|unknown] [--declaration URL]
                                             what the maker's papers say: its age, RoHS exemptions, PFAS
  sourcecraft seller digikey sign-in [ADDRESS]  once: DigiKey's notices of change (PCN) with each refresh
  sourcecraft need PART|\"WHAT\" --project P [--qty N]
  sourcecraft needs [PROJECT] [--all]          what projects need, with the shelf and the best offer
  Every command takes --org ORG when there are several catalogues (else SOURCECRAFT_ORG).

Products (the boards made, each in a state: poc, dev, pilot, prod, obsolete)
  sourcecraft products [--json]                every product, its state and its warnings
  sourcecraft product add ID [--name N] [--state S] [--build N]
                                               --build: boards a year, what the sellers' stock is measured against
  sourcecraft product state ID poc|dev|pilot|prod|obsolete
  sourcecraft product hold ID [--no]           set a product aside for now, or take it up again. A product
                                               is active when it is neither on hold nor obsolete: a seller
                                               with a daily quota (Mouser) is asked about the parts of
                                               active products only, when a refresh names no part
  sourcecraft product set ID [--name N] [--build N]
  sourcecraft product order ID --on DAY --boards N
                                               the next order: boards ordered on that day (2027-01-15). The watch
                                               measures each part's need (pieces a board x boards, less the
                                               shelf) against what the sellers have now and will have on the
                                               day at the rate their stock goes. --remove takes it away
  sourcecraft product bom ID FILE.json [--rev R]
                                               the bill of materials from pcbcraft bom --json; new parts are added.
                                               A line's seller code is kept only when the seller has the line's
                                               maker's number under it; others are listed as not taken
  sourcecraft product show ID [--json]
  sourcecraft product quote ID FILE.json|- --fab NAME --total PRICE [--currency USD]
                    [--lines NAME=PRICE,..] [--options NAME=CHOICE,..] [--note T] [--on DATE]
  sourcecraft product quote ID NUMBER --remove take a quote written down wrong away (its number in quotes)
                                               keep a board fab's quote for the product's boards: FILE is what
                                               pcbcraft quote BOARD --boards N --json prints (what was asked),
                                               --total what the fab asks for all of it, --lines its own
                                               lines (board=31.20,assembly=80.50,parts=96.22,shipping=24),
                                               --options what was chosen on its form and the board does not
                                               say (finish=enig,colour=green,assembly=economic)
  sourcecraft product quotes [ID] [--json]     the quotes kept, each with the figures of its board: what later
                                               boards are priced from
  sourcecraft product run ID --fab NAME --boards N [--stackup NAME] [--layers N --thickness MM --copper O/I]
                    [--options NAME=CHOICE,..] [--order NUMBER] [--note T] [--on DATE]
  sourcecraft product run ID NUMBER --remove   a production run of the product's boards: the fab, the build-up
                                               it made them with (the fab's default for the layers, thickness
                                               and copper when no --stackup names one), kept as the fab's
                                               catalogue had it that day, the fab's order number and the
                                               choices of its form
  sourcecraft product runs [ID] [--json]       the runs kept: what each product's boards were made of, and where
  sourcecraft watch [--json] [--keep]          parts at risk, the worst first; --keep stores the watch in the
                                               catalogue and says what is new since the last time

A board's bill of materials through the catalogue (for PCBCraft's view of it)
  sourcecraft bom FILE.json|- [--org ORG]      pcbcraft bom --json with each line's part, offers, shelf,
                                               warnings and facts, as JSON; nothing is written

Board fabs (the factories that make and assemble boards; not the sellers parts are bought from, nor the
makers of parts: one company may be a seller and a fab, and is then in both)
  sourcecraft fabs [--json]                    the fabs there are, with the layer counts of their build-ups
  sourcecraft fab show NAME [--layers N] [--json]
                                               a fab: its smallest features without extra cost, where it was read
  sourcecraft fab spacing NAME PACKAGE PACKAGE  the least room the fab's assembly wants between two
                                               parts, by their packages (0402, QFN, SOP, SOT, BGA …)
  sourcecraft fab stackups NAME [--layers N] [--thickness MM] [--copper O/I] [--stackup NAME] [--json]
                                               the fab's layer build-ups, each ply with thickness, material and
                                               dielectric constant (--json); PCBCraft reads the same catalogue

Public facts (package, marking, footprints, symbols, what a designer must know, each with where it was read)
  sourcecraft facts [check] [--facts DIR]      check every fact file
  sourcecraft facts show NUMBER [--maker M] [--json]  the facts of one part
  sourcecraft facts put FILE.json              take a part's facts in: checked, then kept where the facts are
                                               (facts/<Maker>/<NUMBER>.json, or the database)
  sourcecraft facts dump DIR                   write every fact as a file into DIR (the public repository's
                                               facts folder): what changed, and files there the store has not

A part looked up once (before a symbol, a footprint or a datasheet is searched for anywhere else)
  sourcecraft lookup NUMBER [--org ORG] [--json]
                                               everything known about a part in one answer: the catalogue's
                                               sellers and codes, the shelf, the datasheet's address, package,
                                               symbol and footprint, what a designer must know, the line that
                                               puts it on a schematic, and what is still missing (exit 1)
  sourcecraft digest NUMBER                    the part's datasheet as it was read once and written down
                                               (Markdown, in the reader's own words): read this before the
                                               datasheet itself. Exit 1 when nobody has written one yet
  sourcecraft digest put FILE.md               take a digest in: its first line names the part and the maker
                                               (# NUMBER (Maker)); checked, then kept where the digests are.
                                               To add to one: sourcecraft digest NUMBER > f.md, edit, put
  sourcecraft digest NUMBER --path [--maker M] with files: where its file is, or is to be written
                                               (<home>/digests/<Maker>/<NUMBER>.md, SOURCECRAFT_DIGESTS to move)
  sourcecraft digest check                     check every digest: its title, the datasheet's address, the date
  sourcecraft cad PART [--symbol LIB:NAME] [--footprint LIB:NAME] [--model NAME]
  sourcecraft cad take [PART..|--product ID] [--again]  footprints, symbols and 3D models from KiCad's libraries into the catalogue
  sourcecraft cad take --product ID --project DIR  also from the board's own KiCad project (its footprints, the symbols its schematics keep); tells where board and bill differ
  sourcecraft cad check [PART..|--product ID]  symbol pins against footprint pads, pads against the datasheet, the 3D model against the courtyard
  sourcecraft cad board DIR [--name LIB] [--models] [--write]  a KiCad project's own library: every symbol, footprint and
                                               3D model its schematics and board use gathered into DIR/lib, the basic
                                               symbols in SourceCraft's own drawing, and the project made to use it;
                                               tells what it would do, --write does it, --models checks each model's place
  sourcecraft parts                            the public parts library (parts.hardcraft.ai): how many parts, when asked last
  sourcecraft parts sync                       take its index anew now (else once a day, when it is used); it is searched
                                               on this machine, nothing of the catalogue is sent out
  sourcecraft parts find WORD.. [--json]       its parts by name, number, maker or footprint
  sourcecraft parts notes NUMBER [--maker M]   the maker's errata of a part and how the maker's own kit uses it, digested:
                                               read it before the part is drawn on a board; add puts it in DIR/lib/notes too
  sourcecraft parts wanted [--json]            the catalogue's parts the library does not have yet, those of products first
  sourcecraft parts add DIR NUMBER.. [--maker M] [--name LIB]  their symbols, footprints and 3D models into the KiCad project
                                               DIR, in its own library DIR/lib; schematics and board are not touched
  sourcecraft parts add DIR --product ID       the same for every part of the product's bill the library has;
                                               a chip resistor or the like is drawn as the library's R_0603
  sourcecraft parts update DIR [--write]       which of them the library has drawn anew since, or the maker has ended;
                                               --write takes the new drawings into DIR/lib
  sourcecraft cad library DIR                  SourceCraft's own library (CC0): symbols, footprints and 3D models of the basic parts
  sourcecraft cad export DIR [PART..|--product ID] [--as-of DAY]  the catalogue's library as KiCad's (.pretty, .kicad_sym,
                                               .3dshapes); --as-of: as it was that day, older revisions from the archive
                                               the organisation's own symbol, footprint and 3D model of a
                                               part, where KiCad's libraries have none; an empty value
                                               takes one away. Those of KiCad's libraries go in the facts

A database as the store (PostgreSQL, asked with its psql command), for every machine and session to share
  Set its address in SOURCECRAFT_DB or as \"db\" in ~/SourceCraft/settings.json
  (postgresql://user@host/database?sslmode=verify-full); the password comes from PGPASSWORD, ~/.pgpass
  or on a Mac the Keychain entry sourcecraft-pg. Every command then works on the database's tables.
  sourcecraft db                               where the store is and what it holds
  sourcecraft db init                          make the tables (schema sourcecraft), or take them up to this engine's
                                               last migration; safe to run again
  sourcecraft db migrate                       the same, said for an upgrade: the migrations not run yet, each whole
                                               or not at all (a copy first: pg_dump)
  sourcecraft db import [--from HOME] [--replace]
                                               take the catalogues, facts and digests kept in files into the
                                               database; what it has already stays unless --replace
  sourcecraft db export DIR                    write everything out as a home of files (a copy, or the way back)
  sourcecraft db log [N] [--org ORG]           the last changes: when, who, what

The web view (catalogue, shelf, needs, watch, facts)
  sourcecraft serve [--port 8780] [--org ORG]  in a browser on this machine, always up to date
                     [--follow-updates]     as a service: ends when sourcecraft is updated, for the service to start the new one
  sourcecraft web DIR [--org ORG] [--demo]     the pages and the data as plain files, for any web server

  sourcecraft version                          the number, and the commit a release was built from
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
    // Output cut short by a reader that stopped (sourcecraft list | head) is no fault.
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if p.to_string().contains("Broken pipe") {
            std::process::exit(0);
        }
        quiet(p);
    }));
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let cmd = argv.first().map(|s| s.as_str()).unwrap_or("help");
    // Help asked for after a command is the same help: one page says it all.
    let cmd = if argv.iter().skip(1).any(|w| w == "--help" || w == "-h") { "help" } else { cmd };
    // With a database as the store, say at once when it cannot be reached or has no tables.
    if !matches!(cmd, "help" | "-h" | "--help" | "version" | "--version" | "-V" | "db") {
        if let Some(d) = sourcecraft::db::get() {
            if let Err(e) = d.hello() {
                eprintln!("sourcecraft: {e}");
                std::process::exit(2);
            }
        }
    }
    let r = match cmd {
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            Ok(true)
        }
        "version" | "--version" | "-V" => {
            println!("sourcecraft {}", sourcecraft::version());
            Ok(true)
        }
        "facts" => facts_cmd(&argv[1..]),
        "lookup" => lookup_cmd(&argv[1..]),
        "cad" => cad_cmd(&argv[1..]),
        "digest" => digest_cmd(&argv[1..]),
        "parts" => parts_cmd(&argv[1..]),
        "db" => db_cmd(&argv[1..]),
        "serve" | "web" => web_cmd(cmd, &argv[1..]),
        "product" | "products" => product_cmd(cmd, &argv[1..]),
        "fab" | "fabs" => fab_cmd(cmd, &argv[1..]),
        "sellers" | "seller" => sellers_cmd(&argv[1..]),
        "watch" => watch_cmd(&argv[1..]),
        "bom" => bom_cmd(&argv[1..]),
        "prefer" | "preferred" | "alternate" => preferred_cmd(cmd, &argv[1..]),
        "candidates" => candidates_cmd(&argv[1..]),
        "publish" => publish_cmd(&argv[1..]),
        sub => catalogue_cmd(sub, &argv[1..]),
    };
    // What the run changed goes to the web at its end, once for each catalogue, when this machine says
    // where (settings set publish host:/folder). The server publishes its own changes as it makes them.
    if !matches!(cmd, "serve" | "web" | "publish") {
        for org in sourcecraft::catalog::take_changed() {
            if let Some(s) = Catalog::open(Some(&org)).ok().and_then(|c| sourcecraft::publish::after_change(&c)) {
                eprintln!("publish    {s}");
            }
        }
    }
    // A read that failed because the database did is a fault, whatever the command made of it.
    let r = match sourcecraft::store::fault() {
        Some(e) => Err(e),
        None => r,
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

/// A part's alternates, a line each: the number, the kind, what the sellers have, the conditions.
fn alternate_lines(p: &Json, parts: &[Json]) -> Vec<String> {
    sourcecraft::preferred::standing(p, parts)
        .iter()
        .map(|(x, stock)| {
            let c = x.conditions();
            format!(
                "{:<22} {:<15} {}{}{}",
                x.mpn,
                if x.kind.is_empty() { "(kind not said)" } else { &x.kind },
                match stock {
                    Some(n) => format!("{} stock {n}", x.part),
                    None => "not a part of the catalogue: sourcecraft alternate again to follow it".to_string(),
                },
                if c.is_empty() { String::new() } else { format!("  {c}") },
                if x.note.is_empty() { String::new() } else { format!("  ({})", x.note) }
            )
        })
        .collect()
}

fn preferred_cmd(cmd: &str, argv: &[String]) -> Result<bool, String> {
    use sourcecraft::preferred;
    let a = Args::parse(argv, &["json", "no", "remove"])?;
    let cat = Catalog::open(a.get("org"))?;
    let facts: Vec<Json> = facts::load(&facts::dir()).into_iter().filter_map(|(_, j)| j.ok()).collect();
    let tell = |p: &Json| {
        let gaps = preferred::gaps(p, &facts);
        println!("{} {}  {}  {}", preferred::mark(p, &facts), text(p, "id"), text(p, "mpn"), text(p, "maker"));
        for line in alternate_lines(p, &cat.parts()) {
            println!("    alternate   {line}");
        }
        if !gaps.is_empty() {
            println!("    {}  {}", if preferred::wished(p) { "missing   " } else { "would miss" }, gaps.join("; "));
        }
    };
    match cmd {
        "prefer" => {
            let w = a.pos.first().ok_or("sourcecraft prefer PART [--no]")?;
            let p = preferred::set_wish(&cat, w, !a.has("no"))?;
            cat.commit(&format!("{} {}", if a.has("no") { "Not preferred:" } else { "Preferred:" }, text(&p, "id")))?;
            tell(&p);
        }
        "preferred" => {
            let parts: Vec<Json> = cat.parts().into_iter().filter(preferred::wished).collect();
            if a.has("json") {
                let rows: Vec<Json> = parts
                    .iter()
                    .map(|p| {
                        let mut j = Json::obj(vec![("id", text(p, "id").into()), ("mpn", text(p, "mpn").into()), ("maker", text(p, "maker").into())]);
                        j.set("gaps", Json::Arr(preferred::gaps(p, &facts).into_iter().map(Json::from).collect()));
                        j.set("alternates", p.get("alternates").cloned().unwrap_or(Json::Arr(vec![])));
                        j
                    })
                    .collect();
                println!("{}", Json::Arr(rows).pretty());
                return Ok(true);
            }
            let fit = parts.iter().filter(|p| preferred::gaps(p, &facts).is_empty()).count();
            println!("preferred  {} parts of {}: {fit} with nothing missing", parts.len(), cat.org);
            for p in &parts {
                tell(p);
            }
        }
        _ => {
            let (w, mpn) = match (a.pos.first(), a.pos.get(1)) {
                (Some(w), Some(m)) => (w, m),
                _ => return Err("sourcecraft alternate PART MPN --kind equal|drop-in|pin-compatible|functional [--differs T] [--needs A,B] [--note T] | --remove".into()),
            };
            let kind = if a.has("remove") { None } else { Some(a.get("kind").ok_or("--kind equal|drop-in|pin-compatible|functional (or --remove)")?) };
            if let Some(k) = kind {
                if !preferred::KINDS.contains(&k) {
                    return Err(format!("--kind {k}: one of {}", preferred::KINDS.join(", ")));
                }
                let p = cat.one(w)?;
                // Asked before anything is added: a pin-compatible part must say what differs.
                let said_before = preferred::alternates(&p).iter().any(|x| x.mpn.eq_ignore_ascii_case(mpn) && !x.differs.is_empty());
                if k == "pin-compatible" && a.get("differs").is_none_or(|d| d.trim().is_empty()) && !said_before {
                    return Err(format!("--differs: say what {mpn} does not do as {} does (a pin-compatible part fits the board but is not the same; one that is the same in all that matters is a drop-in)", text(&p, "mpn")));
                }
                // The alternate is a part of its own: one new to the catalogue is added as any
                // part is (the sellers are asked), a candidate until the user prefers it.
                if cat.find(mpn).is_none() {
                    let added = catalog::add(&cat, mpn, None, None, None)?;
                    for (seller, what) in &added.said {
                        println!("  {seller:<9} {what}");
                    }
                    if !added.existing {
                        preferred::set_wish(&cat, &text(&added.part, "id"), false)?;
                        println!("added      {} {} to the catalogue (not preferred)", text(&added.part, "id"), text(&added.part, "mpn"));
                    }
                }
            }
            let said = preferred::Said { differs: a.get("differs"), needs: a.get("needs"), note: a.get("note") };
            let p = preferred::set_alternate(&cat, w, mpn, kind, &said)?;
            cat.commit(&format!("Alternate of {}: {mpn} {}", text(&p, "id"), kind.unwrap_or("removed")))?;
            tell(&p);
        }
    }
    Ok(true)
}

fn web_cmd(cmd: &str, argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["demo", "follow-updates"])?;
    let facts_dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(facts::dir);
    // Run as a service: when this sourcecraft is replaced by a new one, end, for the service manager
    // (launchd, systemd) to start the new one.
    if cmd == "serve" && a.has("follow-updates") {
        if let Ok(exe) = std::env::current_exe() {
            let stamp = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            let was = stamp(&exe);
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                let now = stamp(&exe);
                if now.is_some() && now != was {
                    println!("serve      {} was replaced by a new sourcecraft: ending, to be started anew", exe.display());
                    std::process::exit(0);
                }
            });
        }
    }
    let cat = Catalog::open(a.get("org"))?;
    let demo = a.has("demo");
    if cmd == "web" {
        let dir = a.pos.first().ok_or("sourcecraft web DIR")?;
        let b = sourcecraft::web::bundle(&cat, &facts_dir, demo);
        sourcecraft::web::export(Path::new(dir), &b)?;
        sourcecraft::web::export_lib(Path::new(dir), &cat, &b)?;
        println!("web        {} parts of {} in {dir}", b.get("parts").map(|p| p.as_arr().len()).unwrap_or(0), cat.org);
        return Ok(true);
    }
    let port = a.num("port")?.unwrap_or(8780.0) as u16;
    let org = cat.org.clone();
    sourcecraft::web::serve(
        port,
        || {
            let mut b = sourcecraft::web::bundle(&Catalog::open(Some(&org))?, &facts_dir, demo);
            b.set("editable", (!demo).into());
            Ok(b)
        },
        |name| Catalog::open(Some(&org)).ok().and_then(|c| c.doc(name)),
        |what, j| {
            if demo {
                return Err("the demo is not changed".into());
            }
            let c = Catalog::open(Some(&org))?;
            let said = match what {
                // Where the pages go is said on this machine, never from a page.
                "settings" if text(j, "key") == "publish" => Err("publish is set on this machine: sourcecraft settings set publish host:/folder".into()),
                "settings" => sourcecraft::settings::set(&c, &text(j, "key"), &text(j, "value")),
                "candidates" => sourcecraft::replace::choose(&c, &text(j, "part"), &text(j, "mpn"), j.get("on").and_then(|v| v.as_bool()).unwrap_or(true)),
                "alternates" => {
                    let p = sourcecraft::preferred::set_alternate(&c, &text(j, "part"), &text(j, "alt"), None, &sourcecraft::preferred::Said::default())?;
                    c.commit(&format!("Alternate of {}: {} removed", text(&p, "id"), text(j, "alt")))?;
                    Ok(format!("{} is no longer an alternate of {}", text(j, "alt"), text(&p, "id")))
                }
                other => Err(format!("no api/{other}")),
            }?;
            // The published pages follow, without keeping this page waiting.
            let o = org.clone();
            std::thread::spawn(move || {
                if let Some(s) = Catalog::open(Some(&o)).ok().and_then(|c| sourcecraft::publish::after_change(&c)) {
                    println!("publish    {s}");
                }
            });
            Ok(said)
        },
        |s| println!("serving    {} at {s}", cat.org),
    )?;
    Ok(true)
}

const SETTINGS_USE: &str = "sourcecraft settings set KEY VALUE (sourcecraft settings lists them)";

fn product_cmd(cmd: &str, argv: &[String]) -> Result<bool, String> {
    use sourcecraft::products;
    let a = Args::parse(argv, &["json", "remove", "no"])?;
    let cat = Catalog::open(a.get("org"))?;
    let sub = if cmd == "products" { "list" } else { a.pos.first().map(|s| s.as_str()).unwrap_or("list") };
    let arg = |i: usize, what: &str| a.pos.get(i).map(|s| s.as_str()).ok_or_else(|| format!("sourcecraft product {sub} {what}"));
    match sub {
        "list" | "ls" => {
            let all = products::load(&cat);
            let facts: Vec<Json> = facts::load(&facts::dir()).into_iter().filter_map(|(_, j)| j.ok()).collect();
            let w = products::watch(&cat, &facts);
            if a.has("json") {
                println!("{}", Json::Arr(all).pretty());
                return Ok(true);
            }
            println!("products   {}  {}", cat.org, all.len());
            for p in &all {
                let id = text(p, "id");
                let mine: Vec<&products::Warning> = w.iter().filter(|x| x.used_by.iter().any(|u| u == &id || u.starts_with(&format!("{id} ")))).collect();
                let bad = mine.iter().filter(|x| x.level == "bad").count();
                let warn = mine.iter().filter(|x| x.level == "warn").count();
                println!("  {:<20} {:<9} rev {:<4} {:>4} lines  {:>6}/year  {}{}", id, text(p, "state"), text(p, "rev"), p.get("bom").map(|b| b.as_arr().len()).unwrap_or(0), num(p, "build"), if bad + warn == 0 { "ok".to_string() } else { format!("{bad} bad, {warn} warnings") }, if p.get("hold").and_then(|h| h.as_bool()) == Some(true) { "  on hold" } else { "" });
            }
            Ok(true)
        }
        "add" => {
            let p = products::add(&cat, arg(1, "ID")?, a.get("name"), a.get("state"), a.num("build")?)?;
            println!("product    {} ({})", text(&p, "id"), text(&p, "state"));
            Ok(true)
        }
        "state" => {
            let (id, st) = (arg(1, "ID STATE")?, arg(2, "ID STATE")?);
            let was = products::set_state(&cat, id, st)?;
            println!("product    {id}: {was} -> {st}");
            Ok(true)
        }
        "hold" => {
            let id = arg(1, "ID")?;
            let hold = !a.has("no");
            let changed = products::set_hold(&cat, id, hold)?;
            println!("product    {id}: {}{}", if hold { "on hold" } else { "active" }, if changed { "" } else { " already" });
            Ok(true)
        }
        "order" => {
            let id = arg(1, "ID --on DAY --boards N")?;
            if a.has("remove") {
                products::set_order(&cat, id, None)?;
                println!("product    {id}: no order");
                return Ok(true);
            }
            let on = a.get("on").ok_or("--on DAY: the day the boards are ordered (2027-01-15)")?;
            let boards = a.num("boards")?.ok_or("--boards N: how many boards")?;
            products::set_order(&cat, id, Some((on, boards)))?;
            println!("product    {id}: an order of {boards} boards on {on}; sourcecraft watch measures its parts against it");
            Ok(true)
        }
        "set" => {
            products::set(&cat, arg(1, "ID")?, a.get("name"), a.num("build")?)?;
            println!("product    {} changed", arg(1, "ID")?);
            Ok(true)
        }
        "bom" => {
            let (id, f) = (arg(1, "ID FILE.json")?, arg(2, "ID FILE.json")?);
            let r = products::take_bom(&cat, id, Path::new(f), a.get("rev"), catalog::number_of)?;
            println!("bom        {id}: {} lines, {} parts new to {}{}", r.lines, r.new_parts, cat.org, if r.without_number > 0 { format!(", {} without a number to buy by", r.without_number) } else { String::new() });
            for w in &r.refused {
                println!("  not taken  {w}");
            }
            for c in &r.to_check {
                println!("  check      {c}");
            }
            if !r.to_check.is_empty() {
                println!("           their footprint, model or symbol changed since the board's last bill: check them on this revision");
            }
            if !r.refused.is_empty() {
                println!("           a seller's code that is not the line's part is left out: correct the field on the board, or");
                println!("           sourcecraft refresh PART --all-sellers to find the part's own code");
            }
            if r.new_parts > 0 {
                println!("           sourcecraft refresh asks the sellers about the new parts");
            }
            Ok(true)
        }
        "show" => {
            let id = arg(1, "ID")?;
            let p = products::load(&cat).into_iter().find(|p| text(p, "id").eq_ignore_ascii_case(id)).ok_or_else(|| format!("no product {id}"))?;
            if a.has("json") {
                println!("{}", p.pretty());
                return Ok(true);
            }
            println!("{}  {}  {}{}  rev {}  {}/year{}", text(&p, "id"), text(&p, "name"), text(&p, "state"), if p.get("hold").and_then(|h| h.as_bool()) == Some(true) { " (on hold)" } else { "" }, text(&p, "rev"), num(&p, "build"), p.get("order").map(|o| format!("  order: {} boards on {}", num(o, "boards"), text(o, "on"))).unwrap_or_default());
            let parts = cat.parts();
            for l in p.get("bom").map(|b| b.as_arr()).unwrap_or(&[]) {
                let part = parts.iter().find(|x| text(x, "id") == text(l, "part"));
                println!("  {:>5} {:<6} {:<22} {:<14} {}", num(l, "qty"), text(l, "part"), part.map(|x| text(x, "mpn")).unwrap_or_else(|| format!("{} {}", text(l, "value"), text(l, "footprint"))), text(l, "value"), text(l, "refs").chars().take(50).collect::<String>());
                // What may take the part's place, with its conditions: never fitted silently.
                if let Some(x) = part {
                    let gone = sourcecraft::preferred::seller_stock(x) <= 0.0;
                    for line in alternate_lines(x, &parts) {
                        println!("        {} {line}", if gone { "no seller has the part; alternate" } else { "alternate" });
                    }
                }
            }
            Ok(true)
        }
        "quote" => {
            let (id, f) = (arg(1, "ID FILE.json|- --maker NAME --total PRICE")?, arg(2, "ID FILE.json|- --maker NAME --total PRICE (or ID NUMBER --remove)")?);
            if a.has("remove") {
                let n: usize = f.parse().map_err(|_| format!("product quote {id} NUMBER --remove: the quote's number in sourcecraft product quotes {id}, not '{f}'"))?;
                let q = products::remove_quote(&cat, id, n)?;
                println!("quote      {id}: number {n}, {} for {} board(s), {} {} of {}, taken away", text(&q, "fab"), num(&q, "boards"), num(&q, "total"), text(&q, "currency"), text(&q, "on"));
                return Ok(true);
            }
            let text_in = if f == "-" {
                let mut s = String::new();
                std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(|e| e.to_string())?;
                s
            } else {
                std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?
            };
            let asked = Json::parse(&text_in).map_err(|e| format!("{f}: not what pcbcraft quote BOARD --json prints ({e})"))?;
            // The maker's own lines, as its page names them: board=31.20,assembly=80.50,parts=96.22,shipping=24
            let mut lines = Vec::new();
            for kv in a.get("lines").unwrap_or("").split(',').filter(|s| !s.trim().is_empty()) {
                let (k, v) = kv.split_once('=').ok_or_else(|| format!("--lines {kv}: NAME=PRICE, as board=31.20,assembly=80.50"))?;
                lines.push((k.trim().to_lowercase(), v.trim().parse::<f64>().map_err(|_| format!("--lines {kv}: {v} is not a price"))?));
            }
            let mut options = Vec::new();
            for kv in a.get("options").unwrap_or("").split(',').filter(|s| !s.trim().is_empty()) {
                let (k, v) = kv.split_once('=').ok_or_else(|| format!("--options {kv}: NAME=CHOICE, as finish=enig,assembly=economic"))?;
                options.push((k.trim().to_lowercase(), v.trim().to_string()));
            }
            let total = a.num("total")?.ok_or("--total PRICE: what the maker asks for all of it")?;
            // --maker was its name before fabs and the makers of parts were told apart.
            let said = products::Quoted { fab: a.get("fab").or(a.get("maker")).unwrap_or(""), total, currency: a.get("currency").unwrap_or("USD"), lines: &lines, options: &options, note: a.get("note"), on: a.get("on") };
            let q = products::quote_record(&asked, &said)?;
            let (q, rest) = products::add_quote(&cat, id, q)?;
            println!("quote      {id}: {} for {} board(s), {} {} in all, {} a board, kept", text(&q, "fab"), num(&q, "boards"), num(&q, "total"), text(&q, "currency"), num(&q, "a_board"));
            if lines.is_empty() {
                println!("           no lines: the price is learnt from what the board, the assembly, the parts and the shipping each cost (--lines NAME=PRICE,..)");
            } else if rest.abs() > 0.005 * total {
                println!("           the lines leave {rest:.2} of the total unexplained: name every line of the maker's page (--lines NAME=PRICE,..)");
            } else {
                println!("           its {} line(s) add up to the total", lines.len());
            }
            let same = products::quotes(&cat, Some(id)).iter().filter(|(_, _, o)| text(o, "fab") == text(&q, "fab") && num(o, "boards") == num(&q, "boards") && num(o, "total") == num(&q, "total")).count();
            if same > 1 {
                println!("           {same} quotes of this fab, number of boards and price are kept now: if this one was given twice, sourcecraft product quote {id} NUMBER --remove (numbers in sourcecraft product quotes {id})");
            }
            Ok(true)
        }
        "quotes" => {
            let all = products::quotes(&cat, a.pos.get(1).map(|s| s.as_str()));
            if a.has("json") {
                println!("{}", Json::Arr(all.iter().map(|(id, n, q)| { let mut j = q.clone(); j.set("product", id.as_str().into()); j.set("number", (*n).into()); j }).collect()).pretty());
                return Ok(true);
            }
            println!("quotes     {}  {}{}", cat.org, all.len(), a.pos.get(1).map(|p| format!(" of {p}")).unwrap_or_default());
            for (id, n, q) in &all {
                let f = |k: &str| q.path(&["figures", k]).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let kinds = q.get("parts").map(|p| format!(" ({} basic, {} extended)", num(p, "basic_kinds"), num(p, "extended_kinds"))).unwrap_or_default();
                println!("  {} {:<18} {:<3} rev {:<3} {:<8} {:>4} boards {:>9.2} {}  {:>8.2} a board", text(q, "on"), id, format!("#{n}"), Some(text(q, "rev")).filter(|r| !r.is_empty()).unwrap_or_else(|| "-".into()), text(q, "fab"), num(q, "boards"), num(q, "total"), text(q, "currency"), num(q, "a_board"));
                println!("             {} x {} mm, {} layers, {:.1} mm; {} parts of {} kinds{kinds}, {} + {} joints, {} side(s)", f("width"), f("height"), f("layers"), f("thickness"), f("parts_front") + f("parts_back"), f("kinds"), f("smd_joints"), f("hole_joints"), f("sides"));
                if let Some(l) = q.get("lines") {
                    println!("             {}", l.entries().map(|(k, v)| format!("{k} {}", v.as_f64().unwrap_or(0.0))).collect::<Vec<_>>().join(", "));
                }
                if let Some(o) = q.get("options") {
                    println!("             {}", o.entries().map(|(k, v)| format!("{k} {}", v.as_str().unwrap_or(""))).collect::<Vec<_>>().join(", "));
                }
                if !text(q, "note").is_empty() {
                    println!("             {}", text(q, "note"));
                }
            }
            Ok(true)
        }
        "run" => {
            let id = arg(1, "ID --fab NAME --boards N (or ID NUMBER --remove)")?;
            if a.has("remove") {
                let f = arg(2, "ID NUMBER --remove")?;
                let n: usize = f.parse().map_err(|_| format!("product run {id} NUMBER --remove: the run's number in sourcecraft product runs {id}, not '{f}'"))?;
                let r = products::remove_run(&cat, id, n)?;
                println!("run        {id}: number {n}, {} boards at {} of {}, taken away", num(&r, "boards"), text(&r, "fab"), text(&r, "on"));
                return Ok(true);
            }
            let mut options = Vec::new();
            for kv in a.get("options").unwrap_or("").split(',').filter(|s| !s.trim().is_empty()) {
                let (k, v) = kv.split_once('=').ok_or_else(|| format!("--options {kv}: NAME=CHOICE, as finish=enig,colour=green"))?;
                options.push((k.trim().to_lowercase(), v.trim().to_string()));
            }
            let (outer_oz, inner_oz) = match a.get("copper") {
                Some(c) => sourcecraft::fabs::copper(c)?,
                None => (None, None),
            };
            let layers = a.num("layers")?.map(|l| l as usize);
            let want = sourcecraft::fabs::Want { name: a.get("stackup"), layers, thickness: a.num("thickness")?, outer_oz, inner_oz };
            let fab = a.get("fab").ok_or("--fab NAME: the board fab that made them (sourcecraft fabs)")?;
            let boards = a.num("boards")?.ok_or("--boards N: how many boards were ordered")?;
            let r = products::Ran { fab, want, boards, options: &options, order: a.get("order"), note: a.get("note"), on: a.get("on") };
            let run = products::add_run(&cat, id, products::run_record(&r)?)?;
            let st = run.get("stackup").cloned().unwrap_or(Json::Null);
            println!("run        {id}: {} boards at {}, rev {}, kept", num(&run, "boards"), text(&run, "fab"), Some(text(&run, "rev")).filter(|r| !r.is_empty()).unwrap_or_else(|| "-".into()));
            println!("           {}", sourcecraft::fabs::line(&st));
            if text(&run, "order").is_empty() {
                println!("           no order number: --order NUMBER finds the fab's own record of the run later");
            }
            Ok(true)
        }
        "runs" => {
            let all = products::runs(&cat, a.pos.get(1).map(|s| s.as_str()));
            if a.has("json") {
                println!("{}", Json::Arr(all.iter().map(|(id, n, q)| { let mut j = q.clone(); j.set("product", id.as_str().into()); j.set("number", (*n).into()); j }).collect()).pretty());
                return Ok(true);
            }
            println!("runs       {}  {}{}", cat.org, all.len(), a.pos.get(1).map(|p| format!(" of {p}")).unwrap_or_default());
            for (id, n, r) in &all {
                println!("  {} {:<18} {:<3} rev {:<3} {:<8} {:>5} boards  {}", text(r, "on"), id, format!("#{n}"), Some(text(r, "rev")).filter(|r| !r.is_empty()).unwrap_or_else(|| "-".into()), text(r, "fab"), num(r, "boards"), text(r, "order"));
                println!("             {}", sourcecraft::fabs::line(r.get("stackup").unwrap_or(&Json::Null)));
                if let Some(o) = r.get("options") {
                    println!("             {}", o.entries().map(|(k, v)| format!("{k} {}", v.as_str().unwrap_or(""))).collect::<Vec<_>>().join(", "));
                }
                if !text(r, "note").is_empty() {
                    println!("             {}", text(r, "note"));
                }
            }
            Ok(true)
        }
        other => Err(format!("sourcecraft product: add, state, set, bom, quote, quotes, run, runs, show or list, not '{other}'")),
    }
}

/// The sellers of parts: how each is asked, whether the key is here, what the catalogue has from it.
fn sellers_cmd(argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["json"])?;
    // DigiKey's notices of change need the user's own consent, given once in a browser.
    if a.pos.first().map(|s| s.as_str()) == Some("digikey") && a.pos.get(1).map(|s| s.as_str()) == Some("sign-in") {
        use sourcecraft::sellers;
        match a.pos.get(2).map(|s| s.as_str()).or(a.get("code")) {
            None => {
                println!("open       {}", sellers::digikey_sign_in_url()?);
                println!("           sign in to DigiKey and allow it; the browser is then sent to {} (the redirect address of your DigiKey", sellers::redirect_uri());
                println!("           application: set DIGIKEY_REDIRECT_URI if yours is another), a page that may not open: copy its whole address and give it:");
                println!("           sourcecraft seller digikey sign-in 'ADDRESS'");
                println!("signed in  {}", if sellers::digikey_signed_in() { "yes, the notices of change are read with each refresh" } else { "not yet" });
            }
            Some(answer) => {
                sellers::digikey_sign_in(answer)?;
                println!("signed in  DigiKey's notices of change are read with each refresh (the parts of active products, once a week each)");
            }
        }
        return Ok(true);
    }
    let parts = Catalog::open(a.get("org")).map(|c| c.parts()).unwrap_or_default();
    let count = |id: &str, in_stock: bool| parts.iter().filter(|p| p.get("sources").map(|l| l.as_arr()).unwrap_or(&[]).iter().any(|s| text(s, "seller") == id && (!in_stock || num(s, "stock") > 0.0))).count();
    if a.has("json") {
        let all: Vec<Json> = catalog::sellers_json()
            .into_iter()
            .map(|mut j| {
                let id = text(&j, "id");
                j.set("parts", count(&id, false).into());
                j.set("in_stock", count(&id, true).into());
                j
            })
            .collect();
        println!("{}", Json::Arr(all).pretty());
        return Ok(true);
    }
    println!("sellers    {} ({} parts in the catalogue)", catalog::SELLER_LIST.len(), parts.len());
    for s in catalog::SELLER_LIST {
        let how = match (s.how, catalog::seller_ready(s.id)) {
            ("key", Some(true)) if s.daily > 0 => format!("asked with your key, {} questions a day: a refresh of everything asks it about the parts of active products", s.daily),
            ("key", Some(true)) => "asked with your key".to_string(),
            ("key", _) => format!("not asked: no key here ({})", s.key),
            ("open", _) => "asked from its public search, slowly".to_string(),
            _ => "not read yet: links and codes are recorded".to_string(),
        };
        println!("  {:<9} {:<9} {:>4} parts, {:>4} in stock   {how}", s.id, s.name, count(s.id, false), count(s.id, true));
    }
    Ok(true)
}

/// Under a layer count's limits: what the fab wishes beside each least, and the rest it gives.
fn layer_margins(m: &Json, w: Option<&Json>) {
    let n = |j: &Json, k: &str| j.get(k).and_then(|v| v.as_f64());
    if let Some(w) = w {
        let pairs: Vec<String> = [("ring", "ring of a plated pad"), ("pth_to_track", "plated pad's hole to track"), ("via_dia_over_drill", "via pad over its hole")]
            .iter()
            .filter_map(|(k, name)| Some(format!("{name} {} (least {})", n(w, k)?, n(m, k)?)))
            .collect();
        if !pairs.is_empty() {
            println!("             wished: {} mm", pairs.join(", "));
        }
    }
    if let Some(s) = n(m, "same_net_space") {
        println!("             same net's tracks {} apart or joined; copper to a V-cut edge {}; mask opening to a track {}; smallest pad {} mm", s, num(m, "edge_vcut"), num(m, "mask_to_track"), num(m, "smd_pad"));
    }
}

/// What a fab says beyond its smallest features: what costs more, its tolerances, its solder mask
/// and print, and how it assembles.
fn fab_margins(f: &sourcecraft::fabs::Fab) {
    let p = &f.profile;
    let n = |j: &Json, k: &str| j.get(k).and_then(|v| v.as_f64());
    if let Some(v) = p.get("via") {
        let pair = |k: &str| v.get(k).map(|s| format!("{}/{}", num(s, "drill"), num(s, "dia")));
        let extra: Vec<String> = v.get("extra_cost").map(|e| e.as_arr()).unwrap_or(&[]).iter().map(|e| match n(e, "dia_under") { Some(d) => format!("a hole of {} or less with a pad under {d}", num(e, "drill_at_most")), None => format!("a hole of {} or less", num(e, "drill_at_most")) }).collect();
        println!("  vias: smallest {} mm{}; extra cost for {}", pair("smallest").unwrap_or_default(), v.get("smallest_thin").map(|t| format!(" ({}/{} on boards up to {} mm with {})", num(t, "drill"), num(t, "dia"), num(t, "max_thickness"), text(t, "finish"))).unwrap_or_default(), extra.join(", or "));
    }
    if let Some(c) = p.path(&["copper", "track_space"]) {
        let rows: Vec<String> = c.as_arr().iter().map(|r| format!("{} oz {} {}", num(r, "oz"), if num(r, "layers") <= 2.0 { "2 layers" } else { "more layers" }, num(r, "min"))).collect();
        println!("  track and space by outer copper: {} mm", rows.join(", "));
    }
    if let Some(t) = p.get("tolerances") {
        let h = t.get("hole").map(|h| h.as_arr()).unwrap_or(&[]);
        let mut v = Vec::new();
        let mut say = |key: &str, before: &str, after: &str| {
            if n(t, key).is_some() {
                v.push(format!("{before}{}{after}", num(t, key)));
            }
        };
        say("track_width_pct", "track width ±", " %");
        say("hole_position", "hole's place ±", " mm");
        say("plating_um", "plating in holes ", " µm");
        say("outline", "outline ±", " mm");
        say("vcut", "V-cut ±", " mm");
        say("thickness_pct", "thickness ±", " %");
        say("impedance_pct", "impedance ±", " %");
        if let [up, down] = h {
            v.push(format!("hole +{}/{} mm", up.as_f64().unwrap_or(0.0), down.as_f64().unwrap_or(0.0)));
        }
        println!("  tolerances: {}", v.join(", "));
    }
    if let Some(m) = p.get("mask") {
        let gaps: Vec<String> = m.get("bridge_needs_gap").map(|g| g.as_arr()).unwrap_or(&[]).iter().map(|g| { let c: Vec<&str> = g.get("colours").map(|c| c.as_arr().iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default(); format!("{} oz {} {}", num(g, "oz"), if c.is_empty() { "any colour".to_string() } else { c.join("/") }, num(g, "gap")) }).collect();
        let opening = if num(m, "expansion") == 0.0 { "the pad's own size".to_string() } else { format!("{} mm wider than the pad", num(m, "expansion")) };
        println!("  solder mask: opening {opening}; a bridge between pads needs a gap of: {} mm", gaps.join(", "));
    }
    if let Some(s) = p.get("silk") {
        println!("  print: line {} mm, text {} mm high{}", num(s, "line"), num(s, "height"), n(s, "to_pad").map(|d| format!(", {d} mm from a pad")).unwrap_or_default());
    }
    if let Some(m) = p.get("metal_core") {
        let list = |k: &str| m.get(k).map(|a| a.as_arr().iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.as_f64().unwrap_or(0.0).to_string())).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        println!("  metal core: {}, {} layers, dielectric {} W/mK, {} µm on 1 layer", list("base"), list("layers"), list("conductivity"), list("dielectric_um"));
        for st in m.get("structures").map(|s| s.as_arr()).unwrap_or(&[]) {
            println!("    {} layers, {}: {}{}", num(st, "layers"), text(st, "name"), text(st, "what"), if st.get("default").and_then(|d| d.as_bool()) == Some(true) { " (the order form's default)" } else { "" });
        }
        if let Some(q) = m.get("prices") {
            println!("    prices seen {}, {} boards, without {}: {}", text(q, "on"), num(q, "boards"), text(q, "without"), text(q, "what"));
            for r in q.get("rows").map(|r| r.as_arr()).unwrap_or(&[]) {
                let b: Vec<String> = r.get("board").map(|b| b.as_arr().iter().map(|x| x.as_f64().unwrap_or(0.0).to_string()).collect()).unwrap_or_default();
                println!("    {:<12} aluminium 1 layer {:>8.2}, 2 layers {:>8.2}, FR-4 2 layers {:>8.2} {}", b.join(" x "), num(r, "aluminium_1"), num(r, "aluminium_2"), num(r, "fr4_2"), text(q, "currency"));
            }
        }
    }
    if let Some(a) = p.get("assembly") {
        for (kind, k) in a.get("kinds").map(|k| k.entries().collect::<Vec<_>>()).unwrap_or_default() {
            let range = |key: &str| k.get(key).map(|r| r.as_arr().iter().filter_map(|x| x.as_f64()).map(|x| x.to_string()).collect::<Vec<_>>());
            let layers = range("layers").map(|l| if kind == "economic" { l.join(", ") } else { l.join(" to ") }).unwrap_or_default();
            println!("  assembly, {kind}: {} side{}, {layers} layers{}, parts from {}, pin pitch from {} mm (BGA {}), paste inspected: {}, rails and fiducials: {}", num(k, "sides"), if num(k, "sides") > 1.0 { "s" } else { "" }, range("thickness").map(|t| format!(", {} mm thick", t.join(" to "))).unwrap_or_default(), text(k, "smallest_chip"), num(k, "pin_pitch"), num(k, "bga_pitch"), if k.get("paste_inspection").and_then(|b| b.as_bool()) == Some(true) { "yes" } else { "no" }, if k.get("rails").and_then(|b| b.as_bool()) == Some(true) { "needed" } else { "not needed" });
        }
        if let (Some(r), Some(fd)) = (a.get("rails"), a.get("fiducial")) {
            println!("  rails {} mm wide; fiducials: copper {} mm in a mask opening of {} mm, {} mm from the edge", num(r, "width"), num(fd, "copper"), num(fd, "opening"), num(fd, "to_edge"));
        }
        if let Some(pk) = a.path(&["spacing", "packages"]) {
            println!("  between parts (sourcecraft fab spacing {} A B): {} mm for the smallest chips up to {} mm between BGAs; kinds {}", f.id, f.spacing("0402", "0402").unwrap_or(0.0), f.spacing("BGA", "BGA").unwrap_or(0.0), pk.as_arr().iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "));
        }
    }
}

fn fab_cmd(cmd: &str, argv: &[String]) -> Result<bool, String> {
    use sourcecraft::fabs;
    let a = Args::parse(argv, &["json"])?;
    let sub = if cmd == "fabs" { "list" } else { a.pos.first().map(|s| s.as_str()).unwrap_or("list") };
    let name = || a.pos.get(1).map(|s| s.as_str()).ok_or_else(|| format!("sourcecraft fab {sub} NAME: one of {}", fabs::names().join(", ")));
    match sub {
        "list" | "ls" => {
            let all: Vec<fabs::Fab> = fabs::names().iter().map(|n| fabs::load(n)).collect::<Result<_, _>>()?;
            if a.has("json") {
                println!("{}", Json::Arr(all.iter().map(|f| Json::obj(vec![("id", f.id.as_str().into()), ("name", f.name().into()), ("layers", Json::Arr(f.layer_counts().into_iter().map(|l| (l as f64).into()).collect())), ("stackups", (f.stackups.len() as f64).into())])).collect()).pretty());
                return Ok(true);
            }
            println!("fabs       {}", all.len());
            for f in &all {
                println!("  {:<10} {:<10} {} build-ups, {} layers  {}", f.id, f.name(), f.stackups.len(), f.layer_counts().iter().map(|l| l.to_string()).collect::<Vec<_>>().join(", "), text(&f.profile, "checked"));
            }
            Ok(true)
        }
        "show" => {
            let f = fabs::load(name()?)?;
            let layers = a.num("layers")?.map(|l| l as usize);
            if a.has("json") {
                let mut j = f.profile.clone();
                if let Some(l) = layers {
                    j = f.limits(l).cloned().ok_or_else(|| format!("{} gives no limits for {l} layers", f.name()))?;
                }
                println!("{}", j.pretty());
                return Ok(true);
            }
            println!("{}  {}  checked {}", f.name(), text(&f.profile, "kind"), text(&f.profile, "checked"));
            println!("  {}", text(&f.profile, "service"));
            // Layer counts the fab gives the same limits for are one line: 4 to 12 layers.
            let counts = layers.map(|l| vec![l]).unwrap_or_else(|| f.layer_counts());
            let mut groups: Vec<(usize, usize)> = Vec::new();
            for &l in &counts {
                let same = |a: Option<&Json>, b: Option<&Json>| match (a, b) { (Some(x), Some(y)) => std::ptr::eq(x, y), (None, None) => true, _ => false };
                match groups.last_mut() {
                    Some(g) if same(f.limits(g.0), f.limits(l)) && same(f.wished(g.0), f.wished(l)) => g.1 = l,
                    _ => groups.push((l, l)),
                }
            }
            for (l, last) in groups {
                let Some(m) = f.limits(l) else { continue };
                let named = if l == last { format!("{l:>2} layers") } else { format!("{l}-{last} layers") };
                println!("  {named:<10} track {} space {} via {}/{} edge {} hole to hole {} mm", num(m, "track"), num(m, "space"), num(m, "via_drill"), num(m, "via_dia"), num(m, "edge"), num(m, "hole_to_hole"));
                // From a hole's wall to copper of another net, where the fab gives it.
                if m.get("hole_to_track").is_some() {
                    let inner = if m.get("hole_to_inner_copper").is_some() { format!("; on inner layers to copper: via {} plated pad {}", num(m, "hole_to_inner_copper"), num(m, "pth_to_inner_copper")) } else { String::new() };
                    println!("             hole to track: via {} plated pad {} unplated {}{inner}; pad hole to pad hole {} mm", num(m, "hole_to_track"), num(m, "pth_to_track"), num(m, "npth_to_track"), num(m, "pad_hole_to_hole"));
                }
                layer_margins(m, f.wished(l));
            }
            fab_margins(&f);
            if let Some(v) = f.profile.get("via_in_pad") {
                let d = v.get("via").map(|d| d.as_arr()).unwrap_or(&[]);
                println!("  vias in pads: {}, the default from {} layers, vias {} to {} mm", text(v, "fill"), num(v, "default_from_layers"), d.first().and_then(|x| x.as_f64()).unwrap_or(0.0), d.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0));
            }
            for n in f.profile.get("notes").map(|n| n.as_arr()).unwrap_or(&[]) {
                println!("  - {}", n.as_str().unwrap_or(""));
            }
            for s in f.profile.get("sources").map(|n| n.as_arr()).unwrap_or(&[]) {
                println!("  {}", s.as_str().unwrap_or(""));
            }
            Ok(true)
        }
        "stackups" | "stackup" => {
            let f = fabs::load(name()?)?;
            let (outer_oz, inner_oz) = match a.get("copper") {
                Some(c) => fabs::copper(c)?,
                None => (None, None),
            };
            let w = fabs::Want { name: a.get("stackup"), layers: a.num("layers")?.map(|l| l as usize), thickness: a.num("thickness")?, outer_oz, inner_oz };
            let all = f.stackups(&w);
            if a.has("json") {
                println!("{}", Json::Arr(all.into_iter().cloned().collect()).pretty());
                return Ok(true);
            }
            println!("stackups   {}  {}", f.name(), all.len());
            for st in &all {
                println!("  {}", fabs::line(st));
            }
            if all.len() == 1 {
                for p in all[0].get("stack").map(|s| s.as_arr()).unwrap_or(&[]) {
                    println!("    {:<8} {:>7.4} mm  {} {}", text(p, "type"), num(p, "thickness"), text(p, "material"), p.get("epsilon_r").and_then(|e| e.as_f64()).map(|e| format!("εr {e}")).unwrap_or_default());
                }
            }
            Ok(!all.is_empty())
        }
        "spacing" => {
            let f = fabs::load(name()?)?;
            let (x, y) = match (a.pos.get(2), a.pos.get(3)) {
                (Some(x), Some(y)) => (x, y),
                _ => return Err(format!("sourcecraft fab spacing {} PACKAGE PACKAGE: two packages (0402, QFN-24, SOIC-8, SOT-23, BGA …)", f.id)),
            };
            let (kx, ky) = (fabs::package_kind(x), fabs::package_kind(y));
            match f.spacing(x, y) {
                Some(mm) => {
                    if a.has("json") {
                        println!("{}", Json::obj(vec![("a", kx.as_str().into()), ("b", ky.as_str().into()), ("spacing", mm.into())]).pretty());
                    } else {
                        println!("spacing    {} assembles {kx} and {ky} no closer than {mm} mm, edge to edge (its recommended least)", f.name());
                    }
                    Ok(true)
                }
                None => {
                    println!("spacing    {} gives no spacing for {kx} and {ky}", f.name());
                    Ok(false)
                }
            }
        }
        other => Err(format!("sourcecraft fab: show, stackups or spacing, not '{other}'")),
    }
}

fn watch_cmd(argv: &[String]) -> Result<bool, String> {
    use sourcecraft::products;
    let a = Args::parse(argv, &["json", "keep"])?;
    let cat = Catalog::open(a.get("org"))?;
    let dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(facts::dir);
    let facts: Vec<Json> = facts::load(&dir).into_iter().filter_map(|(_, j)| j.ok()).collect();
    let w = products::watch(&cat, &facts);
    let parts = cat.parts();
    let mpn = |id: &str| parts.iter().find(|p| text(p, "id") == id).map(|p| text(p, "mpn")).unwrap_or_default();
    let line = |x: &products::Warning| format!("{:<5} {} {:<22} {}{}", x.level, if x.part.is_empty() { "     " } else { &x.part }, mpn(&x.part), x.what, if x.used_by.is_empty() { String::new() } else { format!("  [{}]", x.used_by.join(", ")) });
    if a.has("keep") {
        let (new, gone) = products::keep_watch(&cat, &w)?;
        if a.has("json") {
            println!("{}", Json::obj(vec![("new", Json::Arr(new.iter().map(|x| x.to_json()).collect())), ("gone", Json::Arr(gone.iter().map(|g| g.as_str().into()).collect())), ("all", w.len().into())]).pretty());
            return Ok(true);
        }
        println!("watch      {}: {} warnings, {} new, {} gone", cat.org, w.len(), new.len(), gone.len());
        for x in &new {
            println!("  new  {}", line(x));
        }
        for g in &gone {
            println!("  gone {g}");
        }
        return Ok(true);
    }
    if a.has("json") {
        println!("{}", Json::Arr(w.iter().map(|x| x.to_json()).collect()).pretty());
        return Ok(true);
    }
    println!("watch      {}: {} warnings", cat.org, w.len());
    for x in &w {
        println!("  {}", line(x));
    }
    Ok(true)
}

fn bom_cmd(argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &[])?;
    let f = a.pos.first().ok_or("sourcecraft bom FILE.json (from pcbcraft bom --json), or - for standard input")?;
    let text_in = if f == "-" {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut s).map_err(|e| e.to_string())?;
        s
    } else {
        std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?
    };
    let bom = Json::parse(&text_in)?;
    let dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(facts::dir);
    let facts: Vec<Json> = facts::load(&dir).into_iter().filter_map(|(_, j)| j.ok()).collect();
    // No catalogue is no fault here: the view shows the facts and the board's own numbers.
    let cat = Catalog::open(a.get("org")).ok();
    let watch = cat.as_ref().map(|c| sourcecraft::products::watch(c, &facts)).unwrap_or_default();
    println!("{}", sourcecraft::bom::enrich(&bom, cat.as_ref(), &facts, &watch).write());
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
            println!("facts      {} parts in {}, {}", all.len(), sourcecraft::store::where_is(&dir), if bad == 0 { "all good".to_string() } else { format!("{bad} with faults") });
            Ok(bad == 0)
        }
        "show" => {
            let mpn = a.pos.get(1).ok_or("sourcecraft facts show NUMBER")?;
            let whose = facts::makers(&dir, mpn);
            if a.get("maker").is_none() && whose.len() > 1 {
                return Err(format!("{} makers' facts of {mpn} ({}): say which with --maker", whose.len(), whose.join(", ")));
            }
            let j = facts::find(&dir, mpn, a.get("maker")).ok_or_else(|| format!("no facts for {mpn} in {}", sourcecraft::store::where_is(&dir)))?;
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
            for f in j.get("symbols").map(|f| f.as_arr()).unwrap_or(&[]) {
                println!("  symbol     {}", f.as_str().unwrap_or(""));
            }
            for d in j.get("design").map(|f| f.as_arr()).unwrap_or(&[]) {
                println!("  design     {}", d.as_str().unwrap_or(""));
            }
            for r in j.get("read").map(|r| r.as_arr()).unwrap_or(&[]) {
                let what: Vec<&str> = r.get("facts").map(|f| f.as_arr()).unwrap_or(&[]).iter().filter_map(|f| f.as_str()).collect();
                println!("  read       {} {}: {} ({})", text(r, "on"), what.join(", "), text(r, "doc"), text(r, "where"));
            }
            Ok(true)
        }
        "put" => {
            let f = a.pos.get(1).ok_or("sourcecraft facts put FILE.json")?;
            let j = Json::parse(&std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?).map_err(|e| format!("{f}: not JSON ({e})"))?;
            let (maker, mpn) = (text(&j, "maker"), text(&j, "mpn"));
            if maker.is_empty() || mpn.is_empty() {
                return Err(format!("{f}: the facts name the part (mpn) and its maker (maker)"));
            }
            let to = dir.join(facts::slug(&maker)).join(format!("{}.json", facts::slug(&mpn)));
            let why = facts::check(&to, &j);
            if !why.is_empty() {
                println!("{f}");
                for w in why {
                    println!("  {w}");
                }
                println!("facts      not kept: {mpn} has faults");
                return Ok(false);
            }
            // Read first: what is written replaces what was read, not what someone wrote meanwhile.
            let was = sourcecraft::store::read(&to);
            sourcecraft::store::make_dir(to.parent().unwrap_or(&dir))?;
            sourcecraft::store::write(&to, &j.pretty())?;
            sourcecraft::store::note_change(None, &format!("Facts of {mpn} ({maker})"))?;
            println!("facts      {mpn} ({maker}) {} in {}", if was.is_some() { "brought up to date" } else { "kept" }, sourcecraft::store::where_is(&to));
            Ok(true)
        }
        "dump" => {
            let to = a.pos.get(1).ok_or("sourcecraft facts dump DIR")?;
            let (all, changed, extra) = sourcecraft::transfer::dump(&dir, Path::new(to), "json")?;
            println!("facts      {all} parts written to {to}, {changed} new or changed");
            for f in &extra {
                println!("  only in {to}: {}", f.display());
            }
            Ok(true)
        }
        other => Err(format!("sourcecraft facts: check, show, put or dump, not '{other}'")),
    }
}

/// `sourcecraft lookup NUMBER`: everything known about a part, and what is still missing. False
/// (exit 1) when something is: the part is to be looked up, once, and what is found written down.
fn lookup_cmd(argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["json"])?;
    let word = a.pos.first().ok_or("sourcecraft lookup NUMBER [--org ORG] [--json]")?;
    let dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(facts::dir);
    // Without a catalogue to look in (none yet, or several and none named) the facts still answer.
    let (cat, why) = match Catalog::open(a.get("org")) {
        Ok(c) => (Some(c), String::new()),
        Err(e) if a.get("org").is_some() => return Err(e),
        Err(e) => (None, e),
    };
    // Drawings only from the parts library: its index must be of today, and asked again for a part it lacks.
    if let Some(c) = cat.as_ref().filter(|c| sourcecraft::partslib::only(c)) {
        let p = c.find(word).unwrap_or_else(|| Json::obj(vec![("mpn", word.as_str().into()), ("maker", a.get("maker").unwrap_or("").into())]));
        if let Err(e) = sourcecraft::partslib::index_for(&p) {
            eprintln!("sourcecraft: {e}");
        }
    }
    let j = sourcecraft::lookup::lookup(cat.as_ref(), &dir, &sourcecraft::digest::dir(), word, a.get("maker"));
    let complete = j.get("missing").map(|m| m.as_arr().is_empty()).unwrap_or(false);
    if a.has("json") {
        println!("{}", j.pretty());
        return Ok(complete);
    }
    let fact = j.get("facts");
    let k = j.get("catalogue");
    println!("{}  {}", text(&j, "number"), fact.map(|f| text(f, "maker")).filter(|m| !m.is_empty()).or_else(|| k.map(|k| text(k, "maker"))).unwrap_or_default());
    let what = fact.map(|f| text(f, "description")).filter(|d| !d.is_empty()).or_else(|| k.map(|k| text(k, "description"))).unwrap_or_default();
    if !what.is_empty() {
        println!("  {what}");
    }
    for o in j.get("others").map(|o| o.as_arr()).unwrap_or(&[]) {
        println!("  other      {}: another maker's part of the same number", format!("{} {}", text(o, "maker"), text(o, "id")).trim());
    }
    match k {
        Some(k) => {
            println!("  catalogue  {} {}{}{}{}", text(k, "org"), text(k, "id"), if k.get("preferred").and_then(|v| v.as_bool()) == Some(true) { ", preferred" } else { "" }, if k.get("generic").and_then(|v| v.as_bool()) == Some(true) { ", generic" } else { "" }, if num(k, "shelf") > 0.0 { format!(", {} on the shelf", num(k, "shelf")) } else { String::new() });
            for s in k.get("sellers").map(|s| s.as_arr()).unwrap_or(&[]) {
                println!("  {:<10} {:<24} stock {:<9} {} {}", text(s, "seller"), text(s, "code"), num(s, "stock"), num(s, "price"), text(s, "currency"));
            }
            for x in k.get("alternates").map(|s| s.as_arr()).unwrap_or(&[]) {
                println!("  alternate  {} {}", x.as_str().map(String::from).unwrap_or_else(|| text(x, "mpn")), text(x, "kind"));
            }
            for f in ["lifecycle", "note"] {
                if !text(k, f).is_empty() {
                    println!("  {f:<10} {}", text(k, f));
                }
            }
        }
        None if cat.is_none() => println!("  catalogue  not looked in ({why})"),
        None => {}
    }
    if let Some(f) = fact {
        if let Some(p) = f.get("package") {
            println!("  package    {}{}", text(p, "name"), p.get("pins").and_then(|v| v.as_f64()).map(|n| format!(", {n} pins")).unwrap_or_default());
        }
        if !text(f, "marking").is_empty() {
            println!("  marking    {}", text(f, "marking"));
        }
        for d in f.get("design").map(|d| d.as_arr()).unwrap_or(&[]) {
            println!("  design     {}", d.as_str().unwrap_or(""));
        }
    }
    for f in ["symbol", "footprint", "datasheet"] {
        if !text(&j, f).is_empty() {
            println!("  {f:<10} {}", text(&j, f));
        }
    }
    if let Some(d) = j.get("digest") {
        println!("  digest     {} ({} lines, read {}): sourcecraft digest {}", text(d, "file"), num(d, "lines"), text(d, "read"), text(&j, "number"));
    }
    if let Some(l) = j.get("library") {
        let s = text(l, "status");
        println!("  library    {}: symbol, footprint {} and 3D model, free{}", text(l, "page"), text(l, "footprint"), if s.is_empty() { String::new() } else { format!("; {s}, says the maker") });
        for d in l.get("docs").map(|d| d.as_arr()).unwrap_or(&[]) {
            println!("  {:<10} {}: sourcecraft parts notes {}", if text(d, "kind") == "kit" { "maker's use" } else { "errata" }, text(d, "title"), text(l, "id"));
        }
    }
    if !text(&j, "use").is_empty() {
        println!("  use        {}", text(&j, "use"));
    }
    for m in j.get("missing").map(|m| m.as_arr()).unwrap_or(&[]) {
        println!("  missing    {}", m.as_str().unwrap_or(""));
    }
    if !text(&j, "hint").is_empty() {
        println!("  hint       {}", text(&j, "hint"));
    }
    if complete {
        println!("  nothing missing: no need to look this part up again");
    }
    Ok(complete)
}

/// `sourcecraft digest NUMBER`: the datasheet of a part as it was read once and written down.
/// `--path` says where its file is, or is to be written; `check` checks every digest.
fn digest_cmd(argv: &[String]) -> Result<bool, String> {
    use sourcecraft::digest;
    let a = Args::parse(argv, &["path"])?;
    let dir = a.get("digests").map(std::path::PathBuf::from).unwrap_or_else(digest::dir);
    let word = a.pos.first().ok_or("sourcecraft digest NUMBER | sourcecraft digest put FILE.md | sourcecraft digest check")?;
    if word == "put" {
        let f = a.pos.get(1).ok_or("sourcecraft digest put FILE.md")?;
        let body = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
        // The first line names the part and its maker: # NUMBER (Maker).
        let title = body.lines().next().unwrap_or("").strip_prefix("# ").unwrap_or("").trim();
        let number = title.split_whitespace().next().unwrap_or("");
        let maker = a.get("maker").map(String::from).or_else(|| title.find('(').and_then(|i| title.rfind(')').filter(|j| *j > i).map(|j| title[i + 1..j].trim().to_string()))).unwrap_or_default();
        if number.is_empty() || maker.is_empty() {
            return Err(format!("{f}: the first line of a digest is '# NUMBER (Maker)'"));
        }
        let to = digest::path(&dir, &maker, number);
        let why = digest::check(&to, &body);
        if !why.is_empty() {
            println!("{f}");
            for w in why {
                println!("  {w}");
            }
            println!("digests    not kept: {number} has faults");
            return Ok(false);
        }
        let was = sourcecraft::store::read(&to);
        sourcecraft::store::make_dir(to.parent().unwrap_or(&dir))?;
        sourcecraft::store::write(&to, &body)?;
        sourcecraft::store::note_change(None, &format!("Digest of {number} ({maker})"))?;
        println!("digests    {number} ({maker}), {} lines, {} in {}", body.lines().count(), if was.is_some() { "brought up to date" } else { "kept" }, sourcecraft::store::where_is(&to));
        return Ok(true);
    }
    if word == "check" {
        let all = digest::all(&dir);
        let mut bad = 0;
        for f in &all {
            let why = digest::check(f, &sourcecraft::store::read(f).unwrap_or_default());
            if !why.is_empty() {
                bad += 1;
                println!("{}", f.display());
                for w in why {
                    println!("  {w}");
                }
            }
        }
        println!("digests    {} parts in {}, {}", all.len(), sourcecraft::store::where_is(&dir), if bad == 0 { "all good".to_string() } else { format!("{bad} with faults") });
        return Ok(bad == 0);
    }
    let whose = digest::makers(&dir, word);
    if a.get("maker").is_none() && whose.len() > 1 {
        return Err(format!("{} makers' digests of {word} ({}): say which with --maker", whose.len(), whose.join(", ")));
    }
    let found = digest::find(&dir, word, a.get("maker"));
    if a.has("path") {
        if sourcecraft::store::in_db(&dir) {
            return Err("the digests are kept in the database, not in files: write the digest to a file of your own and sourcecraft digest put FILE.md".into());
        }
        // Where it is, or where to write it: the maker's folder is made ready.
        let f = match found {
            Some(f) => f,
            None => {
                let known = facts::find(&facts::dir(), word, a.get("maker")).map(|f| (text(&f, "maker"), text(&f, "mpn"))).or_else(|| Catalog::open(a.get("org")).ok().and_then(|c| c.find(word)).map(|p| (text(&p, "maker"), text(&p, "mpn"))));
                let maker = a.get("maker").map(String::from).or_else(|| known.as_ref().map(|k| k.0.clone())).filter(|m| !m.is_empty()).ok_or_else(|| format!("whose part is {word}? --maker NAME (neither the facts nor the catalogue say)"))?;
                let f = digest::path(&dir, &maker, &known.map(|k| k.1).filter(|m| !m.is_empty()).unwrap_or_else(|| word.to_string()));
                std::fs::create_dir_all(f.parent().unwrap_or(&dir)).map_err(|e| format!("{}: {e}", f.display()))?;
                f
            }
        };
        println!("{}", f.display());
        return Ok(true);
    }
    match found {
        Some(f) => {
            print!("{}", sourcecraft::store::read(&f).ok_or_else(|| format!("{}: cannot be read", f.display()))?);
            Ok(true)
        }
        None => {
            eprintln!("sourcecraft: nobody has written down the datasheet of {word} yet; write it to a file and sourcecraft digest put FILE.md");
            Ok(false)
        }
    }
}

/// `sourcecraft db`: the database as the store: where it is and what it holds, its tables made,
/// a home of files taken in, everything written out as files, the last changes.
fn db_cmd(argv: &[String]) -> Result<bool, String> {
    use sourcecraft::transfer;
    let a = Args::parse(argv, &["json", "replace"])?;
    let sub = a.pos.first().map(|s| s.as_str()).unwrap_or("status");
    let Some(d) = sourcecraft::db::get() else {
        println!("store      files in {}", sourcecraft::home().display());
        println!("           no database is set: SOURCECRAFT_DB, or \"db\" in {}", sourcecraft::home().join("settings.json").display());
        return Ok(sub == "status");
    };
    match sub {
        "status" => {
            println!("store      database {}", d.place());
            d.hello()?;
            let s = transfer::status(d)?;
            if a.has("json") {
                println!("{}", s.pretty());
                return Ok(true);
            }
            println!("tables     migration {}", s.get("version").map(|v| v.write()).unwrap_or_default());
            for o in s.get("orgs").map(|o| o.as_arr()).unwrap_or(&[]) {
                println!("  {:<14} {:>5} parts  {:>7} lines of price history  {} documents", text(o, "org"), num(o, "parts"), num(o, "prices"), num(o, "docs"));
            }
            println!("facts      {}", num(&s, "facts"));
            println!("digests    {}", num(&s, "digests"));
            if let Some(l) = s.get("last").filter(|l| !text(l, "at").is_empty()) {
                println!("changes    {}, the last {} {} {}: {}", num(&s, "changes"), text(l, "at"), text(l, "org"), text(l, "who"), text(l, "message"));
            }
            Ok(true)
        }
        "init" | "migrate" => {
            let ran = d.init()?;
            for m in &ran {
                println!("migration  {m}");
            }
            println!("database   at migration {} in {}{}", d.hello()?, d.place(), if ran.is_empty() { " (nothing to do)" } else { "" });
            Ok(true)
        }
        "import" => {
            d.hello()?;
            let home = a.get("from").map(std::path::PathBuf::from).unwrap_or_else(sourcecraft::home);
            let facts_dir = a.get("facts").map(std::path::PathBuf::from).unwrap_or_else(|| home.join("facts"));
            let digests = a.get("digests").map(std::path::PathBuf::from).unwrap_or_else(|| home.join("digests"));
            let m = transfer::import(d, &home, &facts_dir, &digests, a.has("replace"))?;
            println!("import     {} into {}", home.display(), d.place());
            for (org, parts, lines, docs) in &m.orgs {
                println!("  {org:<14} {parts:>5} parts  {lines:>7} lines of price history  {docs} documents");
            }
            for org in &m.there {
                println!("  {org:<14} there already, left as it is (--replace: the files win)");
            }
            println!("  facts      {} taken in, {} there already", m.facts, m.facts_there);
            println!("  digests    {} taken in, {} there already", m.digests, m.digests_there);
            for f in &m.faults {
                println!("  not taken  {f}");
            }
            Ok(m.faults.is_empty())
        }
        "export" => {
            d.hello()?;
            let to = a.pos.get(1).ok_or("sourcecraft db export DIR")?;
            let m = transfer::export(&sourcecraft::home(), Path::new(to))?;
            println!("export     {} into {to}", d.place());
            for (org, parts, lines, docs) in &m.orgs {
                println!("  {org:<14} {parts:>5} parts  {lines:>7} lines of price history  {docs} documents");
            }
            println!("  facts      {}", m.facts);
            println!("  digests    {}", m.digests);
            Ok(true)
        }
        "log" => {
            d.hello()?;
            let n = a.pos.get(1).and_then(|n| n.parse::<usize>().ok()).unwrap_or(20);
            let rows = transfer::log(d, a.get("org"), n)?;
            if a.has("json") {
                println!("{}", Json::Arr(rows).pretty());
                return Ok(true);
            }
            for r in &rows {
                println!("{}  {:<12} {:<22} {}", text(r, "at"), text(r, "org"), text(r, "who"), text(r, "message"));
            }
            Ok(true)
        }
        other => Err(format!("sourcecraft db: status, init, import, export or log, not '{other}'")),
    }
}

/// `sourcecraft cad PART [--symbol LIB:NAME] [--footprint LIB:NAME] [--model NAME]`: the
/// organisation's own symbol, footprint and 3D model of a part, where KiCad's libraries have none
/// that fits or the organisation draws its own.
/// `sourcecraft parts`: the public parts library, and its parts into a project.
fn parts_cmd(argv: &[String]) -> Result<bool, String> {
    use sourcecraft::partslib;
    let a = Args::parse(argv, &["json", "write"])?;
    let line = |p: &Json| {
        let s = partslib::status(p);
        println!("{:<24} {}{}{}", text(p, "id"), text(p, "title"), if text(p, "maker").is_empty() { String::new() } else { format!("  [{}]", text(p, "maker")) }, if s.is_empty() || s == "active" { String::new() } else { format!("  {s}, says the maker") });
    };
    match a.pos.first().map(|s| s.as_str()) {
        None => match (partslib::address(), partslib::kept()) {
            (None, _) => println!("library    turned off here (SOURCECRAFT_PARTS, or \"parts\" in settings.json, is none)"),
            (Some(at), None) => println!("library    {at}, not asked yet: sourcecraft parts sync"),
            (Some(at), Some(j)) => println!("library    {at}, {} parts, asked {}", j.get("parts").map(|p| p.as_arr().len()).unwrap_or(0), text(&j, "on")),
        },
        Some("sync") => println!("library    {}: {}", partslib::address().unwrap_or_default(), partslib::sync()?.1),
        Some("wanted") => {
            let cat = Catalog::open(a.get("org"))?;
            let i = partslib::sync()?.0;
            let active = sourcecraft::products::active_parts(&cat).unwrap_or_default();
            let out = partslib::wanted(&i, &cat.parts(), &|id| active.contains(id));
            if a.has("json") {
                println!("{}", Json::Arr(out).pretty());
                return Ok(true);
            }
            for p in &out {
                let yes = |k: &str| p.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
                println!("{:<7} {:<26} {:<26} {}{}", text(p, "id"), text(p, "mpn"), text(p, "maker"), text(p, "package"), if yes("in_products") { "  in a product" } else if yes("preferred") { "  preferred" } else { "" });
            }
            println!("wanted     {} parts of {} are not in the parts library yet", out.len(), cat.org);
        }
        Some("find") => {
            let i = partslib::index()?;
            let found = partslib::search(&i, &a.pos[1..]);
            if a.has("json") {
                println!("{}", Json::Arr(found.iter().map(|p| partslib::brief(p)).collect()).pretty());
            } else {
                found.iter().for_each(|p| line(p));
                if found.is_empty() {
                    println!("nothing by that name: a missing part can be asked for on {}", partslib::address().unwrap_or_default());
                }
            }
            return Ok(!found.is_empty());
        }
        Some("notes") => {
            let w = a.pos.get(1).ok_or("sourcecraft parts notes NUMBER [--maker M]")?;
            let i = partslib::index()?;
            let p = partslib::find(&i, w, a.get("maker")).ok_or_else(|| format!("{w}: not in the parts library"))?;
            let papers = partslib::papers(p);
            for (id, _) in &papers {
                println!("{}", partslib::paper(id)?);
            }
            if papers.is_empty() {
                println!("{w}: no errata sheet or development kit has been digested for it yet: look at the maker's own");
            }
            return Ok(!papers.is_empty());
        }
        Some("add") => {
            let dir = Path::new(a.pos.get(1).ok_or("sourcecraft parts add DIR NUMBER.. | --product ID")?);
            let i = partslib::index()?;
            let (mut take, mut not) = (Vec::new(), Vec::new());
            for w in &a.pos[2..] {
                match partslib::find(&i, w, a.get("maker")) {
                    Some(p) => take.push(p),
                    None => not.push(w.clone()),
                }
            }
            if let Some(pid) = a.get("product") {
                let cat = Catalog::open(a.get("org"))?;
                let prod = sourcecraft::products::load(&cat).into_iter().find(|p| text(p, "id") == pid).ok_or_else(|| format!("no product {pid}"))?;
                let ids: Vec<String> = prod.get("bom").map(|b| b.as_arr().iter().map(|l| text(l, "part")).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
                for p in cat.parts().iter().filter(|p| ids.contains(&text(p, "id"))) {
                    match partslib::find(&i, &text(p, "mpn"), Some(&text(p, "maker"))).filter(|_| !text(p, "mpn").is_empty()) {
                        Some(q) => take.push(q),
                        None => match partslib::common(&i, p) {
                            Some(q) => {
                                println!("{} {}: drawn as {}", text(p, "id"), text(p, "mpn"), text(q, "id"));
                                if !take.iter().any(|t| text(t, "id") == text(q, "id")) {
                                    take.push(q);
                                }
                            }
                            None => not.push(format!("{} {}", text(p, "id"), text(p, "mpn"))),
                        },
                    }
                }
            } else if a.pos.len() < 3 {
                return Err("sourcecraft parts add DIR NUMBER.. | --product ID".into());
            }
            for s in partslib::add(dir, &take, a.get("name"), false)? {
                println!("{s}");
            }
            for s in partslib::notes(dir, &take) {
                println!("{s}");
            }
            for w in &not {
                println!("{w}: not in the parts library");
            }
            if !take.is_empty() {
                println!("library    {}/lib; a KiCad that has the project open shows it after the project is opened again", dir.display());
            }
            return Ok(not.is_empty());
        }
        Some("update") => {
            let dir = Path::new(a.pos.get(1).ok_or("sourcecraft parts update DIR [--write]")?);
            let i = partslib::index()?;
            let found = partslib::changed(dir, &i)?;
            for (id, what) in &found {
                println!("{id}: {}", match what.as_str() {
                    "gone" => "the library has it no more: yours stays as it is",
                    "changed" => "the library has drawn it anew",
                    s => s,
                });
            }
            let anew: Vec<&Json> = found.iter().filter(|(_, w)| w == "changed").filter_map(|(id, _)| partslib::find(&i, id, None)).collect();
            if found.is_empty() {
                println!("nothing has changed");
            } else if a.has("write") {
                for s in partslib::add(dir, &anew, None, true)? {
                    println!("{s}");
                }
                if !anew.is_empty() {
                    println!("board      the parts on the schematic and the board stay as they were until they are updated from the library in KiCad");
                }
            } else if !anew.is_empty() {
                println!("--write takes the new drawings into {}/lib", dir.display());
            }
        }
        Some(w) => return Err(format!("parts {w}: sync, find, notes, wanted, add or update")),
    }
    Ok(true)
}

fn cad_cmd(argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["json", "again", "write", "models"])?;
    if a.pos.first().is_some_and(|w| w == "library") {
        let d = a.pos.get(1).ok_or("sourcecraft cad library DIR")?;
        let (s, f, m) = sourcecraft::symlib::write_library(Path::new(d))?;
        println!("library    {d}: {s} symbols, {f} footprints, {m} 3D models, SourceCraft's own, CC0: free for any use");
        return Ok(true);
    }
    if a.pos.first().is_some_and(|w| w == "board") {
        let dir = a.pos.get(1).ok_or("sourcecraft cad board DIR [--name LIB] [--models] [--write]")?;
        // The catalogue helps when there is one; a project can be gathered without.
        let cat = Catalog::open(a.get("org")).ok();
        return sourcecraft::boardlib::gather(cat.as_ref(), Path::new(dir), a.get("name"), a.has("write"), a.has("models"));
    }
    let cat = Catalog::open(a.get("org"))?;
    // The parts named, or those of a product, or those of every active product.
    let chosen = |words: &[String]| -> Result<Vec<Json>, String> {
        if let Some(pid) = a.get("product") {
            let prod = sourcecraft::products::load(&cat).into_iter().find(|p| text(p, "id") == pid).ok_or_else(|| format!("no product {pid}"))?;
            let ids: Vec<String> = prod.get("bom").map(|b| b.as_arr().iter().map(|l| text(l, "part")).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
            return Ok(cat.parts().into_iter().filter(|p| ids.contains(&text(p, "id"))).collect());
        }
        if !words.is_empty() {
            return words.iter().map(|w| cat.one(w)).collect();
        }
        let active = sourcecraft::products::active_parts(&cat).unwrap_or_default();
        Ok(cat.parts().into_iter().filter(|p| active.contains(&text(p, "id"))).collect())
    };
    match a.pos.first().map(|s| s.as_str()) {
        Some("take") => {
            let parts = chosen(&a.pos[1..])?;
            let facts_dir = facts::dir();
            // The board's own KiCad project: what it draws each part with, and its own libraries.
            let project = match a.get("project") {
                None => None,
                Some(d) => {
                    let pid = a.get("product").ok_or("--project DIR goes with --product ID: the bill tells which references are which part")?;
                    let prod = sourcecraft::products::load(&cat).into_iter().find(|p| text(p, "id") == pid).ok_or_else(|| format!("no product {pid}"))?;
                    let prj = sourcecraft::cadlib::Project::read(Path::new(d))?;
                    println!("project    {} references in {d}", prj.refs.len());
                    Some((prj, prod))
                }
            };
            let refs_of = |id: &str| -> Vec<String> {
                project.as_ref().map(|(_, prod)| prod.get("bom").map(|b| b.as_arr().iter().filter(|l| text(l, "part") == id).flat_map(|l| text(l, "refs").split(',').map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect::<Vec<_>>()).collect()).unwrap_or_default()).unwrap_or_default()
            };
            let (mut n, mut differs) = (0, Vec::new());
            for p in &parts {
                let refs = refs_of(&text(p, "id"));
                let board = project.as_ref().map(|(prj, _)| (prj, refs.as_slice()));
                let t = sourcecraft::cadlib::take(&cat, p, &facts_dir, a.has("again"), board)?;
                for s in &t.said {
                    println!("{:<10} {s}", t.id);
                    if let Some(w) = s.strip_prefix("warn: ").filter(|w| w.contains(" on the board ")) {
                        differs.push(Json::obj(vec![("part", t.id.as_str().into()), ("what", w.into())]));
                    }
                }
                n += 1;
            }
            // Where the board and its bill differ is kept with the product, for the watch and the pages.
            if let (Some((_, prod)), Some(d)) = (&project, a.get("project")) {
                let pid = text(prod, "id");
                let mut all = sourcecraft::products::load(&cat);
                if let Some(x) = all.iter_mut().find(|x| text(x, "id") == pid) {
                    x.set("board", Json::obj(vec![("project", d.into()), ("read", sourcecraft::time::now_iso().get(..10).unwrap_or("").into()), ("differs", Json::Arr(differs.clone()))]));
                }
                sourcecraft::products::save(&cat, &all)?;
                if !differs.is_empty() {
                    println!("board      {} place{} where {pid}'s board and its bill differ: take the bill anew from the board (sourcecraft product bom)", differs.len(), if differs.len() == 1 { "" } else { "s" });
                }
            }
            let lines = sourcecraft::products::note_part_revs(&cat)?;
            if lines > 0 {
                println!("boards     {lines} lines of products now name the revision of their part");
            }
            cat.commit(&format!("CAD library: {n} parts' footprints, symbols and models taken"))?;
            println!("taken      {n} parts looked at; the library is in the catalogue (sourcecraft cad export DIR)");
            return Ok(true);
        }
        Some("check") => {
            let parts = chosen(&a.pos[1..])?;
            let facts_dir = facts::dir();
            let (mut bad, mut n) = (0, 0);
            for p in &parts {
                let found = sourcecraft::cadlib::check_and_keep(&cat, p, &facts_dir)?;
                n += 1;
                for (level, what) in &found {
                    if *level == "bad" {
                        bad += 1;
                    }
                    println!("{:<10} {:<5} {what}", text(p, "id"), level);
                }
            }
            cat.commit(&format!("CAD library checked: {n} parts, {bad} faults"))?;
            println!("checked    {n} parts: {bad} faults");
            return Ok(true);
        }
        Some("export") => {
            let dir = a.pos.get(1).ok_or("sourcecraft cad export DIR [PART..|--product ID] [--as-of DAY]")?;
            let parts = chosen(&a.pos[2..])?;
            let as_of = a.get("as-of");
            if let Some(d) = as_of {
                if sourcecraft::time::days_of(d).is_none() {
                    return Err(format!("--as-of {d}: a day, 2026-12-01"));
                }
            }
            let (f, s, m) = sourcecraft::cadlib::export(&cat, Path::new(dir), &parts, as_of)?;
            println!("library    {dir}: {f} footprints in {org}.pretty, {s} symbols in {org}.kicad_sym, {m} 3D models in {org}.3dshapes", org = cat.org);
            if f + s == 0 {
                println!("           nothing kept for these parts yet: sourcecraft cad take first, where KiCad is");
            }
            return Ok(true);
        }
        _ => {}
    }
    let word = a.pos.first().ok_or("sourcecraft cad PART [--symbol LIB:NAME] [--footprint LIB:NAME] [--model NAME]")?;
    let values: Vec<(&str, &str)> = sourcecraft::lookup::CAD.iter().filter_map(|k| a.get(k).map(|v| (*k, v))).collect();
    let p = if values.is_empty() { cat.one(word)? } else { sourcecraft::lookup::set_cad(&cat, word, &values)? };
    let cad = p.get("cad").cloned().unwrap_or_else(|| Json::obj(vec![]));
    if a.has("json") {
        println!("{}", cad.pretty());
        return Ok(true);
    }
    println!("{}  {}", text(&p, "id"), text(&p, "mpn"));
    for k in sourcecraft::lookup::CAD {
        if !text(&cad, k).is_empty() {
            println!("  {k:<10} {}", text(&cad, k));
        }
    }
    if sourcecraft::lookup::CAD.iter().all(|k| text(&cad, k).is_empty()) {
        println!("  no symbol or footprint of the organisation's own: those of KiCad's libraries are in the public facts");
    }
    Ok(true)
}

fn publish_cmd(argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &[])?;
    let cat = Catalog::open(a.get("org"))?;
    match sourcecraft::publish::publish(&cat)? {
        Some(s) => println!("publish    {s}"),
        None => println!("publish    nowhere set for {} on this machine: sourcecraft settings set publish host:/folder", cat.org),
    }
    Ok(true)
}

/// Candidates to take the place of parts at risk, found before the parts are gone.
fn candidates_cmd(argv: &[String]) -> Result<bool, String> {
    use sourcecraft::{products, replace};
    let a = Args::parse(argv, &["json", "all", "again", "remove"])?;
    let cat = Catalog::open(a.get("org"))?;
    let facts: Vec<Json> = facts::load(&facts::dir()).into_iter().filter_map(|(_, j)| j.ok()).collect();
    if a.pos.first().map(|s| s.as_str()) == Some("choose") {
        let (Some(part), Some(mpn)) = (a.pos.get(1), a.pos.get(2)) else { return Err("sourcecraft candidates choose PART MPN [--remove]".into()) };
        println!("candidate  {}", replace::choose(&cat, part, mpn, !a.has("remove"))?);
        return Ok(true);
    }
    let finding = a.pos.first().map(|s| s.as_str()) == Some("find");
    let words: Vec<String> = a.pos.iter().skip(usize::from(finding)).cloned().collect();
    let risky = products::at_risk(&cat, &facts, a.has("all"));
    // The parts named (with why they are at risk, if they are), or every part at risk.
    let chosen: Vec<(Json, Vec<String>)> = if words.is_empty() {
        risky
    } else {
        words
            .iter()
            .map(|w| {
                let p = cat.one(w)?;
                let why = risky.iter().find(|(r, _)| text(r, "id") == text(&p, "id")).map(|(_, w)| w.clone()).unwrap_or_default();
                Ok((p, why))
            })
            .collect::<Result<_, String>>()?
    };
    if chosen.is_empty() {
        println!("candidates nothing at risk among the active products' parts{}", if a.has("all") { "" } else { " (--all also those an alternate in stock covers)" });
        return Ok(true);
    }
    if finding && !sourcecraft::sellers::digikey_ready() {
        return Err("candidates are found with DigiKey's search: no DigiKey key here (sourcecraft sellers)".into());
    }
    let mut out: Vec<Json> = Vec::new();
    let (mut asked, mut kept) = (0, 0);
    for (p, why) in &chosen {
        let mut p = p.clone();
        let stale = replace::age(&p).is_none_or(|d| d >= 7.0);
        if finding && (stale || a.has("again")) {
            let (list, said) = replace::find(&cat, &p)?;
            replace::keep(&cat, &p, &list, why)?;
            asked += 1;
            for s in said {
                eprintln!("{:<10} {s}", text(&p, "id"));
            }
            p = cat.find(&text(&p, "id")).unwrap_or(p);
        }
        let c = p.get("candidates").cloned();
        if c.is_some() {
            kept += 1;
        }
        if a.has("json") {
            out.push(Json::obj(vec![("part", text(&p, "id").into()), ("mpn", text(&p, "mpn").into()), ("why", Json::Arr(why.iter().map(|w| w.as_str().into()).collect())), ("candidates", c.unwrap_or(Json::Null))]));
            continue;
        }
        println!("{} {}  {}{}", text(&p, "id"), text(&p, "mpn"), text(&p, "maker"), if why.is_empty() { String::new() } else { format!("  at risk: {}", why.join("; ")) });
        let Some(c) = c else {
            println!("  none looked for yet: sourcecraft candidates find {}", text(&p, "id"));
            continue;
        };
        let list = c.get("list").map(|l| l.as_arr().to_vec()).unwrap_or_default();
        if list.is_empty() {
            println!("  DigiKey has nothing in stock doing its job ({}): search by hand, or ask the maker", text(&c, "found").get(..10).unwrap_or(""));
        }
        for x in &list {
            let price = num(x, "price");
            println!(
                "  {:<15} {:<22} {:<22} {:>8}  {:>12}  {}{}",
                format!("{}?", text(x, "kind")),
                text(x, "mpn"),
                text(x, "maker").chars().take(22).collect::<String>(),
                num(x, "stock"),
                if price > 0.0 { format!("{price:.2} {}", text(x, "currency")) } else { String::new() },
                text(x, "package"),
                if text(x, "part").is_empty() { String::new() } else { format!("  (in the catalogue: {})", text(x, "part")) }
            );
            for d in x.get("differs").map(|d| d.as_arr().to_vec()).unwrap_or_default().iter().take(4) {
                println!("  {:<15} differs {}", "", d.as_str().unwrap_or(""));
            }
            if let Some(ch) = x.get("check").map(|c| c.as_arr().iter().filter_map(|y| y.as_str()).collect::<Vec<_>>().join("; ")) {
                println!("  {:<15} check {ch}", "");
            }
        }
    }
    if a.has("json") {
        println!("{}", Json::Arr(out).pretty());
        return Ok(true);
    }
    if asked > 0 {
        cat.commit(&format!("Candidates for {asked} parts at risk, from DigiKey"))?;
    }
    println!("candidates {} parts, {kept} with candidates kept{}; a candidate is a proposal: read its datasheet and pinout, then sourcecraft add MPN and sourcecraft alternate PART MPN --kind K", chosen.len(), if asked > 0 { format!(", {asked} looked for now") } else { String::new() });
    Ok(true)
}

fn catalogue_cmd(sub: &str, argv: &[String]) -> Result<bool, String> {
    let a = Args::parse(argv, &["json", "history", "empty", "all", "candidate", "generic", "all-sellers", "no", "remove", "risky"])?;
    let words: Vec<String> = a.pos.clone();
    let json = a.has("json");
    let money = |v: f64, cur: &str| if v >= 1.0 { format!("{v:.2} {cur}") } else { format!("{v:.4} {cur}") };
    match sub {
        "init" => {
            let org = words.first().ok_or("sourcecraft init ORG")?;
            let c = Catalog::init(org)?;
            println!("catalogue  {} in {}", c.org, sourcecraft::store::where_is(&c.dir));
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
            let mut r = catalog::add(&cat, input, a.get("mpn"), a.get("maker"), a.get("note"))?;
            // A part only considered is not yet one the organisation wishes to use: preferring it
            // is said separately (sourcecraft prefer). A part known before keeps what it was.
            if a.has("candidate") && !r.existing {
                r.part.set("preferred", false.into());
                cat.save(&r.part)?;
                cat.commit(&format!("Candidate {}", text(&r.part, "id")))?;
            }
            if a.has("generic") {
                r.part.set("generic", true.into());
                cat.save(&r.part)?;
                cat.commit(&format!("Generic: {}", text(&r.part, "id")))?;
            }
            // Where parts come into use only through the parts library, a new one it lacks is a candidate until drawn.
            let mut waits = false;
            if sourcecraft::partslib::only(&cat) {
                waits = match sourcecraft::partslib::index_for(&r.part) {
                    Ok((_, has)) => !has,
                    Err(e) => {
                        eprintln!("sourcecraft: {e}: whether the parts library has it is not known");
                        true
                    }
                };
                if waits && !r.existing && sourcecraft::preferred::wished(&r.part) {
                    r.part.set("preferred", false.into());
                    cat.save(&r.part)?;
                    cat.commit(&format!("Candidate {}", text(&r.part, "id")))?;
                }
            }
            // The maker's own datasheet, when no seller gave its address or gave another's.
            if let Some(d) = a.get("datasheet") {
                if !d.starts_with("http") {
                    return Err(format!("--datasheet {d}: the document's address (https://…)"));
                }
                r.part.set("datasheet", d.into());
                cat.save(&r.part)?;
                cat.commit(&format!("Datasheet of {}", text(&r.part, "id")))?;
            }
            if json {
                let mut j = r.part.clone();
                j.set("existing", r.existing.into());
                j.set("waits", waits.into());
                j.set("said", Json::Arr(r.said.iter().map(|(s, w)| Json::obj(vec![("seller", s.as_str().into()), ("said", w.as_str().into())])).collect()));
                println!("{}", j.pretty());
                return Ok(true);
            }
            println!("{} {}  {}  {}", if r.existing { "updated" } else { "added  " }, text(&r.part, "id"), text(&r.part, "mpn"), text(&r.part, "maker"));
            println!("           {}", text(&r.part, "description"));
            for (s, w) in &r.said {
                println!("  {s:<9} {w}");
            }
            if waits {
                println!("  library   {}", sourcecraft::partslib::NOT_YET);
            }
            Ok(true)
        }
        "offer" => {
            let cat = Catalog::open(a.get("org"))?;
            let (Some(w), Some(seller), Some(code), true) = (words.first(), words.get(1), words.get(2), a.has("remove")) else {
                return Err("sourcecraft offer PART SELLER CODE --remove".into());
            };
            let p = catalog::remove_offer(&cat, w, &seller.to_lowercase(), code)?;
            println!("removed    {} {}: {seller} {code} is not its offer any more", text(&p, "id"), text(&p, "mpn"));
            let left: Vec<String> = p.get("sources").map(|l| l.as_arr()).unwrap_or(&[]).iter().map(|s| format!("{} {}", text(s, "seller"), text(s, "code"))).collect();
            println!("           {}", if left.is_empty() { "no offer left: sourcecraft refresh PART --all-sellers asks the sellers by the maker's number".to_string() } else { format!("left: {}", left.join(", ")) });
            Ok(true)
        }
        "remove" | "rm" => {
            let cat = Catalog::open(a.get("org"))?;
            if words.is_empty() {
                return Err("sourcecraft remove PART.. [--note WHY]".into());
            }
            for w in &words {
                let p = catalog::remove_part(&cat, w, a.get("note"))?;
                println!("removed    {} {}  {}", text(&p, "id"), text(&p, "mpn"), text(&p, "maker"));
            }
            Ok(true)
        }
        "settings" => {
            let cat = Catalog::open(a.get("org"))?;
            if words.first().map(|w| w.as_str()) == Some("set") {
                let (k, v) = (words.get(1).ok_or(SETTINGS_USE)?, words.get(2).ok_or(SETTINGS_USE)?);
                println!("set        {}", sourcecraft::settings::set(&cat, k, v)?);
                return Ok(true);
            }
            let all = sourcecraft::settings::list(&cat);
            if a.has("json") {
                println!("{}", Json::Arr(all).pretty());
                return Ok(true);
            }
            let mut group = String::new();
            for i in &all {
                if text(i, "group") != group {
                    group = text(i, "group");
                    println!("{group}");
                }
                println!("  {:<22} {}  [{}]", text(i, "key"), text(i, "value"), text(i, "from"));
                if !text(i, "what").is_empty() {
                    println!("  {:<22} {}", "", text(i, "what"));
                }
                if !text(i, "change").is_empty() {
                    println!("  {:<22} change: {}", "", text(i, "change"));
                }
            }
            Ok(true)
        }
        "currency" => {
            let cat = Catalog::open(a.get("org"))?;
            let k = match words.first() {
                Some(home) => {
                    let mut own = Vec::new();
                    for r in a.get("rates").unwrap_or("").split(',').map(str::trim).filter(|r| !r.is_empty()) {
                        let (c, v) = r.split_once('=').ok_or("--rates USD=0.95,GBP=1.17")?;
                        own.push((c.trim().to_string(), v.trim().parse::<f64>().map_err(|_| format!("{r}: not a rate"))?));
                    }
                    sourcecraft::money::set_currency(&cat, home, &own)?
                }
                None => cat.doc("catalogue").unwrap_or_else(|| Json::obj(vec![])),
            };
            if text(&k, "currency").is_empty() {
                println!("currency   none set: prices are compared and summed as they are (sourcecraft currency EUR)");
            } else {
                let rates: Vec<String> = ["USD", "EUR", "GBP", "SEK", "CNY", "JPY"].iter().filter_map(|c| k.get("rates").and_then(|r| r.get(c)).and_then(|v| v.as_f64()).map(|v| format!("{c} {v}"))).collect();
                println!("currency   {}  rates {} of {}: {}", text(&k, "currency"), text(&k, "rates_from"), text(&k, "rates_on"), rates.join(", "));
            }
            Ok(true)
        }
        "declare" => {
            let cat = Catalog::open(a.get("org"))?;
            let w = words.first().ok_or("sourcecraft declare PART [--introduced YEAR] [--rohs-exemption 7(c)-I,..] [--pfas free|contains|unknown] [--declaration URL]")?;
            let introduced = a.num("introduced")?;
            let exemptions: Option<Vec<String>> = a.get("rohs-exemption").map(|v| v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && x != "none").collect());
            let pfas = a.get("pfas");
            if let Some(v) = pfas {
                if !["free", "contains", "unknown"].contains(&v) {
                    return Err("--pfas free, contains or unknown".into());
                }
            }
            let p = catalog::declare(&cat, w, introduced, exemptions.as_deref(), pfas, a.get("declaration"))?;
            let d = sourcecraft::life::declared(&p);
            println!("declared   {} {}  {}", text(&p, "id"), text(&p, "mpn"), d.write());
            for e in exemptions.unwrap_or_default() {
                match sourcecraft::life::exemption(&e) {
                    Some(x) => println!("           RoHS exemption {}: {}, may be used until {}", x.id, x.what, x.until),
                    None => println!("           RoHS exemption {e} is not in the list kept (rules/compliance.json): check its name"),
                }
            }
            Ok(true)
        }
        "substitutes" => {
            let cat = Catalog::open(a.get("org"))?;
            let w = words.first().ok_or("sourcecraft substitutes PART [--json]")?;
            let p = cat.one(w)?;
            let sources = p.get("sources").map(|l| l.as_arr().to_vec()).unwrap_or_default();
            let mut out: Vec<Json> = Vec::new();
            for s in sources.iter().filter(|s| !text(s, "replacement").is_empty()) {
                out.push(Json::obj(vec![("seller", text(s, "seller").as_str().into()), ("type", "suggested replacement".into()), ("mpn", text(s, "replacement").as_str().into())]));
            }
            if let Some(code) = sources.iter().find(|s| text(s, "seller") == "digikey").map(|s| text(s, "code")) {
                let mut seen: Vec<String> = Vec::new();
                for x in sourcecraft::sellers::digikey_substitutes(&code)? {
                    let mpn = text(&x, "ManufacturerProductNumber");
                    if seen.contains(&mpn) {
                        continue;
                    }
                    seen.push(mpn.clone());
                    out.push(Json::obj(vec![("seller", "digikey".into()), ("type", text(&x, "SubstituteType").as_str().into()), ("mpn", mpn.as_str().into()), ("maker", x.path(&["Manufacturer", "Name"]).and_then(|v| v.as_str()).unwrap_or("").into()), ("description", text(&x, "Description").as_str().into()), ("stock", num(&x, "QuantityAvailable").into())]));
                }
            }
            for o in out.iter_mut() {
                if let Some(c) = cat.find(&text(o, "mpn")) {
                    o.set("part", text(&c, "id").as_str().into());
                }
            }
            if json {
                println!("{}", Json::Arr(out).pretty());
                return Ok(true);
            }
            println!("{} {}  {}", text(&p, "id"), text(&p, "mpn"), text(&p, "maker"));
            if out.is_empty() {
                println!("  the sellers suggest nothing in its place: search by function, package and pinout (the skill's way to find stand-ins)");
            }
            for o in &out {
                println!("  {:<8} {:<22} {:<24} {:<24} {:>9}  {}{}", text(o, "seller"), text(o, "type"), text(o, "mpn"), text(o, "maker"), if o.get("stock").is_some() { format!("{}", num(o, "stock")) } else { String::new() }, text(o, "description"), if text(o, "part").is_empty() { String::new() } else { format!("  (in the catalogue: {})", text(o, "part")) });
            }
            println!("  a seller's suggestion is a hint: check function, package and pins against the datasheets, then sourcecraft alternate PART MPN --kind ..");
            Ok(true)
        }
        "generic" => {
            let cat = Catalog::open(a.get("org"))?;
            if words.is_empty() {
                return Err("sourcecraft generic PART.. [--no]".into());
            }
            let on = !a.has("no");
            let mut ids = Vec::new();
            for w in &words {
                let p = sourcecraft::lookup::set_generic(&cat, w, on)?;
                println!("{} {}  {}  {}", if on { "generic    " } else { "not generic" }, text(&p, "id"), text(&p, "mpn"), text(&p, "maker"));
                let cad = |k: &str| p.get("cad").map(|c| text(c, k)).unwrap_or_default();
                let lacks: Vec<String> = ["symbol", "footprint"].iter().filter(|k| cad(k).is_empty()).map(|k| format!("--{k} LIBRARY:NAME")).collect();
                if on && !lacks.is_empty() {
                    println!("            its symbol and footprint are the organisation's own: sourcecraft cad {} {}", text(&p, "id"), lacks.join(" "));
                }
                ids.push(text(&p, "id"));
            }
            cat.commit(&format!("{} {}", if on { "Generic:" } else { "Not generic:" }, ids.join(" ")))?;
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
            let facts: Vec<Json> = facts::load(&facts::dir()).into_iter().filter_map(|(_, j)| j.ok()).collect();
            println!("catalogue  {}  {} parts{}", cat.org, parts.len(), if qty > 1.0 { format!(", prices for {qty}") } else { String::new() });
            for p in &parts {
                let id = text(p, "id");
                let best = catalog::best(p, qty).map(|(s, c, v, cur)| format!("{s} {c} {}", money(v, &cur))).unwrap_or_else(|| "no offer in stock".into());
                let shelf = cat.on_shelf(&id);
                let life = text(p, "lifecycle");
                println!(
                    "  {id} {}{:<22} {:<14} {:<36} {}{}",
                    sourcecraft::preferred::mark(p, &facts),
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
            let p = cat.one(w)?;
            let id = text(&p, "id");
            let lots: Vec<Json> = cat.stock().into_iter().filter(|l| text(l, "part") == id).collect();
            if json {
                let mut j = p.clone();
                j.set("lots", Json::Arr(lots));
                let history = cat.history(&id);
                let today = sourcecraft::trend::day_of(&sourcecraft::time::now_iso()).unwrap_or(0.0);
                j.set("trends", Json::Arr(sourcecraft::trend::trends(&history, today).iter().map(|t| t.to_json()).collect()));
                j.set("history", Json::Arr(history));
                j.set("stands_for", Json::Arr(sourcecraft::preferred::stands_for(&id, &cat.parts()).iter().map(|(of, mpn, x)| { let mut l = x.to_json(); l.set("part", of.as_str().into()); l.set("mpn", mpn.as_str().into()); l }).collect()));
                let facts: Vec<Json> = facts::load(&facts::dir()).into_iter().filter_map(|(_, j)| j.ok()).collect();
                j.set("life", sourcecraft::life::estimate(&p, sourcecraft::preferred::fact_of(&p, &facts)).to_json());
                j.set("compliance_findings", Json::Arr(sourcecraft::life::compliance(&p).iter().map(|f| Json::obj(vec![("level", f.level.into()), ("what", f.what.as_str().into())])).collect()));
                println!("{}", j.pretty());
                return Ok(true);
            }
            let facts: Vec<Json> = facts::load(&facts::dir()).into_iter().filter_map(|(_, j)| j.ok()).collect();
            let gaps = sourcecraft::preferred::gaps(&p, &facts);
            let wished = sourcecraft::preferred::wished(&p);
            let generic = if p.get("generic").and_then(|v| v.as_bool()) == Some(true) { ", generic" } else { "" };
            println!("{id}  {}  {}  ({}{generic})", text(&p, "mpn"), text(&p, "maker"), if wished && gaps.is_empty() { "preferred" } else if wished { "preferred, something missing" } else { "candidate: not preferred" });
            for k in ["description", "package", "category", "lifecycle", "datasheet", "note"] {
                if !text(&p, k).is_empty() {
                    println!("  {k:<11} {}", text(&p, k));
                }
            }
            for l in p.get("links").map(|l| l.as_arr()).unwrap_or(&[]) {
                println!("  link        {}", l.as_str().unwrap_or(""));
            }
            let parts = cat.parts();
            for line in alternate_lines(&p, &parts) {
                println!("  alternate   {line}");
            }
            for (of, mpn, x) in sourcecraft::preferred::stands_for(&id, &parts) {
                let c = x.conditions();
                println!("  stands for  {of} {mpn}  {}{}", x.kind, if c.is_empty() { String::new() } else { format!("  {c}") });
            }
            if wished && !gaps.is_empty() {
                println!("  missing     {}", gaps.join("; "));
            }
            // Its life ahead and its compliance, with the reasons.
            let est = sourcecraft::life::estimate(&p, sourcecraft::preferred::fact_of(&p, &facts));
            println!("  life        {} risk{}, kind: {}{}", est.risk, est.years.map(|(lo, hi)| format!(", {lo} to {hi} years left")).unwrap_or_default(), est.kind, if est.why.is_empty() { String::new() } else { format!(": {}", est.why.join("; ")) });
            let c = p.get("compliance").cloned().unwrap_or(Json::Null);
            let said: Vec<String> = ["rohs", "reach", "msl", "eccn", "hts", "origin"].iter().filter(|k| !text(&c, k).is_empty()).map(|k| format!("{k} {}", text(&c, k))).collect();
            if !said.is_empty() {
                println!("  compliance  {}", said.join(", "));
            }
            let d = sourcecraft::life::declared(&p);
            if d.entries().next().is_some() {
                println!("  declared    {}", d.write());
            }
            for f in sourcecraft::life::compliance(&p) {
                println!("  {:<11} {}", f.level, f.what);
            }
            for n in p.get("notices").map(|l| l.as_arr()).unwrap_or(&[]) {
                println!("  notice      {}  {}{}", text(n, "at").get(..10).unwrap_or(""), text(n, "what"), if text(n, "link").is_empty() { String::new() } else { format!("  {}", text(n, "link")) });
            }
            if let Some(v) = p.get("view") {
                println!("  cad         rev {}  footprint {}  symbol {}", num(&p, "rev"), Some(text(v, "footprint")).filter(|x| !x.is_empty()).unwrap_or_else(|| "-".into()), Some(text(v, "symbol")).filter(|x| !x.is_empty()).unwrap_or_else(|| "-".into()));
                for c in v.get("checks").map(|l| l.as_arr()).unwrap_or(&[]) {
                    println!("  check       {:<5} {}", text(c, "level"), text(c, "what"));
                }
            }
            for r in p.get("revs").map(|l| l.as_arr()).unwrap_or(&[]) {
                println!("  rev {:<7} {}  {}", num(r, "rev"), text(r, "at").get(..10).unwrap_or(""), text(r, "what"));
            }
            for n in p.get("pcns").map(|l| l.as_arr()).unwrap_or(&[]) {
                println!("  pcn         {}  {}", catalog::pcn_words(n), text(n, "link"));
            }
            for s in p.get("sources").map(|l| l.as_arr()).unwrap_or(&[]) {
                let breaks: Vec<String> = s.get("breaks").map(|b| b.as_arr()).unwrap_or(&[]).iter().filter_map(|b| Some(format!("{}: {}", b.as_arr().first()?.as_f64()?, b.as_arr().get(1)?.as_f64()?))).collect();
                println!("  {:<9} {:<22} stock {:<9} {} {}  {}{}", text(s, "seller"), text(s, "code"), num(s, "stock"), text(s, "currency"), breaks.join("  "), text(s, "seen").get(..10).unwrap_or(""), [if sourcecraft::makers::differ(&text(s, "maker"), &text(&p, "maker")) { format!("  {}'s part, not {}'s", text(s, "maker"), text(&p, "maker")) } else { String::new() }, if text(s, "last_buy").is_empty() { String::new() } else { format!("  last-time buy {}", text(s, "last_buy")) }, if num(s, "lead_days") > 0.0 { format!("  lead {} days", num(s, "lead_days")) } else { String::new() }, if text(s, "lifecycle").is_empty() || text(s, "lifecycle") == text(&p, "lifecycle") { String::new() } else { format!("  {} says {}", text(s, "seller"), text(s, "lifecycle")) }].concat());
            }
            for l in &lots {
                println!("  lot {}  {} of {} left  {}  {}", text(l, "id"), num(l, "left"), num(l, "qty"), if text(l, "place").is_empty() { "place unknown".to_string() } else { text(l, "place") }, text(l, "date"));
            }
            let history = cat.history(&id);
            let today = sourcecraft::trend::day_of(&sourcecraft::time::now_iso()).unwrap_or(0.0);
            for t in sourcecraft::trend::trends(&history, today) {
                println!("  trend     {:<9} {}", t.seller, t.say());
            }
            for s in p.get("sources").map(|l| l.as_arr()).unwrap_or(&[]) {
                let seller = text(s, "seller");
                if let Some(b) = sourcecraft::trend::burn(&history, &seller, today).filter(|b| *b > 0.0) {
                    let left = num(s, "stock");
                    println!("  burn      {seller:<9} {b:.0} a day this week{}", if left > 0.0 { format!(", {left} left: gone in about {:.1} days", left / b) } else { ", none left".to_string() });
                }
            }
            if a.has("history") {
                for h in history {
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
            // The parts at risk only: asked more often than the rest, within the sellers' limits.
            let words = if a.has("risky") {
                let r = sourcecraft::products::risky(&cat, 30.0);
                if r.is_empty() {
                    println!("refreshed  {}: no part at risk, no seller asked", cat.org);
                    return Ok(true);
                }
                eprintln!("  at risk: {}", r.join(" "));
                r
            } else {
                words
            };
            let changes = catalog::refresh(&cat, &words, a.has("all-sellers"), |s| eprintln!("  {s}"))?;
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
                let p = cat.one(&w).map_err(|e| if e.starts_with("no part") { format!("{e}: sourcecraft add first") } else { e })?;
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
                let p = cat.one(&w)?;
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

