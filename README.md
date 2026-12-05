# SourceCraft

Component watch for hardware makers: the parts you use and prefer, where each can be bought and what it costs, the
pieces on your own shelf, and a warning before a part in a product in production is lost (end of life, a
last-time-buy date, one seller left, too little stock anywhere for a year of building). Open, and yours to run: your
catalogue is a folder of JSON files in your own git repository.

Part of [Hardcraft](https://hardcraft.ai): open bench tools for embedded developers, designed with AI.

> **Demo:** [sourcecraft.hardcraft.ai](https://sourcecraft.hardcraft.ai), a made-up organisation.
>
> **Status:** early. The catalogue, the sellers (DigiKey and JLCPCB), stock and needs work from the command line, and
> the public facts have their first parts. Products and their states, watching, preferred parts and the web view are
> being built in this order; the plan is in [docs/catalogue.md](docs/catalogue.md).

## Two layers

**Public facts** ([facts/](facts/)): what is the same for everyone who uses a part. Its package as the datasheet
gives it, the marking printed on it, the footprints that fit it, its lifecycle, and for each where it was read.
Checked once, checked for all: a footprint that does not match the datasheet, or a marking that does not match the
part on the board under a camera, is found from the facts. They are written in our own words and measures, never
copied from a datasheet. Format: [docs/facts.md](docs/facts.md).

**Your own catalogue** (`~/SourceCraft/<org>/`, a git repository per organisation): the parts you have chosen, the
sellers' offers and how they changed, stock on your shelves and where it is, what your projects need and what has
been ordered. It never leaves your hands unless you push it somewhere.

## Use

```sh
cd engine && cargo build --release          # no dependencies: Rust's standard library only
sourcecraft init myorg
sourcecraft add "https://www.digikey.com/en/products/detail/…"   # or a JLCPCB code, or a maker's number
sourcecraft list --qty 100                  # cheapest offer in stock for 100 pieces, own stock
sourcecraft refresh                         # ask the sellers again; changes go to each part's history
sourcecraft stock PART --add 100 --place A3
sourcecraft facts show STM32F072C8T6        # the public facts of a part
sourcecraft serve                           # the web view on this machine: parts, watch, shelf, needs, facts
sourcecraft help
```

DigiKey is asked with your own key for its Product Information API (`DIGIKEY_CLIENT_ID`, `DIGIKEY_CLIENT_SECRET`, or
on macOS the keychain item `digikey-api`). JLCPCB's public part search is asked slowly, one question every few
seconds. Every answer is kept on your disk for a day.

## With your own AI assistant

Choosing a part, reading its datasheet for the package and the marking, and finding a second source is the work of
your assistant; SourceCraft keeps what it finds. [skill/sourcecraft/SKILL.md](skill/sourcecraft/SKILL.md) is written
for it, and [AGENTS.md](AGENTS.md) for an assistant working on this repository.

[PCBCraft](https://github.com/hardcraft-ai/pcbcraft) uses SourceCraft for a board's bill of materials, the package
check in its review and the markings in its 3D view.

## Licences

Code is licensed under the [Apache License 2.0](LICENSE). Documentation ([docs/](docs/LICENSE)) and the public facts
([facts/](facts/LICENSE)) are licensed under CC BY 4.0.

The repository contains original work only. Facts about parts are read from the makers' datasheets and written in our
own words, with the datasheet's address as the reference; no datasheet text, table or figure is copied. See
[CONTRIBUTING.md](CONTRIBUTING.md).
