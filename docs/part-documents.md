# Errata sheets and development kits, digested

A datasheet says what a part should do. Two other documents of the maker say what it does and how it is meant to be used:
the errata sheet, and the development kit with its schematic. parts.hardcraft.ai has a digest of them beside the parts,
in our own words, with a link to the page of the maker's document. Neither the documents nor their sentences are copied.

One JSON file a document; `python3 library/load.py --docs FILE.json..` looks it through and puts it in the database. The
parts are found by the maker and by how their order numbers begin (`covers`), so a part drawn later has its errata at once.

| Field | |
|---|---|
| `id`, `kind` | the maker's number of the document or of the kit; `errata` or `kit` |
| `maker`, `title`, `url`, `revision`, `date`, `sha256`, `fetched` | the document, as it was read |
| `reads` | 1: read once. 2: another reader, working apart, held every line against the document |
| `covers` | how the order numbers begin, as `AVR128DB48`; at least five letters and digits |
| `summary` | what a board's designer must know first, then the firmware's writer |
| `silicon` | errata: the revisions the sheet tells of |
| `page_url`, `schematic_url`, `mounted` | kit: its page, its schematic, the exact number of the part on it |
| `note` | what else the reader should know of the document itself, as that it is older than its sisters |
| `items` | in the document's order, each with its `page` (or `section`) |

An erratum has `block`, `title`, `what`, `workaround` (null when the maker gives none), `affects` (silicon revisions), `only`
(parts of the family it is limited to, or null) and `impact`: `circuit` when it changes what is drawn or soldered, `limits` when a
figure is worse than the datasheet's, `firmware` otherwise. The page shows them in that order, the firmware's folded.
Every erratum of the sheet is an item: the count is held against the sheet's own table.

An item of a kit has `block` (Supply, Decoupling, Clock, Reset and boot, Programming, USB, Radio, Memory and peripherals, Pins,
Use, Files, Limits) and `text`, with values as the maker prints them; `doc` is `schematic` when the page is of the schematic, not of the guide.

Programs get them from `/api/docs?part=ID` (JSON) and `/doc/ID.md` (text); `/api/index` tells which parts have which.
A wrong way round is worse than none: what the document leaves unclear is told as unclear.
