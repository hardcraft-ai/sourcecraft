"""python3 -I against_kicad.py LIBRARY.json LIB.kicad_sym PRETTY OUT.json: hold the library against the KiCad libraries installed here.

LIBRARY.json is the parts-library.json of `sourcecraft parts sync`; LIB.kicad_sym and PRETTY are what `sourcecraft parts add` writes. Nothing of KiCad's
is kept: the two are only compared, and what differs is to be looked up in the maker's datasheet. Two questions:
  pins  the KiCad symbol of the same part (its name is the start of the order number, as many pins): is each number the same pin?
  pads  the footprint that symbol names, else the nearest KiCad footprint with the same pad numbers: do the pads lie alike?
"""
import collections, json, math, os, re, sys

KICAD = os.environ.get("KICAD_SHARE", "/Applications/KiCad/KiCad.app/Contents/SharedSupport")
TOKEN = re.compile(r'"((?:[^"\\]|\\.)*)"|([()])|([^\s()"]+)')


def parse(text):
    stack = [[]]
    for s, b, w in TOKEN.findall(text):
        if b == "(":
            stack.append([])
        elif b == ")":
            top = stack.pop()
            stack[-1].append(top)
        else:
            stack[-1].append(w or s)
    return stack[0][0]


def kids(node, name):
    return [n for n in node if isinstance(n, list) and n and n[0] == name]


def pins_of(symbol):
    out = {}
    for unit in kids(symbol, "symbol"):
        for p in kids(unit, "pin"):
            out[kids(p, "number")[0][1]] = (kids(p, "name")[0][1], p[1])
    return out


def kicad_symbols():
    out = []
    for f in sorted(os.listdir(KICAD + "/symbols")):
        path = f"{KICAD}/symbols/{f}"
        files = [path] if f.endswith(".kicad_sym") else [f"{path}/{g}" for g in sorted(os.listdir(path)) if g.endswith(".kicad_sym")] if os.path.isdir(path) else []
        if f.startswith(("power", "Device", "Connector", "Simulation", "Graphic", "Mechanical")) or "IEEE" in f:
            continue
        found = {s[1]: s for p in files for s in kids(parse(open(p, encoding="utf-8").read()), "symbol")}
        for name, s in found.items():
            base = s
            while kids(base, "extends"):
                base = found[kids(base, "extends")[0][1]]
            prop = {p[1]: p[2] for p in kids(base, "property")}
            prop.update({p[1]: p[2] for p in kids(s, "property") if p[2]})
            out.append({"lib": f.split(".")[0], "name": name, "pins": pins_of(base), "footprint": prop.get("Footprint", "")})
    return out


plain = lambda s: re.sub(r"[^A-Z0-9]", "", s.upper())


def pattern(name):
    """STM32F103C_8-B_Tx names several order numbers: _a-b_ is a choice, x any character."""
    out = ""
    for piece in re.split(r"(_[A-Z0-9]+(?:-[A-Z0-9]+)+_)", name):
        if re.fullmatch(r"_[A-Z0-9]+(?:-[A-Z0-9]+)+_", piece):
            out += "(?:" + "|".join(piece.strip("_").split("-")) + ")"
        else:
            out += "".join("." if c == "x" else c.upper() for c in piece if c.isalnum())
    return re.compile(out)


SAME = [("GND", "VSS", "AGND", "DGND", "PGND", "VSSA", "EP", "PAD", "EPAD", "THERMALPAD", "GNDA", "V", "VEE", "GNDEP", "THPAD", "PADDLE", "TAB", "SGND", "EXPPAD", "EXP", "COM"), ("VCC", "VDD", "VIN", "VS", "VIO", "VDDIO", "VCCIO", "V", "IN", "VI", "INPUT", "VDDA", "AVDD", "DVDD", "AVCC", "VBAT", "VSUP", "VM", "VDDD", "VEXT", "VDD33", "VDD3V3", "SUPPLY"),
        ("OUT", "VOUT", "VO", "OUTPUT", "Q", "Y"), ("NC", "DNC", "NIC", "RESERVED", "RSVD", "RES", "N", "DNU"), ("EN", "CE", "ON", "SHDN", "OE", "ONOFF", "STBY", "SHUTDOWN", "ENABLE", "SD", "NSHDN", "XSHUT"), ("SDA", "SDI", "DIN", "MOSI", "DI", "SI", "DATA", "COPI"), ("SCL", "SCK", "CLK", "SCLK", "SPC", "SK"),
        ("SDO", "DO", "MISO", "DOUT", "SO", "CIPO"), ("CS", "NSS", "SS", "NCS", "CSN", "CSB", "SCS", "SCSN", "CEN"), ("FB", "ADJ", "VFB", "FEEDBACK"), ("SW", "LX", "PH", "PHASE", "SWITCH"), ("BST", "BOOT", "CBOOT", "BS", "CB", "BOOST"), ("BP", "BYP", "NR", "BYPASS", "SS"), ("G", "GATE"), ("S", "SOURCE"), ("D", "DRAIN"), ("B", "BASE"),
        ("E", "EMITTER"), ("C", "COLLECTOR"), ("K", "CATHODE"), ("A", "ANODE"), ("RST", "RESET", "NRST", "RESETN", "RSTN", "RESN", "RES", "MR", "CHIPEN"), ("D", "TXD", "DI", "TX"), ("R", "RXD", "RO", "RX"), ("REF", "VREF"), ("RP", "RPROG", "PROG"), ("INT", "IRQ", "INTB", "INTN", "NINT", "ALERT", "DRDY")]


def tokens(name):
    name = re.sub(r"~?\{|\}|~", "", name).upper().replace("+", "P").replace("−", "N")
    parts = [t for t in re.split(r"[/\s,()|\[\]]+", name) if t]
    return {plain(t) for t in parts} | {plain(name)} - {""}


def alike(ours, theirs):
    """Is it the same pin by its two names? KiCad leaves an amplifier's pins at +, - or no name: then only the sign can differ."""
    if theirs in ("", "~"):
        return not re.match(r"^[+-]IN|IN[ A-D\d]*[+-]$", ours.upper())
    if theirs in ("+", "-"):
        sign = "-" if re.search(r"-|inverting", re.sub(r"(?i)non.?inverting", "", ours), re.I) else "+"
        return sign == theirs
    return same(tokens(ours), tokens(theirs))


def same(a, b):
    if a & b:
        return True
    digits = lambda t: re.sub(r"\D", "", t)
    for x in a:
        for y in b:
            if min(len(x), len(y)) > 1 and (x.endswith(y) or y.endswith(x) or x.startswith(y) or y.startswith(x)) and digits(x) == digits(y) or sorted(x) == sorted(y) and len(x) > 1:
                return True
            for group in SAME:
                if re.sub(r"\d+$", "", x) in group and re.sub(r"\d+$", "", y) in group and (digits(x) == digits(y) or not digits(x) or not digits(y)):
                    return True
    return False


PAD = re.compile(r'\(pad\s+"([^"]*)"\s+(\w+)\s+\w+\s*\(at ([^)]*)\)\s*\(size ([^)]*)\)')


def pads_of(path):
    """number -> [(x, y, w, h)], the copper pads only (paste apertures have no number)."""
    out = collections.defaultdict(list)
    for n, kind, at, size in PAD.findall(re.sub(r"\s+", " ", open(path, encoding="utf-8").read())):
        if n:
            at, (w, h) = [float(v) for v in at.split()], [float(v) for v in size.split()]
            if len(at) > 2 and round(at[2]) % 180 == 90:
                w, h = h, w
            out[n].append((at[0], at[1], w, h))
    return dict(out)


def main_pads(pads, numbers):
    """One pad to a number, the largest, centred on the lot: where a part's origin is, is a matter of taste."""
    p = {n: max(pads[n], key=lambda r: r[2] * r[3]) for n in numbers}
    cx = (min(r[0] for r in p.values()) + max(r[0] for r in p.values())) / 2
    cy = (min(r[1] for r in p.values()) + max(r[1] for r in p.values())) / 2
    return {n: (r[0] - cx, r[1] - cy, r[2], r[3]) for n, r in p.items()}


TURNS = {"": lambda x, y, w, h: (x, y, w, h), "90": lambda x, y, w, h: (-y, x, h, w), "180": lambda x, y, w, h: (-x, -y, w, h), "270": lambda x, y, w, h: (y, -x, h, w),
         "mirrored": lambda x, y, w, h: (-x, y, w, h), "mirrored 90": lambda x, y, w, h: (y, x, h, w), "mirrored 180": lambda x, y, w, h: (x, -y, w, h), "mirrored 270": lambda x, y, w, h: (-y, -x, h, w)}


def lie(ours, theirs):
    """(how far the worst pad centre is, the turn) of the way round that fits best."""
    numbers = ours.keys() & theirs.keys()
    a, b = main_pads(ours, numbers), main_pads(theirs, numbers)
    best = None
    for turn, f in TURNS.items():
        worst = 0
        for n in numbers:
            x, y, _, _ = f(*b[n])
            worst = max(worst, math.hypot(x - a[n][0], y - a[n][1]))
            if best and worst > best[0] + (0.02 if turn else 0):
                break
        else:
            if best is None or worst < best[0] - 0.02:
                sizes = max(max(abs(f(*b[n])[2] - a[n][2]), abs(f(*b[n])[3] - a[n][3])) for n in numbers)
                best = (round(worst, 3), turn, round(sizes, 3))
    return best


STEM = re.compile(r"\d\d[A-Z]{1,4}\d+|[A-Z]+\d{2,}[A-Z]?\d*")


def main(library, drawn, pretty, out):
    parts = json.load(open(library))["parts"]
    symbols = kicad_symbols()
    ours = {s[1]: s for s in kids(parse(open(drawn, encoding="utf-8").read()), "symbol")}
    print("without a symbol:", [p["id"] for p in parts if p["id"] not in ours])
    index = collections.defaultdict(list)
    for s in symbols:
        s["re"] = pattern(s["name"])
        m = STEM.match(plain(s["name"]))
        s["stem"] = m and m.group()
        index[plain(s["name"].split("_")[0].split("x")[0])[:3]].append(s)
    prints, by_count = {}, collections.defaultdict(list)
    for lib in sorted(os.listdir(KICAD + "/footprints")):
        if lib.endswith(".pretty"):
            for f in os.listdir(f"{KICAD}/footprints/{lib}"):
                if f.endswith(".kicad_mod") and "HandSolder" not in f:
                    name = f"{lib[:-7]}:{f[:-10]}"
                    prints[name] = pads_of(f"{KICAD}/footprints/{lib}/{f}")
                    by_count[frozenset(prints[name])].append(name)
    own, nearest, result = {}, {}, []
    for part in parts:
        fp = part.get("footprint")
        if fp and fp not in own and os.path.exists(f"{pretty}/{fp}.kicad_mod"):
            own[fp] = pads_of(f"{pretty}/{fp}.kicad_mod")
        mine = pins_of(ours[part["id"]]) if part["id"] in ours else {}
        mpn = plain(part["id"])
        row = {"id": part["id"], "footprint": fp, "pins": len(mine)}
        hits = [(s["re"].match(mpn), s) for s in index.get(mpn[:3], []) + index.get(mpn[:2], [])]
        hits = sorted(((m.end(), s) for m, s in hits if m and m.end() >= 5 and re.search(r"\d", m.group())), key=lambda h: -h[0])
        # the longest name whose pins are as many; without the pad under the part if need be
        count = lambda pins: len([n for n in pins if n not in ("EP", "")])
        good = [s for _, s in hits if s["pins"].keys() == mine.keys()] or [s for _, s in hits if abs(count(s["pins"]) - count(mine)) <= 1]
        if hits and not good:
            row["other_count"] = [f"{s['lib']}:{s['name']} {len(s['pins'])}" for _, s in hits[:3]]
        family = False
        if not good and len(mine) > 3 and (stem := STEM.match(mpn)):
            # no symbol of that name: the one of the same family that agrees best, if most of its pins do
            near = [s for s in symbols if s["stem"] == stem.group() and s["pins"].keys() == mine.keys()]
            wrong = lambda s: sum(not alike(mine[n][0], s["pins"][n][0]) for n in mine)
            good, family = sorted(near, key=wrong)[:1], True
        if good:
            s = good[0]
            row["symbol"] = f"{s['lib']}:{s['name']}"
            row["family"] = family
            where, diff, moved = collections.defaultdict(set), [], []
            for n, (name, _) in s["pins"].items():
                for t in tokens(name):
                    where[t].add(n)
            for n in sorted(mine, key=lambda n: (len(n), n)):
                if n not in s["pins"]:
                    diff.append((n, mine[n][0], None))
                    continue
                a = tokens(mine[n][0])
                if not alike(mine[n][0], s["pins"][n][0]):
                    diff.append((n, mine[n][0], s["pins"][n][0]))
                    elsewhere = {m for t in a if len(t) > 1 or not t.isdigit() for m in where.get(t, ())}
                    if elsewhere:
                        moved.append((n, mine[n][0], s["pins"][n][0], sorted(elsewhere)))
            row.update(diff=diff, moved=moved, extra=sorted(s["pins"].keys() - mine.keys()))
            if s["footprint"] in prints and fp in own and own[fp].keys() & prints[s["footprint"]].keys():
                theirs = prints[s["footprint"]]
                row["named"] = [s["footprint"], *lie(own[fp], theirs), sorted(own[fp].keys() ^ theirs.keys())]
        if own.get(fp):
            if fp not in nearest:
                numbers = own[fp].keys()
                found = [(lie(own[fp], prints[k]), k) for k in by_count.get(frozenset(numbers), [])]
                nearest[fp] = min(found, key=lambda f: (f[0][0] + f[0][2] / 4 + (0.05 if f[0][1] else 0))) if found else None
            if nearest[fp]:
                row["nearest"] = [nearest[fp][1], *nearest[fp][0]]
        result.append(row)
    json.dump(result, open(out, "w"), indent=1)
    print(len(parts), "parts;", sum("symbol" in r for r in result), "with a KiCad symbol,", sum(bool(r.get("family")) for r in result), "of them of the family only;", sum("named" in r for r in result), "with the footprint it names;", sum("nearest" in r for r in result), "with a footprint of the same numbers")
    print("pins moved:", sum(bool(r.get("moved")) for r in result), " names differ:", sum(bool(r.get("diff")) for r in result))


if __name__ == "__main__":
    main(*sys.argv[1:5])
