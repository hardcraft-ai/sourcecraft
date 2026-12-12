# The catalogue as real tables (plan)

Today the database keeps each former JSON file as one row: `part`, `doc`, `price` and `fact` hold the whole of a
thing in a `body json` column. The database stores it but knows nothing of it: no types, no keys between things, no
rule that a lifecycle is one of a few words. Forms and tables cannot be made from such a schema, and a change made
in the database by hand passes every rule the engine keeps.

This plan makes the schema the truth. Every field is a column with its type; every list is a table of its own with
a key to its owner; what may be said is said by `check`, `references` and `not null`. The engine reads and writes
those tables, and anything else (a database editor, a form made from the schema, a dashboard) sees and changes the
same rows under the same rules.

## Decisions

- **The database is the store.** Files stay only as the form in which things come and go (`db import`,
  `db export`) and as the public facts repository. The store of JSON files is retired once the tables carry
  everything.
- **The schema says what is allowed.** States, kinds, levels and currencies are checked in the database, not only
  in the engine. A field the schema does not know is refused, not kept aside.
- **Versions and history in the database.** A trigger on every table raises `version`, stamps `changed` and `who`,
  and writes the row as it was into `history`. A change made with `psql` or an editor is recorded like one the
  engine makes.
- **Derived things are not stored as truth.** The watch's warnings, the rendered pages and the views are made from
  the tables; what is kept of them is kept as a cache that can be thrown away.
- **The engine keeps its model.** Inside the engine a part is still assembled as one value; only the store layer
  changes, reading and writing the tables. The commands, the pages and their JSON stay as they are.

## The tables

Every table of an organisation's things has `org` in its key; `version`, `changed` and `who` on every table are
left out below.

| Table | Key | Columns | From today's |
|---|---|---|---|
| `org` | org | currency | `org`, catalogue doc |
| `rate` | org, currency | rate, source, on, read | catalogue doc `rates*` |
| `part` | org, id | mpn, maker, description, category, package, lifecycle (check), datasheet, preferred, generic, note, added, rev, footprint, symbol, rohs, reach, msl, eccn, hts, origin | `part.body` |
| `part_removed` | org, id | mpn, why, at | catalogue doc `removed` |
| `part_link` | org, part, n | url | `links[]` |
| `offer` | org, part, seller, code | url, currency, moq, stock, packaging, lead_days, lifecycle, last_buy, basic, replacement, seen, + compliance columns | `sources[]` |
| `offer_break` | org, part, seller, code, qty | price | `sources[].breaks` |
| `alternate` | org, part, mpn | alt_part → part, kind (check), differs, note | `alternates[]` |
| `candidate_search` | org, part | found, source | `candidates` |
| `candidate` | org, part, mpn | maker, kind (check), digikey, price, stock, differs, check | `candidates.list[]` |
| `part_rev` | org, part, rev | at, what, footprint, footprint_rev, symbol, symbol_rev | `revs[]` |
| `part_check` | org, part | checked, fingerprint, footprint, symbol | `view` |
| `part_check_line` | org, part, n | what, ok, said | `view.checks[]` |
| `pcn` | org, part, n | date, type, what, link, listed | `pcns[]`, `notices[]` |
| `price_seen` | n | org, part, seller, code, at, currency, stock, lead_days, lifecycle | `price` |
| `price_seen_break` | n, qty | price | `price.breaks` |
| `product` | org, id | name, rev, state (check), build, held, board_project, board_read, bom_from | products doc |
| `product_state` | org, product, at | state | `states[]` |
| `bom_line` | org, product, refs | qty, value, footprint, part → part, part_rev | `bom[]` |
| `board_differs` | org, product, part | what | `board.differs[]` |
| `quote`, `quote_line` | org, product, n | fab, on, boards, total, currency, options, figures… | `quotes[]` |
| `run` | org, product, n | fab, boards, stackup, layers, thickness, copper | runs |
| `need` | org, id | part → part, qty, project, ref, description, note, added, order → purchase | needs doc |
| `purchase` | org, id | seller, number, state (check), ref, created, ordered | needs doc `orders[]` |
| `lot` | org, id | part → part, qty, left, price, currency, seller, code, purchase, invoice, owner, place, date, ref, note | stock doc |
| `footprint`, `symbol` | org, name | kicad_mod / kicad_sym, step, mesh, model_name, svg, source, rev, taken | `lib-*` docs |
| `fact` (+ `fact_footprint`, `fact_symbol`, `fact_read`, `fact_design`) | maker, mpn | description, lifecycle, marking, package | `fact` |
| `digest` | maker, mpn | body (text, as now) | `digest` |
| `history` | n | at, who, tbl, op, key, version, row (jsonb of the row before) | `history` |
| `setting` | org, key | value, typed by a check per key | settings kept per catalogue |

What a machine says of itself (where the database is, where it publishes) stays in that machine's settings file:
the database cannot tell where the database is.

## Migrations

The schema changes only by migrations: numbered SQL files in `engine/migrations/` (`0002_relational.sql`,
`0003_json_api.sql`, `0004_move_json.sql`, `0005_fk_indexes.sql`, `0006_warning_slack.sql`), each run once, in order, in one transaction, and recorded in the database with its
checksum. A migration once run is never edited; a change is a new migration. An engine finds the migrations it
knows of that the database has not had, and runs them on `db migrate`; it refuses to work on a database a newer
engine has migrated past it. `0001` is the JSON store as it stands, so that a database made before migrations
is taken up where it is.

A migration that moves data checks first that nothing is left behind: `0004` names every JSON field no column
takes and stops, rather than losing it unseen.

## What the move found

The first run on a copy of the live catalogue stopped on data the schema refuses, as it should:

- eight parts without a maker's number (old invoices and parts read with the camera), some of them a misreading
  of another part's number;
- a lot with 494 left of 1 bought;
- a seller's code given twice for one part (the one seen last is kept);
- lifecycle words in another case (`active`), taken as the table's word.

Data the schema refuses is fixed in the catalogue before the move, not let through.

## How it is done

1. **Schema.** The tables above as migrations, with their checks, keys and the history trigger; tested on a copy of
   the live catalogue in a scratch schema: every row accounted for, the triggers and the refusals tried.
2. **Move.** `db migrate` reads today's rows and writes the tables, refusing what does not fit the schema and
   saying why, so that odd data is fixed, not carried. Run on a copy first; the old tables stay until the new are
   proven.
3. **Store layer.** The engine reads and writes the tables: a part is assembled from its rows and taken apart into
   them. Every test runs against the database.
4. **Proof.** Every command and the pages give the same answers on the new tables as on the old (`--json` output
   compared for the whole catalogue of both organisations).
5. **Switch.** The live catalogue moves; the old tables are dropped after a week.
6. **Editing.** A database editor (NocoDB, its own data kept apart) on the tables, and forms and tables made from
   the schema for the application pages.

## Where it stands (12.12.2026)

Steps 1–4 are done on the branch `wip/relaatiokanta`. A copy of the live database (`pg_dump`, both catalogues,
720 parts) was migrated by `sourcecraft db migrate` in 7.5 s. `db export` before and after gives the same files,
apart from what the schema normalises on purpose:

- an empty text (`"currency": ""`, `"symbol": ""`) is not kept;
- an offer always has its `breaks`, if only `[]`;
- a lifecycle word is the table's (`Active`, not `active`);
- of a seller's code given twice for one part, the last seen is kept (one part);
- fields may come in another order.

All the price history lines are the same. The read commands compared (`list`, `stock`, `needs`, `products`,
`show --json`, `show --history`, `facts list`, `lookup --json`, `db log`, for both organisations) answer the same,
apart from the lifecycle case and the database's name.

### The proof (step 4)

Both engines were run on the same frozen copy of the live database: the released one on the old tables, the new
one on the migrated tables, 1537 commands for both organisations — every part (`show --json`, `show --history`),
every product (`product show`, also `--json`), every fact (`facts show --json`, `lookup --json`, `digest`), and
`list`, `preferred`, `candidates --all`, `products`, `product quotes`, `product runs`, `watch`, `stock`, `needs`,
`sellers`, `settings`, `fabs`, `facts list`, `db log`, as text and `--json`.

- 1098 outputs are the same byte for byte;
- 370 differ only in the order of the fields of a JSON object;
- the rest only in the normalisations above, and in the database's name.

The pages' data (`web DIR`) agrees the same way. Changes made with the new engine on the copy (preferred and back,
an alternate added and removed, a lot, a need, a product's state there and back, the currency set) touch only the
documents they should.

The proof found one fault, fixed before the switch: two state changes of a product in one second were one row (the
key was the second), so the second change was lost. `product_state_change` and `product_cost` are now keyed by the
time and the place among those of the same second.
