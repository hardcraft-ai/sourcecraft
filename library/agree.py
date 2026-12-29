#!/usr/bin/env python3
"""Two readings of a part's datasheet, made apart, into one: python3 library/agree.py A_DIR B_DIR OUT_DIR [SETTLED_DIR]

A reading (JSON, one file a part) holds plain facts from the maker's datasheet: every pin's number, name and kind, the
package's measures in mm, and the pages they stand on. Only what both readers got goes on: the same pins with the same
names, and measures within 0.02 mm. Everything else is told, with the reason, and drawn by nobody until it is settled. A bar over a pin's name is
written ~{NAME}, as KiCad has it: text taken out of a PDF loses it, so the reader looks at the page.

What the datasheet leaves open can be settled from another document of the same maker: SETTLED_DIR holds, one file a part, what to lay over
both readings (package, land_pattern or null for none, pins by number, all_pins (the whole list, where the readers numbered nameless terminals in two ways), drop_pins, number_by_name, pins_doc with its url, a later datasheet with its pages) and a `note` that says where it was found. The note
is published with the part.
"""
import glob
import json
import os
import re
import sys

MEASURES = ("pitch", "body_along", "body_across", "span_across", "lead_width", "foot_length", "height_max", "exposed_pad")
MAY = ("sides", "lead_form", "lead_end", "row_spacing", "span_along", "other_leads", "places", "radial", "cut")
# Kinds two careful readers may give the same pin, and the one that is right for both. Any other pair is a difference.
KINDS = {("input", "passive"): "passive", ("output", "power_out"): "power_out", ("output", "tri_state"): "tri_state", ("open_collector", "output"): "open_collector",
         ("passive", "power_out"): "passive", ("output", "passive"): "passive", ("input", "power_in"): "power_in", ("bidirectional", "input"): "bidirectional",
         ("bidirectional", "output"): "bidirectional", ("bidirectional", "passive"): "bidirectional", ("bidirectional", "tri_state"): "bidirectional", ("bidirectional", "power_in"): "bidirectional", ("bidirectional", "open_collector"): "bidirectional", ("free", "no_connect"): "no_connect", ("free", "passive"): "passive",
         ("no_connect", "passive"): "passive"}      # a reserved pin the maker lets one join or leave open


LAND = ("pad", "centre_across", "centre_along", "ep_land")


def every_pad(land):
    """All the pads the maker places one by one, (number, [x, y, width, height]), row by row. Several may bear one number: the
    ground below a module is often laid in squares."""
    return sorted(((str(n), [*o["at"], *o["size"]]) for o in land.get("other_pads") or [] for n in o["pins"]), key=lambda q: (round(q[1][1], 1), round(q[1][0], 1)))


def each_pad(land):
    """The same by number, the first of each: number -> [x, y, width, height]."""
    out = {}
    for n, q in every_pad(land):
        out.setdefault(n, q)
    return out


def more_pads(land):
    """Those left when every number has got its first."""
    seen = set()
    return [(n, q) for n, q in every_pad(land) if n in seen or seen.add(n)]


# What the makers call the same terminal, long and short; and names that only say that the pin is there.
SAME = {"GATE": "G", "SOURCE": "S", "DRAIN": "D", "BASE": "B", "EMITTER": "E", "COLLECTOR": "C", "ANODE": "A", "CATHODE": "K", "GROUND": "GND", "NOCONNECTION": "NC", "NOCONNECT": "NC"}
PAD = re.compile(r"^(EP|EPAD|(EXPOSED|CENTRAL|CENTER|CENTRE|THERMAL)([ -]?(DIE|THERMAL))?([ -]?(PAD|PADDLE))?)$", re.I)


def unnamed(p):
    """The maker gives the pin no name: the reader wrote its number, or only that it is the pad below."""
    return p["name"].strip().upper() in (str(p["num"]), f"PIN {p['num']}") or p["num"] == "EP" and bool(PAD.match(p["name"].strip()))


def names(s):
    s = re.sub(r"~\{([^}]*)\}", r"\1", s.upper()).replace("\u2212", "-").replace("\u2013", "-")
    plain = lambda x: re.sub(r"[^A-Z0-9+]", "", re.sub(r"(?<=.)[#*]", "", x).replace("-", "M"))
    return {SAME.get(plain(x), plain(x)) for x in [*re.split(r"[/,(\s]+", s), s] if plain(x)}


def bars(s):
    """The parts of a name printed with a bar over them (~{CS}: active low)."""
    return {re.sub(r"[^A-Z0-9]", "", y.upper()) for x in re.findall(r"~\{([^}]*)\}", s) for y in x.split("/")}


def close(u, v):
    u, v = (x if isinstance(x, list) else [x] for x in (u, v))
    return len(u) == len(v) and None not in u + v and all(abs(x - y) <= .021 for x, y in zip(u, v))


def near(u, v):
    """The same, measures within 0.02 mm, however deep they lie."""
    if isinstance(u, dict) and isinstance(v, dict):
        return all(near(u.get(k), v.get(k)) for k in set(u) | set(v))
    if isinstance(u, list) and isinstance(v, list):
        return len(u) == len(v) and all(map(near, u, v))
    return u == v or isinstance(u, (int, float)) and isinstance(v, (int, float)) and abs(u - v) <= .021


# Small packages with leads left out: where those of the left and the right side stand, in steps of the pitch.
FEW = {(2, 1): ([-1, 1], [0]), (3, 2): ([-1, 0, 1], [1, -1]), (3, 1): ([-1, 0, 1], [0])}


def rows(p, land):
    """The same as each_pad, those too that the maker's drawing gives by the row: two rows, pin 1 at the upper left."""
    own, s = each_pad(land), p.get("sides")
    if s and s[1] == s[3] == 0 and (s[0], s[2]) in FEW and land.get("pad") and land.get("centre_across") and p.get("pitch"):
        (w, l), e = land["pad"], p["pitch"] / (2 if s[0] == 2 and p["pitch"] > 1.5 else 1)
        for k, (right, at) in enumerate([(0, v) for v in FEW[(s[0], s[2])][0]] + [(1, v) for v in FEW[(s[0], s[2])][1]]):
            own.setdefault(str(k + 1), [(right - .5) * land["centre_across"], at * e, l, w])
    if s and s[1] == s[3] == 0 and s[0] == s[2] and land.get("pad") and land.get("centre_across") and (p.get("pitch") or s[0] == 1):
        w, l = land["pad"]
        for k in range(2 * s[0]):
            i, right = (k, 0) if k < s[0] else (2 * s[0] - 1 - k, 1)
            own.setdefault(str(k + 1), [(right - .5) * land["centre_across"], (i - (s[0] - 1) / 2) * (p.get("pitch") or 0), l, w])
    return own


def same_words(a, b):
    """Two packages told in different words but meaning the same, into the same words. What only shapes the 3D model (how the
    ends of the leads look, a height within the drawing's tolerance) takes the one that is told, or the larger."""
    a, b = dict(a), dict(b)
    for p in (a, b):
        if p.get("other_leads"):
            p["other_leads"] = sorted(p["other_leads"], key=lambda o: [str(n) for n in o["pins"]])
        if p.get("lead_form") == "leadless" and p.get("span_along") and p.get("body_along") and near(p["span_along"], p["body_along"]):
            p["span_along"] = None                   # no more than the body itself
        if p.get("radial"):
            p["radial"] = {k: v for k, v in p["radial"].items() if v}
    u, v = a.get("places"), b.get("places")
    if u and v and set(u) == set(v):
        a["places"], b["places"] = ({n: {**x[n], **({"tip": y[n]["tip"]} if y[n].get("tip") and not x[n].get("tip") else {})} for n in x} for x, y in ((u, v), (v, u)))
    h, g = a.get("height_max"), b.get("height_max")
    if h and g and abs(h - g) <= .151:
        a["height_max"] = b["height_max"] = max(h, g)
    return a, b


def ends(a, b):
    """Both have the maker's own pads alike: then the ends of the leads only shape the model, and may be told by one alone."""
    a, b = dict(a), dict(b)
    if a.get("pitch") and b.get("pitch") and abs(a["pitch"] - b["pitch"]) <= .05:      # the leads' own, or that of their pads
        b["pitch"] = a["pitch"]
    u, v = a.get("places"), b.get("places")
    if u and v and set(u) == set(v) and all(u[n]["side"] == v[n]["side"] and abs(u[n]["along"] - v[n]["along"]) <= .05 for n in u):
        b["places"] = {n: {**v[n], "along": u[n]["along"]} for n in v}
    u, v = ({str(n): o for o in x.get("other_leads") or [] for n in o["pins"]} for x in (a, b))
    full = lambda o: {k: x for k, x in (o or {}).items() if k != "pins" and x and None not in x}
    if not near(a.get("other_leads"), b.get("other_leads")) and all(max(abs(x - y) for x, y in zip(full(u.get(n)).get(k, [0]), full(v.get(n)).get(k, [0]))) <= .151 for n in set(u) | set(v) for k in set(full(u.get(n))) & set(full(v.get(n)))):
        a["other_leads"] = b["other_leads"] = [{"pins": [n], **{**full(v.get(n)), **full(u.get(n))}} for n in sorted(set(u) | set(v))]
    for k in ("lead_width", "foot_length", "span_across", "other_leads"):
        u, v = a.get(k), b.get(k)
        if (u is None) != (v is None):
            a[k] = b[k] = u or v
        elif u and k != "other_leads" and all(abs(x - y) <= .151 for x, y in zip(u, v)):
            a[k] = b[k] = [min(u[0], v[0]), max(u[1], v[1])] if not close(u, v) else u
    if {a.get("lead_end"), b.get("lead_end")} == {"flush", "set back"}:
        a["lead_end"] = b["lead_end"] = "flush"
    return a, b


def balls(p):
    """Where the balls of a grid package stand from its middle, y down: number -> (x, y). None for a ball the grid does not have."""
    g, own = p["grid"], p["grid"].get("at") or {}
    rows, cols, (ex, ey), (ox, oy) = [str(v) for v in g["rows"]], [str(v) for v in g["cols"]], g["pitch"], g.get("offset") or (0, 0)

    def at(n):
        if n in own:
            return tuple(own[n])
        k = re.fullmatch(r"([A-Z]+)(\d+)", n)
        if not k or k[1] not in rows or k[2] not in cols:
            return None
        return (cols.index(k[2]) - (len(cols) - 1) / 2) * ex + ox, (rows.index(k[1]) - (len(rows) - 1) / 2) * ey + oy
    return at


SHELL = re.compile(r"^(SH|SHIELD|SHELL|MP|MH|M|S)\d*$", re.I)


def one_shell(d):
    """What holds a connector to the board has no number of the maker's: SH where a reader takes it for the shield, else MP."""
    m = d["board_map"]
    odd = {n for q in m["pads"] for n in q["pins"] if SHELL.match(n)}
    if not odd:
        return d, None
    told = "MP" if all(n.upper().startswith(("MP", "MH")) for n in odd) else "SH"
    pads = [{**q, "pins": list(dict.fromkeys("SH" if n in odd else n for n in q["pins"]))} for q in m["pads"]]
    pins = [p for p in d["pins"] if str(p["num"]) not in odd] + [{"num": "SH", "name": "SHIELD", "type": "passive"}]
    return {**d, "pins": pins, "board_map": {**m, "pads": pads}}, told


def centred(m, turns=0):
    """The map with the middle of its pads at 0, 0, turned by quarter turns. The readers choose where they count from."""
    P = [q["at"] for q in m["pads"]]
    cx, cy = ((min(p[k] for p in P) + max(p[k] for p in P)) / 2 for k in (0, 1))

    def go(x, y):
        x, y = x - cx, y - cy
        for _ in range(turns):
            x, y = -y, x
        return [round(x, 4) + 0, round(y, 4) + 0]
    swap = lambda v: v[::-1] if isinstance(v, list) and turns % 2 else v
    a, b = go(*m["body"][:2]), go(*m["body"][2:])
    out = {**m, "pads": [{**q, "at": go(*q["at"]), "size": swap(q.get("size")), "drill": swap(q.get("drill"))} for q in m["pads"]],
           "body": [min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1])]}
    out["edge"] = round(m["edge"] - cy, 4) if m.get("edge") is not None and not turns else None
    if m.get("can"):
        c = m["can"]
        a, b = go(*c["tab"][:2]), go(*c["tab"][2:])
        out["can"] = {**c, "at": go(*c.get("at", [0, 0])), "tab": [min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1])]}
    if m.get("keepouts"):
        out["keepouts"] = sorted([min(a[0], b[0]), min(a[1], b[1]), max(a[0], b[0]), max(a[1], b[1])] for a, b in ((go(*k[:2]), go(*k[2:])) for k in m["keepouts"]))
    if m.get("opening"):
        o = m["opening"]
        out["opening"] = [o[0] - cx, o[1] - cx, o[2], o[3]] if m.get("mating") == "front" else [o[0] - cx, o[1] - cy, o[2] - cx, o[3] - cy]
    return out


def map_off(u, v):
    """What differs between two maps of the same pads, both centred."""
    pair = lambda x: x if isinstance(x, list) else [x, x] if x is not None else None
    same = lambda x, y, by: x is None and y is None or x is not None and y is not None and all(abs(i - j) <= by for i, j in zip(pair(x), pair(y)))
    left, off = list(v["pads"]), []
    ku, kv = u.get("keepouts") or [], v.get("keepouts") or []
    if len(ku) != len(kv) or any(abs(i - j) > .11 for a, b in zip(ku, kv) for i, j in zip(a, b)):
        off.append(f"kept free of copper: {ku} or {kv}")
    for q in u["pads"]:
        fit = next((w for w in left if set(w["pins"]) == set(q["pins"]) and w["kind"] == q["kind"] and w.get("layer", "front") == q.get("layer", "front")
                    and same(w["at"], q["at"], .051) and same(w.get("drill"), q.get("drill"), .051) and same(w.get("size"), q.get("size"), .051 if q["kind"] == "tht" else .021)), None)
        if fit:
            left.remove(fit)
            a, b = q.get("paste"), fit.get("paste")
            if a is not b and not (isinstance(a, list) and isinstance(b, list) and same(a, b, .021)):
                off.append(f"pad {'/'.join(q['pins'])}: paste {a} or {b}")
        else:
            near_ = min((w for w in v["pads"] if set(w["pins"]) == set(q["pins"]) and w["kind"] == q["kind"]), key=lambda w: abs(w["at"][0] - q["at"][0]) + abs(w["at"][1] - q["at"][1]), default=None)
            tell = lambda w: f"at {w['at']} size {w.get('size')}" + (f" drill {w['drill']}" if w.get("drill") else "")
            off.append(f"pad {'/'.join(q['pins']) or 'hole'} {tell(q)} or {tell(near_) if near_ else 'none'}")
    off += [f"pad {'/'.join(w['pins']) or 'hole'} at {w['at']}: one reader only" for w in left if len(u["pads"]) != len(v["pads"])]
    if not all(abs(i - j) <= .26 for i, j in zip(u["body"], v["body"])):     # often scaled off a thin outline; the larger one is drawn
        off.append(f"body {u['body']} or {v['body']}")
    return off


def one_map(m, n):
    """The map both readers have, and what they differ in. A part told turned round is the same part: the first one's way stays."""
    u = centred(m)
    tries = [map_off(u, centred(n, k)) for k in range(4)]
    k = min(range(4), key=lambda i: (len(tries[i]), i))
    off, v = tries[k], centred(n, k)
    if (m.get("edge") is None) != (n.get("edge") is None) or m.get("edge") is not None and k == 0 and abs(u["edge"] - v["edge"]) > .051:
        off = [*off, f"the board's edge: {u.get('edge')} or {v.get('edge')}"]
    elif m.get("edge") is not None and k:
        off = [*off, "the mating face looks another way"]
    if m.get("mating") != n.get("mating"):
        u["mating"] = "none" if u["edge"] is None else "front"
    u["body"] = [min(p) if i < 2 else max(p) for i, p in enumerate(zip(u["body"], v["body"]))]
    if not (u.get("opening") and v.get("opening") and k == 0 and all(abs(i - j) <= .3 for i, j in zip(u["opening"], v["opening"]))):
        u["opening"] = None                      # only drawn on the model
    return u, off


def ring(points):
    """A polygon told from its uppermost left corner on and clockwise, wherever the reader began and whichever way round."""
    if not points:
        return points
    if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1])) < 0:
        points = points[::-1]
    i = min(range(len(points)), key=lambda k: (round(points[k][0] + points[k][1], 2), points[k][0]))
    return points[i:] + points[:i]


def lay(d, s):
    """What was settled from the maker's other documents, over a reading."""
    gone = set(s.get("drop_pins") or [])
    over = s.get("pins") or {}
    pins = [{**p, **over.get(str(p["num"]), {})} for p in d["pins"] if str(p["num"]) not in gone]
    pins = s.get("all_pins") or pins
    # Terminals the maker gives no number, numbered in two ways by the readers: known by name, they get the settled number.
    named = {v: k for k, v in (s.get("number_by_name") or {}).items()}
    pins = [{**p, "num": named[p["name"]]} if not str(p["num"]).isdigit() or int(p["num"]) >= min(int(k) for k in named.values()) else p for p in pins] if named else pins
    pins = sorted(pins, key=lambda p: int(p["num"])) if named else pins
    newer = {k: s[k] for k in ("datasheet", "pin_page", "package_url", "attributes", "coils", "contacts") if k in s}      # a later issue of the datasheet: its pages with it
    if "land_pattern" in s and not s["land_pattern"]:
        d = {**d, "land_pattern": None}          # the drawing one reader took is of no use for this package: the note says why
    return {**d, **newer, "blocker": None, "pins": pins, "package": {**d["package"], **(s.get("package") or {})}, "land_pattern": {**(s.get("land_pattern") or d.get("land_pattern") or {}), "as_printed": True} if s.get("land_as_printed") else s.get("land_pattern") or d.get("land_pattern"), **({"board_map": s["board_map"]} if s.get("board_map") else {"board_map": {**d["board_map"], "blocks": s["blocks"]}} if s.get("blocks") and d.get("board_map") else {})}


def agree(a, b, settled=None):
    """(the one reading, reasons why not)"""
    if settled:
        if not settled.get("note"):
            return None, ["settled without a word on where it was found"]
        a, b = lay(a, settled), lay(b, settled)
    if a.get("not_found") or b.get("not_found"):
        return None, ["no datasheet: " + (a.get("not_found") or b.get("not_found"))]
    kind = {d["package"].get("lead_form") for d in (a, b)}
    if len(kind) > 1 and kind & {"ball", "placed", "can", "axial"}:
        return None, [f"lead_form: {a['package'].get('lead_form')} or {b['package'].get('lead_form')}"]
    placed, ball, wire = kind == {"placed"}, kind == {"ball"}, kind <= {"can", "axial"}
    if placed:
        (a, sa), (b, sb) = one_shell(a), one_shell(b)
    why, pins = [d["blocker"] for d in (a, b) if d.get("blocker")], []
    ep = lambda d: [{**p, "num": "EP"} if d["package"].get("exposed_pad") and p is d["pins"][-1] else {**p, "num": str(p["num"])} for p in d["pins"]]
    A, B = ep(a), {p["num"]: p for p in ep(b)}
    if {p["num"] for p in A} != set(B):
        why.append("pin numbers differ: " + ", ".join(sorted({p["num"] for p in A} ^ set(B))[:12]))
    for p in A:
        q = B.get(p["num"])
        if not q:
            continue
        if unnamed(p) and not unnamed(q):
            p = {**p, "name": q["name"]}
        elif not unnamed(p) and not unnamed(q) and p["name"] != q["name"] and not names(p["name"]) & names(q["name"]):
            why.append(f"pin {p['num']}: {p['name']} or {q['name']}")
        elif not unnamed(q) and bars(p["name"]) != bars(q["name"]):
            why.append(f"pin {p['num']}: active low or not, {p['name']} or {q['name']}")
        kind = p["type"] if p["type"] == q["type"] else KINDS.get(tuple(sorted((p["type"], q["type"]))))
        if {p["type"], q["type"]} == {"passive", "power_in"} and re.match(r"[A-Z]{0,2}(GND|VSS)", p["name"].upper()):
            kind = "power_in"
        elif {p["type"], q["type"]} == {"passive", "power_in"} and (a.get("group") or "").startswith("Diodes"):
            kind = "passive"                         # the supply pin of a protection array
        if not kind:
            why.append(f"pin {p['num']} {p['name']}: {p['type']} or {q['type']}")
        pins.append({"num": p["num"], "name": p["name"].replace("\u2212", "-").replace("\u2013", "-"), "type": kind})
    if not all(str(u).startswith("https://") for u in (a["datasheet"].get("url"), a.get("package_url") or b.get("package_url") or "https://")):
        why.append("no address for the datasheet")
    pa, pb = a["package"], b["package"]
    if placed:                                   # told by the pads themselves
        through = any(q["kind"] == "tht" for q in a["board_map"]["pads"])
        pa, pb = ({**x, "leads": len(A), "mount": "tht" if through else "smd"} for x in (pa, pb))
    pa, pb = same_words(pa, pb)
    m, n = a.get("land_pattern"), b.get("land_pattern")
    if m and n and (m.get("ep_land") is None) != (n.get("ep_land") is None):
        told, size = m.get("ep_land") or n.get("ep_land"), pa.get("exposed_pad")
        if size and close(told, size) and close(size, pb.get("exposed_pad")):      # not told means as large as the pad itself: the same copper
            m, n = {**m, "ep_land": told}, {**n, "ep_land": told}
    if m and n and not placed and not ball:
        u, v = rows(pa, m), rows(pb, n)
        if len(u) >= pa["leads"] and set(u) == set(v) and all(close(u[k], v[k]) for k in u):
            pa, pb = ends(pa, pb)
            n = {**n, **{k: m.get(k) for k in ("pad", "centre_across", "centre_along")}}      # the same pads, told by the row or one by one
            m, n = ({**x, "other_pads": x.get("other_pads") if bool(m.get("other_pads")) == bool(n.get("other_pads")) else None} for x in (m, n))
    if pa["leads"] != pb["leads"] or pa["mount"] != pb["mount"]:
        why.append(f"leads: {pa['leads']} {pa['mount']} or {pb['leads']} {pb['mount']}")
    package = {k: pa.get(k) for k in ("maker_code", "name", "leads", "mount")}
    for k in ("height_max",) if placed else ("body_along", "body_across", "height_max", "exposed_pad") if ball else ("height_max",) if wire else MEASURES:
        u, v = pa.get(k), pb.get(k)
        if u is None and v is None:
            continue
        if k == "pitch" and pa["leads"] == pb["leads"] == 2 and None in (u, v):      # two leads: how far apart is told by the span
            u = v = None
            continue
        # Two leads against one: the sheet may give the pitch between the two, or half of it, to the one across.
        if k == "pitch" and pa["leads"] == pb["leads"] == 3 and u and v and (close(u, 2 * v) or close(v, 2 * u)):
            u = v = min(u, v)
        if not close(u, v):
            # The land of the pad below is the maker's own and the same in both: the pad itself, a middle of a wide range, only shapes the model.
            if not (k == "exposed_pad" and u and v and m and n and m.get("ep_land") and close(m["ep_land"], n.get("ep_land")) and max(abs(x - y) for x, y in zip(u, v)) <= .11):
                why.append(f"{k}: {u} or {v}")
        package[k] = u
    if ball:
        u, v, ga, gb = balls(pa), balls(pb), pa["grid"], pb["grid"]
        lost = [p["num"] for p in A if not u(p["num"]) or not v(p["num"])]
        apart = [p["num"] for p in A if p["num"] not in lost and not close(list(u(p["num"])), list(v(p["num"])))]
        why += [f"balls not on the grid: {', '.join(lost[:8])}"] if lost else []
        why += [f"balls that stand in two places: {', '.join(apart[:8])}"] if apart else []
        why += [] if close(ga["ball"], gb["ball"]) else [f"ball: {ga['ball']} or {gb['ball']}"]
        why += [] if (ga.get("sizes") or {}) == (gb.get("sizes") or {}) else ["balls of another size: told by one, or not alike"]
        package.update(grid=ga, pitch=min(v for v in ga["pitch"] if v), balls={p["num"]: [round(x, 4) for x in u(p["num"])] for p in A if p["num"] not in lost})
    if wire:                                     # the can's or the body's own measures; the pitch only when both are told one
        if not close(pa.get("pitch"), pb.get("pitch")) and (pa.get("pitch") or pb.get("pitch")):
            why.append(f"pitch: {pa.get('pitch')} or {pb.get('pitch')}")
        u, v = ({k: x for k, x in p["round"].items() if x} for p in (pa, pb))
        why += [f"{k}: {u.get(k)} or {v.get(k)}" for k in sorted(set(u) | set(v)) if not near(u.get(k), v.get(k))]
        package.update(round=u, pitch=pa.get("pitch"))
    for k in ("lead_form",) if placed or ball or wire else MAY:
        u, v = pa.get(k), pb.get(k)
        if u != v and not (k in ("places", "radial", "other_leads") and u and v and near(u, v)) and not (k in ("row_spacing", "span_along") and u is not None and v is not None and close(u, v)):
            why.append(f"{k}: {u} or {v}")
        elif u is not None or k == "sides" and k in pa and k in pb:      # told, by both: the leads do not lie on the sides
            package[k] = u
    one = {"mpn": a["mpn"], "maker": a["maker"], "description": a["description"], "group": a.get("group"), "datasheet": a["datasheet"], "pin_page": a["pin_page"],
           "package_page": pa.get("page") or pb.get("page"), "package_url": a.get("package_url") or b.get("package_url"), "package": package, "pins": pins, **{k: a[k] for k in ("coils", "contacts") if a.get(k)}}
    # Attributes stop nothing: those both readers got alike go on, the others are left out.
    alike = lambda x: [float(v) for v in x] if isinstance(x, list) else float(x) if isinstance(x, (int, float)) else re.sub(r"[^a-z0-9.+-]", "", str(x).lower())
    one["attributes"] = {k: v for k, v in (a.get("attributes") or {}).items() if k in (b.get("attributes") or {}) and alike(v["value"]) == alike(b["attributes"][k]["value"])}
    # The maker's land pattern is the copper itself, so both must have it alike. Found by one reader only, it waits for a third look.
    if placed:
        one["board_map"], off = one_map(a["board_map"], b["board_map"])
        one["package_page"] = one["package_page"] or a["board_map"].get("page")
        why += off[:4]
        if sa == sb == "MP":                     # no reader takes it for a shield
            for q in one["board_map"]["pads"]:
                q["pins"] = ["MP" if x == "SH" else x for x in q["pins"]]
            for p in pins:
                p.update({"num": "MP", "name": "MOUNT"} if p["num"] == "SH" else {})
    elif ball and m and n:
        if not close(m.get("ball_land"), n.get("ball_land")):
            why.append(f"land pattern: ball_land {m.get('ball_land')} or {n.get('ball_land')}")
        one["land_pattern"] = {k: v for k, v in m.items() if v is not None and k in ("page", "ball_land", "mask", "mask_opening", "paste") and (k == "ball_land" or v == n.get(k))}
    elif m and n:
        every = lambda d: all(str(p["num"]) in each_pad(d) for p in A if p["num"] != "EP")
        ask = ("ep_land",) if every(m) and every(n) else LAND       # each pad told by itself: the short way of telling it adds nothing
        off = [k for k in ask if (m.get(k) is not None or n.get(k) is not None) and not close(m.get(k), n.get(k))]
        u, v = ({**each_pad(d), **{f"{k} (one of several, {i + 1})": q for i, (k, q) in enumerate(more_pads(d))}} for d in (m, n))
        off += [f"pad {k}" for k in sorted(set(u) | set(v)) if k not in u or k not in v or not close(u[k], v[k])]
        if (m.get("odd_shapes") or n.get("odd_shapes")) and not (m.get("shapes") and n.get("shapes") and near(*([{k: ring(v) if k == "polygon" else v for k, v in x.items() if k != "anchor"} for x in d["shapes"]] for d in (m, n)))):   # the anchor is the reader's own choice
            why.append("the maker's land pattern has pads that are not plain rectangles")
        elif off:
            why.append("land pattern: " + ", ".join(f"{k} {m.get(k)} or {n.get(k)}" if k in LAND else k for k in off[:4]))
        free = [sorted(d.get("keepouts") or []) for d in (m, n)]
        if len(free[0]) != len(free[1]) or any(abs(x - y) > .11 for p, q in zip(*free) for x, y in zip(p, q)):
            why.append(f"kept free of copper: {free[0]} or {free[1]}")
        one["land_pattern"] = {k: v for k, v in m.items() if v is not None and (v == n.get(k) or k in LAND or k in ("other_pads", "shapes", "keepouts") and v)}
    elif m or n:
        why.append(f"land pattern: found by one reader only, p. {(m or n).get('page')}")
    if settled:
        one["note"] = settled["note"]
        one.update({k: settled[k] for k in ("pins_url", "pins_doc") if settled.get(k)})
    if not one["pin_page"] and not (one.get("pins_url") and one.get("pins_doc")) or not one["package_page"]:
        why.append("a page is not told")
    return one, why


def main():
    da, db, out = sys.argv[1:4]
    ds = sys.argv[4] if len(sys.argv) > 4 else None
    os.makedirs(out, exist_ok=True)
    good, left = 0, []
    for f in sorted(glob.glob(f"{da}/*.json")):
        n = os.path.basename(f)
        if not os.path.exists(f"{db}/{n}"):
            left.append((n, ["read once only"]))
            continue
        one, why = agree(json.load(open(f)), json.load(open(f"{db}/{n}")), json.load(open(f"{ds}/{n}")) if ds and os.path.exists(f"{ds}/{n}") else None)
        if why:
            left.append((n, why))
            continue
        good += 1
        with open(f"{out}/{n}", "w") as o:
            json.dump(one, o, indent=1, ensure_ascii=False)
            o.write("\n")
    for n, why in left:
        print(f"{n[:-5]}: {'; '.join(why[:6])}")
    print(f"{good} agree, {len(left)} left to settle")


if __name__ == "__main__":
    main()
