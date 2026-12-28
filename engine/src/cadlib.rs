// SPDX-License-Identifier: Apache-2.0
//! The organisation's own library of footprints, symbols and 3D models, kept in the catalogue and
//! handed out from there.
//!
//! `sourcecraft cad take` copies them out of KiCad's libraries on a machine that has KiCad: the
//! footprint (`.kicad_mod`), the symbol (its block of the `.kicad_sym`, with the symbol it extends)
//! and the 3D model (STEP, a text file). With them it keeps what the pages show: the footprint and the
//! symbol drawn by KiCad (SVG) and the model as a light mesh. Each is a document of the catalogue
//! (`lib-fp-<name>`, `lib-sym-<name>`), and the part names them in `view`.
//! `sourcecraft cad export DIR` writes them out again as a KiCad library, on any machine.
//!
//! KiCad's libraries are CC-BY-SA 4.0 with an exception for designs made with them; the copies say
//! where they came from (`source`).

use crate::catalog::{text, Catalog};
use crate::json::Json;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const LICENSE: &str = "KiCad libraries, CC-BY-SA 4.0 with the KiCad libraries exception";

/// KiCad's command line program, when this machine has KiCad.
pub fn kicad_cli() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("KICAD_CLI") {
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    let mac = PathBuf::from("/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli");
    if mac.is_file() {
        return Some(mac);
    }
    Command::new("kicad-cli").arg("version").output().ok().filter(|o| o.status.success()).map(|_| PathBuf::from("kicad-cli"))
}

/// Where KiCad keeps its libraries: footprints, symbols, 3dmodels.
pub fn kicad_share() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("KICAD_SHARE") {
        c.push(PathBuf::from(p));
    }
    c.push(PathBuf::from("/Applications/KiCad/KiCad.app/Contents/SharedSupport"));
    c.push(PathBuf::from("/usr/share/kicad"));
    c.push(PathBuf::from("/usr/local/share/kicad"));
    for v in ["10.0", "9.0"] {
        c.push(PathBuf::from(format!("C:\\Program Files\\KiCad\\{v}\\share\\kicad")));
    }
    c.into_iter().find(|d| d.join("footprints").is_dir())
}

fn kicad_version(cli: &Path) -> String {
    Command::new(cli).arg("version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn doc_name(kind: &str, lib_name: &str) -> String {
    format!("lib-{kind}-{}", crate::facts::slug(&lib_name.replace(':', "__")))
}

/// A footprint's file: `Lib:Name`, or a bare name looked for in every library.
pub(crate) fn footprint_file(share: &Path, name: &str) -> Option<(String, PathBuf)> {
    let dir = share.join("footprints");
    if let Some((lib, n)) = name.split_once(':') {
        let f = dir.join(format!("{lib}.pretty")).join(format!("{n}.kicad_mod"));
        return f.is_file().then(|| (name.to_string(), f));
    }
    let mut libs: Vec<PathBuf> = std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    libs.sort();
    libs.into_iter().find_map(|l| {
        let f = l.join(format!("{name}.kicad_mod"));
        let lib = l.file_stem()?.to_string_lossy().to_string();
        f.is_file().then(|| (format!("{lib}:{name}"), f))
    })
}

/// The top-level `(symbol "NAME" ...)` block of a symbol library, by its name.
pub fn symbol_block(lib: &str, name: &str) -> Option<String> {
    let b = lib.as_bytes();
    let (mut depth, mut i, mut in_str) = (0i32, 0usize, false);
    let mut start: Option<usize> = None;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' {
            depth += 1;
            if depth == 2 && start.is_none() && lib[i..].starts_with(&format!("(symbol \"{name}\"")) {
                start = Some(i);
            }
        } else if c == b')' {
            if depth == 2 {
                if let Some(s) = start {
                    return Some(lib[s..=i].to_string());
                }
            }
            depth -= 1;
        }
        i += 1;
    }
    None
}

/// The symbol's blocks: the one it extends first, then its own.
fn symbol_blocks(share: &Path, lib_name: &str) -> Option<Vec<String>> {
    let (lib, name) = lib_name.split_once(':')?;
    let text = std::fs::read_to_string(share.join("symbols").join(format!("{lib}.kicad_sym"))).ok()?;
    let own = symbol_block(&text, name)?;
    let mut out = Vec::new();
    if let Some(i) = own.find("(extends \"") {
        let rest = &own[i + 10..];
        let parent = &rest[..rest.find('"')?];
        out.push(symbol_block(&text, parent)?);
    }
    out.push(own);
    Some(out)
}

/// What a KiCad project draws a board with: each reference's symbol, footprint, value and part
/// number, the symbols as its schematics keep them, and the project's own footprint libraries.
pub struct Project {
    pub dir: PathBuf,
    fp_libs: Vec<(String, PathBuf)>,
    pub refs: Vec<BoardRef>,
    lib_symbols: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoardRef {
    pub reference: String,
    pub symbol: String,
    pub footprint: String,
    pub value: String,
    pub mpn: String,
}

/// The value of `(KEY "…")` or `(property "KEY" "…")` in a piece of KiCad text.
pub(crate) fn quoted_after<'a>(t: &'a str, key: &str) -> Option<&'a str> {
    let i = t.find(key)? + key.len();
    let rest = &t[i..];
    Some(&rest[..rest.find('"')?])
}

fn prop<'a>(t: &'a str, name: &str) -> Option<&'a str> {
    quoted_after(t, &format!("(property \"{name}\" \"")).filter(|s| !s.is_empty())
}

impl Project {
    /// Read a project's schematics and footprint library table.
    pub fn read(dir: &Path) -> Result<Project, String> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "kicad_sch")).collect();
        files.sort();
        if files.is_empty() {
            return Err(format!("{}: no KiCad schematics (*.kicad_sch)", dir.display()));
        }
        let mut p = Project { dir: dir.to_path_buf(), fp_libs: Vec::new(), refs: Vec::new(), lib_symbols: Vec::new() };
        for f in &files {
            let t = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
            p.add_schematic(&t);
        }
        if let Ok(t) = std::fs::read_to_string(dir.join("fp-lib-table")) {
            for it in items(&t).into_iter().filter(|it| it.starts_with("(lib ")) {
                if let (Some(name), Some(uri)) = (quoted_after(it, "(name \""), quoted_after(it, "(uri \"")) {
                    let uri = uri.replace("${KIPRJMOD}", &dir.display().to_string());
                    p.fp_libs.push((name.to_string(), PathBuf::from(uri)));
                }
            }
        }
        Ok(p)
    }

    fn add_schematic(&mut self, t: &str) {
        for it in items(t) {
            if it.starts_with("(lib_symbols") {
                self.lib_symbols.push(it.to_string());
            } else if it.starts_with("(symbol") {
                let Some(symbol) = quoted_after(it, "(lib_id \"") else { continue };
                // A sheet used more than once names each of its references under its instances.
                let mut names: Vec<String> = Vec::new();
                let mut rest = it.find("(instances").map(|i| &it[i..]).unwrap_or("");
                while let Some(i) = rest.find("(reference \"") {
                    rest = &rest[i + 12..];
                    if let Some(e) = rest.find('"') {
                        names.push(rest[..e].to_string());
                    }
                }
                if names.is_empty() {
                    names.extend(prop(it, "Reference").map(String::from));
                }
                for r in names.into_iter().filter(|r| !r.starts_with('#') && !r.ends_with('?')) {
                    if self.refs.iter().any(|x| x.reference == r) {
                        continue;
                    }
                    let mpn = ["MPN", "Manufacturer Part Number", "MFR Part", "Part Number"].iter().find_map(|k| prop(it, k)).unwrap_or("");
                    self.refs.push(BoardRef { reference: r, symbol: symbol.to_string(), footprint: prop(it, "Footprint").unwrap_or("").to_string(), value: prop(it, "Value").unwrap_or("").to_string(), mpn: mpn.to_string() });
                }
            }
        }
    }

    pub fn by_ref(&self, r: &str) -> Option<&BoardRef> {
        self.refs.iter().find(|x| x.reference == r)
    }

    /// A footprint from the project's own libraries.
    fn footprint_file(&self, name: &str) -> Option<(String, PathBuf)> {
        let (lib, n) = name.split_once(':')?;
        let (_, dir) = self.fp_libs.iter().find(|(l, _)| l == lib)?;
        let f = dir.join(format!("{n}.kicad_mod"));
        f.is_file().then(|| (name.to_string(), f))
    }

    /// A symbol as the schematics keep it, flattened, under its own name as a library has it.
    fn symbol(&self, lib_id: &str) -> Option<String> {
        let n = lib_id.split_once(':').map(|x| x.1).unwrap_or(lib_id);
        self.lib_symbols.iter().find_map(|l| symbol_block(l, lib_id)).map(|b| b.replacen(&format!("(symbol \"{lib_id}\""), &format!("(symbol \"{n}\""), 1))
    }
}

/// Whether a symbol or a value names the part: the same letters, an `x` standing for any.
pub fn names_part(name: &str, mpn: &str) -> bool {
    let (a, b) = (name.to_uppercase(), mpn.to_uppercase());
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    !a.is_empty() && a.len() <= b.len() && a.iter().zip(b.iter()).all(|(x, y)| x == y || *x == 'X')
}

/// Whether a name is of the part's family but not of the part: its first four letters the same.
pub fn other_of_family(name: &str, mpn: &str) -> bool {
    let n = name.split_once(':').map(|x| x.1).unwrap_or(name);
    n.len() >= 6 && mpn.len() >= 4 && n.to_uppercase().get(..4) == mpn.to_uppercase().get(..4) && !names_part(n, mpn)
}

/// The SVG as KiCad draws it, without its dated title.
fn clean_svg(s: &str) -> String {
    let mut s = s.to_string();
    for (a, b) in [("<title>", "</title>"), ("<desc>", "</desc>")] {
        if let (Some(i), Some(j)) = (s.find(a), s.find(b)) {
            if j > i {
                s.replace_range(i..j + b.len(), "");
            }
        }
    }
    s
}

fn first_svg(dir: &Path) -> Option<String> {
    let mut f: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "svg")).collect();
    f.sort();
    f.first().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| clean_svg(&s))
}

fn scratch(what: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sourcecraft-cad-{}-{what}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::create_dir_all(&d);
    d
}

/// The 3D model a footprint names: its file name and the STEP found in KiCad's models.
pub(crate) fn model_of(share: &Path, project: Option<&Path>, kicad_mod: &str) -> Option<(String, PathBuf)> {
    let i = kicad_mod.find("(model \"")? + 8;
    let path = &kicad_mod[i..i + kicad_mod[i..].find('"')?];
    // ${KICAD10_3DMODEL_DIR}/Lib.3dshapes/Name.step (or .wrl, whose STEP twin is what KiCad 10 has);
    // ${KIPRJMOD}/… in the board's own project; or a path of its own.
    let rel = path.split_once('}').map(|(_, r)| r.trim_start_matches('/')).unwrap_or(path);
    let mut f = match project {
        Some(d) if path.starts_with("${KIPRJMOD}") => d.join(rel),
        _ if Path::new(path).is_absolute() => PathBuf::from(path),
        _ => share.join("3dmodels").join(rel),
    };
    if !f.is_file() {
        f.set_extension("step");
    }
    f.is_file().then(|| (f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), f))
}

/// The footprint's 3D model as KiCad places it on a board, as a light mesh.
pub(crate) fn mesh_of(cli: &Path, share: &Path, kicad_mod: &str, lib_name: &str, model: &Path) -> Result<String, String> {
    let b = scratch("3d");
    let board = b.join("one.kicad_pcb");
    // The model where it was found, for KiCad to draw it whatever path the footprint gives.
    let placed = with_model(kicad_mod, &model.display().to_string());
    let t = one_board(&placed, lib_name).ok_or("not a footprint")?;
    std::fs::write(&board, t).map_err(|e| e.to_string())?;
    let mut c = Command::new(cli);
    c.args(["pcb", "export", "glb", "--no-board-body", "--include-pads", "-f", "-o"]).arg(b.join("one.glb"));
    for v in ["KICAD6_3DMODEL_DIR", "KICAD7_3DMODEL_DIR", "KICAD8_3DMODEL_DIR", "KICAD9_3DMODEL_DIR", "KICAD10_3DMODEL_DIR"] {
        c.arg("-D").arg(format!("{v}={}", share.join("3dmodels").display()));
    }
    let _ = c.arg(&board).output();
    let m = std::fs::read(b.join("one.glb")).map_err(|e| e.to_string()).and_then(|g| mesh_of_glb(&g));
    let _ = std::fs::remove_dir_all(&b);
    m
}

/// The footprint with its (first) 3D model's file named anew; its place and turn stay.
pub(crate) fn with_model(kicad_mod: &str, path: &str) -> String {
    let mut m = kicad_mod.to_string();
    if let Some(s) = m.find("(model \"").map(|i| i + 8) {
        if let Some(e) = m[s..].find('"') {
            m.replace_range(s..s + e, path);
        }
    }
    m
}

/// A folder's whole path. Windows gives it as `\\?\C:\…`, in which a `/` does not part folders and which KiCad does not
/// know: the plain form is given instead.
pub fn whole_path(p: &Path) -> std::io::Result<PathBuf> {
    let w = std::fs::canonicalize(p)?;
    Ok(w.to_str().and_then(plain_path).map(PathBuf::from).unwrap_or(w))
}

fn plain_path(p: &str) -> Option<String> {
    let rest = p.strip_prefix(r"\\?\")?;
    Some(rest.strip_prefix(r"UNC\").map(|r| format!(r"\\{r}")).unwrap_or_else(|| rest.to_string()))
}

/// How a file is named in KiCad: from the project's folder (`${KIPRJMOD}`) when it lies inside one, so
/// that the project can be moved to another machine; else by its whole path.
pub(crate) fn named_from_project(file: &Path) -> String {
    let whole = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
    let is_project = |d: &Path| std::fs::read_dir(d).is_ok_and(|r| r.filter_map(|e| e.ok()).any(|e| e.path().extension().is_some_and(|x| x == "kicad_pro")));
    match whole.ancestors().skip(1).find(|d| is_project(d)).and_then(|d| whole.strip_prefix(d).ok()) {
        Some(rel) => format!("${{KIPRJMOD}}/{}", rel.to_string_lossy().replace('\\', "/")),
        None => whole.display().to_string(),
    }
}

/// How far (mm) a 3D model reaches out of the footprint's courtyard, and its size.
pub(crate) fn reach(kicad_mod: &str, mesh: &str) -> Option<(f64, (f64, f64, f64))> {
    let (c, m) = (courtyard(kicad_mod)?, mesh_extent(mesh)?);
    // The model is drawn with the board's y one way or the other: the nearer reading counts.
    let over = |cy0: f64, cy1: f64| (c.0 - m.0).max(m.2 - c.2).max(cy0 - m.1).max(m.3 - cy1);
    Some((over(c.1, c.3).min(over(-c.3, -c.1)), (m.2 - m.0, m.3 - m.1, m.4)))
}

/// The footprint on a board of its own, for KiCad to make the 3D view of.
fn one_board(kicad_mod: &str, lib_name: &str) -> Option<String> {
    let i = kicad_mod.find("(footprint \"").or_else(|| kicad_mod.find("(module \""))?;
    let q = i + kicad_mod[i..].find('"')? + 1;
    let end = q + kicad_mod[q..].find('"')?;
    let inner = kicad_mod[end + 1..].trim_end().strip_suffix(')')?.replacen("(layer \"F.Cu\")", "", 1);
    Some(format!(
        "(kicad_pcb (version 20241229) (generator \"sourcecraft\") (general (thickness 1.6)) (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal) (37 \"F.SilkS\" user) (39 \"F.Mask\" user) (49 \"F.Fab\" user)) (setup) (net 0 \"\") (footprint \"{lib_name}\" (layer \"F.Cu\") (at 0 0) {inner}))"
    ))
}

fn mat_mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            m[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    m
}

fn node_matrix(n: &Json) -> [f64; 16] {
    let nums = |k: &str| n.get(k).map(|v| v.as_arr().iter().filter_map(|x| x.as_f64()).collect::<Vec<f64>>());
    if let Some(m) = nums("matrix").filter(|m| m.len() == 16) {
        let mut out = [0.0; 16];
        out.copy_from_slice(&m);
        return out;
    }
    let t = nums("translation").unwrap_or(vec![0.0; 3]);
    let r = nums("rotation").unwrap_or(vec![0.0, 0.0, 0.0, 1.0]);
    let s = nums("scale").unwrap_or(vec![1.0; 3]);
    let (x, y, z, w) = (r[0], r[1], r[2], r[3]);
    [
        (1.0 - 2.0 * (y * y + z * z)) * s[0], (2.0 * (x * y + z * w)) * s[0], (2.0 * (x * z - y * w)) * s[0], 0.0,
        (2.0 * (x * y - z * w)) * s[1], (1.0 - 2.0 * (x * x + z * z)) * s[1], (2.0 * (y * z + x * w)) * s[1], 0.0,
        (2.0 * (x * z + y * w)) * s[2], (2.0 * (y * z - x * w)) * s[2], (1.0 - 2.0 * (x * x + y * y)) * s[2], 0.0,
        t[0], t[1], t[2], 1.0,
    ]
}

/// A binary glTF made light for the pages: the triangles of each colour, the corners in µm
/// (x across, y up, z towards the viewer), as JSON text: {"parts":[{"c":"#rrggbb","p":[..],"i":[..]}]}.
pub fn mesh_of_glb(b: &[u8]) -> Result<String, String> {
    let u32at = |i: usize| -> Result<u32, String> { b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).ok_or_else(|| "a short glTF".to_string()) };
    if b.get(..4) != Some(b"glTF") {
        return Err("not a binary glTF".into());
    }
    let jl = u32at(12)? as usize;
    let j = Json::parse(&String::from_utf8_lossy(b.get(20..20 + jl).ok_or("a short glTF")?))?;
    let bin_at = 20 + jl + 8;
    let bin = b.get(bin_at..).ok_or("no binary part")?;
    let arr = |k: &str| j.get(k).map(|v| v.as_arr().to_vec()).unwrap_or_default();
    let (accessors, views, meshes, nodes, materials) = (arr("accessors"), arr("bufferViews"), arr("meshes"), arr("nodes"), arr("materials"));
    let num = |v: &Json, k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    // What an accessor holds, as numbers.
    let read = |ai: usize| -> Vec<f64> {
        let Some(a) = accessors.get(ai) else { return vec![] };
        let Some(v) = views.get(num(a, "bufferView") as usize) else { return vec![] };
        let comps = match text(a, "type").as_str() {
            "VEC3" => 3,
            "VEC2" => 2,
            "VEC4" => 4,
            _ => 1,
        };
        let ct = num(a, "componentType") as u32;
        let size = match ct {
            5126 | 5125 => 4,
            5123 => 2,
            _ => 1,
        };
        let stride = if num(v, "byteStride") > 0.0 { num(v, "byteStride") as usize } else { comps * size };
        let base = num(v, "byteOffset") as usize + num(a, "byteOffset") as usize;
        let mut out = Vec::with_capacity(num(a, "count") as usize * comps);
        for e in 0..num(a, "count") as usize {
            for c in 0..comps {
                let at = base + e * stride + c * size;
                let Some(x) = bin.get(at..at + size) else { return out };
                out.push(match ct {
                    5126 => f32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f64,
                    5125 => u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as f64,
                    5123 => u16::from_le_bytes([x[0], x[1]]) as f64,
                    _ => x[0] as f64,
                });
            }
        }
        out
    };
    let mut groups: Vec<(String, Vec<i64>, Vec<u32>)> = Vec::new();
    let roots: Vec<usize> = j.get("scenes").and_then(|s| s.as_arr().first()).map(|s| s.get("nodes").map(|n| n.as_arr().iter().filter_map(|x| x.as_f64()).map(|x| x as usize).collect()).unwrap_or_default()).unwrap_or_default();
    let ident = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let mut stack: Vec<(usize, [f64; 16])> = roots.into_iter().map(|n| (n, ident)).collect();
    let mut seen = 0;
    while let Some((ni, parent)) = stack.pop() {
        seen += 1;
        if seen > 100_000 {
            break;
        }
        let Some(n) = nodes.get(ni) else { continue };
        let m = mat_mul(&parent, &node_matrix(n));
        for c in n.get("children").map(|c| c.as_arr()).unwrap_or(&[]) {
            if let Some(c) = c.as_f64() {
                stack.push((c as usize, m));
            }
        }
        let Some(mesh) = n.get("mesh").and_then(|x| x.as_f64()).and_then(|x| meshes.get(x as usize)) else { continue };
        for p in mesh.get("primitives").map(|p| p.as_arr()).unwrap_or(&[]) {
            if p.get("mode").and_then(|x| x.as_f64()).is_some_and(|x| x != 4.0) {
                continue;
            }
            let Some(pa) = p.get("attributes").and_then(|a| a.get("POSITION")).and_then(|x| x.as_f64()) else { continue };
            let pos = read(pa as usize);
            let idx: Vec<u32> = match p.get("indices").and_then(|x| x.as_f64()) {
                Some(ia) => read(ia as usize).into_iter().map(|x| x as u32).collect(),
                None => (0..(pos.len() / 3) as u32).collect(),
            };
            let colour = p
                .get("material")
                .and_then(|x| x.as_f64())
                .and_then(|x| materials.get(x as usize))
                .and_then(|m| m.path(&["pbrMetallicRoughness", "baseColorFactor"]))
                .map(|c| c.as_arr().iter().filter_map(|x| x.as_f64()).collect::<Vec<f64>>())
                .filter(|c| c.len() >= 3)
                .unwrap_or(vec![0.6, 0.6, 0.6]);
            // Linear colours to the screen's.
            let srgb = |v: f64| (if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0);
            let hex = format!("#{:02x}{:02x}{:02x}", (srgb(colour[0]) * 255.0).round() as u8, (srgb(colour[1]) * 255.0).round() as u8, (srgb(colour[2]) * 255.0).round() as u8);
            let g = match groups.iter().position(|g| g.0 == hex) {
                Some(i) => i,
                None => {
                    groups.push((hex, Vec::new(), Vec::new()));
                    groups.len() - 1
                }
            };
            let off = (groups[g].1.len() / 3) as u32;
            for v in pos.chunks(3).filter(|v| v.len() == 3) {
                for r in 0..3 {
                    let w = m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r];
                    groups[g].1.push((w * 1e6).round() as i64);
                }
            }
            groups[g].2.extend(idx.into_iter().map(|i| i + off));
        }
    }
    if groups.is_empty() {
        return Err("no triangles in the model".into());
    }
    let parts: Vec<String> = groups
        .iter()
        .map(|(c, p, i)| format!("{{\"c\":\"{c}\",\"p\":[{}],\"i\":[{}]}}", p.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","), i.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")))
        .collect();
    Ok(format!("{{\"unit\":\"um\",\"parts\":[{}]}}", parts.join(",")))
}

/// The text that makes a library document what it is: a change in it is a new revision.
fn substance(d: &Json) -> String {
    format!("{}{}{}", text(d, "kicad_mod"), text(d, "step"), text(d, "kicad_sym"))
}

/// The name an older revision of a library document is kept under.
pub fn archived(name: &str, rev: u32) -> String {
    format!("{name}--r{rev}")
}

/// Keep a library document. When it is there already and has changed, the old one is kept in the
/// archive (`<name>--r<N>`, for the boards made with it) and the new one is the next revision.
fn keep_doc(cat: &Catalog, name: &str, mut doc: Json) -> Result<u32, String> {
    let rev = match cat.doc(name) {
        // The same footprint, model or symbol: its drawings are made anew, its revision stays.
        Some(old) if substance(&old) == substance(&doc) => old.get("rev").and_then(|r| r.as_f64()).unwrap_or(1.0) as u32,
        Some(old) => {
            let r = old.get("rev").and_then(|r| r.as_f64()).unwrap_or(1.0) as u32;
            cat.put_doc(&archived(name, r), &old)?;
            r + 1
        }
        None => 1,
    };
    doc.set("rev", (rev as f64).into());
    cat.put_doc(name, &doc)?;
    Ok(rev)
}

/// The revision a library document is at now.
fn doc_rev(cat: &Catalog, name: &str) -> u32 {
    cat.doc(name).and_then(|d| d.get("rev").and_then(|r| r.as_f64())).unwrap_or(1.0) as u32
}

/// What a part is drawn with: the organisation's choice, the bill of a product, the facts.
pub fn names_of(cat: &Catalog, p: &Json, facts_dir: &Path) -> (Option<String>, Option<String>) {
    let cad = |k: &str| p.get("cad").map(|c| text(c, k)).filter(|s| !s.is_empty());
    let fact = crate::facts::find(facts_dir, &text(p, "mpn"), Some(&text(p, "maker")));
    let first = |k: &str| fact.as_ref().and_then(|f| f.get(k)).and_then(|l| l.as_arr().first()).and_then(|x| x.as_str()).map(String::from);
    let id = text(p, "id");
    let from_bill = || {
        crate::products::load(cat).iter().flat_map(|x| x.get("bom").map(|b| b.as_arr().to_vec()).unwrap_or_default()).find(|l| text(l, "part") == id && !text(l, "footprint").is_empty()).map(|l| text(&l, "footprint"))
    };
    (cad("footprint").or_else(|| first("footprints")).or_else(from_bill), cad("symbol").or_else(|| first("symbols")))
}

pub struct Taken {
    pub id: String,
    pub said: Vec<String>,
}

/// Copy a part's footprint, symbol and model out of KiCad's libraries into the catalogue, unless
/// they are there already (`again` takes them anew).
pub fn take(cat: &Catalog, p: &Json, facts_dir: &Path, again: bool, board: Option<(&Project, &[String])>) -> Result<Taken, String> {
    let cli = kicad_cli().ok_or("KiCad is not on this machine (KICAD_CLI): the library is taken where it is")?;
    let share = kicad_share().ok_or("KiCad's libraries are not found (KICAD_SHARE)")?;
    let version = kicad_version(&cli);
    let id = text(p, "id");
    let (mut fp, mut sym) = names_of(cat, p, facts_dir);
    let mut said = Vec::new();
    // What the board draws the part with fills in what the catalogue does not know; where the two
    // differ, it is told.
    if let Some((prj, refs)) = board {
        let mpn = text(p, "mpn");
        let on: Vec<&BoardRef> = refs.iter().filter_map(|r| prj.by_ref(r)).collect();
        if let Some(b) = on.first() {
            if fp.is_none() && !b.footprint.is_empty() {
                fp = Some(b.footprint.clone());
            }
            if sym.is_none() {
                sym = Some(b.symbol.clone());
            }
        }
        for b in &on {
            if !b.mpn.is_empty() && !b.mpn.eq_ignore_ascii_case(&mpn) {
                said.push(format!("warn: {} on the board is {}, the part is {mpn}: the product's bill is not the board's", b.reference, b.mpn));
            } else if b.mpn.is_empty() && (other_of_family(&b.symbol, &mpn) || other_of_family(&b.value, &mpn)) {
                said.push(format!("warn: {} on the board is drawn as {} ({}), the part is {mpn}", b.reference, b.symbol, b.value));
            }
            if let Some(f) = fp.as_ref().filter(|f| !b.footprint.is_empty() && **f != b.footprint && f.split(':').next_back() != b.footprint.split(':').next_back()) {
                said.push(format!("info: {} on the board has footprint {}, the catalogue {f}", b.reference, b.footprint));
            }
        }
    }
    let prj = board.map(|b| b.0);
    let mut view = p.get("view").cloned().unwrap_or_else(|| Json::obj(vec![]));
    let kicad_source = format!("{LICENSE}; KiCad {version}");
    let own_source = format!("the board's own project {}; KiCad {version}", prj.and_then(|x| x.dir.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    if let Some(fp) = fp {
        let found = prj.and_then(|x| x.footprint_file(&fp)).map(|f| (f, true)).or_else(|| footprint_file(&share, &fp).map(|f| (f, false)));
        match found {
            None => said.push(format!("footprint {fp} is not in KiCad's libraries{}", if prj.is_some() { " nor the project's" } else { "" })),
            Some(((lib_name, file), own)) => {
                let source = if own { &own_source } else { &kicad_source };
                let name = doc_name("fp", &lib_name);
                if again || cat.doc(&name).is_none() {
                    let kicad_mod = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
                    let n = lib_name.split_once(':').map(|x| x.1).unwrap_or(&lib_name);
                    let d = scratch("fp");
                    let _ = Command::new(&cli).args(["fp", "export", "svg", "--layers", "F.Cu,B.Cu,F.Mask,F.SilkS,F.CrtYd", "--fp", n, "-o"]).arg(&d).arg(file.parent().unwrap_or(Path::new("."))).output();
                    let svg = first_svg(&d).unwrap_or_default();
                    let mut doc = Json::obj(vec![("footprint", lib_name.as_str().into()), ("kicad_mod", kicad_mod.as_str().into()), ("svg", svg.into()), ("source", source.as_str().into()), ("taken", crate::time::now_iso().into())]);
                    match model_of(&share, prj.map(|x| x.dir.as_path()), &kicad_mod) {
                        Some((mname, mfile)) => {
                            doc.set("model_name", mname.as_str().into());
                            doc.set("step", std::fs::read_to_string(&mfile).unwrap_or_default().into());
                            match mesh_of(&cli, &share, &kicad_mod, &lib_name, &mfile) {
                                Ok(m) => doc.set("mesh", m.into()),
                                Err(e) => said.push(format!("{lib_name}: no 3D view ({e})")),
                            }
                        }
                        None => said.push(format!("{lib_name}: no 3D model found")),
                    }
                    let _ = std::fs::remove_dir_all(&d);
                    keep_doc(cat, &name, doc.clone())?;
                    said.push(format!("footprint {lib_name}{}", if doc.get("step").is_some() { " with its 3D model" } else { "" }));
                }
                view.set("footprint", lib_name.as_str().into());
            }
        }
    }
    if let Some(sym) = sym {
        let found = symbol_blocks(&share, &sym).map(|b| (b, false)).or_else(|| prj.and_then(|x| x.symbol(&sym)).map(|b| (vec![b], true)));
        match found {
            None => said.push(format!("symbol {sym} is not in KiCad's libraries{}", if prj.is_some() { " nor the project's schematics" } else { "" })),
            Some((blocks, own)) => {
                let name = doc_name("sym", &sym);
                if again || cat.doc(&name).is_none() {
                    let n = sym.split_once(':').map(|x| x.1).unwrap_or(&sym);
                    let d = scratch("sym");
                    let lib = d.join("one.kicad_sym");
                    let _ = std::fs::write(&lib, format!("(kicad_symbol_lib (version 20241209) (generator \"sourcecraft\")\n{}\n)\n", blocks.join("\n")));
                    let out = d.join("svg");
                    let _ = std::fs::create_dir_all(&out);
                    let _ = Command::new(&cli).args(["sym", "export", "svg", "-s", n, "-o"]).arg(&out).arg(&lib).output();
                    let svg = first_svg(&out).unwrap_or_default();
                    let _ = std::fs::remove_dir_all(&d);
                    let source = if own { &own_source } else { &kicad_source };
                    keep_doc(cat, &name, Json::obj(vec![("symbol", sym.as_str().into()), ("kicad_sym", blocks.join("\n").into()), ("svg", svg.into()), ("source", source.as_str().into()), ("taken", crate::time::now_iso().into())]))?;
                    said.push(format!("symbol {sym}"));
                }
                view.set("symbol", sym.as_str().into());
            }
        }
    }
    // Named and checked, the part is written once: what a part is drawn with is kept only together
    // with the day it was checked and its fingerprint (a database refuses the names alone).
    let mut named = p.clone();
    if p.get("view") != Some(&view) {
        named.set("view", view);
    }
    let (found, q) = checked(cat, &named, facts_dir);
    if q != *p {
        cat.save(&q)?;
    }
    for (level, what) in found {
        if level != "ok" {
            said.push(format!("{level}: {what}"));
        }
    }
    Ok(Taken { id, said })
}

/// Write the catalogue's library out as KiCad's: `<org>.pretty/`, `<org>.kicad_sym` and
/// `<org>.3dshapes/`, each footprint naming its model where it was written.
/// The library documents a part used on a day: the revision of the part then, and the revisions of
/// its footprint and symbol it names (from the archive when they have changed since). Without a day,
/// those of now.
/// A library item a part uses: its name and the document it is kept in.
type Used = Option<(String, String)>;

fn used_on(cat: &Catalog, p: &Json, as_of: Option<&str>) -> (Used, Used) {
    let pick = |kind: &str, name: &str, rev: Option<u32>| -> Used {
        if name.is_empty() {
            return None;
        }
        let base = doc_name(kind, name);
        let doc = match rev {
            Some(r) if r < doc_rev(cat, &base) => archived(&base, r),
            _ => base,
        };
        Some((name.to_string(), doc))
    };
    match as_of {
        None => {
            let v = p.get("view").cloned().unwrap_or_else(|| Json::obj(vec![]));
            (pick("fp", &text(&v, "footprint"), None), pick("sym", &text(&v, "symbol"), None))
        }
        Some(day) => {
            let then = p.get("revs").map(|r| r.as_arr().to_vec()).unwrap_or_default().into_iter().rfind(|r| text(r, "at").get(..10).is_some_and(|d| d <= day));
            match then {
                None => (None, None),
                Some(r) => {
                    let n = |k: &str| r.get(k).and_then(|x| x.as_f64()).map(|x| x as u32);
                    (pick("fp", &text(&r, "footprint"), n("footprint_rev")), pick("sym", &text(&r, "symbol"), n("symbol_rev")))
                }
            }
        }
    }
}

pub fn export(cat: &Catalog, dir: &Path, parts: &[Json], as_of: Option<&str>) -> Result<(usize, usize, usize), String> {
    let pretty = dir.join(format!("{}.pretty", cat.org));
    let shapes = dir.join(format!("{}.3dshapes", cat.org));
    std::fs::create_dir_all(&pretty).map_err(|e| format!("{}: {e}", pretty.display()))?;
    let (mut fps, mut syms, mut models) = (0, 0, 0);
    let mut sym_blocks: Vec<String> = Vec::new();
    let mut done: Vec<String> = Vec::new();
    for p in parts {
        let (fpd, symd) = used_on(cat, p, as_of);
        if let Some((fp, docname)) = fpd.filter(|(n, _)| !done.contains(n)) {
            done.push(fp.clone());
            if let Some(d) = cat.doc(&docname) {
                let name = fp.split_once(':').map(|x| x.1).unwrap_or(&fp);
                let mut m = text(&d, "kicad_mod");
                let step = text(&d, "step");
                if !step.is_empty() {
                    std::fs::create_dir_all(&shapes).map_err(|e| e.to_string())?;
                    let mname = text(&d, "model_name");
                    std::fs::write(shapes.join(&mname), step).map_err(|e| e.to_string())?;
                    models += 1;
                    m = with_model(&m, &named_from_project(&shapes.join(&mname)));
                }
                std::fs::write(pretty.join(format!("{name}.kicad_mod")), m).map_err(|e| e.to_string())?;
                fps += 1;
            }
        }
        if let Some((sym, docname)) = symd.filter(|(n, _)| !done.contains(n)) {
            done.push(sym.clone());
            if let Some(d) = cat.doc(&docname) {
                for b in text(&d, "kicad_sym").split("\n(symbol ").enumerate().map(|(i, b)| if i == 0 { b.to_string() } else { format!("(symbol {b}") }) {
                    let head = b.split('"').nth(1).unwrap_or("").to_string();
                    if !sym_blocks.iter().any(|x| x.split('"').nth(1) == Some(head.as_str())) {
                        sym_blocks.push(b);
                    }
                }
                syms += 1;
            }
        }
    }
    if !sym_blocks.is_empty() {
        let lib = format!("(kicad_symbol_lib\n\t(version 20241209)\n\t(generator \"sourcecraft\")\n\t{}\n)\n", sym_blocks.join("\n\t"));
        std::fs::write(dir.join(format!("{}.kicad_sym", cat.org)), lib).map_err(|e| e.to_string())?;
    }
    Ok((fps, syms, models))
}

/// The numbers a text gives after each `key` ("(pad \"" or "(number \""), up to the next quote.
pub(crate) fn numbers_after(t: &str, key: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = t;
    while let Some(i) = rest.find(key) {
        rest = &rest[i + key.len()..];
        if let Some(e) = rest.find('"') {
            let n = rest[..e].to_string();
            if !n.is_empty() && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// The top-level items of a footprint (its pads, lines, texts), each as its text.
pub(crate) fn items(kicad_mod: &str) -> Vec<&str> {
    let b = kicad_mod.as_bytes();
    let (mut depth, mut in_str, mut start, mut out) = (0i32, false, 0usize, Vec::new());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if in_str {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if c == b'(' {
            depth += 1;
            if depth == 2 {
                start = i;
            }
        } else if c == b')' {
            if depth == 2 {
                out.push(&kicad_mod[start..=i]);
            }
            depth -= 1;
        }
        i += 1;
    }
    out
}

/// The courtyard's extent in mm: (min x, min y, max x, max y).
pub(crate) fn courtyard(kicad_mod: &str) -> Option<(f64, f64, f64, f64)> {
    let mut pts: Vec<(f64, f64)> = Vec::new();
    for it in items(kicad_mod).into_iter().filter(|it| it.starts_with("(fp_") && it.contains("\"F.CrtYd\"")) {
        for key in ["(start ", "(end ", "(xy ", "(center ", "(mid "] {
            let mut rest = it;
            while let Some(i) = rest.find(key) {
                rest = &rest[i + key.len()..];
                let w: Vec<f64> = rest.split([' ', ')']).take(2).filter_map(|x| x.parse().ok()).collect();
                if w.len() == 2 {
                    pts.push((w[0], w[1]));
                }
            }
        }
        // A circle's courtyard: its centre and a point on it.
        if it.starts_with("(fp_circle") && pts.len() >= 2 {
            let (c, e) = (pts[pts.len() - 2], pts[pts.len() - 1]);
            let r = ((e.0 - c.0).powi(2) + (e.1 - c.1).powi(2)).sqrt();
            pts.extend([(c.0 - r, c.1 - r), (c.0 + r, c.1 + r)]);
        }
    }
    if pts.is_empty() {
        return None;
    }
    Some(pts.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |a, p| (a.0.min(p.0), a.1.min(p.1), a.2.max(p.0), a.3.max(p.1))))
}

/// The mesh's extent on the board in mm: (min x, min y, max x, max y), its height apart.
pub(crate) fn mesh_extent(mesh: &str) -> Option<(f64, f64, f64, f64, f64)> {
    let m = Json::parse(mesh).ok()?;
    let mut e = (f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN);
    let mut low = f64::MAX;
    for part in m.get("parts")?.as_arr() {
        let p: Vec<f64> = part.get("p")?.as_arr().iter().filter_map(|x| x.as_f64()).collect();
        for v in p.chunks(3).filter(|v| v.len() == 3) {
            let (x, y, h) = (v[0] / 1000.0, v[2] / 1000.0, v[1] / 1000.0);
            e = (e.0.min(x), e.1.min(y), e.2.max(x), e.3.max(y), e.4.max(h));
            low = low.min(h);
        }
    }
    // KiCad sets the part on the board's top: the height is from the lowest point.
    (e.0 <= e.2).then_some((e.0, e.1, e.2, e.3, e.4 - low))
}

/// What is wrong or worth a look between a part's symbol, footprint, 3D model and facts:
/// [(level, what)], bad first. Nothing kept is nothing checked.
pub fn check(cat: &Catalog, p: &Json, facts_dir: &Path) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    let v = p.get("view").cloned().unwrap_or_else(|| Json::obj(vec![]));
    let (fp_name, sym_name) = (text(&v, "footprint"), text(&v, "symbol"));
    let fp = (!fp_name.is_empty()).then(|| cat.doc(&doc_name("fp", &fp_name))).flatten();
    let sym = (!sym_name.is_empty()).then(|| cat.doc(&doc_name("sym", &sym_name))).flatten();
    let generic = p.get("generic").and_then(|g| g.as_bool()).unwrap_or(false);
    if fp.is_none() {
        out.push(("warn", "no footprint kept: sourcecraft cad take, or cad PART --footprint LIB:NAME".into()));
    }
    if sym.is_none() {
        out.push(("warn", "no symbol kept: sourcecraft cad take, or cad PART --symbol LIB:NAME".into()));
    }
    let pads: Vec<String> = fp.as_ref().map(|f| numbers_after(&text(f, "kicad_mod"), "(pad \"")).unwrap_or_default();
    let pins: Vec<String> = sym.as_ref().map(|s| numbers_after(&text(s, "kicad_sym"), "(number \"")).unwrap_or_default();
    if fp.is_some() && sym.is_some() {
        let no_pad: Vec<&String> = pins.iter().filter(|n| !pads.contains(n)).collect();
        let no_pin: Vec<&String> = pads.iter().filter(|n| !pins.contains(n)).collect();
        if !no_pad.is_empty() {
            out.push(("bad", format!("symbol pin{} {} ha{} no pad on the footprint", if no_pad.len() > 1 { "s" } else { "" }, no_pad.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "), if no_pad.len() > 1 { "ve" } else { "s" })));
        }
        if !no_pin.is_empty() {
            out.push(("warn", format!("footprint pad{} {} ha{} no pin in the symbol: left unconnected", if no_pin.len() > 1 { "s" } else { "" }, no_pin.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "), if no_pin.len() > 1 { "ve" } else { "s" })));
        }
        if no_pad.is_empty() && no_pin.is_empty() {
            out.push(("ok", format!("the symbol's {} pins and the footprint's pads match", pins.len())));
        }
    }
    // The maker's package, as the facts read it from the datasheet.
    if let (Some(f), false) = (crate::facts::find(facts_dir, &text(p, "mpn"), Some(&text(p, "maker"))), pads.is_empty()) {
        let want = f.path(&["package", "pins"]).and_then(|x| x.as_f64()).unwrap_or(0.0) as usize;
        if want > 0 {
            if pads.len() == want {
                out.push(("ok", format!("{want} pads, as the datasheet's package has")));
            } else if pads.len() == want + 1 {
                out.push(("info", format!("{} pads for the datasheet's {want} pins: one more, an exposed pad?", pads.len())));
            } else {
                out.push(("bad", format!("{} pads, but the datasheet's package has {want} pins", pads.len())));
            }
        }
    }
    if let Some(f) = &fp {
        if text(f, "step").is_empty() {
            out.push(("warn", "no 3D model: the board's 3D view and the box around it miss this part".into()));
        }
        match (courtyard(&text(f, "kicad_mod")), reach(&text(f, "kicad_mod"), &text(f, "mesh"))) {
            (Some(_), Some((worst, (w, d, h)))) => {
                if worst > 0.25 {
                    out.push(("warn", format!("the 3D model reaches {worst:.2} mm out of the courtyard: wrong model, or placed off")));
                } else {
                    out.push(("ok", format!("the 3D model ({w:.1} × {d:.1} × {h:.1} mm) sits inside the courtyard")));
                }
            }
            (None, _) if !generic => out.push(("warn", "the footprint has no courtyard".into())),
            _ => {}
        }
    }
    let rank = |l: &str| match l {
        "bad" => 0,
        "warn" => 1,
        "info" => 2,
        _ => 3,
    };
    out.sort_by_key(|x| rank(x.0));
    out
}

/// A fingerprint of what the part is drawn and modelled with: the names and the very text of its
/// footprint, 3D model and symbol.
pub fn fingerprint(cat: &Catalog, p: &Json) -> String {
    let v = p.get("view").cloned().unwrap_or_else(|| Json::obj(vec![]));
    let (fp, sym) = (text(&v, "footprint"), text(&v, "symbol"));
    let mut all = format!("{fp}|{sym}|");
    if let Some(d) = (!fp.is_empty()).then(|| cat.doc(&doc_name("fp", &fp))).flatten() {
        all.push_str(&text(&d, "kicad_mod"));
        all.push_str(&text(&d, "step"));
    }
    if let Some(d) = (!sym.is_empty()).then(|| cat.doc(&doc_name("sym", &sym))).flatten() {
        all.push_str(&text(&d, "kicad_sym"));
    }
    let h = all.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

/// Check and keep the result with the part (`view.checks`), for the pages and the watch. A change
/// in what the part is drawn or modelled with raises its revision (`rev`, the changes in `revs`).
pub fn check_and_keep(cat: &Catalog, p: &Json, facts_dir: &Path) -> Result<Vec<(&'static str, String)>, String> {
    let (found, q) = checked(cat, p, facts_dir);
    if q != *p {
        cat.save(&q)?;
    }
    Ok(found)
}

/// What a check finds, and the part as it is kept after it: the checks with their day, the
/// fingerprint, and a revision more when what the part is drawn or modelled with has changed.
/// Nothing is written here.
fn checked(cat: &Catalog, p: &Json, facts_dir: &Path) -> (Vec<(&'static str, String)>, Json) {
    let found = check(cat, p, facts_dir);
    let mut q = p.clone();
    let mut v = p.get("view").cloned().unwrap_or_else(|| Json::obj(vec![]));
    let list = Json::Arr(found.iter().map(|(l, w)| Json::obj(vec![("level", (*l).into()), ("what", w.as_str().into())])).collect());
    let mut changed = false;
    if v.get("checks") != Some(&list) || text(&v, "checked").is_empty() {
        v.set("checks", list);
        v.set("checked", crate::time::now_iso().get(..10).unwrap_or("").into());
        changed = true;
    }
    let print = fingerprint(cat, p);
    if text(&v, "fingerprint") != print {
        let rev = p.get("rev").and_then(|r| r.as_f64()).unwrap_or(0.0) + 1.0;
        let mut revs = p.get("revs").map(|r| r.as_arr().to_vec()).unwrap_or_default();
        let before = revs.last().cloned();
        let mut what: Vec<String> = Vec::new();
        for k in ["footprint", "symbol"] {
            let now = text(&v, k);
            match before.as_ref().map(|b| text(b, k)) {
                None if !now.is_empty() => what.push(format!("{k} {now}")),
                Some(b) if b != now => what.push(if now.is_empty() { format!("{k} taken away") } else { format!("{k} {now}") }),
                _ => {}
            }
        }
        if what.is_empty() {
            what.push("the footprint, model or symbol itself changed".into());
        }
        let (fp, sym) = (text(&v, "footprint"), text(&v, "symbol"));
        let mut entry = vec![("rev", rev.into()), ("at", crate::time::now_iso().into()), ("footprint", fp.as_str().into()), ("symbol", sym.as_str().into()), ("what", what.join("; ").into())];
        if !fp.is_empty() {
            entry.push(("footprint_rev", (doc_rev(cat, &doc_name("fp", &fp)) as f64).into()));
        }
        if !sym.is_empty() {
            entry.push(("symbol_rev", (doc_rev(cat, &doc_name("sym", &sym)) as f64).into()));
        }
        revs.push(Json::obj(entry));
        q.set("rev", rev.into());
        q.set("revs", Json::Arr(revs));
        v.set("fingerprint", print.into());
        changed = true;
    }
    if changed {
        q.set("view", v);
    }
    (found, q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_windows_path_is_given_in_its_plain_form() {
        assert_eq!(plain_path(r"\\?\C:\a\b").as_deref(), Some(r"C:\a\b"));
        assert_eq!(plain_path(r"\\?\UNC\host\share\b").as_deref(), Some(r"\\host\share\b"));
        assert!(plain_path("/a/b").is_none() && plain_path(r"C:\a").is_none());
    }

    #[test]
    fn a_symbol_is_cut_from_its_library_by_name() {
        let lib = "(kicad_symbol_lib\n\t(version 1)\n\t(symbol \"C\"\n\t\t(property \"Value\" \"C (x)\")\n\t\t(symbol \"C_0_1\" (polyline))\n\t)\n\t(symbol \"C_Small\"\n\t\t(extends \"C\")\n\t)\n)\n";
        assert_eq!(symbol_block(lib, "C").unwrap(), "(symbol \"C\"\n\t\t(property \"Value\" \"C (x)\")\n\t\t(symbol \"C_0_1\" (polyline))\n\t)");
        assert!(symbol_block(lib, "C_Small").unwrap().contains("(extends \"C\")"));
        assert!(symbol_block(lib, "C_0_1").is_none());
    }

    #[test]
    fn pins_pads_and_the_courtyard_are_read() {
        let m = "(footprint \"X\"\n\t(pad \"1\" smd rect (at -1 0))\n\t(pad \"2\" smd rect (at 1 0))\n\t(pad \"\" np_thru_hole circle)\n\t(fp_rect (start -1.5 -0.8) (end 1.5 0.8) (layer \"F.CrtYd\"))\n\t(fp_line (start -9 0) (end 9 0) (layer \"F.SilkS\"))\n)";
        assert_eq!(numbers_after(m, "(pad \""), vec!["1", "2"]);
        assert_eq!(courtyard(m), Some((-1.5, -0.8, 1.5, 0.8)));
        let sym = "(symbol \"R\" (pin passive line (number \"1\")) (pin passive line (number \"2\")) (pin (number \"3\")))";
        assert_eq!(numbers_after(sym, "(number \""), vec!["1", "2", "3"]);
        let e = mesh_extent(r##"{"parts":[{"c":"#000","p":[-1000,1600,-500,1000,2200,500],"i":[]}]}"##).unwrap();
        assert_eq!((e.0, e.1, e.2, e.3), (-1.0, -0.5, 1.0, 0.5));
        assert!((e.4 - 0.6).abs() < 1e-9);
    }

    #[test]
    fn a_changed_footprint_keeps_the_old_one_for_the_boards_made_with_it() {
        let dir = std::env::temp_dir().join(format!("sourcecraft-cadlib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("parts")).unwrap();
        let cat = Catalog { org: "t".into(), dir: dir.clone() };
        let name = doc_name("fp", "Lib:X");
        let doc = |pad: &str| Json::obj(vec![("footprint", "Lib:X".into()), ("kicad_mod", format!("(footprint \"X\" (pad \"{pad}\"))").into())]);
        assert_eq!(keep_doc(&cat, &name, doc("1")).unwrap(), 1);
        assert_eq!(keep_doc(&cat, &name, doc("1")).unwrap(), 1);
        assert_eq!(keep_doc(&cat, &name, doc("2")).unwrap(), 2);
        assert!(text(&cat.doc(&archived(&name, 1)).unwrap(), "kicad_mod").contains("\"1\""));
        // The part at rev 1 used footprint rev 1, at rev 2 footprint rev 2.
        let p = Json::parse(r#"{"id":"P1","view":{"footprint":"Lib:X"},"revs":[{"rev":1,"at":"2026-11-01T00:00:00Z","footprint":"Lib:X","footprint_rev":1},{"rev":2,"at":"2026-12-10T00:00:00Z","footprint":"Lib:X","footprint_rev":2}]}"#).unwrap();
        assert_eq!(used_on(&cat, &p, Some("2026-11-15")).0.unwrap().1, archived(&name, 1));
        assert_eq!(used_on(&cat, &p, Some("2026-12-11")).0.unwrap().1, name);
        assert_eq!(used_on(&cat, &p, None).0.unwrap().1, name);
        assert!(used_on(&cat, &p, Some("2026-10-01")).0.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_footprint_goes_on_a_board_of_its_own() {
        let m = "(footprint \"R_0603\"\n\t(version 20240108)\n\t(layer \"F.Cu\")\n\t(pad \"1\" smd roundrect (at -0.8 0) (size 0.8 0.9) (layers \"F.Cu\"))\n)\n";
        let b = one_board(m, "Resistor_SMD:R_0603").unwrap();
        assert!(b.contains("(footprint \"Resistor_SMD:R_0603\" (layer \"F.Cu\") (at 0 0)") && b.contains("(pad \"1\"") && b.matches("(layer \"F.Cu\")").count() == 1);
    }

    #[test]
    fn a_small_gltf_becomes_a_mesh_in_micrometres() {
        // One triangle, red, its node moved 1 mm up.
        let json = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"translation":[0,0.001,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],"materials":[{"pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1]}}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36}],"buffers":[{"byteLength":36}]}"#;
        let mut j = json.as_bytes().to_vec();
        while !j.len().is_multiple_of(4) {
            j.push(b' ');
        }
        let mut bin = Vec::new();
        for v in [0.0f32, 0.0, 0.0, 0.002, 0.0, 0.0, 0.0, 0.0, 0.003] {
            bin.extend_from_slice(&v.to_le_bytes());
        }
        let mut g = b"glTF".to_vec();
        g.extend_from_slice(&2u32.to_le_bytes());
        g.extend_from_slice(&((12 + 8 + j.len() + 8 + bin.len()) as u32).to_le_bytes());
        g.extend_from_slice(&(j.len() as u32).to_le_bytes());
        g.extend_from_slice(b"JSON");
        g.extend_from_slice(&j);
        g.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        g.extend_from_slice(b"BIN\0");
        g.extend_from_slice(&bin);
        assert_eq!(mesh_of_glb(&g).unwrap(), r##"{"unit":"um","parts":[{"c":"#ff0000","p":[0,1000,0,2000,1000,0,0,1000,3000],"i":[0,1,2]}]}"##);
    }

    #[test]
    fn a_project_tells_each_reference_and_keeps_its_symbols_and_footprints() {
        let d = std::env::temp_dir().join(format!("sc-prj-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("own.pretty")).unwrap();
        std::fs::write(d.join("own.pretty/T6.kicad_mod"), "(footprint \"T6\" (pad \"1\" smd rect))").unwrap();
        std::fs::write(d.join("fp-lib-table"), "(fp_lib_table (version 7)\n  (lib (name \"own\")(type \"KiCad\")(uri \"${KIPRJMOD}/own.pretty\")(options \"\")(descr \"\")))").unwrap();
        std::fs::write(
            d.join("b.kicad_sch"),
            r##"(kicad_sch (version 20250114)
  (lib_symbols (symbol "Sensor:TMP117xxDRV" (pin_names) (symbol "TMP117xxDRV_1_1" (pin input line (number "1")))))
  (symbol (lib_id "Sensor:TMP117xxDRV") (at 0 0 0)
    (property "Reference" "U?" (at 0 0 0))
    (property "Value" "TMP117AIDRVR" (at 0 0 0))
    (property "Footprint" "own:T6" (at 0 0 0))
    (instances (project "b" (path "/a" (reference "U2") (unit 1)) (path "/b" (reference "U3") (unit 1)))))
  (symbol (lib_id "power:GND") (property "Reference" "#PWR01"))
  (symbol (lib_id "MCU:STM32L412KBTx") (property "Reference" "U1") (property "Value" "STM32L412KBT6") (property "MPN" "STM32L412KBT6") (property "Footprint" "Package_QFP:LQFP-32")))"##,
        )
        .unwrap();
        let p = Project::read(&d).unwrap();
        let refs: Vec<&str> = p.refs.iter().map(|r| r.reference.as_str()).collect();
        assert_eq!(refs, ["U2", "U3", "U1"]);
        assert_eq!(p.by_ref("U3").unwrap().footprint, "own:T6");
        assert_eq!(p.by_ref("U1").unwrap().mpn, "STM32L412KBT6");
        assert_eq!(p.footprint_file("own:T6").unwrap().1, d.join("own.pretty/T6.kicad_mod"));
        assert!(p.footprint_file("own:T7").is_none());
        let sym = p.symbol("Sensor:TMP117xxDRV").unwrap();
        assert!(sym.starts_with("(symbol \"TMP117xxDRV\"") && sym.contains("(number \"1\")"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_symbol_names_its_part_with_x_for_any_letter() {
        assert!(names_part("STM32L432KBUx", "STM32L432KBU6"));
        assert!(names_part("TMP117xxDRV", "TMP117AIDRVR"));
        assert!(!names_part("STM32L412KBTx", "STM32L432KBU6"));
        assert!(other_of_family("MCU_ST_STM32L4:STM32L412KBTx", "STM32L432KBU6"));
        assert!(!other_of_family("Device:LED", "150060VS75000"));
        assert!(!other_of_family("TMP117AIDRVR", "TMP117AIDRVR"));
    }
}
