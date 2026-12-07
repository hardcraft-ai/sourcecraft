// SPDX-License-Identifier: Apache-2.0
//! Between the files and the database: a home kept in files taken into the database
//! (`sourcecraft db import`), the database written out as a home of files (`sourcecraft db export`,
//! a copy to keep, or the way back), and the public facts written out for the public repository
//! (`sourcecraft facts dump`).

use crate::db::{jlit, lit, Db};
use crate::json::Json;
use crate::store;
use std::path::{Path, PathBuf};

/// The whole documents of a catalogue.
pub const DOCS: &[&str] = &["stock", "needs", "products", "watch", "catalogue"];

#[derive(Default)]
pub struct Moved {
    /// (organisation, parts, lines of price history, documents)
    pub orgs: Vec<(String, usize, usize, usize)>,
    /// Organisations left alone because the database has them already.
    pub there: Vec<String>,
    pub facts: usize,
    pub facts_there: usize,
    pub digests: usize,
    pub digests_there: usize,
    /// Files that could not be taken, with why.
    pub faults: Vec<String>,
}

fn files_of(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == ext)).collect()).unwrap_or_default();
    v.sort();
    v
}

fn dirs_of(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}

fn stem(f: &Path) -> String {
    f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Rows as statements of at most `per` rows each.
fn inserts(head: &str, rows: &[String], tail: &str, per: usize) -> String {
    rows.chunks(per).map(|c| format!("{head} values\n{}\n{tail};\n", c.join(",\n"))).collect()
}

/// Take a home of files into the database: every catalogue with its parts, price history and
/// documents, the facts and the digests. What the database has already is left as it is (an
/// organisation as a whole, a fact, a digest), unless `replace`: then the files win.
pub fn import(d: &Db, home: &Path, facts: &Path, digests: &Path, replace: bool) -> Result<Moved, String> {
    let mut m = Moved::default();
    let have: Vec<String> = d.ask("select coalesce(json_agg(org), '[]') from org")?.map(|j| j.as_arr().iter().filter_map(|o| o.as_str().map(String::from)).collect()).unwrap_or_default();
    for dir in dirs_of(home).into_iter().filter(|p| p.join("parts").is_dir()) {
        let org = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if have.contains(&org) && !replace {
            m.there.push(org);
            continue;
        }
        let o = lit(&org);
        let mut json_of = |f: &Path| -> Option<Json> {
            match std::fs::read_to_string(f).map_err(|e| e.to_string()).and_then(|t| Json::parse(&t)) {
                Ok(j) => Some(j),
                Err(e) => {
                    m.faults.push(format!("{}: {e}", f.display()));
                    None
                }
            }
        };
        let parts: Vec<String> = files_of(&dir.join("parts"), "json").iter().filter_map(|f| json_of(f).map(|j| format!("({o}, {}, {})", lit(&stem(f)), jlit(&j)))).collect();
        let docs: Vec<String> = DOCS.iter().map(|n| dir.join(format!("{n}.json"))).filter(|f| f.is_file()).filter_map(|f| json_of(&f).map(|j| format!("({o}, {}, {})", lit(&stem(&f)), jlit(&j)))).collect();
        let mut lines = Vec::new();
        for f in files_of(&dir.join("prices"), "jsonl") {
            for l in std::fs::read_to_string(&f).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()) {
                match Json::parse(l) {
                    Ok(j) => lines.push(format!("({o}, {}, {})", lit(&stem(&f)), jlit(&j))),
                    Err(e) => m.faults.push(format!("{}: a line that is not JSON ({e})", f.display())),
                }
            }
        }
        let over = |t: &str, k: &str| format!("on conflict (org, {k}) do update set body = excluded.body, version = {t}.version + 1, changed = now() where {t}.body::text is distinct from excluded.body::text");
        let mut sql = format!("begin;\ninsert into org (org) values ({o}) on conflict do nothing;\n");
        sql += &inserts("insert into part (org, id, body)", &parts, &over("part", "id"), 100);
        sql += &inserts("insert into doc (org, name, body)", &docs, &over("doc", "name"), 100);
        sql += &format!("delete from price where org = {o};\n");
        sql += &inserts("insert into price (org, part, body)", &lines, "", 500);
        sql += &format!(
            "insert into change (org, who, message) values ({o}, current_setting('sourcecraft.who', true), {});\ncommit",
            lit(&format!("Taken in from files ({}): {} parts, {} lines of price history, {} documents", dir.display(), parts.len(), lines.len(), docs.len()))
        );
        d.run(&sql)?;
        m.orgs.push((org, parts.len(), lines.len(), docs.len()));
    }
    // Facts and digests: maker's folder, a file a part.
    let mut shelf = |t: &str, dir: &Path, ext: &str| -> Result<(usize, usize), String> {
        let mut rows = Vec::new();
        for maker in dirs_of(dir) {
            let mk = lit(&maker.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
            for f in files_of(&maker, ext) {
                let text = match std::fs::read_to_string(&f) {
                    Ok(t) => t,
                    Err(e) => {
                        m.faults.push(format!("{}: {e}", f.display()));
                        continue;
                    }
                };
                let body = if t == "digest" {
                    lit(&text)
                } else {
                    match Json::parse(&text) {
                        Ok(j) => jlit(&j),
                        Err(e) => {
                            m.faults.push(format!("{}: {e}", f.display()));
                            continue;
                        }
                    }
                };
                rows.push(format!("({mk}, {}, {body})", lit(&stem(&f))));
            }
        }
        if rows.is_empty() {
            return Ok((0, 0));
        }
        let tail = if replace {
            format!("on conflict (maker, mpn) do update set body = excluded.body, version = {t}.version + 1, changed = now() where {t}.body::text is distinct from excluded.body::text returning 1")
        } else {
            "on conflict do nothing returning 1".to_string()
        };
        let mut taken = 0;
        for c in rows.chunks(100) {
            let n = d.text(&format!("with w as (insert into {t} (maker, mpn, body) values\n{}\n{tail}) select count(*) from w", c.join(",\n")))?;
            taken += n.trim().parse::<usize>().unwrap_or(0);
        }
        if taken > 0 {
            d.run(&format!("insert into change (org, who, message) values (null, current_setting('sourcecraft.who', true), {})", lit(&format!("Taken in from files ({}): {taken} {t}s", dir.display()))))?;
        }
        Ok((taken, rows.len() - taken))
    };
    (m.facts, m.facts_there) = shelf("fact", facts, "json")?;
    (m.digests, m.digests_there) = shelf("digest", digests, "md")?;
    Ok(m)
}

fn put(f: &Path, text: &str) -> Result<bool, String> {
    if std::fs::read_to_string(f).is_ok_and(|was| was == text) {
        return Ok(false);
    }
    if let Some(p) = f.parent() {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    std::fs::write(f, text).map_err(|e| format!("{}: {e}", f.display()))?;
    Ok(true)
}

/// Write a folder of makers' folders (the facts, the digests) from the store into a folder of
/// files. Returns how many files there are, how many of them changed, and the files of the
/// folder that the store does not have (they are left alone and named).
pub fn dump(from: &Path, to: &Path, ext: &str) -> Result<(usize, usize, Vec<PathBuf>), String> {
    let (mut all, mut changed) = (0, 0);
    let mut kept = Vec::new();
    for maker in store::subdirs(from) {
        let name = maker.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        for (f, text) in store::read_all(&maker, ext) {
            let out = to.join(&name).join(f.file_name().unwrap_or_default());
            all += 1;
            if put(&out, &text)? {
                changed += 1;
            }
            kept.push(out);
        }
    }
    if let Some(e) = store::fault() {
        return Err(e);
    }
    let extra: Vec<PathBuf> = dirs_of(to).iter().flat_map(|m| files_of(m, ext)).filter(|f| !kept.contains(f)).collect();
    Ok((all, changed, extra))
}

/// Write everything the store has into a folder as a home of files: every catalogue, the facts
/// and the digests. The folder can then be used as a home without a database.
pub fn export(home: &Path, to: &Path) -> Result<Moved, String> {
    let mut m = Moved::default();
    for org in crate::catalog::orgs() {
        let (from, out) = (home.join(&org), to.join(&org));
        std::fs::create_dir_all(out.join("prices")).map_err(|e| format!("{}: {e}", out.display()))?;
        let parts = store::read_all(&from.join("parts"), "json");
        let mut lines = 0;
        for (f, text) in &parts {
            put(&out.join("parts").join(f.file_name().unwrap_or_default()), text)?;
            if let Some(h) = store::read(&from.join("prices").join(format!("{}.jsonl", stem(f)))) {
                let h = if h.ends_with('\n') { h } else { h + "\n" };
                lines += h.lines().count();
                put(&out.join("prices").join(format!("{}.jsonl", stem(f))), &h)?;
            }
        }
        let mut docs = 0;
        for n in DOCS {
            if let Some(t) = store::read(&from.join(format!("{n}.json"))) {
                put(&out.join(format!("{n}.json")), &t)?;
                docs += 1;
            }
        }
        m.orgs.push((org, parts.len(), lines, docs));
    }
    m.facts = dump(&home.join("facts"), &to.join("facts"), "json")?.0;
    m.digests = dump(&home.join("digests"), &to.join("digests"), "md")?.0;
    match store::fault() {
        Some(e) => Err(e),
        None => Ok(m),
    }
}

/// What the database holds: the version of its tables, each organisation with its counts, the
/// facts, the digests and the last change.
pub fn status(d: &Db) -> Result<Json, String> {
    d.ask(&format!(
        "select json_build_object('version', (select value from meta where key = 'version'),
           'orgs', (select coalesce(json_agg(json_build_object('org', o.org, 'parts', (select count(*) from part p where p.org = o.org),
                    'prices', (select count(*) from price p where p.org = o.org), 'docs', (select count(*) from doc x where x.org = o.org)) order by o.org), '[]') from org o),
           'facts', (select count(*) from fact), 'digests', (select count(*) from digest), 'changes', (select count(*) from change),
           'last', (select json_build_object('at', {AT}, 'org', org, 'who', who, 'message', message) from change order by n desc limit 1))"
    ))?
    .ok_or_else(|| "database: no answer".to_string())
}

const AT: &str = "to_char(at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')";

/// The last changes, the newest first.
pub fn log(d: &Db, org: Option<&str>, n: usize) -> Result<Vec<Json>, String> {
    let cond = org.map(|o| format!("where org = {}", lit(o))).unwrap_or_default();
    Ok(d.ask(&format!("select coalesce(json_agg(json_build_object('n', n, 'at', {AT}, 'org', org, 'who', who, 'message', message) order by n desc), '[]') from (select * from change {cond} order by n desc limit {n}) c"))?.map(|j| j.as_arr().to_vec()).unwrap_or_default())
}
