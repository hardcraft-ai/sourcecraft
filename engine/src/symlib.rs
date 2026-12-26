// SPDX-License-Identifier: Apache-2.0
//! SourceCraft's own schematic symbols for the basic parts: resistors, capacitors, inductors, diodes,
//! transistors, switches, plain connectors, test points and supply symbols. Drawn here from nothing but
//! each part's function and, where a package decides the pin numbers, its maker's datasheet; no other
//! library's drawing is copied, so a product can be handed on with its symbols and nothing else.
//!
//! The pins stand where a schematic drawn with KiCad's symbols has them (the 1.27 mm grid, the same
//! numbers), so that one can take the other's place without a wire being moved. `fits` checks it, pin by
//! pin, before a symbol is ever changed.
//!
//! What this module draws and what `library/` holds is CC0 (library/LICENSE): anybody may use and hand on.

include!(concat!(env!("OUT_DIR"), "/library.rs"));

/// A pin as a symbol's text has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub unit: u32,
    pub number: String,
    pub name: String,
    pub kind: String,
    pub x: f64,
    pub y: f64,
}

struct Draw {
    reference: &'static str,
    what: String,
    words: &'static str,
    /// Where the reference and the value stand, and whether they start there (else centred).
    texts: [(f64, f64); 2],
    left: bool,
    names: bool,
    numbers: bool,
    power: bool,
    art: String,
    pins: String,
}

fn n(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn stroke(w: f64, fill: &str) -> String {
    format!("(stroke (width {}) (type default)) (fill (type {fill}))", n(w))
}

const THIN: f64 = 0.2032;
const BOLD: f64 = 0.4064;

impl Draw {
    fn new(reference: &'static str, what: &str, words: &'static str) -> Draw {
        Draw { reference, what: what.into(), words, texts: [(0.0, 2.54), (0.0, -2.54)], left: false, names: false, numbers: false, power: false, art: String::new(), pins: String::new() }
    }
    fn texts(mut self, r: (f64, f64), v: (f64, f64), left: bool) -> Draw {
        self.texts = [r, v];
        self.left = left;
        self
    }
    fn line(mut self, w: f64, pts: &[(f64, f64)]) -> Draw {
        self.poly(w, pts, "none");
        self
    }
    fn solid(mut self, pts: &[(f64, f64)]) -> Draw {
        self.poly(THIN, pts, "outline");
        self
    }
    fn poly(&mut self, w: f64, pts: &[(f64, f64)], fill: &str) {
        let p: Vec<String> = pts.iter().map(|(x, y)| format!("(xy {} {})", n(*x), n(*y))).collect();
        self.art.push_str(&format!("\t\t\t(polyline (pts {}) {})\n", p.join(" "), stroke(w, fill)));
    }
    fn rect(mut self, w: f64, a: (f64, f64), b: (f64, f64), fill: &str) -> Draw {
        self.art.push_str(&format!("\t\t\t(rectangle (start {} {}) (end {} {}) {})\n", n(a.0), n(a.1), n(b.0), n(b.1), stroke(w, fill)));
        self
    }
    fn arc(mut self, w: f64, a: (f64, f64), m: (f64, f64), b: (f64, f64)) -> Draw {
        self.art.push_str(&format!("\t\t\t(arc (start {} {}) (mid {} {}) (end {} {}) {})\n", n(a.0), n(a.1), n(m.0), n(m.1), n(b.0), n(b.1), stroke(w, "none")));
        self
    }
    fn circle(mut self, w: f64, c: (f64, f64), r: f64, fill: &str) -> Draw {
        self.art.push_str(&format!("\t\t\t(circle (center {} {}) (radius {}) {})\n", n(c.0), n(c.1), n(r), stroke(w, fill)));
        self
    }
    /// A pin at (x, y), drawn towards `rot` for `len`.
    fn pin(mut self, number: &str, name: &str, kind: &str, at: (f64, f64, u32), len: f64) -> Draw {
        self.pins.push_str(&format!(
            "\t\t\t(pin {kind} line (at {} {} {}) (length {}) (name \"{name}\" (effects (font (size 1.27 1.27)))) (number \"{number}\" (effects (font (size 1.27 1.27)))))\n",
            n(at.0), n(at.1), at.2, n(len)
        ));
        self
    }
    fn write(&self, name: &str) -> String {
        let prop = |k: &str, v: &str, at: (f64, f64), hide: bool, left: bool| {
            format!(
                "\t\t(property \"{k}\" \"{v}\" (at {} {} 0) {}(effects (font (size 1.27 1.27)){}))\n",
                n(at.0), n(at.1), if hide { "(hide yes) " } else { "" }, if left { " (justify left)" } else { "" }
            )
        };
        let mut s = format!("(symbol \"{name}\"\n");
        if self.power {
            s.push_str("\t\t(power)\n");
        }
        if !self.numbers {
            s.push_str("\t\t(pin_numbers (hide yes))\n");
        }
        s.push_str(if self.names { "\t\t(pin_names (offset 1.016))\n" } else { "\t\t(pin_names (offset 0) (hide yes))\n" });
        s.push_str("\t\t(exclude_from_sim no)\n\t\t(in_bom yes)\n\t\t(on_board yes)\n");
        s.push_str(&prop("Reference", self.reference, self.texts[0], self.power, self.left));
        s.push_str(&prop("Value", name, self.texts[1], false, self.left));
        s.push_str(&prop("Footprint", "", (0.0, 0.0), true, false));
        s.push_str(&prop("Datasheet", "", (0.0, 0.0), true, false));
        s.push_str(&prop("Description", &self.what, (0.0, 0.0), true, false));
        s.push_str(&prop("ki_keywords", self.words, (0.0, 0.0), true, false));
        s.push_str(&format!("\t\t(symbol \"{name}_0_1\"\n{}\t\t)\n", self.art));
        if !self.pins.is_empty() {
            s.push_str(&format!("\t\t(symbol \"{name}_1_1\"\n{}\t\t)\n", self.pins));
        }
        s.push_str("\t\t(embedded_fonts no)\n\t)");
        s
    }
}

/// Two pins one above the other, 1 on top, the body between `b` and `-b`.
fn upright(d: Draw, reach: f64, b: f64) -> Draw {
    let mut d = d.pin("1", "", "passive", (0.0, reach, 270), reach - b).pin("2", "", "passive", (0.0, -reach, 90), reach - b);
    d.texts = if reach > 3.0 { [(2.032, 1.27), (2.032, -1.27)] } else { [(1.524, 1.016), (1.524, -1.016)] };
    d.left = true;
    d
}

/// Two pins side by side, 1 on the left.
fn level(d: Draw, reach: f64, b: f64, names: (&str, &str)) -> Draw {
    d.pin("1", names.0, "passive", (-reach, 0.0, 0), reach - b).pin("2", names.1, "passive", (reach, 0.0, 180), reach - b)
}

/// A diode's triangle and bar, its cathode towards `dir` (-1: left), its bar at x.
fn diode(d: Draw, x: f64, dir: f64) -> Draw {
    let base = x - dir * 2.032;
    d.line(THIN, &[(base, 1.143), (base, -1.143), (x, 0.0), (base, 1.143)]).line(BOLD, &[(x, 1.27), (x, -1.27)])
}

/// An arrow head at `tip`, coming from `from`.
fn head(d: Draw, from: (f64, f64), tip: (f64, f64), len: f64) -> Draw {
    let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
    let l = (dx * dx + dy * dy).sqrt();
    let (ux, uy) = (dx / l, dy / l);
    let (bx, by) = (tip.0 - ux * len, tip.1 - uy * len);
    let h = len * 0.4;
    d.solid(&[tip, (bx - uy * h, by + ux * h), (bx + uy * h, by - ux * h), tip])
}

fn mosfet(p: bool) -> Draw {
    let what = if p { "MOSFET, P-channel, SOT-23 pin order: gate 1, source 2, drain 3" } else { "MOSFET, N-channel, SOT-23 pin order: gate 1, source 2, drain 3" };
    let d = Draw::new("Q", what, "transistor mosfet fet switch")
        .texts((5.08, 1.27), (5.08, -1.27), true)
        .line(THIN, &[(-2.54, 0.0), (0.0, 0.0)])
        .line(BOLD, &[(0.0, 1.778), (0.0, -1.778)])
        .line(BOLD, &[(0.635, 2.159), (0.635, 1.143)])
        .line(BOLD, &[(0.635, 0.508), (0.635, -0.508)])
        .line(BOLD, &[(0.635, -1.143), (0.635, -2.159)])
        .line(THIN, &[(0.635, 1.651), (2.54, 1.651), (2.54, 2.54)])
        .line(THIN, &[(0.635, -1.651), (2.54, -1.651), (2.54, -2.54)])
        .line(THIN, &[(0.635, 0.0), (2.54, 0.0), (2.54, -1.651)])
        // The body diode, between drain and source.
        .line(THIN, &[(2.54, 1.651), (3.81, 1.651), (3.81, -1.651), (2.54, -1.651)]);
    let (tip, foot) = if p { (-0.508, 0.508) } else { (0.508, -0.508) };
    let d = d.solid(&[(3.302, foot), (4.318, foot), (3.81, tip), (3.302, foot)]).line(THIN, &[(3.302, tip), (4.318, tip)]);
    let d = if p { head(d, (0.635, 0.0), (2.159, 0.0), 0.889) } else { head(d, (2.54, 0.0), (0.889, 0.0), 0.889) };
    let mut d = d.pin("1", "G", "input", (-5.08, 0.0, 0), 2.54).pin("2", "S", "passive", (2.54, -5.08, 90), 2.54).pin("3", "D", "passive", (2.54, 5.08, 270), 2.54);
    d.numbers = true;
    d
}

fn bipolar(pnp: bool) -> Draw {
    let what = if pnp { "Transistor, PNP, SOT-23 pin order: base 1, emitter 2, collector 3" } else { "Transistor, NPN, SOT-23 pin order: base 1, emitter 2, collector 3" };
    let (b, e) = ((0.0, -0.762), (2.54, -2.54));
    let d = Draw::new("Q", what, "transistor bjt bipolar")
        .texts((3.81, 1.27), (3.81, -1.27), true)
        .line(THIN, &[(-2.54, 0.0), (0.0, 0.0)])
        .line(BOLD, &[(0.0, 1.905), (0.0, -1.905)])
        .line(THIN, &[(0.0, 0.762), (2.54, 2.54)])
        .line(THIN, &[b, e]);
    let d = if pnp { head(d, e, (0.3, -0.972), 1.016) } else { head(d, b, (2.1, -2.232), 1.016) };
    let mut d = d.pin("1", "B", "input", (-5.08, 0.0, 0), 2.54).pin("2", "E", "passive", (2.54, -5.08, 90), 2.54).pin("3", "C", "passive", (2.54, 5.08, 270), 2.54);
    d.numbers = true;
    d
}

/// A plain connector: `rows` a column, one column or two, numbered across (odd left, even right).
fn header(cols: usize, rows: usize) -> Draw {
    let top = ((rows - 1) / 2) as f64 * 2.54;
    let bottom = top - (rows - 1) as f64 * 2.54;
    let right = if cols == 2 { 3.81 } else { 1.27 };
    let what = if cols == 2 { format!("Connector, 2 x {rows} pins, odd numbers on one side, even on the other") } else { format!("Connector, {rows} pin{} in a row", if rows > 1 { "s" } else { "" }) };
    let mut d = Draw::new("J", &what, "connector header pins").rect(THIN, (-1.27, top + 1.27), (right, bottom - 1.27), "background");
    let mid = (right - 1.27) / 2.0;
    d.texts = [(mid, top + 2.54), (mid, bottom - 2.54)];
    d.numbers = true;
    for r in 0..rows {
        let y = top - r as f64 * 2.54;
        let k = r * cols + 1;
        d = d.circle(THIN, (-0.381, y), 0.381, "none").line(THIN, &[(-1.27, y), (-0.762, y)]).pin(&k.to_string(), &format!("Pin_{k}"), "passive", (-5.08, y, 0), 3.81);
        if cols == 2 {
            let k = k + 1;
            d = d.circle(THIN, (2.921, y), 0.381, "none").line(THIN, &[(3.302, y), (3.81, y)]).pin(&k.to_string(), &format!("Pin_{k}"), "passive", (7.62, y, 180), 3.81);
        }
    }
    d
}

/// A supply symbol: any name; ground has its bars, the flag that tells ERC where power comes from its pennant.
fn supply(name: &str) -> Draw {
    let up = name.to_uppercase();
    if up == "PWR_FLAG" {
        let mut d = Draw::new("#FLG", "Tells the electrical rules check that this net is fed", "power flag erc")
            .texts((0.0, 1.905), (0.0, 3.81), false)
            .line(THIN, &[(0.0, 0.0), (0.0, 2.54), (1.524, 1.905), (0.0, 1.27)])
            .pin("1", "", "power_out", (0.0, 0.0, 90), 0.0);
        d.power = true;
        return d;
    }
    let ground = ["GND", "VSS", "EARTH", "AGND", "DGND", "PGND"].iter().any(|g| up.starts_with(g));
    let d = Draw::new("#PWR", &format!("Supply net {name}, joined by its name over the whole schematic"), "power supply net");
    let mut d = if ground {
        d.texts((0.0, -6.35), (0.0, -3.81), false)
            .line(THIN, &[(0.0, 0.0), (0.0, -1.27)])
            .line(BOLD, &[(-1.27, -1.27), (1.27, -1.27)])
            .line(THIN, &[(-0.762, -1.778), (0.762, -1.778)])
            .line(THIN, &[(-0.254, -2.286), (0.254, -2.286)])
            .pin("1", "", "power_in", (0.0, 0.0, 270), 0.0)
    } else {
        d.texts((0.0, -3.81), (0.0, 3.302), false)
            .line(THIN, &[(0.0, 0.0), (0.0, 1.905)])
            .line(BOLD, &[(-1.016, 1.905), (1.016, 1.905)])
            .pin("1", "", "power_in", (0.0, 0.0, 90), 0.0)
    };
    d.power = true;
    d
}

fn draw(shape: &str) -> Option<Draw> {
    let num = |s: &str| s.parse::<usize>().ok().filter(|v| (1..=60).contains(v));
    if let Some(r) = shape.strip_prefix("Conn_01x").and_then(num) {
        return Some(header(1, r));
    }
    if let Some(r) = shape.strip_prefix("Conn_02x").and_then(|s| s.strip_suffix("_Odd_Even")).and_then(num) {
        return Some(header(2, r));
    }
    let resistor = |what: &str, words, reach: f64, w: f64, b: f64| upright(Draw::new("R", what, words).rect(THIN, (-w, b), (w, -b), "none"), reach, b);
    let plates = |reach: f64, w: f64| Draw::new("C", "Capacitor", "capacitor cap").line(BOLD, &[(-w, 0.508), (w, 0.508)]).line(BOLD, &[(-w, -0.508), (w, -0.508)]).texts((0.0, 0.0), (0.0, 0.0), reach > 3.0);
    let polar = |reach: f64, w: f64| {
        Draw::new("C", "Capacitor, polarised, plus on pin 1", "capacitor cap electrolytic tantalum")
            .rect(THIN, (-w, 0.889), (w, 0.508), "none")
            .rect(THIN, (-w, -0.508), (w, -0.889), "outline")
            .line(THIN, &[(-w, 1.778), (-w + 0.762, 1.778)])
            .line(THIN, &[(-w + 0.381, 2.159), (-w + 0.381, 1.397)])
            .texts((0.0, 0.0), (0.0, 0.0), reach > 3.0)
    };
    let bead = |reach: f64, h: f64| {
        upright(Draw::new("FB", "Ferrite bead", "ferrite bead filter emi").rect(THIN, (-1.016, h), (1.016, -h), "none").line(THIN, &[(-1.016, -h), (1.016, h)]), reach, h)
    };
    let two = |what: &str, words| Draw::new("D", what, words);
    Some(match shape {
        "R" => resistor("Resistor", "resistor res", 3.81, 0.889, 2.286),
        "R_Small" => resistor("Resistor, small", "resistor res", 2.54, 0.635, 1.524),
        "C" => upright(plates(3.81, 1.778), 3.81, 0.508),
        "C_Small" => upright(plates(2.54, 1.27), 2.54, 0.508),
        "C_Polarized" => upright(polar(3.81, 1.778), 3.81, 0.889),
        "C_Polarized_Small" => upright(polar(2.54, 1.27), 2.54, 0.889),
        "L" => {
            let mut d = Draw::new("L", "Inductor", "inductor coil choke");
            for k in 0..3 {
                let y = 2.286 - 1.524 * k as f64;
                d = d.arc(THIN, (0.0, y), (0.762, y - 0.762), (0.0, y - 1.524));
            }
            let d = d.pin("1", "1", "passive", (0.0, 3.81, 270), 1.524).pin("2", "2", "passive", (0.0, -3.81, 90), 1.524);
            d.texts((1.524, 1.27), (1.524, -1.27), true)
        }
        "FerriteBead" => bead(3.81, 1.524),
        "FerriteBead_Small" => bead(2.54, 1.016),
        "Polyfuse" => {
            let mut d = upright(Draw::new("F", "Fuse, resettable (PTC)", "fuse polyfuse ptc resettable").rect(THIN, (-0.889, 2.286), (0.889, -2.286), "none").line(THIN, &[(0.0, 2.286), (0.0, -2.286)]).line(THIN, &[(-2.032, -2.286), (-1.27, -2.286), (1.27, 2.286)]), 3.81, 2.286);
            d.texts = [(2.54, 1.27), (2.54, -1.27)];
            d
        }
        "D" => level(diode(two("Diode", "diode"), -1.016, -1.0), 3.81, 1.016, ("K", "A")),
        "D_Schottky" => {
            let d = diode(two("Diode, Schottky", "diode schottky"), -1.016, -1.0);
            level(d.line(THIN, &[(-1.016, 1.27), (-0.508, 1.27), (-0.508, 0.889)]).line(THIN, &[(-1.016, -1.27), (-1.524, -1.27), (-1.524, -0.889)]), 3.81, 1.016, ("K", "A"))
        }
        "D_Zener" => {
            let d = diode(two("Diode, zener", "diode zener"), -1.016, -1.0);
            level(d.line(BOLD, &[(-1.016, 1.27), (-0.508, 1.778)]).line(BOLD, &[(-1.016, -1.27), (-1.524, -1.778)]), 3.81, 1.016, ("K", "A"))
        }
        "D_TVS" => {
            let d = two("Transient voltage suppressor, both directions", "diode tvs esd protection")
                .line(THIN, &[(-2.032, 1.143), (-2.032, -1.143), (0.0, 0.0), (-2.032, 1.143)])
                .line(THIN, &[(2.032, 1.143), (2.032, -1.143), (0.0, 0.0), (2.032, 1.143)])
                .line(BOLD, &[(0.508, 1.778), (0.0, 1.27), (0.0, -1.27), (-0.508, -1.778)])
                .line(THIN, &[(-2.032, 0.0), (2.032, 0.0)]);
            level(d, 3.81, 2.032, ("A1", "A2")).texts((0.0, 3.048), (0.0, -3.048), false)
        }
        "LED" => {
            let d = diode(two("Light emitting diode", "led diode light"), -1.016, -1.0);
            let d = d.line(THIN, &[(0.254, 1.524), (-0.762, 2.54)]).line(THIN, &[(1.27, 1.524), (0.254, 2.54)]);
            let d = head(d, (0.254, 1.524), (-0.762, 2.54), 0.635);
            level(head(d, (1.27, 1.524), (0.254, 2.54), 0.635), 3.81, 1.016, ("K", "A")).texts((0.0, 3.81), (0.0, -2.54), false)
        }
        // Two diodes in a row, their middle on 3 (BAV99: onsemi BAV99L, SOT-23 style 11).
        "D_Series_AKM" => {
            let d = two("Two diodes in series: anode 1, cathode 2, middle 3", "diode dual series clamp");
            let d = diode(diode(d, -1.524, 1.0), 3.556, 1.0).line(THIN, &[(-5.08, 0.0), (5.08, 0.0)]).line(THIN, &[(0.0, 0.0), (0.0, -2.54)]).circle(THIN, (0.0, 0.0), 0.254, "outline");
            let mut d = d.pin("1", "A", "passive", (-7.62, 0.0, 0), 2.54).pin("2", "K", "passive", (7.62, 0.0, 180), 2.54).pin("3", "COM", "passive", (0.0, -5.08, 90), 2.54);
            d.numbers = true;
            d.texts((0.0, 5.08), (0.0, 3.048), false)
        }
        "Q_NMOS_GSD" => mosfet(false),
        "Q_PMOS_GSD" => mosfet(true),
        "Q_NPN_BEC" => bipolar(false),
        "Q_PNP_BEC" => bipolar(true),
        "Crystal" => level(
            Draw::new("Y", "Crystal", "crystal quartz resonator").rect(THIN, (-0.889, 1.905), (0.889, -1.905), "none").line(BOLD, &[(-1.651, 1.27), (-1.651, -1.27)]).line(BOLD, &[(1.651, 1.27), (1.651, -1.27)]).texts((0.0, 3.175), (0.0, -3.175), false),
            3.81, 1.651, ("1", "2"),
        ),
        "SW_Push" => {
            let d = Draw::new("SW", "Push button, closes when pressed", "switch button push tact")
                .circle(THIN, (-2.032, 0.0), 0.508, "none")
                .circle(THIN, (2.032, 0.0), 0.508, "none")
                .line(BOLD, &[(-2.286, 1.143), (2.286, 1.143)])
                .line(THIN, &[(0.0, 1.143), (0.0, 2.54)])
                .line(THIN, &[(-0.889, 2.54), (0.889, 2.54)]);
            level(d, 5.08, 2.54, ("1", "2")).texts((0.0, 3.81), (0.0, -2.032), false)
        }
        "SW_SPDT" => {
            let d = Draw::new("SW", "Switch, one pole, two throws, the pole on 2", "switch slide toggle spdt")
                .circle(THIN, (-2.032, 0.0), 0.508, "none")
                .circle(THIN, (2.032, 2.54), 0.508, "none")
                .circle(THIN, (2.032, -2.54), 0.508, "none")
                .line(BOLD, &[(-1.651, 0.381), (1.651, 2.286)]);
            let mut d = d.pin("1", "A", "passive", (5.08, 2.54, 180), 2.54).pin("2", "B", "passive", (-5.08, 0.0, 0), 2.54).pin("3", "C", "passive", (5.08, -2.54, 180), 2.54);
            d.numbers = true;
            d.texts((0.0, 5.08), (0.0, -5.08), false)
        }
        "TestPoint" => {
            Draw::new("TP", "Test point", "test point probe").circle(THIN, (0.0, 3.302), 0.762, "none").solid(&[(-0.254, 3.302), (0.0, 3.556), (0.254, 3.302), (0.0, 3.048), (-0.254, 3.302)]).pin("1", "1", "passive", (0.0, 0.0, 90), 2.54).texts((1.524, 4.318), (1.524, 2.54), true)
        }
        "MountingHole" => Draw::new("H", "Hole for a screw, joined to nothing", "mounting hole screw").circle(BOLD, (0.0, 0.0), 1.27, "none").line(THIN, &[(-1.778, 0.0), (1.778, 0.0)]).line(THIN, &[(0.0, 1.778), (0.0, -1.778)]).texts((0.0, 3.175), (0.0, -3.175), false),
        _ => return None,
    })
}

type P = (&'static str, &'static str, &'static str, f64, f64, u32, f64);

/// Integrated circuits and modules, each pin read from the maker's datasheet (named with it). A pin of length 0
/// is a second pin of the same net, hidden under the first.
fn chip(name: &str) -> Option<Draw> {
    let boxed = |reference, what: &str, words, a: (f64, f64), b: (f64, f64), pins: &[P]| {
        let mut d = Draw::new(reference, what, words).rect(THIN * 1.25, a, b, "background").texts((a.0, a.1 + 1.27), (a.0, b.1 - 1.27), true);
        d.names = true;
        d.numbers = true;
        for p in pins {
            d = d.pin(p.0, p.1, p.2, (p.3, p.4, p.5), if p.6 == 0.0 { 3.81 } else { p.6 });
            if p.6 == 0.0 {
                let at = d.pins.rfind("(length").unwrap_or(0);
                let end = at + d.pins[at..].find(')').unwrap_or(0) + 1;
                d.pins.insert_str(end, " (hide yes)");
            }
        }
        d
    };
    Some(match name {
        // NXP TJA1051 rev. 6, table 3: 5 is VIO in the /3 types.
        "TJA1051T-3" => boxed("U", "CAN transceiver, 5 Mbit/s, with its own supply for the logic side (VIO), SO8", "can transceiver", (-10.16, 7.62), (10.16, -7.62), &[
            ("1", "TXD", "input", -12.7, 5.08, 0, 2.54), ("2", "GND", "power_in", 0.0, -10.16, 90, 2.54), ("3", "VCC", "power_in", 0.0, 10.16, 270, 2.54), ("4", "RXD", "output", -12.7, 2.54, 0, 2.54),
            ("5", "VIO", "power_in", -12.7, -2.54, 0, 2.54), ("6", "CANL", "bidirectional", 12.7, -2.54, 180, 2.54), ("7", "CANH", "bidirectional", 12.7, 2.54, 180, 2.54), ("8", "S", "input", -12.7, -5.08, 0, 2.54),
        ]),
        // TI LMR16006, pin functions.
        "LMR16006YQ" | "LMR16006X" | "LMR16006Y" => boxed("U", "Step-down converter, 4 to 60 V in, 0.6 A, SOT-23-6", "buck converter regulator", (-10.16, 7.62), (10.16, -7.62), &[
            ("1", "CB", "input", 12.7, 5.08, 180, 2.54), ("2", "GND", "power_in", 0.0, -10.16, 90, 2.54), ("3", "FB", "input", 12.7, -5.08, 180, 2.54),
            ("4", "~{SHDN}", "input", -12.7, 0.0, 0, 2.54), ("5", "VIN", "power_in", -12.7, 5.08, 0, 2.54), ("6", "SW", "output", 12.7, 0.0, 180, 2.54),
        ]),
        // TI TPS61023, pin functions.
        "TPS61023DRLR" | "TPS61023" => boxed("U", "Step-up converter, 0.5 to 5.5 V in, 3.7 A switch, SOT-563", "boost converter regulator", (-12.7, 7.62), (3.81, -7.62), &[
            ("1", "FB", "input", 8.89, -5.08, 180, 5.08), ("2", "EN", "input", -17.78, 0.0, 0, 5.08), ("3", "VIN", "power_in", -17.78, 5.08, 0, 5.08),
            ("4", "GND", "power_in", -17.78, -5.08, 0, 5.08), ("5", "SW", "passive", 8.89, 5.08, 180, 5.08), ("6", "VOUT", "power_out", 8.89, 0.0, 180, 5.08),
        ]),
        // onsemi NUP2105L and Nexperia PESD2CAN: the two lines on 1 and 2, the common on 3.
        "NUP2105L" | "PESD2CAN" => {
            let mut d = Draw::new("D", "ESD protection for two lines (CAN), the common on 3, SOT-23", "esd tvs can protection").rect(THIN * 1.25, (-4.445, 2.54), (4.445, -2.54), "background");
            for x in [-2.54, 2.54] {
                d = d
                    .line(THIN, &[(x - 0.762, 1.778), (x + 0.762, 1.778), (x, 0.508), (x - 0.762, 1.778)])
                    .line(THIN, &[(x - 0.762, -0.762), (x + 0.762, -0.762), (x, 0.508), (x - 0.762, -0.762)])
                    .line(THIN, &[(x - 1.27, 0.762), (x - 0.762, 0.508), (x + 0.762, 0.508), (x + 1.27, 0.254)])
                    .line(THIN, &[(x, 2.54), (x, 1.778)])
                    .line(THIN, &[(x, -0.762), (x, -1.651)]);
            }
            let mut d = d.line(THIN, &[(-2.54, -1.651), (2.54, -1.651)]).line(THIN, &[(0.0, -1.651), (0.0, -2.54)])
                .pin("1", "K", "passive", (-2.54, 5.08, 270), 2.54).pin("2", "K", "passive", (2.54, 5.08, 270), 2.54).pin("3", "A", "passive", (0.0, -5.08, 90), 2.54)
                .texts((5.715, 1.27), (5.715, -1.27), true);
            d.numbers = true;
            d
        }
        // Hirose DM3 catalogue: contacts 1-8 as the card's, two for the detection.
        "Micro_SD_Card_Det_Hirose_DM3AT" => boxed("J", "microSD card socket, push-push, with card detection (closed with a card in)", "microsd card socket sd", (-19.05, 12.7), (16.51, -15.24), &[
            ("1", "DAT2", "bidirectional", -22.86, 10.16, 0, 3.81), ("2", "DAT3/CD", "bidirectional", -22.86, 7.62, 0, 3.81), ("3", "CMD", "input", -22.86, 5.08, 0, 3.81), ("4", "VDD", "power_in", -22.86, 2.54, 0, 3.81),
            ("5", "CLK", "input", -22.86, 0.0, 0, 3.81), ("6", "VSS", "power_in", -22.86, -2.54, 0, 3.81), ("7", "DAT0", "bidirectional", -22.86, -5.08, 0, 3.81), ("8", "DAT1", "bidirectional", -22.86, -7.62, 0, 3.81),
            ("9", "DET_B", "passive", -22.86, -12.7, 0, 3.81), ("10", "DET_A", "passive", -22.86, -10.16, 0, 3.81), ("SH", "SHIELD", "passive", 20.32, -12.7, 180, 3.81),
        ]),
        // Raspberry Pi Pico 2 W datasheet, figure 2 (the same pins as Pico W); D1-D3 are the debug pads.
        "RaspberryPi_Pico_W_Debug" => {
            let mut p: Vec<P> = vec![
                ("3", "GND", "power_out", 0.0, -35.56, 90, 3.81), ("30", "RUN", "passive", -22.86, 22.86, 0, 3.81), ("33", "AGND", "passive", 22.86, -22.86, 180, 3.81),
                ("35", "ADC_VREF", "power_in", 22.86, -7.62, 180, 3.81), ("36", "3V3", "power_out", 5.08, 38.1, 270, 3.81), ("37", "3V3_EN", "passive", -22.86, 20.32, 0, 3.81),
                ("39", "VSYS", "power_in", -5.08, 38.1, 270, 3.81), ("40", "VBUS", "power_out", 0.0, 38.1, 270, 3.81), ("D1", "SWCLK", "input", -22.86, 30.48, 0, 3.81), ("D3", "SWDIO", "bidirectional", -22.86, 27.94, 0, 3.81),
            ];
            p.extend(["8", "13", "18", "23", "28", "38", "D2"].map(|k| (k, "GND", "passive", 0.0, -35.56, 90, 0.0)));
            let left = [("1", "GPIO0"), ("2", "GPIO1"), ("4", "GPIO2"), ("5", "GPIO3"), ("6", "GPIO4"), ("7", "GPIO5"), ("9", "GPIO6"), ("10", "GPIO7"), ("11", "GPIO8"), ("12", "GPIO9"), ("14", "GPIO10"), ("15", "GPIO11"), ("16", "GPIO12"), ("17", "GPIO13"), ("19", "GPIO14"), ("20", "GPIO15")];
            p.extend(left.iter().enumerate().map(|(k, x)| (x.0, x.1, "bidirectional", -22.86, 15.24 - 2.54 * k as f64, 0, 3.81)));
            let right = [("21", "GPIO16"), ("22", "GPIO17"), ("24", "GPIO18"), ("25", "GPIO19"), ("26", "GPIO20"), ("27", "GPIO21"), ("29", "GPIO22")];
            p.extend(right.iter().enumerate().map(|(k, x)| (x.0, x.1, "bidirectional", 22.86, 12.7 - 2.54 * k as f64, 180, 3.81)));
            p.extend([("31", "GPIO26_ADC0"), ("32", "GPIO27_ADC1"), ("34", "GPIO28_ADC2")].iter().enumerate().map(|(k, x)| (x.0, x.1, "bidirectional", 22.86, -12.7 - 2.54 * k as f64, 180, 3.81)));
            boxed("A", "Raspberry Pi Pico W or Pico 2 W module, with the three debug pads", "raspberry pi pico rp2040 rp2350 module", (-19.05, 34.29), (19.05, -31.75), &p)
        }
        _ => return None,
    })
}

/// The shapes SourceCraft draws, a plain connector of each common size among them.
pub fn shapes() -> Vec<String> {
    let mut v: Vec<String> = ["R", "R_Small", "C", "C_Small", "C_Polarized", "C_Polarized_Small", "L", "FerriteBead", "FerriteBead_Small", "Polyfuse", "D", "D_Schottky", "D_Zener", "D_TVS", "LED", "D_Series_AKM", "Q_NMOS_GSD", "Q_PMOS_GSD", "Q_NPN_BEC", "Q_PNP_BEC", "Crystal", "SW_Push", "SW_SPDT", "TestPoint", "MountingHole"].iter().map(|s| s.to_string()).collect();
    v.extend((1..=20).map(|r| format!("Conn_01x{r:02}")));
    v.extend((1..=20).map(|r| format!("Conn_02x{r:02}_Odd_Even")));
    v
}

const SUPPLIES: [&str; 9] = ["GND", "PWR_FLAG", "+3V3", "+5V", "+12V", "+1V8", "+BATT", "VBUS", "VCC"];

/// The shape that stands for a symbol of KiCad's libraries: the same function on the same pins. The part
/// numbers are those whose maker's datasheet gives this pin order.
fn shape_of(lib: &str, name: &str) -> Option<String> {
    let s = match (lib, name) {
        ("Transistor_FET", "2N7002" | "AO3400A" | "BSS138" | "Q_NMOS_GSD") => "Q_NMOS_GSD",
        ("Transistor_FET", "BSS84" | "AO3401A" | "Q_PMOS_GSD") => "Q_PMOS_GSD",
        ("Transistor_BJT", "MMBTA92" | "MMBT3906" | "BC857") => "Q_PNP_BEC",
        ("Transistor_BJT", "MMBTA42" | "MMBT3904" | "BC847") => "Q_NPN_BEC",
        ("Diode", "BAV99") => "D_Series_AKM",
        ("Diode", "BZT52Bxx") => "D_Zener",
        ("Device" | "Connector_Generic" | "Connector" | "Switch" | "Mechanical", n) => n,
        _ => return None,
    };
    shapes().iter().any(|x| x == s).then(|| s.to_string())
}

/// SourceCraft's own drawing for the symbol `Lib:Name`, under the name `call`; none when it has none.
pub fn symbol(lib_id: &str, call: &str) -> Option<String> {
    let (lib, name) = lib_id.split_once(':')?;
    if lib == "power" {
        return Some(supply(name).write(call));
    }
    // A circuit is known by its own name, whatever library has it.
    Some(chip(name).or_else(|| draw(&shape_of(lib, name)?))?.write(call))
}

/// The parts drawn under their own names.
const PARTS: [&str; 21] = [
    "Diode:BAV99", "Transistor_FET:2N7002", "Transistor_FET:BSS138", "Transistor_FET:AO3400A", "Transistor_FET:BSS84", "Transistor_FET:AO3401A", "Transistor_BJT:MMBT3904", "Transistor_BJT:MMBT3906",
    "Transistor_BJT:BC847", "Transistor_BJT:BC857", "Transistor_BJT:MMBTA42", "Transistor_BJT:MMBTA92", "X:TJA1051T-3", "X:LMR16006X", "X:LMR16006Y", "X:TPS61023", "X:NUP2105L", "X:PESD2CAN",
    "X:Micro_SD_Card_Det_Hirose_DM3AT", "X:RaspberryPi_Pico_W_Debug", "X:TPS61023DRLR",
];

/// Every symbol SourceCraft draws, as a KiCad symbol library.
pub fn library() -> String {
    let mut s = String::from("(kicad_symbol_lib\n\t(version 20241209)\n\t(generator \"sourcecraft\")\n");
    for n in shapes() {
        s.push_str(&format!("\t{}\n", draw(&n).expect("a shape of the list").write(&n)));
    }
    for p in PARTS {
        s.push_str(&format!("\t{}\n", symbol(p, p.split_once(':').map(|x| x.1).unwrap_or(p)).expect("a part of the list")));
    }
    for n in SUPPLIES {
        s.push_str(&format!("\t{}\n", supply(n).write(n)));
    }
    s.push_str(")\n");
    s
}

/// SourceCraft's own 3D model by its name (library/make.py): its file's name and the STEP.
pub fn model(footprint: &str) -> Option<(String, &'static str)> {
    let n = footprint.split_once(':').map(|x| x.1).unwrap_or(footprint);
    MODELS.iter().find(|m| m.0 == n).map(|m| (format!("{n}.step"), m.1))
}

/// SourceCraft's own footprint of that name (whatever library it is asked from), its 3D model named as in `dir`.
pub fn footprint(id: &str, dir: &str) -> Option<String> {
    let n = id.split_once(':').map(|x| x.1).unwrap_or(id);
    FOOTPRINTS.iter().find(|f| f.0 == n).map(|f| f.1.replace("${SOURCECRAFT_3DMODEL_DIR}", dir))
}

/// Write the whole library: `sourcecraft.kicad_sym`, `sourcecraft.pretty`, `sourcecraft.3dshapes`.
pub fn write_library(dir: &std::path::Path) -> Result<(usize, usize, usize), String> {
    let w = |f: std::path::PathBuf, t: &str| std::fs::create_dir_all(f.parent().unwrap_or(dir)).and_then(|_| std::fs::write(&f, t)).map_err(|e| format!("{}: {e}", f.display()));
    let shapes_dir = dir.join("sourcecraft.3dshapes");
    let sym = library();
    w(dir.join("sourcecraft.kicad_sym"), &sym)?;
    let named = crate::cadlib::named_from_project(&shapes_dir);
    for (n, t) in FOOTPRINTS {
        w(dir.join("sourcecraft.pretty").join(format!("{n}.kicad_mod")), &t.replace("${SOURCECRAFT_3DMODEL_DIR}", &named))?;
    }
    for (n, t) in MODELS {
        w(shapes_dir.join(format!("{n}.step")), t)?;
    }
    w(dir.join("LICENSE"), include_str!("../../library/LICENSE"))?;
    Ok((crate::cadlib::items(&sym).into_iter().filter(|i| i.starts_with("(symbol")).count(), FOOTPRINTS.len(), MODELS.len()))
}

/// The pins of a symbol's text.
pub fn pins(symbol: &str) -> Vec<Pin> {
    let mut out = Vec::new();
    let quoted = |t: &str, key: &str| t.find(key).map(|i| &t[i + key.len()..]).and_then(|r| r.find('"').map(|e| r[..e].to_string())).unwrap_or_default();
    for unit in crate::cadlib::items(symbol).into_iter().filter(|u| u.starts_with("(symbol")) {
        let name = quoted(unit, "(symbol \"");
        let u = name.rsplit('_').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
        for p in crate::cadlib::items(unit).into_iter().filter(|p| p.starts_with("(pin ")) {
            let at: Vec<f64> = p.find("(at ").map(|i| &p[i + 4..]).and_then(|r| r.find(')').map(|e| &r[..e])).unwrap_or("").split_whitespace().filter_map(|x| x.parse().ok()).collect();
            let nm = quoted(p, "(name \"");
            out.push(Pin {
                unit: u,
                number: quoted(p, "(number \""),
                name: if nm == "~" { String::new() } else { nm },
                kind: p.split_whitespace().nth(1).unwrap_or("").to_string(),
                x: at.first().copied().unwrap_or(0.0),
                y: at.get(1).copied().unwrap_or(0.0),
            });
        }
    }
    out.sort_by(|a, b| (a.unit, &a.number).cmp(&(b.unit, &b.number)));
    out
}

/// Whether one symbol can take another's place with nothing else changed: the same pin numbers in the
/// same places, of the same kind. What differs in the pins' names is told, not refused.
pub fn fits(old: &str, new: &str) -> Result<Vec<String>, String> {
    let (mut a, mut b) = (pins(old), pins(new));
    for v in [&mut a, &mut b] {
        // What is common to all units belongs to the only one there is.
        v.sort_by(|p, q| (p.unit.max(1), &p.number).cmp(&(q.unit.max(1), &q.number)));
    }
    if a.len() != b.len() {
        return Err(format!("{} pins, the drawing has {}", a.len(), b.len()));
    }
    let mut said = Vec::new();
    for (p, q) in a.iter().zip(&b) {
        let one = p.unit.max(1) == q.unit.max(1);
        if !one || p.number != q.number || (p.x - q.x).abs() > 1e-6 || (p.y - q.y).abs() > 1e-6 {
            return Err(format!("pin {} at {},{} is not where the drawing has {} ({},{})", p.number, p.x, p.y, q.number, q.x, q.y));
        }
        if p.kind != q.kind {
            return Err(format!("pin {} is {}, in the drawing {}", p.number, p.kind, q.kind));
        }
        if p.name != q.name {
            said.push(format!("pin {} is named {}, was {}", p.number, q.name, p.name));
        }
    }
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_is_drawn_with_balanced_brackets_and_its_own_name() {
        for n in shapes() {
            let s = draw(&n).unwrap().write(&n);
            assert_eq!(s.matches('(').count(), s.matches(')').count(), "{n}");
            assert!(s.starts_with(&format!("(symbol \"{n}\"")) && s.contains(&format!("\"{n}_0_1\"")));
        }
    }

    #[test]
    fn a_header_counts_its_pins_from_the_top() {
        let p = pins(&symbol("Connector_Generic:Conn_02x04_Odd_Even", "J").unwrap());
        let at = |n: &str| p.iter().find(|x| x.number == n).map(|x| (x.x, x.y)).unwrap();
        assert_eq!((p.len(), at("1"), at("2"), at("7")), (8, (-5.08, 2.54), (7.62, 2.54), (-5.08, -5.08)));
    }

    #[test]
    fn a_symbol_takes_anothers_place_only_with_its_pins_in_the_same_places() {
        let r = symbol("Device:R", "R").unwrap();
        assert_eq!(fits(&r, &symbol("Device:C", "C").unwrap()), Ok(vec![]));
        assert!(fits(&r, &symbol("Device:D", "D").unwrap()).is_err());
        assert!(fits(&r, &symbol("Device:R_Small", "R").unwrap()).is_err());
        assert!(symbol("Device:Nothing", "X").is_none() && symbol("Regulator_Linear:R", "X").is_none());
    }

    #[test]
    fn a_model_of_our_own_is_a_whole_step_file() {
        let (n, b) = model("Fuse:Fuse_1812_4532Metric").unwrap();
        assert!(n.ends_with(".step") && b.starts_with("ISO-10303-21;") && b.ends_with("END-ISO-10303-21;\n"));
        assert!(model("Fuse:Fuse_0402_1005Metric").is_none());
    }

    #[test]
    fn every_footprint_names_a_model_there_is() {
        for (n, t) in FOOTPRINTS {
            assert_eq!(t.matches('(').count(), t.matches(')').count(), "{n}");
            assert_eq!(t.contains("(model "), MODELS.iter().any(|m| m.0 == *n), "{n}");
        }
        assert!(footprint("Resistor_SMD:R_0603_1608Metric", "D").unwrap().contains("(model \"D/R_0603_1608Metric.step\""));
    }

    #[test]
    fn a_module_has_every_pin_once() {
        let p = pins(&symbol("X:RaspberryPi_Pico_W_Debug", "M").unwrap());
        let mut n: Vec<&str> = p.iter().map(|x| x.number.as_str()).collect();
        n.dedup();
        assert_eq!((p.len(), n.len()), (43, 43));
    }

    #[test]
    fn a_dual_diode_has_the_datasheets_pins() {
        let p = pins(&symbol("Diode:BAV99", "BAV99").unwrap());
        let names: Vec<&str> = p.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(names, ["A", "K", "COM"]);
    }
}
