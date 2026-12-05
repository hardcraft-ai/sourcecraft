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
| `lifecycle` | `active`, `nrnd`, `last-time-buy`, `obsolete` or `preview`, when known, with where it was read. |
| `read` | For each reading: which facts, the document's address, where in it, and the date. |

## Rules

- Read from the maker's own datasheet. A seller's page may point the way; the datasheet decides.
- Our own words and measures. No sentence, table or drawing of the datasheet is copied, not even in part.
- Nothing guessed: no marking is better than a wrong one.
- Only facts that hold for everyone. Which products use a part, prices, stock and preferred parts belong to an
  organisation and stay in its own catalogue.

`sourcecraft facts check` checks every file: the fields there, the names matching the file and folder, the braces of
the marking paired, the lifecycle word known, each reading with its address and date.

## What they are for

- **The package check** of a board review (PCBCraft): the footprint on the board against the package the datasheet
  gives for the number ordered. A mismatch blocks manufacturing until a person decides.
- **The 3D view and the camera**: the marking drawn on the part, and a photo of an assembled board checked against it.
- **Harmonising**: the same part checked once, for every project and organisation that uses it.
