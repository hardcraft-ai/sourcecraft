// SPDX-License-Identifier: Apache-2.0
//! Where the catalogues, the facts and the digests are kept: files under the home, or the tables
//! of a database (`db`). The rest of the engine reads and writes by the file's path either way:
//! with a database, a path under the home names a row.
//!
//! The database keeps real tables (migrations `0002`); the engine reads and writes a thing whole,
//! as one JSON value, through the database's own functions (`0003`), which make the value from the
//! rows and take it apart into them:
//!
//! | path under the home            | the value                                         |
//! |--------------------------------|---------------------------------------------------|
//! | `<org>/parts/<id>.json`        | `part_json` / `part_put` / `part_drop`            |
//! | `<org>/prices/<id>.jsonl`      | `price_json` a line, `price_add`                  |
//! | `<org>/<name>.json`            | `doc_json` / `doc_put`: stock, needs, products... |
//! | `facts/<Maker>/<NUMBER>.json`  | `fact_json` / `fact_put`                          |
//! | `digests/<Maker>/<NUMBER>.md`  | the `digest` row's text                           |
//!
//! `settings.json` and everything outside the home (a folder of facts named on the command line,
//! a file to import) are files always.
//!
//! What was read is remembered with its tag (an md5 of the value), and a write names it: the
//! database refuses the write when the rows have changed since (another session, an editor), or
//! when a thing read as not there has come meanwhile. Files are written as they always were.

use crate::db::{self, lit, Db};
use crate::json::Json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

enum Place {
    Home,
    Org(String),
    Parts(String),
    Part(String, String),
    PriceDir(String),
    Prices(String, String),
    Doc(String, String),
    /// `facts` or `digests`
    Shelf(&'static str),
    Maker(&'static str, String),
    Leaf(&'static str, String, String),
}

/// The row or the set of rows a path names, when the store is a database and the path is one of
/// the home's.
fn place(path: &Path) -> Option<(&'static Db, Place)> {
    let d = db::get()?;
    let rel = path.strip_prefix(crate::home()).ok()?;
    let c: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    let stem = |f: &str, ext: &str| f.strip_suffix(ext).filter(|s| !s.is_empty()).map(String::from);
    let shelf = |n: &str| match n {
        "facts" => Some(("fact", ".json")),
        "digests" => Some(("digest", ".md")),
        _ => None,
    };
    let p = match c.as_slice() {
        [] => Place::Home,
        [a] if shelf(a).is_some() => Place::Shelf(shelf(a)?.0),
        [a, m] if shelf(a).is_some() => Place::Maker(shelf(a)?.0, m.clone()),
        [a, m, f] if shelf(a).is_some() => Place::Leaf(shelf(a)?.0, m.clone(), stem(f, shelf(a)?.1)?),
        [f] if f.contains('.') => return None,
        [o] => Place::Org(o.clone()),
        [o, s] if s == "parts" => Place::Parts(o.clone()),
        [o, s] if s == "prices" => Place::PriceDir(o.clone()),
        [o, f] => Place::Doc(o.clone(), stem(f, ".json")?),
        [o, s, f] if s == "parts" => Place::Part(o.clone(), stem(f, ".json")?),
        [o, s, f] if s == "prices" => Place::Prices(o.clone(), stem(f, ".jsonl")?),
        _ => return None,
    };
    Some((d, p))
}

/// Whether a path is kept in the database.
pub fn in_db(path: &Path) -> bool {
    place(path).is_some()
}

/// Where the store is, for telling the user.
pub fn where_is(path: &Path) -> String {
    match place(path) {
        Some((d, _)) => d.place(),
        None => path.display().to_string(),
    }
}

/// What was read from the database a moment ago, by path (and the kind of files, for a folder).
/// A command reads the same row many times over (the shelf for every part it lists): for two
/// seconds the first answer stands. A write of this process empties it; a write of another
/// session is caught by the version when this one writes.
enum Kept {
    One(Option<String>),
    Many(Vec<(PathBuf, String)>),
}

type Cache = HashMap<(PathBuf, String), (std::time::Instant, Kept)>;

fn cache() -> &'static Mutex<Cache> {
    static C: std::sync::OnceLock<Mutex<Cache>> = std::sync::OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

const FRESH: std::time::Duration = std::time::Duration::from_secs(2);

fn kept<T>(path: &Path, ext: &str, pick: impl Fn(&Kept) -> Option<T>) -> Option<T> {
    let c = cache().lock().ok()?;
    let (at, k) = c.get(&(path.to_path_buf(), ext.to_string()))?;
    if at.elapsed() < FRESH {
        pick(k)
    } else {
        None
    }
}

fn keep(path: &Path, ext: &str, k: Kept) {
    if let Ok(mut c) = cache().lock() {
        c.insert((path.to_path_buf(), ext.to_string()), (std::time::Instant::now(), k));
    }
}

fn wrote() {
    if let Ok(mut c) = cache().lock() {
        c.clear();
    }
    if let Ok(mut dirty) = DIRTY.lock() {
        *dirty = true;
    }
}

static FAULT: Mutex<Option<String>> = Mutex::new(None);
static DIRTY: Mutex<bool> = Mutex::new(false);

/// The tag of each value read, by path: none when it was read as not there.
fn versions() -> &'static Mutex<HashMap<PathBuf, Option<String>>> {
    static V: std::sync::OnceLock<Mutex<HashMap<PathBuf, Option<String>>>> = std::sync::OnceLock::new();
    V.get_or_init(|| Mutex::new(HashMap::new()))
}

fn seen(path: &Path, tag: Option<String>) {
    if let Ok(mut v) = versions().lock() {
        v.insert(path.to_path_buf(), tag);
    }
}

/// The tag a write names: the one read, as an SQL value (`null` when read as not there, or never read).
fn known(path: &Path) -> String {
    versions().lock().ok().and_then(|v| v.get(path).cloned().flatten()).map(|t| lit(&t)).unwrap_or_else(|| "null".into())
}

/// A read that failed because the database did (not because there was nothing to read) is
/// remembered: the command says so at its end instead of taking the store for empty.
pub fn fault() -> Option<String> {
    FAULT.lock().ok().and_then(|f| f.clone())
}

fn failed<T: Default>(r: Result<T, String>) -> T {
    match r {
        Ok(v) => v,
        Err(e) => {
            if let Ok(mut f) = FAULT.lock() {
                f.get_or_insert(e);
            }
            T::default()
        }
    }
}

/// The SQL that gives a value with its tag (`{'v': tag, 'b': value}`), for a path that names one thing.
fn value_sql(p: &Place) -> Option<String> {
    Some(match p {
        Place::Part(o, i) => format!("select json_build_object('v', tag(j), 'b', j) from (select part_json({}, {}) j) x", lit(o), lit(i)),
        Place::Doc(o, n) => format!("select json_build_object('v', tag(j), 'b', j) from (select doc_json({}, {}) j) x", lit(o), lit(n)),
        Place::Leaf("fact", m, n) => format!("select json_build_object('v', tag(j), 'b', j) from (select fact_json({}, {}) j) x", lit(m), lit(n)),
        Place::Leaf(_, m, n) => format!("select json_build_object('v', md5(body), 'b', to_json(body)) from digest where maker = {} and mpn = {}", lit(m), lit(n)),
        _ => return None,
    })
}

/// A value as the file would hold it: JSON laid out for reading, a digest's Markdown as it is.
fn as_file(p: &Place, body: &Json) -> String {
    match (p, body) {
        (Place::Leaf("digest", _, _), Json::Str(s)) => s.clone(),
        // As the engine writes each to a file: a fact ends with its last line, the rest with an
        // empty one after it.
        (Place::Leaf("fact", _, _), _) => body.pretty(),
        _ => body.pretty() + "\n",
    }
}

/// What a value read says: its tag, and its text as the file would hold it (none when not there).
fn take_value(p: &Place, got: Option<Json>) -> (Option<String>, Option<String>) {
    let got = got.filter(|g| !matches!(g.get("b"), None | Some(Json::Null)));
    let tag = got.as_ref().and_then(|g| g.get("v")).and_then(|v| v.as_str()).map(String::from);
    let text = got.and_then(|g| g.get("b").map(|b| as_file(p, b)));
    (tag, text)
}

/// A file's text, or nothing when it is not there.
pub fn read(path: &Path) -> Option<String> {
    let Some((d, p)) = place(path) else {
        return std::fs::read_to_string(path).ok();
    };
    if let Some(t) = kept(path, "", |k| match k {
        Kept::One(t) => Some(t.clone()),
        _ => None,
    }) {
        return t;
    }
    if let Place::Prices(o, i) = &p {
        let lines = failed(d.text(&format!("select coalesce(string_agg(price_json(s)::text, E'\\n' order by n), '') from price_seen s where org = {} and part = {}", lit(o), lit(i))));
        return if lines.trim().is_empty() { None } else { Some(lines) };
    }
    let sql = value_sql(&p)?;
    let (tag, text) = take_value(&p, failed(d.ask(&sql)));
    seen(path, tag);
    keep(path, "", Kept::One(text.clone()));
    text
}

/// Write a file whole.
pub fn write(path: &Path, text: &str) -> Result<(), String> {
    let Some((d, p)) = place(path) else {
        return std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()));
    };
    let was = known(path);
    let sql = match &p {
        Place::Leaf("digest", m, n) => format!(
            "with w as (insert into digest (maker, mpn, body) values ({m}, {n}, {b}) on conflict (maker, mpn) do update set body = excluded.body
               where md5(digest.body) is not distinct from {was} returning md5(body)) select coalesce((select to_json(md5) from w), 'null')",
            m = lit(m),
            n = lit(n),
            b = lit(text)
        ),
        _ => {
            let j = Json::parse(text).map_err(|e| format!("{}: not JSON ({e})", path.display()))?;
            match &p {
                Place::Part(o, i) => format!("select to_json(part_put({}, {}, {}, {was}))", lit(o), lit(i), db::jlit(&j)),
                Place::Doc(o, n) => format!("select to_json(doc_put({}, {}, {}, {was}))", lit(o), lit(n), db::jlit(&j)),
                Place::Leaf(_, m, n) => format!("select to_json(fact_put({}, {}, {}, {was}))", lit(m), lit(n), db::jlit(&j)),
                _ => return Err(format!("{}: not a file the database keeps", path.display())),
            }
        }
    };
    let got = d.ask(&sql);
    wrote();
    match got?.and_then(|v| v.as_str().map(String::from)) {
        Some(tag) => {
            seen(path, Some(tag));
            Ok(())
        }
        None => Err(format!("{} was changed by another session meanwhile: nothing written, run the command again", path.display())),
    }
}

/// Take a file away. One that is not there is no fault. A row is taken only when it is still the
/// version that was read (or any, when none was): what another session wrote meanwhile stays.
pub fn remove(path: &Path) -> Result<(), String> {
    let Some((d, p)) = place(path) else {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        };
    };
    let was = known(path);
    let sql = match &p {
        Place::Part(o, i) => format!("select part_drop({}, {}, {was})", lit(o), lit(i)),
        Place::Doc(o, n) => format!("select doc_drop({}, {}, {was})", lit(o), lit(n)),
        Place::Leaf("fact", m, n) => format!("delete from fact where maker = {} and mpn = {} and ({was} is null or tag(fact_json(maker, mpn)) = {was})", lit(m), lit(n)),
        Place::Leaf(_, m, n) => format!("delete from digest where maker = {} and mpn = {} and ({was} is null or md5(body) = {was})", lit(m), lit(n)),
        _ => return Err(format!("{}: not a file the database keeps", path.display())),
    };
    d.run(&sql)?;
    wrote();
    Ok(())
}

/// Add a line to a file of lines.
pub fn append(path: &Path, line: &str) -> Result<(), String> {
    match place(path) {
        Some((d, Place::Prices(o, i))) => {
            let j = Json::parse(line).map_err(|e| format!("{}: not JSON ({e})", path.display()))?;
            d.run(&format!("select price_add({}, {}, {})", lit(&o), lit(&i), db::jlit(&j)))?;
            wrote();
            Ok(())
        }
        Some(_) => Err(format!("{}: not a file of lines the database keeps", path.display())),
        None => {
            use std::io::Write;
            let mut w = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{}: {e}", path.display()))?;
            writeln!(w, "{line}").map_err(|e| e.to_string())
        }
    }
}

fn names(d: &Db, sql: &str) -> Vec<String> {
    failed(d.ask(sql)).map(|j| j.as_arr().iter().filter_map(|n| n.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// The folders in a folder, by name.
pub fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = match place(dir) {
        Some((d, Place::Home)) => names(d, "select coalesce(json_agg(org), '[]') from org").into_iter().map(|n| dir.join(n)).collect(),
        Some((d, Place::Shelf(t))) => names(d, &format!("select coalesce(json_agg(distinct maker), '[]') from {t}")).into_iter().map(|n| dir.join(n)).collect(),
        Some(_) => Vec::new(),
        None => std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default(),
    };
    v.sort();
    v
}

/// Whether a folder is there.
pub fn is_dir(dir: &Path) -> bool {
    let has = |d: &Db, sql: String| failed(d.text(&sql)).trim() == "t";
    match place(dir) {
        Some((_, Place::Home)) | Some((_, Place::Shelf(_))) => true,
        Some((d, Place::Org(o))) | Some((d, Place::Parts(o))) | Some((d, Place::PriceDir(o))) => has(d, format!("select exists (select 1 from org where org = {})", lit(&o))),
        Some((d, Place::Maker(t, m))) => has(d, format!("select exists (select 1 from {t} where maker = {})", lit(&m))),
        Some(_) => false,
        None => dir.is_dir(),
    }
}

/// Make a folder (and those above it). With a database only a catalogue's folders make anything:
/// the organisation's row.
pub fn make_dir(dir: &Path) -> Result<(), String> {
    match place(dir) {
        Some((d, Place::Org(o))) | Some((d, Place::Parts(o))) | Some((d, Place::PriceDir(o))) => {
            wrote();
            d.run(&format!("insert into org (org) values ({}) on conflict do nothing", lit(&o)))
        }
        Some(_) => Ok(()),
        None => std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display())),
    }
}

/// The files of one kind in a folder with what each holds, by name.
pub fn read_all(dir: &Path, ext: &str) -> Vec<(PathBuf, String)> {
    // Many values at once, each with its tag: `sql` gives an array of {'k': name, 'v': tag, 'b': value}.
    let rows = |d: &Db, of: &dyn Fn(String) -> Place, sql: String| -> Vec<(PathBuf, String)> {
        let got = failed(d.ask(&sql));
        got.map(|j| {
            j.as_arr()
                .iter()
                .filter_map(|r| {
                    let k = r.get("k")?.as_str()?.to_string();
                    let f = dir.join(format!("{k}.{ext}"));
                    let (tag, text) = take_value(&of(k), Some(r.clone()));
                    seen(&f, tag);
                    Some((f, text?))
                })
                .collect()
        })
        .unwrap_or_default()
    };
    if let Some(v) = kept(dir, ext, |k| match k {
        Kept::Many(v) => Some(v.clone()),
        _ => None,
    }) {
        return v;
    }
    let through = |v: Vec<(PathBuf, String)>| {
        keep(dir, ext, Kept::Many(v.clone()));
        v
    };
    match place(dir) {
        Some((d, Place::Parts(o))) if ext == "json" => {
            let of = |k: String| Place::Part(o.clone(), k);
            through(rows(d, &of, format!("select coalesce(json_agg(json_build_object('k', id, 'v', tag(j), 'b', j) order by id), '[]') from (select id, part_json(org, id) j from part where org = {}) x", lit(&o))))
        }
        Some((d, Place::Maker("fact", m))) if ext == "json" => {
            let of = |k: String| Place::Leaf("fact", m.clone(), k);
            through(rows(d, &of, format!("select coalesce(json_agg(json_build_object('k', mpn, 'v', tag(j), 'b', j) order by mpn), '[]') from (select mpn, fact_json(maker, mpn) j from fact where maker = {}) x", lit(&m))))
        }
        Some((d, Place::Maker("digest", m))) if ext == "md" => {
            let of = |k: String| Place::Leaf("digest", m.clone(), k);
            through(rows(d, &of, format!("select coalesce(json_agg(json_build_object('k', mpn, 'v', md5(body), 'b', to_json(body)) order by mpn), '[]') from digest where maker = {}", lit(&m))))
        }
        // Every part's price history in one question: a file of lines for each part that has any.
        Some((d, Place::PriceDir(o))) if ext == "jsonl" => {
            let got = failed(d.ask(&format!("select coalesce(json_agg(json_build_object('k', part, 'b', lines) order by part), '[]') from (select part, json_agg(price_json(s) order by n) as lines from price_seen s where org = {} group by part) t", lit(&o))));
            got.map(|j| j.as_arr().iter().filter_map(|r| Some((dir.join(format!("{}.{ext}", r.get("k")?.as_str()?)), r.get("b")?.as_arr().iter().map(|l| l.write()).collect::<Vec<_>>().join("\n")))).collect()).unwrap_or_default()
        }
        Some(_) => Vec::new(),
        None => {
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == ext)).collect()).unwrap_or_default();
            files.sort();
            files.into_iter().filter_map(|f| std::fs::read_to_string(&f).ok().map(|t| (f, t))).collect()
        }
    }
}

/// The files of one kind in a folder, by name.
pub fn files(dir: &Path, ext: &str) -> Vec<PathBuf> {
    match place(dir) {
        Some((d, Place::Maker(t, m))) => names(d, &format!("select coalesce(json_agg(mpn order by mpn), '[]') from {t} where maker = {}", lit(&m))).into_iter().map(|n| dir.join(format!("{n}.{ext}"))).collect(),
        Some((d, Place::Parts(o))) => names(d, &format!("select coalesce(json_agg(id order by id), '[]') from part where org = {}", lit(&o))).into_iter().map(|n| dir.join(format!("{n}.{ext}"))).collect(),
        Some(_) => Vec::new(),
        None => {
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == ext)).collect()).unwrap_or_default();
            files.sort();
            files
        }
    }
}

/// The whole documents of a catalogue, by name: with a database those it has, in files the
/// `.json` files beside its folders.
pub fn doc_names(org_dir: &Path) -> Vec<String> {
    match place(org_dir) {
        Some((d, Place::Org(o))) => names(d, &format!("select coalesce(json_agg(n), '[]') from doc_names({}) n", lit(&o))),
        Some(_) => Vec::new(),
        None => files(org_dir, "json").iter().filter_map(|f| f.file_stem().map(|s| s.to_string_lossy().to_string())).collect(),
    }
}

/// With a database: note that what was written since the last note belongs together and why
/// (what a commit is to a catalogue kept in files). Nothing is noted when nothing was written.
pub fn note_change(org: Option<&str>, message: &str) -> Result<(), String> {
    let Some(d) = db::get() else { return Ok(()) };
    let dirty = DIRTY.lock().map(|mut f| std::mem::replace(&mut *f, false)).unwrap_or(false);
    if !dirty {
        return Ok(());
    }
    d.run(&format!("insert into change (org, who, message) values ({}, current_setting('sourcecraft.who', true), {})", org.map(lit).unwrap_or_else(|| "null".into()), lit(message)))
}
