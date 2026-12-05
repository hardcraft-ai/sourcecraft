# Contributing

Contributions are welcome: facts about parts, sellers, fixes, reports.

## Original work only

Everything here is original work, written by you or by your AI assistant, under the licences in
[README.md](README.md#licences). Nothing copyrighted by someone else is added, even in part: no datasheets in any
form (PDF, copied text, tables, figures, drawings), no code from other tools, no seller's database dumped.

## Facts about a part

One file per part, `facts/<maker>/<number>.json`, format in [docs/facts.md](docs/facts.md). A fact is added only
when it was read from the maker's own datasheet, and the file says which datasheet and where in it, and when.

- The package by what the datasheet says, not by the footprint someone used.
- The marking exactly as the datasheet gives it for that number, with the parts that change from piece to piece
  (date code, lot, plant) in braces. Nothing guessed: no marking is better than a wrong one.
- Your own words and measures; a sentence copied from the datasheet is not a fact, it is a copy.
- `sourcecraft facts check` must pass.

An AI assistant reading datasheets for you is welcome to write the files; you check them before the pull request.

## Code

- The engine has no dependencies and stays that way.
- `sh rakenna.sh ci` (build, tests, clippy, every fact file checked) must pass.
- Every source file starts with an SPDX licence identifier, `// SPDX-License-Identifier: Apache-2.0`.
