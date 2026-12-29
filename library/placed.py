"""Packages that have no rows of leads: balls in a grid, and parts whose pads the maker places one by one on the board
(connectors, switches, holders, modules, coils). Used by draw.py; what the two readings must have alike is in agree.py.

A grid package (`lead_form` "ball") has `package.grid`: {"rows": ["A", "B", ...], "cols": ["1", "2", ...], "pitch": [x, y],
"ball": [min, max], "offset": [x, y] or null, "at": {"A1": [x, y]} or null}, seen from above with A1 at the upper left. The pads are
the maker's `ball_land`, or by IPC-7351B from the ball: 25 % less than a ball of 0.55 mm or more, 20 % less than a smaller one.
With `exposed_pad` [along, across] the package is an aQFN: "ball" is then the diameter of its flat round terminals, whose pads are
as large as they are when the maker gives none, "at" has the exposed pad's middle as "EP", and "sizes" {"A1": d} those of another size.

A part placed pad by pad (`lead_form` "placed") has `board_map`: {"page", "pads": [{"pins": ["A1", "B12"], "kind": "smd" | "tht" |
"hole", "layer": "front" | "back", "at": [x, y], "size": [w, h], "shape": "rect" | "oval" | "round", "drill": d or [w, h]}],
"body": [x0, y0, x1, y1], "edge": y or null, "mating": "front" | "top" | "none", "opening": ..., "tail", "colour"}, seen from above, y
down, the mating face towards +y. A round metal can (TO-39) has "can" too: {"at": [x, y] (its middle), "d": diameter, "tab":
[x0, y0, x1, y1] (the lug that tells which way round it goes), "window": diameter or null}; "body" then takes in both.
A module has more: "keepouts": [[x0, y0, x1, y1], ...] where the maker wants no copper on any layer (an antenna), and a pad's "paste":
[w, h] for a stencil opening of another size than the pad, or false for none. "blocks": [[colour, x0, y0, x1, y1, z0, z1], ...] are the
boxes its model is built of in place of the one plain box, measured from the middle of all the pads; they are for the eye only.

A can standing on two leads (`lead_form` "can") and a part with a wire at each end (`lead_form` "axial") have `package.round`:
{"d": [nominal, greatest], "length" (axial: the greatest), "lead": the wire's diameter, "hole": the maker's or null, "snap": true
for snap-in terminals, "lead" being their greatest width}. Pin 1 of a polarised capacitor is its plus.
A round lamp (a 3 or 5 mm LED) is a can with a "dome": {"d": the lens's diameter, "flange": the flange's height, "bottom": the flange's
underside above the board}; "d" is then the flange's. Pin 1 is the cathode, and the outline is flat on that side whether or not the
flange is: a lamp without the flat tells its cathode by the shorter lead alone.
"""
import json
import math
import re
import unicodedata

import agree
import make
from make import Foot, f
from step import box, disc, mark, plate

LEAST = .1                                       # copper to copper where the maker has set the pads
COLOURS = {"black": "black", "white": "white", "metal": "steel", "beige": "tan", "blue": "black", "green": "green"}


def plain(s):
    """Letters without their marks, for a file's name: Würth is Wurth."""
    return "".join(c for c in unicodedata.normalize("NFKD", s) if not unicodedata.combining(c))


def short(mpn):
    """The part's number without what a maker prints after a space; a module's name is whole, for the first word is its chip's,
    and so is one that begins with a word without a digit, the maker's own."""
    return mpn if re.search(r"\bmodule\b", mpn, re.I) or not re.search(r"\d", mpn.split(" ")[0]) else mpn.split(" ")[0]


def ball_land(d):
    """IPC-7351B, collapsing balls: the land for a ball of nominal diameter d, on a 0.05 mm grid."""
    return max(.1, round(d * (.75 if d >= .55 else .8) * 20 + 1e-6) / 20)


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


def named(name, seen, key):
    base, n = name, 1
    while name in seen.values():
        n += 1
        name = f"{base}_{n}"
    seen[key] = name
    return name


def grid(p, seen, m, No, strokes):
    """The footprint and the model of a package on balls."""
    for k in ("body_along", "body_across", "height_max"):
        if not p.get(k):
            raise No(f"{k} is not told")
    g, at, ep = p["grid"], dict(p["balls"]), p.get("exposed_pad")
    if bool(ep) != ("EP" in at):
        raise No("an exposed pad without its place, or a place without a pad")
    mid = at.pop("EP", None)
    ball, e = sum(g["ball"]) / 2, min(v for v in g["pitch"] if v)
    d = m.get("ball_land") or (ball if ep else ball_land(ball))
    size = lambda k: (g.get("sizes") or {}).get(k, d)
    if len({(round(x, 3), round(y, 3)) for x, y in at.values()}) != len(at):
        raise No("two balls in one place")
    near = min((math.dist(at[a], at[b]) - (size(a) + size(b)) / 2 for i, a in enumerate(at) for b in list(at)[i + 1:]), default=9)
    if near < LEAST - .001:
        raise No(f"pads of {f(d)} mm would be {near:.2f} mm apart")
    if ep:
        near = min(math.hypot(*(max(abs(v[i] - mid[i]) - ep[1 - i] / 2, 0) for i in (0, 1))) - size(k) / 2 for k, v in at.items())
        if near < LEAST - .001:
            raise No(f"the exposed pad would be {near:.2f} mm from a terminal")
    if ball > e:
        raise No(f"balls of {f(ball)} mm do not fit at {f(e)} mm")
    bw, bl, h = sum(p["body_across"]) / 2, sum(p["body_along"]) / 2, p["height_max"]
    X, Y = (max(abs(q[i]) for q in at.values()) for i in (0, 1))
    if X + ball / 2 > bw / 2 + .05 or Y + ball / 2 > bl / 2 + .05:
        raise No("the balls reach outside the body: the grid or the body is read wrong")
    more = ""
    if m.get("mask_opening"):
        more += f" (solder_mask_margin {f((m['mask_opening'] - d) / 2)})"
    if m.get("paste"):
        more += f" (solder_paste_margin {f((m['paste'] - d) / 2)})"
    key = ("ball", tuple(sorted((k, round(x, 3), round(y, 3)) for k, (x, y) in at.items())), round(d, 3), more, round(bw, 1), round(bl, 1), round(h, 1), *([json.dumps([ep, mid, g.get("sizes")])] if ep else []))
    if key in seen:
        return seen[key]
    base = "AQFN" if ep else re.sub(r"[^A-Z]", "", (re.search(r"[A-Z]*(BGA|CSP|WLP)\w*", p["name"].upper()) or ["BGA"])[0]) or "BGA"
    pitch = f(e) if len(set(g["pitch"])) == 1 else "x".join(f(v) for v in g["pitch"])
    if ep:                                       # its pitch is that along a row, not the step of the grid its two rows share
        pitch = f(round(min(math.dist(a, b) for i, a in enumerate(at.values()) for b in list(at.values())[i + 1:] if a[0] == b[0] or a[1] == b[1]), 3))
    name = named(f"{base}-{len(at)}_{f(round(bw, 2))}x{f(round(bl, 2))}mm_P{pitch}mm_EP{f(ep[1])}x{f(ep[0])}mm" if ep else f"{base}-{len(at)}_{f(round(bw, 2))}x{f(round(bl, 2))}mm_Layout{len(g['cols'])}x{len(g['rows'])}_P{pitch}mm", seen, key)
    what = f"{p['name']}, {len(at)} balls at {pitch} mm, body {f(round(bw, 2))} x {f(round(bl, 2))} mm, pads {f(d)} mm " + ("as in the maker's land pattern" if m.get("ball_land") else f"by IPC-7351B for balls of {f(round(ball, 2))} mm")
    if ep:
        what = f"{p['name']}, {len(at)} flat round terminals at {pitch} mm in two rows, body {f(round(bw, 2))} x {f(round(bl, 2))} mm, pads {f(d)} mm " + ("as in the maker's land pattern" if m.get("ball_land") else "as large as the terminals")
    foot, room = Foot(name, what, "package aqfn" if ep else "package bga"), .25 if ep else 1 if e >= .5 else .5
    foot.yard(bw / 2 + room, bl / 2 + room)      # room to lift the part off again
    cut = min(1, bw / 4, bl / 4)
    foot.path("F.Fab", [(-bw / 2 + cut, -bl / 2), (bw / 2, -bl / 2), (bw / 2, bl / 2), (-bw / 2, bl / 2), (-bw / 2, -bl / 2 + cut)], .1)
    sx, sy, c = bw / 2 + .11, bl / 2 + .11, min(bw, bl) / 5
    for x in (-1, 1):
        for y in (-1, 1):
            foot.path("F.SilkS", [(x * sx, y * (sy - c)), (x * sx, y * sy), (x * (sx - c), y * sy)], .12, close=False)
    foot.circle("F.SilkS", (-sx - .25, -sy - .25), .1, .12, "yes")
    for k, (x, y) in at.items():
        foot.pad(k, x, y, size(k), size(k), shape="circle", more=more.strip())
    if ep:
        foot.pad(p["leads"] + 1, *mid, ep[1], ep[0], '"F.Cu" "F.Mask"', "rect", more="(property pad_prop_heatsink) (zone_connect 2)")
        nx, ny, pw, ph = windows(ep, "leadless")
        for i in range(nx):
            for j in range(ny):
                foot.pad("", mid[0] + (i - (nx - 1) / 2) * ep[1] / nx, mid[1] + (j - (ny - 1) / 2) * ep[0] / ny, pw, ph, '"F.Paste"', radius=.05)
    foot.write(name)
    low = .02 if ep else min(ball * .75, h * .4)
    solids = [box("black", -bw / 2, bw / 2, -bl / 2, bl / 2, low, h)]
    if ep:
        solids.append(box("tin", mid[0] - ep[1] / 2, mid[0] + ep[1] / 2, -mid[1] - ep[0] / 2, -mid[1] + ep[0] / 2, 0, .03))
    for k, (x, y) in at.items():                 # of a large field only the outer rows: the rest is never seen
        if len(at) <= 120 or X - abs(x) < 1.5 * e or Y - abs(y) < 1.5 * e:
            solids.append(plate("tin", [(x + a, b - y) for a, b in disc((g.get("sizes") or {}).get(k, ball) / 2, 16 if ep else 8)], 0, low + .01))
    r = min(bw, bl) * .03
    solids.append(plate("mark", [(x - bw / 2 + r * 3, y + bl / 2 - r * 3) for x, y in disc(r, 16)], h, h + .01))
    make.save(name, what, solids + mark("mark", 0, 0, h, min(bw * .3, bl * .5, 3)))
    return name


def wires(r, kind, seen, No):
    """A can on two leads, or a body lying between its two wires. `kind` is R, C or L, "CP" for a polarised capacitor, "D" for a
    diode with its cathode on pin 1. Pin 1 is the origin, pin 2 to the right of it."""
    p, o, can = r["package"], r["package"]["round"], r["package"]["lead_form"] == "can"
    if not kind:
        raise No("neither a resistor, a capacitor, a coil nor a diode: how it is drawn is not known")
    d, most, lead, h = *o["d"], o["lead"], p["height_max"]
    dome = o.get("dome") if can else None
    if dome and kind != "D":
        raise No("a lamp whose cathode is not on pin 1")
    hole = o.get("hole")
    if not hole and o.get("snap"):
        raise No("the maker's hole for the snap-in terminals is not told")
    ours = not hole
    hole = hole or math.ceil((lead + .25) * 10 - 1e-6) / 10      # 0.2 over the wire and its tolerance, IPC-2222 level B
    if hole < lead + .1 and not o.get("snap"):
        raise No(f"a hole of {f(hole)} mm is too tight for a wire of {f(lead)} mm")
    e = p.get("pitch")
    bent = not can and not e
    if bent:                                     # room to bend the wire: straight for 0.8 mm at least (3 mm from glass that seals a contact), then a radius of 1.5 wires
        e = math.ceil((o["length"] + 2 * (max(3 if kind == "SW" else .8, lead) + 1.5 * lead)) / 2.54 - 1e-6) * 2.54
    if not can and e < o["length"] + 2 * lead:
        raise No("the holes stand closer than the body lets the wires be bent")
    pad = round(hole + (2 if o.get("snap") else .8), 2)
    if e - pad < .5:
        pad = round(hole + .6, 2)
    if e - pad < .3 or can and e > most:
        raise No(f"holes at {f(e)} mm do not suit a can of {f(d)} mm and pads of {f(pad)} mm")
    key = ("wires", kind, can, bool(o.get("snap")), d, most, h, lead, hole, e, o.get("length"), *([json.dumps(dome, sort_keys=True)] if dome else []))
    if key in seen:
        return seen[key]
    n, mid = (lambda v: f(round(v, 2))), e / 2
    if dome:
        name = named(f"LED_Round_D{n(dome['d'])}mm_H{n(h)}mm_P{n(e)}mm", seen, key)
        what = f"Round LED, lens {n(dome['d'])} mm, flange {n(d)} mm (at most {n(most)}), {n(h)} mm high, leads at {n(e)} mm, cathode on pin 1 at the flat side"
    elif can:
        name = named(f"{kind}_{'SnapIn' if o.get('snap') else 'Radial'}_D{n(d)}mm_H{n(h)}mm_P{n(e)}mm", seen, key)
        what = f"{'Polarised capacitor, plus on pin 1' if kind == 'CP' else 'Round part'}, {'snap-in' if o.get('snap') else 'radial'} can {n(d)} mm (at most {n(most)}), {n(h)} mm high, leads {n(lead)} mm at {n(e)} mm"
    else:
        name = named(f"{kind}_Axial_D{n(d)}mm_L{n(o['length'])}mm_P{n(e)}mm", seen, key)
        what = f"Axial part lying down, body {n(d)} x {n(o['length'])} mm, wires {n(lead)} mm" + (", bent 3 mm from the glass or farther, on a 2.54 mm grid" if bent and kind == "SW" else ", bent as short as the wire allows on a 2.54 mm grid" if bent else f", holes at {n(e)} mm as the maker has them")
    what += f", holes {n(hole)} mm" + ("" if ours else " as in the maker's drawing")
    foot, R = Foot(name, what, ("capacitor electrolytic radial" if kind == "CP" else "axial" if not can else "led" if dome else "radial"), "tht"), most / 2
    up = lambda v: math.ceil(v * 100 - 1e-6) / 100
    if can:
        wide = max(R, math.hypot(mid + pad / 2, pad / 2) if kind in ("CP", "D") else mid + pad / 2)      # on a small body the pads reach out farther
        foot.circle("F.CrtYd", (mid, 0), up(wide + .25), .05)
        if dome:                                 # flat on the cathode's side, as far out as the lens reaches
            for layer, q, x, w in (("F.Fab", d / 2, dome["d"] / 2, .1), ("F.SilkS", R + .11, dome["d"] / 2 + .11, .12)):
                a = math.acos(x / q)
                edge = [(mid - q * math.cos(t), q * math.sin(t)) for t in (a + (2 * math.pi - 2 * a) * i / 72 for i in range(73))]
                cuts = max(1, round(2 * q * math.sin(a) / .1))
                edge += [(edge[-1][0], edge[-1][1] + (edge[0][1] - edge[-1][1]) * i / cuts) for i in range(1, cuts)]
                clear = lambda u: layer == "F.Fab" or max(abs(u[0]), abs(u[1])) > pad / 2 + .16 and math.hypot(u[0] - e, u[1]) > pad / 2 + .16
                for u, v in zip(edge, edge[1:] + edge[:1]):
                    if clear(u) and clear(v):
                        foot.line(layer, u, v, w)
        else:
            foot.circle("F.Fab", (mid, 0), d / 2, .1)
            foot.circle("F.SilkS", (mid, 0), R + .11, .12)
        foot.top, foot.low = -up(wide + .25), up(wide + .25)
        if kind == "CP":                         # a plus outside, where the can does not hide it, and one on the drawing
            a, s = (R + 1.0) * math.cos(math.pi / 4), .4
            for layer, x, y, w in (("F.SilkS", mid - a, -a, .12), ("F.Fab", mid - d * .3, -d * .22, .1)):
                foot.line(layer, (x - s, y), (x + s, y), w)
                foot.line(layer, (x, y - s), (x, y + s), w)
    else:
        l = o["length"] / 2
        x, y = up(mid + pad / 2 + .25), up(max(R, pad / 2) + .25)
        foot.path("F.CrtYd", [(mid - x, -y), (mid + x, -y), (mid + x, y), (mid - x, y)], .05)
        foot.top, foot.low = -y, y
        foot.path("F.Fab", [(mid - l, -d / 2), (mid + l, -d / 2), (mid + l, d / 2), (mid - l, d / 2)], .1)
        foot.path("F.SilkS", [(mid - l - .11, -R - .11), (mid + l + .11, -R - .11), (mid + l + .11, R + .11), (mid - l - .11, R + .11)], .12)
        for s in (-1, 1):
            a, b = mid - l - .11, pad / 2 + .2
            foot.line("F.Fab", (mid + s * l, 0), (mid + s * mid, 0), .1)
            if a - b > .1:
                foot.line("F.SilkS", (mid + s * (mid - b), 0), (mid + s * (mid - a), 0), .12)
        if kind == "D":
            for layer, w in (("F.SilkS", .12), ("F.Fab", .1)):
                foot.line(layer, (mid - l * .6, -R), (mid - l * .6, R), w)
    for k, x in ((1, 0), (2, e)):
        foot.pad(k, x, 0, pad, pad, '"*.Cu" "*.Mask"', "rect" if k == 1 and kind in ("CP", "D") else "circle", hole, "thru_hole")
    foot.write(name)

    about = lambda x, y, q, k=32: [(x + u, y + v) for u, v in disc(q, k)]
    if dome:                                     # the flange, the barrel and the dome in slices
        q, low, steps = dome["d"] / 2, dome["bottom"], 8
        z = h - q
        solids = [plate("lens", [(max(x, mid - q), y) for x, y in about(mid, 0, d / 2)], low, low + dome["flange"]), plate("lens", about(mid, 0, q), low + dome["flange"] - .01, z)]
        solids += [plate("lens", about(mid, 0, q * math.sqrt(1 - ((i + .5) / steps) ** 2)), z + q * i / steps, z + q * (i + 1) / steps) for i in range(steps)]
        solids += [plate("tin", about(x, 0, lead / 2, 12), -3, low + .01) for x in (0, e)]
        return make.save(name, what, solids + mark("mark", mid, 0, h, q * .3)) or name
    if can:
        r0 = d / 2
        solids = [plate("black", about(mid, 0, r0), .05, h - .02), plate("steel", about(mid, 0, r0 * .88), h - .02, h)]
        if kind == "CP":                         # the light stripe down the minus side
            arc = [(mid + (r0 + .03) * math.cos(t), (r0 + .03) * math.sin(t)) for t in (math.radians(-22 + 44 * i / 8) for i in range(9))]
            solids.append(plate("mark", arc, h * .06, h * .97))
        solids += [plate("tin", about(x, 0, min(lead, hole) / 2 if not o.get("snap") else hole * .4, 12), -3, .06) for x in (0, e)]
        return make.save(name, what, solids + mark("etch", mid, 0, h, min(r0 * .6, 3))) or name
    l, b = o["length"] / 2, lead / 2
    lie = lambda col, x0, x1, q, k=24: (col, [(x0, u, R + v) for u, v in disc(q, k)], [(x1, u, R + v) for u, v in disc(q, k)])
    solids = [lie({"R": "tan", "D": "black", "SW": "lens"}.get(kind, "green"), mid - l, mid + l, R)]
    if kind == "D":
        solids.append(lie("mark", mid - l * .8, mid - l * .55, R + .01))
    for s in (-1, 1):
        solids += [lie("tin", *sorted((mid + s * l, mid + s * (mid + b))), b, 12), plate("tin", about(mid + s * mid, 0, b, 12), -3, R)]
    make.save(name, what, solids + mark("tanmark" if kind == "R" else "mark", mid, 0, 2 * R - .01, min(R * .8, l * .5, 2)))
    return name


def ring(q):
    """A soldered hole's pad: the maker's, or 0.3 mm of copper all round."""
    w, h = q["drill"] if isinstance(q["drill"], list) else [q["drill"]] * 2
    return q.get("size") or [round(w + .6, 2), round(h + .6, 2)]


def mapped(r, seen, No, strokes):
    """The footprint and the model of a part whose pads the maker places one by one."""
    p, m = r["package"], r["board_map"]
    if not p.get("height_max"):
        raise No("height_max is not told")
    P = []
    for q in m["pads"]:
        w, h = q["drill"] if q["kind"] == "hole" and isinstance(q["drill"], list) else [q["drill"]] * 2 if q["kind"] == "hole" else ring(q) if q["kind"] == "tht" else q["size"]
        P.append({**q, "size": [w, h]})
    soldered = [q for q in P if q["kind"] != "hole"]
    have, want = {n for q in soldered for n in q["pins"]}, {x["num"] for x in r["pins"]}
    if have != want:
        raise No(f"pins without a pad or pads without a pin: {', '.join(sorted(have ^ want)[:8])}")
    one = next((n for n in [*("1", "A1"), *(n for q in soldered for n in q["pins"] if n.endswith("-1"))] if n in have), None)
    first = next((q for q in soldered if one in q["pins"]), soldered[0])
    smd = any(q["kind"] == "smd" for q in P)
    ox, oy = (0, 0) if smd else first["at"]      # as is the custom: a part on the surface lies by its middle, one with pins by pin 1
    for q in P:
        q["at"] = [q["at"][0] - ox, q["at"][1] - oy]
    x0, y0, x1, y1 = (v - o for v, o in zip(m["body"], (ox, oy, ox, oy)))
    if x1 - x0 < .3 or y1 - y0 < .3:
        raise No("the body has no size")
    edge = None if m.get("edge") is None else m["edge"] - oy
    keep = [[v - o for v, o in zip(k, (ox, oy, ox, oy))] for k in m.get("keepouts") or []]
    for k in keep:
        for q in soldered:
            if all(k[i] - q["size"][i] / 2 < q["at"][i] < k[i + 2] + q["size"][i] / 2 for i in (0, 1)):
                raise No(f"pad {'/'.join(q['pins'])} lies where the maker wants no copper")
    for i, a in enumerate(P):
        for b in P[i + 1:]:
            if a["kind"] != "hole" != b["kind"] and set(a["pins"]) & set(b["pins"]) or a["kind"] == b["kind"] == "smd" and a.get("layer", "front") != b.get("layer", "front"):
                continue
            gx, gy = (abs(a["at"][k] - b["at"][k]) - (a["size"][k] + b["size"][k]) / 2 for k in (0, 1))
            round_ = all(q["kind"] == "hole" or q.get("shape") == "round" for q in (a, b))
            gap = math.dist(a["at"], b["at"]) - (a["size"][0] + b["size"][0]) / 2 if round_ else math.hypot(gx, gy) if min(gx, gy) > 0 else max(gx, gy)
            if gap < LEAST - .001:
                raise No(f"pads {'/'.join(a['pins']) or 'hole'} and {'/'.join(b['pins']) or 'hole'} would be {gap:.2f} mm apart")
        dx, dy = max(x0 - a["at"][0], a["at"][0] - x1, 0), max(y0 - a["at"][1], a["at"][1] - y1, 0)
        if max(dx, dy) > 4.5:                    # two rows of bent legs behind a socket stand 1.6 + 2.54 away
            raise No(f"pad {'/'.join(a['pins']) or 'hole'} stands {max(dx, dy):.1f} mm outside the body")
    key = ("placed", json.dumps([[(q["pins"], q["kind"], q.get("layer"), q["at"], q["size"], q.get("drill"), q.get("shape")) for q in P], [round(v, 1) for v in (x0, y0, x1, y1)], round(p["height_max"], 1), edge] + ([m["can"]] if m.get("can") else [])
                                + ([keep, [q.get("paste") for q in P], m.get("blocks")] if keep or m.get("blocks") or any("paste" in q for q in P) else [])))
    if key in seen:
        return seen[key]
    word = lambda s: re.sub(r"[^A-Za-z0-9.+-]+", "-", s).strip("-")
    name = named(f"{word(plain(r['maker']).split('(')[0].strip().split(' ')[0])}_{word(short(r['mpn']))}", seen, key)
    what = f"{p['name']}, {r['maker']} {r['mpn']}, pads as in the maker's drawing".replace('"', "'")
    foot = Foot(name, what, word(p["name"]).lower().replace("-", " "), "smd" if smd else "tht")
    lo = [min([v0] + [q["at"][k] - q["size"][k] / 2 for q in P]) for k, v0 in ((0, x0), (1, y0))]
    hi = [max([v1] + [q["at"][k] + q["size"][k] / 2 for q in P]) for k, v1 in ((0, x1), (1, y1))]
    room = .5 if m.get("mating") in ("front", "top") else .25
    down, up = (lambda v: math.floor((v - room) * 100 + 1e-6) / 100), (lambda v: math.ceil((v + room) * 100 - 1e-6) / 100)
    foot.path("F.CrtYd", [(down(lo[0]), down(lo[1])), (up(hi[0]), down(lo[1])), (up(hi[0]), up(hi[1])), (down(lo[0]), up(hi[1]))], .05)
    foot.top, foot.low = down(lo[1]), up(hi[1])
    can = m.get("can")
    if can:                                      # round: the tab on the silkscreen tells which way it goes
        (cx, cy), r = [v - o for v, o in zip(can.get("at", [0, 0]), (ox, oy))], can["d"] / 2
        tab = [v - o for v, o in zip(can["tab"], (ox, oy, ox, oy))]
        lug = lambda by: [(x, y) for x, y in ((tab[0] - by, tab[1] - by), (tab[2] + by, tab[1] - by), (tab[2] + by, tab[3] + by), (tab[0] - by, tab[3] + by))]
        for layer, by, w in (("F.Fab", 0, .1), ("F.SilkS", .11, .12)):
            foot.circle(layer, (cx, cy), r + by, w)
            corners = lug(by)
            for a, b in zip(corners, corners[1:] + corners[:1]):
                if max(math.dist(a, (cx, cy)), math.dist(b, (cx, cy))) > r + by and math.dist(((a[0] + b[0]) / 2, (a[1] + b[1]) / 2), (cx, cy)) > r + by - .05:
                    foot.line(layer, a, b, w)
    else:
        foot.path("F.Fab", [(x0, y0), (x1, y0), (x1, y1), (x0, y1)], .1)
    for k in keep:
        foot.keepout(*k)
    if edge is not None:
        foot.line("Dwgs.User", (lo[0], edge), (hi[0], edge), .1)
    free = lambda x, y: (edge is None or y < edge - .25) and all(abs(x - q["at"][0]) > q["size"][0] / 2 + .2 or abs(y - q["at"][1]) > q["size"][1] / 2 + .2 for q in P if q.get("layer") != "back")
    steps = lambda a, b: [a + (b - a) * i / max(1, round((b - a) / .05)) for i in range(max(1, round((b - a) / .05)) + 1)]
    for y in () if can else (y0 - .11, y1 + .11):
        strokes(foot, [v for v in steps(x0 - .11, x1 + .11) if free(v, y)], lambda v, y=y: (v, y))
    for x in () if can else (x0 - .11, x1 + .11):
        strokes(foot, [v for v in steps(y0 - .11, y1 + .11) if free(x, v)], lambda v, x=x: (x, v))
    if one:
        (x, y), (w, h) = first["at"], first["size"]
        spots = [(x, y - h / 2 - .35), (x, y + h / 2 + .35), (x - w / 2 - .35, y), (x + w / 2 + .35, y)]
        spots = [s for s in spots if free(*s)]   # best where the part does not hide it
        spots.sort(key=lambda s: x0 - .2 < s[0] < x1 + .2 and y0 - .2 < s[1] < y1 + .2)
        if spots:
            foot.circle("F.SilkS", spots[0], .1, .12, "yes")
    for q in P:
        (x, y), (w, h), drill = q["at"], q["size"], q.get("drill")
        if q["kind"] == "hole":
            foot.pad("", x, y, w, h, '"*.Cu" "*.Mask"', "oval" if w != h else "circle", drill, "np_thru_hole")
            continue
        for n in q["pins"]:
            if q["kind"] == "tht":
                slot = isinstance(drill, list) and drill[0] != drill[1]
                shape = "rect" if n in ("1", one) and n != "A1" and not slot else {"rect": "roundrect", "oval": "oval"}.get(q.get("shape")) or ("circle" if w == h else "oval")
                foot.pad(n, x, y, w, h, '"*.Cu" "*.Mask"', shape, drill if slot else drill[0] if isinstance(drill, list) else drill, "thru_hole")
            else:
                side = "B" if q.get("layer") == "back" else "F"
                paste, more = q.get("paste"), ""
                if paste:                        # the maker's stencil: KiCad takes one margin for the whole pad
                    by = (paste[0] - w) / 2
                    if abs(by - (paste[1] - h) / 2) > .011:
                        raise No(f"the stencil of pad {n} is not larger alike on all sides")
                    more = f"(solder_paste_margin {f(by)})"
                foot.pad(n, x, y, w, h, f'"{side}.Cu" "{side}.Mask"' + ("" if paste is False else f' "{side}.Paste"'), {"oval": "oval", "round": "circle"}.get(q.get("shape")), more=more)
    foot.write(name)

    h, col = p["height_max"], COLOURS.get(m.get("colour"), "black")
    solids, tail = [box(col, x0, x1, -y1, -y0, .05, h)], m.get("tail") or 2.5
    if m.get("blocks"):
        solids = [box(c, a - ox, d - ox, oy - e, oy - b, z0, z1) for c, a, b, d, e, z0, z1 in m["blocks"]]
    if can:
        about = lambda q: [(cx + x, -cy + y) for x, y in disc(q)]
        solids = [plate(col, about(r), .05, h), box("steel", tab[0], tab[2], -tab[3], -tab[1], .05, .4)]
        if can.get("window"):
            solids.append(plate("grey" if col == "black" else "dark", about(can["window"] / 2), h, h + .01))
    o = m.get("opening")
    if o and m.get("mating") == "front":         # the mouth, told as x0, x1 and the heights z0, z1
        solids.append(box("dark" if col != "black" else "grey", o[0] - ox, o[1] - ox, -y1 - .02, -y1, max(.06, o[2]), min(o[3], h - .01)))
    elif o and m.get("mating") == "top":         # told as x0, y0, x1, y1
        solids.append(box("dark" if col != "black" else "grey", o[0] - ox, o[2] - ox, oy - o[3], oy - o[1], h, h + .01))
    for q in soldered:
        (x, y), (w, l) = q["at"], q["size"]
        if q["kind"] == "tht":
            a, b = (v * .4 for v in (q["drill"] if isinstance(q["drill"], list) else [q["drill"]] * 2))
            solids.append(box("tin", x - a, x + a, -y - b, -y + b, -tail, .06))
        elif q.get("layer") == "back":           # legs on both faces of the board's edge: 1.6 mm board
            solids.append(box("tin", x - w * .35, x + w * .35, -y - l * .45, -y + l * .45, -1.8, -1.6))
        else:
            solids.append(box("tin", x - w * .4, x + w * .4, -y - l * .4, -y + l * .4, 0, .15))
    if can:                                      # the mark beside the window
        q = (can.get("window") or 0) / 2
        make.save(name, what, solids + mark("etch" if col in ("steel", "white") else "mark", cx, -cy - (r + q) / 2 if q else -cy, h, min((r - q) * .4, 1.5)))
        return name
    if m.get("blocks"):                          # the mark on the last of them
        _, x0, y0, x1, y1, _, h = m["blocks"][-1]
        x0, y0, x1, y1, o = x0 - ox, y0 - oy, x1 - ox, y1 - oy, None
    make.save(name, what, solids + mark("etch" if col in ("steel", "white") else "mark", (x0 + x1) / 2, -(y0 + y1) / 2, h + (.01 if o and m.get("mating") == "top" else 0), min((x1 - x0) * .3, (y1 - y0) * .4, 2)))
    return name
