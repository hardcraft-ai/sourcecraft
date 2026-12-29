// SPDX-License-Identifier: Apache-2.0
//! Whether two names are the same maker's. Sellers write them each in their own way (`Diodes
//! Incorporated`, `Diodes`; `Shenzhen Slkormicro Semicon Co., Ltd.`, `Slkor(SLKORMICRO Elec.)`), and one
//! number may be several makers' part: the original and its copies. Names are the same maker's when
//! they share a word that tells a maker from another.

/// Words many makers have in their names.
const COMMON: &[&str] = &[
    "advanced", "ag", "america", "and", "circuit", "circuits", "co", "company", "components", "component", "connectors", "corp", "corporation", "device",
    "devices", "diode", "elec", "electronic", "electronics", "energy", "first", "formerly", "general", "global", "gmbh", "group", "inc",
    "incorporated", "industries", "industry", "integrated", "international", "limited", "llc", "ltd", "manufacturing", "memory", "micro",
    "new", "north", "nv", "of", "passive", "power", "product", "products", "sales", "semicon", "semiconductor", "semiconductors", "shenzhen",
    "signal", "silicon", "solutions", "storage", "systems", "tech", "technologies", "technology", "the", "united", "usa",
];

/// One maker's words, where its names share none: short names, and makers that became another's.
const SAME: &[&[&str]] = &[
    &["st", "stm", "stmicro", "stmicroelectronics"],
    &["ti", "texas"],
    &["adi", "analog", "maxim", "linear"],
    &["onsemi", "on", "fairchild"],
    &["microchip", "atmel", "micrel", "microsemi"],
    &["infineon", "cypress", "ir", "irf"],
    &["diodes", "diodeszetex", "zetex", "pericom"],
    &["aos", "alpha", "omega"],
    &["slkor", "slkormicro"],
    &["royal", "royalohm", "uniroyal"],
    &["labs", "laboratories", "silabs"],
    &["wurth", "wuerth", "we"],
    &["apex", "weller"],
    &["syntiant", "knowles"],
    &["alps", "alpsalpine"],
    &["fortune", "fortunesemi"],
    &["taisaw", "tst"],
    &["hro", "hroparts"],
    &["renesas", "dialog", "intersil", "idt"],
];

/// A name's words in small letters, without their accents.
fn words(name: &str) -> Vec<String> {
    let plain: String = name
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='å' => 'a',
            'è'..='ë' => 'e',
            'ì'..='ï' => 'i',
            'ò'..='ö' | 'ø' => 'o',
            'ù'..='ü' => 'u',
            c => c,
        })
        .collect();
    plain.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// Whether both names are known and the same maker's.
pub fn same(a: &str, b: &str) -> bool {
    let telling = |name: &str| {
        let all = words(name);
        let t: Vec<String> = all.iter().filter(|w| !COMMON.contains(&w.as_str())).cloned().collect();
        if t.is_empty() { all } else { t }
    };
    let (a, b) = (telling(a), telling(b));
    a.iter().any(|x| b.iter().any(|y| x == y || SAME.iter().any(|g| g.contains(&x.as_str()) && g.contains(&y.as_str()))))
}

/// Whether the names are two makers': both known, and not the same.
pub fn differ(a: &str, b: &str) -> bool {
    !words(a).is_empty() && !words(b).is_empty() && !same(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_maker_is_known_by_the_names_sellers_give_it_and_told_from_another() {
        for (a, b) in [
            ("STMicroelectronics", "ST"),
            ("Diodes Incorporated", "DIODES"),
            ("Diodes", "DiodesZetex"),
            ("Shenzhen Slkormicro Semicon Co., Ltd.", "Slkor(SLKORMICRO Elec.)"),
            ("Stackpole Electronics Inc", "SEI(Stackpole Elec)"),
            ("Würth Elektronik", "Wurth Elektronik"),
            ("UNI-ROYAL", "Royalohm"),
            ("Texas-Instruments", "Texas Instruments"),
            ("Zilog", "Littelfuse/Zilog"),
            ("Alps Alpine", "ALPSALPINE"),
            ("Fortune Semiconductor", "FortuneSemi"),
            ("TST", "Taisaw"),
            ("Korean Hroparts Elec", "HRO"),
            ("General Semiconductor", "General Semiconductor"),
        ] {
            assert!(same(a, b) && !differ(a, b), "{a} and {b}");
        }
        for (a, b) in [
            ("STMicroelectronics", "Shenzhen Slkormicro Semicon Co., Ltd."),
            ("Torex", "UMW(Youtai Semiconductor Co., Ltd.)"),
            ("onsemi", "ROHM Semicon"),
            ("Diodes Incorporated", "SMC Diode Solutions"),
            ("Micron Technology Inc.", "Microne"),
        ] {
            assert!(differ(a, b), "{a} and {b}");
        }
        assert!(!differ("", "ROHM") && !same("", "ROHM"));
    }
}
