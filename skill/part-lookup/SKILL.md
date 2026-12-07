---
name: part-lookup
description: Look an electronic part up once and keep what was found for every board after it - before searching KiCad's libraries for a symbol or a footprint, or fetching a datasheet, ask SourceCraft what is already known (sourcecraft lookup), and when something is missing find it once - the exact number to order, the sellers' offers, the maker's datasheet, package, footprint, symbol, and what a designer must know - and write it into the catalogue and the public facts. Use when a schematic or board needs a part (a regulator, a microcontroller, a connector, a sensor), when you are about to look for a symbol, a footprint or a datasheet, when a part number comes up that nobody has looked up yet, when candidates for a part are compared, or when the user asks what is known about a part.
---

# A part is looked up once

Finding a part's symbol in KiCad's libraries, its footprint, its datasheet and the lines in it that matter takes
the same work every time, and its result is the same for everyone. So it is done once: the first board that
considers a part writes what it found into SourceCraft, and every board after it asks there first.

Two places hold it (the `sourcecraft` skill tells more of each):

- **The public facts** (`facts/<Maker>/<NUMBER>.json`): what is the same for everyone. Package, marking,
  footprints and symbols of KiCad's own libraries, what a designer must know, lifecycle, and where each was read.
- **The organisation's catalogue**: what is the organisation's own. The sellers' codes and offers, the shelf, why
  the part was considered, and a symbol or footprint of the organisation's own library.

## 1. Ask first

```sh
sourcecraft lookup TPS62840DLCR            # --org NAME when there are several catalogues
sourcecraft list buck                      # no number yet: what the catalogue has of the kind, ★ preferred first
```

`lookup` answers with everything known and ends with what is missing. When it says `nothing missing`, do not
search anywhere: its `use` line puts the part on the schematic (`pcbcraft schematic add FILE SYMBOL --footprint …
--field MPN=… --field LCSC=… --field Datasheet=…`), and its `design` lines say what the part needs around it.
Exit code 1 means something is missing; `--json` gives the same as data.

Choosing among several parts of a kind: look every candidate up, the preferred (★) ones first.

## 2. What is missing is found once, in full

Do every step below for a part you seriously consider, also when it may not end up on this board: the next
board will consider it too. Tell the user in a line or two what you are doing, not every step.

1. **The number to order.** The exact orderable number with its package and packing suffix, not the family
   name. The maker's page or the datasheet's ordering table gives it; when a page lists several, pick with the
   user. Then `sourcecraft add NUMBER --note "considered for <what kind of use>: <why>"`: the sellers are asked
   and their codes kept (the JLCPCB code is what an assembled board is ordered by). A link to a seller's page
   works as well (`sourcecraft add URL`).
2. **The datasheet.** `lookup` shows the address a seller gave. Check that it is the maker's own document for
   this number, not a seller's copy or a family brochure; when none or a wrong one came,
   `sourcecraft add NUMBER --datasheet URL`. Read it where it is. Do not save it into any repository: the
   address is what is kept.
3. **The facts**, written to `facts/<Maker>/<NUMBER>.json` (`sourcecraft facts show` of another part shows the
   form; `docs/facts.md` of the SourceCraft repository has every field):
   - `package`: its name as the datasheet calls it, pins, pitch, body, for this very number.
   - `footprints`: the footprint of KiCad's libraries that fits (`pcbcraft schematic symbols WORDS` lists
     symbols with their footprints; KiCad's footprint libraries are named by the package). Compare pitch, body
     and pad count with the datasheet's drawing, not the name alone.
   - `symbols`: the symbol of KiCad's libraries that fits: `pcbcraft schematic symbols stm32f072 48`. It fits
     when its pins have the same numbers and names as the datasheet's pin table **for this package**. A symbol
     of a pin-compatible part of another maker fits too; say so in the description. None fits: leave the field
     out and see step 4.
   - `design`: what a designer must know to put the part on a board, at most 16 short lines of your own: the
     supply range, pins that need something (a pull-up, a level, never left open), the parts it needs around it
     with their values, limits that bite (a maximum input voltage close to the rail, a minimum load). Think of
     what you would otherwise open the datasheet for. Never its sentences, tables or figures.
   - `marking`, `lifecycle` when the datasheet or the maker's page gives them.
   - `read`: for each reading the facts it gave, the document's address, where in it, the date.
   Nothing guessed: a field left out is better than a wrong one. Then `sourcecraft facts check`.
4. **A symbol or footprint of the organisation's own**, when KiCad's libraries have none that fits or the
   organisation draws its own: `sourcecraft cad PART --symbol MyLib:TPS62840 --footprint MyLib:SON-8`. It is kept
   in the catalogue, not in the public facts. Drawing a new symbol is work of its own: ask before starting it.
5. `sourcecraft lookup NUMBER` again: it now says `nothing missing`, or what you chose to leave (say why to the
   user: no symbol in KiCad's libraries, no marking in the datasheet).

A candidate that was not chosen stays in the catalogue with its note (`considered for …, not chosen: quiescent
current too high`): the next board need not find that out again.

## 3. Generic parts

A 10 kΩ 0603 resistor or a 100 nF 0402 capacitor has no datasheet worth reading for a schematic: the catalogue
has the organisation's usual ones (`sourcecraft list 0603`), and KiCad's `Device:R`, `Device:C` with the
footprint of the size are the symbol and footprint. Look up by number only where the part's own properties
matter (a shunt, a crystal's load capacitors, an inductor of a converter).

## 4. Keeping it for everyone

- The catalogue commits by itself (it is a git repository of the organisation).
- The facts folder is part of a git repository (the SourceCraft repository or the user's copy of it): commit a
  new or changed fact file there with a message that names the part. Sending it on (a push, a pull request to
  the public facts) publishes it: ask the user once, and do it only when they say so.
- The public facts never say which board or organisation uses a part, what it costs or why it was chosen: that
  is the catalogue's note.

## Never

- Copy text, tables or figures of a datasheet anywhere, or save the datasheet into a repository.
- Write a fact you did not read in the maker's own document.
- Mark a part preferred, or call another part an alternate, without the user saying so.
