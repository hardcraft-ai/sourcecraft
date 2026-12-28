#!/usr/bin/env python3
"""SourceCraft's own footprints and 3D models: python3 library/make.py

One table of packages makes both. The pads are reckoned with IPC-7351B's formulas (nominal density) from the
package's measures and their tolerances; the 3D model is drawn from the same measures, so it always stands on
its pads. Measures: the EIA chip sizes and JEDEC outlines (TO-236, MO-178, MS-012, DO-214, DO-219 kin) as the makers'
datasheets give them, or the part's own datasheet, named with it. The models are plain likenesses with a small
mark on top, for the 3D view and the room in a box; where a part must fit to a tenth, measure the part.

Pin 1 is at the left (upper left with more than two pads). Everything here is CC0: use it for anything.
"""
import math
import os
import uuid
import step
from step import box, disc, mark, octagon, plate

HERE = os.path.dirname(os.path.abspath(__file__))
C = {"black": (.09, .09, .10), "mark": (.42, .42, .45), "steel": (.76, .76, .78), "etch": (.50, .50, .53),
     "brass": (.80, .63, .28), "tin": (.80, .80, .80), "green": (.12, .33, .20), "pale": (.45, .62, .50), "white": (.88, .88, .86),
     "dark": (.10, .10, .12), "tan": (.62, .48, .36), "tanmark": (.42, .30, .20), "grey": (.33, .33, .35), "lens": (.92, .92, .80), "gold": (.88, .72, .32)}


def ts1187a():
    """XKB TS-1187A-x-A-x (drawing A2, 11.9.2025): housing 5.2 x 5.2, its cover's top at 1.2, button to 1.5, terminals
    0.5 wide at 3.7, 6.4 over all. The footprint has the terminals along x."""
    s = [plate("black", octagon(5.0, 1.15), .05, .80), plate("steel", octagon(5.2, 1.25), .80, .95), plate("steel", octagon(4.0, .95), .95, 1.20, .92), plate("brass", disc(1.04), 1.20, 1.50)]
    for x in (-1, 1):
        for y in (-1.85, 1.85):
            s.append(box("tin", *sorted((x * 1.9, x * 3.2)), y - .25, y + .25, 0, .15))
    return s + mark("etch", 0, 0, 1.50, .55), "Push button 5.2 x 5.2 x 1.5 mm"


def js102011saqn():
    """C&K JS102011SAQN (JS series, 14.1.2026): body 9.0 x 3.6 x 3.5, lever 1.5 wide standing 2.0 out, travel 2.0; terminals
    0.6 wide at 2.5, their tips 3.75 from the pegs' line; pegs 0.8 at 6.8. The lever is at the terminal 1 end."""
    s = [box("steel", -4.5, 4.5, -1.8, 1.8, .4, 3.5), box("black", -4.4, 4.4, -1.7, 1.7, 0, .4), box("black", -2.0, -.5, -3.8, -1.8, 1.0, 2.5)]
    for x in (-2.5, 0, 2.5):
        s += [box("tin", x - .3, x + .3, 1.8, 3.75, 0, .2)]
    for x in (-3.4, 3.4):
        s.append(plate("black", [(x + a, b) for a, b in disc(.4, 16)], -.8, 0))
    return s + mark("etch", 0, 0, 3.5, .9), "Slide switch 9.0 x 3.6 x 3.5 mm"


def fuse1812():
    """Littelfuse 1812L050/60: 4.37-4.73 x 3.07-3.41, 1.2-1.8 high. Others of the series are lower (from 0.3): drawn as high
    as the highest of this one, so that a box made round it has room."""
    s = [box("green", -2.0, 2.0, -1.6, 1.6, .05, 1.8)]
    for x in (-1, 1):
        s.append(box("tin", *sorted((x * 2.0, x * 2.275)), -1.6, 1.6, 0, 1.8))
    return s + mark("pale", 0, 0, 1.8, .9), "Resettable fuse 1812, 1.8 mm high"



# ---- packages: measures (min, max) in mm -----------------------------------------------------------------

def rms(*t):
    return math.sqrt(sum(x * x for x in t))


def ipc(L, T, W, toe, heel, side, fab=.1, place=.05):
    """IPC-7351B: overall length L, terminal length T, terminal width W -> (pad centre from the middle, length, width)."""
    cl, ct, cw = L[1] - L[0], T[1] - T[0], W[1] - W[0]
    smin, smax = L[0] - 2 * T[1], L[1] - 2 * T[0]
    cs = rms(cl, ct, ct)                                    # the gap's tolerance, statistically
    smax -= ((smax - smin) - cs) / 2
    z = L[0] + 2 * toe + rms(cl, fab, place)
    g = max(smax - 2 * heel - rms(cs, fab, place), .3)
    x = W[0] + 2 * side + rms(cw, fab, place)
    r = lambda v: round(v * 20) / 20
    z, g, x = r(z), r(g), r(x)
    return (z + g) / 4, (z - g) / 2, x


# Solder fillets (toe, heel, side): chips, small chips, gull wings, flat leads; leads bent in under the body have
# theirs the other way round, the long one inside; small diodes get a short heel and a wider side to hold them straight.
CHIP, SMALL, GULL, FLAT, INWARD, DIODE = (.35, -.05, 0), (.2, -.05, 0), (.35, .35, .03), (.2, 0, 0), (.25, .40, .01), (.30, .10, .10)

# size: L, W, T of resistors and of ceramic capacitors, heights
CHIPS = {
    "0402_1005Metric": (((.95, 1.05), (.45, .55), (.10, .30), .35), ((.95, 1.05), (.45, .55), (.15, .35), .55), SMALL),
    "0603_1608Metric": (((1.50, 1.70), (.70, .90), (.10, .50), .45), ((1.50, 1.70), (.70, .90), (.20, .50), .90), CHIP),
    "0805_2012Metric": (((1.90, 2.10), (1.15, 1.35), (.15, .60), .50), ((1.85, 2.15), (1.10, 1.40), (.20, .70), 1.35), CHIP),
    "1206_3216Metric": (((3.00, 3.20), (1.45, 1.70), (.25, .70), .55), ((3.00, 3.40), (1.40, 1.80), (.30, .80), 1.75), CHIP),
    "1210_3225Metric": (((3.00, 3.20), (2.35, 2.65), (.25, .70), .55), ((2.90, 3.50), (2.20, 2.80), (.30, .80), 2.70), CHIP),
}
# (SOT-563 as TI draws it, DRL: makers differ in the foot)
# name: overall, lead width, foot, body (w, l), height, pitch, pads a side (left, right), fillets
LEADED = {
    "SOT-23": ((2.10, 2.64), (.30, .50), (.40, .60), (1.30, 2.90), 1.12, .95, ([-1, 1], [0]), GULL),
    "SOT-23-5": ((2.60, 3.00), (.30, .50), (.30, .60), (1.60, 2.90), 1.45, .95, ([-1, 0, 1], [1, -1]), GULL),
    "SOT-23-6": ((2.60, 3.00), (.30, .50), (.30, .60), (1.60, 2.90), 1.45, .95, ([-1, 0, 1], [1, 0, -1]), GULL),
    "SOT-563": ((1.50, 1.70), (.15, .27), (.20, .40), (1.20, 1.60), .60, .50, ([-1, 0, 1], [1, 0, -1]), FLAT),
    "SOIC-8_3.9x4.9mm_P1.27mm": ((5.80, 6.20), (.31, .51), (.40, 1.27), (3.90, 4.90), 1.75, 1.27, ([-1.5, -.5, .5, 1.5], [1.5, .5, -.5, -1.5]), GULL),
}
# diodes, cathode on pad 1: overall, lead width, foot, body, height
DIODES = {
    "D_SOD-123": ((3.55, 3.85), (.45, .70), (.25, .50), (2.70, 1.60), 1.17),
    "D_SOD-323": ((2.30, 2.70), (.25, .40), (.15, .45), (1.70, 1.25), 1.00),
    "D_SMA": ((4.80, 5.59), (1.25, 1.65), (.76, 1.52), (4.30, 2.60), 2.44),
    "D_SMB": ((5.21, 5.59), (1.95, 2.20), (.76, 1.52), (4.57, 3.60), 2.44),
}


# ---- footprints --------------------------------------------------------------------------------------------

def f(v):
    s = f"{v:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


class Foot:
    def __init__(self, name, what, tags, kind="smd"):
        self.name, self.what, self.tags, self.kind, self.out, self.top, self.low = name, what, tags, kind, [], 0, 0

    def id(self):                              # the same file each time it is made
        return uuid.uuid5(uuid.NAMESPACE_URL, f"hardcraft.ai/{self.name}/{len(self.out)}")

    def line(self, layer, a, b, w):
        self.out.append(f'(fp_line (start {f(a[0])} {f(a[1])}) (end {f(b[0])} {f(b[1])}) (stroke (width {w}) (type solid)) (layer "{layer}") (uuid "{self.id()}"))')

    def path(self, layer, pts, w, close=True):
        for a, b in zip(pts, pts[1:] + (pts[:1] if close else [])):
            self.line(layer, a, b, w)

    def rect(self, layer, x, y, w):
        self.path(layer, [(-x, -y), (x, -y), (x, y), (-x, y)], w)

    def circle(self, layer, c, r, w, fill="no"):
        self.out.append(f'(fp_circle (center {f(c[0])} {f(c[1])}) (end {f(c[0] + r)} {f(c[1])}) (stroke (width {w}) (type solid)) (fill {fill}) (layer "{layer}") (uuid "{self.id()}"))')

    def pad(self, n, x, y, w, h, layers='"F.Cu" "F.Mask" "F.Paste"', shape=None, drill=None, typ="smd", radius=.25, more=""):
        shape = shape or "roundrect"
        rr = f" (roundrect_rratio {f(min(.25, radius / min(w, h)))})" if shape == "roundrect" else ""
        dr = f" (drill oval {f(drill[0])} {f(drill[1])})" if isinstance(drill, (list, tuple)) else f" (drill {f(drill)})" if drill else ""
        self.out.append(f'(pad "{n}" {typ} {shape} (at {f(x)} {f(y)}) (size {f(w)} {f(h)}){dr} (layers {layers}){rr}{" " + more if more else ""} (uuid "{self.id()}"))')

    def shaped(self, n, x, y, anchor, primitive, layers='"F.Cu" "F.Mask" "F.Paste"', round_=False):
        """A pad of a shape of its own: `primitive` in KiCad's words, measured from the anchor, which lies on its copper."""
        self.out.append(f'(pad "{n}" smd custom (at {f(x)} {f(y)}) (size {f(anchor)} {f(anchor)}) (layers {layers}) (options (clearance outline) (anchor {"circle" if round_ else "rect"})) (primitives {primitive}) (uuid "{self.id()}"))')

    def polygon(self, n, pts, anchor, at, **more):
        x, y = at
        self.shaped(n, x, y, anchor, "(gr_poly (pts " + " ".join(f"(xy {f(u - x)} {f(v - y)})" for u, v in pts) + ") (width 0) (fill yes))", **more)

    def keepout(self, x0, y0, x1, y1, name="antenna"):
        """An area where the board has no copper on any layer: no tracks, vias or pours; the part itself lies over it."""
        pts = " ".join(f"(xy {f(x)} {f(y)})" for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)))
        self.out.append(f'(zone (net 0) (net_name "") (layers "*.Cu") (uuid "{self.id()}") (name "{name}") (hatch edge 0.5) (connect_pads (clearance 0)) (min_thickness 0.25) '
                        f'(keepout (tracks not_allowed) (vias not_allowed) (pads allowed) (copperpour not_allowed) (footprints allowed)) (fill (thermal_gap 0.5) (thermal_bridge_width 0.5)) (polygon (pts {pts})))')

    def yard(self, x, y):                      # on a 0.01 grid, outwards
        up = lambda v: math.ceil(v * 100 - 1e-6) / 100
        self.top, self.low = -up(y), up(y)
        self.rect("F.CrtYd", up(x), up(y), .05)

    def write(self, model=None):
        prop = lambda k, v, y, layer, hide="": f'(property "{k}" "{v}" (at 0 {f(y)} 0) (layer "{layer}"){hide} (uuid "{uuid.uuid5(uuid.NAMESPACE_URL, self.name + k)}") (effects (font (size 1 1) (thickness 0.15))))'
        s = [f'(footprint "{self.name}"', '(version 20241229)', '(generator "sourcecraft")', '(layer "F.Cu")', f'(descr "{self.what} (SourceCraft, CC0)")', f'(tags "{self.tags}")',
             prop("Reference", "REF**", self.top - 1, "F.SilkS"), prop("Value", self.name, self.low + 1, "F.Fab")]
        attr = {"smd": "(attr smd)", "tht": "(attr through_hole)", "none": "(attr exclude_from_pos_files exclude_from_bom)"}[self.kind]
        s += [attr] + self.out
        s.append(f'(fp_text user "${{REFERENCE}}" (at 0 0 0) (layer "F.Fab") (uuid "{self.id()}") (effects (font (size 0.5 0.5) (thickness 0.08))))')
        if model:
            s.append(f'(model "${{SOURCECRAFT_3DMODEL_DIR}}/{model}.step" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0)))')
        with open(os.path.join(HERE, "sourcecraft.pretty", self.name + ".kicad_mod"), "w") as out:
            out.write("\n\t".join(s) + "\n)\n")
        MADE.append(self.name)


MADE = []


def save(name, what, solids):
    used = {k: v for k, v in C.items() if any(s[0] == k for s in solids)}
    step.write(os.path.join(HERE, "sourcecraft.3dshapes", name + ".step"), name, what, solids, used)


def two_pads(name, what, tags, c, l, w, body, polar=False):
    """Two pads side by side; the silkscreen outside them, a bar at pad 1 of a polar part."""
    p = Foot(name, what, tags)
    p.yard(max(c + l / 2, body[0] / 2) + .25, max(w, body[1]) / 2 + .25)
    p.rect("F.Fab", body[0] / 2, body[1] / 2, .1)
    y, gap = max(body[1] / 2 + .11, .3), c - l / 2 - .2
    if polar:
        y, x = max(y, w / 2 + .2), c + l / 2 + .2
        p.path("F.SilkS", [(c, -y), (-x, -y), (-x, y), (c, y)], .12, close=False)
        p.line("F.Fab", (-body[0] / 4, -body[1] / 2), (-body[0] / 4, body[1] / 2), .1)
    elif gap > .1:
        for s in (-1, 1):
            p.line("F.SilkS", (-gap, s * y), (gap, s * y), .12)
    p.pad(1, -c, 0, l, w)
    p.pad(2, c, 0, l, w)
    p.write(name)


def chips():
    for size, (res, cap, fil) in CHIPS.items():
        for kind, (L, W, T, h) in (("R", res), ("C", cap), ("L", cap), ("LED", res), ("FB", cap)):
            if kind in ("LED", "L", "FB") and size[:4] not in ("0402", "0603", "0805"):
                continue
            name = f"{kind}_{size}"
            what = {"R": "Resistor", "C": "Ceramic capacitor", "L": "Inductor", "LED": "LED, cathode on pad 1", "FB": "Ferrite bead"}[kind] + f", chip {size[:4]} ({size[5:9]} metric), pads by IPC-7351B nominal"
            c, l, w = ipc(L, T, W, *fil)
            lm, wm, tm = sum(L) / 2, sum(W) / 2, sum(T) / 2
            two_pads(name, what, {"R": "resistor", "C": "capacitor", "L": "inductor", "LED": "led diode", "FB": "ferrite bead"}[kind], c, l, w, (lm, wm), polar=kind == "LED")
            col, top = {"R": ("dark", "mark"), "C": ("tan", "tanmark"), "L": ("grey", "etch"), "LED": ("white", "etch"), "FB": ("grey", "etch")}[kind]
            s = [box(col, -lm / 2 + tm, lm / 2 - tm, -wm / 2 + .01, wm / 2 - .01, .02, h - .01)]
            s += [box("tin", -lm / 2, -lm / 2 + tm, -wm / 2, wm / 2, 0, h), box("tin", lm / 2 - tm, lm / 2, -wm / 2, wm / 2, 0, h)]
            if kind == "LED":
                s.append(box("lens", -lm / 2 + tm, lm / 2 - tm, -wm / 2 + .05, wm / 2 - .05, h - .01, h + .25))
                h += .25
            save(name, what, s + mark(top, 0, 0, h - (.01 if kind != "LED" else 0), min(wm * .45, (lm - 2 * tm) * .6)))


def lead(x0, x1, y, b, h, foot, t=.15):
    """A gull-wing lead from the body's side x0 out to x1, its foot on the board."""
    s = 1 if x1 > x0 else -1
    bend = x1 - s * foot
    return [box("tin", *sorted((bend, x1)), y - b / 2, y + b / 2, 0, t), box("tin", *sorted((bend - s * t, bend)), y - b / 2, y + b / 2, 0, h), box("tin", *sorted((x0, bend - s * t + s * .001)), y - b / 2, y + b / 2, h - t, h)]


def leaded():
    for name, (L, B, T, (bw, bl), h, pitch, (left, right), fil) in LEADED.items():
        n = len(left) + len(right)
        what = f"{name.split('_')[0]}, {n} leads at {pitch} mm, body {bw} x {bl} mm, pads by IPC-7351B nominal"
        c, l, w = ipc(L, T, B, *fil)
        p = Foot(name, what, "package " + name.split("_")[0].lower())
        reach = max(abs(v) for v in left) * pitch + w / 2
        p.yard(c + l / 2 + .25, max(bl / 2, reach) + .25)
        cut = min(1, bw / 4)
        p.path("F.Fab", [(-bw / 2 + cut, -bl / 2), (bw / 2, -bl / 2), (bw / 2, bl / 2), (-bw / 2, bl / 2), (-bw / 2, -bl / 2 + cut)], .1)
        y = max(bl / 2 + .11, reach + .2)
        for s in (-1, 1):
            p.line("F.SilkS", (-bw / 2, s * y), (bw / 2, s * y), .12)
        # Pin 1: a dot beside its pad.
        p.circle("F.SilkS", (-c, left[0] * pitch - w / 2 - .35), .1, .12, "yes")
        lm, bm, tm, hub = sum(L) / 2, sum(B) / 2, sum(T) / 2, h * .5
        solids = [box("black", -bw / 2, bw / 2, -bl / 2, bl / 2, .08, h)]
        k = 0
        for side, ys in ((-1, left), (1, right)):
            for v in ys:
                k += 1
                p.pad(k, side * c, v * pitch, l, w)
                solids += lead(side * bw / 2, side * lm / 2, -v * pitch, bm, hub, min(tm, (lm - bw) / 2 - .16)) if lm - bw > .5 else [box("tin", *sorted((side * (bw / 2 - .05), side * lm / 2)), -v * pitch - bm / 2, -v * pitch + bm / 2, 0, .13)]
        p.write(name)
        solids.append(plate("mark", [(x - bw / 2 + bw * .18, y - left[0] * pitch if n > 3 else y + bl * .36) for x, y in disc(bw * .06, 16)], h, h + .01))
        save(name, what, solids + mark("mark", bw * .08, 0, h, bw * .3))


def diodes():
    for name, (L, B, T, (bl, bw), h) in DIODES.items():
        what = f"Diode {name[2:]}, cathode on pad 1, body {bl} x {bw} mm, pads by IPC-7351B nominal"
        c, l, w = ipc(L, T, B, *(DIODE if name.startswith("D_SOD") else INWARD))
        two_pads(name, what, "diode " + name[2:].lower(), c, l, w, (bl, bw), polar=True)
        lm, bm = sum(L) / 2, sum(B) / 2
        s = [box("black", -bl / 2, bl / 2, -bw / 2, bw / 2, .1, h), box("mark", -bl / 2 + bl * .08, -bl / 2 + bl * .24, -bw / 2 + .001, bw / 2 - .001, h, h + .01)]
        for d in (-1, 1):
            s.append(box("tin", *sorted((d * (lm / 2 - sum(T) / 2), d * lm / 2)), -bm / 2, bm / 2, 0, .15))
            s.append(box("tin", *sorted((d * (bl / 2 - .01), d * (max(lm / 2, bl / 2 + .15)))), -bm / 2, bm / 2, .15, h * .5) if lm - bl < .7 else box("tin", *sorted((d * bl / 2, d * (bl / 2 + .15))), -bm / 2, bm / 2, .1, h * .5))
        save(name, what, s + mark("mark", bl * .12, 0, h, bw * .35))


def headers():
    """Straight pin headers at 2.54 mm: 0.64 mm square pins, 1.0 mm holes."""
    for cols in (1, 2):
        for rows in range(1 if cols == 1 else 2, 11):
            name = f"PinHeader_{cols}x{rows:02}_P2.54mm_Vertical"
            what = f"Pin header, {cols} x {rows}, 2.54 mm, straight, 1.0 mm holes"
            p, s = Foot(name, what, "header connector 2.54mm", "tht"), []
            xs = [0, 2.54][:cols]
            x0, x1, y1 = -1.27, xs[-1] + 1.27, (rows - 1) * 2.54 + 1.27
            p.top, p.low = -1.8, y1 + .5
            p.path("F.CrtYd", [(x0 - .5, -1.77), (x1 + .5, -1.77), (x1 + .5, y1 + .5), (x0 - .5, y1 + .5)], .05)
            p.path("F.Fab", [(x0 + .6, -1.27), (x1, -1.27), (x1, y1), (x0, y1), (x0, -.67)], .1)
            p.path("F.SilkS", [(x0 - .11, 1.27), (x0 - .11, y1 + .11), (x1 + .11, y1 + .11), (x1 + .11, -1.38 if cols == 2 else 1.27)], .12, close=cols == 1)
            if cols == 2:
                p.path("F.SilkS", [(x1 + .11, -1.38), (1.27, -1.38), (1.27, 1.27), (x0 - .11, 1.27)], .12, close=False)
            p.path("F.SilkS", [(x0 - .11, 0), (x0 - .11, -1.38), (0, -1.38)], .12, close=False)
            s.append(box("black", x0, x1, -y1, 1.27, 0, 2.54))
            for r in range(rows):
                for k, x in enumerate(xs):
                    p.pad(r * cols + k + 1, x, r * 2.54, 1.7, 1.7, '"*.Cu" "*.Mask"', "rect" if r + k == 0 else "circle", 1.0, "thru_hole")
                    s.append(box("gold", x - .32, x + .32, -r * 2.54 - .32, -r * 2.54 + .32, -3.0, 8.54))
            p.write(name)
            save(name, what, s + (mark("mark", 1.27, -1.27, 2.54, .8) if cols == 2 else mark("mark", -.85, 0, 2.54, .4)))


def plain():
    """What has no body: test pads, holes, fiducials."""
    for d in (1.0, 1.5, 2.0):
        p = Foot(f"TestPoint_Pad_D{d}mm", f"Test point, bare round pad {d} mm", "test point pad", "none")
        p.top, p.low = -d / 2 - .5, d / 2 + .5
        p.circle("F.CrtYd", (0, 0), d / 2 + .5, .05)
        p.pad(1, 0, 0, d, d, '"F.Cu" "F.Mask"', "circle")
        p.write()
    for d, m, head in ((2.2, "M2", 3.8), (2.7, "M2.5", 5.0), (3.2, "M3", 6.0), (4.3, "M4", 8.0)):
        p = Foot(f"MountingHole_{d}mm_{m}", f"Hole for an {m} screw, {d} mm, no copper; the courtyard is the screw head's", "mounting hole", "none")
        p.top, p.low = -head / 2, head / 2
        p.circle("Cmts.User", (0, 0), head / 2, .15)
        p.circle("F.CrtYd", (0, 0), head / 2 + .25, .05)
        p.pad("", 0, 0, d, d, '"*.Cu" "*.Mask"', "circle", d, "np_thru_hole")
        p.write()
    p = Foot("Fiducial_1mm_Mask2mm", "Fiducial, 1 mm of copper in a 2 mm opening", "fiducial", "none")
    p.top, p.low = -1.25, 1.25
    p.circle("F.CrtYd", (0, 0), 1.25, .05)
    p.out.append(f'(pad "" smd circle (at 0 0) (size 1 1) (layers "F.Cu" "F.Mask") (solder_mask_margin 0.5) (clearance 0.5) (uuid "{p.id()}"))')
    p.write()


def single():
    """Parts with a datasheet of their own."""
    s, what = ts1187a()
    save("SW_Push_1P1T_XKB_TS-1187A", what, s)
    # Pads where XKB's drawing has them (0.6 x 0.6 at 3.7 x 6.8), longer and wider for the solder to be seen.
    p = Foot("SW_Push_1P1T_XKB_TS-1187A", "Push button XKB TS-1187A, " + what.split(" ", 2)[2], "switch button tact")
    p.yard(3.75, 2.85)
    p.path("F.Fab", octagon(5.2, 1.25), .1)
    for s in (-1, 1):
        p.line("F.SilkS", (-1.3, s * 2.72), (1.3, s * 2.72), .12)
        p.line("F.SilkS", (s * 2.72, -1.2), (s * 2.72, 1.2), .12)
    for n, y in ((1, -1.85), (2, 1.85)):
        for x in (-3.0, 3.0):
            p.pad(n, x, y, 1.0, .7)
    p.write("SW_Push_1P1T_XKB_TS-1187A")
    s, what = js102011saqn()
    save("SW_SPDT_CK_JS102011SAQN", what, s)
    # C&K's land pattern: 1.2 x 2.5 at 2.5, holes 0.9 at 6.8, their line 4.0 from the pads' far ends.
    p = Foot("SW_SPDT_CK_JS102011SAQN", what + ", C&K JS102011SAQN, C&K's own land pattern", "switch slide spdt")
    p.top, p.low = -4.25, 4.05
    p.path("F.CrtYd", [(-4.75, -4.25), (4.75, -4.25), (4.75, 4.05), (-4.75, 4.05)], .05)
    p.rect("F.Fab", 4.5, 1.8, .1)
    p.path("F.Fab", [(-2, 1.8), (-2, 3.8), (-.5, 3.8), (-.5, 1.8)], .1, close=False)
    p.path("F.SilkS", [(-4.61, -1.0), (-4.61, 1.91), (4.61, 1.91), (4.61, -1.0)], .12, close=False)
    p.circle("F.SilkS", (-3.45, -3.6), .1, .12, "yes")
    for x in (-3.4, 3.4):
        p.pad("", x, 0, .9, .9, '"*.Cu" "*.Mask"', "circle", .9, "np_thru_hole")
    for k, x in enumerate((-2.5, 0, 2.5)):
        p.pad(k + 1, x, -2.75, 1.2, 2.5)
    p.write("SW_SPDT_CK_JS102011SAQN")
    s, what = fuse1812()
    save("Fuse_1812_4532Metric", what, s)
    c, l, w = ipc((4.37, 4.73), (.30, .95), (3.07, 3.41), *CHIP)
    two_pads("Fuse_1812_4532Metric", "Fuse, chip 1812 (4532 metric), pads by IPC-7351B nominal", "fuse ptc", c, l, w, (4.55, 3.24))


if __name__ == "__main__":
    for d, e in (("sourcecraft.pretty", ".kicad_mod"), ("sourcecraft.3dshapes", ".step")):
        for n in os.listdir(os.path.join(HERE, d)):
            if n.endswith(e):
                os.remove(os.path.join(HERE, d, n))
    for make in (chips, leaded, diodes, headers, plain, single):
        make()
    size = sum(os.path.getsize(os.path.join(HERE, "sourcecraft.3dshapes", n)) for n in os.listdir(os.path.join(HERE, "sourcecraft.3dshapes")))
    print(f"{len(MADE)} footprints, {len(os.listdir(os.path.join(HERE, 'sourcecraft.3dshapes')))} models, {size / 1e6:.1f} MB")
