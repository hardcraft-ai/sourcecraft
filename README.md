# SourceCraft

Component watch for hardware makers: the parts you use and prefer, where each can be bought and what it costs, the
pieces on your own shelf, and a warning before a part in a product in production is lost (end of life, a
last-time-buy date, one seller left, too little stock anywhere for a year of building). Open, and yours to run: your
catalogue is a folder of JSON files in your own git repository.

[SourceCraft](https://hardcraft.ai/sourcecraft/) is part of [Hardcraft](https://hardcraft.ai): open bench tools for embedded developers, designed with AI.

> **Demo:** [sourcecraft.hardcraft.ai](https://sourcecraft.hardcraft.ai), a made-up organisation.
>
> **Parts for KiCad:** [parts.hardcraft.ai](https://parts.hardcraft.ai), symbols, footprints and 3D models of our own, free for
> any use (CC0): put them in the basket, take them as one ZIP. The page, the search
> and the ZIP come straight from a PostgreSQL database that [library/load.py](library/load.py) fills; [library/web/](library/web/) serves it.
>
> **Status:** early. The catalogue, the sellers (DigiKey, Mouser and JLCPCB), stock and needs, products with their states and
> bills of materials, the watch, the web view, preferred parts and approved alternates work; the public facts have their first parts. The
> plan is in [docs/catalogue.md](docs/catalogue.md).

## Two layers

**Public facts** ([facts/](facts/)): what is the same for everyone who uses a part. Its package as the datasheet
gives it, the marking printed on it, the footprints that fit it, its lifecycle, and for each where it was read.
Checked once, checked for all: a footprint that does not match the datasheet, or a marking that does not match the
part on the board under a camera, is found from the facts. They are written in our own words and measures, never
copied from a datasheet. Format: [docs/facts.md](docs/facts.md).

**Your own catalogue** (`~/SourceCraft/<org>/`, a git repository per organisation): the parts you have chosen, the
sellers' offers and how they changed, stock on your shelves and where it is, what your projects need and what has
been ordered. It never leaves your hands unless you push it somewhere.

**Files or a database.** Files need nothing installed and are where to begin. An organisation with several
machines, people and assistants writing at once can keep the same things in its own PostgreSQL instead: one store
for all, no writer overwriting another unseen, the catalogue open to SQL, and a record of every change. The
commands do not change. [docs/database.md](docs/database.md).

**Products** are the boards you make, each in a state: poc (proof of concept), dev, pilot, prod or obsolete. What a product in pilot or
production uses is what must not be lost: the watch measures the sellers' stock against a year of building, and
tells end of life, last-time-buy, a single source and a short shelf, the worst first. Run `sourcecraft refresh` and
`sourcecraft watch --keep` every night and it tells you what is new.

**Sellers, fabs and makers** are three different things. A **seller** (DigiKey, Mouser, JLCPCB's parts shop) sells
parts and is asked their price, stock and lead time; `sourcecraft sellers` and the Sellers page list them. A **fab** ([fabs/](fabs/): JLCPCB's board factory, PCBWay) makes and assembles boards:
what it can make is public, its smallest features without extra cost and its catalogue of layer build-ups, each
ply with its thickness, material and dielectric constant. A **maker** (Texas Instruments, ST) makes a part. One
company may be a seller and a fab, and is then in both lists. A product keeps the fab's quotes and its
**production runs**: which fab made the boards, with which build-up as the fab's catalogue had it on that day,
how many, the fab's order number and what was chosen on its form.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/hardcraft-ai/sourcecraft/main/install.sh | sh
```

On macOS (Apple silicon) and Linux (x86_64) this puts the `sourcecraft` command into `~/.local/bin`, the skills for
your AI assistant and the public facts into `~/.local/share/sourcecraft`, links the skills into `~/.claude/skills`
and the facts to `~/SourceCraft/facts` when nothing is there yet. Run it again to update; `SOURCECRAFT_VERSION=v0.0.13`
before `sh` installs that release. Your catalogues, settings and database are never touched. On Windows, unpack
`sourcecraft-windows-x86_64.zip` from the [latest release](https://github.com/hardcraft-ai/sourcecraft/releases/latest)
onto your PATH.

`sourcecraft version` says which release is installed and the commit it was built from; so does the foot of the
web view. Releases are numbered `vX.Y.Z` and listed with what changed in each on the
[releases page](https://github.com/hardcraft-ai/sourcecraft/releases).

### From source

```sh
cd engine && cargo build --release          # no dependencies: Rust's standard library only
ln -s "$PWD/../facts" ~/SourceCraft/facts   # the public facts, where SourceCraft looks (or SOURCECRAFT_FACTS)
```

## Use

```sh
sourcecraft init myorg
sourcecraft add "https://www.digikey.com/en/products/detail/…"   # or a JLCPCB code, or a maker's number
sourcecraft list --qty 100                  # cheapest offer in stock for 100 pieces, own stock
sourcecraft refresh                         # ask the sellers again; every answer is a line of the part's history
sourcecraft refresh P0012 --all-sellers     # also the sellers the part has no offer from yet
sourcecraft stock PART --add 100 --place A3
sourcecraft facts show STM32F072C8T6        # the public facts of a part
sourcecraft lookup STM32F072C8T6            # catalogue and facts in one answer, the line for a schematic, what is missing
sourcecraft digest STM32F072C8T6            # its datasheet as it was read once and written down, your own notes
sourcecraft prefer USBLC6-4SC6              # preferred; says what the facts still miss (unchecked, single source …)
sourcecraft alternate BSS123 BSS123LT1G --kind equal     # a part that may take its place: equal, drop-in,
                                                         # pin-compatible (--differs), functional (new revision)
sourcecraft preferred                       # the preferred parts, ★ nothing missing, ☆ something
sourcecraft product add sensor-node --state prod --build 2000
sourcecraft product bom sensor-node bom.json --rev B   # from pcbcraft bom --json
sourcecraft product quote sensor-node quote.json --fab jlcpcb --total 231.40   # a fab's price, with the board's figures (pcbcraft quote --json)
sourcecraft product run sensor-node --fab jlcpcb --boards 50 --layers 4 --thickness 1.6 --copper 1/0.5 --order Y1234
sourcecraft sellers                         # the sellers: how each is asked, whether its key is here, parts with an offer
sourcecraft product order NODE --on 2027-01-15 --boards 80   # the watch measures the parts against it
sourcecraft refresh --risky                 # only the parts at risk, several times a day
sourcecraft currency EUR                   # prices summed in euros, at the ECB's daily rates
sourcecraft settings                       # every setting, where it is kept, how it is changed
sourcecraft parts wanted                  # what the catalogue has and the library does not, yet
sourcecraft parts find can transceiver     # the public parts library (parts.hardcraft.ai), searched on this machine
sourcecraft parts notes ATSAMD21G18A-MU    # its maker's errata, digested, and how the maker's own kit uses the part
sourcecraft parts add DIR TCAN1042HGVDR    # its symbol, footprint and 3D model into the KiCad project DIR, in DIR/lib
sourcecraft parts add DIR --product board  # the same for every part of a product's bill that the library has; a chip resistor is drawn as the library's R_0603
sourcecraft parts update DIR               # what the library has drawn anew since, and what its maker has ended
sourcecraft cad board DIR --write          # a KiCad project's own library: all it draws with, in its own folder
sourcecraft cad take --product board       # footprints, symbols and 3D models from KiCad into the catalogue
sourcecraft cad take --product board --project ~/boards/board   # also from the board's own KiCad project
sourcecraft cad check --product board      # pins against pads, pads against the datasheet, model against courtyard
sourcecraft cad export lib --product board # the board's library as KiCad's, from the catalogue
sourcecraft declare PART --introduced 2017 --rohs-exemption 7(c)-I --pfas free --declaration URL
sourcecraft substitutes PART                # what the sellers suggest in its place
sourcecraft candidates find                 # stand-ins for the parts at risk, before they are gone
sourcecraft candidates choose PART MPN      # approve one as an alternate (a button on the part's page under serve)
sourcecraft settings set publish host:/dir  # where this machine publishes the pages; sourcecraft publish
sourcecraft seller digikey sign-in          # once: the makers' notices of change (PCN) from DigiKey
sourcecraft fabs                            # board fabs; fab show NAME, fab stackups NAME --layers 4,
                                            # fab spacing NAME 0402 QFN (room between parts)
sourcecraft product hold sensor-node        # set a product aside for now (--no takes it up again)
sourcecraft watch                           # parts at risk, the worst first
sourcecraft serve                           # the web view on this machine: parts, watch, shelf, needs, facts
sourcecraft serve --follow-updates          # the same as a service: restarts itself into an updated sourcecraft
sourcecraft db                              # where the store is: files, or your database (docs/database.md)
sourcecraft help
```

DigiKey is asked with your own key for its Product Information API (`DIGIKEY_CLIENT_ID`, `DIGIKEY_CLIENT_SECRET`, or
on macOS the keychain item `digikey-api`), Mouser with your own key for its Search API (`MOUSER_API_KEY`, or the
keychain item `mouser-api`, account `api_key`; Mouser takes thirty questions a minute and a thousand a day, and
SourceCraft keeps to the first). JLCPCB's public part search is asked slowly, one question every few seconds. Every
answer is kept on your disk for a day. A seller whose key is missing is left out and said so; the others are asked.

**Over time.** Every answer of a seller is a line of the part's history, changed or not, so a part's page draws
each seller's stock and price over time, and `sourcecraft show PART` says where they are going: the slope of the
last 30 days and, for a stock going down, the day it is gone at that rate. A seller that takes a limited number of
questions a day (Mouser) is asked, by a refresh that names no part, only about the parts of **active products**: those
neither obsolete nor on hold. The other sellers are asked about every part; a catalogue without products asks
everything; `sourcecraft refresh PART..` asks any part from all.

## With your own AI assistant

Choosing a part, reading its datasheet for the package and the marking, and finding a second source is the work of
your assistant; SourceCraft keeps what it finds. [skill/sourcecraft/SKILL.md](skill/sourcecraft/SKILL.md) is written
for it, [skill/part-lookup/SKILL.md](skill/part-lookup/SKILL.md) for the moment a board needs a part (ask what is
known first; what is missing is found once and kept for every board after it), and [AGENTS.md](AGENTS.md) for an assistant working on this repository.

[PCBCraft](https://github.com/hardcraft-ai/pcbcraft) uses SourceCraft for a board's bill of materials, the package
check in its review and the markings in its 3D view.

## Licences

Code is licensed under the [Apache License 2.0](LICENSE). Documentation ([docs/](docs/LICENSE)) and the public facts
([facts/](facts/LICENSE)) are licensed under CC BY 4.0. The parts library ([library/](library/LICENSE): symbols, footprints,
3D models, and what `sourcecraft cad library` writes) is CC0 1.0: use it for anything, no credit asked.

The repository contains original work only. Facts about parts are read from the makers' datasheets and written in our
own words, with the datasheet's address as the reference; no datasheet text, table or figure is copied. See
[CONTRIBUTING.md](CONTRIBUTING.md).
