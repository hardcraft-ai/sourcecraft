// SPDX-License-Identifier: Apache-2.0
//! The catalogue: the parts one has chosen to use, where each can be bought, what it costs there and how
//! many the seller has, and the pieces on one's own shelf.
//!
//! The parts live in catalogues, one per organisation (`<home>/<org>/`, home `~/SourceCraft`), each a git
//! repository of its own (or, when the store is a database, rows of its tables: `store`): a part copied from one organisation's catalogue to another's keeps a
//! record of where it came from, and nothing goes the other way unless the person says so. A
//! catalogue holds
//!
//! - `parts/<id>.json`: one part (maker's number, description, links, sellers and their offers),
//! - `prices/<id>.jsonl`: a line whenever a seller's price or stock changed,
//! - `stock.json`: lots on the shelf (how many came, how many are left, where they are).
//!
//! This is bookkeeping only. Which part to choose, and finding its symbol, footprint and 3D model,
//! is the work of the person's own assistant (`skill/sourcecraft`); it records its findings here.

use crate::json::Json;
use crate::makers;
use crate::sellers;
use crate::store;
use crate::time::now_iso;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The sellers an offer can be read from now, by the name used in the catalogue, in the order
/// they are asked about a new part.
pub const SELLERS: &[&str] = &["digikey", "jlcpcb", "mouser"];
/// Sellers a link is recognised for. Those not among `SELLERS` are not read yet: the part is
/// recorded with the link and their code.
pub const KNOWN: &[&str] = &["digikey", "jlcpcb", "lcsc", "mouser", "farnell"];

/// A seller of parts, as the pages and `sourcecraft sellers` tell it.
pub struct Seller {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    /// How its offers are read: with the user's own key, from its public search, or not yet.
    pub how: &'static str,
    /// Where the key is looked for, when one is needed.
    pub key: &'static str,
    /// Questions a day the seller takes when that is few enough to run out (0: no such limit).
    /// A refresh of the whole catalogue asks such a seller only about the parts of active products.
    pub daily: u32,
}

pub const SELLER_LIST: &[Seller] = &[
    Seller { id: "digikey", name: "DigiKey", url: "https://www.digikey.com", how: "key", key: "DIGIKEY_CLIENT_ID and DIGIKEY_CLIENT_SECRET, or the keychain item digikey-api", daily: 0 },
    Seller { id: "mouser", name: "Mouser", url: "https://www.mouser.com", how: "key", key: "MOUSER_API_KEY, or the keychain item mouser-api", daily: 1000 },
    Seller { id: "jlcpcb", name: "JLCPCB", url: "https://jlcpcb.com/parts", how: "open", key: "", daily: 0 },
    Seller { id: "lcsc", name: "LCSC", url: "https://www.lcsc.com", how: "recorded", key: "", daily: 0 },
    Seller { id: "farnell", name: "Farnell", url: "https://www.farnell.com", how: "recorded", key: "", daily: 0 },
];

/// Does the seller take so few questions a day that they can run out?
pub fn has_quota(id: &str) -> bool {
    SELLER_LIST.iter().any(|s| s.id == id && s.daily > 0)
}

/// Can the seller be asked from this machine now: `Some(false)` when its key is missing, None
/// for a seller that needs none or is not read.
pub fn seller_ready(id: &str) -> Option<bool> {
    match id {
        "digikey" => Some(sellers::digikey_ready()),
        "mouser" => Some(sellers::mouser_ready()),
        _ => None,
    }
}

/// The sellers as the pages show them: name, address, how the offers are read and whether the
/// machine that made the pages has the key.
pub fn sellers_json() -> Vec<Json> {
    SELLER_LIST
        .iter()
        .map(|s| {
            let mut j = Json::obj(vec![("id", s.id.into()), ("name", s.name.into()), ("url", s.url.into()), ("how", s.how.into())]);
            if let Some(r) = seller_ready(s.id) {
                j.set("key", r.into());
            }
            if s.daily > 0 {
                j.set("daily", (s.daily as usize).into());
            }
            j
        })
        .collect()
}

/// Where the catalogues are.
pub fn root() -> PathBuf {
    crate::home()
}

/// The organisations that have a catalogue.
pub fn orgs() -> Vec<String> {
    let mut v: Vec<String> = store::subdirs(&root()).into_iter().filter(|d| store::is_dir(&d.join("parts"))).filter_map(|d| d.file_name().map(|n| n.to_string_lossy().to_string())).collect();
    v.sort();
    v
}

fn valid_org(org: &str) -> bool {
    !org.is_empty() && org.len() <= 40 && org.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().map_err(|e| format!("git: {e}"))?;
    if !o.status.success() {
        return Err(format!("git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).to_string())
}

/// One organisation's catalogue.
/// The catalogues changed by this run, so that what is published can follow them once at its end.
static CHANGED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn changed(org: &str) {
    let mut c = CHANGED.lock().unwrap_or_else(|e| e.into_inner());
    if !c.iter().any(|o| o == org) {
        c.push(org.to_string());
    }
}

/// The organisations whose catalogue this run changed, each once; asking empties the list.
pub fn take_changed() -> Vec<String> {
    std::mem::take(&mut *CHANGED.lock().unwrap_or_else(|e| e.into_inner()))
}

pub struct Catalog {
    pub org: String,
    pub dir: PathBuf,
}

impl Catalog {
    /// The catalogue named, or the only one there is, or the one the settings name.
    pub fn open(org: Option<&str>) -> Result<Catalog, String> {
        let have = orgs();
        let org = match org {
            Some(o) => o.to_string(),
            None => match crate::default_org() {
                Some(o) => o,
                None if have.len() == 1 => have[0].clone(),
                None if have.is_empty() => return Err("no catalogue yet: sourcecraft init ORG".into()),
                None => return Err(format!("which catalogue? --org {} (or SOURCECRAFT_ORG)", have.join("|"))),
            },
        };
        let dir = root().join(&org);
        if !store::is_dir(&dir.join("parts")) {
            return Err(format!("no catalogue {org}: sourcecraft init {org}"));
        }
        let cat = Catalog { org, dir };
        crate::settings::use_catalogue(&cat);
        Ok(cat)
    }

    /// Make a new catalogue, a git repository of its own.
    pub fn init(org: &str) -> Result<Catalog, String> {
        if !valid_org(org) {
            return Err(format!("'{org}': a catalogue's name is letters, digits, - and _"));
        }
        let dir = root().join(org);
        if store::is_dir(&dir.join("parts")) {
            return Err(format!("the catalogue {org} is there already"));
        }
        for sub in ["parts", "prices"] {
            store::make_dir(&dir.join(sub))?;
        }
        let c = Catalog { org: org.to_string(), dir };
        c.write_stock(&[])?;
        if !store::in_db(&c.dir) {
            std::fs::write(c.dir.join(".gitignore"), ".DS_Store\n").map_err(|e| e.to_string())?;
            if !c.dir.join(".git").exists() {
                git(&c.dir, &["init", "-q"])?;
            }
        }
        c.commit(&format!("Catalogue {org}"))?;
        Ok(c)
    }

    /// What was written belongs together, and why: a commit of the catalogue's repository, or a
    /// line in the database's record of changes.
    pub fn commit(&self, msg: &str) -> Result<(), String> {
        if store::in_db(&self.dir) {
            store::note_change(Some(&self.org), msg)?;
            changed(&self.org);
            return Ok(());
        }
        git(&self.dir, &["add", "-A"])?;
        if git(&self.dir, &["status", "--porcelain"])?.trim().is_empty() {
            return Ok(());
        }
        git(&self.dir, &["commit", "-q", "-m", msg])?;
        changed(&self.org);
        Ok(())
    }

    fn part_file(&self, id: &str) -> PathBuf {
        self.dir.join("parts").join(format!("{id}.json"))
    }

    /// Every part, by id.
    pub fn parts(&self) -> Vec<Json> {
        store::read_all(&self.dir.join("parts"), "json").into_iter().filter_map(|(_, t)| Json::parse(&t).ok()).collect()
    }

    pub fn get(&self, id: &str) -> Option<Json> {
        store::read(&self.part_file(id)).and_then(|t| Json::parse(&t).ok())
    }

    pub fn save(&self, part: &Json) -> Result<(), String> {
        let id = text(part, "id");
        if id.is_empty() {
            return Err("a part without an id".into());
        }
        store::write(&self.part_file(&id), &(part.pretty() + "\n"))
    }

    fn next_id(&self) -> String {
        let n = self.parts().iter().filter_map(|p| id_number(&text(p, "id"))).max().unwrap_or(0);
        format!("P{:04}", n.max(self.retired()) + 1)
    }

    /// The highest number of a part taken away (`remove`): no part made after gets it again, so
    /// that an old note, board or order naming it cannot be read as another part.
    pub fn retired(&self) -> u32 {
        self.doc("catalogue").and_then(|k| k.get("removed").map(|r| r.as_arr().iter().filter_map(|r| id_number(&text(r, "id"))).max().unwrap_or(0))).unwrap_or(0)
    }

    /// The part a word stands for: its id, its maker's number, or a seller's code for it.
    pub fn find(&self, word: &str) -> Option<Json> {
        self.all_of(word).into_iter().next()
    }

    /// Every part a word stands for: one by its id, else each whose number or code it is. Two
    /// makers' parts of one number are two parts.
    pub fn all_of(&self, word: &str) -> Vec<Json> {
        let w = word.trim().to_lowercase();
        if w.is_empty() {
            return Vec::new();
        }
        let parts = self.parts();
        if let Some(p) = parts.iter().find(|p| text(p, "id").to_lowercase() == w) {
            return vec![p.clone()];
        }
        parts.into_iter().filter(|p| numbers(p).iter().any(|n| n.to_lowercase() == w)).collect()
    }

    /// The part a word stands for, when it stands for one: a number two makers have is asked back.
    pub fn one(&self, word: &str) -> Result<Json, String> {
        let mut all = self.all_of(word);
        match all.len() {
            0 => Err(format!("no part {word} in {}", self.org)),
            1 => Ok(all.remove(0)),
            _ => Err(format!("{word} is {} parts in {}: {}. Say which by its id", all.len(), self.org, all.iter().map(|p| format!("{} ({})", text(p, "id"), Some(text(p, "maker")).filter(|m| !m.is_empty()).unwrap_or_else(|| "no maker".into()))).collect::<Vec<_>>().join(", "))),
        }
    }

    /// One of the catalogue's whole documents (`stock`, `needs`, `products`, `watch`, and
    /// `catalogue` for its settings), when it is there.
    pub fn doc(&self, name: &str) -> Option<Json> {
        store::read(&self.dir.join(format!("{name}.json"))).and_then(|t| Json::parse(&t).ok())
    }

    pub fn put_doc(&self, name: &str, body: &Json) -> Result<(), String> {
        store::write(&self.dir.join(format!("{name}.json")), &(body.pretty() + "\n"))
    }

    pub fn stock(&self) -> Vec<Json> {
        self.doc("stock").and_then(|j| j.get("lots").map(|l| l.as_arr().to_vec())).unwrap_or_default()
    }

    pub fn write_stock(&self, lots: &[Json]) -> Result<(), String> {
        self.put_doc("stock", &Json::obj(vec![("lots", Json::Arr(lots.to_vec()))]))
    }

    /// Pieces left on the shelf of one part.
    pub fn on_shelf(&self, id: &str) -> f64 {
        self.stock().iter().filter(|l| text(l, "part") == id).map(|l| num(l, "left")).sum()
    }

    /// The price and stock changes of a part, oldest first.
    pub fn history(&self, id: &str) -> Vec<Json> {
        store::read(&self.dir.join("prices").join(format!("{id}.jsonl"))).map(|t| t.lines().filter_map(|l| Json::parse(l).ok()).collect()).unwrap_or_default()
    }

    /// Every part's history at once, by part id: for the pages, which draw them all.
    pub fn histories(&self) -> std::collections::HashMap<String, Vec<Json>> {
        store::read_all(&self.dir.join("prices"), "jsonl")
            .into_iter()
            .filter_map(|(f, t)| Some((f.file_stem()?.to_string_lossy().to_string(), t.lines().filter_map(|l| Json::parse(l).ok()).collect())))
            .collect()
    }

    /// A part with new lines for its price history. The part goes first: in the database a line of
    /// history belongs to a part that is there, and a new part is not until it is saved.
    pub fn save_with_history(&self, part: &Json, lines: &[Json]) -> Result<(), String> {
        self.save(part)?;
        let id = text(part, "id");
        lines.iter().try_for_each(|l| self.note_history(&id, l))
    }

    fn note_history(&self, id: &str, line: &Json) -> Result<(), String> {
        store::append(&self.dir.join("prices").join(format!("{id}.jsonl")), &line.write())
    }
}

pub fn text(j: &Json, k: &str) -> String {
    j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

pub fn num(j: &Json, k: &str) -> f64 {
    j.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

/// Every number a part is known by: the maker's and the sellers' codes. Its alternates are parts
/// of their own and go by their own numbers.
pub fn numbers(p: &Json) -> Vec<String> {
    let mut v = vec![text(p, "mpn")];
    v.extend(p.get("sources").map(|a| a.as_arr()).unwrap_or(&[]).iter().map(|s| text(s, "code")));
    v.retain(|n| !n.is_empty());
    v
}

/// What a link to a seller's or a maker's page says about the part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub url: String,
    /// The seller, when the page is one of the known sellers'.
    pub seller: Option<String>,
    /// The seller's own code for the part, when the link carries it.
    pub code: Option<String>,
    /// The maker's number, when the link carries it.
    pub mpn: Option<String>,
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// LCSC's and JLCPCB's code is a C and digits.
fn c_code(s: &str) -> Option<String> {
    let s = s.trim();
    (s.len() >= 2 && s.starts_with(['C', 'c']) && s[1..].chars().all(|c| c.is_ascii_digit())).then(|| format!("C{}", &s[1..]))
}

/// Read a link (or a bare number) the person pasted.
pub fn read_link(input: &str) -> Link {
    let input = input.trim();
    // A maker's number may have a slash in it (MCP1700T-3302E/TT, LM2596S-5.0/NOPB): it is a link
    // only when it says so (://) or begins with a host's name (digikey.com/…).
    let host_first = input.split('/').next().is_some_and(|h| {
        let last = h.rsplit('.').next().unwrap_or("");
        h.contains('.') && !h.chars().any(|c| c.is_ascii_uppercase()) && last.len() >= 2 && last.chars().all(|c| c.is_ascii_alphabetic())
    });
    if !input.contains("://") && !(input.contains('/') && host_first) {
        // A bare number: a JLCPCB/LCSC code, or a maker's number.
        return match c_code(input) {
            Some(c) => Link { url: String::new(), seller: Some("jlcpcb".into()), code: Some(c), mpn: None },
            None => Link { url: String::new(), seller: None, code: None, mpn: Some(input.to_string()) },
        };
    }
    let rest = input.split_once("://").map(|x| x.1).unwrap_or(input);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.to_lowercase();
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let segs: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(unescape).collect();
    let after = |word: &str| segs.iter().position(|s| s.eq_ignore_ascii_case(word)).map(|i| segs[i + 1..].to_vec()).unwrap_or_default();
    let qv = |key: &str| query.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| unescape(v)));
    let mut l = Link { url: input.to_string(), ..Link::default() };
    if host.contains("digikey.") {
        l.seller = Some("digikey".into());
        // /<lang>/products/detail/<maker>/<maker's number>/<DigiKey's product id>
        let d = after("detail");
        l.mpn = d.get(1).cloned();
        // The older form /product-detail/<lang>/<maker>/<DigiKey number>/<id> carries DigiKey's number.
        let old = after("product-detail");
        if let Some(code) = old.get(2) {
            l.code = Some(code.clone());
        }
    } else if host.contains("mouser.") {
        l.seller = Some("mouser".into());
        // /ProductDetail/<maker>/<maker's number> or /ProductDetail/<Mouser number>
        let d = after("ProductDetail");
        match d.len() {
            0 => {}
            1 => l.code = Some(d[0].clone()),
            _ => l.mpn = Some(d[1].clone()),
        }
    } else if host.contains("farnell.") || host.contains("element14.") || host.contains("newark.") {
        l.seller = Some("farnell".into());
        // /<slug>/dp/<order code>
        l.code = after("dp").first().cloned();
    } else if host.contains("lcsc.") {
        l.seller = Some("lcsc".into());
        // /product-detail/<slug>_C1525.html
        l.code = segs.last().and_then(|s| s.trim_end_matches(".html").rsplit('_').next().and_then(c_code));
    } else if host.contains("jlcpcb.") {
        l.seller = Some("jlcpcb".into());
        // /partdetail/<slug>/C1525, /partdetail/<slug>-C1525 or a search for the code
        l.code = segs.last().and_then(|s| s.rsplit(['-', '/']).next().and_then(c_code)).or_else(|| qv("searchTxt").and_then(|s| c_code(&s)));
    }
    l
}

/// What one seller offers of a part, as read now.
#[derive(Clone, Debug, Default)]
pub struct Offer {
    pub seller: String,
    pub code: String,
    pub mpn: String,
    pub maker: String,
    pub description: String,
    pub package: String,
    pub category: String,
    pub datasheet: String,
    /// Active, NRND, Obsolete … when the seller says.
    pub lifecycle: String,
    /// The last day it can be ordered (`2027-01-28`), when the seller says.
    pub last_buy: String,
    pub url: String,
    /// Cut tape, reel …, when the seller sells the part in more than one.
    pub packaging: String,
    pub stock: f64,
    pub moq: f64,
    /// Days the maker takes to deliver when the seller has none, when the seller says.
    pub lead_days: f64,
    pub currency: String,
    /// (from this many, unit price), smallest quantity first.
    pub breaks: Vec<(f64, f64)>,
    /// In JLCPCB's basic or preferred library.
    pub basic: bool,
    /// What the seller says of the part's compliance: rohs, reach, msl, eccn, hts, origin.
    pub compliance: Vec<(&'static str, String)>,
    /// The part the seller suggests in its place (Mouser), when it says one.
    pub replacement: String,
    /// What else the seller says of the part's life: "discontinued", "end of life", "not normally stocked".
    pub signals: Vec<&'static str>,
}

impl Offer {
    /// The unit price for this many pieces.
    pub fn price_at(&self, qty: f64) -> Option<f64> {
        self.breaks.iter().rfind(|b| b.0 <= qty.max(1.0)).or(self.breaks.first()).map(|b| b.1)
    }

    pub fn to_json(&self) -> Json {
        let mut j = Json::obj(vec![
            ("seller", self.seller.as_str().into()),
            ("code", self.code.as_str().into()),
            ("url", self.url.as_str().into()),
            ("stock", self.stock.into()),
            ("moq", self.moq.into()),
            ("currency", self.currency.as_str().into()),
            ("breaks", Json::Arr(self.breaks.iter().map(|b| Json::Arr(vec![b.0.into(), b.1.into()])).collect())),
            ("seen", now_iso().into()),
        ]);
        // Whose part the seller sells under the code: the number alone may be several makers'.
        if !self.maker.is_empty() {
            j.set("maker", self.maker.as_str().into());
        }
        if self.basic {
            j.set("basic", true.into());
        }
        if !self.packaging.is_empty() {
            j.set("packaging", self.packaging.as_str().into());
        }
        if !self.last_buy.is_empty() {
            j.set("last_buy", self.last_buy.as_str().into());
        }
        if self.lead_days > 0.0 {
            j.set("lead_days", self.lead_days.into());
        }
        // The seller's own word of the part: the part's lifecycle is DigiKey's when it has one.
        if !self.lifecycle.is_empty() {
            j.set("lifecycle", self.lifecycle.as_str().into());
        }
        if !self.compliance.is_empty() {
            j.set("compliance", Json::obj(self.compliance.iter().map(|(k, v)| (*k, v.as_str().into())).collect()));
        }
        if !self.replacement.is_empty() {
            j.set("replacement", self.replacement.as_str().into());
        }
        if !self.signals.is_empty() {
            j.set("signals", Json::Arr(self.signals.iter().map(|x| (*x).into()).collect()));
        }
        j
    }
}

/// Days an answer on disk stays good: a refresh asks again; a look-up within a day reuses it.
fn cache_days(fresh: bool) -> f64 {
    if fresh { 0.0 } else { 1.0 }
}

fn jlcpcb(key: &str, want_code: bool, maker: Option<&str>, fresh: bool) -> Result<Option<Offer>, String> {
    let (j, _) = sellers::jlcpcb_search(key, cache_days(fresh))?;
    let list = j.path(&["data", "componentPageInfo", "list"]).map(|l| l.as_arr()).unwrap_or(&[]);
    let k = key.to_lowercase();
    let hits: Vec<&Json> = list.iter().filter(|c| if want_code { text(c, "componentCode").eq_ignore_ascii_case(key) } else { text(c, "componentModelEn").to_lowercase() == k }).collect();
    // The same number from several makers: the maker's own when it is among them, never a guess.
    let brand = |c: &Json| text(c, "componentBrandEn");
    let own = maker.and_then(|m| hits.iter().find(|c| makers::same(&brand(c), m)));
    if let (None, Some(h)) = (own, hits.first()) {
        if hits.iter().any(|c| makers::differ(&brand(c), &brand(h))) {
            let mut names: Vec<String> = hits.iter().map(|c| brand(c)).collect();
            names.dedup();
            return Err(format!("{SEVERAL} ({}): say which with --maker", names.join(", ")));
        }
    }
    let Some(c) = own.or(hits.first()).copied() else { return Ok(None) };
    let mut breaks: Vec<(f64, f64)> = c.get("componentPrices").map(|p| p.as_arr()).unwrap_or(&[]).iter().filter_map(|p| Some((p.get("startNumber")?.as_f64()?, p.get("productPrice")?.as_f64()?))).collect();
    breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let suffix = text(c, "urlSuffix");
    Ok(Some(Offer {
        seller: "jlcpcb".into(),
        code: text(c, "componentCode"),
        mpn: text(c, "componentModelEn"),
        maker: text(c, "componentBrandEn"),
        description: text(c, "describe"),
        package: text(c, "componentSpecificationEn"),
        category: text(c, "componentTypeEn"),
        datasheet: text(c, "dataManualUrl"),
        lifecycle: String::new(),
        last_buy: String::new(),
        packaging: String::new(),
        url: if suffix.is_empty() { String::new() } else { format!("https://jlcpcb.com/partdetail/{suffix}") },
        stock: num(c, "stockCount"),
        moq: num(c, "minPurchaseNum").max(1.0),
        lead_days: 0.0,
        currency: "USD".into(),
        breaks,
        basic: text(c, "componentLibraryType") == "base" || c.get("preferredComponentFlag").and_then(|v| v.as_bool()).unwrap_or(false),
        compliance: match c.get("rohsFlag").and_then(|v| v.as_f64()) {
            Some(f) if f > 0.0 => vec![("rohs", "RoHS".to_string())],
            Some(_) => vec![("rohs", "not RoHS".to_string())],
            None => vec![],
        },
        ..Offer::default()
    }))
}

/// A maker's name as its letters and digits, word by word: `YAGEO`, `Yageo` and `Yageo America`
/// begin with the same word.
fn maker_words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

/// The one of several makers' products of the same number that is `maker`'s: the name the same
/// word for word, else the only one whose name is the same maker's.
fn of_maker<'a>(products: &'a [Json], maker: &str) -> Option<&'a Json> {
    let all: Vec<&Json> = products.iter().collect();
    pick_maker(&all, maker, |p| p.path(&["Manufacturer", "Name"]).and_then(|n| n.as_str()).unwrap_or("").to_string())
}

/// The same, for any seller's products: `name` gives a product's maker as the seller writes it.
fn pick_maker<'a>(products: &[&'a Json], maker: &str, name: impl Fn(&Json) -> String) -> Option<&'a Json> {
    let want = maker_words(maker);
    if want.is_empty() {
        return None;
    }
    let same: Vec<&Json> = products.iter().copied().filter(|p| maker_words(&name(p)) == want).collect();
    let alike: Vec<&Json> = products.iter().copied().filter(|p| makers::same(&name(p), maker)).collect();
    match (same.len(), alike.len()) {
        (1, _) => Some(same[0]),
        (0, 1) => Some(alike[0]),
        _ => None,
    }
}

/// What a seller says when several makers have a part of the number and none was named.
const SEVERAL: &str = "several makers have a part of this number";

fn digikey(key: &str, maker: Option<&str>, fresh: bool) -> Result<Option<Offer>, String> {
    let Some((j, _)) = sellers::digikey_product(key, cache_days(fresh))? else {
        return Err("no DigiKey API key (DIGIKEY_CLIENT_ID and DIGIKEY_CLIENT_SECRET, or the keychain item digikey-api)".into());
    };
    let prod = match (j.get("Product"), j.get("Products")) {
        (Some(p), _) => p,
        // The same number from several makers (the original and its copies): the maker decides.
        (None, Some(all)) => match of_maker(all.as_arr(), maker.unwrap_or("")) {
            Some(p) => p,
            None => {
                let names: Vec<String> = all.as_arr().iter().map(|p| p.path(&["Manufacturer", "Name"]).and_then(|n| n.as_str()).unwrap_or("?").to_string()).collect();
                return Err(format!("{SEVERAL} ({}): say which with --maker", names.join(", ")));
            }
        },
        _ => return Ok(None),
    };
    let s = |v: Option<&Json>| v.and_then(|x| x.as_str()).unwrap_or("").to_string();
    let n = |v: Option<&Json>| v.and_then(|x| x.as_f64()).unwrap_or(0.0);
    let vars = prod.get("ProductVariations").map(|v| v.as_arr()).unwrap_or(&[]);
    let stock = |v: &Json| n(v.get("QuantityAvailableforPackageType"));
    let moq = |v: &Json| n(v.get("MinimumOrderQuantity")).max(1.0);
    // The packaging asked for, else the one in stock with the smallest minimum (cut tape).
    let asked = vars.iter().find(|v| s(v.get("DigiKeyProductNumber")).eq_ignore_ascii_case(key));
    let mut stocked: Vec<&Json> = vars.iter().filter(|v| stock(v) > 0.0).collect();
    stocked.sort_by(|a, b| moq(a).total_cmp(&moq(b)));
    let mut by_moq: Vec<&Json> = vars.iter().collect();
    by_moq.sort_by(|a, b| moq(a).total_cmp(&moq(b)));
    let Some(var) = asked.or(stocked.first().copied()).or(by_moq.first().copied()) else { return Ok(None) };
    let mut breaks: Vec<(f64, f64)> = var.get("StandardPricing").map(|p| p.as_arr()).unwrap_or(&[]).iter().map(|p| (n(p.get("BreakQuantity")), n(p.get("UnitPrice")))).filter(|b| b.1 > 0.0).collect();
    breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let package = prod.get("Parameters").map(|p| p.as_arr()).unwrap_or(&[]).iter().find(|p| s(p.get("ParameterText")).starts_with("Supplier Device Package") || s(p.get("ParameterText")).starts_with("Package / Case")).map(|p| s(p.get("ValueText"))).unwrap_or_default();
    Ok(Some(Offer {
        seller: "digikey".into(),
        code: s(var.get("DigiKeyProductNumber")),
        mpn: s(prod.get("ManufacturerProductNumber")),
        maker: s(prod.path(&["Manufacturer", "Name"])),
        description: s(prod.path(&["Description", "DetailedDescription"])),
        package,
        category: s(prod.path(&["Category", "Name"])),
        datasheet: { let d = s(prod.get("DatasheetUrl")); if d.starts_with("//") { format!("https:{d}") } else { d } },
        lifecycle: s(prod.path(&["ProductStatus", "Status"])),
        last_buy: s(prod.get("DateLastBuyChance")).get(..10).unwrap_or("").to_string(),
        packaging: s(var.path(&["PackageType", "Name"])),
        url: s(prod.get("ProductUrl")),
        stock: if vars.is_empty() { n(prod.get("QuantityAvailable")) } else { stock(var) },
        moq: moq(var),
        lead_days: leading_number(&s(prod.get("ManufacturerLeadWeeks"))) * 7.0,
        currency: std::env::var("DIGIKEY_CURRENCY").unwrap_or_else(|_| "USD".into()),
        breaks,
        basic: false,
        compliance: [("rohs", "RohsStatus"), ("reach", "ReachStatus"), ("msl", "MoistureSensitivityLevel"), ("eccn", "ExportControlClassNumber"), ("hts", "HtsusCode")]
            .iter()
            .map(|(k, name)| (*k, s(prod.path(&["Classifications", name])).split_whitespace().collect::<Vec<_>>().join(" ")))
            .filter(|(_, v)| !v.is_empty())
            .collect(),
        replacement: String::new(),
        signals: [("Discontinued", "discontinued", true), ("EndOfLife", "end of life", true), ("NormallyStocking", "not normally stocked", false)]
            .iter()
            .filter(|(k, _, when)| prod.get(k).and_then(|v| v.as_bool()) == Some(*when))
            .map(|(_, say, _)| *say)
            .collect(),
    }))
}

/// The number a text begins with (`280 Days`, `217632 In Stock`); 0 when it begins with none.
fn leading_number(t: &str) -> f64 {
    t.trim().chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0.0)
}

/// A price as a seller prints it (`5,27 €`, `$1,234.50`), for an answer without the price as a
/// number: the last comma or point is taken for the decimal mark, the others group thousands.
fn printed_price(t: &str) -> Option<f64> {
    let kept: String = t.chars().filter(|c| c.is_ascii_digit() || *c == ',' || *c == '.').collect();
    let mark = kept.rfind([',', '.']);
    let (whole, part) = match mark {
        Some(i) => (&kept[..i], &kept[i + 1..]),
        None => (kept.as_str(), ""),
    };
    let digits = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>();
    format!("{}.{}", digits(whole), if part.is_empty() { "0" } else { part }).parse().ok()
}

fn mouser(key: &str, maker: Option<&str>, fresh: bool) -> Result<Option<Offer>, String> {
    let Some((j, _)) = sellers::mouser_search(key, cache_days(fresh))? else {
        return Err("no Mouser API key (MOUSER_API_KEY, or the keychain item mouser-api)".into());
    };
    mouser_offer(&j, key, maker)
}

/// The offer in Mouser's answer to a search by `key`, its own number or a maker's. The search
/// lists every product whose number begins with the key, also those Mouser knows but does not
/// sell (no number of its own): the product of Mouser's number when the key is one, else the
/// maker's when the part's maker is known, else the only one it sells.
fn mouser_offer(answer: &Json, key: &str, maker: Option<&str>) -> Result<Option<Offer>, String> {
    let s = |v: Option<&Json>| v.and_then(|x| x.as_str()).unwrap_or("").to_string();
    let parts = answer.path(&["SearchResults", "Parts"]).map(|p| p.as_arr()).unwrap_or(&[]);
    let code = |p: &Json| s(p.get("MouserPartNumber"));
    let sold = |p: &Json| !code(p).is_empty() && !code(p).eq_ignore_ascii_case("N/A");
    let made_by = |p: &Json| s(p.get("Manufacturer"));
    let prod = match parts.iter().find(|p| sold(p) && code(p).eq_ignore_ascii_case(key)) {
        Some(p) => p,
        None => {
            // Each maker's product of the number once, the one Mouser sells before one it does not.
            let mut all: Vec<&Json> = Vec::new();
            for want_sold in [true, false] {
                for p in parts.iter().filter(|p| sold(p) == want_sold && s(p.get("ManufacturerPartNumber")).eq_ignore_ascii_case(key)) {
                    if !all.iter().any(|o| made_by(o) == made_by(p)) {
                        all.push(p);
                    }
                }
            }
            match maker.and_then(|m| pick_maker(&all, m, made_by)) {
                Some(p) if sold(p) => p,
                Some(_) => return Ok(None),
                None => {
                    let sells: Vec<&Json> = all.iter().copied().filter(|p| sold(p)).collect();
                    match sells.len() {
                        0 => return Ok(None),
                        1 => sells[0],
                        _ => return Err(format!("{SEVERAL} ({}): say which with --maker", sells.iter().map(|p| made_by(p)).collect::<Vec<_>>().join(", "))),
                    }
                }
            }
        }
    };
    let list = |k: &str| prod.get(k).map(|l| l.as_arr()).unwrap_or(&[]);
    let mut breaks: Vec<(f64, f64)> = list("PriceBreaks").iter().filter_map(|b| Some((b.get("Quantity")?.as_f64()?, b.get("RawPrice").and_then(|v| v.as_f64()).or_else(|| printed_price(&s(b.get("Price"))))?))).filter(|b| b.1 > 0.0).collect();
    breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut packaging: Vec<String> = Vec::new();
    for a in list("ProductAttributes").iter().filter(|a| s(a.get("AttributeName")) == "Packaging") {
        let v = s(a.get("AttributeValue"));
        if !v.is_empty() && !packaging.contains(&v) {
            packaging.push(v);
        }
    }
    let stock = match leading_number(&s(prod.get("AvailabilityInStock"))) {
        n if n > 0.0 => n,
        _ => leading_number(&s(prod.get("Availability"))),
    };
    Ok(Some(Offer {
        seller: "mouser".into(),
        code: code(prod),
        mpn: s(prod.get("ManufacturerPartNumber")),
        maker: made_by(prod),
        description: s(prod.get("Description")),
        package: String::new(),
        category: s(prod.get("Category")),
        datasheet: s(prod.get("DataSheetUrl")),
        lifecycle: s(prod.get("LifecycleStatus")),
        last_buy: String::new(),
        packaging: packaging.join(", "),
        url: s(prod.get("ProductDetailUrl")),
        stock,
        moq: leading_number(&s(prod.get("Min"))).max(1.0),
        lead_days: leading_number(&s(prod.get("LeadTime"))),
        currency: list("PriceBreaks").first().map(|b| s(b.get("Currency"))).unwrap_or_default(),
        breaks,
        basic: false,
        compliance: {
            let named = |l: &str, name: &str| list(l).iter().find(|c| s(c.get("ComplianceName")) == name).map(|c| s(c.get("ComplianceValue"))).unwrap_or_default();
            [("rohs", s(prod.get("ROHSStatus"))), ("eccn", named("ProductCompliance", "ECCN")), ("hts", named("ProductCompliance", "USHTS")), ("origin", named("TradeCompliance", "Country of Origin"))]
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .collect()
        },
        replacement: s(prod.get("SuggestedReplacement")),
        signals: vec![],
    }))
}

/// Ask a seller what they offer, by their own code or the maker's number. `maker` tells the
/// part from another maker's of the same number, where a seller has several.
///
/// Asked by the number, an offer for another maker's part of that number is not the part's: an
/// error that names the maker. Asked by the seller's code, the offer says whose part it is and the
/// caller judges.
pub fn offer(seller: &str, code: Option<&str>, mpn: Option<&str>, maker: Option<&str>, fresh: bool) -> Result<Option<Offer>, String> {
    let got = ask(seller, code, mpn, maker, fresh)?;
    match (&got, maker) {
        (Some(o), Some(m)) if code.is_none() && makers::differ(&o.maker, m) => Err(others(o, m)),
        _ => Ok(got),
    }
}

/// What is said of an offer that is another maker's part of the number.
fn others(o: &Offer, maker: &str) -> String {
    format!("{} is {}'s {}, not {maker}'s", o.code, o.maker, o.mpn)
}

fn ask(seller: &str, code: Option<&str>, mpn: Option<&str>, maker: Option<&str>, fresh: bool) -> Result<Option<Offer>, String> {
    match seller {
        "jlcpcb" | "lcsc" => match (code, mpn) {
            (Some(c), _) => jlcpcb(c, true, None, fresh),
            (None, Some(m)) => jlcpcb(m, false, maker, fresh),
            _ => Ok(None),
        },
        "digikey" => match code.or(mpn) {
            Some(k) => digikey(k, maker, fresh),
            None => Ok(None),
        },
        "mouser" => match code.or(mpn) {
            Some(k) => mouser(k, maker, fresh),
            None => Ok(None),
        },
        other if KNOWN.contains(&other) => Err(format!("{other}: offers are not read yet, only recorded")),
        other => Err(format!("{other}: not a seller PCBCraft knows ({})", KNOWN.join(", "))),
    }
}

/// What adding a part did.
pub struct Added {
    pub part: Json,
    /// It was in the catalogue already; the link and offers were added to it.
    pub existing: bool,
    /// Sellers asked, and what each said.
    pub said: Vec<(String, String)>,
}

/// The part of the catalogue a number (or a seller's code for it) is when it is `maker`'s, and the
/// parts of the same number that are other makers': those are parts of their own.
pub fn known_as(cat: &Catalog, mpn: &str, maker: Option<&str>, codes: &[String]) -> Result<(Option<Json>, Vec<Json>), String> {
    let ours = |p: &Json| !makers::differ(&text(p, "maker"), maker.unwrap_or(""));
    let (mine, others): (Vec<Json>, Vec<Json>) = cat.all_of(mpn).into_iter().partition(|p| ours(p));
    if maker.is_none() && mine.len() > 1 {
        cat.one(mpn)?;
    }
    let found = mine.iter().find(|p| !text(p, "maker").is_empty()).or(mine.first()).cloned();
    Ok((found.or_else(|| codes.iter().find_map(|c| cat.all_of(c).into_iter().find(|p| ours(p)))), others))
}

/// Add a part from a link or a number: the sellers that can be asked are asked by the maker's
/// number, and the part is recorded with every offer found. A part already in the catalogue gets
/// the new link and offers instead.
pub fn add(cat: &Catalog, input: &str, mpn: Option<&str>, maker: Option<&str>, note: Option<&str>) -> Result<Added, String> {
    let link = read_link(input);
    let mut said = Vec::new();
    let mut offers: Vec<Offer> = Vec::new();
    let mut mpn: Option<String> = mpn.map(String::from).or(link.mpn.clone());
    // The maker, where a seller has the number from several: as given, else as the catalogue
    // has it, else as another seller's offer names it.
    let known = |mpn: &Option<String>| maker.map(String::from).or_else(|| mpn.as_ref().and_then(|m| cat.one(m).ok()).map(|p| text(&p, "maker"))).filter(|m| !m.is_empty());
    // The seller the link is for, first: it may tell the maker's number.
    if let Some(seller) = &link.seller {
        match offer(seller, link.code.as_deref(), mpn.as_deref(), known(&mpn).as_deref(), false) {
            Ok(Some(o)) => {
                // A code and a maker's number given together must be of the same part.
                if let Some(m) = mpn.as_ref().filter(|m| link.code.is_some() && !o.mpn.is_empty() && plain(m) != plain(&o.mpn)) {
                    return Err(format!("{} is {} at {seller}, not {m}: nothing added", o.code, o.mpn));
                }
                // Nor may the code be another maker's part than the one said.
                if let Some(m) = maker.filter(|m| makers::differ(m, &o.maker)) {
                    return Err(format!("{}: nothing added", others(&o, m)));
                }
                said.push((seller.clone(), format!("{} {} in stock", o.code, o.stock)));
                if mpn.is_none() && !o.mpn.is_empty() {
                    mpn = Some(o.mpn.clone());
                }
                offers.push(o);
            }
            Ok(None) => said.push((seller.clone(), "not found".into())),
            Err(e) => said.push((seller.clone(), e)),
        }
    }
    let Some(mut mpn) = mpn.filter(|m| !m.trim().is_empty()) else {
        return Err(format!("the maker's number is not in the link: give it with --mpn{}", if said.is_empty() { String::new() } else { format!(" ({})", said.iter().map(|(s, w)| format!("{s}: {w}")).collect::<Vec<_>>().join("; ")) }));
    };
    // As said, else as the link's seller names it, else as the catalogue has it.
    let mut maker_of = maker.map(String::from).or_else(|| offers.first().map(|o| o.maker.clone()).filter(|m| !m.is_empty())).or_else(|| known(&Some(mpn.clone())));
    let mut again: Vec<&str> = Vec::new();
    for seller in SELLERS {
        if offers.iter().any(|o| o.seller == *seller) || link.seller.as_deref() == Some(*seller) {
            continue;
        }
        match offer(seller, None, Some(&mpn), maker_of.as_deref(), false) {
            Ok(Some(o)) => {
                said.push((seller.to_string(), format!("{} {} in stock", o.code, o.stock)));
                // The number given was the seller's own code: the part goes by its maker's number.
                if o.code.eq_ignore_ascii_case(&mpn) && !o.mpn.is_empty() {
                    mpn = o.mpn.clone();
                }
                offers.push(o);
            }
            Ok(None) => said.push((seller.to_string(), "not found".into())),
            // Asked once more below, when another seller has named the maker.
            Err(e) if e.starts_with(SEVERAL) && maker_of.is_none() => again.push(seller),
            Err(e) => said.push((seller.to_string(), e)),
        }
    }
    if maker_of.is_none() {
        maker_of = offers.iter().map(|o| o.maker.clone()).find(|m| !m.is_empty());
    }
    if let (false, Some(m)) = (again.is_empty(), &maker_of) {
        said.push(("note".into(), format!("several makers have a part of this number: taken as {m}'s, --maker says another")));
    }
    for seller in again {
        match offer(seller, None, Some(&mpn), maker_of.as_deref(), false) {
            Ok(Some(o)) => {
                said.push((seller.to_string(), format!("{} {} in stock", o.code, o.stock)));
                offers.push(o);
            }
            Ok(None) => said.push((seller.to_string(), "not found".into())),
            Err(e) => said.push((seller.to_string(), e)),
        }
    }
    if offers.is_empty() && maker_of.is_none() && said.iter().any(|(_, w)| w.starts_with(SEVERAL)) {
        return Err(format!("{mpn}: nothing added. {}", said.iter().map(|(s, w)| format!("{s}: {w}")).collect::<Vec<_>>().join("; ")));
    }
    let codes: Vec<String> = offers.iter().map(|o| o.code.clone()).collect();
    let (existing, copies) = known_as(cat, &mpn, maker_of.as_deref(), &codes)?;
    for p in copies.iter().filter(|_| existing.is_none()) {
        said.push(("catalogue".into(), format!("{} is {}'s part of the same number: this is another part", text(p, "id"), text(p, "maker"))));
    }
    let mut part = existing.clone().unwrap_or_else(|| {
        Json::obj(vec![
            ("id", cat.next_id().into()),
            ("mpn", mpn.as_str().into()),
            ("maker", "".into()),
            ("description", "".into()),
            ("package", "".into()),
            ("category", "".into()),
            ("lifecycle", "".into()),
            ("datasheet", "".into()),
            ("preferred", true.into()),
            ("alternates", Json::Arr(vec![])),
            ("links", Json::Arr(vec![])),
            ("sources", Json::Arr(vec![])),
            ("cad", Json::obj(vec![])),
            ("added", now_iso().into()),
        ])
    });
    // Facts: what is set stays; empty ones are filled from the offers, the maker's own words first.
    let fill = |part: &mut Json, key: &str, val: &str| {
        if text(part, key).is_empty() && !val.is_empty() {
            part.set(key, val.into());
        }
    };
    // A part known by another spelling of the same maker keeps it.
    if let Some(m) = maker.filter(|_| text(&part, "maker").is_empty()) {
        part.set("maker", m.into());
    }
    let mut by_detail: Vec<&Offer> = offers.iter().collect();
    by_detail.sort_by_key(|o| if o.seller == "digikey" { 0 } else { 1 });
    for o in by_detail {
        fill(&mut part, "maker", &o.maker);
        fill(&mut part, "description", &o.description);
        fill(&mut part, "package", &o.package);
        fill(&mut part, "category", &o.category);
        fill(&mut part, "datasheet", &o.datasheet);
    }
    // The part's lifecycle is DigiKey's word when DigiKey has the part; another seller's only
    // when it does not (their words differ, and each is kept with the seller's offer).
    let digikey_has = offers.iter().any(|o| o.seller == "digikey") || part.get("sources").map(|l| l.as_arr()).unwrap_or(&[]).iter().any(|s| text(s, "seller") == "digikey");
    if let Some(o) = offers.iter().find(|o| o.seller == "digikey" && !o.lifecycle.is_empty()).or_else(|| offers.iter().find(|o| !digikey_has && !o.lifecycle.is_empty())) {
        part.set("lifecycle", o.lifecycle.as_str().into());
    }
    if let Some(n) = note {
        part.set("note", n.into());
    }
    if !link.url.is_empty() {
        let mut links: Vec<Json> = part.get("links").map(|l| l.as_arr().to_vec()).unwrap_or_default();
        if !links.iter().any(|l| l.as_str() == Some(link.url.as_str())) {
            links.push(link.url.as_str().into());
        }
        part.set("links", Json::Arr(links));
    }
    let mut sources: Vec<Json> = part.get("sources").map(|l| l.as_arr().to_vec()).unwrap_or_default();
    let id = text(&part, "id");
    for o in &offers {
        let j = o.to_json();
        match sources.iter_mut().find(|s| text(s, "seller") == o.seller && text(s, "code") == o.code) {
            Some(s) => *s = j,
            None => sources.push(j),
        }
    }
    // A seller recognised from the link whose offers cannot be read yet: kept with its code.
    if let (Some(seller), Some(code)) = (&link.seller, &link.code) {
        if !offers.iter().any(|o| &o.seller == seller) && !sources.iter().any(|s| text(s, "seller") == *seller && text(s, "code") == *code) {
            sources.push(Json::obj(vec![("seller", seller.as_str().into()), ("code", code.as_str().into()), ("url", link.url.as_str().into())]));
        }
    }
    part.set("compliance", compliance_of(&sources));
    part.set("sources", Json::Arr(sources));
    cat.save_with_history(&part, &offers.iter().map(history_line).collect::<Vec<_>>())?;
    cat.commit(&format!("{} {}: {}", if existing.is_some() { "Sources for" } else { "Add" }, id, mpn))?;
    Ok(Added { part, existing: existing.is_some(), said })
}

/// Take a seller's offer away from a part: a code that was never this part's (a wrong field on a
/// board, a slip of the hand). The link that led to it goes with it; the lines of the part's
/// history stay as they were written. The part as it is after.
pub fn remove_offer(cat: &Catalog, word: &str, seller: &str, code: &str) -> Result<Json, String> {
    let mut p = cat.one(word)?;
    let sources: Vec<Json> = p.get("sources").map(|l| l.as_arr().to_vec()).unwrap_or_default();
    let is = |s: &Json| text(s, "seller").eq_ignore_ascii_case(seller) && text(s, "code").eq_ignore_ascii_case(code);
    let gone: Vec<&Json> = sources.iter().filter(|s| is(s)).collect();
    if gone.is_empty() {
        let there: Vec<String> = sources.iter().map(|s| format!("{} {}", text(s, "seller"), text(s, "code"))).collect();
        return Err(format!("{} has no offer {seller} {code}{}", text(&p, "id"), if there.is_empty() { String::new() } else { format!(": it has {}", there.join(", ")) }));
    }
    let urls: Vec<String> = gone.iter().map(|s| text(s, "url")).filter(|u| !u.is_empty()).collect();
    let links: Vec<Json> = p.get("links").map(|l| l.as_arr().to_vec()).unwrap_or_default().into_iter().filter(|l| !urls.iter().any(|u| l.as_str() == Some(u.as_str()))).collect();
    p.set("sources", Json::Arr(sources.iter().filter(|s| !is(s)).cloned().collect()));
    p.set("links", Json::Arr(links));
    cat.save(&p)?;
    cat.commit(&format!("Offer taken away from {}: {seller} {code}", text(&p, "id")))?;
    Ok(p)
}

fn id_number(id: &str) -> Option<u32> {
    id.strip_prefix('P').and_then(|n| n.parse::<u32>().ok())
}

/// Take a part out of the catalogue: one that should never have been there (a slip, a part added
/// twice). Refused while anything uses it: a lot on the shelf (even one used up, which is the
/// record of what was bought), a project's need, a line of a product's parts. Its id is not given
/// to another part again, and the catalogue's settings keep what it was and why it went; the
/// lines of its price history stay where they were written. The part as it was.
pub fn remove_part(cat: &Catalog, word: &str, why: Option<&str>) -> Result<Json, String> {
    let p = cat.one(word)?;
    let id = text(&p, "id");
    let mut uses = Vec::new();
    let lots: Vec<String> = cat.stock().iter().filter(|l| text(l, "part") == id).map(|l| text(l, "id")).collect();
    if !lots.is_empty() {
        uses.push(format!("lots {}", lots.join(", ")));
    }
    let needs: Vec<String> = needs_of(cat).0.iter().filter(|n| text(n, "part") == id).map(|n| text(n, "project")).collect();
    if !needs.is_empty() {
        uses.push(format!("needs of {}", needs.join(", ")));
    }
    let products: Vec<String> = crate::products::load(cat).iter().filter(|x| x.get("bom").map(|b| b.as_arr().iter().any(|l| text(l, "part") == id)).unwrap_or(false)).map(|x| text(x, "id")).collect();
    if !products.is_empty() {
        uses.push(format!("the parts of {}", products.join(", ")));
    }
    if !uses.is_empty() {
        return Err(format!("{id} is in use ({}): nothing taken away", uses.join("; ")));
    }
    let mut k = cat.doc("catalogue").unwrap_or_else(|| Json::obj(vec![]));
    let mut gone: Vec<Json> = k.get("removed").map(|r| r.as_arr().to_vec()).unwrap_or_default();
    let mut note = Json::obj(vec![("id", id.as_str().into()), ("mpn", text(&p, "mpn").into()), ("maker", text(&p, "maker").into()), ("at", crate::time::now_iso().into())]);
    if let Some(w) = why.filter(|w| !w.trim().is_empty()) {
        note.set("why", w.trim().into());
    }
    gone.push(note);
    k.set("removed", Json::Arr(gone));
    cat.put_doc("catalogue", &k)?;
    store::remove(&cat.part_file(&id))?;
    cat.commit(&format!("Removed {id}: {}{}", text(&p, "mpn"), why.map(|w| format!(" ({w})")).unwrap_or_default()))?;
    Ok(p)
}

/// A number as letters and digits only: sellers write a maker's number with other spaces and dashes.
pub fn plain(number: &str) -> String {
    number.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_uppercase()
}

/// The maker's number a seller that can be asked has under its code; None for a code it does not
/// have, or a seller whose offers are not read.
pub fn number_of(seller: &str, code: &str) -> Result<Option<String>, String> {
    let seller = if seller == "lcsc" || (seller.is_empty() && c_code(code).is_some()) { "jlcpcb" } else { seller };
    if !SELLERS.contains(&seller) {
        return Err("not a seller that can be asked".into());
    }
    Ok(offer(seller, Some(code), None, None, false)?.map(|o| o.mpn))
}

/// The part's compliance as its sellers say it: DigiKey's word first, then Mouser's, then JLCPCB's.
pub fn compliance_of(sources: &[Json]) -> Json {
    let order = |s: &Json| match text(s, "seller").as_str() {
        "digikey" => 0,
        "mouser" => 1,
        _ => 2,
    };
    let mut by: Vec<&Json> = sources.iter().collect();
    by.sort_by_key(|s| order(s));
    let mut out: Vec<(&str, Json)> = Vec::new();
    for key in ["rohs", "reach", "msl", "eccn", "hts", "origin"] {
        if let Some(v) = by.iter().find_map(|s| s.get("compliance").and_then(|c| c.get(key)).and_then(|v| v.as_str()).filter(|v| !v.is_empty())) {
            out.push((key, v.into()));
        }
    }
    Json::obj(out)
}

/// A notice of a change to the part, as a seller or a maker gave it: kept with the part, newest last.
/// One of DigiKey's notices of change as the catalogue keeps it: `date` is the day the maker
/// gave the notice, read from its number (PCN20230306005) or its words (16/Mar/2023), empty when
/// neither tells; `listed` is DigiKey's PcnChangeDate, the day DigiKey last changed its list.
pub fn pcn_of(n: &Json) -> Json {
    let what = text(n, "PcnDescription");
    let link = text(n, "PcnLink");
    Json::obj(vec![
        ("date", pcn_issued(&what, &link).unwrap_or_default().into()),
        ("listed", text(n, "PcnChangeDate").get(..10).unwrap_or("").into()),
        ("type", text(n, "PcnType").into()),
        ("what", what.into()),
        ("link", link.into()),
    ])
}

/// How a notice of change is told: by the maker's date when known, else by DigiKey's.
pub fn pcn_words(n: &Json) -> String {
    let (date, listed) = (text(n, "date"), text(n, "listed"));
    let when = if !date.is_empty() { format!("of {date}") } else if !listed.is_empty() { format!("listed by DigiKey {listed}") } else { String::new() };
    format!("{} {when}: {}", text(n, "type"), text(n, "what")).replace("  ", " ")
}

/// The day a maker gave a notice of change: "PCN" and eight digits in its address or name
/// (yyyymmdd), else a day written d/Mon/yyyy in its words.
pub fn pcn_issued(what: &str, link: &str) -> Option<String> {
    let valid = |y: u32, m: u32, d: u32| (1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d);
    for s in [link, what] {
        let up = s.to_uppercase();
        let mut from = 0;
        while let Some(i) = up[from..].find("PCN") {
            let at = from + i + 3;
            let digits: String = up[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 8 {
                let (y, m, d) = (digits[..4].parse().ok()?, digits[4..6].parse().ok()?, digits[6..8].parse().ok()?);
                if valid(y, m, d) {
                    return Some(format!("{y:04}-{m:02}-{d:02}"));
                }
            }
            from = at;
        }
    }
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    for word in what.split(|c: char| c.is_whitespace() || c == ',' || c == '(' || c == ')') {
        let parts: Vec<&str> = word.split('/').collect();
        if parts.len() != 3 {
            continue;
        }
        let m = MONTHS.iter().position(|m| parts[1].to_lowercase().starts_with(m)).map(|i| i as u32 + 1);
        if let (Ok(d), Some(m), Ok(y)) = (parts[0].parse::<u32>(), m, parts[2].parse::<u32>()) {
            if valid(y, m, d) {
                return Some(format!("{y:04}-{m:02}-{d:02}"));
            }
        }
    }
    None
}

pub fn note_notice(part: &mut Json, seller: &str, kind: &str, what: &str, link: &str) {
    let mut all: Vec<Json> = part.get("notices").map(|n| n.as_arr().to_vec()).unwrap_or_default();
    if all.iter().any(|n| text(n, "kind") == kind && text(n, "what") == what) {
        return;
    }
    let mut n = Json::obj(vec![("at", now_iso().into()), ("seller", seller.into()), ("kind", kind.into()), ("what", what.into())]);
    if !link.is_empty() {
        n.set("link", link.into());
    }
    all.push(n);
    let skip = all.len().saturating_sub(100);
    part.set("notices", Json::Arr(all.into_iter().skip(skip).collect()));
}

/// Keep what the user read in the maker's papers: the year the part came out, the RoHS exemptions it
/// is made under, whether it contains PFAS, and where it was read. What is not given stays.
pub fn declare(cat: &Catalog, word: &str, introduced: Option<f64>, exemptions: Option<&[String]>, pfas: Option<&str>, declaration: Option<&str>) -> Result<Json, String> {
    let mut p = cat.one(word)?;
    let mut d = p.get("declared").cloned().unwrap_or_else(|| Json::obj(vec![]));
    if let Some(y) = introduced {
        if !(1950.0..=2100.0).contains(&y) {
            return Err("--introduced takes the year the part came out, as 2017".into());
        }
        d.set("introduced", y.into());
    }
    if let Some(e) = exemptions {
        d.set("rohs_exemptions", Json::Arr(e.iter().map(|x| x.as_str().into()).collect()));
    }
    if let Some(v) = pfas {
        d.set("pfas", v.into());
    }
    if let Some(u) = declaration {
        d.set("declaration", u.into());
    }
    d.set("checked", now_iso().get(..10).unwrap_or("").into());
    p.set("declared", d);
    cat.save(&p)?;
    cat.commit(&format!("Declared {}: {}", text(&p, "id"), text(&p, "mpn")))?;
    Ok(p)
}

/// What changed in a seller's word of the part's compliance and life between two answers: each a
/// notice (kind, what).
pub fn notices_between(seller: &str, old: &Json, new: &Json) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    for (key, name) in [("rohs", "RoHS"), ("reach", "REACH")] {
        let (a, b) = (old.get("compliance").and_then(|c| c.get(key)).and_then(|v| v.as_str()).unwrap_or(""), new.get("compliance").and_then(|c| c.get(key)).and_then(|v| v.as_str()).unwrap_or(""));
        if !a.is_empty() && !b.is_empty() && a != b {
            out.push(("compliance", format!("{seller}: {name} {a} -> {b}")));
        }
    }
    let r = text(new, "replacement");
    if !r.is_empty() && r != text(old, "replacement") {
        out.push(("replacement", format!("{seller} suggests {r} in its place")));
    }
    let had: Vec<String> = old.get("signals").map(|l| l.as_arr().iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    for sig in new.get("signals").map(|l| l.as_arr()).unwrap_or(&[]).iter().filter_map(|x| x.as_str()) {
        if !had.iter().any(|h| h == sig) {
            out.push(("life", format!("{seller}: {sig}")));
        }
    }
    out
}

fn history_line(o: &Offer) -> Json {
    let mut j = Json::obj(vec![
        ("at", now_iso().into()),
        ("seller", o.seller.as_str().into()),
        ("code", o.code.as_str().into()),
        ("stock", o.stock.into()),
        ("currency", o.currency.as_str().into()),
        ("breaks", Json::Arr(o.breaks.iter().map(|b| Json::Arr(vec![b.0.into(), b.1.into()])).collect())),
    ]);
    if o.lead_days > 0.0 {
        j.set("lead_days", o.lead_days.into());
    }
    if !o.lifecycle.is_empty() {
        j.set("lifecycle", o.lifecycle.as_str().into());
    }
    j
}

/// A change a refresh found.
pub struct Change {
    pub id: String,
    pub seller: String,
    pub code: String,
    pub what: String,
}

/// Ask every seller again for the parts named (all when none) and record what changed. Sellers
/// whose offers cannot be read yet are left as they are. When no part is named, a seller with a
/// daily quota is asked only about the parts of active products (all parts in a catalogue without
/// products): the quota is for the boards being made, not for everything on the shelf. With `all_sellers` the sellers a part has
/// no offer from are asked too, by the maker's number: a part known from one seller gets the
/// other's code.
pub fn refresh(cat: &Catalog, only: &[String], all_sellers: bool, mut say: impl FnMut(&str)) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    if let Some(day) = crate::money::keep_fresh(cat) {
        say(&format!("rates      the ECB's of {day}"));
    }
    let active = if only.is_empty() { crate::products::active_parts(cat) } else { None };
    let spared = |seller: &str, id: &str| has_quota(seller) && active.as_ref().is_some_and(|a| !a.contains(id));
    let mut not_asked: Vec<(String, usize)> = Vec::new();
    let mut spare = |seller: &str| match not_asked.iter_mut().find(|(s, _)| s == seller) {
        Some((_, n)) => *n += 1,
        None => not_asked.push((seller.to_string(), 1)),
    };
    for part in cat.parts() {
        let id = text(&part, "id");
        if !only.is_empty() && !only.iter().any(|w| cat.all_of(w).iter().any(|p| text(p, "id") == id)) {
            continue;
        }
        // Asking every seller takes long: the part is read again when its turn comes, so that what
        // another session wrote meanwhile is not written over.
        let mut part = cat.get(&id).unwrap_or(part);
        let (mut lines, mut found) = (Vec::new(), Vec::new());
        let mut notices: Vec<(String, &'static str, String)> = Vec::new();
        let (mpn, maker) = (text(&part, "mpn"), text(&part, "maker"));
        let mut sources: Vec<Json> = part.get("sources").map(|l| l.as_arr().to_vec()).unwrap_or_default();
        let digikey_has = sources.iter().any(|s| text(s, "seller") == "digikey");
        for s in sources.iter_mut() {
            let seller = text(s, "seller");
            if !SELLERS.contains(&seller.as_str()) {
                continue;
            }
            if spared(&seller, &id) {
                spare(&seller);
                continue;
            }
            let code = text(s, "code");
            let o = match offer(&seller, Some(&code).filter(|c| !c.is_empty()).map(|c| c.as_str()), Some(&mpn), Some(&maker).filter(|m| !m.is_empty()).map(|m| m.as_str()), true) {
                Ok(Some(o)) => o,
                Ok(None) => {
                    say(&format!("{id} {seller} {code}: not found any more"));
                    continue;
                }
                Err(e) => {
                    say(&format!("{id} {seller}: {e}"));
                    continue;
                }
            };
            if makers::differ(&o.maker, &maker) {
                say(&format!("{id} {seller}: {}; sourcecraft offer {id} {seller} {} --remove takes it away", others(&o, &maker), o.code));
            }
            let old_stock = num(s, "stock");
            let old_breaks = s.get("breaks").cloned().unwrap_or(Json::Arr(vec![]));
            let new = o.to_json();
            let mut what = Vec::new();
            if old_stock != o.stock {
                what.push(format!("stock {old_stock} -> {}", o.stock));
            }
            if text(s, "last_buy") != o.last_buy && !o.last_buy.is_empty() {
                what.push(format!("last-time buy {}", o.last_buy));
            }
            if Some(&old_breaks) != new.get("breaks") {
                let p1 = |b: &Json| b.as_arr().first().and_then(|x| x.as_arr().get(1)).and_then(|v| v.as_f64());
                what.push(format!("price {} -> {} {}", p1(&old_breaks).map(|v| format!("{v}")).unwrap_or("?".into()), o.price_at(1.0).map(|v| format!("{v}")).unwrap_or("?".into()), o.currency));
            }
            // The seller's own word of the part, when it changes or is a warning seen the first time.
            let said = text(s, "lifecycle");
            if !o.lifecycle.is_empty() && o.lifecycle != said && seller != "digikey" && (!said.is_empty() || crate::preferred::life_level(&o.lifecycle).is_some()) {
                what.push(if said.is_empty() { format!("{seller} says {}", o.lifecycle) } else { format!("{seller} says {said} -> {}", o.lifecycle) });
            }
            // A change in what the seller says of the part's compliance and life is a notice.
            for (kind, said) in notices_between(&seller, s, &new) {
                what.push(said.clone());
                notices.push((seller.clone(), kind, said));
            }
            // Every answer is a line of the history, changed or not: the stock and the price over
            // time are drawn, and their slopes read, from what was seen each time.
            lines.push(history_line(&o));
            if !what.is_empty() {
                found.push(Change { id: id.clone(), seller: seller.clone(), code: o.code.clone(), what: what.join(", ") });
            }
            *s = new;
            // The part's lifecycle is DigiKey's word when DigiKey has the part.
            if !o.lifecycle.is_empty() && o.lifecycle != text(&part, "lifecycle") && (seller == "digikey" || !digikey_has) {
                if !text(&part, "lifecycle").is_empty() {
                    let said = format!("{} -> {}", text(&part, "lifecycle"), o.lifecycle);
                    notices.push((seller.clone(), "lifecycle", said.clone()));
                    found.push(Change { id: id.clone(), seller: seller.clone(), code: o.code.clone(), what: said });
                }
                part.set("lifecycle", o.lifecycle.as_str().into());
            }
        }
        // The sellers the part has no offer from yet. JLCPCB and LCSC share their codes.
        let has = |sources: &[Json], seller: &str| sources.iter().any(|s| text(s, "seller") == seller || (seller == "jlcpcb" && text(s, "seller") == "lcsc"));
        for seller in SELLERS.iter().filter(|_| all_sellers && !mpn.is_empty()) {
            if has(&sources, seller) {
                continue;
            }
            if spared(seller, &id) {
                spare(seller);
                continue;
            }
            match offer(seller, None, Some(&mpn), Some(&maker).filter(|m| !m.is_empty()).map(|m| m.as_str()), true) {
                Ok(Some(o)) => {
                    lines.push(history_line(&o));
                    found.push(Change { id: id.clone(), seller: seller.to_string(), code: o.code.clone(), what: format!("new offer, {} in stock", o.stock) });
                    sources.push(o.to_json());
                }
                Ok(None) => say(&format!("{id} {seller}: {mpn} not found")),
                Err(e) => say(&format!("{id} {seller}: {e}")),
            }
        }
        // DigiKey's notices of change (PCN, discontinuance), for a user signed in to read them:
        // the parts of active products, or those named, once a week at most.
        let dk = sources.iter().find(|s| text(s, "seller") == "digikey").map(|s| text(s, "code")).filter(|c| !c.is_empty());
        if let Some(code) = dk.filter(|_| sellers::digikey_signed_in() && (!only.is_empty() || active.as_ref().is_none_or(|a| a.contains(&id)))) {
            match sellers::digikey_pcns(&code) {
                Ok(Some(list)) => {
                    let old: Vec<String> = part.get("pcns").map(|l| l.as_arr().iter().map(|p| text(p, "link")).collect()).unwrap_or_default();
                    let now: Vec<Json> = list.iter().map(pcn_of).collect();
                    // Before, an old notice was told as news by DigiKey's date: such are taken away.
                    let stale = |n: &Json| {
                        text(n, "kind") == "pcn"
                            && now.iter().any(|p| {
                                text(p, "link") == text(n, "link")
                                    && crate::time::days_of(&text(p, "date")).zip(crate::time::days_of(text(n, "at").get(..10).unwrap_or(""))).is_some_and(|(given, told)| (told - given) as f64 > crate::settings::watch("pcn_news_days"))
                            })
                    };
                    if let Some(all) = part.get("notices").map(|l| l.as_arr().to_vec()) {
                        if all.iter().any(stale) {
                            part.set("notices", Json::Arr(all.into_iter().filter(|n| !stale(n)).collect()));
                        }
                    }
                    for n in now.iter().filter(|n| !old.contains(&text(n, "link"))) {
                        let said = pcn_words(n);
                        // The first reading takes the old notices in as they are; the last three months' are news,
                        // by the maker's own date (DigiKey's date is when DigiKey last touched its list).
                        let day = if text(n, "date").is_empty() { text(n, "listed") } else { text(n, "date") };
                        let recent = crate::time::days_until(&day).is_some_and(|d| d as f64 >= -crate::settings::watch("pcn_news_days"));
                        if part.get("pcns").is_some() || recent {
                            found.push(Change { id: id.clone(), seller: "digikey".into(), code: code.clone(), what: said.clone() });
                            note_notice(&mut part, "digikey", "pcn", &said, &text(n, "link"));
                        }
                    }
                    part.set("pcns", Json::Arr(now));
                }
                Ok(None) => {}
                Err(e) => say(&format!("{id} digikey notices: {e}")),
            }
        }
        part.set("compliance", compliance_of(&sources));
        part.set("sources", Json::Arr(sources));
        for (seller, kind, what) in &notices {
            note_notice(&mut part, seller, kind, what, "");
        }
        // A part another session changed in these seconds is left for the next time; the rest go on.
        match cat.save(&part) {
            Ok(()) => {}
            Err(e) if e.contains("another session") => {
                say(&format!("{id}: {e}"));
                continue;
            }
            Err(e) => return Err(e),
        }
        for l in &lines {
            cat.note_history(&id, l)?;
        }
        changes.extend(found);
    }
    for (seller, n) in &not_asked {
        say(&format!("{seller}: {n} parts not asked, they are in no active product and {seller} takes a limited number of questions a day (sourcecraft refresh PART.. asks any part)"));
    }
    crate::products::note_costs(cat)?;
    cat.commit(&format!("Refresh: {} changes", changes.len()))?;
    Ok(changes)
}

/// What taking lots in did.
#[derive(Debug, Default)]
pub struct Imported {
    pub taken: usize,
    /// Lots there already by their reference, brought up to date (left, place, price, note).
    pub updated: usize,
    pub skipped: usize,
    pub new_parts: usize,
}

/// Lots taken in from a file: `{ "lots": [ { ref, mpn, maker, description, package, datasheet,
/// lifecycle, url, seller, code, qty, left, place, price, currency, date, order, invoice, note,
/// owner } ] }`. `ref` is the lot's name in the record it comes from: a lot with a reference
/// already in the stock is brought up to date instead of added, so the same file can be taken in
/// again while the other record is still kept. Without a reference, a lot with the same seller,
/// order and code as one there is skipped. A lot whose part is not in the catalogue makes a part
/// (not preferred, without offers until refreshed); a seller's code new to a known part is added
/// to its sources.
pub fn import_lots(cat: &Catalog, file: &Path) -> Result<Imported, String> {
    let j = Json::parse(&std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?)?;
    let mut lots = cat.stock();
    let mut parts = cat.parts();
    let mut changed: Vec<usize> = Vec::new();
    let mut r = Imported::default();
    for l in j.get("lots").map(|l| l.as_arr()).unwrap_or(&[]) {
        let (code, seller, rf) = (text(l, "code"), text(l, "seller"), text(l, "ref"));
        if text(l, "mpn").is_empty() && code.is_empty() {
            r.skipped += 1;
            continue;
        }
        let pi = part_for(&mut parts, l, &mut changed, &mut r.new_parts, cat.retired());
        let id = text(&parts[pi], "id");
        let qty = l.get("qty").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let left = l.get("left").and_then(|v| v.as_f64()).unwrap_or(qty);
        if !rf.is_empty() {
            if let Some(x) = lots.iter_mut().find(|x| text(x, "ref") == rf) {
                let mut fresh = lot(&[], &id, qty, left, l);
                fresh.set("id", text(x, "id").into());
                if *x != fresh {
                    *x = fresh;
                    r.updated += 1;
                }
                continue;
            }
        } else {
            let key = (seller.clone(), text(l, "order"), code.clone());
            if !key.1.is_empty() && lots.iter().any(|x| (text(x, "seller"), text(x, "order"), text(x, "code")) == key) {
                r.skipped += 1;
                continue;
            }
        }
        let new = lot(&lots, &id, qty, left, l);
        lots.push(new);
        r.taken += 1;
    }
    changed.sort();
    changed.dedup();
    for i in changed {
        cat.save(&parts[i])?;
    }
    cat.write_stock(&lots)?;
    let name = file.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    cat.commit(&format!("Lots from {name}: {} new, {} brought up to date, {} new parts", r.taken, r.updated, r.new_parts))?;
    Ok(r)
}

/// A new lot, numbered after the ones there are.
pub fn lot(lots: &[Json], part: &str, qty: f64, left: f64, from: &Json) -> Json {
    let n = lots.iter().filter_map(|l| text(l, "id").strip_prefix('L').and_then(|n| n.parse::<u32>().ok())).max().unwrap_or(0);
    let mut j = Json::obj(vec![("id", format!("L{:04}", n + 1).into()), ("part", part.into()), ("qty", qty.into()), ("left", left.into())]);
    for k in ["ref", "place", "seller", "code", "order", "invoice", "currency", "date", "note", "owner"] {
        let v = text(from, k);
        if !v.is_empty() {
            j.set(k, v.into());
        }
    }
    if let Some(p) = from.get("price").and_then(|v| v.as_f64()) {
        j.set("price", p.into());
    }
    match text(&j, "date") {
        d if d.is_empty() => j.set("date", now_iso()[..10].into()),
        d if d.len() > 10 => j.set("date", d[..10].into()),
        _ => {}
    }
    j
}

/// Take pieces off the shelf, oldest lot first. Returns how many were taken.
pub fn take(lots: &mut [Json], part: &str, mut qty: f64) -> f64 {
    let want = qty;
    for l in lots.iter_mut().filter(|l| text(l, "part") == part) {
        let left = num(l, "left");
        let t = left.min(qty);
        if t > 0.0 {
            l.set("left", (left - t).into());
            qty -= t;
        }
    }
    want - qty
}

/// The cheapest offer for this many pieces among those in stock, by seller.
pub fn best(part: &Json, qty: f64) -> Option<(String, String, f64, String)> {
    part.get("sources")
        .map(|s| s.as_arr())
        .unwrap_or(&[])
        .iter()
        .filter(|s| num(s, "stock") >= qty)
        // Another maker's part of the number is not this part at any price.
        .filter(|s| !makers::differ(&text(s, "maker"), &text(part, "maker")))
        .filter_map(|s| {
            let mut breaks: Vec<(f64, f64)> = s.get("breaks").map(|b| b.as_arr()).unwrap_or(&[]).iter().filter_map(|b| Some((b.as_arr().first()?.as_f64()?, b.as_arr().get(1)?.as_f64()?))).collect();
            breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
            let p = breaks.iter().rfind(|b| b.0 <= qty.max(1.0)).or(breaks.first())?.1;
            Some((text(s, "seller"), text(s, "code"), p, text(s, "currency")))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// The part a record names by its maker's number or seller's code: found among `parts`, or made
/// (not preferred) and pushed to them. A seller's code new to a known part becomes one more source,
/// and an offer the record carries (`offer`: breaks, stock, seen) is kept on that source when the
/// part has none newer. Indices of parts to save go to `changed`.
pub fn part_for(parts: &mut Vec<Json>, l: &Json, changed: &mut Vec<usize>, made: &mut usize, retired: u32) -> usize {
    let (mpn, code, seller) = (text(l, "mpn"), text(l, "code"), text(l, "seller"));
    // A number may be several makers' part: the one with the record's code first, and never one of
    // another maker than the record names.
    let maker = text(l, "maker");
    let has = |p: &Json, w: &str| !w.is_empty() && numbers(p).iter().any(|n| n.eq_ignore_ascii_case(w));
    let find = |parts: &[Json], w: &str| {
        let ours = |p: &Json| has(p, w) && !makers::differ(&text(p, "maker"), &maker);
        parts.iter().position(|p| ours(p) && has(p, &code)).or_else(|| parts.iter().position(ours))
    };
    let i = match find(parts, &mpn).or_else(|| find(parts, &code)) {
        Some(i) => {
            let p = &mut parts[i];
            if !code.is_empty() && !seller.is_empty() && !numbers(p).iter().any(|n| n.eq_ignore_ascii_case(&code)) {
                let mut sources: Vec<Json> = p.get("sources").map(|s| s.as_arr().to_vec()).unwrap_or_default();
                sources.push(Json::obj(vec![("seller", seller.as_str().into()), ("code", code.as_str().into())]));
                p.set("sources", Json::Arr(sources));
                changed.push(i);
            }
            if text(p, "mpn").is_empty() && !mpn.is_empty() {
                p.set("mpn", mpn.as_str().into());
                changed.push(i);
            }
            i
        }
        None => {
            let n = parts.iter().filter_map(|p| id_number(&text(p, "id"))).max().unwrap_or(0).max(retired);
            let mut sources = Vec::new();
            if !code.is_empty() && !seller.is_empty() {
                sources.push(Json::obj(vec![("seller", seller.as_str().into()), ("code", code.as_str().into())]));
            }
            let url = text(l, "url");
            parts.push(Json::obj(vec![
                ("id", format!("P{:04}", n + 1).into()),
                ("mpn", mpn.as_str().into()),
                ("maker", text(l, "maker").into()),
                ("description", text(l, "description").into()),
                ("package", text(l, "package").into()),
                ("category", "".into()),
                ("lifecycle", text(l, "lifecycle").into()),
                ("datasheet", text(l, "datasheet").into()),
                ("preferred", false.into()),
                ("alternates", Json::Arr(vec![])),
                ("links", Json::Arr(if url.is_empty() { vec![] } else { vec![url.into()] })),
                ("sources", Json::Arr(sources)),
                ("cad", Json::obj(vec![])),
                ("added", now_iso().into()),
            ]));
            *made += 1;
            changed.push(parts.len() - 1);
            parts.len() - 1
        }
    };
    if let Some(o) = l.get("offer") {
        let p = &mut parts[i];
        let mut sources: Vec<Json> = p.get("sources").map(|s| s.as_arr().to_vec()).unwrap_or_default();
        if let Some(s) = sources.iter_mut().find(|s| text(s, "seller") == text(o, "seller") && text(s, "code") == text(o, "code")) {
            if text(s, "seen") < text(o, "seen") {
                let mut n = o.clone();
                if text(&n, "url").is_empty() {
                    n.set("url", text(s, "url").into());
                }
                *s = n;
                p.set("sources", Json::Arr(sources));
                changed.push(i);
            }
        }
    }
    i
}

/// What taking needs in did.
#[derive(Debug, Default)]
pub struct NeedsImported {
    pub needs: usize,
    pub updated: usize,
    pub orders: usize,
    pub new_parts: usize,
}

pub fn needs_of(cat: &Catalog) -> (Vec<Json>, Vec<Json>) {
    let j = cat.doc("needs");
    let get = |k: &str| j.as_ref().and_then(|j| j.get(k)).map(|l| l.as_arr().to_vec()).unwrap_or_default();
    (get("needs"), get("orders"))
}

pub fn write_needs(cat: &Catalog, needs: &[Json], orders: &[Json]) -> Result<(), String> {
    cat.put_doc("needs", &Json::obj(vec![("needs", Json::Arr(needs.to_vec())), ("orders", Json::Arr(orders.to_vec()))]))
}

fn next(list: &[Json], prefix: char) -> String {
    let n = list.iter().filter_map(|l| text(l, "id").strip_prefix(prefix).and_then(|n| n.parse::<u32>().ok())).max().unwrap_or(0);
    format!("{prefix}{:04}", n + 1)
}

/// A need: so many of a part (or of something described, not yet a part) for a project.
pub fn need(project: &str, part: &str, qty: f64, from: &Json) -> Json {
    let mut j = Json::obj(vec![("project", project.into()), ("part", part.into()), ("qty", qty.into())]);
    for k in ["ref", "description", "note", "order", "added"] {
        let v = text(from, k);
        if !v.is_empty() {
            j.set(k, v.into());
        }
    }
    if text(&j, "added").is_empty() {
        j.set("added", now_iso().into());
    }
    j
}

/// Needs and orders from a file: `{ "orders": [ { ref, seller, number, state, created, ordered,
/// received, note } ], "needs": [ { ref, project, qty, mpn, code, seller, maker, description, url,
/// datasheet, lifecycle, offer, order (the order's ref), note, added } ] }`. As with lots, a known
/// `ref` is brought up to date. A need without a maker's number or code stays a description.
pub fn import_needs(cat: &Catalog, file: &Path) -> Result<NeedsImported, String> {
    let j = Json::parse(&std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?)?;
    let (mut needs, mut orders) = needs_of(cat);
    let mut parts = cat.parts();
    let mut changed = Vec::new();
    let mut r = NeedsImported::default();
    for o in j.get("orders").map(|l| l.as_arr()).unwrap_or(&[]) {
        let rf = text(o, "ref");
        let mut n = Json::obj(vec![]);
        for k in ["ref", "seller", "number", "state", "created", "ordered", "received", "note"] {
            let v = text(o, k);
            if !v.is_empty() {
                n.set(k, v.into());
            }
        }
        match orders.iter_mut().find(|x| !rf.is_empty() && text(x, "ref") == rf) {
            Some(x) => {
                let mut keep = Json::obj(vec![("id", text(x, "id").into())]);
                if let Json::Obj(kv) = &n {
                    for (k, v) in kv {
                        keep.set(k, v.clone());
                    }
                }
                *x = keep;
            }
            None => {
                let mut keep = Json::obj(vec![("id", next(&orders, 'O').into())]);
                if let Json::Obj(kv) = &n {
                    for (k, v) in kv {
                        keep.set(k, v.clone());
                    }
                }
                orders.push(keep);
                r.orders += 1;
            }
        }
    }
    for l in j.get("needs").map(|l| l.as_arr()).unwrap_or(&[]) {
        let part = if text(l, "mpn").is_empty() && text(l, "code").is_empty() {
            String::new()
        } else {
            let i = part_for(&mut parts, l, &mut changed, &mut r.new_parts, cat.retired());
            text(&parts[i], "id")
        };
        let mut from = l.clone();
        let oref = text(l, "order");
        from.set("order", orders.iter().find(|o| !oref.is_empty() && text(o, "ref") == oref).map(|o| text(o, "id")).unwrap_or_default().into());
        if !part.is_empty() {
            from.set("description", "".into());
        }
        let rf = text(l, "ref");
        let at = needs.iter().position(|x| !rf.is_empty() && text(x, "ref") == rf);
        if let Some(i) = at {
            from.set("added", text(&needs[i], "added").into());
        }
        let n = need(&text(l, "project"), &part, l.get("qty").and_then(|v| v.as_f64()).unwrap_or(1.0), &from);
        let mut keep = Json::obj(vec![("id", at.map(|i| text(&needs[i], "id")).unwrap_or_else(|| next(&needs, 'N')).into())]);
        if let Json::Obj(kv) = &n {
            for (k, v) in kv {
                keep.set(k, v.clone());
            }
        }
        match at {
            Some(i) if needs[i] != keep => {
                needs[i] = keep;
                r.updated += 1;
            }
            Some(_) => {}
            None => {
                needs.push(keep);
                r.needs += 1;
            }
        }
    }
    changed.sort();
    changed.dedup();
    for i in changed {
        cat.save(&parts[i])?;
    }
    write_needs(cat, &needs, &orders)?;
    let name = file.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    cat.commit(&format!("Needs from {name}: {} new, {} brought up to date, {} orders, {} new parts", r.needs, r.updated, r.orders, r.new_parts))?;
    Ok(r)
}

/// A new need, numbered after the ones there are.
pub fn add_need(cat: &Catalog, project: &str, what: &str, qty: f64, note: Option<&str>) -> Result<Json, String> {
    let (mut needs, orders) = needs_of(cat);
    let part = cat.find(what);
    let mut from = Json::obj(vec![]);
    if part.is_none() {
        from.set("description", what.into());
    }
    if let Some(n) = note {
        from.set("note", n.into());
    }
    let n = need(project, &part.as_ref().map(|p| text(p, "id")).unwrap_or_default(), qty, &from);
    let mut keep = Json::obj(vec![("id", next(&needs, 'N').into())]);
    if let Json::Obj(kv) = &n {
        for (k, v) in kv {
            keep.set(k, v.clone());
        }
    }
    needs.push(keep.clone());
    write_needs(cat, &needs, &orders)?;
    cat.commit(&format!("Need {} for {project}: {qty} x {what}", text(&keep, "id")))?;
    Ok(keep)
}

#[cfg(test)]
mod pcn_tests {
    use super::*;

    #[test]
    fn a_notice_of_change_is_dated_by_the_maker_not_by_digikey() {
        let link = "https://mm.digikey.com/Volume0/opasdata/d220001/medias/docus/4913/PCN20230306005.0.pdf";
        assert_eq!(pcn_issued("Mult Dev Marking Chgs 16/Mar/2023", link).as_deref(), Some("2023-03-06"));
        assert_eq!(pcn_issued("ADS1220 Datasheet Update 23/Feb/2015", "https://x/docus/2119/notice.pdf").as_deref(), Some("2015-02-23"));
        assert_eq!(pcn_issued("Assembly site added", "https://x/a.pdf"), None);
        let raw = Json::obj(vec![("PcnChangeDate", "2026-12-10T00:00:00".into()), ("PcnType", "PCN Design/Specification".into()), ("PcnDescription", "Mult Dev Marking Chgs 16/Mar/2023".into()), ("PcnLink", link.into())]);
        let n = pcn_of(&raw);
        assert_eq!((text(&n, "date"), text(&n, "listed")), ("2023-03-06".to_string(), "2026-12-10".to_string()));
        assert_eq!(pcn_words(&n), "PCN Design/Specification of 2023-03-06: Mult Dev Marking Chgs 16/Mar/2023");
        let none = pcn_of(&Json::obj(vec![("PcnChangeDate", "2026-12-10".into()), ("PcnType", "PCN Assembly/Origin".into()), ("PcnDescription", "Site added".into())]));
        assert_eq!(pcn_words(&none), "PCN Assembly/Origin listed by DigiKey 2026-12-10: Site added");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_record_goes_to_the_part_of_its_code_or_maker_where_two_makers_have_the_number() {
        let part = |id: &str, maker: &str, code: &str| Json::parse(&format!(r#"{{"id":"{id}","mpn":"REG33","maker":"{maker}","sources":[{{"seller":"jlcpcb","code":"{code}"}}]}}"#)).unwrap();
        let mut parts = vec![part("P0001", "Acme", "C1"), part("P0002", "Copycat", "C2")];
        let (mut changed, mut made) = (Vec::new(), 0);
        let mut at = |l: &str, parts: &mut Vec<Json>| { let i = part_for(parts, &Json::parse(l).unwrap(), &mut changed, &mut made, 0); text(&parts[i], "id") };
        assert_eq!(at(r#"{"mpn":"REG33","seller":"jlcpcb","code":"C2"}"#, &mut parts), "P0002");
        assert_eq!(at(r#"{"mpn":"REG33","maker":"Copycat Ltd"}"#, &mut parts), "P0002");
        assert_eq!(at(r#"{"mpn":"REG33"}"#, &mut parts), "P0001");
        assert_eq!(at(r#"{"mpn":"REG33","maker":"Third"}"#, &mut parts), "P0003");
    }

    #[test]
    fn a_change_in_what_a_seller_says_of_compliance_and_life_is_a_notice() {
        let old = Json::parse(r#"{"seller":"digikey","compliance":{"rohs":"ROHS3 Compliant","reach":"REACH Unaffected"}}"#).unwrap();
        let new = Json::parse(r#"{"seller":"digikey","compliance":{"rohs":"RoHS Compliant by Exemption","reach":"REACH Unaffected"},"signals":["discontinued"],"replacement":"NEW1"}"#).unwrap();
        let n = notices_between("digikey", &old, &new);
        assert_eq!(n.iter().map(|x| x.0).collect::<Vec<_>>(), vec!["compliance", "replacement", "life"], "{n:?}");
        assert!(notices_between("digikey", &new, &new).is_empty());
        let mut p = Json::obj(vec![]);
        note_notice(&mut p, "digikey", "life", "digikey: discontinued", "");
        note_notice(&mut p, "digikey", "life", "digikey: discontinued", "");
        assert_eq!(p.get("notices").map(|l| l.as_arr().len()), Some(1));
        let c = compliance_of(&[Json::parse(r#"{"seller":"jlcpcb","compliance":{"rohs":"RoHS"}}"#).unwrap(), new.clone(), Json::parse(r#"{"seller":"mouser","compliance":{"origin":"Malaysia","rohs":"RoHS Compliant"}}"#).unwrap()]);
        assert_eq!((text(&c, "rohs").as_str(), text(&c, "origin").as_str()), ("RoHS Compliant by Exemption", "Malaysia"));
    }

    use super::*;

    #[test]
    fn a_number_several_makers_share_is_told_apart_by_the_maker() {
        // What a seller's word search answers for a number its look-up by number refused: the
        // original, a copy of the same number, one sold through the marketplace, a longer number.
        let p = |maker: &str, mpn: &str, market: bool| format!(r#"{{"ManufacturerProductNumber":"{mpn}","Manufacturer":{{"Name":"{maker}"}},"ProductVariations":[{{"DigiKeyProductNumber":"X-{maker}-ND","MarketPlace":{market}}}]}}"#);
        let answer = Json::parse(&format!(r#"{{"ExactMatches":[{},{},{}],"Products":[{},{}]}}"#, p("Acme Semiconductor", "GATE00", false), p("Copy Works", "GATE00", false), p("Acme Resale", "GATE00", true), p("Acme Semiconductor", "GATE00", false), p("Acme Semiconductor", "GATE00G4", false))).unwrap();
        let found = sellers::exact_products(&answer, "gate00");
        let names: Vec<String> = found.iter().map(|f| text(f.get("Manufacturer").unwrap(), "Name")).collect();
        assert_eq!(names, ["Acme Semiconductor", "Copy Works"]);
        let name = |m: &str| of_maker(&found, m).map(|f| text(f.get("Manufacturer").unwrap(), "Name"));
        assert_eq!(name("ACME"), Some("Acme Semiconductor".into()));
        assert_eq!(name("Copy Works"), Some("Copy Works".into()));
        assert_eq!((name(""), name("Other")), (None, None));
        // Only the marketplace has it: that is what there is.
        let only = Json::parse(&format!(r#"{{"Products":[{}]}}"#, p("Acme Resale", "GATE00", true))).unwrap();
        assert_eq!(sellers::exact_products(&only, "GATE00").len(), 1);
    }

    #[test]
    fn mouser_tells_its_own_product_from_the_ones_it_only_knows() {
        // A made-up answer in the shape of Mouser's search by part number.
        let part = |maker: &str, mpn: &str, code: &str, stock: &str, extra: &str| format!(r#"{{"Manufacturer":"{maker}","ManufacturerPartNumber":"{mpn}","MouserPartNumber":"{code}","AvailabilityInStock":{stock},"Min":"1","LeadTime":"84 Days","Category":"Gates","Description":"Gates made-up gate","ProductDetailUrl":"https://www.mouser.com/ProductDetail/x"{extra}}}"#);
        let prices = r#","PriceBreaks":[{"Quantity":10,"Price":"0,147 €","Currency":"EUR"},{"Quantity":1,"Price":"0,329 €","RawPrice":0.329,"Currency":"EUR"}],"ProductAttributes":[{"AttributeName":"Packaging","AttributeValue":"Reel"},{"AttributeName":"Packaging","AttributeValue":"Cut Tape"},{"AttributeName":"Standard Pack Qty","AttributeValue":"3000"}]"#;
        let answer = Json::parse(&format!(
            r#"{{"Errors":[],"SearchResults":{{"NumberOfResult":4,"Parts":[{},{},{},{}]}}}}"#,
            part("Acme Semi", "GATE00", "999-GATE00", r#""1200""#, prices),
            part("Other Works", "GATE00", "N/A", "null", ""),
            part("Acme Semi", "GATE00TR", "999-GATE00TR", r#""0""#, r#","LifecycleStatus":"Obsolete""#),
            part("Third Fab", "GATE00", "777-GATE00", r#""5""#, ""),
        ))
        .unwrap();
        // By Mouser's own number: that product, whatever else begins the same.
        let o = mouser_offer(&answer, "999-gate00", None).unwrap().unwrap();
        assert_eq!((o.code.as_str(), o.mpn.as_str(), o.stock, o.lead_days, o.currency.as_str()), ("999-GATE00", "GATE00", 1200.0, 84.0, "EUR"));
        assert_eq!(o.breaks, vec![(1.0, 0.329), (10.0, 0.147)]);
        assert_eq!(o.packaging, "Reel, Cut Tape");
        let old = mouser_offer(&answer, "999-GATE00TR", None).unwrap().unwrap();
        assert_eq!((old.lifecycle.as_str(), old.stock, old.breaks.len()), ("Obsolete", 0.0, 0));
        // By the maker's number: the part's maker decides; two makers' that Mouser sells and no maker named is asked back.
        assert_eq!(mouser_offer(&answer, "GATE00", Some("Acme")).unwrap().unwrap().code, "999-GATE00");
        assert_eq!(mouser_offer(&answer, "GATE00", Some("Third Fab")).unwrap().unwrap().code, "777-GATE00");
        assert!(mouser_offer(&answer, "GATE00", None).unwrap_err().starts_with(SEVERAL));
        // A maker's part Mouser knows but does not sell is not another maker's offer.
        assert!(mouser_offer(&answer, "GATE00", Some("Other Works")).unwrap().is_none());
        assert!(mouser_offer(&answer, "GATE99", None).unwrap().is_none());
        assert_eq!((printed_price("5,27 €"), printed_price("$1,234.50"), printed_price("12")), (Some(5.27), Some(1234.5), Some(12.0)));
        // The seller's word and the lead time are kept with the offer.
        let j = old.to_json();
        assert_eq!((text(&j, "lifecycle").as_str(), num(&j, "lead_days")), ("Obsolete", 84.0));
    }

    #[test]
    fn links() {
        // A number with a slash in it is a number; a host's name without https:// is still a link.
        for n in ["MCP1700T-3302E/TT", "LM2596S-5.0/NOPB", "BSS123"] {
            let l = read_link(n);
            assert_eq!((l.mpn.as_deref(), l.seller.is_none(), l.url.is_empty()), (Some(n), true, true), "{n}");
        }
        assert_eq!(read_link("www.digikey.fi/en/products/detail/murata-electronics/GRM155R71C104KA88D/587751").seller.as_deref(), Some("digikey"));
        let l = read_link("https://www.digikey.fi/en/products/detail/murata-electronics/GRM155R71C104KA88D/587751");
        assert_eq!((l.seller.as_deref(), l.mpn.as_deref(), l.code.as_deref()), (Some("digikey"), Some("GRM155R71C104KA88D"), None));
        let l = read_link("https://www.mouser.fi/ProductDetail/STMicroelectronics/STM32F072CBT6?qs=abc");
        assert_eq!((l.seller.as_deref(), l.mpn.as_deref()), (Some("mouser"), Some("STM32F072CBT6")));
        let l = read_link("https://fi.farnell.com/stmicroelectronics/stm32f072cbt6/mcu/dp/2333328");
        assert_eq!((l.seller.as_deref(), l.code.as_deref()), (Some("farnell"), Some("2333328")));
        let l = read_link("https://www.lcsc.com/product-detail/multilayer-ceramic-capacitors-mlcc-smd-smt_samsung-electro-mechanics-cl05b104ko5nnnc_C1525.html");
        assert_eq!((l.seller.as_deref(), l.code.as_deref()), (Some("lcsc"), Some("C1525")));
        let l = read_link("https://jlcpcb.com/partdetail/PANASONIC-ERJ1GNF1500C/C2074059");
        assert_eq!((l.seller.as_deref(), l.code.as_deref()), (Some("jlcpcb"), Some("C2074059")));
        assert_eq!(read_link("c1525").code.as_deref(), Some("C1525"));
        assert_eq!(read_link("TPS62840DLCR").mpn.as_deref(), Some("TPS62840DLCR"));
        let l = read_link("https://www.ti.com/product/TPS62840");
        assert_eq!((l.seller, l.mpn), (None, None));
    }

    #[test]
    fn shelf() {
        let mut lots = vec![lot(&[], "P0001", 10.0, 10.0, &Json::obj(vec![("place", "L03".into())]))];
        lots.push(lot(&lots, "P0001", 5.0, 5.0, &Json::obj(vec![])));
        assert_eq!(text(&lots[1], "id"), "L0002");
        assert_eq!(take(&mut lots, "P0001", 12.0), 12.0);
        assert_eq!((num(&lots[0], "left"), num(&lots[1], "left")), (0.0, 3.0));
        assert_eq!(take(&mut lots, "P0001", 9.0), 3.0);
    }

    #[test]
    fn import_again() {
        let dir = std::env::temp_dir().join(format!("sourcecraft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["parts", "prices"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let cat = Catalog { org: "t".into(), dir: dir.clone() };
        let _ = git(&dir, &["init", "-q"]);
        let _ = git(&dir, &["config", "user.email", "t@t"]);
        let _ = git(&dir, &["config", "user.name", "t"]);
        let f = dir.join("lots.json");
        let one = r#"{"lots":[{"ref":"E1","mpn":"ABC","seller":"digikey","code":"1-ND","qty":10},{"ref":"E2","mpn":"ABC","seller":"digikey","code":"6-ND","qty":5},{"ref":"E3","seller":"digikey","code":"9-ND","qty":1}]}"#;
        std::fs::write(&f, one).unwrap();
        let r = import_lots(&cat, &f).unwrap();
        assert_eq!((r.taken, r.updated, r.new_parts), (3, 0, 2));
        assert_eq!(numbers(&cat.find("ABC").unwrap()).len(), 3);
        std::fs::write(&f, one.replace(r#""qty":10}"#, r#""qty":10,"left":4,"place":"L03"}"#)).unwrap();
        let r = import_lots(&cat, &f).unwrap();
        assert_eq!((r.taken, r.updated, r.new_parts), (0, 1, 0));
        let lots = cat.stock();
        assert_eq!((text(&lots[0], "id"), num(&lots[0], "left"), text(&lots[0], "place")), ("L0001".into(), 4.0, "L03".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_part_taken_away_leaves_its_id_unused_and_one_in_use_stays() {
        let dir = std::env::temp_dir().join(format!("sourcecraft-rm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for sub in ["parts", "prices"] {
            std::fs::create_dir_all(dir.join(sub)).unwrap();
        }
        let cat = Catalog { org: "t".into(), dir: dir.clone() };
        let _ = git(&dir, &["init", "-q"]);
        let _ = git(&dir, &["config", "user.email", "t@t"]);
        let _ = git(&dir, &["config", "user.name", "t"]);
        for (id, mpn) in [("P0001", "ABC"), ("P0002", "Acme ABC"), ("P0003", "XYZ")] {
            cat.save(&Json::obj(vec![("id", id.into()), ("mpn", mpn.into())])).unwrap();
        }
        cat.write_stock(&[lot(&[], "P0001", 10.0, 0.0, &Json::obj(vec![]))]).unwrap();
        assert!(remove_part(&cat, "P0001", None).unwrap_err().contains("lots L0001"));
        assert!(remove_part(&cat, "P0009", None).is_err());
        remove_part(&cat, "P0003", Some("twice")).unwrap();
        remove_part(&cat, "Acme ABC", None).unwrap();
        assert_eq!(cat.parts().len(), 1);
        let k = cat.doc("catalogue").unwrap();
        let gone = k.get("removed").unwrap().as_arr();
        assert_eq!((text(&gone[0], "id"), text(&gone[0], "why"), text(&gone[1], "mpn")), ("P0003".into(), "twice".into(), "Acme ABC".into()));
        assert_eq!(cat.next_id(), "P0004");
        let (mut parts, mut changed, mut made) = (cat.parts(), Vec::new(), 0);
        let i = part_for(&mut parts, &Json::obj(vec![("mpn", "NEW".into())]), &mut changed, &mut made, cat.retired());
        assert_eq!(text(&parts[i], "id"), "P0004");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_change_kept_names_its_catalogue_once_for_the_pages_to_follow() {
        let dir = std::env::temp_dir().join(format!("sourcecraft-chg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("parts")).unwrap();
        let org = format!("chg-{}", std::process::id());
        let cat = Catalog { org: org.clone(), dir: dir.clone() };
        let _ = git(&dir, &["init", "-q"]);
        let _ = git(&dir, &["config", "user.email", "t@t"]);
        let _ = git(&dir, &["config", "user.name", "t"]);
        let mine = |l: Vec<String>| l.iter().filter(|o| **o == org).count();
        cat.commit("nothing").unwrap();
        assert_eq!(mine(take_changed()), 0, "nothing kept, nothing to publish");
        for (id, mpn) in [("P0001", "ABC"), ("P0002", "XYZ")] {
            cat.save(&Json::obj(vec![("id", id.into()), ("mpn", mpn.into())])).unwrap();
            cat.commit(id).unwrap();
        }
        assert_eq!(mine(take_changed()), 1, "two changes, published once");
        assert_eq!(mine(take_changed()), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cheapest() {
        let p = Json::parse(r#"{"sources":[{"seller":"digikey","code":"a","stock":100,"currency":"EUR","breaks":[[1,0.1],[10,0.05]]},{"seller":"jlcpcb","code":"C1","stock":5,"currency":"USD","breaks":[[1,0.01]]}]}"#).unwrap();
        assert_eq!(best(&p, 1.0).map(|b| b.0), Some("jlcpcb".into()));
        assert_eq!(best(&p, 20.0).map(|b| (b.0, b.2)), Some(("digikey".into(), 0.05)));
    }
}
