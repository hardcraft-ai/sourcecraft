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

## Versions and releases

The version is `version` in `engine/Cargo.toml` (and `engine/Cargo.lock`), `X.Y.Z`. A change that users will see
raises it in a commit of its own on main, `SourceCraft X.Y.Z: what is new`. Nothing is built by a push: the hosted
machines run for pull requests and when asked.

```sh
gh workflow run build.yml --ref BRANCH                    # check a branch on Linux and Windows
gh workflow run build.yml --ref main -f release=vX.Y.Z    # check main and release it
```

A release is made only when the person asks for one, from main, after `sh rakenna.sh ci` has passed there. The run
checks that `vX.Y.Z` is the version in the code and that there is no such tag yet, builds and tests on Linux and
Windows, builds the command for macOS on the Linux machine (the Mac is tested by `sh rakenna.sh ci` on a Mac before
the merge), packs the command for each with the skills and the public facts, tries `install.sh` on what it packed,
makes the tag and publishes the release with the list of changes since the release before. A run that fails leaves
no tag: fix, and run the same version again. Do not push a tag by hand. A run without `release` packs the same
files and keeps them with the run (`gh run download`), for trying before a release.

`sourcecraft version` and the foot of the web view say the number and the commit of a release, or
`a local build`.

## Rules

- Facts only from the maker's datasheet, in your own words, with its address and where in it. Never copy its text,
  tables or figures into the repository.
- An organisation's catalogue (parts, prices, stock, needs, products) never goes into this repository.
- Ask before marking a part preferred, approving an alternate, or removing a part.
- Everything the store keeps is shown in the web view (`web/app.js`, the bundle in `engine/src/web.rs`): a new field,
  a new kind of record or a command whose result is kept comes with its place on the pages in the same change.
- Every list on the pages is FormCraft's table (`mountTable` in `web/app.js`); the library is fetched at build time from
  the FormCraft release in `web/formcraft.pin` (sums checked by `engine/build.rs`, cached in `web/vendor/`). To try a
  FormCraft change first: `FORMCRAFT_TABLE_DIR=…/formcraft/dist-lib sh rakenna.sh`. Moving to a new FormCraft release is
  a change of the pin (version and the sums of its SHA256SUMS).
