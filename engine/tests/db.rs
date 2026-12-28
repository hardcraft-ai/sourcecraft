// SPDX-License-Identifier: Apache-2.0
//! The database as the store, against a real PostgreSQL. Run when `SOURCECRAFT_TEST_DB` names a
//! database in which the test may make a schema of its own and drop it
//! (`postgresql://user@host/sourcecraft_test`); skipped otherwise.

use sourcecraft::json::Json;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Ran {
    code: i32,
    out: String,
    err: String,
}

/// The command with a home and a store of its own.
fn run(home: &Path, db: &str, schema: &str, args: &[&str]) -> Ran {
    let o = Command::new(env!("CARGO_BIN_EXE_sourcecraft"))
        .args(args)
        .env("SOURCECRAFT_HOME", home)
        .env("SOURCECRAFT_DB", db)
        .env("SOURCECRAFT_SCHEMA", schema)
        .env_remove("SOURCECRAFT_FACTS")
        .env_remove("SOURCECRAFT_DIGESTS")
        .env_remove("SOURCECRAFT_ORG")
        .output()
        .expect("the sourcecraft command runs");
    Ran { code: o.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&o.stdout).to_string(), err: String::from_utf8_lossy(&o.stderr).to_string() }
}

fn write(f: &Path, text: &str) {
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
}

/// Every file under a folder with what it holds, by its path in the folder.
fn tree(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()) {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.push((p.strip_prefix(dir).unwrap().to_path_buf(), std::fs::read_to_string(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

const PART: &str = r#"{"id":"P0001","mpn":"REG33","maker":"Acme","description":"Regulator, 3.3 V","package":"SOT-23-5","category":"","lifecycle":"Active","datasheet":"https://acme.example/reg33.pdf","preferred":false,"alternates":[],"links":[],"sources":[{"seller":"digikey","code":"ACME-REG33-ND","stock":120,"moq":1,"currency":"USD","breaks":[[1,0.42],[10,0.35]],"seen":"2026-12-01T06:00:00Z"}],"cad":{},"added":"2026-12-01T06:00:00Z"}"#;
const FACT: &str = r#"{"mpn":"REG33","maker":"Acme","description":"Low-dropout regulator, 3.3 V, 300 mA","package":{"name":"SOT-23-5","pins":5},"footprints":["Package_TO_SOT_SMD:SOT-23-5"],"read":[{"doc":"https://acme.example/reg33.pdf","where":"page 1","facts":["package"],"on":"2026-12-07"}]}"#;
const DIGEST: &str = "# REG33 (Acme)\nDatasheet: https://acme.example/reg33.pdf\nRead: 2026-12-07\n\n## What it is\nA regulator, with an 'apostrophe' and a \\backslash.\n\n## Using it\nA capacitor at each end.\n";

#[test]
fn a_home_of_files_goes_into_the_database_is_used_there_and_comes_back() {
    let Ok(db) = std::env::var("SOURCECRAFT_TEST_DB") else {
        eprintln!("skipped: SOURCECRAFT_TEST_DB names no database to test against");
        return;
    };
    let schema = format!("sc_test_{}", std::process::id());
    let base = std::env::temp_dir().join(format!("sourcecraft-db-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (files, home, out) = (base.join("files"), base.join("home"), base.join("out"));
    std::fs::create_dir_all(&home).unwrap();

    // A home kept in files: one catalogue with two parts, a price history and a shelf; a fact; a digest.
    let part = Json::parse(PART).unwrap();
    write(&files.join("acme/parts/P0001.json"), &(part.pretty() + "\n"));
    let mut second = part.clone();
    second.set("id", "P0002".into());
    second.set("mpn", "REG50".into());
    write(&files.join("acme/parts/P0002.json"), &(second.pretty() + "\n"));
    // The history is of yesterday and today: the pages show the last months only.
    let day = |ago: u64| sourcecraft::time::iso(std::time::SystemTime::now() - std::time::Duration::from_secs(ago * 86400))[..10].to_string();
    write(&files.join("acme/prices/P0001.jsonl"), &"{\"at\":\"DAY1T06:00:00Z\",\"seller\":\"digikey\",\"code\":\"ACME-REG33-ND\",\"stock\":120,\"currency\":\"USD\",\"breaks\":[[1,0.42]]}\n{\"at\":\"DAY2T06:00:00Z\",\"seller\":\"digikey\",\"code\":\"ACME-REG33-ND\",\"stock\":90,\"currency\":\"USD\",\"breaks\":[[1,0.44]]}\n".replace("DAY1", &day(1)).replace("DAY2", &day(0)));
    write(&files.join("acme/stock.json"), &(Json::parse(r#"{"lots":[{"id":"L0001","part":"P0001","qty":10,"left":10,"place":"A1","date":"2026-12-01"}]}"#).unwrap().pretty() + "\n"));
    write(&files.join("facts/Acme/REG33.json"), &Json::parse(FACT).unwrap().pretty());
    write(&files.join("digests/Acme/REG33.md"), DIGEST);

    let sc = |args: &[&str]| run(&home, &db, &schema, args);
    let ok = |args: &[&str]| {
        let r = sc(args);
        assert_eq!(r.code, 0, "sourcecraft {args:?}: {}{}", r.out, r.err);
        r.out
    };

    // Before the tables are made every command says what to do, and nothing else.
    let r = sc(&["list"]);
    assert!(r.code == 2 && r.err.contains("sourcecraft db init"), "{}{}", r.out, r.err);
    ok(&["db", "init"]);
    ok(&["db", "init"]);

    // The files go in; a second time what is there is left alone.
    let files_arg = files.to_string_lossy().to_string();
    let took = ok(&["db", "import", "--from", &files_arg]);
    assert!(took.contains("2 parts") && took.contains("2 lines of price history") && took.contains("facts      1 taken in") && took.contains("digests    1 taken in"), "{took}");
    let again = ok(&["db", "import", "--from", &files_arg]);
    assert!(again.contains("there already") && again.contains("facts      0 taken in, 1 there already"), "{again}");

    // The same commands answer the same from the database as from the files.
    for args in [vec!["list"], vec!["show", "P0001", "--json"], vec!["show", "P0001", "--history"], vec!["stock"], vec!["facts", "show", "REG33", "--json"], vec!["digest", "REG33"]] {
        let (from_files, from_db) = (run(&files, "files", &schema, &args), sc(&args));
        assert_eq!((from_files.code, from_files.out), (from_db.code, from_db.out), "sourcecraft {args:?}");
    }
    // The pages get every part's history in one question, the same from the database as from the files.
    let (wf, wd) = (base.join("web-files").to_string_lossy().to_string(), base.join("web-db").to_string_lossy().to_string());
    assert_eq!(run(&files, "files", &schema, &["web", &wf, "--org", "acme"]).code, 0);
    ok(&["web", &wd, "--org", "acme"]);
    let drawn = |d: &str| {
        let bundle = Json::parse(&std::fs::read_to_string(Path::new(d).join("data/catalogue.json")).unwrap()).unwrap();
        let parts = bundle.get("parts").map(|p| p.as_arr().to_vec()).unwrap_or_default();
        parts.iter().find(|p| p.get("id").and_then(|i| i.as_str()) == Some("P0001")).and_then(|p| p.get("history").map(|h| h.write())).unwrap_or_default()
    };
    assert!(drawn(&wd).matches("ACME-REG33-ND").count() == 2, "{}", drawn(&wd));
    assert_eq!(drawn(&wf), drawn(&wd));
    let known = Json::parse(&sc(&["lookup", "REG33", "--json"]).out).unwrap();
    assert_eq!(known.path(&["digest", "read"]).and_then(|r| r.as_str()), Some("2026-12-07"));
    assert_eq!(known.path(&["catalogue", "id"]).and_then(|r| r.as_str()), Some("P0001"));
    assert_eq!(ok(&["digest", "REG33"]), DIGEST);

    // Written out again, the files are the ones that went in.
    let out_arg = out.to_string_lossy().to_string();
    ok(&["db", "export", &out_arg]);
    assert_eq!(tree(&files), tree(&out));

    // Changes are written with who made them and why, and what a row was before is kept.
    ok(&["prefer", "P0001"]);
    // The catalogue's setting of where drawings come from is kept with its other settings.
    ok(&["settings", "set", "drawings", "library"]);
    let set = ok(&["settings"]);
    assert!(set.lines().any(|l| l.contains(" drawings ") && l.contains("library  [catalogue]")), "{set}");
    ok(&["settings", "set", "drawings", "any"]);
    ok(&["stock", "P0001", "--add", "5", "--place", "B2"]);
    ok(&["init", "other"]);
    let log = ok(&["db", "log"]);
    assert!(log.contains("Preferred: P0001") && log.contains("Lot for P0001: 5") && log.contains("Catalogue other"), "{log}");
    assert!(ok(&["stock", "--org", "acme"]).contains("B2"));

    assert_eq!(ok(&["orgs"]), "acme\nother\n");

    // A product's states are kept each one, also two changes in one second.
    ok(&["product", "add", "box", "--state", "poc", "--org", "acme"]);
    ok(&["product", "state", "box", "dev", "--org", "acme"]);
    ok(&["product", "state", "box", "poc", "--org", "acme"]);
    // A quote as pcbcraft quote --json prints it: the parts priced at a board fab, "fab" (written before as "maker").
    for (k, key) in ["fab", "maker"].iter().enumerate() {
        let q = base.join(format!("quote{k}.json"));
        write(&q, &format!(r#"{{"board":"box.kicad_pcb","boards":5,"figures":{{"width":40,"height":30,"layers":2,"smd_joints":20,"kinds":5}},"parts":{{"{key}":"jlcpcb","basic_kinds":3,"extended_kinds":2,"unknown":0,"without_makers_number":0,"cost_a_board":1.25,"currency":"USD"}}}}"#));
        ok(&["product", "quote", "box", &q.to_string_lossy(), "--maker", "jlcpcb", "--total", "100", "--org", "acme"]);
    }
    let shown = Json::parse(&ok(&["product", "show", "box", "--json", "--org", "acme"])).unwrap();
    let states: Vec<String> = shown.get("states").map(|s| s.as_arr().iter().map(|x| x.get("state").and_then(|v| v.as_str()).unwrap_or("").to_string()).collect()).unwrap_or_default();
    assert_eq!(states, ["poc", "dev", "poc"], "{}", shown.write());

    // A fact and a digest are taken in from a file of one's own: checked first, then kept.
    let bad = base.join("bad.json");
    write(&bad, r#"{"mpn":"REG50","maker":"Acme"}"#);
    let r = sc(&["facts", "put", &bad.to_string_lossy()]);
    assert!(r.code == 1 && r.out.contains("not kept"), "{}{}", r.out, r.err);
    let good = base.join("good.json");
    write(&good, &FACT.replace("REG33", "REG50").replace("reg33", "reg50"));
    assert!(ok(&["facts", "put", &good.to_string_lossy()]).contains("REG50 (Acme) kept"));
    assert!(ok(&["facts", "put", &good.to_string_lossy()]).contains("brought up to date"));
    // A number with signs no file name takes is kept, found and given back as the maker writes it.
    let odd = base.join("odd.json");
    write(&odd, &FACT.replace("REG33", "REG-107:P/T R"));
    assert!(ok(&["facts", "put", &odd.to_string_lossy()]).contains("REG-107:P/T R (Acme) kept"));
    assert!(ok(&["facts", "show", "REG-107:P/T R", "--json"]).contains("\"REG-107:P/T R\""));
    assert!(sc(&["lookup", "REG-107:P/T R"]).out.contains("Low-dropout regulator"));
    let d = base.join("d.md");
    write(&d, &DIGEST.replace("REG33", "REG50").replace("reg33", "reg50"));
    assert!(ok(&["digest", "put", &d.to_string_lossy()]).contains("REG50 (Acme), 9 lines, kept"));
    assert!(ok(&["facts", "check"]).contains("3 parts") && ok(&["digest", "check"]).contains("2 parts"));
    let dumped = base.join("dump");
    assert!(ok(&["facts", "dump", &dumped.to_string_lossy()]).contains("3 parts written"));
    assert!(dumped.join("Acme/REG50.json").is_file() && ok(&["facts", "dump", &dumped.to_string_lossy()]).contains("0 new or changed"));

    // Two sessions cannot write over each other unseen: this one reads the shelf, another changes
    // it, and this one's write is refused.
    std::env::set_var("SOURCECRAFT_HOME", &home);
    std::env::set_var("SOURCECRAFT_DB", &db);
    std::env::set_var("SOURCECRAFT_SCHEMA", &schema);
    let cat = sourcecraft::catalog::Catalog::open(Some("acme")).unwrap();
    let mut lots = cat.stock();
    assert_eq!(lots.len(), 2);
    ok(&["stock", "P0002", "--add", "1", "--org", "acme"]);
    lots.pop();
    let refused = cat.write_stock(&lots).unwrap_err();
    assert!(refused.contains("changed by another session"), "{refused}");
    assert!(sourcecraft::store::fault().is_none());
    // Read again, it goes through.
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let lots = cat.stock();
    assert_eq!(lots.len(), 3);
    cat.write_stock(&lots[..2]).unwrap();
    assert_eq!(cat.stock().len(), 2);
    let d = sourcecraft::db::get().unwrap();
    // The lot taken away is kept in the history as it was.
    let was = d.ask("select json_agg(row->>'part' order by n) from history where tbl = 'lot' and op = 'DELETE' and row->>'org' = 'acme'").unwrap().unwrap();
    assert_eq!(was.write(), r#"["P0002"]"#);

    // The watch keeps every field of its warnings, the days of slack too, and gives them back as written.
    let watch = Json::parse(r#"{"at":"2026-12-12T01:30:00Z","warnings":[{"level":"bad","part":"P0001","what":"Stock runs out before the order day","used_by":["board-a"],"flag":"revision","slack_days":-12},{"level":"info","part":"P0001","what":"One seller left","used_by":[]}]}"#).unwrap();
    assert!(cat.doc("watch").is_none());
    cat.put_doc("watch", &watch).unwrap();
    assert_eq!(cat.doc("watch").unwrap().write(), watch.write());

    // A part not in the catalogue yet is kept together with the first line of its price history,
    // as `add` does with what the sellers answered.
    let mut fresh = part.clone();
    fresh.set("id", "P0003".into());
    fresh.set("mpn", "REG18".into());
    let line = Json::parse(r#"{"at":"2026-12-16T06:00:00Z","seller":"digikey","code":"ACME-REG18-ND","stock":7,"currency":"USD","breaks":[[1,0.5]]}"#).unwrap();
    cat.save_with_history(&fresh, &[line]).unwrap();
    assert_eq!(cat.get("P0003").and_then(|p| p.get("mpn").map(|m| m.write())).as_deref(), Some("\"REG18\""));
    assert_eq!(cat.history("P0003").len(), 1);

    // The same number from two makers is two parts: each found by its maker, asked back by the number
    // alone, and an offer for the other's part told by the watch.
    let mut copy = part.clone();
    copy.set("id", "P0004".into());
    copy.set("maker", "Copycat Ltd".into());
    copy.set("preferred", true.into());
    cat.save(&copy).unwrap();
    let by = |m: Option<&str>| sourcecraft::catalog::known_as(&cat, "REG33", m, &[]);
    let id = |p: &Option<Json>| p.as_ref().and_then(|p| p.get("id").and_then(|i| i.as_str()).map(String::from));
    assert_eq!(id(&by(Some("Acme Inc.")).unwrap().0).as_deref(), Some("P0001"));
    assert_eq!(id(&by(Some("Copycat")).unwrap().0).as_deref(), Some("P0004"));
    let (none, others) = by(Some("Third Semiconductor")).unwrap();
    assert!(none.is_none() && others.len() == 2);
    assert!(by(None).unwrap_err().contains("P0001 (Acme), P0004 (Copycat Ltd)"));
    let r = sc(&["prefer", "REG33", "--org", "acme"]);
    assert!(r.code != 0 && r.err.contains("Say which by its id"), "{}{}", r.out, r.err);
    let copied = sc(&["lookup", "P0004", "--org", "acme"]).out;
    assert!(copied.contains("no public facts") && copied.contains("Acme P0001: another maker's part"), "{copied}");
    assert!(sc(&["lookup", "REG33", "--maker", "Acme", "--org", "acme"]).out.contains("Low-dropout regulator"));
    let mut offers = copy.get("sources").unwrap().as_arr().to_vec();
    offers[0].set("maker", "Acme".into());
    copy.set("sources", Json::Arr(offers));
    cat.save(&copy).unwrap();
    assert_eq!(cat.get("P0004").unwrap().get("sources").unwrap().as_arr()[0].get("maker").and_then(|m| m.as_str()), Some("Acme"));
    assert!(sourcecraft::catalog::best(&copy, 1.0).is_none() && sourcecraft::catalog::best(&part, 1.0).is_some());
    let told = sourcecraft::products::watch(&cat, &[]);
    assert!(told.iter().any(|w| w.part == "P0004" && w.flag == "maker" && w.what == "digikey ACME-REG33-ND is Acme's part of this number, not Copycat Ltd's"));

    // Where KiCad is: a part's footprint is taken and checked in one write. The table keeps what a
    // part is drawn with only together with the day it was checked and its fingerprint.
    if sourcecraft::cadlib::kicad_cli().is_some() && sourcecraft::cadlib::kicad_share().is_some() {
        let took = ok(&["cad", "take", "P0001", "--org", "acme"]);
        assert!(took.contains("footprint Package_TO_SOT_SMD:SOT-23-5") && took.contains("no symbol kept"), "{took}");
        let kept = cat.get("P0001").unwrap();
        let view = kept.get("view").expect("the part's view is kept");
        assert_eq!(view.get("footprint").and_then(|f| f.as_str()), Some("Package_TO_SOT_SMD:SOT-23-5"));
        assert!(view.get("checked").and_then(|c| c.as_str()).is_some_and(|c| c.len() == 10), "{}", view.write());
        assert!(view.get("fingerprint").and_then(|c| c.as_str()).is_some_and(|c| c.len() == 16), "{}", view.write());
        assert_eq!(kept.get("rev").and_then(|r| r.as_f64()), Some(1.0));
        // Taken again, nothing has changed and nothing is written: the revision stays.
        ok(&["cad", "take", "P0001", "--org", "acme"]);
        assert_eq!(cat.get("P0001").unwrap().write(), kept.write());
        // A part with nothing to take is checked all the same, and says what it misses.
        let none = ok(&["cad", "take", "P0003", "--org", "acme"]);
        assert!(none.contains("no footprint kept") && none.contains("no symbol kept"), "{none}");
        assert!(cat.get("P0003").unwrap().path(&["view", "checked"]).is_some());
    } else {
        eprintln!("skipped: cad take, KiCad is not on this machine");
    }

    // A part taken out goes from the table; one with a lot stays; the id is not given again.
    let r = sc(&["remove", "P0001", "--org", "acme"]);
    assert!(r.code == 2 && r.err.contains("in use"), "{}{}", r.out, r.err);
    assert!(ok(&["remove", "P0002", "--org", "acme", "--note", "added twice"]).contains("removed    P0002 REG50"));
    let r = sc(&["show", "P0002", "--org", "acme"]);
    assert!(r.code != 0, "{}{}", r.out, r.err);
    assert!(ok(&["db", "log"]).contains("Removed P0002: REG50 (added twice)"));

    d.run(&format!("drop schema \"{schema}\" cascade")).unwrap();
    let _ = std::fs::remove_dir_all(&base);
}
