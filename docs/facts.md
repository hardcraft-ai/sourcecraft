# Facts about a part

What is the same for everyone who uses a part, in one file per part: `facts/<maker>/<number>.json`. The maker's
folder and the file are named by the maker and the orderable number, letters, digits, `-`, `.` and `_` kept and
anything else written as `-` (`Texas Instruments` → `Texas-Instruments`).

```json
{
  "mpn": "STM32F072C8T6",
  "maker": "STMicroelectronics",
  "description": "32-bit Arm Cortex-M0 microcontroller, 48 MHz, 64 KB flash, 16 KB RAM, USB device and CAN",
  "package": { "name": "LQFP-48", "pins": 48, "pitch": 0.5, "body": [7, 7] },
  "marking": "STM32 | F072C8T6 | {Y}{WW} | {R}",
  "footprints": ["Package_QFP:LQFP-48_7x7mm_P0.5mm"],
  "symbols": ["MCU_ST_STM32F0:STM32F072C8Tx"],
  "design": [
    "2.0 to 3.6 V supply; 100 nF at every VDD pin and 4.7 µF for the lot, 1 µF and 10 nF at VDDA",
    "USB needs no crystal: the internal 48 MHz oscillator trims itself to the bus",
    "BOOT0 high at reset starts the built-in bootloader (USB DFU, USART): tie it low to start from flash"
  ],
  "lifecycle": "active",
  "read": [
    { "facts": ["package", "marking", "footprints"], "doc": "https://…", "where": "package and marking sections", "on": "2026-12-05" }
  ]
}
```

| Field | What |
|---|---|
| `mpn`, `maker` | The orderable number, with its package and packing suffix, and its maker. |
| `description` | What it is, in our own words, one line. |
| `package` | `name` as the datasheet calls it; `pins`, `pitch` and `body` (width, length) in millimetres when given; `exposed_pad` when there is one. |
| `marking` | Its lines from top to bottom with ` \| ` between them. What changes from piece to piece (date code, lot, plant, assembly site) is in braces with a letter for it: `{Y}{WW}`. Left out when the datasheet gives none. |
| `footprints` | KiCad library footprints that fit, by their library name. Only KiCad's own libraries, not anyone's private one. |
| `symbols` | KiCad library symbols that fit: the same pins by number and name as the datasheet's pin table for this package. Only KiCad's own libraries. |
| `design` | What a designer must know to put the part on a board, at most 16 short lines of our own: the supply range, pins that need something (a pull-up, a level, never left open), the parts it needs around it with their values, limits that bite. Not the datasheet retold: what one would otherwise open it for. |
| `lifecycle` | `active`, `nrnd`, `last-time-buy`, `obsolete` or `preview`, when known, with where it was read. |
| `read` | For each reading: which facts, the document's address, where in it, and the date. |

## Rules

- Read from the maker's own datasheet. A seller's page may point the way; the datasheet decides.
- Our own words and measures. No sentence, table or drawing of the datasheet is copied, not even in part.
- Nothing guessed: no marking is better than a wrong one.
- Only facts that hold for everyone. Which products use a part, prices, stock and preferred parts belong to an
  organisation and stay in its own catalogue.

`sourcecraft facts check` checks every file: the fields there, the names matching the file and folder, the braces of
the marking paired, symbols and footprints named `LIBRARY:NAME`, the design lines short, the lifecycle word known,
each reading with its address and date.

A **digest** is not a public fact either: the datasheet read once and written down at length, one Markdown file per
part (`<home>/digests/<Maker>/<NUMBER>.md`, `sourcecraft digest NUMBER`, taken in with `sourcecraft digest put FILE.md`),
so that the PDF is not taken apart again for every board. It is the reader's own notes and stays with the user; the facts are what was distilled from it for
everyone.

`sourcecraft lookup NUMBER` answers with the facts and the organisation's catalogue together, the line that puts the
part on a schematic, and what is still missing. An organisation's own symbol or footprint (a library of its own) is
not a public fact: it is kept in the catalogue (`sourcecraft cad`).

## What they are for

- **The package check** of a board review (PCBCraft): the footprint on the board against the package the datasheet
  gives for the number ordered. A mismatch blocks manufacturing until a person decides.
- **The 3D view and the camera**: the marking drawn on the part, and a photo of an assembled board checked against it.
- **Harmonising**: the same part checked once, for every project and organisation that uses it.
- **Looking a part up once**: the symbol, the footprint, the datasheet's address and what a designer must know are
  found by the first board that considers the part, also when it does not choose it, and are there for the next.
