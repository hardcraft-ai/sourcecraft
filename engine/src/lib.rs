// SPDX-License-Identifier: Apache-2.0
//! SourceCraft: component watch for hardware makers. An organisation's parts catalogue (the parts it
//! uses and prefers, sellers' offers and their history, stock on its shelves, what its projects need),
//! public facts about parts (package, marking, footprint, lifecycle, each with where it was read),
//! and warnings when a part in a product in production is about to be lost. Part of hardcraft.ai.

pub mod boardlib;
pub mod bom;
pub mod cadlib;
pub mod catalog;
pub mod db;
pub mod digest;
pub mod fabs;
pub mod facts;
pub mod json;
pub mod life;
pub mod lookup;
pub mod makers;
pub mod money;
pub mod partslib;
pub mod preferred;
pub mod products;
pub mod publish;
pub mod replace;
pub mod sellers;
pub mod settings;
pub mod store;
pub mod symlib;
pub mod time;
pub mod transfer;
pub mod trend;
pub mod web;

use std::path::PathBuf;

/// Where the catalogues are: `SOURCECRAFT_HOME`, else `~/SourceCraft`.
pub fn home() -> PathBuf {
    match std::env::var("SOURCECRAFT_HOME") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => {
            let h = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into());
            PathBuf::from(h).join("SourceCraft")
        }
    }
}

/// The version as it is told: the number, and the commit a release was built from
/// (`SOURCECRAFT_COMMIT` when the command is built, as the release run sets it).
pub fn version() -> String {
    match option_env!("SOURCECRAFT_COMMIT") {
        Some(c) if !c.is_empty() => format!("{} (commit {})", env!("CARGO_PKG_VERSION"), &c[..c.len().min(7)]),
        _ => format!("{} (a local build)", env!("CARGO_PKG_VERSION")),
    }
}

/// The catalogue used when none is named: `SOURCECRAFT_ORG`, else `org` in `<home>/settings.json`.
pub fn default_org() -> Option<String> {
    if let Ok(o) = std::env::var("SOURCECRAFT_ORG") {
        if !o.is_empty() {
            return Some(o);
        }
    }
    let t = std::fs::read_to_string(home().join("settings.json")).ok()?;
    json::Json::parse(&t).ok()?.get("org")?.as_str().filter(|o| !o.is_empty()).map(String::from)
}
