// SPDX-License-Identifier: Apache-2.0
//! A board's own library: everything a KiCad project draws with, gathered into the project.
//!
//! `sourcecraft cad board DIR` reads the project's schematics and board, finds each symbol, footprint
//! and 3D model they use (those that are in no bill too: test points, holes, supply symbols) and writes
//! them into `DIR/lib`: `<name>.kicad_sym`, `<name>.pretty`, `<name>.3dshapes`. The schematics, the board
//! and the library tables are then made to use that library and nothing else, every path from
//! `${KIPRJMOD}`. `lib/library.json` says where each piece came from.
//!
//! A symbol is SourceCraft's own drawing where there is one and its pins are where the schematic has them
//! (`symlib::fits`); else it is kept just as the schematic draws it, so no wire is ever moved.

use crate::cadlib::{self, items, quoted_after};
use crate::catalog::{text, Catalog};
use crate::json::Json;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const OWN: &str = "SourceCraft's own drawing";

/// A piece of the library: what it was called, what it is called now, its text and where it is from.
struct Piece {
    was: String,
    name: String,
    body: String,
    source: String,
    model: Option<(String, PathBuf)>,
}

pub(crate) fn sum(b: &[u8]) -> String {
    format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3)))
}

/// The project's schematics: those in its folder and the sheets they name.
fn schematics(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut todo: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "kicad_sch")).collect();
    todo.sort();
    let mut out: Vec<PathBuf> = Vec::new();
    while let Some(f) = todo.pop() {
        if out.contains(&f) {
            continue;
        }
        let t = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        for it in items(&t).into_iter().filter(|i| i.starts_with("(sheet")) {
            if let Some(s) = quoted_after(it, "(property \"Sheetfile\" \"") {
                let sub = f.parent().unwrap_or(dir).join(s);
                if !sub.starts_with(dir) || s.contains("..") {
                    return Err(format!("{}: its sheet {s} is outside the project", f.display()));
                }
                todo.push(sub);
            }
        }
        out.push(f);
    }
    out.sort();
    Ok(out)
}

/// A symbol's text under another name, its units with it.
fn renamed(block: &str, from: &str, to: &str) -> String {
    let old = from.split_once(':').map(|x| x.1).unwrap_or(from);
    let b = block.replacen(&format!("(symbol \"{from}\""), &format!("(symbol \"{to}\""), 1);
    if old == to { b } else { b.replace(&format!("(symbol \"{old}_"), &format!("(symbol \"{to}_")) }
}

/// The value of a symbol's property put in place of the drawing's empty one.
fn with_prop(block: &str, key: &str, value: &str) -> String {
    block.replacen(&format!("(property \"{key}\" \"\""), &format!("(property \"{key}\" \"{value}\""), 1)
}

/// The flags of the symbol as the schematic has it (in the bill, on the board).
fn with_flags(new: &str, old: &str) -> String {
    let mut s = new.to_string();
    for f in ["exclude_from_sim", "in_bom", "on_board"] {
        let (yes, no) = (format!("({f} yes)"), format!("({f} no)"));
        let head = &old[..old.find("(property").unwrap_or(old.len())];
        if head.contains(&yes) {
            s = s.replacen(&no, &yes, 1);
        } else if head.contains(&no) {
            s = s.replacen(&yes, &no, 1);
        }
    }
    s
}

/// A name no other piece has: the item's own, else with its library after it.
fn free_name(done: &[Piece], id: &str, body: &str, like: impl Fn(&Piece) -> bool) -> String {
    let (lib, n) = id.split_once(':').unwrap_or(("", id));
    if done.iter().any(|p| p.name.eq_ignore_ascii_case(n) && !(p.body == body && like(p))) { format!("{n}_{lib}") } else { n.to_string() }
}

/// The model block of a footprint without its file: where the model stands, its turn and size.
fn placing(block: &str) -> String {
    let after = quoted_after(block, "(model \"").map(|p| &block[8 + p.len()..]).unwrap_or(block);
    after.split_whitespace().collect::<Vec<_>>().join(" ").replace("( ", "(").replace(" )", ")")
}

fn models_in(fp: &str) -> Vec<&str> {
    items(fp).into_iter().filter(|i| i.starts_with("(model \"")).collect()
}

/// What the library told of its pieces when it was made: (kind, name) -> (was, source).
fn told_before(lib: &Path) -> BTreeMap<(String, String), (String, String)> {
    let mut m = BTreeMap::new();
    if let Some(j) = std::fs::read_to_string(lib.join("library.json")).ok().and_then(|t| Json::parse(&t).ok()) {
        for kind in ["symbols", "footprints"] {
            for x in j.get(kind).map(|l| l.as_arr().to_vec()).unwrap_or_default() {
                m.insert((kind.to_string(), text(&x, "name")), (text(&x, "was"), text(&x, "source")));
            }
        }
    }
    m
}

/// Gather the project's library; `write` does it, else it is only told. True when nothing is missing.
pub fn gather(cat: Option<&Catalog>, dir: &Path, name: Option<&str>, write: bool, check_models: bool) -> Result<bool, String> {
    let dir = &crate::cadlib::whole_path(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let pro = std::fs::read_dir(dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok().map(|e| e.path())).find(|p| p.extension().is_some_and(|e| e == "kicad_pro")).ok_or_else(|| format!("{}: no KiCad project (*.kicad_pro)", dir.display()))?;
    let stem = pro.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    // A library made before keeps its name.
    let had = std::fs::read_to_string(dir.join("lib/library.json")).ok().and_then(|t| Json::parse(&t).ok()).map(|j| text(&j, "library")).filter(|n| !n.is_empty());
    let nick = name.map(String::from).or_else(|| had.clone()).unwrap_or(stem.clone());
    if nick.is_empty() || nick.contains([':', '/', '"', '\\', '$']) {
        return Err(format!("--name {nick}: a plain name"));
    }
    if write && std::fs::read_dir(dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().ends_with(".lck")) {
        return Err("the project is open in KiCad (a .lck file): close it first".into());
    }
    let lib = dir.join("lib");
    let before = told_before(&lib);
    if let Some(h) = had.filter(|h| *h != nick && before.values().any(|(_, s)| crate::partslib::taken(s).is_some())) {
        return Err(format!("--name {nick}: the project's library is called {h} already, and has parts of the parts library in it"));
    }
    let mut said: Vec<String> = Vec::new();
    let mut missing = 0;

    // The symbols: as the schematics keep them, whole.
    let mut sheets: Vec<(PathBuf, String)> = Vec::new();
    let mut kept: BTreeMap<String, String> = BTreeMap::new();
    for f in schematics(dir)? {
        let t = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        for l in items(&t).into_iter().filter(|i| i.starts_with("(lib_symbols")) {
            for s in items(l).into_iter().filter(|s| s.starts_with("(symbol \"")) {
                let id = quoted_after(s, "(symbol \"").unwrap_or("").to_string();
                if let Some(o) = kept.get(&id) {
                    crate::symlib::fits(o, s).map_err(|e| format!("{id} is drawn in two ways in the schematics ({e}): update the symbols from the library in KiCad first"))?;
                } else {
                    kept.insert(id, s.to_string());
                }
            }
        }
        if t.contains("(lib_name \"") {
            return Err(format!("{}: a symbol there has been changed apart from its library (lib_name): update it from the library in KiCad first", f.display()));
        }
        sheets.push((f, t));
    }
    let origin = |kind: &str, id: &str| id.strip_prefix(&format!("{nick}:")).and_then(|n| before.get(&(kind.to_string(), n.to_string()))).cloned();
    let mut syms: Vec<Piece> = Vec::new();
    for (id, block) in &kept {
        let told = origin("symbols", id);
        let was = told.as_ref().map(|t| t.0.clone()).unwrap_or_else(|| id.clone());
        let item = id.split_once(':').map(|x| x.1).unwrap_or(id);
        let mut body = None;
        // A part taken from the parts library stays that part.
        let library = told.as_ref().is_some_and(|t| crate::partslib::taken(&t.1).is_some());
        if let Some(own) = crate::symlib::symbol(&was, item).filter(|_| !library) {
            match crate::symlib::fits(block, &own) {
                Ok(notes) => {
                    said.extend(notes.iter().map(|w| format!("info: {was}: {w}")));
                    let mut own = with_flags(&own, block);
                    for k in ["Datasheet", "Footprint"] {
                        if let Some(v) = quoted_after(block, &format!("(property \"{k}\" \"")).filter(|v| !v.is_empty()) {
                            own = with_prop(&own, k, v);
                        }
                    }
                    body = Some((own, OWN.to_string()));
                }
                Err(e) => said.push(format!("info: {was}: kept as the schematic draws it ({e})")),
            }
        }
        let (body, source) = body.unwrap_or_else(|| {
            let lib = was.split_once(':').map(|x| x.0).unwrap_or("");
            let kicad = cadlib::kicad_share().is_some_and(|s| s.join("symbols").join(format!("{lib}.kicad_sym")).is_file());
            let source = told.map(|t| t.1).unwrap_or_else(|| if kicad { cadlib::LICENSE.to_string() } else { "the project's own schematic".into() });
            (block.replacen(&format!("(symbol \"{id}\""), &format!("(symbol \"{item}\""), 1), source)
        });
        let name = free_name(&syms, id, &body, |_| false);
        syms.push(Piece { was, body: renamed(&body, item, &name), name, source, model: None });
    }
    // Parts put into the library but not drawn with yet (sourcecraft parts add) stay in it.
    let waiting: Vec<(String, String, String)> = before.iter().filter(|(_, (_, s))| crate::partslib::taken(s).is_some()).map(|((k, n), (_, s))| (k.clone(), n.clone(), s.clone())).filter(|(k, n, _)| k == "footprints" || !kept.contains_key(&format!("{nick}:{n}"))).collect();
    if !waiting.is_empty() {
        let had = std::fs::read_to_string(lib.join(format!("{nick}.kicad_sym"))).unwrap_or_default();
        for b in items(&had).into_iter().filter(|i| i.starts_with("(symbol \"")) {
            let n = quoted_after(b, "(symbol \"").unwrap_or("");
            if let Some((_, _, s)) = waiting.iter().find(|(k, w, _)| k == "symbols" && w == n && !syms.iter().any(|p| p.name.eq_ignore_ascii_case(n))) {
                syms.push(Piece { was: format!("sourcecraft:{n}"), name: n.to_string(), body: b.to_string(), source: s.clone(), model: None });
            }
        }
    }
    // The footprints: those on the board and those the schematics name.
    let pcb_file = dir.join(format!("{stem}.kicad_pcb"));
    let pcb = std::fs::read_to_string(&pcb_file).unwrap_or_default();
    let mut on_board: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in items(&pcb).into_iter().filter(|i| i.starts_with("(footprint \"")) {
        let models: Vec<String> = models_in(f).into_iter().map(String::from).collect();
        let e = on_board.entry(quoted_after(f, "(footprint \"").unwrap_or("").to_string()).or_default();
        for m in models {
            if !e.contains(&m) {
                e.push(m);
            }
        }
    }
    let laid: Vec<String> = on_board.keys().cloned().collect();
    for (_, t) in &sheets {
        for s in items(t).into_iter().filter(|i| i.starts_with("(symbol")) {
            if let Some(f) = quoted_after(s, "(property \"Footprint\" \"").filter(|f| !f.is_empty()) {
                on_board.entry(f.to_string()).or_default();
            }
        }
    }
    for (_, n, _) in waiting.iter().filter(|(k, n, _)| k == "footprints" && lib.join(format!("{nick}.pretty/{n}.kicad_mod")).is_file()) {
        on_board.entry(format!("{nick}:{n}")).or_default();
    }
    let table = std::fs::read_to_string(dir.join("fp-lib-table")).unwrap_or_default();
    let tables: Vec<(String, PathBuf)> = items(&table).into_iter().filter(|i| i.starts_with("(lib ")).filter_map(|i| Some((quoted_after(i, "(name \"")?.to_string(), PathBuf::from(quoted_after(i, "(uri \"")?.replace("${KIPRJMOD}", &dir.display().to_string()))))).collect();
    let share = cadlib::kicad_share();
    let nowhere = PathBuf::from("/nonexistent");
    let model_at = |fp: &str| cadlib::model_of(share.as_deref().unwrap_or(&nowhere), Some(dir), fp);
    let mut fps: Vec<Piece> = Vec::new();
    let mut new_fp: BTreeMap<String, String> = BTreeMap::new();
    let mut said_own: Vec<String> = Vec::new();
    // A 3D model's file as a footprint names it -> its name in the library.
    let mut models: BTreeMap<String, (PathBuf, String)> = BTreeMap::new();
    let mut add_model = |path: &str, f: &Path| -> String {
        if let Some((_, n)) = models.get(path) {
            return n.clone();
        }
        let base = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let clash = models.values().any(|(g, n)| *n == base && std::fs::read(g).ok() != std::fs::read(f).ok());
        let n = if clash { format!("{}-{base}", models.len()) } else { base };
        models.insert(path.to_string(), (f.to_path_buf(), n.clone()));
        n
    };
    for (id, board_models) in &on_board {
        let told = origin("footprints", id);
        let was = told.as_ref().map(|t| t.0.clone()).unwrap_or_else(|| id.clone());
        let own = id.split_once(':').and_then(|(l, n)| tables.iter().find(|(t, _)| t == l).map(|(_, d)| d.join(format!("{n}.kicad_mod")))).filter(|f| f.is_file());
        let kept = || cat.and_then(|c| c.doc(&cadlib::doc_name("fp", id)));
        let kicad = || share.as_ref().filter(|_| id.contains(':')).and_then(|s| cadlib::footprint_file(s, id));
        // Not on the board yet, no copper is made for its pads: SourceCraft's own, when it has one with the same pads.
        let pads = |t: &str| {
            let mut v = cadlib::numbers_after(t, "(pad \"");
            v.sort();
            v
        };
        let ours = || crate::symlib::footprint(id, "${SOURCECRAFT_3DMODEL_DIR}").filter(|t| kicad().and_then(|(_, f)| std::fs::read_to_string(f).ok()).is_none_or(|k| pads(&k) == pads(t)));
        let fresh = if own.is_none() && !laid.contains(id) { ours() } else { None };
        let found = if let Some(t) = fresh {
            Some((t, OWN.to_string()))
        } else if let Some(f) = own {
            std::fs::read_to_string(&f).ok().map(|t| (t, told.map(|t| t.1).unwrap_or_else(|| "the project's own library".into())))
        } else if let Some(d) = kept() {
            Some((text(&d, "kicad_mod"), format!("the catalogue, rev {}: {}", d.get("rev").and_then(|r| r.as_f64()).unwrap_or(1.0), text(&d, "source"))))
        } else {
            kicad().and_then(|(_, f)| std::fs::read_to_string(f).ok()).map(|t| (t, cadlib::LICENSE.to_string()))
        };
        let Some((mut body, source)) = found else {
            missing += 1;
            said.push(format!("bad: footprint {id} is in no library here: it stays as the board has it"));
            continue;
        };
        // The models: the library's, or the board's where the library has none.
        let named = quoted_after(&body, "(model \"").unwrap_or("").to_string();
        let mut model = None;
        if models_in(&body).is_empty() {
            if let (Some(m), Some(e)) = (board_models.first(), body.trim_end().rfind(')')) {
                body = format!("{}\t{m}\n)\n", &body[..e]);
                said.push(format!("info: {id}: the library has no 3D model, the board's is taken"));
            }
        }
        if let Some(path) = quoted_after(&body, "(model \"").map(String::from) {
            for b in board_models.iter().filter(|b| quoted_after(b, "(model \"") == Some(path.as_str())) {
                if models_in(&body).first().is_some_and(|m| placing(m) != placing(b)) {
                    said.push(format!("warn: {id}: the 3D model stands on the board otherwise than in the library; the board's is left as it is"));
                }
            }
            // Where KiCad's libraries have none, SourceCraft's own.
            let own = || {
                let (n, b) = crate::symlib::model(&was)?;
                let d = std::env::temp_dir().join(format!("sourcecraft-models-{}", std::process::id()));
                let f = d.join(&n);
                std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&f, b)).ok()?;
                said_own.push(was.clone());
                Some((n, f))
            };
            match model_at(&body).or_else(own) {
                Some((_, f)) => {
                    let n = add_model(&path, &f);
                    body = cadlib::with_model(&body, &format!("${{KIPRJMOD}}/lib/{nick}.3dshapes/{n}"));
                    model = Some((n, f));
                }
                None => {
                    missing += 1;
                    said.push(format!("bad: {id}: its 3D model {path} is not on this machine"));
                }
            }
        } else if body.contains("(pad \"1\"") && !["TestPoint", "Fiducial", "SolderJumper", "MountingHole"].iter().any(|w| id.contains(w)) {
            said.push(format!("warn: {id}: no 3D model"));
        }
        for b in board_models {
            if let Some(p) = quoted_after(b, "(model \"").filter(|p| *p != named) {
                match model_at(b) {
                    Some((_, f)) => {
                        add_model(p, &f);
                    }
                    None => {
                        missing += 1;
                        said.push(format!("bad: {id}: the board's 3D model {p} is not on this machine"));
                    }
                }
            }
        }
        let name = free_name(&fps, id, &body, |_| false);
        let old = id.split_once(':').map(|x| x.1).unwrap_or(id);
        if old != name {
            body = body.replacen(&format!("(footprint \"{old}\""), &format!("(footprint \"{name}\""), 1);
        }
        new_fp.insert(id.clone(), format!("{nick}:{name}"));
        fps.push(Piece { was, name, body, source, model });
    }

    said.extend(said_own.iter().map(|w| format!("info: {w}: SourceCraft's own 3D model")));

    // The footprint a symbol comes with is one of this library's, or none.
    for p in syms.iter_mut() {
        let key = "(property \"Footprint\" \"";
        if let Some(f) = quoted_after(&p.body, key).filter(|f| !f.is_empty()).map(String::from) {
            let to = new_fp.get(&f).cloned().unwrap_or_default();
            p.body = p.body.replacen(&format!("{key}{f}\""), &format!("{key}{to}\""), 1);
        }
    }

    let ids: Vec<&String> = kept.keys().collect();
    let new_sym: BTreeMap<&str, (String, &Piece)> = ids.iter().zip(&syms).map(|(id, p)| (id.as_str(), (format!("{nick}:{}", p.name), p))).collect();

    if check_models {
        match (cadlib::kicad_cli(), &share) {
            (Some(cli), Some(share)) => {
                for p in &fps {
                    let Some((_, f)) = &p.model else { continue };
                    match cadlib::mesh_of(&cli, share, &p.body, &p.name, f).map(|m| cadlib::reach(&p.body, &m)) {
                        Ok(Some((over, (w, d, h)))) if over > 0.25 => said.push(format!("warn: {}: the 3D model ({w:.1} × {d:.1} × {h:.1} mm) reaches {over:.2} mm out of the courtyard: look at its place", p.was)),
                        Ok(Some(_)) => {}
                        Ok(None) => said.push(format!("info: {}: no courtyard to hold the 3D model against", p.was)),
                        Err(e) => said.push(format!("warn: {}: the 3D model could not be drawn ({e})", p.was)),
                    }
                }
            }
            _ => said.push("warn: the 3D models' places are not checked: KiCad is not on this machine".into()),
        }
    }

    let own = syms.iter().filter(|p| p.source == OWN).count();
    let bytes: u64 = models.values().filter_map(|(f, _)| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
    println!("symbols    {} ({own} in SourceCraft's own drawing)", syms.len());
    for p in syms.iter().filter(|p| p.source != OWN) {
        println!("           {:<44} {}", p.was, p.source);
    }
    println!("footprints {}", fps.len());
    let mut from: BTreeMap<&str, usize> = BTreeMap::new();
    for p in &fps {
        *from.entry(p.source.as_str()).or_default() += 1;
    }
    for (s, k) in &from {
        println!("           {k:>4}  {s}");
    }
    println!("3D models  {} files, {:.1} MB", models.len(), bytes as f64 / 1e6);
    said.sort_by_key(|s| match s.split(':').next() { Some("bad") => 0, Some("warn") => 1, _ => 2 });
    for s in &said {
        println!("{s}");
    }
    let scratch = std::env::temp_dir().join(format!("sourcecraft-models-{}", std::process::id()));
    if !write {
        let _ = std::fs::remove_dir_all(&scratch);
        println!("nothing is written yet: --write makes {}/lib and has the project use it", dir.display());
        return Ok(missing == 0);
    }

    // Read every model before anything is written: a library made again reads its own files.
    let mut files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    for (f, n) in models.values() {
        files.push((lib.join(format!("{nick}.3dshapes")).join(n), std::fs::read(f).map_err(|e| format!("{}: {e}", f.display()))?));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    // KiCad 10's words in a symbol ask for its version of the file.
    let newer = syms.iter().any(|p| p.body.contains("(in_pos_files") || p.body.contains("(show_name") || p.body.contains("(power global)"));
    // By name, so that a library made again is the same file.
    let by_name = |ps: &'_ [Piece]| -> Vec<usize> {
        let mut o: Vec<usize> = (0..ps.len()).collect();
        o.sort_by(|a, b| ps[*a].name.cmp(&ps[*b].name));
        o
    };
    let blocks: Vec<&str> = by_name(&syms).into_iter().map(|i| syms[i].body.as_str()).collect();
    files.push((lib.join(format!("{nick}.kicad_sym")), format!("(kicad_symbol_lib\n\t(version {})\n\t(generator \"sourcecraft\")\n\t{}\n)\n", if newer { "20251024" } else { "20241209" }, blocks.join("\n\t")).into_bytes()));
    for p in &fps {
        files.push((lib.join(format!("{nick}.pretty")).join(format!("{}.kicad_mod", p.name)), p.body.clone().into_bytes()));
    }
    let list = |ps: &[Piece]| {
        Json::Arr(by_name(ps).into_iter().map(|i| &ps[i]).map(|p| {
            let mut j = Json::obj(vec![("name", p.name.as_str().into()), ("was", p.was.as_str().into()), ("source", p.source.as_str().into()), ("sum", sum(p.body.as_bytes()).into())]);
            if let Some((n, _)) = &p.model {
                j.set("model", n.as_str().into());
            }
            j
        }).collect())
    };
    let told = Json::obj(vec![("library", nick.as_str().into()), ("made_by", format!("sourcecraft {}", env!("CARGO_PKG_VERSION")).into()), ("symbols", list(&syms)), ("footprints", list(&fps))]);
    files.push((lib.join("library.json"), told.pretty().into_bytes()));

    for (f, t) in &sheets {
        let mut s = t.clone();
        for (old, id) in &new_fp {
            s = s.replace(&format!("(property \"Footprint\" \"{old}\""), &format!("(property \"Footprint\" \"\u{1}{id}\""));
        }
        let t = &s.clone();
        for l in items(t).into_iter().filter(|i| i.starts_with("(lib_symbols")) {
            let mut n = l.to_string();
            for b in items(l).into_iter().filter(|b| b.starts_with("(symbol \"")) {
                if let Some((id, p)) = new_sym.get(quoted_after(b, "(symbol \"").unwrap_or("")) {
                    n = n.replacen(b, &p.body.replacen(&format!("(symbol \"{}\"", p.name), &format!("(symbol \"{id}\""), 1), 1);
                }
            }
            s = s.replacen(l, &n, 1);
        }
        for (old, (id, _)) in &new_sym {
            s = s.replace(&format!("(lib_id \"{old}\")"), &format!("(lib_id \"\u{1}{id}\")"));
        }
        files.push((f.clone(), s.replace('\u{1}', "").into_bytes()));
    }
    if !pcb.is_empty() {
        let mut s = pcb.clone();
        for (old, id) in &new_fp {
            s = s.replace(&format!("(footprint \"{old}\""), &format!("(footprint \"\u{1}{id}\""));
            s = s.replace(&format!("(property \"Footprint\" \"{old}\""), &format!("(property \"Footprint\" \"\u{1}{id}\""));
        }
        for (path, (_, n)) in &models {
            s = s.replace(&format!("(model \"{path}\""), &format!("(model \"\u{1}${{KIPRJMOD}}/lib/{nick}.3dshapes/{n}\""));
        }
        files.push((pcb_file.clone(), s.replace('\u{1}', "").into_bytes()));
    }
    for (l, _) in tables.iter().filter(|(l, _)| *l != nick) {
        println!("table      {l} is not used any more: taken out of fp-lib-table");
    }
    files.push((dir.join("fp-lib-table"), format!("(fp_lib_table\n  (version 7)\n  (lib (name \"{nick}\")(type \"KiCad\")(uri \"${{KIPRJMOD}}/lib/{nick}.pretty\")(options \"\")(descr \"The project's own library (sourcecraft cad board)\"))\n)\n").into_bytes()));
    files.push((dir.join("sym-lib-table"), format!("(sym_lib_table\n  (version 7)\n  (lib (name \"{nick}\")(type \"KiCad\")(uri \"${{KIPRJMOD}}/lib/{nick}.kicad_sym\")(options \"\")(descr \"The project's own library (sourcecraft cad board)\"))\n)\n").into_bytes()));
    for (f, b) in &files {
        std::fs::create_dir_all(f.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
        std::fs::write(f, b).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    println!("written    {} files; the project uses {}/lib and no other library", files.len(), dir.display());
    println!("check      kicad-cli sch erc and kicad-cli pcb drc --schematic-parity give what they gave before");
    Ok(missing == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_is_gathered_into_its_own_library_and_again_without_change() {
        let d = std::env::temp_dir().join(format!("sc-board-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own.pretty")).unwrap();
        std::fs::create_dir_all(d.join("m")).unwrap();
        std::fs::write(d.join("b.kicad_pro"), "{}").unwrap();
        std::fs::write(d.join("m/x.step"), "ISO").unwrap();
        std::fs::write(d.join("own.pretty/R1.kicad_mod"), "(footprint \"R1\" (pad \"1\" smd rect) (model \"${KIPRJMOD}/m/x.step\" (offset (xyz 0 0 1))))\n").unwrap();
        std::fs::write(d.join("fp-lib-table"), "(fp_lib_table (lib (name \"own\")(type \"KiCad\")(uri \"${KIPRJMOD}/own.pretty\")))").unwrap();
        let r = crate::symlib::symbol("Device:R", "R").unwrap().replacen("(symbol \"R\"", "(symbol \"Device:R\"", 1);
        let odd = "(symbol \"Mine:Odd\" (in_bom yes) (property \"Footprint\" \"own:R1\") (symbol \"Odd_1_1\" (pin input line (at 1 2 0) (length 1) (name \"A\") (number \"1\"))))";
        std::fs::write(d.join("b.kicad_sch"), format!("(kicad_sch (lib_symbols {r} {odd})\n (symbol (lib_id \"Device:R\") (property \"Footprint\" \"own:R1\"))\n (symbol (lib_id \"Mine:Odd\") (property \"Footprint\" \"\")))")).unwrap();
        std::fs::write(d.join("b.kicad_pcb"), "(kicad_pcb (footprint \"own:R1\" (layer \"F.Cu\") (model \"${KIPRJMOD}/m/x.step\" (offset (xyz 0 0 1)))))").unwrap();
        assert!(gather(None, &d, None, true, false).unwrap());
        let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap();
        let (sch, pcb) = (read("b.kicad_sch"), read("b.kicad_pcb"));
        assert!(sch.contains("(lib_id \"b:R\")") && sch.contains("(symbol \"b:R\"") && sch.contains("(symbol \"b:Odd\"") && sch.contains("\"b:R1\"") && !sch.contains("Device:"));
        assert!(!sch.contains("own:R1") && read("lib/b.kicad_sym").contains("(property \"Footprint\" \"b:R1\")"));
        assert!(pcb.contains("(footprint \"b:R1\"") && pcb.contains("${KIPRJMOD}/lib/b.3dshapes/x.step"));
        assert!(read("lib/b.pretty/R1.kicad_mod").contains("${KIPRJMOD}/lib/b.3dshapes/x.step") && read("lib/b.3dshapes/x.step") == "ISO");
        // Again, with nothing but its own library left: the same files, the same origins.
        let (told, syms) = (read("lib/library.json"), read("lib/b.kicad_sym"));
        std::fs::remove_dir_all(d.join("own.pretty")).unwrap();
        std::fs::remove_dir_all(d.join("m")).unwrap();
        assert!(gather(None, &d, None, true, false).unwrap());
        assert_eq!((read("b.kicad_sch"), read("b.kicad_pcb"), read("lib/library.json"), read("lib/b.kicad_sym")), (sch, pcb, told, syms));
        let _ = std::fs::remove_dir_all(&d);
    }
}
