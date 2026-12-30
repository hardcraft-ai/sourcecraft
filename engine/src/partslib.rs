// SPDX-License-Identifier: Apache-2.0
//! The public parts library (https://parts.hardcraft.ai) as this machine uses it: its index kept here, asked again
//! once a day, and the parts a board needs put into the board's own project.
//!
//! The index is taken whole and looked in on this machine, so that no part number of anybody's catalogue is ever sent
//! out: the library is told only the names of its own parts whose drawings are fetched. A part is the same one when its
//! maker and the maker's number are the same; sellers' codes play no part in it.
//!
//! `add` writes the parts into `DIR/lib`, the library `sourcecraft cad board` makes, and leaves the schematics and the
//! board as they are. `lib/library.json` keeps which revision of the library's part was taken, so `update` can tell
//! what has changed since.

use crate::cadlib::{items, quoted_after, with_model};
use crate::catalog::{plain, text, Catalog};
use crate::json::Json;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const HOME: &str = "https://parts.hardcraft.ai";
/// How a piece of a project's library says it came from here: `parts library ID rev REV`.
pub const FROM: &str = "parts library ";
const DAY: u64 = 24 * 3600;

/// The library's address: `SOURCECRAFT_PARTS`, else `parts` in settings.json, else the public one; none when set to `none`.
pub fn address() -> Option<String> {
    let set = std::env::var("SOURCECRAFT_PARTS").ok().filter(|v| !v.is_empty());
    let own = || Json::parse(&std::fs::read_to_string(crate::home().join("settings.json")).ok()?).ok().map(|j| text(&j, "parts")).filter(|v| !v.is_empty());
    let a = set.or_else(own).unwrap_or_else(|| HOME.to_string());
    (a != "none").then(|| a.trim_end_matches('/').to_string())
}

fn file() -> PathBuf {
    crate::home().join("parts-library.json")
}

/// The index as this machine has it, without asking anybody.
pub fn kept() -> Option<Json> {
    let j = Json::parse(&std::fs::read_to_string(file()).ok()?).ok()?;
    (Some(text(&j, "from")) == address()).then_some(j)
}

fn get(url: &str, tag: Option<&str>, most: u32) -> Result<(u16, String, String), String> {
    if url.contains(['"', '\\', '\n']) {
        return Err(format!("{url}: not an address"));
    }
    let mut c = format!("url = \"{url}\"\ncompressed\nlocation\nproto = \"=https,http\"\nmax-time = {most}\nuser-agent = \"sourcecraft/{}\"\n", env!("CARGO_PKG_VERSION"));
    if let Some(t) = tag.filter(|t| !t.contains(['\\', '\n'])) {
        c += &format!("header = \"If-None-Match: {}\"\n", t.replace('"', "\\\""));
    }
    let mut child = Command::new("curl").args(["-s", "-w", "\n%{http_code} %header{etag}", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("curl: {e}"))?;
    child.stdin.take().ok_or("curl: no input")?.write_all(c.as_bytes()).map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let t = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, end) = t.rsplit_once('\n').unwrap_or(("", &t));
    let (code, tag) = end.split_once(' ').unwrap_or((end, ""));
    Ok((code.parse().unwrap_or(0), body.to_string(), tag.trim().to_string()))
}

/// A name that may become a file's name and stand in KiCad's quotes, whatever the server answered.
fn name_ok(n: &str) -> bool {
    n.starts_with(|c: char| c.is_ascii_alphanumeric()) && n.chars().all(|c| c.is_ascii_alphanumeric() || "_.+-".contains(c)) && !n.contains("..")
}

/// Whether a text is one whole s-expression that begins with `head`, its brackets even.
fn whole(t: &str, head: &str) -> bool {
    let (mut depth, mut quoted, mut skip, mut ends) = (0i32, false, false, 0);
    for c in t.trim().chars() {
        if skip {
            skip = false;
        } else if quoted {
            skip = c == '\\';
            quoted = c != '"';
        } else {
            match c {
                '"' => quoted = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    ends += i32::from(depth == 0);
                }
                _ => {}
            }
        }
    }
    depth == 0 && ends == 1 && !quoted && t.trim().starts_with(head) && t.trim().ends_with(')')
}

/// Ask the library whether its index has changed and keep the new one. The index, and what happened in words.
pub fn sync() -> Result<(Json, String), String> {
    let from = address().ok_or("the parts library is turned off here (SOURCECRAFT_PARTS, or \"parts\" in settings.json, is none)")?;
    let old = kept();
    let tag = old.as_ref().map(|o| text(o, "tag")).filter(|t| !t.is_empty());
    let (code, body, tag) = get(&format!("{from}/api/index"), tag.as_deref(), 60)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (mut j, said) = match (code, old) {
        (304, Some(o)) => {
            let n = o.get("parts").map(|p| p.as_arr().len()).unwrap_or(0);
            (o, format!("{n} parts, nothing new"))
        }
        (200, old) => {
            let mut j = Json::parse(&body).map_err(|e| format!("{from}: {e}"))?;
            let new: Vec<Json> = j.get("parts").map(|p| p.as_arr()).unwrap_or(&[]).iter().filter(|p| name_ok(&text(p, "id")) && name_ok(&text(p, "footprint"))).cloned().collect();
            if new.is_empty() {
                return Err(format!("{from}: no parts in its answer"));
            }
            let was: BTreeMap<String, String> = old.iter().flat_map(|o| o.get("parts").map(|p| p.as_arr().to_vec()).unwrap_or_default()).map(|p| (text(&p, "id"), text(&p, "rev"))).collect();
            let added = new.iter().filter(|p| !was.contains_key(&text(p, "id"))).count();
            let changed = new.iter().filter(|p| was.get(&text(p, "id")).is_some_and(|r| *r != text(p, "rev"))).count();
            let said = if was.is_empty() { format!("{} parts", new.len()) } else { format!("{} parts, {added} new, {changed} drawn anew", new.len()) };
            j.set("parts", Json::Arr(new));
            j.set("tag", tag.into());
            (j, said)
        }
        (0, _) => return Err(format!("{from} does not answer")),
        (c, _) => return Err(format!("{from} answered {c}")),
    };
    j.set("from", from.as_str().into());
    j.set("asked", (now as f64).into());
    j.set("on", crate::time::now_iso().get(..10).unwrap_or("").into());
    std::fs::create_dir_all(crate::home()).map_err(|e| e.to_string())?;
    let part = file().with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, j.write()).and_then(|_| std::fs::rename(&part, file())).map_err(|e| format!("{}: {e}", file().display()))?;
    Ok((j, said))
}

/// The index, asked again when it is a day old; an old one does when the library cannot be reached.
pub fn index() -> Result<Json, String> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    match kept() {
        Some(j) if now.saturating_sub(j.get("asked").and_then(|v| v.as_f64()).unwrap_or(0.0) as u64) < DAY => Ok(j),
        Some(j) => Ok(sync().map(|s| s.0).unwrap_or_else(|e| {
            eprintln!("sourcecraft: {e}: the index of {} is used", text(&j, "on"));
            j
        })),
        None => sync().map(|s| s.0),
    }
}

/// The part of this maker and number: the library's own names (R_0603) are found too, when no maker is asked for.
pub fn find<'a>(index: &'a Json, number: &str, maker: Option<&str>) -> Option<&'a Json> {
    let (want, all) = (plain(number), index.get("parts").map(|p| p.as_arr()).unwrap_or(&[]));
    let maker = maker.unwrap_or("");
    if want.is_empty() {
        return None;
    }
    // What follows a # in Renesas's and Analog's numbers is the packing (R7FA4M1AB3CFM#AA0, LT3045EDD#TRPBF): the part is the same.
    let bare = |n: &str| plain(n.split('#').next().unwrap_or(""));
    let made = |p: &&Json| !crate::makers::differ(&text(p, "maker"), maker);
    all.iter()
        .find(|p| plain(&text(p, "mpn")) == want && made(p))
        .or_else(|| all.iter().find(|p| (number.contains('#') || text(p, "mpn").contains('#')) && !bare(number).is_empty() && bare(&text(p, "mpn")) == bare(number) && made(p)))
        .or_else(|| all.iter().find(|p| maker.is_empty() && text(p, "id").eq_ignore_ascii_case(number.trim())))
}

/// The library's part of no one maker that draws this part of the catalogue: a chip resistor, capacitor, inductor,
/// ferrite bead or LED by the footprint it is made on, a common part (BAV99,215) by its number and the footprint.
/// Both must be told by the catalogue: nothing is guessed from the number alone, and a diode is not taken for another kind.
pub fn common<'a>(index: &'a Json, part: &Json) -> Option<&'a Json> {
    let foot = [["view", "footprint"], ["cad", "footprint"]].iter().filter_map(|w| part.path(w).and_then(|f| f.as_str())).find(|f| !f.is_empty()).map(String::from).unwrap_or_else(|| text(part, "package"));
    let foot = foot.rsplit(':').next().unwrap_or("");
    let mpn = text(part, "mpn");
    let number = mpn.split(',').next().unwrap_or("").trim();
    let told = format!("{} {}", text(part, "category"), text(part, "description")).to_lowercase();
    let chip = foot.split_once('_').filter(|(_, size)| size.ends_with("Metric")).and_then(|(kind, _)| match kind {
        "L" if told.contains("ferrite") => Some("FB_"),
        "FB" => Some("FB_"),
        "R" => Some("R_"),
        "C" => Some("C_"),
        "L" => Some("L_"),
        "LED" => Some("LED_"),
        _ => None,
    });
    index.get("parts").map(|p| p.as_arr()).unwrap_or(&[]).iter().filter(|p| text(p, "mpn").is_empty() && !foot.is_empty()).find(|p| {
        let (id, drawn) = (text(p, "id"), text(p, "footprint"));
        match chip {
            // KiCad has the beads on the inductors' lands: the size is what must agree.
            Some(k) => id.starts_with(k) && drawn.split_once('_').map(|d| d.1) == foot.split_once('_').map(|d| d.1),
            None => drawn == foot && !number.is_empty() && id.eq_ignore_ascii_case(number),
        }
    })
}

/// Whether the catalogue takes its parts into use only through the library (`sourcecraft settings set drawings library`).
pub fn only(cat: &Catalog) -> bool {
    cat.doc("catalogue").is_some_and(|k| text(&k, "drawings") == "library")
}

/// What the library draws a part of the catalogue with: the very part, or the common one of its kind and size.
pub fn held<'a>(index: &'a Json, part: &Json) -> Option<&'a Json> {
    let maker = text(part, "maker");
    // The library's own names (BAV99) are a common part's: they are told by the footprint too, never by the name alone.
    crate::catalog::numbers(part).iter().find_map(|n| find(index, n, Some(&maker)).filter(|p| !text(p, "mpn").is_empty())).or_else(|| common(index, part))
}

/// The index, and whether it holds the part: asked anew when it does not, for the part may have been drawn today.
pub fn index_for(part: &Json) -> Result<(Json, bool), String> {
    let i = index()?;
    if held(&i, part).is_some() {
        return Ok((i, true));
    }
    let i = sync()?.0;
    let has = held(&i, part).is_some();
    Ok((i, has))
}

/// A part comes into use only when the library has it, where the catalogue says so.
pub fn gate(cat: &Catalog, part: &Json) -> Result<(), String> {
    if !only(cat) || index_for(part)?.1 {
        return Ok(());
    }
    Err(format!("{} {}: {NOT_YET}", text(part, "id"), text(part, "mpn")))
}

pub const NOT_YET: &str = "not in the parts library, and this catalogue takes parts into use only from there (settings: drawings library). It waits in sourcecraft parts wanted until it is drawn";

/// The parts of the catalogue the library does not have yet: those of active products first, then the wished, then the
/// newest. What is drawn next is taken from here.
pub fn wanted(index: &Json, parts: &[Json], active: &dyn Fn(&str) -> bool) -> Vec<Json> {
    let mut out: Vec<(bool, bool, String, Json)> = parts
        .iter()
        .filter(|p| !text(p, "mpn").is_empty() && held(index, p).is_none())
        .map(|p| {
            let (id, wish) = (text(p, "id"), crate::preferred::wished(p));
            let used = active(&id);
            let mut j = Json::obj(vec![("in_products", used.into()), ("preferred", wish.into()), ("generic", p.get("generic").and_then(|v| v.as_bool()).unwrap_or(false).into())]);
            for k in ["id", "mpn", "maker", "package", "datasheet", "description"] {
                j.set(k, text(p, k).into());
            }
            (used, wish, id, j)
        })
        .collect();
    out.sort_by(|a, b| (b.0, b.1, b.2.len(), &b.2).cmp(&(a.0, a.1, a.2.len(), &a.2)));
    out.into_iter().map(|x| x.3).collect()
}

/// Parts with every one of the words in their name, number, maker or footprint.
pub fn search<'a>(index: &'a Json, words: &[String]) -> Vec<&'a Json> {
    let words: Vec<String> = words.iter().flat_map(|w| w.split_whitespace()).map(|w| w.to_lowercase()).collect();
    index.get("parts").map(|p| p.as_arr()).unwrap_or(&[]).iter().filter(|p| {
        let t = ["id", "title", "group", "footprint", "maker", "mpn"].map(|k| text(p, k)).join(" ").to_lowercase();
        words.iter().all(|w| t.contains(w.as_str()))
    }).collect()
}

/// What the maker says of the part's life, when it is told: active, nrnd, obsolete ...
pub fn status(p: &Json) -> String {
    p.path(&["attributes", "status", "value"]).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

/// The part as `lookup` and the pages tell it.
pub fn brief(p: &Json) -> Json {
    let at = address().unwrap_or_else(|| HOME.into());
    let mut j = Json::obj(vec![("page", format!("{at}/part/{}", text(p, "id")).into()), ("status", status(p).into())]);
    for k in ["id", "title", "maker", "mpn", "footprint", "rev"] {
        j.set(k, text(p, k).into());
    }
    for k in ["source", "attributes", "proven"] {
        j.set(k, p.get(k).cloned().unwrap_or(Json::Null));
    }
    // The maker's errata sheets and development kits, digested: where each is read.
    let papers: Vec<Json> = papers(p).into_iter().map(|(id, mut d)| {
        d.set("read", format!("{at}/doc/{id}.md").into());
        d
    }).collect();
    if !papers.is_empty() {
        j.set("docs", Json::Arr(papers));
    }
    j
}

/// The digests the library has of the documents beside the part's datasheet: (id, what the index tells of it).
pub fn papers(p: &Json) -> Vec<(String, Json)> {
    p.get("docs").map(|d| d.as_arr()).unwrap_or(&[]).iter().map(|d| (text(d, "id"), d.clone())).filter(|(id, _)| name_ok(id)).collect()
}

/// One digest as text.
pub fn paper(id: &str) -> Result<String, String> {
    let from = address().ok_or("the parts library is turned off here")?;
    match get(&format!("{from}/doc/{}.md", id.replace('+', "%2B")), None, 60)? {
        (200, t, _) if t.starts_with("# ") => Ok(t.trim_end().to_string() + "\n"),
        (0, ..) => Err(format!("{from} does not answer")),
        (c, ..) => Err(format!("{id}: {from} answered {c}")),
    }
}

/// The digests of these parts into the project, lib/notes/ID.md, beside what is drawn. The parts are of use without
/// them: what could not be fetched is told and no more.
pub fn notes(dir: &Path, parts: &[&Json]) -> Vec<String> {
    let mut of: BTreeMap<String, (Json, Vec<String>)> = BTreeMap::new();
    for p in parts {
        for (id, d) in papers(p) {
            of.entry(id).or_insert_with(|| (d, Vec::new())).1.push(text(p, "id"));
        }
    }
    let to = dir.join("lib/notes");
    of.into_iter().map(|(id, (d, whose))| {
        let what = if text(&d, "kind") == "kit" { "how the maker uses it" } else { "errata" };
        let put = |t: String| std::fs::create_dir_all(&to).and_then(|_| std::fs::write(to.join(format!("{id}.md")), t)).map_err(|e| format!("{}: {e}", to.display()));
        match paper(&id).and_then(put) {
            Ok(()) => format!("{}: {what}, read it before drawing: lib/notes/{id}.md", whose.join(", ")),
            Err(e) => format!("{}: {what} not taken: {e}", whose.join(", ")),
        }
    }).collect()
}

// ---- into a project ------------------------------------------------------------------------------------------

/// The project's own library as it is: its name, its symbols, and what library.json tells.
struct Shelf {
    dir: PathBuf,
    nick: String,
    symbols: Vec<String>,
    told: Json,
}

fn field(told: &Json, kind: &str, name: &str) -> Option<Json> {
    told.get(kind)?.as_arr().iter().find(|x| text(x, "name").eq_ignore_ascii_case(name)).cloned()
}

/// Which part and revision of the library a piece is: `parts library ID rev REV`.
pub fn taken(source: &str) -> Option<(&str, &str)> {
    source.strip_prefix(FROM)?.split_once(" rev ")
}

fn open(dir: &Path, name: Option<&str>) -> Result<Shelf, String> {
    let dir = crate::cadlib::whole_path(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let pro = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path())).find(|p| p.extension().is_some_and(|e| e == "kicad_pro")).ok_or_else(|| format!("{}: no KiCad project (*.kicad_pro)", dir.display()))?;
    let told = std::fs::read_to_string(dir.join("lib/library.json")).ok().and_then(|t| Json::parse(&t).ok()).unwrap_or_else(|| Json::obj(vec![]));
    let had = text(&told, "library");
    if let Some(n) = name.filter(|n| !had.is_empty() && *n != had) {
        return Err(format!("--name {n}: the project's library is called {had} already"));
    }
    let nick = if had.is_empty() { name.map(String::from).unwrap_or_else(|| pro.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()) } else { had };
    if nick.is_empty() || nick.contains([':', '/', '"', '\\', '$']) {
        return Err(format!("{nick}: not a name for a library, give one with --name"));
    }
    let symbols = std::fs::read_to_string(dir.join(format!("lib/{nick}.kicad_sym"))).map(|t| items(&t).into_iter().filter(|i| i.starts_with("(symbol \"")).map(String::from).collect()).unwrap_or_default();
    Ok(Shelf { dir, nick, symbols, told })
}

/// A library table with the project's library in it, the others left as they are. None when it is there already.
fn table(shelf: &Shelf, kind: &str, uri: &str) -> Result<Option<String>, String> {
    let f = shelf.dir.join(format!("{kind}-lib-table"));
    let t = std::fs::read_to_string(&f).unwrap_or_else(|_| format!("({kind}_lib_table\n  (version 7)\n)\n"));
    for i in items(&t).into_iter().filter(|i| i.starts_with("(lib ")) {
        let quoted = |k: &str| quoted_after(i, &format!("({k} \"")).map(String::from).or_else(|| i.split_once(&format!("({k} ")).and_then(|x| x.1.split(')').next()).map(|v| v.trim().to_string())).unwrap_or_default();
        if quoted("name") == shelf.nick {
            return if quoted("uri") == uri { Ok(None) } else { Err(format!("{} has another library called {}: give this one a name with --name", f.display(), shelf.nick)) };
        }
    }
    let end = t.trim_end().strip_suffix(')').ok_or_else(|| format!("{}: not a library table", f.display()))?;
    Ok(Some(format!("{}\n  (lib (name \"{}\")(type \"KiCad\")(uri \"{uri}\")(options \"\")(descr \"The project's own library (sourcecraft)\"))\n)\n", end.trim_end(), shelf.nick)))
}

/// The drawings of these parts, looked through before anything is made of them: (parts, footprints).
fn drawings(ids: &[String]) -> Result<(Vec<Json>, Vec<Json>), String> {
    let from = address().ok_or("the parts library is turned off here")?;
    let (mut parts, mut feet) = (Vec::new(), Vec::<Json>::new());
    for some in ids.chunks(50) {
        let names: Vec<String> = some.iter().map(|i| i.replace('+', "%2B")).collect();
        let (code, body, _) = get(&format!("{from}/api/drawings?parts={}", names.join(",")), None, 120)?;
        if code != 200 {
            return Err(if code == 0 { format!("{from} does not answer") } else { format!("{from} answered {code}") });
        }
        let j = Json::parse(&body).map_err(|e| format!("{from}: {e}"))?;
        parts.extend(j.get("parts").map(|p| p.as_arr().to_vec()).unwrap_or_default());
        feet.extend(j.get("footprints").map(|p| p.as_arr().to_vec()).unwrap_or_default());
    }
    look_through(ids, &parts, &feet)?;
    Ok((parts, feet))
}

fn look_through(ids: &[String], parts: &[Json], feet: &[Json]) -> Result<(), String> {
    for i in ids {
        let p = parts.iter().find(|p| text(p, "id") == *i).ok_or_else(|| format!("{i}: the library sent no drawing"))?;
        let (s, f) = (text(p, "symbol"), text(p, "footprint"));
        if !s.is_empty() && !whole(&s, &format!("(symbol \"{i}\"")) {
            return Err(format!("{i}: the library's symbol is not whole"));
        }
        let b = feet.iter().find(|x| text(x, "name") == f).map(|x| (text(x, "body"), text(x, "step"))).ok_or_else(|| format!("{i}: the library sent no footprint {f}"))?;
        if !name_ok(&f) || !whole(&b.0, &format!("(footprint \"{f}\"")) || !(b.1.is_empty() || b.1.starts_with("ISO-10303-21")) {
            return Err(format!("{f}: the library's footprint is not whole"));
        }
    }
    Ok(())
}

/// What the project has of a part of the library already: its symbol, or, of a part drawn without one (a fiducial), the
/// footprint taken for that very part. A footprint alone tells of no part: many share one (SOT-23).
fn had(told: &Json, p: &Json) -> Option<Json> {
    let id = text(p, "id");
    field(told, "symbols", &id).or_else(|| field(told, "footprints", &text(p, "footprint")).filter(|x| taken(&text(x, "source")).is_some_and(|(of, _)| of == id)))
}

/// Put these parts of the library into the project; those there already are left as they are, or with `again` taken
/// anew. What happened, a line for each.
pub fn add(dir: &Path, parts: &[&Json], name: Option<&str>, again: bool) -> Result<Vec<String>, String> {
    let shelf = open(dir, name)?;
    let mut said = Vec::new();
    let mut take: Vec<&Json> = Vec::new();
    for p in parts {
        let id = text(p, "id");
        match had(&shelf.told, p).map(|x| text(&x, "source")) {
            Some(s) if taken(&s).is_none() => said.push(format!("{id}: the project has its own of that name, left as it is ({s})")),
            Some(s) if taken(&s).is_some_and(|(_, r)| r == text(p, "rev")) => said.push(format!("{id}: there already")),
            Some(_) if !again => said.push(format!("{id}: there already, but the library has drawn it anew: sourcecraft parts update {}", dir.display())),
            _ if take.iter().any(|t| text(t, "id") == id) => {}
            _ => take.push(p),
        }
    }
    if take.is_empty() {
        return Ok(said);
    }
    let ids: Vec<String> = take.iter().map(|p| text(p, "id")).collect();
    let (drawn, feet) = drawings(&ids)?;
    said.extend(put(shelf, &take, &drawn, &feet)?);
    Ok(said)
}

fn put(mut shelf: Shelf, take: &[&Json], drawn: &[Json], feet: &[Json]) -> Result<Vec<String>, String> {
    let (nick, lib) = (shelf.nick.clone(), shelf.dir.join("lib"));
    let mut said = Vec::new();
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    let mut lists: BTreeMap<&str, Vec<Json>> = ["symbols", "footprints"].into_iter().map(|k| (k, shelf.told.get(k).map(|l| l.as_arr().to_vec()).unwrap_or_default())).collect();
    let mut tell = |kind: &'static str, piece: Json| {
        let l = lists.entry(kind).or_default();
        l.retain(|x| !text(x, "name").eq_ignore_ascii_case(&text(&piece, "name")));
        l.push(piece);
        l.sort_by_key(|x| text(x, "name"));
    };
    for p in take {
        let (id, rev, public) = (text(p, "id"), text(p, "rev"), text(p, "footprint"));
        let source = format!("{FROM}{id} rev {rev}");
        let f = feet.iter().find(|x| text(x, "name") == public).ok_or("no footprint")?;
        // A footprint of the same name that came from elsewhere keeps its name; the library's stands beside it.
        let own = |n: &str| field(&shelf.told, "footprints", n).is_some_and(|x| taken(&text(&x, "source")).is_none()) || (field(&shelf.told, "footprints", n).is_none() && lib.join(format!("{nick}.pretty/{n}.kicad_mod")).is_file());
        let symbol = drawn.iter().find(|x| text(x, "id") == id).map(|x| text(x, "symbol")).unwrap_or_default();
        if symbol.is_empty() && own(&public) {
            said.push(format!("{id}: the project has its own footprint {public}, left as it is"));
            continue;
        }
        let fp = if own(&public) { format!("{public}_SC") } else { public.clone() };
        let mut body = text(f, "body").trim_end().replacen(&format!("(footprint \"{public}\""), &format!("(footprint \"{fp}\""), 1);
        let mut piece = Json::obj(vec![("name", fp.as_str().into()), ("was", format!("sourcecraft:{public}").into()), ("source", source.as_str().into())]);
        if !text(f, "step").is_empty() {
            body = with_model(&body, &format!("${{KIPRJMOD}}/lib/{nick}.3dshapes/{fp}.step"));
            files.push((lib.join(format!("{nick}.3dshapes/{fp}.step")), text(f, "step")));
            piece.set("model", format!("{fp}.step").into());
        }
        body.push('\n');
        piece.set("sum", crate::boardlib::sum(body.as_bytes()).into());
        files.push((lib.join(format!("{nick}.pretty/{fp}.kicad_mod")), body));
        tell("footprints", piece);
        if symbol.is_empty() {
            said.push(format!("{id}: footprint {nick}:{fp}, no symbol of its own"));
            continue;
        }
        let s = symbol.trim().replacen(&format!("\"sourcecraft:{public}\""), &format!("\"{nick}:{fp}\""), 1);
        if let Some(old) = shelf.symbols.iter().find(|b| quoted_after(b, "(symbol \"") == Some(id.as_str())) {
            match crate::symlib::fits(old, &s) {
                Ok(_) => {}
                Err(e) => said.push(format!("{id}: its pins have moved ({e}): update the symbol in the schematic and look at its wires")),
            }
        }
        shelf.symbols.retain(|b| quoted_after(b, "(symbol \"") != Some(id.as_str()));
        tell("symbols", Json::obj(vec![("name", id.as_str().into()), ("was", format!("sourcecraft:{id}").into()), ("source", source.as_str().into()), ("sum", crate::boardlib::sum(s.as_bytes()).into())]));
        shelf.symbols.push(s);
        said.push(format!("{id}: symbol {nick}:{id}, footprint {nick}:{fp}{}", match status(p).as_str() {
            "" | "active" => String::new(),
            s => format!("  NOTE: {s}, says the maker"),
        }));
    }
    shelf.symbols.sort_by_key(|b| quoted_after(b, "(symbol \"").unwrap_or("").to_string());
    // KiCad 10's words in a symbol ask for its version of the file.
    let newer = shelf.symbols.iter().any(|b| b.contains("(in_pos_files") || b.contains("(show_name") || b.contains("(power global)"));
    files.push((lib.join(format!("{nick}.kicad_sym")), format!("(kicad_symbol_lib\n\t(version {})\n\t(generator \"sourcecraft\")\n\t{}\n)\n", if newer { "20251024" } else { "20241209" }, shelf.symbols.join("\n\t"))));
    let mut told = Json::obj(vec![("library", nick.as_str().into()), ("made_by", format!("sourcecraft {}", env!("CARGO_PKG_VERSION")).into())]);
    for (k, l) in ["symbols", "footprints"].into_iter().filter_map(|k| lists.get(k).map(|l| (k, l.clone()))) {
        told.set(k, Json::Arr(l));
    }
    files.push((lib.join("library.json"), told.pretty()));
    for (kind, uri) in [("sym", format!("${{KIPRJMOD}}/lib/{nick}.kicad_sym")), ("fp", format!("${{KIPRJMOD}}/lib/{nick}.pretty"))] {
        if let Some(t) = table(&shelf, kind, &uri)? {
            files.push((shelf.dir.join(format!("{kind}-lib-table")), t));
        }
    }
    for (f, t) in &files {
        std::fs::create_dir_all(f.parent().unwrap_or(&lib)).and_then(|_| std::fs::write(f, t)).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(said)
}

/// The parts of the project that the library has drawn anew since they were taken, or has no more: (id, what).
pub fn changed(dir: &Path, index: &Json) -> Result<Vec<(String, String)>, String> {
    let shelf = open(dir, None)?;
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for k in ["symbols", "footprints"] {
        for x in shelf.told.get(k).map(|l| l.as_arr()).unwrap_or(&[]) {
            let source = text(x, "source");
            let Some((id, rev)) = taken(&source) else { continue };
            match index.get("parts").map(|p| p.as_arr()).unwrap_or(&[]).iter().find(|p| text(p, "id") == id) {
                None => out.insert(id.into(), "gone".into()),
                Some(p) if text(p, "rev") != rev => out.insert(id.into(), "changed".into()),
                Some(p) if ["nrnd", "last time buy", "obsolete"].contains(&status(p).as_str()) => out.insert(id.into(), status(p)),
                _ => None,
            };
        }
    }
    Ok(out.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> Json {
        Json::parse(r#"{"parts":[{"id":"REG33-NOPB","mpn":"REG33/NOPB","maker":"Texas Instruments","title":"REG33: regulator","footprint":"SOT-23-5","rev":"a1","attributes":{"status":{"value":"obsolete"}}},{"id":"R_0603","mpn":null,"maker":null,"title":"Resistor 0603","footprint":"R_0603","rev":"b1"}]}"#).unwrap()
    }
    fn drawn(x: &str) -> (Vec<Json>, Vec<Json>) {
        let s = format!("(symbol \"REG33-NOPB\" (property \"Footprint\" \"sourcecraft:SOT-23-5\") (symbol \"REG33-NOPB_1_1\" (pin input line (at {x} 0 0) (length 1) (name \"A\") (number \"1\"))))");
        (vec![Json::obj(vec![("id", "REG33-NOPB".into()), ("symbol", s.into()), ("footprint", "SOT-23-5".into())])],
         vec![Json::obj(vec![("name", "SOT-23-5".into()), ("body", "(footprint \"SOT-23-5\" (pad \"1\" smd rect) (model \"${X}/SOT-23-5.step\" (offset (xyz 0 0 0))))\n".into()), ("step", "ISO-10303-21;".into())])])
    }

    #[test]
    fn a_part_is_the_same_by_its_maker_and_number() {
        let i = index();
        assert_eq!(find(&i, "reg33 NOPB", Some("TI")).map(|p| text(p, "id")), Some("REG33-NOPB".into()));
        assert!(find(&i, "REG33/NOPB", Some("Acme")).is_none() && find(&i, "REG33", None).is_none() && find(&i, "", None).is_none());
        assert!(find(&i, "r_0603", None).is_some() && find(&i, "R_0603", Some("Yageo")).is_none());
        assert_eq!(search(&i, &["resistor 0603".into()]).len(), 1);
    }

    #[test]
    fn a_part_tells_where_its_errata_are_read() {
        let p = Json::parse(r#"{"id":"M1","docs":[{"id":"ES1","kind":"errata","title":"M1 errata","revision":"2"},{"id":"../x","kind":"kit"}]}"#).unwrap();
        assert_eq!(papers(&p).len(), 1, "a name that is no file name is left out");
        let b = brief(&p);
        assert!(text(&b.get("docs").unwrap().as_arr()[0], "read").ends_with("/doc/ES1.md"));
        assert!(brief(&index().get("parts").unwrap().as_arr()[0]).get("docs").is_none());
    }

    #[test]
    fn what_follows_a_hash_is_the_packing() {
        let i = Json::parse(r#"{"parts":[{"id":"M1","mpn":"M1ABFM","maker":"Renesas"},{"id":"LT1-PBF","mpn":"LT1EDD#PBF","maker":"Analog Devices"}]}"#).unwrap();
        let is = |n: &str, m: &str| find(&i, n, Some(m)).map(|p| text(p, "id")).unwrap_or_default();
        assert_eq!((is("M1ABFM#AA0", "Renesas Electronics"), is("M1ABFM", "Renesas")), ("M1".into(), "M1".into()));
        assert_eq!((is("LT1EDD#TRPBF", "Analog Devices"), is("LT1EDD", "Analog Devices")), ("LT1-PBF".into(), "LT1-PBF".into()));
        assert_eq!((is("M1ABFP#AA0", "Renesas"), is("#AA0", "Renesas"), is("M1ABFM#AA0", "Acme")), (String::new(), String::new(), String::new()));
    }

    #[test]
    fn a_common_part_is_drawn_by_the_library_part_of_no_maker() {
        let i = Json::parse(r#"{"parts":[{"id":"R_0603","footprint":"R_0603_1608Metric"},{"id":"L_0603","footprint":"L_0603_1608Metric"},{"id":"FB_0603","footprint":"FB_0603_1608Metric"},{"id":"D_SOD-123","footprint":"D_SOD-123"},{"id":"BAV99","footprint":"SOT-23"},{"id":"X1","mpn":"X1","maker":"Acme","footprint":"SOT-23"}]}"#).unwrap();
        let is = |t: &str| common(&i, &Json::parse(t).unwrap()).map(|p| text(p, "id")).unwrap_or_default();
        assert_eq!(is(r#"{"mpn":"0603WAF1002T5E","view":{"footprint":"Resistor_SMD:R_0603_1608Metric"}}"#), "R_0603");
        assert_eq!(is(r#"{"mpn":"A","package":"R_0603_1608Metric"}"#), "R_0603");
        assert_eq!(is(r#"{"mpn":"A","view":{"footprint":"Inductor_SMD:L_0603_1608Metric"}}"#), "L_0603");
        assert_eq!(is(r#"{"mpn":"A","category":"Ferrite Beads","view":{"footprint":"Inductor_SMD:L_0603_1608Metric"}}"#), "FB_0603");
        assert_eq!(is(r#"{"mpn":"BAV99,215","package":"SOT-23"}"#), "BAV99");
        for no in [r#"{"mpn":"BAV99,215","package":"SOT-323"}"#, r#"{"mpn":"BZT52C15","package":"D_SOD-123"}"#, r#"{"mpn":"A","package":"R_0805_2012Metric"}"#, r#"{"mpn":"X1","package":"SOT-23"}"#, r#"{"mpn":"A","package":"0603"}"#, r#"{"mpn":"A"}"#] {
            assert_eq!(is(no), "", "{no}");
        }
    }

    #[test]
    fn a_part_the_library_lacks_waits_and_is_not_taken_into_use() {
        let i = Json::parse(r#"{"parts":[{"id":"REG33-NOPB","mpn":"REG33/NOPB","maker":"Texas Instruments","footprint":"SOT-23-5"},{"id":"R_0603","footprint":"R_0603_1608Metric"},{"id":"BAV99","footprint":"SOT-23"}]}"#).unwrap();
        let p = |t: &str| Json::parse(t).unwrap();
        let parts = [
            p(r#"{"id":"P0001","mpn":"REG33/NOPB","maker":"TI"}"#),
            p(r#"{"id":"P0002","mpn":"RES10K","maker":"Yageo","generic":true,"cad":{"footprint":"Resistor_SMD:R_0603_1608Metric"}}"#),
            p(r#"{"id":"P0003","mpn":"NEW1","maker":"Acme"}"#),
            p(r#"{"id":"P0004","mpn":"REG33/NOPB","maker":"Acme"}"#),
            p(r#"{"id":"P0005","mpn":"OLD1","maker":"Acme"}"#),
            p(r#"{"id":"P0006","mpn":"BAV99","maker":"Acme","package":"SOT-323"}"#),
        ];
        assert_eq!(parts.iter().map(|p| held(&i, p).is_some()).collect::<Vec<_>>(), [true, true, false, false, false, false]);
        assert_eq!(wanted(&i, &parts, &|id| id == "P0003").iter().map(|p| text(p, "id")).collect::<Vec<_>>(), ["P0003", "P0006", "P0005", "P0004"]);
    }

    #[test]
    fn nothing_but_whole_drawings_under_plain_names_is_taken() {
        assert!(name_ok("LP5907MFX-3.3-NOPB") && !name_ok("../x") && !name_ok("a/b") && !name_ok("a..b") && !name_ok("") && !name_ok("a\"b"));
        assert!(whole("(symbol \"A\" (x \")\"))", "(symbol \"A\"") && !whole("(symbol \"A\")) (b)", "(symbol") && !whole("(symbol \"A\"", "(symbol") && !whole("(a) (b)", "(a"));
        let (p, f) = drawn("1");
        assert!(look_through(&["REG33-NOPB".into()], &p, &f).is_ok() && look_through(&["OTHER".into()], &p, &f).is_err() && look_through(&["REG33-NOPB".into()], &p, &[]).is_err());
    }

    #[test]
    fn a_footprint_brought_by_another_part_does_not_stand_for_a_part() {
        let told = |foot: &str| Json::parse(&format!(r#"{{"symbols":[{{"name":"AO3401A","source":"parts library AO3401A rev a1"}}],"footprints":[{{"name":"SOT-23","source":"{foot}"}}]}}"#)).unwrap();
        let part = |id: &str| Json::obj(vec![("id", id.into()), ("footprint", "SOT-23".into())]);
        // Brought by another part, or the project's own: the transistor is still to be taken.
        assert!(had(&told("parts library AO3401A rev a1"), &part("2N7002")).is_none() && had(&told("Package_TO_SOT_SMD"), &part("2N7002")).is_none());
        assert!(had(&told("parts library 2N7002 rev b1"), &part("AO3401A")).is_some());
        // A part drawn without a symbol is told by its own footprint.
        assert!(had(&told("parts library FID rev c1"), &part("FID")).is_some());
    }

    #[test]
    fn a_part_goes_into_a_project_and_stays_when_the_library_is_gathered() {
        let d = std::env::temp_dir().join(format!("sc-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("b.kicad_pro"), "{}").unwrap();
        std::fs::write(d.join("b.kicad_sch"), "(kicad_sch (lib_symbols))").unwrap();
        std::fs::write(d.join("fp-lib-table"), "(fp_lib_table\n  (version 7)\n  (lib (name \"mine\")(type \"KiCad\")(uri \"x\")))\n").unwrap();
        let i = index();
        let reg = find(&i, "REG33/NOPB", None).unwrap();
        let (p, f) = drawn("1");
        let said = put(open(&d, None).unwrap(), &[reg], &p, &f).unwrap();
        assert!(said[0].contains("b:SOT-23-5") && said[0].contains("obsolete"));
        let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap();
        assert!(read("lib/b.kicad_sym").contains("\"b:SOT-23-5\"") && read("lib/b.pretty/SOT-23-5.kicad_mod").contains("${KIPRJMOD}/lib/b.3dshapes/SOT-23-5.step") && read("lib/b.3dshapes/SOT-23-5.step").starts_with("ISO"));
        assert!(read("fp-lib-table").contains("\"mine\"") && read("fp-lib-table").contains("lib/b.pretty") && read("sym-lib-table").contains("lib/b.kicad_sym"));
        assert_eq!(changed(&d, &i).unwrap(), vec![("REG33-NOPB".to_string(), "obsolete".to_string())]);
        // Gathering the project's library keeps what is waiting to be used, and where it came from.
        assert!(crate::boardlib::gather(None, &d, None, true, false).unwrap());
        assert!(read("lib/b.kicad_sym").contains("REG33-NOPB") && read("lib/b.pretty/SOT-23-5.kicad_mod").contains("pad"));
        assert_eq!(changed(&d, &i).unwrap().len(), 1);
        // Drawn anew with a pin moved: told.
        let (p, f) = drawn("2");
        assert!(put(open(&d, None).unwrap(), &[reg], &p, &f).unwrap().iter().any(|s| s.contains("pins have moved")));
        assert!(open(&d, Some("other")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
