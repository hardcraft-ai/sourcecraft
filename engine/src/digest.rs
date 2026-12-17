// SPDX-License-Identifier: Apache-2.0
//! A part's datasheet, read once and written down: one Markdown file per part,
//! `digests/<Maker>/<NUMBER>.md`, in the reader's own words. The next one who needs the part reads
//! the digest and opens the datasheet only for what the digest says it left out.
//!
//! The digests are the user's own notes: they live beside the catalogues (`<home>/digests`, or
//! `SOURCECRAFT_DIGESTS`), not in the public facts. The first lines are fixed so that a digest can
//! be told from any other note:
//!
//! ```text
//! # TPS62840DLCR (Texas Instruments)
//! Datasheet: https://www.ti.com/lit/ds/symlink/tps62840.pdf
//! Read: 2026-12-07
//! ```

use crate::facts::slug;
use std::path::{Path, PathBuf};

/// Where the digests are: `SOURCECRAFT_DIGESTS`, else `<home>/digests`.
pub fn dir() -> PathBuf {
    match std::env::var("SOURCECRAFT_DIGESTS") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => crate::home().join("digests"),
    }
}

/// Where the digest of a part is written: in the maker's folder as the digests or the facts
/// already name it.
pub fn path(dir: &Path, maker: &str, mpn: &str) -> PathBuf {
    dir.join(crate::facts::maker_folder(&[dir, &crate::facts::dir()], maker)).join(format!("{}.md", slug(mpn)))
}

/// Every digest under a directory.
pub fn all(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for m in crate::store::subdirs(dir) {
        out.extend(crate::store::files(&m, "md"));
    }
    out
}

fn of_number(dir: &Path, mpn: &str) -> Vec<(String, PathBuf)> {
    let want = slug(mpn).to_lowercase();
    let maker = |f: &Path| f.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    all(dir).into_iter().filter(|f| f.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == want)).map(|f| (maker(&f), f)).collect()
}

/// The digest of a part by its number (case ignored): the maker's when it is named, as a number
/// may be several makers' part, else the first there is.
pub fn find(dir: &Path, mpn: &str, maker: Option<&str>) -> Option<PathBuf> {
    of_number(dir, mpn).into_iter().find(|(m, _)| !crate::makers::differ(m, maker.unwrap_or(""))).map(|(_, f)| f)
}

/// The makers with a digest of a number, as their folders are named.
pub fn makers(dir: &Path, mpn: &str) -> Vec<String> {
    of_number(dir, mpn).into_iter().map(|(m, _)| m).collect()
}

/// The line `Key: value` among the first lines of a digest.
pub fn head(text: &str, key: &str) -> String {
    text.lines().take(12).find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(':')).map(|v| v.trim().to_string())).unwrap_or_default()
}

/// What is wrong with a digest; empty when nothing.
pub fn check(file: &Path, text: &str) -> Vec<String> {
    let mut bad = Vec::new();
    let stem = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let title = text.lines().next().unwrap_or("");
    match title.strip_prefix("# ") {
        Some(t) if slug(t.split_whitespace().next().unwrap_or("")).eq_ignore_ascii_case(&stem) => {}
        _ => bad.push(format!("the first line is not '# {stem} (Maker)'")),
    }
    if !head(text, "Datasheet").starts_with("http") {
        bad.push("no 'Datasheet: https://…' line under the title: the document that was read".into());
    }
    // The date first; what follows it (the datasheet's revision, which copy was read) is free.
    let read = head(text, "Read");
    let date = read.get(..10).unwrap_or("");
    if !(date.len() == 10 && date.bytes().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == b'-' } else { c.is_ascii_digit() }) && read[10..].chars().next().is_none_or(|c| c == ' ')) {
        bad.push("no 'Read: YYYY-MM-DD' line under the title: when it was read".into());
    }
    if text.lines().filter(|l| l.starts_with("## ")).count() < 2 {
        bad.push("no sections (## …): a digest says at least what the part is and how it is used".into());
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_is_found_by_its_number_and_checked_by_its_first_lines() {
        let d = std::env::temp_dir().join(format!("sourcecraft-digest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = path(&d, "Texas Instruments", "TPS62840DLCR");
        assert!(f.ends_with("Texas-Instruments/TPS62840DLCR.md"));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let good = "# TPS62840DLCR (Texas Instruments)\nDatasheet: https://example.com/d.pdf\nRead: 2026-12-07 (rev. C, as printed)\n\n## What it is\nA buck.\n\n## Using it\nAn inductor.\n";
        std::fs::write(&f, good).unwrap();
        assert_eq!(find(&d, "tps62840dlcr", None), Some(f.clone()));
        assert!(check(&f, good).is_empty());
        assert!(head(good, "Read").starts_with("2026-12-07"));
        let why = check(&f, "# Notes\nsome text\n").join("; ");
        for w in ["first line", "Datasheet", "Read", "sections"] {
            assert!(why.contains(w), "{w} in {why}");
        }
    }
}
