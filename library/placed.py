"""Packages that have no rows of leads: balls in a grid, and parts whose pads the maker places one by one on the board
(connectors, switches, holders, modules, coils). Used by draw.py; what the two readings must have alike is in agree.py.

A grid package (`lead_form` "ball") has `package.grid`: {"rows": ["A", "B", ...], "cols": ["1", "2", ...], "pitch": [x, y],
"ball": [min, max], "offset": [x, y] or null, "at": {"A1": [x, y]} or null}, seen from above with A1 at the upper left. The pads are
the maker's `ball_land`, or by IPC-7351B from the ball: 25 % less than a ball of 0.55 mm or more, 20 % less than a smaller one.

A part placed pad by pad (`lead_form` "placed") has `board_map`: {"page", "pads": [{"pins": ["A1", "B12"], "kind": "smd" | "tht" |
"hole", "layer": "front" | "back", "at": [x, y], "size": [w, h], "shape": "rect" | "oval" | "round", "drill": d or [w, h]}],
"body": [x0, y0, x1, y1], "edge": y or null, "mating": "front" | "top" | "none", "opening": ..., "tail", "colour"}, seen from above, y
down, the mating face towards +y. A round metal can (TO-39) has "can" too: {"at": [x, y] (its middle), "d": diameter, "tab":
[x0, y0, x1, y1] (the lug that tells which way round it goes), "window": diameter or null}; "body" then takes in both.
"""
import json
import math
import re

import agree
import make
from make import Foot, f
from step import box, disc, mark, plate

LEAST = .1                                       # copper to copper where the maker has set the pads
COLOURS = {"black": "black", "white": "white", "metal": "steel", "beige": "tan", "blue": "black", "green": "green"}


def ball_land(d):
    """IPC-7351B, collapsing balls: the land for a ball of nominal diameter d, on a 0.05 mm grid."""
    return max(.1, round(d * (.75 if d >= .55 else .8) * 20 + 1e-6) / 20)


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
    g, at = p["grid"], p["balls"]
    ball, e = sum(g["ball"]) / 2, min(v for v in g["pitch"] if v)
    d = m.get("ball_land") or ball_land(ball)
    if len({(round(x, 3), round(y, 3)) for x, y in at.values()}) != len(at):
        raise No("two balls in one place")
    near = min((math.dist(a, b) for i, a in enumerate(at.values()) for b in list(at.values())[i + 1:]), default=9)
    if near - d < LEAST - .001:
        raise No(f"pads of {f(d)} mm would be {near - d:.2f} mm apart")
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
    key = ("ball", tuple(sorted((k, round(x, 3), round(y, 3)) for k, (x, y) in at.items())), round(d, 3), more, round(bw, 1), round(bl, 1), round(h, 1))
    if key in seen:
        return seen[key]
    base = re.sub(r"[^A-Z]", "", (re.search(r"[A-Z]*(BGA|CSP|WLP)\w*", p["name"].upper()) or ["BGA"])[0]) or "BGA"
    pitch = f(e) if len(set(g["pitch"])) == 1 else "x".join(f(v) for v in g["pitch"])
    name = named(f"{base}-{len(at)}_{f(round(bw, 2))}x{f(round(bl, 2))}mm_Layout{len(g['cols'])}x{len(g['rows'])}_P{pitch}mm", seen, key)
    what = f"{p['name']}, {len(at)} balls at {pitch} mm, body {f(round(bw, 2))} x {f(round(bl, 2))} mm, pads {f(d)} mm " + ("as in the maker's land pattern" if m.get("ball_land") else f"by IPC-7351B for balls of {f(round(ball, 2))} mm")
    foot, room = Foot(name, what, "package bga"), 1 if e >= .5 else .5
    foot.yard(bw / 2 + room, bl / 2 + room)      # room to lift the part off again
    cut = min(1, bw / 4, bl / 4)
    foot.path("F.Fab", [(-bw / 2 + cut, -bl / 2), (bw / 2, -bl / 2), (bw / 2, bl / 2), (-bw / 2, bl / 2), (-bw / 2, -bl / 2 + cut)], .1)
    sx, sy, c = bw / 2 + .11, bl / 2 + .11, min(bw, bl) / 5
    for x in (-1, 1):
        for y in (-1, 1):
            foot.path("F.SilkS", [(x * sx, y * (sy - c)), (x * sx, y * sy), (x * (sx - c), y * sy)], .12, close=False)
    foot.circle("F.SilkS", (-sx - .25, -sy - .25), .1, .12, "yes")
    for k, (x, y) in at.items():
        foot.pad(k, x, y, d, d, shape="circle", more=more.strip())
    foot.write(name)
    low = min(ball * .75, h * .4)
    solids = [box("black", -bw / 2, bw / 2, -bl / 2, bl / 2, low, h)]
    for x, y in at.values():                     # of a large field only the outer rows: the rest is never seen
        if len(at) <= 120 or X - abs(x) < 1.5 * e or Y - abs(y) < 1.5 * e:
            solids.append(plate("tin", [(x + a, b - y) for a, b in disc(ball / 2, 8)], 0, low + .01))
    r = min(bw, bl) * .03
    solids.append(plate("mark", [(x - bw / 2 + r * 3, y + bl / 2 - r * 3) for x, y in disc(r, 16)], h, h + .01))
    make.save(name, what, solids + mark("mark", 0, 0, h, min(bw * .3, bl * .5, 3)))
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
    first = next((q for n in ("1", "A1") for q in soldered if n in q["pins"]), soldered[0])
    smd = any(q["kind"] == "smd" for q in P)
    ox, oy = (0, 0) if smd else first["at"]      # as is the custom: a part on the surface lies by its middle, one with pins by pin 1
    for q in P:
        q["at"] = [q["at"][0] - ox, q["at"][1] - oy]
    x0, y0, x1, y1 = (v - o for v, o in zip(m["body"], (ox, oy, ox, oy)))
    if x1 - x0 < .3 or y1 - y0 < .3:
        raise No("the body has no size")
    edge = None if m.get("edge") is None else m["edge"] - oy
    for i, a in enumerate(P):
        for b in P[i + 1:]:
            if a["kind"] != "hole" != b["kind"] and set(a["pins"]) & set(b["pins"]) or a["kind"] == b["kind"] == "smd" and a.get("layer", "front") != b.get("layer", "front"):
                continue
            gx, gy = (abs(a["at"][k] - b["at"][k]) - (a["size"][k] + b["size"][k]) / 2 for k in (0, 1))
            round_ = all(q["kind"] == "hole" or q.get("shape") == "round" for q in (a, b))
            gap = math.dist(a["at"], b["at"]) - (a["size"][0] + b["size"][0]) / 2 if round_ else max(gx, gy)
            if gap < LEAST - .001:
                raise No(f"pads {'/'.join(a['pins']) or 'hole'} and {'/'.join(b['pins']) or 'hole'} would be {gap:.2f} mm apart")
        dx, dy = max(x0 - a["at"][0], a["at"][0] - x1, 0), max(y0 - a["at"][1], a["at"][1] - y1, 0)
        if max(dx, dy) > 4:
            raise No(f"pad {'/'.join(a['pins']) or 'hole'} stands {max(dx, dy):.1f} mm outside the body")
    key = ("placed", json.dumps([[(q["pins"], q["kind"], q.get("layer"), q["at"], q["size"], q.get("drill"), q.get("shape")) for q in P], [round(v, 1) for v in (x0, y0, x1, y1)], round(p["height_max"], 1), edge] + ([m["can"]] if m.get("can") else [])))
    if key in seen:
        return seen[key]
    word = lambda s: re.sub(r"[^A-Za-z0-9.+-]+", "-", s).strip("-")
    name = named(f"{word(r['maker'].split('(')[0].strip().split(' ')[0])}_{word(r['mpn'].split(' ')[0])}", seen, key)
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
    if edge is not None:
        foot.line("Dwgs.User", (lo[0], edge), (hi[0], edge), .1)
    free = lambda x, y: (edge is None or y < edge - .25) and all(abs(x - q["at"][0]) > q["size"][0] / 2 + .2 or abs(y - q["at"][1]) > q["size"][1] / 2 + .2 for q in P if q.get("layer") != "back")
    steps = lambda a, b: [a + (b - a) * i / max(1, round((b - a) / .05)) for i in range(max(1, round((b - a) / .05)) + 1)]
    for y in () if can else (y0 - .11, y1 + .11):
        strokes(foot, [v for v in steps(x0 - .11, x1 + .11) if free(v, y)], lambda v, y=y: (v, y))
    for x in () if can else (x0 - .11, x1 + .11):
        strokes(foot, [v for v in steps(y0 - .11, y1 + .11) if free(x, v)], lambda v, x=x: (x, v))
    if "1" in first["pins"] or "A1" in first["pins"]:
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
                shape = "rect" if n == "1" and not slot else {"rect": "roundrect", "oval": "oval"}.get(q.get("shape")) or ("circle" if w == h else "oval")
                foot.pad(n, x, y, w, h, '"*.Cu" "*.Mask"', shape, drill if slot else drill[0] if isinstance(drill, list) else drill, "thru_hole")
            else:
                side = "B" if q.get("layer") == "back" else "F"
                foot.pad(n, x, y, w, h, f'"{side}.Cu" "{side}.Mask" "{side}.Paste"', {"oval": "oval", "round": "circle"}.get(q.get("shape")))
    foot.write(name)

    h, col = p["height_max"], COLOURS.get(m.get("colour"), "black")
    solids, tail = [box(col, x0, x1, -y1, -y0, .05, h)], m.get("tail") or 2.5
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
    make.save(name, what, solids + mark("etch" if col in ("steel", "white") else "mark", (x0 + x1) / 2, -(y0 + y1) / 2, h + (.01 if o and m.get("mating") == "top" else 0), min((x1 - x0) * .3, (y1 - y0) * .4, 2)))
    return name
