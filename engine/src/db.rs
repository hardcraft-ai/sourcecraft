// SPDX-License-Identifier: Apache-2.0
//! PostgreSQL as the store, for an organisation that wants its catalogues, the facts and the
//! digests in one place for every machine and every session, and wants to ask them in SQL.
//!
//! The database is asked through the `psql` command, the way the sellers are asked through `curl`
//! and the history is kept with `git`: the engine itself stays without dependencies. One `psql`
//! runs for as long as the command does. A statement is written to it followed by an echo of a
//! mark, and what comes out before the mark is the statement's answer; every statement answers
//! with at most one JSON value. On a fault `psql` stops (`ON_ERROR_STOP`) and what it said is the
//! error; the next statement starts a new one.
//!
//! Where: `SOURCECRAFT_DB`, else `db` in `<home>/settings.json`: a connection address as `psql`
//! takes it (`postgresql://user@host/database?sslmode=verify-full`). The password is never in the
//! settings: `PGPASSWORD`, `~/.pgpass`, or on a Mac the Keychain entry `sourcecraft-pg`.
//! The tables live in a schema of their own (`sourcecraft`, `SOURCECRAFT_SCHEMA` to change).

use crate::json::Json;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

/// The migrations this engine knows, in order: each takes the schema one step on, once. A migration
/// once run is never changed; a change is a new one. `0001` is the store as it was before
/// migrations, so that a database made then is taken up where it is.
pub const MIGRATIONS: &[(u32, &str, &str)] = &[
    (1, "0001_json_store", include_str!("../migrations/0001_json_store.sql")),
    (2, "0002_relational", include_str!("../migrations/0002_relational.sql")),
    (3, "0003_json_api", include_str!("../migrations/0003_json_api.sql")),
    (4, "0004_move_json", include_str!("../migrations/0004_move_json.sql")),
    (5, "0005_fk_indexes", include_str!("../migrations/0005_fk_indexes.sql")),
    (6, "0006_warning_slack", include_str!("../migrations/0006_warning_slack.sql")),
    (7, "0007_fact_number", include_str!("../migrations/0007_fact_number.sql")),
    (8, "0008_offer_maker", include_str!("../migrations/0008_offer_maker.sql")),
    (9, "0009_quote_fab", include_str!("../migrations/0009_quote_fab.sql")),
    (10, "0010_drawings", include_str!("../migrations/0010_drawings.sql")),
];

/// The last migration this engine knows: the schema it works with.
pub fn latest() -> u32 {
    MIGRATIONS.last().map(|m| m.0).unwrap_or(0)
}

/// A migration's checksum (FNV-1a, 64 bits, as hex): what was run is what this engine has.
pub fn checksum(sql: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in sql.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

pub struct Db {
    pub address: String,
    pub schema: String,
    session: Mutex<Option<Session>>,
}

struct Session {
    child: Child,
    stdin: ChildStdin,
    out: BufReader<ChildStdout>,
    err: Arc<Mutex<String>>,
    n: u64,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The database's address when one is set: `SOURCECRAFT_DB`, else `db` in `<home>/settings.json`.
/// `SOURCECRAFT_DB=files` keeps to the files whatever the settings say.
pub fn address() -> Option<String> {
    if let Ok(a) = std::env::var("SOURCECRAFT_DB") {
        let a = a.trim().to_string();
        if !a.is_empty() {
            return if matches!(a.as_str(), "files" | "none" | "-") { None } else { Some(a) };
        }
    }
    setting("db")
}

fn setting(key: &str) -> Option<String> {
    let t = std::fs::read_to_string(crate::home().join("settings.json")).ok()?;
    Json::parse(&t).ok()?.get(key)?.as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn schema_name() -> String {
    let s = std::env::var("SOURCECRAFT_SCHEMA").ok().filter(|s| !s.is_empty()).or_else(|| setting("schema")).unwrap_or_else(|| "sourcecraft".into());
    // A name that needs no quoting, so that it can stand in a statement as it is.
    if !s.is_empty() && s.len() <= 48 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit()) {
        s
    } else {
        "sourcecraft".into()
    }
}

/// The database, when the store is one.
pub fn get() -> Option<&'static Db> {
    static DB: OnceLock<Option<Db>> = OnceLock::new();
    DB.get_or_init(|| address().map(|address| Db { address, schema: schema_name(), session: Mutex::new(None) })).as_ref()
}

/// A text as a value in a statement. Its bytes go in hex, so nothing in it is read as SQL or as
/// one of psql's own commands.
pub fn lit(s: &str) -> String {
    let mut h = String::with_capacity(s.len() * 2 + 40);
    h.push_str("convert_from(decode('");
    for b in s.bytes() {
        h.push(char::from_digit((b >> 4) as u32, 16).unwrap());
        h.push(char::from_digit((b & 15) as u32, 16).unwrap());
    }
    h.push_str("','hex'),'UTF8')");
    h
}

/// A JSON value as a value in a statement, written the way the engine writes it (the order of
/// the fields is kept: the column is `json`, not `jsonb`).
pub fn jlit(j: &Json) -> String {
    format!("{}::json", lit(&j.write()))
}

/// The psql to run: `SOURCECRAFT_PSQL`, the one on the path, or one where a Mac's package
/// managers put it (a job started by the system has a short path).
fn psql() -> String {
    if let Ok(p) = std::env::var("SOURCECRAFT_PSQL") {
        if !p.is_empty() {
            return p;
        }
    }
    let on_path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).any(|d| d.join("psql").is_file() || d.join("psql.exe").is_file())).unwrap_or(false);
    if !on_path {
        for c in ["/opt/homebrew/opt/libpq/bin/psql", "/usr/local/opt/libpq/bin/psql", "/opt/homebrew/bin/psql", "/usr/local/bin/psql", "/Applications/Postgres.app/Contents/Versions/latest/bin/psql", "/usr/bin/psql"] {
            if std::path::Path::new(c).is_file() {
                return c.to_string();
            }
        }
    }
    "psql".into()
}

/// Who is writing, for the record of changes: the user and the machine.
fn who() -> String {
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    let host = Command::new("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    format!("{user}@{host}")
}

/// What psql said, without its own line numbers.
fn said(err: &str) -> String {
    let lines: Vec<&str> = err.lines().map(|l| l.find("ERROR:").or_else(|| l.find("FATAL:")).map(|i| &l[i..]).unwrap_or(l).trim()).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        "the database gave no answer".into()
    } else {
        lines.join("; ")
    }
}

impl Session {
    fn start(db: &Db) -> Result<Session, String> {
        let exe = psql();
        let mut c = Command::new(&exe);
        c.args(["-X", "-q", "-A", "-t", "-w", "-v", "ON_ERROR_STOP=1", "-P", "pager=off", "-d", &db.address]);
        c.env("PGAPPNAME", "sourcecraft").env("PGCONNECT_TIMEOUT", "10").env("PGOPTIONS", "-c client_min_messages=warning");
        if std::env::var_os("PGPASSWORD").is_none() && cfg!(target_os = "macos") {
            if let Ok(o) = Command::new("security").args(["find-generic-password", "-s", "sourcecraft-pg", "-w"]).output() {
                let pw = String::from_utf8_lossy(&o.stdout).trim().to_string();
                if o.status.success() && !pw.is_empty() {
                    c.env("PGPASSWORD", pw);
                }
            }
        }
        let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("psql ({exe}): {e}. The database is asked with PostgreSQL's psql command: install it (libpq), or name it in SOURCECRAFT_PSQL"))?;
        let stdin = child.stdin.take().ok_or("psql: no input")?;
        let out = BufReader::new(child.stdout.take().ok_or("psql: no output")?);
        let err = Arc::new(Mutex::new(String::new()));
        if let Some(mut e) = child.stderr.take() {
            let err = err.clone();
            std::thread::spawn(move || {
                let mut b = [0u8; 4096];
                while let Ok(n) = e.read(&mut b) {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut s) = err.lock() {
                        s.push_str(&String::from_utf8_lossy(&b[..n]));
                    }
                }
            });
        }
        let mut s = Session { child, stdin, out, err, n: 0 };
        s.run(&format!("select set_config('search_path', '{}', false), set_config('sourcecraft.who', {}, false)", db.schema, lit(&who())))?;
        Ok(s)
    }

    /// One statement (or several, as one script), and what it printed.
    fn run(&mut self, sql: &str) -> Result<String, String> {
        self.n += 1;
        let mark = format!("--sourcecraft-{}-{}--", std::process::id(), self.n);
        let sent = write!(self.stdin, "{sql}\n;\n\\echo {mark}\n").and_then(|_| self.stdin.flush());
        let mut got = String::new();
        if sent.is_ok() {
            loop {
                let mut line = String::new();
                match self.out.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if line.trim_end_matches(['\n', '\r']) == mark {
                            return Ok(got);
                        }
                        got.push_str(&line);
                    }
                }
            }
        }
        // psql stopped: what it said is why. It has a moment to say it all.
        let _ = self.child.wait();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let e = self.err.lock().map(|s| s.clone()).unwrap_or_default();
        Err(said(&e))
    }
}

impl Db {
    /// Run a statement; its answer as text. A session that was lost while idle is started again
    /// once.
    pub fn text(&self, sql: &str) -> Result<String, String> {
        let mut held = self.session.lock().map_err(|_| "the database session is broken".to_string())?;
        for attempt in 0..2 {
            let fresh = held.is_none();
            if fresh {
                *held = Some(Session::start(self)?);
            }
            match held.as_mut().unwrap().run(sql) {
                Ok(t) => return Ok(t),
                Err(e) => {
                    *held = None;
                    let lost = e.contains("server closed the connection") || e.contains("connection to server was lost") || e.contains("no answer");
                    if fresh || !lost || attempt == 1 {
                        return Err(format!("database: {e}"));
                    }
                }
            }
        }
        Err("database: no answer".into())
    }

    /// Run a statement that answers with one JSON value, or with nothing.
    pub fn ask(&self, sql: &str) -> Result<Option<Json>, String> {
        let t = self.text(sql)?;
        let t = t.trim();
        if t.is_empty() {
            return Ok(None);
        }
        Json::parse(t).map(Some).map_err(|e| format!("database: an answer that is not JSON ({e})"))
    }

    pub fn run(&self, sql: &str) -> Result<(), String> {
        self.text(sql).map(|_| ())
    }

    /// The migration the database is at; an error that says what to do when it is not the one this
    /// engine works with.
    pub fn hello(&self) -> Result<String, String> {
        let at = self.at()?;
        let want = latest();
        match at {
            None => Err("the database has no SourceCraft tables yet: sourcecraft db init".into()),
            Some(n) if n < want => Err(format!("the database is at migration {n} of {want}: sourcecraft db migrate (a copy first: pg_dump)")),
            Some(n) if n > want => Err(format!("the database is at migration {n}, newer than this engine knows ({want}): update sourcecraft")),
            Some(n) => Ok(n.to_string()),
        }
    }

    /// The last migration run here: none when there are no tables; 1 for a store made before
    /// migrations.
    pub fn at(&self) -> Result<Option<u32>, String> {
        let has = self.text("select (to_regclass('migration') is not null)::int || ',' || (to_regclass('meta') is not null)::int")?;
        Ok(match has.trim() {
            "1,1" | "1,0" => self.text("select coalesce(max(n), 0) from migration")?.trim().parse().ok().filter(|n| *n > 0).or(Some(1)),
            "0,1" => Some(1),
            _ => None,
        })
    }

    /// The address without a password and without its options, for saying where the store is.
    pub fn place(&self) -> String {
        let a = self.address.split('?').next().unwrap_or("").to_string();
        let a = &a;
        let masked = match (a.find("://"), a.find('@')) {
            (Some(i), Some(at)) if at > i => match a[i + 3..at].find(':') {
                Some(c) => format!("{}:***{}", &a[..i + 3 + c], &a[at..]),
                None => a.clone(),
            },
            _ => a.split_whitespace().map(|w| if w.starts_with("password=") { "password=***" } else { w }).collect::<Vec<_>>().join(" "),
        };
        format!("{masked} (schema {})", self.schema)
    }

    /// Make the tables, or take them up to this engine's last migration: each one not run yet, in
    /// order, each in one transaction with its record. Safe to run again. A migration that fails
    /// leaves the database as it was before it, and says why. What was run is told.
    pub fn init(&self) -> Result<Vec<String>, String> {
        self.run(&format!(
            "create schema if not exists \"{schema}\";
             create table if not exists migration (n integer primary key, name text not null, checksum text not null,
               applied timestamptz not null default now(), who text);
             insert into migration (n, name, checksum, who)
               select 1, '{name}', '{sum}', 'taken up: made before migrations' where to_regclass('meta') is not null
               and not exists (select 1 from migration)",
            schema = self.schema,
            name = MIGRATIONS[0].1,
            sum = checksum(MIGRATIONS[0].2)
        ))?;
        let done = self.ask("select coalesce(json_agg(json_build_object('n', n, 'sum', checksum) order by n), '[]') from migration")?.unwrap_or(Json::Arr(vec![]));
        let mut ran = Vec::new();
        for d in done.as_arr() {
            let n = d.get("n").and_then(|v| v.as_f64()).unwrap_or(0.0) as u32;
            match MIGRATIONS.iter().find(|m| m.0 == n) {
                None => return Err(format!("the database has migration {n}, newer than this engine knows ({}): update sourcecraft", latest())),
                Some(m) if n > 1 && d.get("sum").and_then(|v| v.as_str()) != Some(checksum(m.2).as_str()) => {
                    return Err(format!("migration {} in the database is not the one this engine has: it was changed after it ran", m.1));
                }
                _ => {}
            }
        }
        let have: Vec<u32> = done.as_arr().iter().filter_map(|d| d.get("n").and_then(|v| v.as_f64())).map(|n| n as u32).collect();
        for (n, name, sql) in MIGRATIONS.iter().filter(|m| !have.contains(&m.0)) {
            self.run(&format!(
                "begin;\n{sql}\n;\ninsert into migration (n, name, checksum, who) values ({n}, '{name}', '{}', current_setting('sourcecraft.who', true));\ncommit",
                checksum(sql)
            ))
            .map_err(|e| format!("migration {name}: {e} (nothing of it was kept)"))?;
            ran.push(name.to_string());
        }
        Ok(ran)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_goes_into_a_statement_as_hex_and_psqls_own_words_are_cut_from_a_fault() {
        assert_eq!(lit("a'b"), "convert_from(decode('612762','hex'),'UTF8')");
        assert_eq!(lit(""), "convert_from(decode('','hex'),'UTF8')");
        assert!(jlit(&Json::obj(vec![("a", 1.0.into())])).ends_with("::json"));
        assert_eq!(said("psql:<stdin>:3: ERROR:  relation \"meta\" does not exist\nLINE 1: select 1\n"), "ERROR:  relation \"meta\" does not exist; LINE 1: select 1");
        let d = Db { address: "postgresql://me:secret@host/db?sslmode=require".into(), schema: "sourcecraft".into(), session: Mutex::new(None) };
        assert_eq!(d.place(), "postgresql://me:***@host/db (schema sourcecraft)");
    }
}
