// SPDX-License-Identifier: Apache-2.0
// The web pages use FormCraft's table library (github.com/hardcraft-ai/formcraft). It is not kept in this
// repository: web/formcraft.pin names the release and the SHA-256 of each file, and this script fetches the files
// with curl into web/vendor/ (ignored by git) the first time, checks them against the pin every build, and hands
// them to src/web.rs through OUT_DIR. A build that cannot fetch them, or gets other bytes, stops here.
//
// FORMCRAFT_TABLE_DIR=/path/to/formcraft/dist-lib takes the files from a local FormCraft build instead, for trying
// a change in FormCraft before it is released; the sums are then printed, not checked.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const REPO: &str = "https://github.com/hardcraft-ai/formcraft/releases/download";

/// The footprints and 3D models of library/ go into the command: OUT_DIR/library.rs lists them.
fn library(root: &Path) {
    let mut s = String::new();
    for (list, dir, ending) in [("FOOTPRINTS", "sourcecraft.pretty", "kicad_mod"), ("MODELS", "sourcecraft.3dshapes", "step")] {
        let dir = root.join("library").join(dir);
        println!("cargo:rerun-if-changed={}", dir.display());
        let mut files: Vec<PathBuf> = fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == ending)).collect();
        files.sort();
        s.push_str(&format!("pub static {list}: &[(&str, &str)] = &[\n"));
        for f in files {
            println!("cargo:rerun-if-changed={}", f.display());
            s.push_str(&format!("    ({:?}, include_str!({:?})),\n", f.file_stem().unwrap().to_str().unwrap(), fs::canonicalize(&f).unwrap().to_str().unwrap()));
        }
        s.push_str("];\n");
    }
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("library.rs"), s).unwrap();
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    library(&root);
    let pin_path = root.join("web/formcraft.pin");
    println!("cargo:rerun-if-changed={}", pin_path.display());
    println!("cargo:rerun-if-env-changed=FORMCRAFT_TABLE_DIR");
    let pin = fs::read_to_string(&pin_path).unwrap_or_else(|e| panic!("{}: {e}", pin_path.display()));
    let mut version = String::new();
    let mut files = Vec::new();
    for line in pin.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut w = line.split_whitespace();
        match (w.next(), w.next()) {
            (Some("version"), Some(v)) => version = v.to_string(),
            (Some(name), Some(sum)) => files.push((name.to_string(), sum.to_lowercase())),
            _ => panic!("web/formcraft.pin: cannot read the line {line:?}"),
        }
    }
    assert!(!version.is_empty(), "web/formcraft.pin: no version line");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let local = env::var("FORMCRAFT_TABLE_DIR").ok().filter(|d| !d.is_empty());
    let vendor = root.join("web/vendor").join(&version);
    for (name, sum) in &files {
        let bytes = if let Some(dir) = &local {
            let p = Path::new(dir).join(name);
            println!("cargo:rerun-if-changed={}", p.display());
            let b = fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            println!("cargo:warning=FormCraft {name} from {dir}, sha256 {} (not the pinned {version})", hex(&sha256(&b)));
            b
        } else {
            let p = vendor.join(name);
            println!("cargo:rerun-if-changed={}", p.display());
            let ok = |b: &[u8]| hex(&sha256(b)) == *sum;
            match fs::read(&p) {
                Ok(b) if ok(&b) => b,
                _ => {
                    fs::create_dir_all(&vendor).unwrap();
                    let url = format!("{REPO}/{version}/{name}");
                    let tmp = vendor.join(format!("{name}.part"));
                    let st = Command::new("curl").args(["-fsSL", "--retry", "3", "-o"]).arg(&tmp).arg(&url).status();
                    match st {
                        Ok(s) if s.success() => {}
                        _ => panic!("could not fetch {url} (curl); the web pages need it, see web/formcraft.pin"),
                    }
                    let b = fs::read(&tmp).unwrap();
                    if !ok(&b) {
                        let _ = fs::remove_file(&tmp);
                        panic!("{url}: sha256 {} is not the pinned {sum}", hex(&sha256(&b)));
                    }
                    fs::rename(&tmp, &p).unwrap();
                    b
                }
            }
        };
        fs::write(out.join(name), bytes).unwrap();
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// SHA-256 (FIPS 180-4), enough for checking a few files at build time.
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}
