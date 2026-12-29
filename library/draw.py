#!/usr/bin/env python3
"""Draw parts from what was read in their datasheets: python3 library/draw.py READINGS_DIR OUT_DIR

A reading that two readers agree on (library/agree.py) becomes a symbol, a footprint (pads as the maker's land pattern in the
datasheet has them, or by IPC-7351B from the package's measures when the maker gives none) and a 3D model from the measures. A package this cannot draw rightly is refused with the reason, never
guessed. OUT_DIR gets sourcecraft.pretty, sourcecraft.3dshapes and parts.json ([{id, title, group, words, footprint, symbol,
source}]), which library/load.py takes in.
"""
import glob
import json
import math
import os
import re
import sys

import agree
import make
import placed
from placed import short
import step
from make import FLAT, GULL, Foot, f, ipc
from step import box, disc, mark, plate

LEADLESS = (.30, 0, -.04)                       # IPC-7351B, no-lead packages: toe, heel, side
FINE = (.35, .35, -.02)                         # gull wings at 0.625 mm or closer
HEEL = .05                                      # the most a no-lead pad reaches in past the longest terminal; makers draw none
LEAST = .1                                      # the same where the maker has set the pads
GAP = .15                                       # the least copper to copper between two pads of a part


MAKERS = {"TI": "Texas Instruments", "ST": "STMicroelectronics", "Diodes Inc": "Diodes Incorporated", "Diodes Inc.": "Diodes Incorporated", "NXP": "NXP Semiconductors", "Microchip Technology": "Microchip",
          **dict.fromkeys(("Korean Hroparts (HRO)", "Korean Hroparts", "Korean Hroparts Elec"), "HRO")}


class No(Exception):
    """This cannot be drawn from what was read."""


# ---- where the leads stand -----------------------------------------------------------------------------------

# Leads on each side when a small package leaves places empty: (left, right) -> places, in pitches from the middle.
SPARSE = {(2, 1): ([-1, 1], [0]), (3, 2): ([-1, 0, 1], [1, -1]), (3, 1): ([-1, 0, 1], [0]), (5, 1): ([-2, -1, 0, 1, 2], [0])}


def sides(p):
    """Leads on the left, bottom, right and top side, pin 1 uppermost on the left, counted counter-clockwise."""
    n = p["leads"]
    if p.get("sides"):
        if sum(p["sides"]) != n or len(p["sides"]) != 4:
            raise No(f"sides {p['sides']} do not make {n} leads")
        return p["sides"]
    if "sides" in p:
        raise No("the leads do not lie evenly on the sides")
    name = (p["name"] or "").upper()
    if n in (3, 5):
        return [2, 0, 1, 0] if n == 3 else [3, 0, 2, 0]
    if re.search(r"QF[NP]", name) and n % 4 == 0 and n >= 16:
        return [n // 4] * 4
    if re.search(r"SO|SOT|SSOP|MSOP|SON|DFN|DIP", name) and "LGA" not in name and "HR" not in name and n % 2 == 0:
        return [n // 2, 0, n // 2, 0]
    raise No(f"the reading does not say how {n} leads of {p['name']} lie on the sides")


def standing(p):
    """The numbers of the leads that reach the board: a lead cut short (the middle one of a TO-252) is in `cut` and has neither pad nor pin."""
    return [k for k in range(1, p["leads"] + 1) if str(k) not in (p.get("cut") or [])]


def lands(p):
    """Every lead: (its place in order, side 0-3, distance along that side, reach (half the span), width, foot)."""
    other = {str(n): o for o in p.get("other_leads") or [] for n in o["pins"]}
    if p.get("places"):                          # told lead by lead: side, distance along it, and the tip's from the body's middle when it differs
        out = []
        for k in standing(p):
            q, o = p["places"][str(k)], other.get(str(k), {})
            out.append((k, q["side"], q["along"], [2 * v for v in q["tip"]] if q.get("tip") else p["span_across"], o.get("width") or p["lead_width"], o.get("length") or p["foot_length"]))
        return out
    left, bottom, right, top = sides(p)
    e = p.get("pitch") or 0
    if not e and max(left, bottom, right, top) > 1:
        raise No("no pitch")
    even = lambda n: [k - (n - 1) / 2 for k in range(n)]
    if not bottom and not top and left != right:
        if (left, right) not in SPARSE:
            raise No(f"{left} leads against {right}: their places are not told")
        a, b = SPARSE[(left, right)]
        if left == 2 and e > 1.5:                # told between the two leads of a side, not by the grid
            e /= 2
        rows = [a, [], b, []]
    else:
        rows = [even(left), even(bottom), even(right)[::-1], even(top)[::-1]]
        for row, body in ((rows[0], "body_along"), (rows[1], "body_across"), (rows[2], "body_along"), (rows[3], "body_across")):
            if len(row) > 1 and (len(row) - 1) * e + p["lead_width"][0] > p[body][1] + .1:
                raise No(f"{len(row)} leads at {e} mm do not fit on a body of {p[body][1]} mm")
    out, k = [], 0
    for side, row in enumerate(rows):
        for v in row:
            k += 1
            o = other.get(str(k), {})
            if o and not (o.get("width") and o.get("length")):
                raise No(f"lead {k} is unlike the others, and its measures are not told")
            span = p["span_across"] if side in (0, 2) else p.get("span_along") or (p["span_across"] if square(p) else p["body_along"] if form(p) == "leadless" else None)
            if not span:
                raise No("no span along the body")
            out.append((k, side, v * e, span, o.get("width") or p["lead_width"], o.get("length") or p["foot_length"]))
    return out


def square(p):
    return p["body_along"] and p["body_across"] and abs(sum(p["body_along"]) - sum(p["body_across"])) < .11


def form(p):
    if p.get("lead_form") == "other" and p["leads"] == 2 and re.match(r"SM[ABC]|DO-?21[45]|PLCC-?2\b", (p["name"] or "").upper()):
        return "folded"                          # DO-214, PLCC-2: the leads go down the ends and in under the body
    if p.get("lead_form"):
        return p["lead_form"]
    return "leadless" if sum(p["span_across"]) - sum(p["body_across"]) < .3 else "gull"


def turn(side, out, along):
    """A place `out` from the middle towards a side and `along` it, in the footprint's x, y (y down)."""
    return [(-out, along), (along, out), (out, along), (along, -out)][side]


# ---- the footprint and the model -----------------------------------------------------------------------------

def title(p):
    n = lambda v: f(round(sum(v) / 2, 2))
    base = re.split(r"[\s(,]", p["name"].strip())[0].upper()
    base = re.sub(r"^SOT-?23(-3)?$|^TO-236.*", "SOT-23", re.sub(r"^SOT-?23-?6L?$|^TSOT-?26$", "SOT-23-6", re.sub(r"^SOT-?25$", "SOT-23-5", base)))
    base = re.sub(r"^([A-Z]+)(\d+)$", r"\1-\2", base) if not base.startswith("SOT") else base
    if not re.search(r"-\d+$", base) and not base.startswith("SOT") and p["leads"] > 2:
        base += f"-{p['leads']}"
    s = f"{re.sub(r'[^A-Z0-9.-]', '', base)}_{n(p['body_across'])}x{n(p['body_along'])}mm" + (f"_P{f(p['pitch'])}mm" if p.get("pitch") else "")
    return s + (f"_EP{f(p['exposed_pad'][1])}x{f(p['exposed_pad'][0])}mm" if p.get("exposed_pad") else "")


def corners(pad):
    _, x, y, w, h = pad
    return [(x - w / 2, y - h / 2), (x + w / 2, y - h / 2), (x + w / 2, y + h / 2), (x - w / 2, y + h / 2)]


def between(u, v):
    """The room between two outlines, 0 where they touch or one lies in the other."""
    sides = lambda o: list(zip(o, [*o[1:], o[0]]))
    cross = lambda p, q, r: (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])

    def inside(p, o):
        return sum((a[1] > p[1]) != (b[1] > p[1]) and p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) for a, b in sides(o)) % 2

    def to(p, a, b):
        t = max(0, min(1, ((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / (math.dist(a, b) ** 2 or 1)))
        return math.dist(p, (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))

    if inside(u[0], v) or inside(v[0], u) or any(cross(a, b, c) * cross(a, b, d) < 0 and cross(c, d, a) * cross(c, d, b) < 0 for a, b in sides(u) for c, d in sides(v)):
        return 0
    return min(to(p, a, b) for one, other in ((u, v), (v, u)) for p in one for a, b in sides(other))


def apart(a, b):
    """Copper to copper between two pads (number, x, y, w, h), along the wider of the two ways."""
    return max(abs(a[1] - b[1]) - (a[3] + b[3]) / 2, abs(a[2] - b[2]) - (a[4] + b[4]) / 2)


def shorter(pad, side, by=.01):
    """The pad with its heel, the end towards the middle, cut back."""
    k, x, y, w, h = pad
    w, h = (w - by, h) if side in (0, 2) else (w, h - by)
    if min(w, h) < .12 or max(w, h) < .25:
        raise No("no room for the pads round a corner")
    dx, dy = turn(side, by / 2, 0)
    return (k, x + dx, y + dy, w, h)


def by_maker(p, m):
    """The pads as the maker's land pattern has them: (pads, leads for the model)."""
    own = agree.each_pad(m)
    if all(str(k) in own for k in standing(p)):
        try:
            L = lands(p)
        except No:                               # leads that lie in no plain rows: the model shows them where the pads are
            if form(p) != "leadless":
                raise
            L = None
        return [(k, *own[str(k)]) for k in standing(p)], L
    if not m.get("pad") or not m.get("centre_across"):
        raise No("the maker's land pattern is not told in full")
    L, pads = lands(p), []
    for k, side, along, *_ in L:
        if str(k) in own:
            pads.append((k, *own[str(k)]))
            continue
        centre = m["centre_across"] if side in (0, 2) else m.get("centre_along") or (m["centre_across"] if square(p) else None)
        if not centre:
            raise No("the maker's land pattern is not told along the package")
        w, l = m["pad"]
        pads.append((k, *turn(side, centre / 2, along), *((l, w) if side in (0, 2) else (w, l))))
    return pads, L


def on_pads(pads, L):
    """Every lead must stand on its pad: a land pattern read wrong shows here."""
    for (k, x, y, w, h), (_, side, along, span, width, foot) in zip(pads, L):
        half, t, b = sum(span) / 4, sum(foot) / 2, sum(width) / 2
        cx, cy = turn(side, half - t / 2, along)
        lw, lh = (t, b) if side in (0, 2) else (b, t)
        over = lambda c, s, d, r: max(0, min(c + s / 2, d + r / 2) - max(c - s / 2, d - r / 2))
        if over(x, w, cx, lw) < .8 * max(min(w, lw), lw / 2) - 1e-6 or over(y, h, cy, lh) < .8 * max(min(h, lh), lh / 2) - 1e-6:
            raise No(f"lead {k} does not stand on the maker's pad: one of them is read wrong")


def windows(ep, kind, share=None):
    """The paste on an exposed pad: (how many across, along, their size). No-lead packages stand on it, so less for a larger
    pad and room for the gas between; a gull wing's pad hangs above the board and gets it whole (0.125 mm stencil)."""
    if kind != "leadless":
        return 1, 1, ep[1], ep[0]
    share = share or (.80 if min(ep) < 2 else .72 if min(ep) <= 4 else .65)
    out = []
    for v in (ep[1], ep[0]):
        n = 1 if v < 2 else max(2, round(v / 1.35))
        out.append((n, round(v / n - max(.2 if n > 1 else 0, v / n * (1 - share ** .5)), 3)))
    return out[0][0], out[1][0], out[0][1], out[1][1]


def footprint(p, pretty, shapes, seen, land=None, bar=None, chip=None, can=False):
    """Draw the package; the same pads drawn before are used again. Returns the footprint's name. `bar`: the lead a diode's
    cathode bar stands by, 0 when it works both ways and has none; None for all else, which gets a dot at pin 1.
    `can`: a round aluminium capacitor on a square base, its plus on pin 1."""
    if p["mount"] != "smd":
        if p.get("radial"):
            return radial(p, seen)
        raise No("through-hole: not drawn yet")
    if form(p) == "leadless" and land and not land.get("pad") and p["leads"] == 2 and len(land.get("other_pads") or []) == 2:      # two shaped pads: their bounding box
        (x, _), (w, h) = land["other_pads"][0]["at"], land["other_pads"][0]["size"]
        box_ = {"pad": [h, w], "centre_across": 2 * abs(x)} if x else {}
    else:
        box_ = {}
    if form(p) == "leadless" and land and (land.get("pad") or box_):      # terminals no measure is printed for: as wide and long as the maker's pads under the body
        told = {**land, **box_}
        w, l = told["pad"]
        if not p.get("lead_width"):
            row = max(p.get("sides") or [1])
            p = {**p, "lead_width": [round(min(w, sum(p["body_along"]) / 2 - (row - 1) * (p.get("pitch") or 0)), 3)] * 2}
        if not p.get("foot_length") and told.get("centre_across"):
            foot = round(min(l, sum(p["body_across"]) / 4 - (told["centre_across"] - l) / 2), 3)
            p = {**p, "foot_length": [foot, foot]} if foot > .05 else p
    for k in ("body_along", "body_across", "span_across", "lead_width", "height_max"):
        if not p.get(k):
            raise No(f"{k} is not told")
    kind, ep, m = form(p), p.get("exposed_pad"), land or {}
    if not p.get("foot_length") and m and kind in ("gull", "flat"):      # the maker's pads need no lead length; the 3D model gets one that looks right
        out = (sum(p["span_across"]) - sum(p["body_across"])) / 4
        foot = round(out if kind == "flat" else out * .55, 3)
        p = {**p, "foot_length": [foot, foot], "other_leads": [{**o, "length": o["length"] if o.get("length") and None not in o["length"] else [foot, foot]} for o in p.get("other_leads") or []]}
    if not p.get("foot_length"):
        raise No("foot_length is not told")
    if not m and re.search(r"HR\b|HOTROD|FCQFN|X[12]SON", (p["name"] or "").upper()):
        raise No("its terminals are unlike each other: the maker's own land pattern is needed")
    if not m and p.get("lead_end") == "set back":
        raise No("the terminals end before the package's edge: the maker's own land pattern is needed")
    if kind not in ("gull", "leadless", "flat", "folded"):
        raise No(f"leads of the form {kind}: not drawn yet")
    if kind == "folded" and not m:
        raise No("leads folded in under the body: the maker's own land pattern is needed")
    pads, L = by_maker(p, m) if m else ([], lands(p))
    if m and L and not m.get("as_printed"):
        on_pads(pads, L)
    fine = p.get("pitch") and p["pitch"] <= .625
    for k, side, along, span, width, foot in [] if m else L:
        c, l, w = ipc(span, foot, width, *(LEADLESS if kind == "leadless" else FLAT if kind == "flat" else FINE if fine else GULL))
        if width is p["lead_width"] and p.get("pitch"):
            w = min(w, round((p["pitch"] - (.2 if p["pitch"] >= .4 else GAP)) * 100) / 100)
        # The heel gives way: to the exposed pad, to the corner's next side, and in no-lead packages to the terminal's own end.
        out, inner = c + l / 2, c - l / 2
        if ep:
            inner = max(inner, (ep[1] if side in (0, 2) else ep[0]) / 2 + .2)
        if kind == "gull" and p.get("pitch") and p["pitch"] <= .65 and min(span) - 2 * max(foot) < 1.2:
            inner = max(inner, sum(span) / 4 - max(foot) - .15)      # SC-70 and its kin: the rows stand so close that a full heel nearly meets under the body
        if kind == "leadless":
            inner = max(inner, sum(span) / 4 - max(foot) - HEEL)
        l, c = out - inner, (out + inner) / 2
        if l < .2 or w < .12:
            raise No("no room for the pads")
        x, y = turn(side, c, along)
        pads.append((k, x, y, *((l, w) if side in (0, 2) else (w, l))))
    ends = [] if m else [i for i, q in enumerate(L) if i in (0, len(L) - 1) or L[i - 1][1] != q[1] or L[i + 1][1] != q[1]]
    for i in ends:                               # two pads round a corner: both heels give way until they stand apart
        for j in ends:
            while i < j and L[i][1] % 2 != L[j][1] % 2 and apart(pads[i], pads[j]) < .2 - 1e-6:
                pads[i], pads[j] = shorter(pads[i], L[i][1]), shorter(pads[j], L[j][1])
    if ep:
        el = m.get("ep_land") or ep
        pads.append((p["leads"] + 1, *(agree.each_pad(m).get("EP") or (0, 0, el[1], el[0]))))
    pads += [(p["leads"] + 1 if n == "EP" else int(n), *q) for n, q in agree.more_pads(m)] if m else []      # more pads of a number that has one already
    odd = {str(n): o for o in m.get("shapes") or [] for n in o["pins"]} if m else {}
    one = [{str(p["leads"] + 1) if n == "EP" else str(n) for n in [*o["with"], *o["pins"]]} for o in odd.values() if o.get("with")]      # pads the maker draws as one piece of copper
    for i, a in enumerate(pads):
        for b in pads[i + 1:]:
            if any({str(a[0]), str(b[0])} <= s for s in one):
                continue
            gap = apart(a, b)
            for (k, x, y, w, _), (_, u, v, uw, vh) in ((a, b), (b, a)):      # a ring is round: its corners are not there
                if (odd.get(str(k)) or {}).get("ring"):
                    gap = max(gap, math.hypot(max(abs(x - u) - uw / 2, 0), max(abs(y - v) - vh / 2, 0)) - w / 2)
            if any((odd.get(str(q[0])) or {}).get("polygon") for q in (a, b)):      # a corner cut off is room too
                gap = max(gap, between(*((odd.get(str(q[0])) or {}).get("polygon") or corners(q) for q in (a, b))))
            if gap < (LEAST if m else GAP) - .001:
                raise No(f"pads {a[0]} and {b[0]} would be {gap:.2f} mm apart")
    key = tuple((str(k), *(round(v, 3) for v in r)) for k, *r in pads) + (json.dumps([m.get("shapes"), m.get("paste_margin")]),)
    bw, bl, h = sum(p["body_across"]) / 2, sum(p["body_along"]) / 2, p["height_max"]
    body = (round(bw, 1), round(bl, 1), round(h, 1))
    if can:
        bar = "+"
    if (key, body, bar, chip) in seen:
        return seen[(key, body, bar, chip)]
    name = base = f"CP_Elec_{f(round(bw, 1))}x{f(round(bl, 1))}mm_H{f(round(h, 1))}mm" if can else title({**p, "name": chip or p["name"]})
    n = 1
    while name in seen.values():
        n += 1
        name = f"{base}_{n}"
    seen[(key, body, bar, chip)] = name

    bar = None if can else bar
    what = ("Aluminium capacitor, plus on pin 1, " if can else "") + f"{p['name']}, {p['leads']} leads{f" at {f(p['pitch'])} mm" if p.get("pitch") else ""}, body {f(bw)} x {f(bl)} mm, {"pads as in the maker's land pattern" if m else "pads by IPC-7351B nominal"}"
    foot = Foot(name, what, "package " + p["name"].split()[0].lower())
    X = max(max(abs(x) + w / 2 for _, x, _, w, _ in pads), bw / 2)
    X += .15 if bar else 0                       # room for the cathode bar
    Y = max(max(abs(y) + h_ / 2 for _, _, y, _, h_ in pads), bl / 2)
    foot.yard(*(v + (.15 if kind == "flat" or chip and bw < 1.3 else .25) for v in (X, Y)))      # chips under 1.6 mm get less: IPC-7351B has 0.15 for them
    cut = min(1, bw / 4, bl / 4)
    ways = [(-bw / 2, -bl / 2 + cut), (-bw / 2 + cut, -bl / 2), (bw / 2, -bl / 2), (bw / 2, bl / 2), (-bw / 2 + cut, bl / 2), (-bw / 2, bl / 2 - cut)]      # the base of a can: both corners at the plus cut
    if can:
        foot.path("F.Fab", ways, .1)
        foot.circle("F.Fab", (0, 0), min(bw, bl) / 2 - .15, .1)
        for layer, x, y, s, w in (("F.SilkS", -bw / 2 - .75, -bl / 2 + .1, .4, .12), ("F.Fab", -bw * .28, -bl * .2, .4, .1)):
            foot.line(layer, (x - s, y), (x + s, y), w)
            foot.line(layer, (x, y - s), (x, y + s), w)
    else:
        foot.path("F.Fab", [(-bw / 2 + cut, -bl / 2), (bw / 2, -bl / 2), (bw / 2, bl / 2), (-bw / 2, bl / 2), (-bw / 2, -bl / 2 + cut)] if bar is None and not chip else [(-bw / 2, -bl / 2), (bw / 2, -bl / 2), (bw / 2, bl / 2), (-bw / 2, bl / 2)], .1)
    # Silkscreen: the body's corners where no pad is, a dot at pin 1.
    sx, sy = bw / 2 + .11, bl / 2 + .11
    free = lambda x, y: all(abs(x - q[1]) > q[3] / 2 + .2 or abs(y - q[2]) > q[4] / 2 + .2 for q in pads)
    bent = cut + .05 if can else 0               # the silkscreen follows the cut corners
    for y in (-sy, sy):
        run = [i / 20 for i in range(int((-sx + bent) * 20), int(sx * 20) + 1) if free(i / 20, y)]
        if can:
            foot.line("F.SilkS", (-sx, y - math.copysign(bent, y)), (-sx + bent, y), .12)
        strokes(foot, run, lambda v, y=y: (v, y))
    for x in (-sx, sx):
        run = [i / 20 for i in range(int(-sy * 20), int(sy * 20) + 1) if free(x, i / 20) and (x > 0 or abs(i / 20) < sy - bent)]
        strokes(foot, run, lambda v, x=x: (x, v))
    _, x1, y1, w1, h1 = pads[bar - 1 if bar else 0]
    if bar:
        x = x1 + math.copysign(w1 / 2 + .22, x1)
        foot.line("F.SilkS", (x, -h1 / 2), (x, h1 / 2), .12)
        foot.line("F.Fab", (math.copysign(bw / 2 - bw * .15, x1), -bl / 2), (math.copysign(bw / 2 - bw * .15, x1), bl / 2), .1)
    if bar is None and not chip and not can:
        foot.circle("F.SilkS", (x1 - (w1 / 2 - .1 if y1 - h1 / 2 - .35 < -bl / 2 + .3 or not L or L[0][1] == 0 else 0), y1 - h1 / 2 - .35), .1, .12, "yes")
    for k, x, y, w, h_ in pads:
        ears = (odd.get("EP") or odd.get(str(p["leads"] + 1)) or {}).get("polygon") if ep and k > p["leads"] else None
        if ears:                                 # a pad with tongues out to the package's edge: its own outline, the paste on the main part
            o = odd.get("EP") or odd[str(p["leads"] + 1)]
            if kind != "leadless":
                shaped(foot, k, x, y, o)
                continue
            foot.polygon(k, ears, o["anchor"][2], o["anchor"][:2], layers='"F.Cu" "F.Mask"')
            el = m.get("ep_land") or ep
            nx, ny, pw, ph = windows(el, kind, (m.get("paste_coverage") or 0) / 100)
            for i in range(nx):
                for j in range(ny):
                    foot.pad("", o["anchor"][0] + (i - (nx - 1) / 2) * el[1] / nx, o["anchor"][1] + (j - (ny - 1) / 2) * el[0] / ny, pw, ph, '"F.Paste"', radius=.05)
        elif ep and k > p["leads"]:
            foot.pad(k, x, y, w, h_, '"F.Cu" "F.Mask"', "rect", more="(property pad_prop_heatsink) (zone_connect 2)")
            nx, ny, pw, ph = windows((h_, w), kind, (m.get("paste_coverage") or 0) / 100)
            for i in range(nx):
                for j in range(ny):
                    foot.pad("", x + (i - (nx - 1) / 2) * w / nx, y + (j - (ny - 1) / 2) * h_ / ny, pw, ph, '"F.Paste"', radius=.05)
        elif str(k) in odd:
            shaped(foot, k, x, y, odd[str(k)])
        else:
            foot.pad(k, x, y, w, h_, more=f"(solder_paste_margin {f(m['paste_margin'])})" if m.get("paste_margin") else "")
    foot.write(name)

    solids = [box("black", -bw / 2, bw / 2, -bl / 2, bl / 2, .02 if kind == "leadless" else .08, h)]
    if can:                                      # the base, the can, and the dark field at the minus
        q, low = min(bw, bl) / 2 - .15, min(1.2, h * .2)
        away = [(q * .99 * math.cos(a), q * .99 * math.sin(a)) for a in (math.radians(-55 + 11 * i) for i in range(11))]
        solids = [plate("black", [(x, -y) for x, y in ways][::-1], .08, low), plate("steel", disc(q, 40), low - .01, h - .01), plate("black", away, h - .011, h)]
    for k, x, y, w, h_ in [] if L else [q for q in pads[:p["leads"]] if str(q[0]) not in odd]:
        x0, x1, y0, y1 = max(x - w / 2, -bw / 2), min(x + w / 2, bw / 2), max(y - h_ / 2, -bl / 2), min(y + h_ / 2, bl / 2)
        if x1 - x0 < .05 or y1 - y0 < .05:
            raise No(f"pad {k} lies outside the package")
        solids.append(box("tin", x0, x1, -y1, -y0, 0, .2))
    for k, side, along, span, width, ft in L or []:
        half, b, t = sum(span) / 4, sum(width) / 4, min(sum(ft) / 2, 1.2)
        edge = (bw if side in (0, 2) else bl) / 2
        if kind == "gull" and half - edge > .25:
            parts, bend, z = [], max(half - t, edge + .16), h * .5
            for a, c, z0, z1 in ((bend, half, 0, .15), (bend - .15, bend, 0, z), (edge - .01, bend - .149, z - .15, z)):
                parts.append((a, c, z0, z1))
        elif kind == "folded":
            z = h * .55
            parts = [(half - t, half, 0, .15), (half - .15, half, .149, z), (edge - .01, half - .149, z - .15, z)]
        else:
            parts = [(half - t, half + (.001 if kind == "leadless" else 0), 0, .2)]
        for a, c, z0, z1 in parts:
            (xa, ya), (xb, yb) = turn(side, a, along - b), turn(side, c, along + b)
            solids.append(box("tin", *sorted((xa, xb)), *sorted((-ya, -yb)), z0, z1))
    if ep:
        solids.append(box("tin", -ep[1] / 2, ep[1] / 2, -ep[0] / 2, ep[0] / 2, 0, .03))
    r = min(bw, bl) * .05
    if bar:
        x = math.copysign(bw / 2 - bw * .15, pads[bar - 1][1])
        solids.append(box("mark", x - bw * .05, x + bw * .05, -bl / 2 + .02, bl / 2 - .02, h, h + .01))
    if chip:                                     # its ends are metal all round, and it lies either way
        t = min(sum(p["foot_length"]) / 2 if p.get("foot_length") else bw * .2, bw * .4)
        col, top = {"R": ("dark", "mark"), "C": ("tan", "tanmark")}[chip]
        solids = [box(col, -bw / 2 + t, bw / 2 - t, -bl / 2 + .01, bl / 2 - .01, .02, h - .01)] + [box("tin", *sorted((k * bw / 2, k * (bw / 2 - t))), -bl / 2, bl / 2, 0, h) for k in (-1, 1)]
        make.save(name, what, solids + mark(top, 0, 0, h - .01, min(bl * .45, (bw - 2 * t) * .6)))
        return name
    if bar is None and not can:
        solids.append(plate("mark", [(x - bw / 2 + r * 3, y + bl / 2 - r * 3) for x, y in disc(r, 16)], h, h + .01))
    make.save(name, what, solids + mark("etch" if can else "mark", 0, 0, h - (.01 if can else 0), min(bw * .3, bl * .5, 3)))
    return name


def shaped(foot, k, x, y, o):
    """A pad that is no rectangle: a polygon, or a ring round a hole in the board (a microphone's sound port)."""
    if o.get("polygon"):
        return foot.polygon(k, o["polygon"], o["anchor"][2], o["anchor"][:2])
    (out, inn), arc = o["ring"], lambda r, a: (x + r * math.cos(a), y + r * math.sin(a))
    mid, w = (out + inn) / 4, (out - inn) / 2
    foot.shaped(k, x + mid, y, w, f"(gr_circle (center {f(-mid)} 0) (end 0 0) (width {f(w)}) (fill no))", '"F.Cu" "F.Mask"', round_=True)
    if o.get("hole"):
        foot.pad("", x, y, o["hole"], o["hole"], '"*.Cu" "*.Mask"', "circle", o["hole"], "np_thru_hole")
    out, inn, gap = o["paste"]                   # the paste in four parts, so that the gas gets out and none runs into the hole
    for q in range(4):
        ends = lambda d: (q * math.pi / 2 + math.asin(gap / d), (q + 1) * math.pi / 2 - math.asin(gap / d))
        (a0, a1), (b0, b1) = ends(out), ends(inn)
        pts = [arc(out / 2, a0 + (a1 - a0) * i / 12) for i in range(13)] + [arc(inn / 2, b1 - (b1 - b0) * i / 12) for i in range(13)]
        foot.polygon("", pts, .1, arc((out + inn) / 4, (q + .5) * math.pi / 2), layers='"F.Paste"', round_=True)


def radial(p, seen):
    """Leads in one row through the board, the body standing on them and off to one side; seen from above, the front is down.
    Pin 1 is the origin, as in the headers."""
    r, n, e = p["radial"], p["leads"], p["pitch"]
    if not r.get("lead_thickness"):
        raise No("how thick the leads are is not told, so no hole can be reckoned")
    lead = math.hypot(p["lead_width"][1], r["lead_thickness"])
    hole = math.ceil((lead + .2) * 10) / 10      # IPC-2222 level B: 0.2 over the largest lead
    pad = tall = round(hole + .6, 1)
    if r.get("hole") and r.get("pad"):           # the maker's own, told together: the pad's width along the row, then its length
        hole, (pad, tall) = r["hole"], r["pad"]
        if hole < p["lead_width"][1] + .1 or pad - hole < .2 or e - pad < .15:
            raise No("the maker's holes do not suit the leads or the pitch")
    elif e - pad < .5:                             # TO-92 at 1.27 mm: oval pads, longer across the row, 0.2 mm apart
        pad, tall = round(e - .2, 2), round(hole + .8, 1)
        if pad - hole < .2:
            raise No("the leads stand too close for pads of their own")
    bw, h, back, lens = sum(p["body_along"]) / 2, p["height_max"], r["back"], r.get("lens")
    name, front = title(p), r["depth"] - back
    key = (name, hole, pad, bw, h, json.dumps(r))
    if key in seen:
        return seen[key]
    while name in seen.values():
        name += "_2"
    seen[key] = name
    what = f"{p['name']}, {n} leads in a row at {f(e)} mm, body {f(bw)} x {f(r['depth'])} mm, holes {f(hole)} mm"
    foot, mid = Foot(name, what, "package " + p["name"].split()[0].lower(), "tht"), (n - 1) * e / 2
    x0, x1, low = mid - bw / 2, mid + bw / 2, front + (lens["r"] if lens else 0)
    foot.top, foot.low = -back - .5, low + .5
    X0, X1 = min(x0, -pad / 2) - .25, max(x1, (n - 1) * e + pad / 2) + .25
    foot.path("F.CrtYd", [(X0, -back - .25), (X1, -back - .25), (X1, low + .25), (X0, low + .25)], .05)
    bow = [(mid + lens["r"] * math.cos(a), front + lens["r"] * math.sin(a)) for a in (math.pi * i / 16 for i in range(17))] if lens else []
    foot.path("F.Fab", [(x0, -back), (x1, -back), (x1, front), *bow, (x0, front)], .1)
    foot.line("F.SilkS", (x0, front + .11), (mid - lens["r"] - .11 if lens else x1, front + .11), .12)
    if lens:
        foot.path("F.SilkS", [(mid + (lens["r"] + .11) * math.cos(a), front + .11 + lens["r"] * math.sin(a)) for a in (math.pi * i / 16 for i in range(17))], .12, close=False)
        foot.line("F.SilkS", (mid + lens["r"] + .11, front + .11), (x1, front + .11), .12)
    foot.line("F.SilkS", (x0, -back - .11), (x1, -back - .11), .12)
    foot.circle("F.SilkS", (-pad / 2 - .35, -back + .1), .1, .12, "yes")
    for k in range(n):
        foot.pad(k + 1, k * e, 0, pad, tall, '"*.Cu" "*.Mask"', "rect" if k == 0 else "circle" if pad == tall else "oval", hole, "thru_hole")
    foot.write(name)
    z = r.get("bottom", 0)
    solids = [box("black", x0, x1, -front, back, z, h)]
    if lens:                                     # a half cylinder with a dome on it, in slices
        half = lambda q: [(mid + q * math.cos(a), -front + .001 - q * math.sin(a)) for a in (math.pi * (16 - i) / 16 for i in range(17))]
        solids.append(plate("black", half(lens["r"]), z, lens["centre"]))
        for i in range(5):
            u = lens["r"] * i / 5
            solids.append(plate("black", half(math.sqrt(lens["r"] ** 2 - (u + lens["r"] / 10) ** 2)), lens["centre"] + u, lens["centre"] + u + lens["r"] / 5))
    b, t = p["lead_width"][1] / 2, r["lead_thickness"] / 2
    solids += [box("tin", k * e - b, k * e + b, -t, t, -3, z) for k in range(n)]
    make.save(name, what, solids + mark("mark", mid, (back - front) / 2, h, 1.5))
    return name


def strokes(foot, run, at):
    """Lines through the places left free, each at least 0.2 mm long."""
    start = last = None
    for v in run + [None]:
        if start is not None and (v is None or v - last > .051):
            if last - start >= .2:
                foot.line("F.SilkS", at(start), at(last), .12)
            start = None
        if v is not None:
            start = v if start is None else start
            last = v


# ---- the symbol ----------------------------------------------------------------------------------------------

GROUND = re.compile(r"^(BUCK_)?(A|D|P|S|R|E|EP|C|U|N|RF|EXT)?(GND|VSS)[A-Z0-9_]*$|^(GROUND|VEE|V-|VCC-|EP|EPAD|EXPOSED.*|PADDLE|THERMAL.*)$", re.I)
Q = {("NPN", "BEC"): "Q_NPN_BEC", ("PNP", "BEC"): "Q_PNP_BEC", ("N", "GSD"): "Q_NMOS_GSD", ("P", "GSD"): "Q_PMOS_GSD"}


def transistor(r, shapes):
    """A transistor's own shape, its pins numbered as the datasheet has them."""
    if len(r["pins"]) != 3:
        return None
    first = {p["name"].strip().upper()[:1]: p["num"] for p in r["pins"]}
    d = r["description"].upper()
    kind = "NPN" if "NPN" in d else "PNP" if "PNP" in d else "N" if re.search(r"\bN-?CH", d) else "P" if re.search(r"\bP-?CH", d) else None
    for (k, order), shape in Q.items():
        if k == kind and set(first) == set(order):
            body = shapes[shape]
            return re.sub(r'\(number "([123])"', lambda m: f'(number "{first[order[int(m[1]) - 1]]}"', body).replace(shape, "@@")
    return None


def cathode(r):
    """The lead a two-lead diode's cathode is on, 0 when it works both ways, None when the part is no such diode."""
    if len(r["pins"]) != 2 or r["package"]["leads"] != 2 or not (r.get("group") or "").startswith("Diodes"):
        return None
    if "bidirectional" in r["description"].lower() and all(agree.unnamed({**p, "name": re.sub(r"(?i)^pin ?(?=\d)", "", p["name"])}) for p in r["pins"]):
        return 0                                 # the maker names neither end
    n = {re.sub(r"\d", "", p["name"].strip().upper()): int(p["num"]) for p in r["pins"]}
    n = {agree.SAME.get(k, k): v for k, v in n.items()}
    return 0 if set(n) == {"A"} else n["K"] if set(n) == {"A", "K"} else None


def diode(r, shapes):
    """A diode's own shape, or a pair's in three leads, its pins numbered as the datasheet has them."""
    if not (r.get("group") or "").startswith("Diodes"):
        return None
    d, k = r["description"].lower(), cathode(r)
    if k is not None:
        shape = "D_TVS" if k == 0 else "D_Schottky" if "schottky" in d else "D_Zener" if re.search(r"zener|transient|tvs|esd", d) else "D"
        body = shapes[shape]
        if k == 2:                               # the shape has its cathode on 1
            body = re.sub(r'\(number "([12])"', lambda m: f'(number "{3 - int(m[1])}"', body)
    else:
        n = {p["num"]: agree.names(p["name"]) for p in r["pins"]}
        if set(n) != {"1", "2", "3"}:
            return None
        first = lambda q: {x.rstrip("0123456789") for x in n[q]}
        if "series" in d and first("1") == {"A"} and first("2") == {"K"} and {"A", "K"} <= first("3"):
            shape, body = "BAV99", shapes["BAV99"]
            if "schottky" in d:
                for x in ("-1.524", "3.556"):
                    v = float(x)
                    body = body.replace(f"(xy {x} 1.27) (xy {x} -1.27)", f"(xy {f(v + .508)} 0.762) (xy {f(v + .508)} 1.27) (xy {x} 1.27) (xy {x} -1.27) (xy {f(v - .508)} -1.27) (xy {f(v - .508)} -0.762)")
        elif re.search(r"bidirectional|both directions", d) and re.search(r"tvs|esd|transient|suppress|protect", d):
            shape, body = "NUP2105L", shapes["NUP2105L"]
        else:
            return None
    body = re.sub(r'(\(property "Description" ")[^"]*', lambda m: m[1] + r["description"].replace('"', "'"), body)
    return re.sub(rf'(\(symbol |"Value" )"{shape}(_\d_\d)?"', lambda m: f'{m[1]}"@@{m[2] or ""}"', body)


def passive(r):
    """R, C or L for a resistor, a capacitor or a coil on two ends, else None."""
    if not (r.get("group") or "").startswith("Passive") or len(r["pins"]) != 2 or r["package"]["leads"] != 2:
        return None
    d = r["description"].lower()
    return next((k for k, w in (("R", r"\bresistor\b"), ("C", r"\bcapacitor\b"), ("L", r"\binductor\b")) if re.search(w, d)), None)


def poles(r):
    """A capacitor that has a plus and a minus; its plus must be on pin 1, as the shape and the footprint have it."""
    if passive(r) != "C":
        return False
    n = {str(p["num"]): p["name"].strip().replace("\u2212", "-").replace("\u2013", "-") for p in r["pins"]}
    if n == {"1": "+", "2": "-"}:
        return True
    if set(n.values()) & {"+", "-"} or re.search(r"electrolytic|tantalum|polymer|polari[sz]ed", r["description"].lower()) and "unpolari" not in r["description"].lower().replace("non-", "un").replace("bi-", "un"):
        raise No("a polarised capacitor whose plus is not told to be on pin 1")
    return False


def plain(r, shapes):
    """The shape every resistor, capacitor and coil has."""
    k = passive(r)
    if not k:
        return None
    k = "C_Polarized" if k == "C" and poles(r) else k
    body = re.sub(r'(\(property "Description" ")[^"]*', lambda m: m[1] + r["description"].replace('"', "'"), shapes[k])
    return re.sub(rf'(\(symbol |"Value" )"{k}(_\d_\d)?"', lambda m: f'{m[1]}"@@{m[2] or ""}"', body)


def wired(r):
    """A common mode choke or a push button on four pins, whose numbers alone do not tell which are joined: `coils` are the two
    windings, `contacts` the pins of either side of the contact, as the datasheet's circuit has them."""
    coils, contacts = r.get("coils"), r.get("contacts")
    if not (coils or contacts):
        return None
    if sorted(n for two in coils or contacts for n in two) != sorted(p["num"] for p in r["pins"]) or [len(two) for two in coils or contacts] != [2, 2]:
        raise ValueError("the windings or contacts are not the pins")
    line = lambda *pts, w=.2032: f'\t\t\t(polyline (pts {" ".join(f"(xy {f(x)} {f(y)})" for x, y in pts)}) (stroke (width {w}) (type default)) (fill (type none)))'
    if coils:
        at = {n: (x, y) for (a, b), y in zip(coils, (2.54, -2.54)) for n, x in ((a, -5.08), (b, 5.08))}
        body = [line((-2.54, y), (2.54, y), w=.254) for y in (.381, -.381)]
        for y, up in ((2.54, -1), (-2.54, 1)):       # four turns of each winding, towards the core
            body += [f"\t\t\t(arc (start {f(x)} {f(y)}) (mid {f(x + .635)} {f(y + up * .635)}) (end {f(x + 1.27)} {f(y)}) (stroke (width 0.2032) (type default)) (fill (type none)))" for x in (-2.54, -1.27, 0, 1.27)]
    else:
        at = {n: (x, y) for two, x in zip(contacts, (-5.08, 5.08)) for n, y in zip(two, (2.54, -2.54))}
        body = [line((x, 2.54), (x, -2.54)) for x in (-2.54, 2.54)] + [line((x, 0), (x / 2.54 * 1.778, 0)) for x in (-2.54, 2.54)]
        body += [f"\t\t\t(circle (center {x} 0) (radius 0.254) (stroke (width 0.2032) (type default)) (fill (type none)))" for x in (-1.524, 1.524)]
        body += [line((-1.778, 1.016), (1.778, 1.016)), line((0, 1.016), (0, 2.286))]
    eff = "(effects (font (size 1.27 1.27)))"
    pins = [f'\t\t\t(pin passive line (at {f(x)} {f(y)} {0 if x < 0 else 180}) (length 2.54) (name "{p["name"]}" {eff}) (number "{p["num"]}" {eff}))' for p in r["pins"] for x, y in [at[p["num"]]]]
    prop = lambda k, v, y, hide="": f'\t\t(property "{k}" "{v}" (at 0 {f(y)} 0){hide} {eff})'
    said = r["description"].replace("\\", "").replace('"', "'")
    return "\n".join(['(symbol "@@"', "\t\t(pin_names (offset 0) (hide yes))", "\t\t(exclude_from_sim no)", "\t\t(in_bom yes)", "\t\t(on_board yes)",
                      prop("Reference", reference(r), 5.08), prop("Value", "@@", -5.08), prop("Footprint", "", 0, " (hide yes)"), prop("Datasheet", "", 0, " (hide yes)"), prop("Description", said, 0, " (hide yes)"),
                      '\t\t(symbol "@@_0_1"', *body, "\t\t)", '\t\t(symbol "@@_1_1"', *pins, "\t\t)", "\t\t(embedded_fonts no)", "\t)"])


MANY = 100                                       # a part on more balls or pads than this is drawn in units: one box would not fit a sheet


def reference(r):
    """The letter a part of this kind goes by."""
    g, d = r.get("group") or "", r["description"].lower()
    if g.startswith("Diodes"):
        return "D"
    if g.startswith("Switches"):
        return "SW" if re.search(r"switch|push ?button|\btact", d) and not re.search(r"connector|receptacle|socket|header|jack|plug|terminal block", d) else "J"
    if g.startswith("Passive"):
        return next((k for k, w in (("L", "inductor|coil"), ("R", "resistor"), ("C", "capacitor"), ("FL", "choke|filter"), ("LS", "buzzer|speaker|sounder"), ("BT", "battery"), ("F", "fuse")) if re.search(w, d)), "U")
    return "Y" if re.search(r"\bcrystal\b", d) and g == "Circuits" and "oscillator" not in d else "U"


def split(pins):
    """The units of a large part: its signals by the first word of their names, about 60 to a unit, and the supplies last."""
    supply = [p for p in pins if p["type"] in ("power_in", "power_out") or p.get("ep")]
    number = lambda n: [(isinstance(x, str), x) for x in (int(x) if x.isdigit() else x for x in re.split(r"(\d+)", n) if x)]
    families = {}
    for p in sorted((p for p in pins if p not in supply), key=lambda p: number(p["name"])):
        families.setdefault(re.match(r"[^A-Za-z]*[A-Za-z]*", p["name"])[0].upper(), []).append(p)
    units = [[]]
    for fam in families.values():
        if units[-1] and len(units[-1]) + len(fam) > 60:
            units.append([])
        for p in fam:
            if len(units[-1]) == 60:
                units.append([])
            units[-1].append(p)
    return [u for u in [*units, supply] if u]


def symbol(r, shapes):
    """A KiCad symbol named @@: inputs left, outputs right, supplies on top, grounds at the bottom."""
    own = transistor(r, shapes) or diode(r, shapes) or plain(r, shapes) or wired(r)
    if own:
        return own
    if len(r["pins"]) <= MANY or r["package"].get("lead_form") not in ("ball", "placed"):
        return boxed(r, [r["pins"]])
    return boxed(r, split(r["pins"]))


def boxed(r, units):
    """The box, or a box for each unit."""
    text = lambda s: s.replace("\\", "").replace('"', "'")
    w = lambda v: f(round(v, 3))
    drawn = [unit(ps, text) for ps in units]
    if len(units) > 1:                           # all units hang from the same height: the texts have one place for every unit
        drawn = [unit(ps, text, max(d[1] for d in drawn)) for ps in units]
    X, y_top, y_low, side, _ = drawn[0]
    at, low = (min(side, X), y_low - 1.27) if len(units) == 1 else (max(d[3] for d in drawn), y_top + 3.81)
    prop = lambda k, v, x, y, hide="", just="": f'\t\t(property "{k}" "{text(v)}" (at {w(x)} {w(y)} 0){hide} (effects (font (size 1.27 1.27)){just}))'
    rect = lambda X, y_top, y_low: f"\t\t\t(rectangle (start {w(-X)} {w(y_top)}) (end {w(X)} {w(y_low)}) (stroke (width 0.254) (type default)) (fill (type background)))"
    out = ['(symbol "@@"', "\t\t(exclude_from_sim no)", "\t\t(in_bom yes)", "\t\t(on_board yes)",
           prop("Reference", reference(r), at, y_top + 1.27, just=" (justify left)"), prop("Value", "@@", at, low, just=" (justify left)"),
           prop("Footprint", "", 0, 0, " (hide yes)"), prop("Datasheet", "", 0, 0, " (hide yes)"), prop("Description", r["description"], 0, 0, " (hide yes)")]
    if len(units) == 1:
        out += ['\t\t(symbol "@@_0_1"', rect(X, y_top, y_low), "\t\t)", '\t\t(symbol "@@_1_1"', *drawn[0][4], "\t\t)"]
    else:
        for k, (X, y_top, y_low, _, pins) in enumerate(drawn, 1):
            out += [f'\t\t(symbol "@@_{k}_1"', rect(X, y_top, y_low), *pins, "\t\t)"]
    return "\n".join([*out, "\t\t(embedded_fonts no)", "\t)"])


def unit(pins, text, hang=None):
    """One box with its pins: (half its width, top, bottom, where the texts go, the pins)."""
    G = 2.54
    long = 2 * G if any(re.match(r"[A-Z]+\d", p["num"]) and len(p["num"]) > 2 for p in pins) else G      # room for a ball's number
    groups = {"top": [], "bottom": [], "left": [], "right": [], "any": []}
    for p in pins:
        n, t = p["name"], p["type"]
        if t == "power_in" and GROUND.match(n) or p.get("ep") and t in ("power_in", "passive"):
            groups["bottom"].append(p)
        elif p["num"] in ("SH", "MP"):
            groups["bottom"].append(p)
        elif t == "power_in":
            groups["top"].append(p)
        else:
            groups["left" if t == "input" else "right" if t in ("output", "power_out", "open_collector", "open_emitter", "tri_state") else "any"].append(p)
    # What may go either way fills the sides evenly, whole runs of pins kept together in the order of their names.
    number = lambda p: [int(x) if x.isdigit() else x for x in re.split(r"(\d+)", p["name"]) if x]
    loose = sorted(groups["any"], key=lambda p: [(isinstance(x, str), x) for x in number(p)] if len(groups["any"]) > 8 else 0)
    room = max(0, (len(loose) + len(groups["right"]) - len(groups["left"]) + 1) // 2)
    groups["left"] += loose[:room]
    groups["right"] += loose[room:]
    # Pins of the same net on top of each other: the first is seen, the rest lie hidden under it.
    stack = lambda ps: list({p["name"]: [q for q in ps if q["name"] == p["name"]] for p in ps}.values())
    top, bottom = stack(groups["top"]), stack(groups["bottom"])
    left, right = groups["left"], groups["right"]
    wide = lambda ps: max([len(p["name"]) for p in ps] or [0]) * 1.1
    tall = lambda st: max([len(s[0]["name"]) for s in st] or [0]) * 1.1
    up = lambda v: math.ceil(v / G) * G
    X = max(up((wide(left) + wide(right) + 3.5) / 2), up((max(len(top), len(bottom)) * G) / 2 + 1.3), 2 * G)
    rows = max(len(left), len(right), 1)
    above, below = up(tall(top)) if top else 0, up(tall(bottom)) if bottom else 0
    if (left or right) and X > wide(left) + max(len(top), len(bottom)) * G / 2 + 2 and X > wide(right) + max(len(top), len(bottom)) * G / 2 + 2:
        above = below = 0                        # the names from above fit between the side ones
    H = up((rows + 1) * G + above + below)
    y_top = math.ceil(H / 2 / G) * G if hang is None else hang
    y_low = y_top - H
    out, w = [], (lambda v: f(round(v, 3)))
    eff = "(effects (font (size 1.27 1.27)))"

    def pin(p, x, y, a, hide=False):
        kind = "passive" if hide else p["type"]
        out.append(f'\t\t\t(pin {kind} line (at {w(x)} {w(y)} {a}) (length {long}){" (hide yes)" if hide else ""} (name "{text(p["name"])}" {eff}) (number "{p["num"]}" {eff}))')

    for ps, x, a in ((left, -X - long, 0), (right, X + long, 180)):
        for k, p in enumerate(ps):
            pin(p, x, y_top - above - (k + 1) * G, a)
    for st, y, a in ((top, y_top + long, 270), (bottom, y_low - long, 90)):
        for k, same in enumerate(st):
            x = (k - (len(st) - 1) // 2) * G
            for i, p in enumerate(same):
                pin(p, x, y, a, i > 0)
    side = (max(len(top), len(bottom)) // 2 + 1) * G
    return X, y_top, y_low, side, out


# ---- all of them ---------------------------------------------------------------------------------------------

def main(readings, out, shapes):
    """Draw every reading there is; returns the parts. `shapes` holds SourceCraft's own transistor symbols by name."""
    make.HERE, keep = out, make.HERE
    for d in ("sourcecraft.pretty", "sourcecraft.3dshapes"):
        os.makedirs(f"{out}/{d}", exist_ok=True)
    parts, seen, no = [], {}, []
    for path in sorted(glob.glob(f"{readings}/*.json")):
        r = json.load(open(path))
        r["maker"] = MAKERS.get(r["maker"], r["maker"])
        for p in r["pins"]:                      # the exposed pad goes by the number after the last lead's, as is the custom
            p["ep"] = p["num"] == "EP"
            p["num"] = str(r["package"]["leads"] + 1) if p["ep"] else p["num"]
        called = short(r["mpn"])
        pid = re.sub(r"[^A-Za-z0-9_.+-]+", "-", called).strip("-")
        try:
            way = r["package"].get("lead_form")
            if way == "ball":
                fp = placed.grid(r["package"], seen, r.get("land_pattern") or {}, No, strokes)
            elif way == "placed":
                fp = placed.mapped(r, seen, No, strokes)
            elif way in ("can", "axial"):
                fp = placed.wires(r, "CP" if poles(r) else passive(r) or ("D" if cathode(r) == 1 else "SW" if re.match(r"reed switch", r["description"], re.I) else None), seen, No)
            else:
                can = bool(re.match(r"SMD can\b", r["package"]["name"])) and poles(r)
                slab = poles(r) and not can      # a moulded tantalum: a bar at the plus, as its maker prints one
                chip = passive(r) if passive(r) in ("R", "C") and form(r["package"]) == "leadless" and not slab else None
                fp = footprint({**r["package"], "name": "CP " + r["package"]["name"]} if slab else r["package"], f"{out}/sourcecraft.pretty", f"{out}/sourcecraft.3dshapes", seen, r.get("land_pattern"), 1 if slab else cathode(r), chip, can)
            sym = symbol(r, shapes)
        except No as e:
            no.append(f"{pid}: {e}")
            continue
        s = r["datasheet"]
        source = {"part": pid, "maker": r["maker"], "url": s["url"], "revision": s["revision"], "pins_page": r["pin_page"], "package_page": r["package_page"], "reads": 2}
        source.update({k: s[k] for k in ("fetched", "sha256") if s.get(k)}, **({"checked": s["fetched"]} if s.get("fetched") else {}))
        if r.get("package_url"):
            source["package_url"] = r["package_url"]
        source.update({k: r[k] for k in ("note", "pins_url", "pins_doc") if r.get(k)})
        parts.append({"id": pid, "title": f"{called}: {r['description']}", "group": r.get("group") or "Circuits", "words": f"{r['maker']} {r['package']['name']}".lower(),
                      "footprint": fp, "symbol": sym.replace("@@", pid).replace('(property "Footprint" ""', f'(property "Footprint" "sourcecraft:{fp}"', 1), "source": source, "reading": r})
    make.HERE = keep
    with open(f"{out}/parts.json", "w") as o:
        json.dump(parts, o, indent=1, ensure_ascii=False)
    return parts, no


if __name__ == "__main__":
    import load
    import subprocess
    import tempfile
    t = tempfile.mkdtemp()
    subprocess.run([os.environ.get("SOURCECRAFT", "sourcecraft"), "cad", "library", t], check=True, stdout=subprocess.DEVNULL)
    done, refused = main(sys.argv[1], sys.argv[2], load.blocks(open(f"{t}/sourcecraft.kicad_sym").read()))
    print("\n".join(refused))
    print(f"{len(done)} parts drawn, {len(refused)} refused")
