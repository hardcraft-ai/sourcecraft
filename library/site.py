#!/usr/bin/env python3
"""The library's page: one HTML file with every part, a basket and a ZIP made in the browser.

    sourcecraft cad library DIR && python3 library/site.py DIR OUT.html

KiCad draws the previews (kicad-cli: KICAD_CLI, or where it is on a Mac). The page asks no server for anything: the
symbols, footprints and 3D models are inside it, packed.

Two files beside this one say how far a part can be trusted; neither is ever filled in from memory or by guess:

sources.json: {part id: {"maker", "url", "revision", "pins_page", "package_page", "reads"}}, the maker's datasheet the
facts were read from, the PDF pages, and how many readers working apart got the same (1 or 2).

proven.json: [{"part", "footprint", "by", "board", "date", "link"}], boards that were made, soldered and work.
"footprint" is "this" when the board carried the footprint given here, "other" when it had one of its own: that proves
the part and its pins, not our pads. "by" and "board" are published: only what whoever reports it wishes to be shown.
"""
import base64
import concurrent.futures as cf
import gzip
import html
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


def trust(ids):
    """sources.json and proven.json, refused when they say something the page could not stand behind."""
    src, seen = (json.load(open(f"{HERE}/{n}.json")) for n in ("sources", "proven"))
    page = lambda v: isinstance(v, int) and v > 0
    for pid, s in src.items():
        if pid not in ids or not s.get("maker") or not s.get("revision") or not str(s.get("url", "")).startswith("https://") or not page(s.get("pins_page")) or not page(s.get("package_page")) or s.get("reads") not in (1, 2):
            sys.exit(f"sources.json: {pid}: a part of the page, maker, revision, https url, pins_page, package_page and reads (1 or 2) are all needed")
    out = {}
    for b in seen:
        if b.get("part") not in ids or b.get("footprint") not in ("this", "other") or not b.get("by") or not b.get("board") or not re.fullmatch(r"\d{4}-\d\d-\d\d", b.get("date", "")) or not str(b.get("link") or "https://").startswith("https://"):
            sys.exit(f"proven.json: {b}: part, footprint (this or other), by, board and date (YYYY-MM-DD) are needed, link is https")
        out.setdefault(b["part"], []).append({k: b[k] for k in ("footprint", "by", "board", "date", "link") if b.get(k)})
    return src, out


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


def for_part(block, sym, name, foot, sheet=""):
    """The symbol as this part's: under its name, with its footprint and datasheet filled in."""
    b = block.replace(f'(symbol "{sym}"', f'(symbol "{name}"', 1).replace(f'(symbol "{sym}_', f'(symbol "{name}_')
    b = b.replace(f'(property "Value" "{sym}"', f'(property "Value" "{name}"', 1)
    b = b.replace('(property "Datasheet" ""', f'(property "Datasheet" "{sheet}"', 1)
    return b.replace('(property "Footprint" ""', f'(property "Footprint" "sourcecraft:{foot}"', 1)


def run(*a):
    subprocess.run([K, *a], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)


def svg(path, scale):
    s = open(path).read()
    s = re.sub(r"<title>.*?</title>|<desc>.*?</desc>", "", s[s.index("<svg"):], flags=re.S)
    w, h = map(float, re.search(r'viewBox="[\d.-]+ [\d.-]+ ([\d.]+) ([\d.]+)"', s).groups())
    s = re.sub(r'width="[\d.]+mm" height="[\d.]+mm"', f'width="{w * scale:.0f}" height="{h * scale:.0f}"', s, count=1)
    return re.sub(r"\s+", " ", re.sub(r"(\d\.\d{3})\d+", r"\1", s))


def main():
    lib, out = sys.argv[1], sys.argv[2]
    syms = blocks(open(f"{lib}/sourcecraft.kicad_sym").read())
    P = parts()
    sources, proven = trust({p[0] for p in P})
    tmp = tempfile.mkdtemp()
    feet = sorted({p[4] for p in P})
    os.makedirs(f"{tmp}/p.pretty"), os.makedirs(f"{tmp}/s"), os.makedirs(f"{tmp}/f")
    foot = {}
    for n in feet:
        t = open(f"{HERE}/sourcecraft.pretty/{n}.kicad_mod").read()
        foot[n] = t.replace("${SOURCECRAFT_3DMODEL_DIR}", "${KIPRJMOD}/sourcecraft/sourcecraft.3dshapes")
        # The preview without its texts.
        with open(f"{tmp}/p.pretty/{n}.kicad_mod", "w") as f:
            f.write("\n".join(l for l in t.split("\n") if not l.strip().startswith(("(property", "(fp_text", "(model"))))
    jobs = [("sym", "export", "svg", "-o", f"{tmp}/s", f"{lib}/sourcecraft.kicad_sym"), ("fp", "export", "svg", "-l", "F.Cu,F.Mask,F.SilkS,F.CrtYd,F.Fab", "-o", f"{tmp}/f", f"{tmp}/p.pretty")]
    models = [n for n in feet if os.path.exists(f"{HERE}/sourcecraft.3dshapes/{n}.step")]
    for n in models:
        t = open(f"{HERE}/sourcecraft.pretty/{n}.kicad_mod").read().replace("${SOURCECRAFT_3DMODEL_DIR}", f"{HERE}/sourcecraft.3dshapes")
        t = "\n".join(l for l in t.split("\n") if not l.strip().startswith(("(property", "(fp_text", "(version", "(generator")))
        xs = [abs(float(v)) for a in re.findall(r"\((?:start|end) ([\d.-]+) ([\d.-]+)\)", t) for v in a]
        m = max(xs) + .6
        lo = -m if "PinHeader" not in n else -2.6
        with open(f"{tmp}/{n}.kicad_pcb", "w") as f:
            f.write('(kicad_pcb (version 20241229) (generator "sourcecraft") (general (thickness 1.0)) (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (1 "F.Mask" user) (3 "B.Mask" user) (5 "F.SilkS" user) (13 "F.Paste" user) (31 "F.CrtYd" user) (35 "F.Fab" user) (25 "Edge.Cuts" user)) (setup) (net 0 "")\n'
                    + t.replace('(layer "F.Cu")', '(layer "F.Cu") (at 50 50)', 1) + f'\n(gr_rect (start {50 + lo} {50 - m if lo == -m else 47.4}) (end {50 + m if lo == -m else 55.2} {50 + m}) (stroke (width .05) (type solid)) (fill no) (layer "Edge.Cuts") (uuid "11111111-1111-1111-1111-111111111111")))')
        jobs.append(("pcb", "render", "--side", "top", "--rotate", "-42,0,28", "--perspective", "--zoom", "0.95", "-w", "440", "-h", "330", "--background", "transparent", "--quality", "basic", "-o", f"{tmp}/{n}.png", f"{tmp}/{n}.kicad_pcb"))
    with cf.ThreadPoolExecutor(3) as ex:
        list(ex.map(lambda j: run(*j), jobs))
    b64 = lambda b: base64.b64encode(b).decode()
    data = {"parts": [], "sym": {}, "foot": {}, "symsvg": {}, "footsvg": {}, "png": {}}
    for pid, title, group, sym, fp, words in P:
        data["parts"].append({"id": pid, "t": title, "g": group, "s": sym, "f": fp, "w": words, "m": fp in models, "src": sources.get(pid), "basis": basis(pid), "ok": proven.get(pid, [])})
        if sym:
            data["sym"][pid] = for_part(syms[sym], sym, pid, fp, sources.get(pid, {}).get("url", ""))
            data["symsvg"].setdefault(sym, svg(f"{tmp}/s/{sym}_unit1.svg", 4.2))
    for n in feet:
        data["foot"][n] = foot[n]
        data["footsvg"][n] = svg(f"{tmp}/f/{n}.svg", 10)
    for n in models:
        data["png"][n] = b64(open(f"{tmp}/{n}.png", "rb").read())
    data["power"] = [syms[n] for n in ("GND", "PWR_FLAG", "+3V3", "+5V", "+12V", "+1V8", "+BATT", "VBUS", "VCC")]
    step = {n: open(f"{HERE}/sourcecraft.3dshapes/{n}.step").read() for n in models}
    page = open(f"{HERE}/site.html").read()
    pack = lambda o: b64(gzip.compress(json.dumps(o, separators=(",", ":")).encode(), 9, mtime=0))
    page = page.replace("@@COUNT@@", str(len(P))).replace("@@DATA@@", pack(data)).replace("@@STEP@@", pack(step)).replace("@@LICENSE@@", html.escape(open(f"{HERE}/LICENSE").read()))
    page = page.replace("@@LIST@@", "".join(f"<li>{html.escape(p[1])}</li>" for p in P))
    open(out, "w").write(page)
    print(f"{out}: {len(P)} parts, {len(feet)} footprints, {len(models)} models, {len(sources)} with a source, {len(proven)} proven, {len(page) / 1e6:.2f} MB")


main()
