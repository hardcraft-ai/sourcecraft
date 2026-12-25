// SPDX-License-Identifier: Apache-2.0
//! Board fabs: the factories that make a product's boards and assemble them. A fab is not a seller:
//! a seller (DigiKey, JLCPCB's parts shop) sells parts and is asked about their price and stock; a fab
//! (JLCPCB's board factory) makes boards and is asked what it can make. One company may be both, and
//! is then two entries, one in each list. Nor is a fab the maker of a part (Texas Instruments, ST).
//!
//! What a fab can make is public: the smallest features it makes without extra cost, by layer count,
//! and its catalogue of layer build-ups, each with the thickness, material and dielectric constant of
//! every ply, read from the fab's own pages. It lives in this repository (`fabs/NAME.json` and
//! `fabs/NAME-stackups.json`), so adding a fab means adding two files. PCBCraft reads the same data
//! through [`sources`].

use crate::json::Json;

/// Per fab: its profile and its catalogue of layer build-ups.
const FABS: [(&str, &str, &str); 2] = [
    ("jlcpcb", include_str!("../../fabs/jlcpcb.json"), include_str!("../../fabs/jlcpcb-stackups.json")),
    ("pcbway", include_str!("../../fabs/pcbway.json"), include_str!("../../fabs/pcbway-stackups.json")),
];

pub fn names() -> Vec<&'static str> {
    FABS.iter().map(|f| f.0).collect()
}

/// The fab's profile and its build-ups as they are in the repository, for a reader of its own.
pub fn sources(name: &str) -> Result<(&'static str, &'static str), String> {
    FABS.iter().find(|f| f.0.eq_ignore_ascii_case(name.trim())).map(|f| (f.1, f.2)).ok_or_else(|| format!("no fab '{name}': one of {}", names().join(", ")))
}

pub struct Fab {
    pub id: String,
    pub profile: Json,
    pub stackups: Vec<Json>,
}

/// What a build-up is chosen by; a field left `None` is any.
#[derive(Clone, Copy, Default, Debug)]
pub struct Want<'a> {
    pub name: Option<&'a str>,
    pub layers: Option<usize>,
    pub thickness: Option<f64>,
    pub outer_oz: Option<f64>,
    pub inner_oz: Option<f64>,
}

fn f(j: &Json, k: &str) -> f64 {
    j.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0)
}

fn s(j: &Json, k: &str) -> String {
    j.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The build-up in a line: "JLC04161H-7628: 4 layers, 1.6 mm, 1/0.5 oz".
pub fn line(st: &Json) -> String {
    let name = s(st, "name");
    let name = if s(st, "template").is_empty() { name } else { format!("{name} ({})", s(st, "template")) };
    let copper = if f(st, "inner_oz") > 0.0 { format!("{}/{} oz", f(st, "outer_oz"), f(st, "inner_oz")) } else { format!("{} oz", f(st, "outer_oz")) };
    format!("{name}: {} layers, {} mm, {copper}{}", f(st, "layers"), f(st, "thickness"), if st.get("default").and_then(|d| d.as_bool()) == Some(true) { ", the fab's default" } else { "" })
}

pub fn load(name: &str) -> Result<Fab, String> {
    let (p, st) = sources(name)?;
    let profile = Json::parse(p).map_err(|e| format!("fabs/{name}.json: {e}"))?;
    let stackups = Json::parse(st).map_err(|e| format!("fabs/{name}-stackups.json: {e}"))?.as_arr().to_vec();
    Ok(Fab { id: name.trim().to_lowercase(), profile, stackups })
}

impl Fab {
    pub fn name(&self) -> String {
        s(&self.profile, "name")
    }

    /// The layer counts there are build-ups for, fewest first.
    pub fn layer_counts(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.stackups.iter().map(|s| f(s, "layers") as usize).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// The build-ups that fit what is wanted, in the catalogue's order.
    pub fn stackups(&self, w: &Want) -> Vec<&Json> {
        self.stackups
            .iter()
            .filter(|st| w.name.is_none_or(|n| s(st, "name").eq_ignore_ascii_case(n) || s(st, "template").eq_ignore_ascii_case(n)))
            .filter(|st| w.layers.is_none_or(|l| f(st, "layers") as usize == l))
            .filter(|st| w.thickness.is_none_or(|t| near(f(st, "thickness"), t)))
            .filter(|st| w.outer_oz.is_none_or(|o| near(f(st, "outer_oz"), o)))
            .filter(|st| w.inner_oz.is_none_or(|i| near(f(st, "inner_oz"), i)))
            .collect()
    }

    /// The one build-up wanted. Without a name it is the fab's default for what is given; a name the
    /// fab gives several build-ups (its "No requirement") is told apart by thickness and copper.
    pub fn stackup(&self, w: &Want) -> Result<Json, String> {
        let all = self.stackups(w);
        let named = all.iter().filter(|st| w.name.is_none_or(|n| s(st, "name").eq_ignore_ascii_case(n))).copied().collect::<Vec<_>>();
        let pick: Vec<&Json> = if w.name.is_some() {
            // A template's own entry before the default that carries the same template.
            if named.is_empty() { all.clone() } else { named }
        } else {
            all.iter().filter(|st| st.get("default").and_then(|d| d.as_bool()) == Some(true)).copied().collect()
        };
        match pick.as_slice() {
            [one] => Ok((*one).clone()),
            [] => Err(format!("{} has no build-up {}: sourcecraft fab stackups {}{}", self.name(), want_text(w), self.id, w.layers.map(|l| format!(" --layers {l}")).unwrap_or_default())),
            many => Err(format!("{} build-ups of {} fit {}; say which by --thickness, --copper OUTER/INNER or --stackup NAME:\n  {}", many.len(), self.name(), want_text(w), many.iter().take(12).map(|st| line(st)).collect::<Vec<_>>().join("\n  "))),
        }
    }

    /// The smallest features made without extra cost for a layer count: the fab gives one set for
    /// every multilayer board, kept under the fewest layers it applies to.
    pub fn limits(&self, layers: usize) -> Option<&Json> {
        let l = self.profile.get("limits")?;
        by_layers(l, layers)
    }

    /// What the fab asks for where it names more than a minimum (a wider ring, more room from a
    /// hole to a track): a board drawn so keeps a margin against the fab's own tolerances.
    pub fn wished(&self, layers: usize) -> Option<&Json> {
        by_layers(self.profile.get("wished")?, layers)
    }

    /// The least room between two parts the fab's assembly recommends, edge to edge, by the kinds
    /// of their packages (`0402`, `QFN`, `SOP` …); either order. None when the fab has not said.
    pub fn spacing(&self, a: &str, b: &str) -> Option<f64> {
        let (a, b) = (package_kind(a), package_kind(b));
        self.profile.path(&["assembly", "spacing", "pairs"])?.as_arr().iter().find_map(|p| {
            let p = p.as_arr();
            let (x, y) = (p.first()?.as_str()?, p.get(1)?.as_str()?);
            ((x == a && y == b) || (x == b && y == a)).then(|| p.get(2)?.as_f64()).flatten()
        })
    }

    /// Why a board cannot be assembled the cheaper (economic) way; empty when it can, None when
    /// the fab has no such kind. `sides` with parts, layers, thickness in mm.
    pub fn past_economic(&self, sides: usize, layers: usize, thickness: f64) -> Option<Vec<String>> {
        let e = self.profile.path(&["assembly", "kinds", "economic"])?;
        let mut out = Vec::new();
        if sides as f64 > e.get("sides").and_then(|v| v.as_f64()).unwrap_or(2.0) {
            out.push("parts on both sides".to_string());
        }
        let ls: Vec<usize> = e.get("layers").map(|l| l.as_arr().iter().filter_map(|x| x.as_f64().map(|n| n as usize)).collect()).unwrap_or_default();
        if !ls.is_empty() && !ls.contains(&layers) {
            out.push(format!("{layers} layers (economic: {})", ls.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(", ")));
        }
        if let Some(t) = e.get("thickness").map(|t| t.as_arr()).filter(|t| t.len() == 2) {
            let (lo, hi) = (t[0].as_f64().unwrap_or(0.0), t[1].as_f64().unwrap_or(f64::MAX));
            if thickness < lo - 1e-9 || thickness > hi + 1e-9 {
                out.push(format!("{thickness} mm thick (economic: {lo} to {hi} mm)"));
            }
        }
        Some(out)
    }
}

fn by_layers(l: &Json, layers: usize) -> Option<&Json> {
    l.entries().filter_map(|(k, v)| k.parse::<usize>().ok().map(|n| (n, v))).filter(|(n, _)| *n <= layers).max_by_key(|(n, _)| *n).map(|(_, v)| v)
}

/// The kind of a package as the spacing table names it: `SOIC-8` and `TSSOP-16` are SOP, `SOT-23`
/// SOT, `LQFP-48` QFP, `DFN` and `VQFN` QFN, a chip size its own. What is none of them is given
/// back as it came.
pub fn package_kind(name: &str) -> String {
    let u = name.to_uppercase();
    for (word, kind) in [("BGA", "BGA"), ("QFN", "QFN"), ("DFN", "QFN"), ("SON", "QFN"), ("QFP", "QFP"), ("SOT", "SOT"), ("SC-70", "SOT"), ("SOIC", "SOP"), ("SOP", "SOP")] {
        if u.contains(word) {
            return kind.to_string();
        }
    }
    for chip in ["0201", "0402", "0603", "0805", "1206"] {
        if u.contains(chip) {
            return chip.to_string();
        }
    }
    u
}

fn want_text(w: &Want) -> String {
    let mut v = Vec::new();
    if let Some(n) = w.name {
        v.push(format!("'{n}'"));
    }
    if let Some(l) = w.layers {
        v.push(format!("{l} layers"));
    }
    if let Some(t) = w.thickness {
        v.push(format!("{t} mm"));
    }
    match (w.outer_oz, w.inner_oz) {
        (Some(o), Some(i)) => v.push(format!("{o}/{i} oz")),
        (Some(o), None) => v.push(format!("{o} oz outer")),
        (None, Some(i)) => v.push(format!("{i} oz inner")),
        _ => {}
    }
    if v.is_empty() { "of any kind".into() } else { v.join(", ") }
}

/// "1/0.5" or "1": outer and inner copper in ounces.
pub fn copper(text: &str) -> Result<(Option<f64>, Option<f64>), String> {
    let bad = || format!("--copper {text}: ounces of outer copper, and of inner after a slash (1/0.5)");
    let (o, i) = match text.split_once('/') {
        Some((o, i)) => (o, Some(i)),
        None => (text, None),
    };
    let o: f64 = o.trim().parse().map_err(|_| bad())?;
    let i = match i {
        Some(i) => Some(i.trim().parse::<f64>().map_err(|_| bad())?),
        None => None,
    };
    Ok((Some(o), i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fab_says_what_it_wishes_what_costs_more_and_how_it_assembles() {
        let f = load("jlcpcb").unwrap();
        // The limit and the wish side by side: the margin is the difference.
        let ring = |n: usize| (f.limits(n).and_then(|l| l.get("ring")).and_then(|v| v.as_f64()), f.wished(n).and_then(|l| l.get("ring")).and_then(|v| v.as_f64()));
        assert_eq!((ring(2), ring(4), ring(6)), ((Some(0.18), Some(0.25)), (Some(0.15), Some(0.2)), (Some(0.15), Some(0.2))));
        assert_eq!(f.profile.path(&["via", "smallest", "drill"]).and_then(|v| v.as_f64()), Some(0.15));
        assert_eq!(f.profile.path(&["tolerances", "track_width_pct"]).and_then(|v| v.as_f64()), Some(20.0));
        // Between two parts, in either order, by the kind of package.
        assert_eq!((f.spacing("0402", "QFN"), f.spacing("VQFN-24", "C_0402"), f.spacing("SOIC-8", "SOT-23"), f.spacing("BGA", "bga-256")), (Some(1.0), Some(1.0), Some(0.4), Some(2.0)));
        assert_eq!(f.spacing("0402", "connector"), None);
        assert_eq!(f.profile.path(&["assembly", "spacing", "pairs"]).map(|p| p.as_arr().len()), Some(55));
        // The gates of the cheaper assembly.
        assert_eq!(f.past_economic(1, 4, 1.6), Some(vec![]));
        assert_eq!(f.past_economic(2, 8, 2.0).map(|v| v.len()), Some(3));
    }

    #[test]
    fn every_fab_reads_and_its_build_ups_add_up() {
        for n in names() {
            let fab = load(n).unwrap();
            assert!(!fab.name().is_empty() && !fab.stackups.is_empty(), "{n}");
            for st in &fab.stackups {
                let plies = st.get("stack").map(|s| s.as_arr()).unwrap_or(&[]);
                let coppers = plies.iter().filter(|p| s(p, "type") == "copper").count();
                assert_eq!(coppers, f(st, "layers") as usize, "{}", line(st));
                let total: f64 = plies.iter().map(|p| f(p, "thickness")).sum();
                assert!((total - f(st, "thickness")).abs() < 0.25 * f(st, "thickness"), "{}: {total} mm of plies", line(st));
            }
            // The usual board of every fab has a default.
            for l in [2, 4, 6, 8, 10, 12] {
                assert!(fab.stackups(&Want { layers: Some(l), thickness: Some(1.6), outer_oz: Some(1.0), ..Default::default() }).iter().any(|st| st.get("default").and_then(|d| d.as_bool()) == Some(true)), "{n} {l} layers");
            }
        }
    }

    #[test]
    fn a_second_fab_has_its_own_limits_build_ups_and_metal_boards() {
        let fab = load("pcbway").unwrap();
        assert_eq!((fab.stackups.len(), fab.layer_counts()), (306, vec![2, 4, 6, 8, 10, 12, 14, 16, 18]));
        assert_eq!((fab.limits(2).map(|l| f(l, "via_drill")), fab.limits(12).map(|l| f(l, "hole_to_inner_copper"))), (Some(0.2), Some(0.25)));
        // As the fab's page has it: 7628 pressed to 0.1855 mm over a core of 1.03 mm when 70 % of the inner copper is left.
        let st = fab.stackup(&Want { layers: Some(4), thickness: Some(1.6), outer_oz: Some(1.0), inner_oz: Some(1.0), ..Default::default() }).unwrap();
        // One default for each thickness and copper there is.
        for st in &fab.stackups {
            let w = Want { layers: Some(f(st, "layers") as usize), thickness: Some(f(st, "thickness")), outer_oz: Some(f(st, "outer_oz")), inner_oz: Some(f(st, "inner_oz")), ..Default::default() };
            assert!(fab.stackup(&w).is_ok(), "{}", line(st));
        }
        let ply = |i: usize| st.get("stack").map(|s| s.as_arr()[i].clone()).unwrap();
        assert_eq!((f(&st, "inner_copper_pct"), f(&ply(1), "thickness"), f(&ply(1), "epsilon_r"), f(&ply(3), "thickness")), (70.0, 0.1855, 4.74, 1.03));
        assert_eq!(fab.profile.path(&["metal_core", "structures"]).map(|s| s.as_arr().len()), Some(2));
        assert_eq!(fab.past_economic(1, 2, 1.6), None);
    }

    #[test]
    fn a_build_up_is_found_by_its_name_or_by_what_it_is() {
        let fab = load("JLCPCB").unwrap();
        // From a hole to copper of another net: the limit that decides on fine-pitch parts.
        let (two, six) = (fab.limits(2).unwrap(), fab.limits(6).unwrap());
        assert_eq!((f(two, "hole_to_track"), f(six, "pth_to_track"), f(six, "hole_to_inner_copper"), f(six, "pth_to_inner_copper")), (0.2, 0.28, 0.2, 0.3));
        assert!(two.get("hole_to_inner_copper").is_none());
        let st = fab.stackup(&Want { name: Some("jlc04161h-7628"), ..Default::default() }).unwrap();
        assert_eq!((f(&st, "layers"), f(&st, "thickness"), s(&st, "name").as_str()), (4.0, 1.6, "JLC04161H-7628"));
        // The default needs the thickness and copper to be one.
        assert!(fab.stackup(&Want { layers: Some(4), ..Default::default() }).unwrap_err().contains("say which"));
        let d = fab.stackup(&Want { layers: Some(4), thickness: Some(1.6), outer_oz: Some(1.0), inner_oz: Some(0.5), ..Default::default() }).unwrap();
        assert_eq!(s(&d, "template"), "JLC04161H-7628");
        assert!(fab.stackup(&Want { layers: Some(3), ..Default::default() }).unwrap_err().contains("no build-up"));
        assert_eq!(fab.limits(6).map(|l| f(l, "track")), Some(0.09));
        assert_eq!(fab.limits(2).map(|l| f(l, "track")), Some(0.1));
        assert!(load("nofab").is_err());
        assert_eq!(copper("1/0.5").unwrap(), (Some(1.0), Some(0.5)));
        assert!(copper("x").is_err());
    }
}
