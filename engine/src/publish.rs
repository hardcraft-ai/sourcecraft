// SPDX-License-Identifier: Apache-2.0
//! Publishing the pages: written out as `sourcecraft web` writes them and copied to a web server's
//! folder over ssh (`host:/path`), the folder swapped whole so that no visitor sees half a page. Where
//! a catalogue's pages go is this machine's to say (`publish` in `<home>/settings.json`, one place per
//! catalogue): its ssh key is what lets the copy in. A change made from the pages or by choosing a
//! candidate publishes them again at once.

use crate::catalog::Catalog;
use crate::json::Json;
use std::path::Path;
use std::process::Command;

fn settings() -> Json {
    std::fs::read_to_string(crate::home().join("settings.json")).ok().and_then(|t| Json::parse(&t).ok()).unwrap_or_else(|| Json::obj(vec![]))
}

/// Where a catalogue's pages are published, when this machine says.
pub fn target(org: &str) -> Option<String> {
    settings().get("publish").and_then(|p| p.get(org)).and_then(|t| t.as_str()).map(String::from).filter(|t| !t.is_empty())
}

/// A place to publish to: `host:/folder` or `user@host:/folder`, plain names only (it goes into a
/// command run on the server).
pub fn valid(t: &str) -> Result<(String, String), String> {
    let (host, path) = t.split_once(':').ok_or("host:/folder, such as root@web.example:/var/www/parts")?;
    let plain = |s: &str, extra: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c) || extra.contains(c));
    if !plain(host, "@") || !path.starts_with('/') || !plain(path, "/") || path.contains("..") || path.trim_end_matches('/').is_empty() {
        return Err(format!("{t}: host:/folder with plain names only (letters, digits, - . _)"));
    }
    Ok((host.to_string(), path.trim_end_matches('/').to_string()))
}

/// Set or clear (`none`) where this machine publishes a catalogue's pages.
pub fn set_target(org: &str, value: &str) -> Result<String, String> {
    let mut s = settings();
    let mut p = s.get("publish").cloned().unwrap_or_else(|| Json::obj(vec![]));
    let said = if matches!(value, "none" | "") {
        if let Json::Obj(v) = &mut p {
            v.retain(|(k, _)| k != org);
        }
        format!("publish: {org}'s pages are not published from this machine")
    } else {
        valid(value)?;
        p.set(org, value.into());
        format!("publish: {org}'s pages go to {value} after every change made from them")
    };
    s.set("publish", p);
    let f = crate::home().join("settings.json");
    std::fs::create_dir_all(crate::home()).map_err(|e| e.to_string())?;
    std::fs::write(&f, s.pretty()).map_err(|e| format!("{}: {e}", f.display()))?;
    Ok(said)
}

/// Write the catalogue's pages into a folder.
pub fn write_pages(cat: &Catalog, dir: &Path) -> Result<usize, String> {
    let b = crate::web::bundle(cat, &crate::facts::dir(), false);
    crate::web::export(dir, &b)?;
    crate::web::export_lib(dir, cat, &b)?;
    Ok(b.get("parts").map(|p| p.as_arr().len()).unwrap_or(0))
}

/// Publish the pages where this machine says. None when it says nowhere.
pub fn publish(cat: &Catalog) -> Result<Option<String>, String> {
    let Some(t) = target(&cat.org) else { return Ok(None) };
    let (host, path) = valid(&t)?;
    let dir = std::env::temp_dir().join(format!("sourcecraft-publish-{}-{}", cat.org, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let n = write_pages(cat, &dir);
    let run = |c: &mut Command| -> Result<(), String> {
        let o = c.output().map_err(|e| e.to_string())?;
        if o.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
        }
    };
    let ssh = |what: String| run(Command::new("ssh").args(["-o", "BatchMode=yes", &host, &what]));
    let done = n.and_then(|n| {
        ssh(format!("rm -rf {path}.uusi && mkdir -p {path}.uusi"))?;
        run(Command::new("scp").args(["-o", "BatchMode=yes", "-rq"]).arg(format!("{}/.", dir.display())).arg(format!("{host}:{path}.uusi/")))?;
        ssh(format!("rm -rf {path}.vanha; if [ -d {path} ]; then mv {path} {path}.vanha; fi; mv {path}.uusi {path} && rm -rf {path}.vanha"))?;
        Ok(n)
    });
    let _ = std::fs::remove_dir_all(&dir);
    done.map(|n| Some(format!("{n} parts of {} published to {t}", cat.org))).map_err(|e| format!("publishing to {t}: {e}"))
}

/// After a change: publish when this machine says where, and say what came of it (a failure is told,
/// the change stands).
pub fn after_change(cat: &Catalog) -> Option<String> {
    match publish(cat) {
        Ok(said) => said,
        Err(e) => Some(format!("not published: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_to_publish_is_a_host_and_a_plain_folder() {
        assert_eq!(valid("root@10.10.10.25:/var/www/sourcecraft.homeros.net/").unwrap(), ("root@10.10.10.25".to_string(), "/var/www/sourcecraft.homeros.net".to_string()));
        assert!(valid("web:/srv/parts").is_ok());
        for bad in ["/var/www", "host:var/www", "host:/", "host:/a b", "host:/a;rm", "host:/a/../b", "ho st:/a", "host:/a$(x)"] {
            assert!(valid(bad).is_err(), "{bad}");
        }
    }
}
