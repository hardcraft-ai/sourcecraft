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
   sourcecraft db init                  # the tables: every migration the database has not had yet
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

## Upgrading

The tables change only by migrations: numbered SQL files in `engine/migrations/`, built into the command, each run
once, in order, in a transaction of its own, and recorded in the table `migration` with its checksum.

```sh
pg_dump "$DB" -n sourcecraft -f copy.sql   # a copy first
sourcecraft db migrate                     # the migrations this engine knows and the database has not had
sourcecraft db                             # "tables  migration N"
```

A command on a database behind the engine stops and says to run `db migrate`; one a newer engine has migrated past
stops too, and says to update the command. A database made before migrations (only the table `meta`) is taken up as
at `0001`.

## The tables

All in the schema `sourcecraft` (`SOURCECRAFT_SCHEMA` or `schema` in the settings to change). Names are English;
the words a field may hold (a lifecycle, a seller, a product's or a purchase's state, a warning's level) are rows
of small tables of their own, so a new word is added there, not typed loose. The whole list, column by column, is
`engine/migrations/0002_relational.sql`; in short:

| tables | what they hold |
|--------|----------------|
| `org`, `rate`, `rate_source`, `part_removed` | a catalogue: its currency, rates and the parts taken out |
| `part`, `part_link`, `offer`, `offer_break`, `alternate`, `part_rev`, `part_check`, `pcn`, `notice` | a part and what is known of it |
| `candidate_search`, `candidate`, `candidate_reason`, `candidate_check`, `candidate_differs` | the numbers a search found for a part |
| `price_seen`, `price_seen_break` | every change of a seller's price or stock seen |
| `product`, `bom_line`, `board_differs`, `product_cost`, `quote`, `quote_cost`, `quote_option`, `product_state_change` | products, their BOMs and quotes |
| `purchase`, `need`, `lot` | what is to be bought and what is on the shelf |
| `footprint`, `symbol` | the organisation's own CAD library |
| `warning`, `warning_used_by`, `watch_run` | what the watch found |
| `fact`, `fact_read`, `fact_read_gave`, `fact_design`, `fact_footprint`, `fact_symbol`, `digest` | the public facts and the digests |
| `history`, `change`, `migration` | what rows were, what was written together and why, the migrations run |

The command still handles a part, a document (`stock`, `needs`, `products`, `watch`, `catalogue`, `lib-*`) or a
fact as one JSON value: the database's own functions (`part_json`/`part_put`, `doc_json`/`doc_put`,
`fact_json`/`fact_put`, `price_json`/`price_add`) put it together from the rows and take it apart into them, so
there is one mapping, in SQL, for the command, `db import`, `db export` and the move from the old tables.

### Versions and history

Every table has `version`, `changed` and `who`, kept by triggers, and every change or removal writes what the row
was to `history` (`tbl`, `op`, `row`) — also a change made in `psql` or an editor. A command remembers what it read
and its write goes through only when that is still what the database has; otherwise nothing is written and the
command says another session changed it meanwhile: run it again.

```sql
-- parts on the shelf that no seller has any more
select l.org, l.part, p.mpn, sum(l.remaining) as on_shelf
from sourcecraft.lot l join sourcecraft.part p on p.org = l.org and p.id = l.part
where not exists (select 1 from sourcecraft.offer o where o.org = l.org and o.part = l.part and o.stock > 0)
group by 1, 2, 3;
```

Edits in SQL are checked by the tables' own keys and checks, and kept in the history. The tables of the old JSON
store stay beside them as `json_*` for a while after the move, and are then dropped by a migration.

## What is not there yet

- Access is the database user's: one user sees every organisation's catalogue and the digests. Separate users for
  separate organisations are the database's own roles and row security, not set up by `db init`.
- A command refused because another session wrote first is not run again by itself.
- `sourcecraft serve` shows what the database holds within a couple of seconds, not at once.
