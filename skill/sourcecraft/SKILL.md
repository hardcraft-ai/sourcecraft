---
name: sourcecraft
description: Keep the user's catalogue of preferred electronic parts with the sourcecraft command - add a part from a link to a seller's or maker's page or from a part number, compare what DigiKey and JLCPCB offer and what it costs, follow price and stock over time, and keep count of the pieces on the shelf. Use when the user pastes a link to a part, asks to add a part to the catalogue or the preferred parts, asks what a part costs or where it is in stock, asks what is on the shelf or where a bag of parts is, or has received or used parts.
---

# SourceCraft: the user's own parts catalogue

The catalogue is bookkeeping: `sourcecraft` reads the sellers, keeps every offer and how it changed, and counts
the pieces on the shelf. Choosing a part is yours and the user's: which maker's number a page means, whether a
cheaper part really is the same, whether a part is fit for the board. Nothing in the tool knows that.

There is one catalogue per organisation (`sourcecraft orgs`). Work in the one the board belongs to, `--org NAME`
when there are several. A part may be copied from the user's own catalogue to an organisation's, never the other
way without the user saying so: the organisation's parts are its own.

## 1. A part from a link

```sh
sourcecraft add "https://www.digikey.fi/en/products/detail/<maker>/<number>/<id>"
sourcecraft add C1525                     # a JLCPCB / LCSC code
sourcecraft add TPS62840DLCR --note "buck for the sensor board"
```

DigiKey, Mouser, Farnell, LCSC and JLCPCB links are read as they are. The sellers that can be asked (now DigiKey,
Mouser and JLCPCB) are asked by the maker's number, and every offer is kept. Show the user what each seller said.
`sourcecraft sellers` says which are asked from this machine: DigiKey and Mouser each need the user's own key
(`MOUSER_API_KEY`, or on a Mac `security add-generic-password -s mouser-api -a api_key -w`, typed by the user; the
key is free from Mouser's "Search API" page). Mouser takes a thousand questions a day: a refresh of a large
catalogue with `--all-sellers` is one for the night, and when Mouser says it is full, the rest waits for tomorrow.

A maker's own page (or any other page) carries no number the tool can read. Open the page, find the exact orderable
number (with its package and packing suffix, not the family name), confirm it with the user when the page lists
several, and add it with the link: `sourcecraft add URL --mpn NUMBER --maker NAME`.

The same maker's part added again gets the new link and offers; it does not become a second part, and it stays
preferred or not as it was.

A seller's code is kept on a part only when the seller has that part's maker's number under it: `add CODE --mpn
NUMBER` refuses a code that is another part's, and so does a bill of materials taken in (below). An offer that
got onto a wrong part all the same is taken away with `sourcecraft offer PART SELLER CODE --remove` (say which
and why to the user; nothing else of the part changes), and `sourcecraft refresh PART --all-sellers` then finds
the part's own code.

A part that should never have been in the catalogue (a slip: the maker's name typed into the number, the same
part added twice under another number) is taken out with `sourcecraft remove PART --note "why"`, after the
user has said yes to that very part: tell them its id, number and maker first. It is refused while a lot, a
need or a product's parts name it; a part that is only not wished any more is `prefer PART --no`, not
removed. Its id is never given to another part.

Some numbers are used by several makers (the original and copies of it), and each maker's is a part of its own:
its offers, facts and digest are never another's. A command given such a number asks for the part's id; `lookup`,
`facts show` and `digest` take `--maker "NAME"`. `refresh --all-sellers` leaves out another maker's offer and says
so, and an offer that is another maker's all the same is in the watch as `other maker`: tell the user, and take it
away with `sourcecraft offer PART SELLER CODE --remove` once they agree. A seller that has more than one then
answers `several makers have a part of this number (…)`: add it again with the maker named as the seller writes
it, `sourcecraft add NUMBER --maker "NAME"`. Which maker's part is meant is the user's word when it is not plain
from the schematic or the link.

A plain resistor, capacitor or the like, where any approved maker's of the same kind and value will do, is a
generic part: `sourcecraft add NUMBER --generic`, or `sourcecraft generic PART..` for parts already there
(`--no` takes the mark away). It has no datasheet of its own to read; `sourcecraft lookup` asks only for the
symbol and the footprint the organisation uses for its kind and size (`sourcecraft cad PART --symbol Device:R
--footprint Resistor_SMD:R_0402_1005Metric`). A part with a function of its own (a regulator, a logic gate, a
connector, a crystal) is not generic, however cheap.

## 2. Look at it

```sh
sourcecraft list [WORD] [--qty N]         # cheapest offer in stock for N pieces, own stock
sourcecraft show PART --history           # every offer, its price breaks, and how they changed
```

Prices are in each seller's own currency (JLCPCB in USD, DigiKey in what `DIGIKEY_CURRENCY` says, Mouser in the
currency of the account the key belongs to). Say which one when you compare; do not add up across currencies.
DigiKey and Mouser also tell the maker's lead time in days (`lead` on the offer's line): with nothing in stock
anywhere it is how long the part is away, and worth saying. Out of stock, NRND or Obsolete is something to tell the user,
with the alternatives you find, not a verdict.

## 3. Prices and stock over time

```sh
sourcecraft refresh [PART..] [--all-sellers]
sourcecraft refresh --risky                     # only the parts at risk: several times a day
```

Asks every seller again and writes a line to the part's history for every answer, changed or not: the stock and
the price over time are drawn on the part's page, and `sourcecraft show PART` says the trend (`stock -11.1 a day,
gone in about 60 days at this rate`). It is a straight line through the last 30 days' answers, three at least: say
it to the user as what it is, a rate so far, not a promise. `burn` lines say how fast each seller's stock went this
week since its last restock, which sees a fast fall in a day. When no part is named, a seller with a daily quota
(Mouser) is asked only about the parts of active products; `sourcecraft product hold ID` sets a product aside for
now (`--no` takes it up again), which is the user's word to give. JLCPCB is asked
slowly on purpose (a few seconds between questions), so a large catalogue takes a while: run it in the background.
A part is asked of the sellers it has an offer from; `--all-sellers` asks the others too, by the maker's number,
so a part known only from DigiKey gets its JLCPCB code (and the other way round). Name the parts when you use it:
`sourcecraft refresh P0012 P0013 --all-sellers`.

## 4. The shelf

```sh
sourcecraft stock PART --add 100 --place L03 --price 0.008 --seller digikey --order SO123
sourcecraft stock PART --take 12          # used on a board, oldest lot first
sourcecraft stock L0002 --place T1-2B-07-3
sourcecraft stock --import lots.json      # lots from another record, duplicates skipped
sourcecraft stock [WORD]
```

A place is the code on the box or drawer the bag is in. A lot whose place is not known shows `?`.

## 5. Products and the watch

```sh
sourcecraft product add sensor-node --name "Sensor node" --state dev --build 500
pcbcraft bom BOARD --json -o bom.json && sourcecraft product bom sensor-node bom.json --rev B
sourcecraft product state sensor-node pilot     # poc, dev, pilot, prod, obsolete
sourcecraft products
sourcecraft product order sensor-node --on 2027-01-15 --boards 80   # the next order; --remove takes it away
sourcecraft watch                               # parts at risk, the worst first
```

The order day and the boards are the user's to give: ask, never guess them. With an order, the watch measures each
part's need (pieces a board x boards, less the shelf) against what each seller has now and will have on the day at
the rate its stock goes this week. `buy to the shelf now` means the stock will be gone before the order day: tell
the user at once, with how much and from whom. `thin` and `only X will have` are warnings to plan for. Read the
least slack first (the order the watch gives). Buying is the user's decision; you do not order anything.

`product bom` ties each line to a part by its maker's number. A line's seller code is checked first: lines
listed as `not taken` carry a code that is another part's (a field left on the board from the part that was
there before). The board's field is what is wrong then: correct it there, and the catalogue stays clean.

**What a fab asked for the boards** is kept with the product, so that the next board can be priced before it
is ordered. When the user has a quote (from the fab's order page: they get it, you do not order or upload
anything for them), record it with the figures of the board it was for:

```sh
pcbcraft quote BOARD --boards 5 --prices --json | sourcecraft product quote sensor-node - --fab jlcpcb \
  --total 231.40 --lines board=31.20,assembly=80.50,parts=96.22,shipping=23.48 --options finish=enig,assembly=economic
sourcecraft product quotes [ID]           # every quote kept, with its board's figures
```

`--total` is everything the fab asks; `--lines` are the lines of its page, all of them, in plain names of your
own kept the same from quote to quote (`board`, `assembly`, `parts`, `shipping`, `fees`, `tax`): the command says
whether they add up to the total. `--options` are the choices on the form that the board does not hold, any name
with its choice (`finish=enig,colour=green,assembly=economic,delivery=dhl`): give the ones the user tells, and
the same names every time. `--boards` on the pcbcraft side is the number the fab quoted for. Ask the user for
the numbers as the page shows them; never estimate a line. A quote for another number of boards, or with another
choice, is a quote of its own: several of the same board are what the price is learnt from. One written down
wrong is taken away by its number in the list: `sourcecraft product quote sensor-node 2 --remove`.

A **fab** makes the boards (JLCPCB's board factory); a **seller** sells the parts (DigiKey, JLCPCB's parts shop);
a **maker** makes a part (TI, ST). Keep them apart in what you say and write: `--fab` names the board fab,
`--maker` a part's maker. `sourcecraft fabs` lists the fabs, `sourcecraft fab show jlcpcb --layers 4` its
smallest features (the least) with what the fab wishes beside them, its tolerances, solder mask, print and assembly
gates, `sourcecraft fab spacing jlcpcb 0402 QFN-24` the room its assembly wants between two parts,
`sourcecraft fab stackups jlcpcb --layers 4 --thickness 1.6` its layer build-ups. Tell the user the margin, not
only whether the least is met: a board at the least is one tolerance from failing.

**A production run** is kept when the boards are ordered, from what the user tells of the order:

```sh
sourcecraft product run sensor-node --fab jlcpcb --boards 50 --layers 4 --thickness 1.6 --copper 1/0.5 \
  --order Y1234567 --options finish=enig,colour=green
sourcecraft product run sensor-node --fab jlcpcb --boards 50 --stackup JLC04161H-7628   # a build-up by its name
sourcecraft product runs [ID]             # what each product's boards were made of, and where
```

The build-up named, or the fab's default for the layers, thickness and copper, is copied into the run whole:
what the boards of that run are made of stays known though the fab's catalogue changes. If the command says
several build-ups fit, ask the user which was ordered (the order page shows the fab's name of it); do not pick
one. A run written down wrong: `sourcecraft product run sensor-node NUMBER --remove`.

`--build` is boards a year; the watch measures the sellers' stock against a year of building. A product's state is
the user's decision: never change it unasked. poc lasts until the board exists and its firmware can be worked on;
when that works, the product is in dev. Tell the user what the watch says for products in pilot or prod first,
with the alternates you find; a part's lifecycle from a seller is a reason to look, read the maker's notice.

## 6. Facts about a part

```sh
sourcecraft lookup STM32F072C8T6               # catalogue and facts in one answer, and what is missing
sourcecraft facts show STM32F072C8T6           # package, marking, footprints, symbols, where each was read
sourcecraft facts check                         # every fact
sourcecraft facts put FILE.json                 # take a part's facts in from a file: checked, then kept
sourcecraft digest STM32F072C8T6               # its datasheet, read once and written down (read this first)
sourcecraft cad PART --symbol MyLib:NAME --footprint MyLib:NAME   # the organisation's own, not a public fact
```

Before a symbol, a footprint or a datasheet is searched for, `sourcecraft lookup` says what is already known;
what is missing is found once and written down. The skill `part-lookup` has the steps.

The public facts (`facts/<maker>/<number>.json`, format in docs/facts.md of the SourceCraft repository) are read
from the maker's datasheet: the package, the marking for that very number, the footprints that fit. Write them in
your own words with the datasheet's address and where in it; never copy its text, tables or figures. Nothing
guessed: leave out a marking the datasheet does not give.

## 7. Preferred parts and alternates

```sh
sourcecraft preferred                           # the wished parts: ★ nothing missing, ☆ something, and what
sourcecraft prefer PART                         # the user's wish; it says what the facts still miss
sourcecraft prefer PART --no
sourcecraft alternate PART MPN --kind drop-in --note "same pins, 30 V"
sourcecraft alternate PART MPN --kind pin-compatible --differs "16-bit (was 20), no energy accumulators" --needs firmware
sourcecraft alternate PART MPN --remove
```

An alternate is a link from the part to another part of the catalogue. `MPN` new to the catalogue is added as
any part is (the sellers are asked; not preferred), and from then on its stock and price are followed with the
part's. The kind says how far it can stand in, the most interchangeable first:

| kind | what it is | may be fitted |
|---|---|---|
| `equal` | the same part under another number: another packing, a grade as good or better | always |
| `drop-in` | another part, same package, pins and ratings | without a review; nothing else changes |
| `pin-compatible` | fits the board, does not do quite the same; `--differs` is required, `--needs` says what else must change (firmware, a value, the test) | on those conditions, after the user's decision |
| `functional` | does the job on another footprint or pinout | only in a new revision of the board |

A part is preferred when the user wishes it and the facts let it: package checked against its datasheet without a
conflict (write its public facts, section 6), lifecycle active, two sellers with stock or a drop-in alternate. Work
on what `preferred` says is missing: read the datasheet, look for a second source. Propose alternates from the
datasheets with their kind and why (`--note`); the user approves each. Drop-in means same package, same pins and
ratings as good: it may be fitted on a product in production without a review, so say it only when that holds.
When in doubt between two kinds, say the less interchangeable one. Choosing parts for a schematic, look at the ★
parts first.

### When no seller has a part

The watch says `no seller has any`. Look for what could take the part's place, in this order, and stop proposing
further down when something that fits the board is in stock:

1. **The same part under other numbers** (`equal`): other packings and reel sizes of the family, a wider
   temperature range, an automotive grade (`-Q1`) where its ratings are as good.
2. **Relatives from the same maker in the same package and pinout**: `drop-in` when the ratings and the registers
   are the same, `pin-compatible` when something differs (resolution, accuracy, a missing function). Read both
   datasheets: the pin table, the supply range, the bus address, the register map. Write what is lost in
   `--differs` and what must change with it in `--needs`.
3. **Functional alternatives** (`functional`): another package or pinout. They help only a new revision.

For each candidate tell the user: package and pin count against the original's, the interface (I2C, SPI, analog),
what is lost, and stock and price at every seller (`sourcecraft lookup MPN`, then `sourcecraft show` once it is
an alternate). A seller's "substitutes" list is a hint, never a fact: sellers offer parts of another function and
another package under it. Check function, interface and pinout against the datasheet before proposing.

What the watch then says, and what to tell the user:

- `…; X (pin-compatible) is in stock: differs …; needs firmware`: the product can be built with X on those
  conditions. It is the user's decision; say what changes.
- `… a new revision is needed to fit X (functional)` (in `watch --json`, `flag: revision`): the board exists and
  nothing that fits it can be bought. A new order of the old board cannot be made; do not put a functional
  alternate into the parts of an order for it. Say so plainly, with what the wait for the original is (`lead`).
- `…; X (functional) is in stock, and the board can still change`: the product is a proof of concept; X may be
  designed in.
- `Obsolete; no alternate in stock is recorded: find one now` (`flag: find-alternate`; also for NRND and last-time
  buy, and `…only X (functional) is in stock and it does not fit the board`): the part is going out of production
  and nothing that fits the board stands in for it. Do not wait to be asked: search at once in the order above,
  link what you find with `sourcecraft alternate`, and tell the user what was found and what it costs the board.
- `Obsolete; X (drop-in) may take its place`: a stand-in is linked and in stock. Tell the user; nothing urgent.

The pages draw the same: a small chart of each part's stock (all sellers together, dashed on at this week's rate)
in the Parts and Watch tables, and on the Watch page the parts that run out within 60 days or before a coming
order, drawn large with the order's need and day.

`sourcecraft product show ID` lists every alternate under its line with its conditions. Never fit one silently:
an order's parts list names the alternate and its conditions.

## 8. Life ahead and compliance

Each refresh keeps what the sellers say of a part's compliance (RoHS, REACH, moisture class, export class,
customs code, country of origin) and of its life (lifecycle, last day to order, "discontinued", "end of life", "not
normally stocked", a replacement the seller suggests). A change in any of them is a **notice** kept with the part,
and so is each of the maker's notices of change (PCN, discontinuance) once the user has signed in to DigiKey.
`sourcecraft show PART` says them all, with the part's **life**: ended, high, medium or low risk, the reasons, and
the years left when the year it came out is known.

How the life is read, so that you can tell the user: the sellers' own words weigh most (gone or going); then a
notice of discontinuance, a suggested replacement, a last day to order; then softer signs (not kept in stock, one
seller only, a maker that takes more than nine months); and the age of the part against how long its kind is
commonly made (`rules/life.json`, rough figures). The big commercial services (SiliconExpert, Accuris, Z2Data)
read the same kinds of signs over millions of parts and the history of those that went before; ours reads the
parts of this catalogue, and says every reason.

From the maker's papers, which no seller's interface gives: the year the part came out (the datasheet's first
revision or the product's announcement), the RoHS exemptions it is made under, and whether it contains PFAS (the
maker's material declaration, often a page per part on the maker's site, or its RoHS/REACH certificate):

```sh
sourcecraft declare PART --introduced 2017 --rohs-exemption 7(c)-I,7(a) --pfas free --declaration URL
```

Read the papers yourself and declare only what they say; `--pfas unknown` when they say nothing. The exemptions and
the days they end are in `rules/compliance.json` (EU Annex III, as read on the day it says): a part that is RoHS
compliant by an exemption is warned of a year before the exemption ends, and the warning names it.

What the watch says, and what to do:

- `RoHS by an exemption, which one not known`: find the maker's declaration and declare the exemption.
- `RoHS by exemption 7(c)-I …, which ends …`: tell the user which products carry it; look for a part without the
  exemption (an alternate) before the day, or for the maker's word that the exemption is renewed.
- `not RoHS compliant`: a product sold in the EU cannot carry it. Find an alternate now.
- `REACH: … affected`: the part holds a substance of very high concern; the buyers of the product must be told.
- `end of life likely soon (…)`, flag `find-alternate` when nothing that fits is linked: as for an obsolete part,
  search for a stand-in at once.
- `notice of …`: read it (the link) and tell the user what it changes: a new factory, a new material, the package,
  the end of the part.

`sourcecraft substitutes PART` lists what the sellers suggest in a part's place (DigiKey's substitutes, Mouser's
suggested replacement), each marked when it is already in the catalogue. A hint only: check it as section 7 says.

Look for stand-ins before a part is gone, not after: `sourcecraft candidates` lists the active products' parts at
risk (going out, last-time buy, no stock, a single source, stock running out, too little for a year) and
`sourcecraft candidates find` searches DigiKey for each (substitutes, then its parameter search in the same package
and in any), judging each as equal, drop-in, pin-compatible or functional by the parameters, other makers first.
The kinds end in `?`: they are proposals. For the best few, read the candidate's datasheet with the user: the
pinout against the part's (a same package is not a same pinout), what `differs` means for this board (a lower
supply limit, a narrower temperature range), then `sourcecraft candidates choose PART MPN` (the user may also press
Choose on the part's page); `--remove` takes it back, and an approved alternate has a Remove button on the page.
Choose only what the user has decided. Where this machine publishes the pages is `sourcecraft settings set publish
host:/folder`: after a choice the published pages follow at once (`sourcecraft publish` by hand). A functional one needs a footprint and symbol of its own and a new revision of the board.

DigiKey gives its notices of change only to a person who has signed in once: `sourcecraft seller digikey sign-in`
prints the page to open; after the sign-in the browser goes to the address set in the user's DigiKey application
(DIGIKEY_REDIRECT_URI, https://localhost when not set); the user copies that whole address to you, and
`sourcecraft seller digikey sign-in 'ADDRESS'` keeps the consent (in a file only the user can read). The notices of
the parts of active products are then read with each refresh, once a week each.

## Where it is all kept

Files under `~/SourceCraft` by default (each catalogue a git repository of its own), or the organisation's
PostgreSQL database when one is set (`sourcecraft db` says which and what it holds). The commands are the same
either way. With a database, do not read or edit the files under `~/SourceCraft/<org>`: they are what was there
before and are no longer used. `sourcecraft db log` shows the last changes, `sourcecraft db export DIR` writes
everything out as files. Setting a database up, and its tables for asking in SQL: docs/database.md of the
SourceCraft repository. When a command says another session changed something meanwhile, nothing was written:
run it again.

## Installing and updating

Installing and updating are your work, not the user's. `sourcecraft version` says which release is installed and
the commit it was built from (`a local build` when it was built from the source). The newest release:
`curl -fsSL https://api.github.com/repos/hardcraft-ai/sourcecraft/releases/latest | grep tag_name`; its page lists
what changed. To install or update on macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/hardcraft-ai/sourcecraft/main/install.sh | sh
```

It replaces the command in `~/.local/bin`, these skills and the public facts in `~/.local/share/sourcecraft`, and
touches no catalogue, setting or database. `SOURCECRAFT_VERSION=vX.Y.Z` before `sh` installs that release, which is
also the way back when a new one misbehaves. On Windows, unpack `sourcecraft-windows-x86_64.zip` from the release
onto the PATH.

After an update with a database as the store: `sourcecraft db init` (safe to run again; it brings the tables up to
the new version), then `sourcecraft db import --from ~/.local/share/sourcecraft` takes in the public facts the
database does not have yet. A web view that is served (`sourcecraft serve` kept running by the system) is started
again so that it runs the new command (one run with `--follow-updates` under a service that restarts it, launchd's
KeepAlive or systemd's Restart=always, ends by itself within half a minute of the update and comes back new); pages written with `sourcecraft web DIR` are written again. Then tell the
user the version they now have and what is new in it. Every machine that uses the same database is updated in the
same go, so that none of them writes with an older command into newer tables.

## Never without asking

- Changing which part is preferred, approving or removing an alternate, or removing a part.
- Copying a part from an organisation's catalogue anywhere else.
- Taking pieces off the shelf for a board nobody said is being built.
- `sourcecraft db import --replace`: the files then write over what the database has.
- Publishing facts (`sourcecraft facts dump` into the public repository and what follows it).

## Not yet

Farnell and LCSC offers (their links are recorded with the code), the `PCBCraft` field that ties a schematic symbol to a part,
and what a board needs set against what is on the shelf.

## 9. Settings

When the user asks what is set, why a limit is what it is, or wants a limit or the currency changed:
`sourcecraft settings` lists every setting with where it is kept (catalogue, built in, this machine,
environment) and the command that changes it. Change the catalogue's with `sourcecraft settings set KEY VALUE`
(`sourcecraft currency EUR` for the currency at the ECB's rates; `default` gives a limit back). Never print a
key or the database's password: the list shows neither, and neither should you.

## 10. The organisation's library: footprints, symbols, 3D models

Footprints, symbols and 3D models live in the catalogue, not in each board's folder. When a board is started
or its bill is taken: `sourcecraft cad take --product ID` (where KiCad is), then `sourcecraft cad check --product ID`
and read every `bad` and `warn` line to the user: a symbol pin without a pad is a board that will not work.
When the board's KiCad project is at hand, add `--project DIR`: parts without a footprint or symbol take the
board's own, and every place where the board and the product's bill differ (another part number, a symbol of
another part of the family) is told and stays in the watch until the bill is taken anew from the board. Tell the
user; never change the board or the bill to make them agree. Give
a board its library with `sourcecraft cad export DIR --product ID` (`--as-of DAY` for an old board). To make a KiCad
project stand on its own (every symbol, footprint and 3D model it uses in its own `lib/`, with SourceCraft's own
symbols for the basic parts): commit it first, run `sourcecraft cad board DIR --models`, go through the `bad` and `warn`
lines with the user, then `--write`, and check that KiCad's ERC, DRC and netlist are what they were. A part's
`rev` rises when its footprint, model or symbol changes; `revs` is its change log. When a new bill is taken,
`sourcecraft product bom` lists the parts changed since the board's last one under `check`: go through each with
the user on the new revision of the board. Never change a footprint or symbol silently: take it again
(`cad take PART --again`), so the old one is kept in the archive and the change is logged.

### Free drawings from the parts library

https://parts.hardcraft.ai has symbols, footprints and 3D models drawn from the makers' datasheets, free for any use
(CC0). Ask it before KiCad's libraries when a board starts or gets a new part:

```sh
sourcecraft parts find buck 3 A                # name, number, maker, footprint; the words must all fit
sourcecraft parts notes NUMBER                 # the maker's errata and the maker's own kit, digested, where the library has them
sourcecraft parts add DIR LP5907MFX-3.3/NOPB   # into the KiCad project DIR: DIR/lib, and the project's library tables
sourcecraft parts add DIR --product ID         # every part of the product's bill that the library has
sourcecraft parts wanted                       # the catalogue's parts it does not have yet, those of products first
sourcecraft parts update DIR                   # drawn anew since, or ended by its maker; --write takes the new drawings
```

- `add` prints the names to draw with (`demo:LP5907MFX-3.3-NOPB`): `pcbcraft schematic add FILE THAT-NAME` puts the part on
  with its footprint, maker, number and datasheet already in its fields. It leaves the schematics and the board alone.
- `add` also puts the digests of the maker's errata sheet and development kit into `DIR/lib/notes/`, where the library has
  them. Read them before the part is drawn on: the faults under "Know these before the board is drawn" change the circuit, and
  the kit shows how the maker itself feeds, clocks, resets and programs the part. Tell the user which of them touch this
  board, with the silicon revisions they are in. They are a digest: open the maker's document at the page told before
  a decision rests on it.
- A part is known by its maker and the maker's number. One whose maker has ended it (nrnd, last time buy, obsolete) says
  so: tell the user before it goes on a new board.
- `update` tells first. Go through the changes with the user before `--write`: a part already on the board keeps its old
  copper until it is updated from the library in KiCad, and `its pins have moved` means wires to look at.
- `sourcecraft settings set drawings library` makes the library the only way into use for a catalogue: a new part it lacks stays a
  candidate and waits in `parts wanted`, and `prefer` and `cad --symbol` refuse it. The user's decision, for the whole
  catalogue. Boards drawn before are not touched.
- When a project has a library of the same name already, `add` asks for another with `--name`.
- The index is taken once a day and searched on this machine: no part number of the user's leaves it. What the library
  does not have can be asked for on its page; ask the user before sending anything.

## 11. Tell the library what worked

SourceCraft's own parts say on their page whether a board made with them works. That is known only from those who
build one, so when a board with SourceCraft's footprints (its `lib/library.json` lists them) has been soldered and has
passed its tests, ask the user once whether its parts may be reported. A no is final for that board; do not ask again.

- Report only what the tests showed: a part whose function was tried and passed. A part that is on the board but was
  not tried is left out. Routed, ordered, or passing DRC is not "works".
- A part whose footprint on the board was changed or came from elsewhere is reported as "Another one", or left out.
- A part that did not fit (pads, pin order, a 3D model off its place) is worth more than ten that did: offer to report
  it at once, with what was wrong and what the datasheet's page says.
- Nothing of the board goes along: no file, net, value, customer or product name. Ask what to call the board and whose
  name to show; "a private board" and a nickname will do.
- Show the user the whole text and send it only when they say yes, one issue for the board:
  `gh issue create -R hardcraft-ai/sourcecraft --title "Works on a board: PART, PART" --body-file FILE`, or the
  form behind "I built one" on the page. The issue is public and carries the user's GitHub name: say so when asking.

Give for each part: its name on the page, the footprint ("The one from SourceCraft" or "Another one"), how it was
soldered, which test it passed, the date.
