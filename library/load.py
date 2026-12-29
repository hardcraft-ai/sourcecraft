#!/usr/bin/env python3
"""Fill the parts library's database, which its page (library/web/) shows:

    sourcecraft cad library DIR && python3 library/load.py DIR        every part: symbol, footprint, 3D model, previews
    python3 library/load.py --drawn DIR                               parts drawn from readings (library/draw.py), added to what is there
    python3 library/load.py --families                                the same part from several makers, tied together
    python3 library/load.py --source FILE.json                        [{"part", "maker", "url", "revision", "pins_page",
                                                                      "package_page", "reads", "package_url"?, "note"?,
                                                                      "fetched"?, "checked"?, "sha256"?, "pins_url"?, "pins_doc"?}]
    python3 library/load.py --proven FILE.json                        [{"part", "same_footprint", "who", "board", "day", "link"?}]
    python3 library/load.py --docs FILE.json..                        digests of errata sheets and development kits, one a file:
                                                                      docs/part-documents.md tells the form

PARTS_DB is the database (an address psql takes; the password in PGPASSWORD). KiCad draws the previews (kicad-cli: KICAD_CLI,
or where it is on a Mac) and with that shows that it can open them. Each run is one transaction, and none takes a part
out. Sources and proven boards are never filled in from memory or by guess: web/schema.sql says what each means.
"""
import base64
import concurrent.futures as cf
import json
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
K = os.environ.get("KICAD_CLI") or "/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli"


def parts():
    """What the shelf holds: (id, title, group, symbol, footprint, words). A part is a symbol, its footprint and its 3D
    model, tied together."""
    P = []
    size = {"0402": "0402_1005Metric", "0603": "0603_1608Metric", "0805": "0805_2012Metric", "1206": "1206_3216Metric", "1210": "1210_3225Metric"}
    for kind, title, group, sizes, words in (
            ("R", "Resistor", "Passive parts", "0402 0603 0805 1206 1210", "resistance ohm"), ("C", "Capacitor, ceramic", "Passive parts", "0402 0603 0805 1206 1210", "capacitance mlcc cap"),
            ("L", "Inductor", "Passive parts", "0402 0603 0805", "coil choke"), ("FB", "Ferrite bead", "Passive parts", "0402 0603 0805", "emi filter"), ("LED", "LED", "Diodes and LEDs", "0402 0603 0805", "light")):
        for s in sizes.split():
            P.append((f"{kind}_{s}", f"{title} {s}", group, "FerriteBead" if kind == "FB" else kind, f"{kind}_{size[s]}", words))
    P.append(("Fuse_PTC_1812", "Resettable fuse 1812", "Passive parts", "Polyfuse", "Fuse_1812_4532Metric", "ptc polyfuse littelfuse 1812l"))
    for sym, t in (("D", "Diode"), ("D_Schottky", "Schottky diode"), ("D_Zener", "Zener diode"), ("D_TVS", "TVS diode, both directions")):
        for f in ("SOD-323", "SOD-123", "SMA", "SMB"):
            if (sym, f) in (("D_Zener", "SMB"), ("D_TVS", "SOD-123")):
                continue
            P.append((f"{sym}_{f}", f"{t} {f}", "Diodes and LEDs", sym, f"D_{f}", "rectifier protection esd"))
    for n, t, g in (("BAV99", "two diodes in series, for clamping", "Diodes and LEDs"), ("NUP2105L", "ESD protection for a CAN bus", "Diodes and LEDs"), ("PESD2CAN", "ESD protection for a CAN bus", "Diodes and LEDs"),
                    ("2N7002", "N-channel MOSFET, 60 V", "Transistors"), ("BSS138", "N-channel MOSFET, 50 V, logic level", "Transistors"), ("AO3400A", "N-channel MOSFET, 30 V", "Transistors"), ("BSS84", "P-channel MOSFET, 50 V", "Transistors"),
                    ("AO3401A", "P-channel MOSFET, 30 V", "Transistors"), ("MMBT3904", "NPN transistor, 40 V", "Transistors"), ("MMBT3906", "PNP transistor, 40 V", "Transistors"), ("BC847", "NPN transistor, 45 V", "Transistors"),
                    ("BC857", "PNP transistor, 45 V", "Transistors"), ("MMBTA42", "NPN transistor, 300 V", "Transistors"), ("MMBTA92", "PNP transistor, 300 V", "Transistors")):
        P.append((n, f"{n}: {t}", g, n, "SOT-23", "sot-23"))
    P += [("TJA1051T-3", "TJA1051T/3: CAN transceiver with VIO", "Circuits", "TJA1051T-3", "SOIC-8_3.9x4.9mm_P1.27mm", "can fd nxp so8"),
          ("LMR16006X", "LMR16006X: step-down converter, 60 V, 0.6 A, 700 kHz", "Circuits", "LMR16006X", "SOT-23-6", "buck regulator ti"),
          ("LMR16006Y", "LMR16006Y: step-down converter, 60 V, 0.6 A, 2.1 MHz", "Circuits", "LMR16006Y", "SOT-23-6", "buck regulator ti"),
          ("TPS61023", "TPS61023: step-up converter, 3.7 A switch", "Circuits", "TPS61023", "SOT-563", "boost regulator ti")]
    P += [("SW_TS-1187A", "Push button XKB TS-1187A, 5.2 mm", "Switches and connectors", "SW_Push", "SW_Push_1P1T_XKB_TS-1187A", "tact switch reset"),
          ("SW_JS102011SAQN", "Slide switch C&K JS102011SAQN", "Switches and connectors", "SW_SPDT", "SW_SPDT_CK_JS102011SAQN", "spdt power")]
    P += [(f"Header_1x{n:02}", f"Pin header 1 x {n}", "Switches and connectors", f"Conn_01x{n:02}", f"PinHeader_1x{n:02}_P2.54mm_Vertical", "connector 2.54 0.1 inch") for n in range(1, 11)]
    P += [(f"Header_2x{n:02}", f"Pin header 2 x {n}", "Switches and connectors", f"Conn_02x{n:02}_Odd_Even", f"PinHeader_2x{n:02}_P2.54mm_Vertical", "connector 2.54 0.1 inch") for n in range(2, 11)]
    P += [(f"TestPoint_{d}mm", f"Test pad {d} mm", "Board features", "TestPoint", f"TestPoint_Pad_D{d}mm", "probe") for d in ("1.0", "1.5", "2.0")]
    P += [(f"MountingHole_{m}", f"Mounting hole {m}", "Board features", "MountingHole", f"MountingHole_{d}mm_{m}", "screw") for d, m in (("2.2", "M2"), ("2.7", "M2.5"), ("3.2", "M3"), ("4.3", "M4"))]
    P.append(("Fiducial", "Fiducial 1 mm", "Board features", "", "Fiducial_1mm_Mask2mm", "assembly optical"))
    return P


def basis(pid):
    """What a part without a datasheet of its own is drawn from."""
    for start, what in (("R_", "EIA chip size"), ("C_", "EIA chip size"), ("L_", "EIA chip size"), ("FB_", "EIA chip size"), ("LED_", "EIA chip size"), ("D_", "the package's common outline"),
                        ("Header_", "2.54 mm grid, 0.64 mm pins, 1.0 mm holes"), ("TestPoint_", "a bare pad"), ("MountingHole_", "ISO metric screw sizes"), ("Fiducial", "1 mm copper in a 2 mm opening")):
        if pid.startswith(start):
            return what
    return ""


def blocks(t):
    """The top-level symbols of a library, by name."""
    out, depth, start, q, i = {}, 0, 0, False, 0
    while i < len(t):
        c = t[i]
        if q:
            i += c == "\\"
            q = c != '"'
        elif c == '"':
            q = True
        elif c == "(":
            depth += 1
            start = i if depth == 2 else start
        elif c == ")":
            if depth == 2 and t.startswith("(symbol", start):
                out[t[start:i + 1].split('"')[1]] = t[start:i + 1]
            depth -= 1
        i += 1
    return out


def for_part(block, sym, name, foot):
    """The symbol as this part's: under its name, with its footprint filled in (the page fills in the datasheet)."""
    b = re.sub(rf'\(symbol "{re.escape(sym)}((?:_\d+_\d+)?)"', lambda m: f'(symbol "{name}{m[1]}"', block)
    b = b.replace(f'(property "Value" "{sym}"', f'(property "Value" "{name}"', 1)
    return b.replace('(property "Footprint" ""', f'(property "Footprint" "sourcecraft:{foot}"', 1)


def run(*a):
    subprocess.run([K, *a], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)


def svg(path, scale):
    s = open(path).read()
    s = re.sub(r"<title>.*?</title>|<desc>.*?</desc>", "", s[s.index("<svg"):], flags=re.S)
    w, h = map(float, re.search(r'viewBox="[\d.-]+ [\d.-]+ ([\d.]+) ([\d.]+)"', s).groups())
    s = re.sub(r'width="[\d.]+mm" height="[\d.]+mm"', f'width="{w * scale:.0f}" height="{h * scale:.0f}"', s, count=1)
    return re.sub(r"\s+", " ", re.sub(r"(\d\.\d{3})\d+", r"\1", s))


def previews(root, feet, symfile, tmp):
    """KiCad's pictures of the footprints, the symbols and the parts on a board; returns the footprints with a model."""
    os.makedirs(f"{tmp}/p.pretty"), os.makedirs(f"{tmp}/s"), os.makedirs(f"{tmp}/f")
    for n in feet:
        t = open(f"{root}/sourcecraft.pretty/{n}.kicad_mod").read()
        with open(f"{tmp}/p.pretty/{n}.kicad_mod", "w") as f:      # without its texts
            f.write("\n".join(l for l in t.split("\n") if not l.strip().startswith(("(property", "(fp_text", "(model"))))
    jobs = [("sym", "export", "svg", "-o", f"{tmp}/s", symfile), ("fp", "export", "svg", "-l", "F.Cu,F.Mask,F.SilkS,F.CrtYd,F.Fab", "-o", f"{tmp}/f", f"{tmp}/p.pretty")]
    models = [n for n in feet if os.path.exists(f"{root}/sourcecraft.3dshapes/{n}.step")]
    for n in models:
        t = open(f"{root}/sourcecraft.pretty/{n}.kicad_mod").read().replace("${SOURCECRAFT_3DMODEL_DIR}", f"{root}/sourcecraft.3dshapes")
        t = "\n".join(l for l in t.split("\n") if not l.strip().startswith(("(property", "(fp_text", "(version", "(generator")))
        m = max(abs(float(v)) for a in re.findall(r"\((?:start|end) ([\d.-]+) ([\d.-]+)\)", t) for v in a) + .6
        lo = -m if "PinHeader" not in n else -2.6
        with open(f"{tmp}/{n}.kicad_pcb", "w") as f:
            f.write('(kicad_pcb (version 20241229) (generator "sourcecraft") (general (thickness 1.0)) (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (1 "F.Mask" user) (3 "B.Mask" user) (5 "F.SilkS" user) (13 "F.Paste" user) (31 "F.CrtYd" user) (35 "F.Fab" user) (17 "Dwgs.User" user) (25 "Edge.Cuts" user)) (setup) (net 0 "")\n'
                    + t.replace('(layer "F.Cu")', '(layer "F.Cu") (at 50 50)', 1) + f'\n(gr_rect (start {50 + lo} {50 - m if lo == -m else 47.4}) (end {50 + m if lo == -m else 55.2} {50 + m}) (stroke (width .05) (type solid)) (fill no) (layer "Edge.Cuts") (uuid "11111111-1111-1111-1111-111111111111")))')
        jobs.append(("pcb", "render", "--side", "top", "--rotate", "-42,0,28", "--perspective", "--zoom", "0.95", "-w", "440", "-h", "330", "--background", "transparent", "--quality", "basic", "-o", f"{tmp}/{n}.png", f"{tmp}/{n}.kicad_pcb"))
    with cf.ThreadPoolExecutor(3) as ex:
        list(ex.map(lambda j: run(*j), jobs))
    return models


def drawings(root, feet, models, tmp):
    """The SQL for the footprints and their models."""
    s = []
    for n in feet:
        body = open(f"{root}/sourcecraft.pretty/{n}.kicad_mod").read().replace("${SOURCECRAFT_3DMODEL_DIR}", "${KIPRJMOD}/sourcecraft/sourcecraft.3dshapes")
        s.append(f"insert into footprint values ({q(n)}, {q(body)}, {q(svg(f'{tmp}/f/{n}.svg', 10))}) on conflict (name) do update set body = excluded.body, svg = excluded.svg;")
    for n in models:
        png = base64.b64encode(open(f"{tmp}/{n}.png", "rb").read()).decode()
        s.append(f"insert into model values ({q(n)}, {q(open(f'{root}/sourcecraft.3dshapes/{n}.step').read())}, decode('{png}', 'base64')) on conflict (footprint) do update set step = excluded.step, png = excluded.png;")
    return s


def part(pid, pos, title, group, words, sym, body, fp, what):
    """The SQL for a part; `pos` None: after those there are."""
    at = "(select coalesce(max(pos), 0) + 1 from part)" if pos is None else pos
    keep = "" if pos is None else "pos = excluded.pos, "
    return (f"insert into part (id, pos, title, grp, words, symbol, body, footprint, basis) values ({q(pid)}, {at}, {q(title)}, {q(group)}, {q(words)}, {q(sym) if sym else 'null'}, {q(body) if body else 'null'}, {q(fp)}, {q(what) if what else 'null'})"
            f" on conflict (id) do update set {keep}title = excluded.title, grp = excluded.grp, words = excluded.words, symbol = excluded.symbol, body = excluded.body, footprint = excluded.footprint, basis = excluded.basis,"
            " changed = case when (part.title, part.body, part.footprint) is distinct from (excluded.title, excluded.body, excluded.footprint) then now() else part.changed end;")


def opens(tmp, own):
    """KiCad draws every one of these symbols, from the library the page will hand out, or nothing goes in."""
    os.makedirs(f"{tmp}/own")
    with open(f"{tmp}/own.kicad_sym", "w") as f:
        f.write('(kicad_symbol_lib (version 20241209) (generator "sourcecraft")\n' + "\n".join(own.values()) + "\n)\n")
    run("sym", "export", "svg", "-o", f"{tmp}/own", f"{tmp}/own.kicad_sym")
    gone = [p for p in own if not os.path.exists(f"{tmp}/own/{p}_unit1.svg")]
    if gone:
        sys.exit(f"KiCad does not draw these symbols: {', '.join(gone[:20])}")


def main(lib):
    syms = blocks(open(f"{lib}/sourcecraft.kicad_sym").read())
    P, tmp = parts(), tempfile.mkdtemp()
    feet = sorted({p[4] for p in P})
    models = previews(HERE, feet, f"{lib}/sourcecraft.kicad_sym", tmp)
    own = {p[0]: for_part(syms[p[3]], p[3], p[0], p[4]) for p in P if p[3]}
    opens(tmp, own)
    s = [SCHEMA, *drawings(HERE, feet, models, tmp)]
    for n in sorted({p[3] for p in P if p[3]}):
        s.append(f"insert into symbol values ({q(n)}, {q(svg(f'{tmp}/s/{n}_unit1.svg', 4.2))}) on conflict (name) do update set svg = excluded.svg;")
    for i, n in enumerate(("GND", "PWR_FLAG", "+3V3", "+5V", "+12V", "+1V8", "+BATT", "VBUS", "VCC")):
        s.append(f"insert into supply values ({q(n)}, {i}, {q(syms[n])}) on conflict (name) do update set pos = excluded.pos, body = excluded.body;")
    for i, (pid, title, group, sym, fp, words) in enumerate(P):
        s.append(part(pid, i, title, group, words, sym, own.get(pid), fp, basis(pid)))
    psql("\n".join(s))
    print(f"{len(P)} parts, {len(feet)} footprints, {len(models)} models")


def shape(body, step):
    """What makes a footprint this one: its pads, the room it takes and the height of its model."""
    pads = [(n, tuple(float(v) for v in at.split()[:2] + size.split())) for n, at, size in re.findall(r'\(pad "([^"]*)" .*?\(at ([^)]*)\) \(size ([^)]*)\)', body)]
    pads += [(f"{n} shape", tuple(float(v) for v in xy.split())) for n, pts in re.findall(r'\(pad "([^"]*)" smd custom (.*)', body) for xy in re.findall(r"\((?:xy|center|end) ([^)]*)\)", pts)]
    pads += [(f"{n} hole", tuple(float(v) for v in d.split())) for n, d in re.findall(r'\(pad "([^"]*)" .*?\(drill (?:oval )?([\d. ]+)\)', body)]
    yard = [float(v) for l in body.split("\n") if '"F.CrtYd"' in l for a in re.findall(r"\((?:start|end|xy) ([\d. -]+)\)", l) for v in a.split()]
    high = [float(v) for v in re.findall(r"CARTESIAN_POINT\('[^']*',\([^,]*,[^,]*,([^)]*)\)\)", step)]
    return sorted(pads), max(map(abs, yard), default=0), max(high, default=0)


def alike(a, b):
    """The same footprint: what differs is less than any board can show."""
    return ([n for n, _ in a[0]] == [n for n, _ in b[0]] and all(len(p) == len(r) and all(abs(u - v) < .031 for u, v in zip(p, r)) for (_, p), (_, r) in zip(a[0], b[0]))
            and abs(a[1] - b[1]) < .11 and abs(a[2] - b[2]) < .11)


def settle(root, P):
    """The names of the drawn footprints beside those published: one that is there already is used as it is, and a new
    one never takes the name of another that parts stand on. Returns the footprints to load."""
    have = json.loads(psql("select coalesce(json_agg(json_build_array(f.name, f.body, coalesce(m.step, ''), array(select id from part where footprint = f.name))), '[]') from footprint f left join model m on m.footprint = f.name;") or "[]")
    there, ours, load = {n: (shape(b, s), set(u)) for n, b, s, u in have}, {p["id"] for p in P}, []
    given, shapes = {}, {}
    for n in sorted({p["footprint"] for p in P}):
        files = f"{root}/sourcecraft.pretty/{n}.kicad_mod", f"{root}/sourcecraft.3dshapes/{n}.step"
        body, step = (open(x).read() for x in files)
        mine, base = shape(body, step), re.sub(r"(mm)_\d+$", r"\1", n)
        family = [k for k in there if re.sub(r"(mm)_\d+$", r"\1", k) == base]
        name = next((k for k in family if alike(mine, there[k][0])), None)
        if not name:
            free = (k for k in [base, *(f"{base}_{i}" for i in range(2, 999))] if k not in there or there[k][1] and there[k][1] <= ours)
            name = next(free)
            load.append((name, body.replace(n, name), step.replace(n, name)))
            there[name] = (mine, set())
        else:
            there[name] = (there[name][0], set())      # taken for this one: no other drawing may have the name
        given[n] = name
        for p in P:
            if p["footprint"] == n and "settled" not in p:
                p.update(footprint=name, settled=True, symbol=p["symbol"].replace(f'"sourcecraft:{n}"', f'"sourcecraft:{name}"'))
        shapes[n] = mine
    wrong = [n for n, name in given.items() if not alike(shapes[n], there[name][0])]
    if wrong:
        sys.exit(f"these footprints would get the pads of another: {', '.join(wrong)}")
    out = tempfile.mkdtemp()
    os.makedirs(f"{out}/sourcecraft.pretty"), os.makedirs(f"{out}/sourcecraft.3dshapes")
    for name, body, step in load:
        open(f"{out}/sourcecraft.pretty/{name}.kicad_mod", "w").write(body)
        open(f"{out}/sourcecraft.3dshapes/{name}.step", "w").write(step)
    return out, [name for name, _, _ in load]


def drawn(root):
    base = {p[0] for p in parts()}
    P, tmp = [p for p in json.load(open(f"{root}/parts.json")) if p["id"] not in base], tempfile.mkdtemp()
    if not P:
        sys.exit("nothing new to load")
    psql(SCHEMA)
    root, feet = settle(root, P)
    own = {p["id"]: p["symbol"] for p in P}
    opens(tmp, own)
    models = previews(root, feet, f"{tmp}/own.kicad_sym", tmp) if feet else []
    if set(models) != set(feet):
        sys.exit(f"no 3D model: {', '.join(sorted(set(feet) - set(models)))}")
    s = [SCHEMA, *drawings(root, feet, models, tmp)]
    for p in P:
        s.append(f"insert into symbol values ({q(p['id'])}, {q(svg(f'{tmp}/own/{p['id']}_unit1.svg', 4.2))}) on conflict (name) do update set svg = excluded.svg;")
        s.append(part(p["id"], None, p["title"], p["group"], p["words"], p["id"], p["symbol"], p["footprint"], None))
        s.append(upsert("source", p["source"], SOURCE, ("part",)))
        s.append(f"insert into reading values ({q(p['id'])}, {q(json.dumps(p['reading'], ensure_ascii=False))}) on conflict (part) do update set facts = excluded.facts;")
    psql("\n".join(s))
    print(f"{len(P)} parts drawn from readings, {len(feet)} new footprints: {' '.join(feet)}")


SCHEMA = open(f"{HERE}/web/schema.sql").read()


def q(s):
    """A text as SQL's own."""
    return "'" + str(s).replace("'", "''") + "'"


def psql(sql):
    db = os.environ.get("PARTS_DB") or sys.exit("PARTS_DB names no database")
    r = subprocess.run([os.environ.get("PSQL", "psql"), "-X", "-q", "-A", "-t", "-v", "ON_ERROR_STOP=1", "-1", "-d", db, "-f", "-"], input="set client_min_messages = warning;\nset standard_conforming_strings = on;\n" + sql, text=True, capture_output=True, check=False)
    if r.returncode:
        sys.exit(r.stderr.strip())
    return r.stdout.strip()


def pins(facts):
    """Number -> the ways the pin's name may be told apart from another's."""
    import agree
    few = len(facts["pins"]) <= 3
    return {p["num"]: ({p["name"].strip("~{} ").upper()[:1]} if few else agree.names(p["name"])) for p in facts["pins"]}


def families():
    """families.json lists who makes the same part. A maker's part joins its family when its pins are those of the first.
    Makers name the same pin in their own ways (OUT1, 1OUT): those are told, and join once someone has looked at both and
    written "looked at" as the third word of the part in families.json. Pin numbers must be the same always."""
    s = []
    for name, made in json.load(open(f"{HERE}/families.json")).items():
        read = json.loads(psql("select coalesce(json_agg(json_build_array(s.maker, r.facts->>'mpn', r.part, r.facts)), '[]') from reading r join source s on s.part = r.part where " + " or ".join(f"(s.maker = {q(m)} and r.facts->>'mpn' = {q(n)})" for m, n, *_ in made) + ";"))
        order = {(m, n): i for i, (m, n, *_) in enumerate(made)}
        looked = {(m, n) for m, n, *more in made if more == ["looked at"]}
        read.sort(key=lambda x: order[(x[0], x[1])])
        same = []
        for maker, mpn, part_, facts in read:
            first = pins(read[0][3])
            mine = pins(facts)
            if set(mine) == set(first) and ((maker, mpn) in looked or all(mine[k] & first[k] for k in mine)):
                same.append(part_)
            else:
                off = [f"{k} {'/'.join(sorted(mine.get(k, '-')))} or {'/'.join(sorted(first.get(k, '-')))}" for k in sorted(set(mine) | set(first)) if not mine.get(k, set()) & first.get(k, set())]
                print(f"{name}: {maker} {mpn} beside {read[0][0]} {read[0][1]}, look at both: pin {', '.join(off[:8])}")
        s.append(f"update part set family = null where family = {q(name)};")
        if same:
            s.append(f"update part set family = {q(name)} where id in ({', '.join(map(q, same))});")
        print(f"{name}: {len(same)} of {len(made)}")
    psql(SCHEMA + "\n".join(s))


SOURCE = ("part", "maker", "url", "revision", "pins_page", "package_page", "reads", "package_url", "note", "fetched", "checked", "sha256", "pins_url", "pins_doc")
PROVEN = ("part", "same_footprint", "who", "board", "day", "link")


def upsert(table, o, cols, key):
    have = [c for c in cols if o.get(c) is not None]
    rest = ", ".join(f"{c} = excluded.{c}" for c in cols if c not in key)
    return f"insert into {table} ({', '.join(have)}) values ({', '.join(q(o[c]) for c in have)}) on conflict ({', '.join(key)}) do update set {rest};"


def rows(table, path, cols, key):
    P = json.load(open(path))
    for o in P:
        if set(o) - set(cols):
            sys.exit(f"{o.get('part')}: does not know {', '.join(set(o) - set(cols))}")
    psql("\n".join(upsert(table, o, cols, key) for o in P))
    print(f"{table}: {len(P)}")


IMPACT, KINDS = ("circuit", "limits", "firmware"), ("errata", "kit")
DOC = ("id", "kind", "maker", "title", "url", "revision", "day", "fetched", "sha256", "reads", "covers", "facts")


def plain(n):
    return re.sub(r"[^A-Z0-9]", "", n.upper())


def doc(o):
    """A digest as it was written, looked through, as a row of the table; what is wrong with it is told."""
    wrong = [k for k in ("id", "maker", "title", "url", "revision", "fetched", "summary", "covers", "items") if not o.get(k)]
    if o.get("kind") not in KINDS:
        wrong.append("kind")
    if o.get("reads") not in (1, 2):
        wrong.append("reads")
    for k in ("url", "page_url", "schematic_url"):
        if o.get(k) and not re.match(r'https://[^\s"<>]+$', o[k]):
            wrong.append(k)
    exact = [c.startswith("=") for c in o.get("covers") or []]          # "=ESP32C6": that number alone, not ESP32-C61
    covers = [plain(c) for c in o.get("covers") or []]
    if any(len(c) < 5 for c in covers):              # a shorter one would take in half of the maker's parts
        wrong.append("covers")
    for i, e in enumerate(o.get("items") or [], 1):
        need = ("block", "title", "what", "affects", "impact") if o.get("kind") == "errata" else ("block", "text")
        wrong += [f"item {i}: {k}" for k in need if not e.get(k)]
        if o.get("kind") == "errata" and e.get("impact") not in IMPACT:
            wrong.append(f"item {i}: impact {e.get('impact')}")
        if not (e.get("page") is None or isinstance(e["page"], int) and e["page"] > 0):
            wrong.append(f"item {i}: page")
        if e.get("doc") not in (None, "schematic"):
            wrong.append(f"item {i}: doc")
        for d in e.get("only") or []:
            if not any(plain(d).startswith(c) or c.startswith(plain(d)) for c in covers):
                wrong.append(f"item {i}: only {d}, which the document does not cover")
    if wrong:
        sys.exit(f"{o.get('id')}: {', '.join(wrong)}")
    more = {k: o[k] for k in ("summary", "silicon", "items", "page_url", "schematic_url", "mounted", "note") if o.get(k)}
    return {**{k: o.get(k) for k in DOC}, "day": o.get("date"), "covers": "{" + ",".join("=" * e + c for e, c in zip(exact, covers)) + "}", "facts": json.dumps(more, ensure_ascii=False)}


def docs(files):
    s = [doc(json.load(open(f))) for f in files]
    psql(SCHEMA + "\n".join(upsert("doc", o, DOC, ("id",)) for o in s))
    for i, kind, n in json.loads(psql("select json_agg(json_build_array(d.id, d.kind, (select count(*) from part_doc where doc = d.id)) order by d.kind, d.id) from doc d where id in (" + ", ".join(q(o["id"]) for o in s) + ");")):
        print(f"{i} ({kind}): {n} parts{'' if n else ', NONE: look at maker and covers'}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["--drawn"]:
        drawn(sys.argv[2])
    elif sys.argv[1:] == ["--families"]:
        families()
    elif sys.argv[1:2] == ["--source"]:
        rows("source", sys.argv[2], SOURCE, ("part",))
    elif sys.argv[1:2] == ["--docs"] and sys.argv[2:]:
        docs(sys.argv[2:])
    elif sys.argv[1:2] == ["--proven"]:
        rows("proven", sys.argv[2], PROVEN, ("part", "board", "who"))
    elif len(sys.argv) == 2:
        main(sys.argv[1])
    else:
        sys.exit(__doc__)
