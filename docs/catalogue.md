# The parts catalogue: plan

What SourceCraft keeps about parts, and why. Decided 5.12.2026; built in steps.

## Two layers

**Facts about a part** are the same for everyone, and public: the package as its datasheet gives it (family, pins,
pitch, body, exposed pad), the marking printed on it, the footprint and 3D model that fit it, its lifecycle, and for
each fact where it was read (the datasheet's address and the page or table) and when. Facts are written in our own
words and measures, never copied from a datasheet. Being public, the same facts serve every organisation and
every project that uses the part: checked once, checked for all.

**An organisation's own** stays with it: which parts it prefers, the alternates it has approved, prices it paid,
stock on its shelves, needs and orders, and which of its products use which part.

Both are JSON files in git repositories: easy to read for a person and an AI, easy to start with, every change
with its history. An index built from them makes lookups quick; it is never the truth.

## Parts and generic parts

A part with a maker's number (an STM32F072C8T6, a USBLC6-4SC6) is one file.

Generic parts are not handled one by one: a 10 kΩ 1 % 0603 resistor is one generic part (kind, value, tolerance,
package, rating) with the makers' numbers that are fit for it. Any of them may be fitted; the cheapest in stock is
bought. Such a part says `"generic": true`; it has no datasheet of its own to check. `sourcecraft generic PART..`
sets the mark (`--no` takes it away; `sourcecraft add NUMBER --generic` adds a part with it). `sourcecraft lookup` of
a generic part asks for no facts and no digest, only for the symbol and the footprint the organisation uses for its
kind and size (`sourcecraft cad PART --symbol Device:R --footprint Resistor_SMD:R_0402_1005Metric`).

## Preferred

A part is preferred when the organisation says so and the facts let it:

- its package and marking are checked against the datasheet, without a conflict;
- its lifecycle is active;
- it can be had from two sources at least, or it has an equal or a drop-in alternate.

What is missing is said ("single source", "not checked"). Choosing parts for a schematic looks at preferred ones
first. Built: `sourcecraft prefer PART [--no]` sets the wish and says what is missing, `sourcecraft preferred` lists
them (★ nothing missing, ☆ something), and the web view and `sourcecraft bom` carry the same `gaps`. A package is
in conflict when the catalogue's name and the datasheet's share no reading (`48-LQFP` and `LQFP-48` agree; a bare
`SMD` says too little to compare). A generic part has no lifecycle of its own.

## Alternates

An alternate is a link from a part to another part of the catalogue, of one of four kinds, the most
interchangeable first:

- **equal**: the same part under another number: another packing (reel, cut tape), a grade as good or better.
- **drop-in**: another part with the same package, pins and ratings: may be fitted on a product in production
  without a review, and nothing else changes.
- **pin-compatible**: fits the board as it is, but does not do quite the same. What differs must be written
  (`--differs "16-bit (was 20), no energy accumulators"`), and what else must change with it (`--needs firmware`).
- **functional**: does the same job on another footprint or pinout. It does not fit the board: it may be designed
  into a new revision, never fitted on the old one.

The AI proposes from datasheets; a person approves: `sourcecraft alternate PART MPN --kind K [--differs T]
[--needs A,B] [--note T]`, `--remove` to take one away. The alternate becomes a part of its own (added as any
part is when it is new to the catalogue, not preferred), so its stock and price are asked, kept and drawn like any
other's, and it is followed with the parts of the active products. Its page says whose place it may take. Only an
equal or a drop-in alternate stands in for a second source; one written before kinds were kept (a plain number)
counts as drop-in until it is linked again.

When no seller has a part a product uses, the watch measures it against its alternates:

- one that fits the board (equal, drop-in, pin-compatible) is in stock: the product can be built, on the
  alternate's conditions, which the warning carries; a pin-compatible one is a warning whatever the product's state;
- only a functional one is in stock, and the board exists (any state after poc): **a new revision is needed**
  (`flag: revision` in `watch --json`). A new order of the old board cannot be made with it;
- only a functional one, and the product is still a proof of concept: the board can still change;
- none of them has stock either: said so.

A part going out of production (obsolete, not recommended for new designs, last-time buy) is measured the same
way: when an alternate that fits the board is in stock it is named; when none is, the watch says **find one now**
(`flag: find-alternate`), and the search for a stand-in starts at once, not when the stock is gone.

The pages draw every part's stock as a small chart (all sellers together, dashed on at this week's rate), and the
Watch page draws large the parts that run out within 60 days or before a coming order (`forecast` in the bundle:
the days until every seller is out, and the seller that lasts longest).

A product's parts list (`sourcecraft product show`, the product's page) shows every alternate under its line with
its conditions, so that none is fitted silently.

**Candidates, before a part is gone.** A part of an active product is at risk when it is going out of production
(by the seller's word or by the signs; a seller suggesting the same part on another reel is not such a sign), has
a last-time buy, has no seller or none with stock, has one seller only with stock and no drop-in alternate, goes
fast enough that every seller is out within `running_out_days`, or the sellers have less than a year of building.
One with an approved alternate in stock that fits the board is covered. `sourcecraft candidates` lists the parts
at risk and why; `sourcecraft candidates find [PART..]` looks for what could take their place with DigiKey: the
substitutes it names, and its parameter search in the part's narrowest category for active products in stock with
the values of the part's job (single values; ranges, packing and temperature are not searched by), first in the
part's package and then in any, leaving out the last parameters one at a time when nothing is found. Each is
judged by DigiKey's parameters against the part: the same case (DigiKey's own name of it, so every maker's
SOT-23-5 is one) and nothing different is a drop-in (equal when it is the same product of the same maker on
another reel), the same case with something different is pin-compatible, another case is functional. Unknown
values are not differences. Kept with the part, `candidates` (found, from, why, list: mpn, maker, other_maker,
kind, package, stock, price, currency, status, via, description, url, digikey, differs, check), at most four of
each kind, the most interchangeable, other makers and most in stock first; searched again when a week old. The
watch tells each part at risk with its candidates (flag `candidates`) and the part's page shows them. A candidate
is a proposal: its datasheet and pinout are read before it is approved. `sourcecraft candidates choose PART MPN`
approves one: it comes into the catalogue (only considered, not preferred), by its DigiKey code, and becomes an
alternate of the kind it was judged, what differs and what to check written with it, so that its stock is
followed like the part's; `--remove` takes the choice back. The part's page has a button for it where the pages
are served on this machine (`sourcecraft serve`: `POST /api/candidates` with `{"part", "mpn", "on"}`, from these
pages only); on pages written out (`sourcecraft web`) the button copies the command. An approved alternate has a
Remove button beside it on the part's page the same way (`POST /api/alternates` with `{"part", "alt"}`; written out,
it copies `sourcecraft alternate PART ALT --remove`), for a choice made by mistake: the alternate's own part stays
in the catalogue.

**Publishing the pages.** `sourcecraft settings set publish host:/folder` says where this machine publishes a
catalogue's pages (in `<home>/settings.json`, `publish` by catalogue; `none` for nowhere; never from the pages).
`sourcecraft publish` writes them out and copies them there over ssh into a new folder, swapped in whole. Any
command that changes the catalogue (a part added or refreshed, a bill taken from the board, a footprint taken, a
candidate chosen, an alternate approved or removed) publishes them again once at its end, telling it on stderr so
that `--json` stays clean; a change made from the served pages publishes them at once. A failure to publish is
told, and the change stands.

## Products and their state

A product is a board design and its revisions. Its state is the product's, not a single board's: **poc** (proof of concept: until the board exists and its firmware can be worked on), **dev** (the
firmware is being worked on on the board), **pilot**,
**prod**, **obsolete** (more may come). A release (in PCBCraft, `pcbcraft release`) keeps the bill of materials of that
revision in the catalogue, so where each part is used is known without bookkeeping.

What a fab asked for the product's boards is kept with the product: `sourcecraft product quote ID FILE` takes
the figures of the board the quote was for (what `pcbcraft quote BOARD --boards N --json` prints: size, layers,
holes, parts on each side, kinds, joints), the fab, the price of all of it, the fab's own lines and what was
chosen on its form. A quote is a measurement: the figures that were asked and the price that was answered, on a
date. Several of them, for different boards and numbers of boards, are what the price of the next board is
estimated from before it is ordered. `sourcecraft product quotes` lists them; in the product's record they are
the list `quotes`, each with `on`, `fab`, `boards`, `total`, `currency`, `a_board`, `lines`, `options`,
`figures`, `parts`, `rev`.

What the product's parts cost a board is followed over time, as a guide: each line at the cheapest seller in
stock for the year's boards (`build`), in the catalogue's currency through its `rates`, lines without an offer
counted apart. A refresh and a new bill of materials add a point to the list `costs` when that sum moved by more
than a thousandth or the bill changed: `at`, `v`, `currency`, `lines`, `missing`, `bill` (a fingerprint of
part×qty) and `why` (first, prices, offers, bill); the last 1000 are kept. The product's page draws them.

The catalogue's own currency is set with `sourcecraft currency EUR`: the settings keep `currency`, `rates` (one
unit of each other currency in it), `rates_from` and `rates_on`. Without `--rates USD=0.95,..` the rates are the
European Central Bank's daily reference rates, which a refresh takes again once a day. A new home currency starts
the products' cost lines again.

## Settings

`sourcecraft settings` lists every setting: what it is now, where it is kept and how it is changed. The
catalogue's own, shared by all who use it, are kept in its settings (`catalogue`): `currency`, `rates`, and
`watch`, the watch's limits (`out_soon_days` 30, `running_out_days` 60, `notice_days` 30, `pcn_news_days` 90,
`long_lead_days` 270, `exemption_warn_days` 365, `cost_step` 0.001), changed with `sourcecraft settings set KEY
VALUE` (`default` gives back the built-in limit). This machine's are its `settings.json` (`org`, `db`, `parts`: the parts
library's address, or `none`) and the
environment (`SOURCECRAFT_*`, `DIGIKEY_*`, the sellers' keys); they are shown, never the keys or the database's
password. The pages show the same list under Settings, and change the catalogue's there when served by
`sourcecraft serve` (`POST /api/settings` with the header `X-SourceCraft: 1`, on 127.0.0.1 only).

## Sellers, fabs and makers

Three kinds of company, kept apart (Ari 9.12.2026). A **seller** sells parts: DigiKey, Mouser, JLCPCB's parts shop; it is
asked for price, stock and lead time, and its offers are the part's (DigiKey and Mouser with the user's own key;
the part's lifecycle is DigiKey's word when DigiKey has the part, and each seller's own word stays with its offer).
Every answer is kept as a line of the part's history (Ari 11.12.2026): the series over time is what the charts and
the trends are read from. A seller with a daily quota is asked, in a refresh of everything, only about the parts
of active products (not obsolete, not on hold); sellers without one are asked freely. A **fab** makes boards and assembles them: JLCPCB's
board factory. A **maker** makes a part: Texas Instruments, ST; the part's number is the maker's. One company
may be a seller and a fab: it is then in both lists, and the two have nothing else in common.

What a fab can make is public and the same for everyone, so it is kept in this repository beside the facts:
`fabs/NAME.json` (the smallest features it makes without extra cost by layer count, its HDI, where each was read
and when) and `fabs/NAME-stackups.json` (its catalogue of layer build-ups: layer count, finished thickness, outer
and inner copper, the fab's own name of the build-up, and each ply's thickness, material and dielectric
constant). The script that read them from the fab is in `fabs/tools/`. The engine carries them in itself:
`sourcecraft fabs`, `fab show NAME`, `fab stackups NAME`; PCBCraft reads the same through
`sourcecraft::fabs::sources`, so the fab a board is checked against and the fab its runs are kept by are one.

A fab's least is where it stops, not where a board should be drawn. Beside `limits` (the least, by layer count)
the record keeps what the fab says beyond it, each read from its own pages with the day:

- `wished`: what the fab asks for where it names more than a minimum (a ring of 0.25 mm where 0.18 is the least,
  0.35 mm from a pad's hole to a track where 0.28 is). A board drawn at the wish keeps a margin against the
  fab's tolerances; the tightest single feature of a board decides its price class.
- `via` (the smallest via and the sizes that cost more), `copper` (track and space by copper weight),
  `tolerances` (track width ±20 %, a hole's size and place, the plating in it, outline, thickness, impedance).
- `mask` (the opening and the gap a bridge of mask between two pads needs, by the mask's colour and the copper's
  weight: the colour is a choice of making) and `silk` (line, text height, room from a pad).
- `assembly`: the kinds of assembly with their hard gates (sides, layers, thickness, smallest chip, pin pitch,
  rails and fiducials), and the least room between two parts by the kinds of their packages
  (`sourcecraft fab spacing jlcpcb 0402 QFN-24`). Round a QFN or a BGA the fab wants far more room than placing
  needs, which collides with a bypass capacitor's wish to sit close: a tool shows the choice, it does not make it.

What a page of the fab contradicts itself on is written in the notes, not chosen silently.

## Production runs

What a fab made for a product is kept with the product: `sourcecraft product run ID --fab NAME --boards N`, with
the build-up by its name (`--stackup JLC04161H-7628`) or by what it is (`--layers 4 --thickness 1.6 --copper
1/0.5`, the fab's default for those), the fab's order number and what was chosen on its form (`--options
finish=enig,colour=green`). The build-up is copied into the run whole, every ply, as the fab's catalogue had it on
the day: a fab changes its catalogue, and what a board of an old run is made of must still be known when it is
made again or when it fails. In the product's record the runs are the list `runs`, each with `on`, `fab`,
`boards`, `layers`, `thickness`, `stackup`, `options`, `order`, `note`, `rev`.

## Watching

A seller's code is kept on a part only when the seller has the part's maker's number
under it. A bill of materials taken in (`sourcecraft product bom`) checks each line that carries both: a code that
is another part's in the catalogue or at the seller, or that the seller does not have, is listed as not taken and
left out, so a field left on a board from an earlier part does not put that part's price and stock on this one.
`sourcecraft add CODE --mpn NUMBER` refuses the same. An offer on a wrong part is taken away with `sourcecraft offer
PART SELLER CODE --remove`.

A scheduled refresh asks the sellers for stock, price and lifecycle (NRND, obsolete, last-time-buy date). It asks
the sellers a part has an offer from; `sourcecraft refresh PART.. --all-sellers` asks the others too, by the maker's
number. A number several makers use (an original and its copies) is told apart by the part's maker: DigiKey's
look-up by number refuses such a number, so its word search is asked and the product of the part's maker taken;
without a maker the answer names the makers and `--maker` says which. Built:
DigiKey's last day to order is kept with its offer (`last_buy`); the watch tells it while it is ahead, and half a
year or less before it is a stop for a product in pilot or prod. The
risks that matter are those of parts in products in pilot or prod: obsolete or a last-time-buy near, a single
source, too little stock everywhere for a year of building. Each is a warning with the products it touches and the
approved alternates.

### A coming order and how fast the stock goes

A product's next order (`sourcecraft product order ID --on 2027-01-15 --boards 80`) gives each of its parts a need:
pieces a board times boards, less what is on the shelf. A part bought ahead and fitted in-house covers the need;
the watch says so (`the shelf covers the order …`) and asks no more of it.

How fast a seller's stock goes is read from its answers of the last week since the stock last rose: a restock
starts the count again, and a day of answers is enough when the stock falls fast (177 one morning and 10 the next
is about 170 a day, which a month's slope would not see yet). With that rate the watch tells, for the order:

- a seller that has enough now but at this rate is out before the order day: **buy to the shelf now** (bad);
- no seller has enough: whether the maker's lead time brings it back before the day (warn) or not (bad: buy what
  there is, or prepare an alternate);
- only one seller will have enough on the day (warn), or the most any seller has is under three times the need
  (`thin`, warn);
- an alternate that fits the board is measured the same way, by what its sellers will have on the day; one that
  will not have enough either is named so that nobody counts on it.

Within a level the watch puts first what has the least slack: the days until the stock is gone, or comes back,
against the order day (`slack_days` in `watch --json`). Without an order, a part whose every seller is going and
the last of them is gone within a month is a warning too.

A daily question sees 177, then 10, then 0. Parts at risk are asked more often: `sourcecraft refresh --risky` asks
only the parts of active products that no seller has, that go fast enough to be gone within a month, or that a
coming order needs. Run it several times a day; the rest once a day. A seller's daily limit (Mouser: 1000 a day,
30 a minute, shared by every machine on the key) is what keeps the list short. The part's page draws the need as a
line on each seller's stock and the order day as a mark, and carries on this week's burn as the dashed line.

## Life ahead and compliance

A refresh keeps each seller's word of a part's compliance with its offer (`compliance`: rohs, reach, msl, eccn,
hts, origin) and the part's own (DigiKey's word first, then Mouser's, then JLCPCB's), with the seller's signs of its
life (`signals`, `replacement`, `last_buy`). A change in any of them is kept as a notice with the part
(`notices`: at, seller, kind, what, link), as are the maker's notices of change DigiKey lists (`pcns`) for a user
signed in to DigiKey (`sourcecraft seller digikey sign-in`): each with `date`, the day the maker gave it (read from
the notice number PCNyyyymmdd or a day d/Mon/yyyy in its words, empty when neither tells), and `listed`, DigiKey's own
day, which is only when DigiKey last changed its list. A notice is news on its first reading only when the maker gave it
in the last three months.

What the user read in the maker's papers is kept under `declared` (`sourcecraft declare`): `introduced` (year),
`rohs_exemptions`, `pfas` (free, contains, unknown), `declaration` (where it was read) and `checked`.

The part's **life** is read from these (`life` in `show --json` and the bundle): **ended** when the sellers say it is
gone; **high** when they say it is going, give a last day to order, say it is discontinued or suggest a
replacement, or a notice says so; **medium** for softer signs (not normally stocked, one seller only, a maker that
takes more than nine months) or an age near the end of its kind's common life; **low** otherwise. With the year it
came out, the years left are given as a range around how long its kind is commonly made (`rules/life.json`). Each
reason is said.

The watch tells of: a part that is not RoHS compliant (bad); one compliant only by an EU exemption, with the day the
exemption ends (`rules/compliance.json`; a warning within a year, bad once it has ended; flag `rohs-exemption`);
REACH affected; PFAS declared; a likely end of life (as an obsolete part: name the alternate that fits, or flag
`find-alternate`); and the notices of the last month. In dev one step milder, as everything else.

## The web view

The catalogue, products and warnings as pages in a browser, served by `sourcecraft serve` from the organisation's
own catalogue, with a public demo on a made-up organisation. Kept running as a service (launchd with KeepAlive,
systemd with Restart=always), `sourcecraft serve --follow-updates` ends when the sourcecraft it runs is replaced by
an update, so that the service starts the new one; it listens on 127.0.0.1 only.

## The bill of materials in VS Code

The board's bill of materials as a view of its own in VS Code: a table of the lines (references, value, package,
part, marking, sources with price and stock for the number of boards, preferred and lifecycle marks), sortable and
filtered, the problems first. Buttons export it as CSV, the assembly house's BOM and JSON. Built: PCBCraft's VS Code
extension shows it (PCBCraft: Bill of materials), from `pcbcraft bom --json` seen through `sourcecraft bom`.

## The organisation's library: footprints, symbols and 3D models

The footprint (`.kicad_mod`), the symbol (its block of the `.kicad_sym`, with the one it extends) and the 3D model
(STEP) of each part are kept in the catalogue and handed out from it, so that every board takes the same, checked
ones. `sourcecraft cad take [PART..|--product ID] [--again]` copies them out of KiCad's libraries where KiCad is
(the footprint named in `cad`, else the facts', else the board's bill; the symbol in `cad`, else the facts'), with
what the pages show: the footprint and the symbol drawn by KiCad (SVG) and the model as a light mesh. They are
documents of the catalogue, `lib-fp-<Lib__Name>` and `lib-sym-<Lib__Name>` (`footprint`/`symbol`, `kicad_mod`,
`step`, `model_name`/`kicad_sym`, `svg`, `mesh`, `source`, `taken`, `rev`), and the part names them in `view`.

With the board's own KiCad project, `sourcecraft cad take --product ID --project DIR` reads its schematics (each
reference's symbol, footprint, value and part number, the symbols as the schematics keep them) and its
`fp-lib-table`: what the catalogue does not name is taken as the board draws it, a footprint from the project's own
library (with its model under `${KIPRJMOD}`), a symbol from KiCad's libraries or else from the schematic. The bill's
references tell which part is which. Where the board and the bill differ, a part number other than the part's, or
a symbol of the same family but another part (`STM32L412KBTx` for `STM32L432KBU6`; an `x` stands for any
letter), it is said and kept with the product, `board` (project, read, differs: part, what), for the watch (flag
`board`) and the product's page: the bill is then taken anew from the board.

`sourcecraft cad check [PART..|--product ID]` checks each part: every pin of the symbol has a pad on the footprint
and every pad a pin, the pads are as many as the datasheet's package has pins (one more: an exposed pad?), there is
a 3D model and it sits inside the courtyard. The result is kept in `view.checks` (level, what) and shown on the
part's page; a take checks too.

**Revisions.** The part has a revision, `rev`: it is raised when what the part is drawn or modelled with changes,
a new footprint, model or symbol or a change in one, and each change is written in `revs` (rev, at, footprint,
symbol, footprint_rev, symbol_rev, what), the part's change log. A library document changed by a new take keeps
its old self in the archive, `<document>--r<N>`, for the boards made with it. Each line of a product's bill names
the revision of its part the board took (`part_rev`): a new bill takes the parts as they are then and lists those
changed since the board's last bill, to be checked on the new revision of the board, and the watch says of each
active board that uses an older revision of a part (flag `library`), when a footprint or symbol the board took
is another or changed since; one added where the part had none is not a change to the board.

`sourcecraft cad export DIR [PART..|--product ID] [--as-of DAY]` writes the library out as KiCad's:
`<org>.pretty/`, `<org>.kicad_sym` and `<org>.3dshapes/`, each footprint naming its model where it was written;
`--as-of` writes them as they were on that day, from the archive, for an old board. KiCad's libraries are
CC-BY-SA 4.0 with an exception for designs made with them; each copy says so in `source`.

## A board's own library

`sourcecraft cad board DIR` gathers everything a KiCad project draws with into the project: the symbols its schematics
keep, the footprints of its board (test points, holes and others that are in no bill too) and their 3D models, into
`DIR/lib` (`<name>.kicad_sym`, `<name>.pretty`, `<name>.3dshapes`). The schematics, the board and the two library
tables are then made to use it and nothing else, every path from `${KIPRJMOD}`: the folder opens the same on a machine
with no other library. Without `--write` it only tells what it would do. Run again, it takes in what has come since.

- **Symbols.** The basic parts (resistors, capacitors, inductors, diodes, transistors, switches, plain connectors, test
  points, supplies) come in SourceCraft's own drawing (`engine/src/symlib.rs`), made from the part's function and, where
  a package decides the pin numbers, the maker's datasheet. One takes the place of the schematic's symbol only when
  every pin has the same number, place and kind; else the schematic's own is kept. So no wire moves and no net changes.
  `sourcecraft cad library DIR` writes SourceCraft's own library out: symbols, footprints and 3D models, CC0. The same
  parts are on parts.hardcraft.ai, from a database of their own (`library/web/schema.sql`), with the datasheet pages each
  was read from and the boards it is known to work on.
  Errata sheets and the makers' development kits are digested there too, one digest a document for every part it covers
  ([part-documents.md](part-documents.md)); `sourcecraft parts add` puts them into the project's `lib/notes/`.
  A catalogue may take its parts into use only from there (`sourcecraft settings set drawings library`): what is new waits in
  `sourcecraft parts wanted` until the library has drawn it, and no other drawing is offered (`gate()` in `partslib.rs`).
- **Solder paste.** Drawn into every footprint on its paste layer, so the fab needs nothing else. A lead's pad gets paste over
  the whole pad, or with the maker's margin (`paste_margin` in the reading). The centre pad of a no-lead package gets
  windows of about 1.35 mm with gaps between them (`windows()` in `library/draw.py`): the maker's share of the pad where
  the datasheet tells one (`paste_coverage`), otherwise 80 % of a pad under 2 mm across, 72 % up to 4 mm and 65 % of a
  larger one. Those three are our own choice, not a standard's. The centre pad under gull-wing leads hangs above the board and gets
  paste in full. A ring round a sound port gets it in four parts, clear of the hole. All of it is meant for a 0.125 mm stencil;
  for another thickness the fab, or you, scale the windows. The part's page tells the windows and the share, counted from the
  footprint itself.
- **Footprints.** From the project's own library, else the catalogue's, else KiCad's. One that is not on the board yet comes as
  SourceCraft's own when there is one with the same pads (`library/make.py`: pads by IPC-7351B from the package's
  measures); one that is on the board stays as it is, for its copper is made for those pads.
- **3D models.** The footprint carries its model's place and turn, so a model put right once is right on every board.
  Where KiCad has no file for a model a footprint names, SourceCraft's own is used when there is one (made
  from the same measures as the footprints, with a small mark on top). `--models` has KiCad draw each model and tells those that
  reach out of the courtyard; a connector over the board's edge does, rightly.
- **Origins.** `lib/library.json` names each piece's source. What came from KiCad's libraries is CC-BY-SA 4.0 with their
  exception for designs: a repository that hands the library itself on must say so.
