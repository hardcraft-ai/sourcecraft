# For an AI assistant working with this repository

SourceCraft keeps an organisation's parts catalogue and public facts about parts. The person's assistant does the
judging (which part, whether a second source really is the same, what a datasheet says); the tool keeps the record.

## Read first

1. [README.md](README.md): the two layers and the commands.
2. [docs/catalogue.md](docs/catalogue.md): the plan, and the rule behind each part of it.
3. [docs/facts.md](docs/facts.md): the format of a fact file and how one is checked.
4. [docs/database.md](docs/database.md): a PostgreSQL database as the store instead of files, its tables.
5. [skill/sourcecraft/SKILL.md](skill/sourcecraft/SKILL.md): how to drive the command for a person.
6. `sourcecraft help`: every command, always up to date with the code.

## Build and check

```sh
sh rakenna.sh ci        # build, tests, clippy, every fact file checked
```

The store is reached only through `engine/src/store.rs` (a path under the home is a file, or a row of the
database): no other module opens the catalogue's, the facts' or the digests' files itself. The test of the
database (`engine/tests/db.rs`) runs when `SOURCECRAFT_TEST_DB` names a database it may make a schema in and
drop it, and is skipped otherwise:

```sh
SOURCECRAFT_TEST_DB=postgresql://user@host/sourcecraft_test sh rakenna.sh ci
```

## Rules

- Facts only from the maker's datasheet, in your own words, with its address and where in it. Never copy its text,
  tables or figures into the repository.
- An organisation's catalogue (parts, prices, stock, needs, products) never goes into this repository.
- Ask before marking a part preferred, approving an alternate, or removing a part.
- Everything the store keeps is shown in the web view (`web/app.js`, the bundle in `engine/src/web.rs`): a new field,
  a new kind of record or a command whose result is kept comes with its place on the pages in the same change.
