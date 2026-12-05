# For an AI assistant working with this repository

SourceCraft keeps an organisation's parts catalogue and public facts about parts. The person's assistant does the
judging (which part, whether a second source really is the same, what a datasheet says); the tool keeps the record.

## Read first

1. [README.md](README.md): the two layers and the commands.
2. [docs/catalogue.md](docs/catalogue.md): the plan, and the rule behind each part of it.
3. [docs/facts.md](docs/facts.md): the format of a fact file and how one is checked.
4. [skill/sourcecraft/SKILL.md](skill/sourcecraft/SKILL.md): how to drive the command for a person.
5. `sourcecraft help`: every command, always up to date with the code.

## Build and check

```sh
sh rakenna.sh ci        # build, tests, clippy, every fact file checked
```

## Rules

- Facts only from the maker's datasheet, in your own words, with its address and where in it. Never copy its text,
  tables or figures into the repository.
- An organisation's catalogue (parts, prices, stock, needs, products) never goes into this repository.
- Ask before marking a part preferred, approving an alternate, or removing a part.
