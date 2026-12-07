# A database as the store

By default SourceCraft keeps everything in files: a catalogue is a folder of JSON files in a git repository of its
own, the facts and the digests are folders beside it. That needs nothing installed and is the way to begin.

An organisation that works from several machines, or has several people and assistants writing at once, can keep
the same things in a PostgreSQL database instead. Every command works the same; only the place changes. What the
database adds:

- one store for every machine and every session, with no pulling and pushing of repositories between them,
- two writers cannot write over each other unseen (see "Versions" below),
- the catalogue can be asked in SQL, for a dashboard or a report (see "Views"),
- a record of who changed what and when, and what every row was before each change.

The files stay the form in which things come and go: a home of files is taken into the database, the database is
written out as a home of files, and the public facts are written out as files for the public repository.

## Setting it up

1. A PostgreSQL 14 or newer, a database in it and a user that owns the database. SourceCraft makes its tables in
   a schema of its own (`sourcecraft`), so the database may be shared with other things.
2. The `psql` command on every machine that runs `sourcecraft` (it comes with PostgreSQL; alone it is the package
   `libpq` or `postgresql-client`). SourceCraft asks the database through it, the way it asks the sellers through
   `curl`: the engine itself has no dependencies. `SOURCECRAFT_PSQL` names it when it is not on the path.
3. The address, in `SOURCECRAFT_DB` or as `db` in `~/SourceCraft/settings.json`, in the form `psql` takes:

   ```json
   { "org": "acme", "db": "postgresql://sourcecraft@db.example.org/sourcecraft?sslmode=verify-full" }
   ```

   The password is not written there. It comes from `PGPASSWORD`, from `~/.pgpass`, or on a Mac from the Keychain
   entry `sourcecraft-pg` (`security add-generic-password -s sourcecraft-pg -a sourcecraft -w`).
4. The tables, and what there is in files:

   ```sh
   sourcecraft db init                  # the tables; safe to run again, also after an upgrade
   sourcecraft db import                # the catalogues, facts and digests of ~/SourceCraft go in
   sourcecraft db                       # where the store is and what it holds
   ```

`sourcecraft db import` takes in only what the database does not have yet: an organisation as a whole, a fact, a
digest. Run again later it changes nothing, so files that have gone stale cannot write over newer rows.
`--replace` makes the files win (for the rows the files have), and `--from HOME` reads another home.

The files that were imported stay where they are and are no longer read or written. `SOURCECRAFT_DB=files` in the
environment makes one command use them all the same.

## Coming and going

```sh
sourcecraft db export DIR               # everything as a home of files: a copy to keep, or the way back
sourcecraft facts dump DIR              # every fact as a file into DIR, e.g. the facts folder of the public repository
sourcecraft db import --from DIR        # a home of files into the database: what it does not have yet
sourcecraft db log [N] [--org ORG]      # the last changes: when, who, what
```

`db export` writes the same files a home kept in files has; with `SOURCECRAFT_HOME=DIR` and no database set, that
folder is a working home. `facts dump` writes only the public facts, laid out as the public repository has them, and
names the files in DIR that the store does not have (it removes nothing). The digests and the catalogues are never
part of it.

New facts from the public repository come in the other way: `sourcecraft db import --from DIR` where DIR holds a
`facts` folder, or `sourcecraft facts put FILE.json` for one.

## The tables

All in the schema `sourcecraft` (`SOURCECRAFT_SCHEMA` or `schema` in the settings to change). `body` is the same
JSON, or Markdown, that the file holds; the column is `json`, so the order of the fields stays as written.

| table     | a row is                                             | named by        | the file it stands for          |
|-----------|------------------------------------------------------|-----------------|---------------------------------|
| `org`     | an organisation that has a catalogue                 | `org`           | the folder `<org>/`             |
| `part`    | a part of a catalogue                                | `org`, `id`     | `<org>/parts/<id>.json`         |
| `price`   | a change of a seller's price or stock                | `n` (in order)  | a line of `<org>/prices/<id>.jsonl` |
| `doc`     | a whole document: `stock`, `needs`, `products`, `watch`, `catalogue` | `org`, `name` | `<org>/<name>.json` |
| `fact`    | the public facts of a part                           | `maker`, `mpn`  | `facts/<Maker>/<NUMBER>.json`   |
| `digest`  | a part's datasheet as it was read and written down   | `maker`, `mpn`  | `digests/<Maker>/<NUMBER>.md`   |
| `change`  | what was written together, by whom and why (a commit's message) | `n`  | a commit of the catalogue       |
| `history` | what a row was before it was changed or removed      | `n`             | the repository's history        |
| `meta`    | the version of the tables                            | `key`           |                                 |

`maker` and `mpn` of a fact or a digest are the folder's and the file's names (the maker's name and the number with
anything but letters, digits, `-`, `.` and `_` turned to `-`).

### Versions

`part`, `doc`, `fact` and `digest` carry a `version` that grows with every change. A command remembers the version
of what it read, and its write goes through only when the row is still at that version, or is still not there when
it was not. Otherwise nothing is written and the command says that another session changed the row meanwhile: run
it again. So the shelf counted by one session is not lost under a lot added by another.

What a row held before each change goes to `history` (the table, the row's name, its version, its body, who and
when); `change` holds the messages a catalogue kept in files would have as commits.

### Views

For asking in SQL. The values are text as the JSON has them: cast as needed (`stock::numeric`).

| view     | columns                                                                              |
|----------|--------------------------------------------------------------------------------------|
| `parts`  | org, id, mpn, maker, description, package, lifecycle, preferred, datasheet, changed |
| `offers` | org, part, mpn, seller, code, stock, moq, currency, price (for one), seen            |
| `prices` | org, part, at, seller, code, stock, currency, price (for one)                        |
| `lots`   | org, id, part, qty, remaining, place, seller, order_no, date, price, currency        |
| `needs`  | org, id, project, part, qty, order_no, note                                          |
| `facts`  | maker, mpn, description, package, lifecycle, changed                                 |

```sql
-- parts on the shelf that no seller has any more
select l.org, l.part, p.mpn, sum(l.remaining::numeric) as on_shelf
from sourcecraft.lots l join sourcecraft.parts p on p.org = l.org and p.id = l.part
where not exists (select 1 from sourcecraft.offers o where o.org = l.org and o.part = l.part and o.stock::numeric > 0)
group by 1, 2, 3;
```

Write through the `sourcecraft` command, not in SQL: the command checks what it writes and keeps the versions.

## What is not there yet

- Access is the database user's: one user sees every organisation's catalogue and the digests. Separate users for
  separate organisations are the database's own roles and row security, not set up by `db init`.
- A command refused because another session wrote first is not run again by itself.
- `sourcecraft serve` shows what the database holds within a couple of seconds, not at once.
