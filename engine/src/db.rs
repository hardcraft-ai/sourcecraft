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

/// The version of the tables this engine makes and expects.
pub const VERSION: &str = "1";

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

    /// The version of the tables there; an error that says what to do when there are none.
    pub fn hello(&self) -> Result<String, String> {
        match self.text("select value from meta where key = 'version'") {
            Ok(v) if !v.trim().is_empty() => Ok(v.trim().to_string()),
            Ok(_) => Err("the database has no SourceCraft tables yet: sourcecraft db init".into()),
            Err(e) if e.contains("does not exist") => Err("the database has no SourceCraft tables yet: sourcecraft db init".into()),
            Err(e) => Err(e),
        }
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

    /// Make the tables, or bring them up to this engine's version. Safe to run again.
    pub fn init(&self) -> Result<(), String> {
        let mut sql = format!("begin;\ncreate schema if not exists \"{}\";\n", self.schema);
        sql.push_str(TABLES);
        for (tbl, a, b) in [("part", "org", "id"), ("doc", "org", "name"), ("fact", "maker", "mpn"), ("digest", "maker", "mpn")] {
            sql.push_str(&format!(
                "create or replace function keep_{tbl}() returns trigger language plpgsql set search_path = \"{schema}\" as $keep$
begin
  if tg_op = 'UPDATE' and old.body::text = new.body::text then return null; end if;
  insert into history (who, tbl, op, k1, k2, version, body) values (current_setting('sourcecraft.who', true), '{tbl}', tg_op, old.{a}, old.{b}, old.version, old.body::text);
  return null;
end $keep$;
create or replace trigger keep_{tbl} after update or delete on {tbl} for each row execute function keep_{tbl}();\n",
                schema = self.schema
            ));
        }
        sql.push_str(VIEWS);
        sql.push_str(&format!("insert into meta (key, value) values ('version', '{VERSION}') on conflict (key) do update set value = excluded.value;\ncommit"));
        self.run(&sql)
    }
}

/// The tables. A catalogue's part, a whole document of it (stock, needs, products, watch,
/// settings), a line of a part's price history; a public fact; a digest. `body` is the same JSON
/// (or Markdown) the files hold, `version` counts its changes so that two sessions cannot write
/// over each other unseen, and what a row was before a change goes to `history`.
const TABLES: &str = "
create table if not exists meta (key text primary key, value text not null);
create table if not exists org (org text primary key, made timestamptz not null default now());
create table if not exists part (org text not null references org on delete cascade, id text not null, body json not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (org, id));
create table if not exists doc (org text not null references org on delete cascade, name text not null, body json not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (org, name));
create table if not exists price (n bigserial primary key, org text not null references org on delete cascade, part text not null, body json not null);
create index if not exists price_part on price (org, part, n);
create table if not exists fact (maker text not null, mpn text not null, body json not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (maker, mpn));
create table if not exists digest (maker text not null, mpn text not null, body text not null,
  version integer not null default 1, changed timestamptz not null default now(), primary key (maker, mpn));
create table if not exists change (n bigserial primary key, at timestamptz not null default now(), org text, who text, message text not null);
create table if not exists history (n bigserial primary key, at timestamptz not null default now(), who text, tbl text not null, op text not null,
  k1 text not null, k2 text not null, version integer, body text);
create index if not exists history_row on history (tbl, k1, k2, n);
";

/// Views for asking in SQL (a dashboard, a report): the JSON's fields as columns.
const VIEWS: &str = "
create or replace view parts as
  select org, id, body->>'mpn' as mpn, body->>'maker' as maker, body->>'description' as description, body->>'package' as package,
         body->>'lifecycle' as lifecycle, coalesce(body->>'preferred', 'false') = 'true' as preferred, body->>'datasheet' as datasheet, changed
  from part;
create or replace view offers as
  select p.org, p.id as part, p.body->>'mpn' as mpn, s->>'seller' as seller, s->>'code' as code, s->>'stock' as stock, s->>'moq' as moq,
         s->>'currency' as currency, s->'breaks'->0->>1 as price, s->>'seen' as seen
  from part p, json_array_elements(case when json_typeof(p.body->'sources') = 'array' then p.body->'sources' else '[]'::json end) s;
create or replace view prices as
  select org, part, body->>'at' as at, body->>'seller' as seller, body->>'code' as code, body->>'stock' as stock,
         body->>'currency' as currency, body->'breaks'->0->>1 as price
  from price;
create or replace view lots as
  select d.org, l->>'id' as id, l->>'part' as part, l->>'qty' as qty, l->>'left' as remaining, l->>'place' as place, l->>'seller' as seller,
         l->>'order' as order_no, l->>'date' as date, l->>'price' as price, l->>'currency' as currency
  from doc d, json_array_elements(case when json_typeof(d.body->'lots') = 'array' then d.body->'lots' else '[]'::json end) l
  where d.name = 'stock';
create or replace view needs as
  select d.org, n->>'id' as id, n->>'project' as project, n->>'part' as part, n->>'qty' as qty, n->>'order' as order_no, n->>'note' as note
  from doc d, json_array_elements(case when json_typeof(d.body->'needs') = 'array' then d.body->'needs' else '[]'::json end) n
  where d.name = 'needs';
create or replace view facts as
  select maker, mpn, body->>'description' as description, body->'package'->>'name' as package, body->>'lifecycle' as lifecycle, changed
  from fact;
";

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
