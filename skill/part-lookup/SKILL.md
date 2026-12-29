---
name: part-lookup
description: Look an electronic part up once and keep what was found for every board after it - before searching KiCad's libraries for a symbol or a footprint, or fetching and reading a datasheet, ask SourceCraft what is already known (sourcecraft lookup, sourcecraft digest), and when something is missing find it once - the exact number to order, the sellers' offers, the maker's datasheet read and written down as a digest, package, footprint, symbol, and what a designer must know - and write it into the catalogue, the digests and the public facts. Use when a schematic or board needs a part (a regulator, a microcontroller, a connector, a sensor), when you are about to look for a symbol, a footprint or a datasheet, when a part number comes up that nobody has looked up yet, when candidates for a part are compared, or when the user asks what is known about a part.
---

# A part is looked up once

Finding a part's symbol in KiCad's libraries, its footprint, its datasheet and the lines in it that matter takes
the same work every time, and its result is the same for everyone. So it is done once: the first board that
considers a part writes what it found into SourceCraft, and every board after it asks there first.

Three places hold it. They are files beside the catalogues, or tables of the organisation's database: the
commands are the same, and you never need to know which (`sourcecraft db` tells).

- **The digest**: the datasheet read once and written down in the reader's own
  words, so that nobody takes the PDF apart a second time. The user's own notes, beside the catalogues.
- **The public facts**: what is the same for everyone. Package, marking,
  footprints and symbols of KiCad's own libraries, what a designer must know, lifecycle, and where each was read.
- **The organisation's catalogue**: what is the organisation's own. The sellers' codes and offers, the shelf, why
  the part was considered, and a symbol or footprint of the organisation's own library.

## 1. Ask first

```sh
sourcecraft lookup TPS62840DLCR            # --org NAME when there are several catalogues
sourcecraft list buck                      # no number yet: what the catalogue has of the kind, ★ preferred first
```

`sourcecraft show PART` says in its first line whether the part is preferred or a candidate.

`lookup` answers with everything known and ends with what is missing. When it says `nothing missing`, do not
search anywhere: its `use` line puts the part on the schematic (`pcbcraft schematic add FILE SYMBOL --footprint …
--field MPN=… --field LCSC=… --field Datasheet=…`), and its `design` lines say what the part needs around it.
Exit code 1 from `lookup` means something is missing, not that the command failed; `--json` gives the same as
data.

A `library` line means that the public parts library has a symbol, a footprint and a 3D model of this very number, drawn
from its maker's datasheet and free to use: `sourcecraft parts add PROJECT NUMBER` puts them into the KiCad project and says
the name to draw with. The line also tells when the maker has ended the part. (No line at all may only mean that the
index has never been taken: `sourcecraft parts sync`.)

An `errata` or `maker's use` line means that the library has digested the maker's errata sheet or development kit for this
part: `sourcecraft parts notes NUMBER` prints them. (Without the command: `https://parts.hardcraft.ai/part/NUMBER.md`.) Read them before the part is chosen or drawn, tell the user the faults
that touch the circuit, and open the maker's own page before a decision rests on one. No such line does not
mean that there are no errata: look at the maker's.

Some catalogues take a part into use only through the parts library (`sourcecraft settings` says `drawings library`).
There a part goes on a board with `sourcecraft parts add`, never with a symbol or footprint of KiCad's libraries, and
`lookup` offers no other. A new part is added as any (step 1 below) and waits: `lookup` says `not in the parts library`,
`sourcecraft parts wanted` lists all that wait, those of products first. `prefer` and `cad --symbol` refuse it until it is
drawn. When the user keeps the library, read the part into it now, by their own guide for it; else ask the user whether it
may be asked for on the library's page. When a board cannot wait, say which parts wait and let the user decide; do not turn the
setting off yourself. A board drawn before keeps what it has.

A question about the part itself (which pin does what, what a mode needs, a register, a limit) is answered from
the digest: `sourcecraft digest NUMBER`. Open the datasheet only for what the digest lists as not covered, and
when you had to, add what you read to the digest (`sourcecraft digest NUMBER > f.md`, add to the file,
`sourcecraft digest put f.md`).

Choosing among several parts of a kind: look every candidate up, the preferred (★) ones first.

Plain resistors, capacitors and the like (any approved maker's of the same kind and value will do) are generic
parts: nobody reads a datasheet for a 10 kΩ resistor. `lookup` says so in a `hint` line; `sourcecraft generic
PART` marks the part, and `lookup` then asks only for the symbol and the footprint the organisation uses for
its kind and size (`sourcecraft cad PART --symbol Device:R --footprint Resistor_SMD:R_0402_1005Metric`). The
steps below are for parts with a function of their own: integrated circuits, connectors, crystals, anything
whose pins or limits a designer must know. Those are never marked generic to make `lookup` content.

## 2. What is missing is found once, in full

Do every step below for a part you seriously consider, also when it may not end up on this board: the next
board will consider it too. Tell the user in a line or two what you are doing, not every step.

1. **The number to order.** The exact orderable number with its package and packing suffix, not the family
   name. The maker's page or the datasheet's ordering table gives it; when a page lists several, pick with the
   user. Then `sourcecraft add NUMBER --candidate --maker "NAME" --note "considered for <what kind of use>:
   <why>"`: the sellers are asked and their codes kept (the JLCPCB code is what an assembled board is ordered
   by). A link to a seller's page works as well (`sourcecraft add URL --candidate`). `--candidate` matters: a
   part added without it is marked as one the organisation prefers, and that is the user's word, not yours.
   When a seller answers `several makers have a part of this number`, the maker named with `--maker` (as that
   seller writes it) picks the one meant. A part that has an offer from only one seller is asked of the others
   with `sourcecraft refresh PART --all-sellers`.
2. **The datasheet.** `lookup` shows the address a seller gave. Check that it is the maker's own document for
   this number, not a seller's copy or a family brochure; when none or a wrong one came,
   `sourcecraft add NUMBER --datasheet URL`. Read the document itself, with whatever your tools read a PDF
   with: a web fetch that hands back a saved PDF file is read with your file reader, some pages at a time (the
   ordering table, the pin table, the ratings and characteristics, the application section, the package
   drawing). What a search engine shows of it, or a seller's summary, is not the datasheet: nothing is written
   from those. When the document cannot be read at all, stop here and say so: the part stays in the catalogue
   with its address, and `lookup` goes on saying what is missing. Do not save the datasheet into any
   repository: the address is what is kept. When the maker's own file cannot be read but a copy of the same
   document can (the same document number and revision), read the copy, keep the maker's address as the
   datasheet, and say on the digest's `Read:` line which copy it was. When the address a seller gave is
   of an older revision than the maker's current one, read the current one and record its address the same
   way (`sourcecraft add NUMBER --datasheet URL`).
3. **The digest**: read the datasheet once, all of it that a designer or a firmware writer will need, and write
   it down in a file of your own (anywhere outside the project, a temporary folder will do); `sourcecraft
   digest put FILE.md` checks it and keeps it where the digests are. The first three lines are fixed (the
   title names the part and its maker), the sections are these, leaving out what the part does not have:

   ```markdown
   # TPS62840DLCR (Texas Instruments)
   Datasheet: https://www.ti.com/lit/ds/symlink/tps62840.pdf
   Read: 2026-12-07 (revision as printed on the datasheet)

   ## What it is
   ## Package and pins        every pin: number, name, what it is and what it needs (a table of your own)
   ## Supply and limits       the ranges it works in, the absolute limits that bite, currents, temperatures
   ## Using it                the circuit around it with values, how to choose them, layout the maker asks for
   ## Behaviour               modes, start-up, timing, defaults, protections, what surprises
   ## Interface and registers address, commands, the registers that matter, with reset values
   ## Variants                the other numbers of the family and what differs (package, voltage, packing)
   ## Not covered here        what was left out, with the datasheet's section for each
   ```

   Your own words, your own tables: numbers, pin names and register names are the part's facts and are written
   as they are; sentences, whole tables and figures of the datasheet are not copied. Say the section or page a
   value came from where a reader may want to check it (`(sec. 7.3)`). A long datasheet (a microcontroller) gets
   what a board needs (supply, pins by function, clocks, boot, programming) and names the rest under "Not
   covered". Then `sourcecraft digest put FILE.md`: it says what is wrong when it does not keep it.
4. **The facts**, distilled from the digest, written as JSON in a file of your own and taken in with
   `sourcecraft facts put FILE.json` (checked first; it says what is wrong). `mpn` and `maker` name the part,
   the maker spelled as its other parts in the facts spell it, else by its short name (`Microchip`, `Texas
   Instruments`). The form, every field but the first four and `read` left out when not known:

   ```json
   {
     "mpn": "REG33-ADJ/TR",
     "maker": "Acme Semiconductor",
     "description": "Low-dropout regulator, 3.3 V, 300 mA, 1 uA quiescent current",
     "package": { "name": "SOT-23-5", "pins": 5, "pitch": 0.95, "body": [1.6, 2.9] },
     "marking": "R33{Y}",
     "lifecycle": "active",
     "footprints": ["Package_TO_SOT_SMD:SOT-23-5"],
     "symbols": ["Regulator_Linear:AP2112K-3.3"],
     "design": ["Input 2.5 to 6 V", "1 uF ceramic at the input and at the output", "EN must not be left open"],
     "read": [
       { "doc": "https://acme.example/reg33.pdf", "where": "pages 1, 4 and 12", "facts": ["package", "marking", "design"], "on": "2026-12-07" }
     ]
   }
   ```

   (A made-up part, to show the form.) `body` is width and length in millimetres, `lifecycle` one of active,
   nrnd, last-time-buy, obsolete, preview; in a marking `{Y}` stands for what changes from piece to piece.
   What each field is for:
   - `package`: its name as the datasheet calls it, pins, pitch, body, for this very number.
   - `footprints`: the footprint of KiCad's libraries that fits (`pcbcraft schematic symbols WORDS` lists
     symbols with their footprints; KiCad's footprint libraries are named by the package). Compare pitch, body
     and pad count with the datasheet's drawing, not the name alone. A footprint that has the package's
     pitch, body and pads but differs from the land pattern the datasheet recommends (a centre pad with copper
     and paste where the maker draws none, pads of another length) is neither taken nor left out in silence:
     whether the difference matters is the user's decision. Tell the user what differs, and write it as a
     `design` line in your own words, so that the next board knows. When the user takes KiCad's footprint, it
     goes in `footprints`; when not, the organisation's own goes in with step 5.
   - `symbols`: the symbol of KiCad's libraries that fits: `pcbcraft schematic symbols stm32f072 48`. It fits
     when its pins have the same numbers and names as the datasheet's pin table **for this package**. To see
     a symbol's pins, put it on a schematic of its own, in a folder of its own, and list it: `pcbcraft
     schematic new DIR/s.kicad_sch`, `pcbcraft schematic add DIR/s.kicad_sch LIB:NAME` (it says the reference
     it gave, U1), `pcbcraft schematic pins DIR/s.kicad_sch U1`. The
     symbol's own description is not a source: where it and the datasheet differ, the datasheet is right. A
     symbol of a pin-compatible part of another maker fits too; say so in the description. None fits: leave the field
     out and see step 5.
   - `design`: what a designer must know to put the part on a board, at most 16 short lines of your own: the
     supply range, pins that need something (a pull-up, a level, never left open), the parts it needs around it
     with their values, limits that bite (a maximum input voltage close to the rail, a minimum load). Think of
     what you would otherwise open the datasheet for. Never its sentences, tables or figures.
   - `marking`, `lifecycle` when the datasheet or the maker's page gives them.
   - `read`: for each reading the facts it gave, the document's address, where in it, the date.
   Nothing guessed: a field left out is better than a wrong one. Then `sourcecraft facts check`.
5. **A symbol or footprint of the organisation's own**, when KiCad's libraries have none that fits or the
   organisation draws its own: `sourcecraft cad PART --symbol MyLib:TPS62840 --footprint MyLib:SON-8`. It is kept
   in the catalogue, not in the public facts. Drawing a new symbol is work of its own: ask before starting it.
6. `sourcecraft lookup NUMBER` again: it now says `nothing missing`, or what you chose to leave (say why to the
   user: no symbol in KiCad's libraries, no marking in the datasheet).

A candidate that was not chosen stays in the catalogue with its note (`considered for …, not chosen: quiescent
current too high`): the next board need not find that out again.

## 3. Generic parts

A 10 kΩ 0603 resistor or a 100 nF 0402 capacitor has no datasheet worth reading for a schematic: the catalogue
has the organisation's usual ones (`sourcecraft list 0603`), and KiCad's `Device:R`, `Device:C` with the
footprint of the size are the symbol and footprint. Look up by number only where the part's own properties
matter (a shunt, a crystal's load capacitors, an inductor of a converter).

## 4. Keeping it for everyone

- The catalogue keeps its own record of changes (a git repository of the organisation, or the database's).
- The digests are the user's own notes, and may hold the organisation's own conclusions: `digest put` keeps
  them with the catalogues. They are never sent to the public facts or anywhere else.
- The facts `facts put` keeps are the organisation's copy. Publishing them (writing them into the public
  SourceCraft repository with `sourcecraft facts dump DIR`, a commit there, a push, a pull request) is the
  user's decision: say that there are new facts, and do it only when they say so.
- The public facts never say which board or organisation uses a part, what it costs or why it was chosen: that
  is the catalogue's note.

## Never

- Copy text, tables or figures of a datasheet anywhere, or save the datasheet into a repository.
- Write a fact or a line of a digest you did not read in the maker's own document.
- Mark a part preferred, or call another part an alternate, without the user saying so.
