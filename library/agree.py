#!/usr/bin/env python3
"""Two readings of a part's datasheet, made apart, into one: python3 library/agree.py A_DIR B_DIR OUT_DIR [SETTLED_DIR]

A reading (JSON, one file a part) holds plain facts from the maker's datasheet: every pin's number, name and kind, the
package's measures in mm, and the pages they stand on. Only what both readers got goes on: the same pins with the same
names, and measures within 0.02 mm. Everything else is told, with the reason, and drawn by nobody until it is settled. A bar over a pin's name is
written ~{NAME}, as KiCad has it: text taken out of a PDF loses it, so the reader looks at the page.

What the datasheet leaves open can be settled from another document of the same maker: SETTLED_DIR holds, one file a part, what to lay over
both readings (package, land_pattern, pins by number, drop_pins, pins_doc with its url, a later datasheet with its pages) and a `note` that says where it was found. The note
is published with the part.
"""
import glob
import json
import os
import re
import sys

MEASURES = ("pitch", "body_along", "body_across", "span_across", "lead_width", "foot_length", "height_max", "exposed_pad")
MAY = ("sides", "lead_form", "lead_end", "row_spacing", "span_along", "other_leads", "places", "radial")
# Kinds two careful readers may give the same pin, and the one that is right for both. Any other pair is a difference.
KINDS = {("input", "passive"): "passive", ("output", "power_out"): "power_out", ("output", "tri_state"): "tri_state", ("open_collector", "output"): "open_collector",
         ("passive", "power_out"): "passive", ("output", "passive"): "passive", ("input", "power_in"): "power_in", ("bidirectional", "input"): "bidirectional",
         ("bidirectional", "output"): "bidirectional", ("bidirectional", "passive"): "bidirectional", ("bidirectional", "tri_state"): "bidirectional", ("free", "no_connect"): "no_connect"}


LAND = ("pad", "centre_across", "centre_along", "ep_land")


def each_pad(land):
    """The pads the maker places one by one: number -> [x, y, width, height]."""
    return {str(n): [*o["at"], *o["size"]] for o in land.get("other_pads") or [] for n in o["pins"]}


# What the makers call the same terminal, long and short; and names that only say that the pin is there.
SAME = {"GATE": "G", "SOURCE": "S", "DRAIN": "D", "BASE": "B", "EMITTER": "E", "COLLECTOR": "C", "ANODE": "A", "CATHODE": "K"}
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
    return {re.sub(r"[^A-Z0-9]", "", x.upper()) for x in re.findall(r"~\{([^}]*)\}", s)}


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


def lay(d, s):
    """What was settled from the maker's other documents, over a reading."""
    gone = set(s.get("drop_pins") or [])
    over = s.get("pins") or {}
    pins = [{**p, **over.get(str(p["num"]), {})} for p in d["pins"] if str(p["num"]) not in gone]
    newer = {k: s[k] for k in ("datasheet", "pin_page", "package_url", "attributes") if k in s}      # a later issue of the datasheet: its pages with it
    return {**d, **newer, "blocker": None, "pins": pins, "package": {**d["package"], **(s.get("package") or {})}, "land_pattern": s.get("land_pattern") or d.get("land_pattern")}


def agree(a, b, settled=None):
    """(the one reading, reasons why not)"""
    if settled:
        if not settled.get("note"):
            return None, ["settled without a word on where it was found"]
        a, b = lay(a, settled), lay(b, settled)
    if a.get("not_found") or b.get("not_found"):
        return None, ["no datasheet: " + (a.get("not_found") or b.get("not_found"))]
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
        elif not unnamed(p) and not unnamed(q) and not names(p["name"]) & names(q["name"]):
            why.append(f"pin {p['num']}: {p['name']} or {q['name']}")
        elif not unnamed(q) and bars(p["name"]) != bars(q["name"]):
            why.append(f"pin {p['num']}: active low or not, {p['name']} or {q['name']}")
        kind = p["type"] if p["type"] == q["type"] else KINDS.get(tuple(sorted((p["type"], q["type"]))))
        if not kind:
            why.append(f"pin {p['num']} {p['name']}: {p['type']} or {q['type']}")
        pins.append({"num": p["num"], "name": p["name"].replace("\u2212", "-").replace("\u2013", "-"), "type": kind})
    pa, pb = a["package"], b["package"]
    if pa["leads"] != pb["leads"] or pa["mount"] != pb["mount"]:
        why.append(f"leads: {pa['leads']} {pa['mount']} or {pb['leads']} {pb['mount']}")
    package = {k: pa.get(k) for k in ("maker_code", "name", "leads", "mount")}
    for k in MEASURES:
        u, v = pa.get(k), pb.get(k)
        if u is None and v is None:
            continue
        # Two leads against one: the sheet may give the pitch between the two, or half of it, to the one across.
        if k == "pitch" and pa["leads"] == pb["leads"] == 3 and u and v and (close(u, 2 * v) or close(v, 2 * u)):
            u = v = min(u, v)
        if not close(u, v):
            why.append(f"{k}: {u} or {v}")
        package[k] = u
    for k in MAY:
        u, v = pa.get(k), pb.get(k)
        if u != v and not (k in ("places", "radial") and near(u, v)) and not (k in ("row_spacing", "span_along") and u is not None and v is not None and close(u, v)):
            why.append(f"{k}: {u} or {v}")
        elif u is not None or k == "sides" and k in pa and k in pb:      # told, by both: the leads do not lie on the sides
            package[k] = u
    one = {"mpn": a["mpn"], "maker": a["maker"], "description": a["description"], "group": a.get("group"), "datasheet": a["datasheet"], "pin_page": a["pin_page"],
           "package_page": pa.get("page") or pb.get("page"), "package_url": a.get("package_url") or b.get("package_url"), "package": package, "pins": pins}
    # Attributes stop nothing: those both readers got alike go on, the others are left out.
    alike = lambda x: [float(v) for v in x] if isinstance(x, list) else float(x) if isinstance(x, (int, float)) else re.sub(r"[^a-z0-9.+-]", "", str(x).lower())
    one["attributes"] = {k: v for k, v in (a.get("attributes") or {}).items() if k in (b.get("attributes") or {}) and alike(v["value"]) == alike(b["attributes"][k]["value"])}
    # The maker's land pattern is the copper itself, so both must have it alike. Found by one reader only, it waits for a third look.
    m, n = a.get("land_pattern"), b.get("land_pattern")
    if m and n:
        every = lambda d: all(str(p["num"]) in each_pad(d) for p in A if p["num"] != "EP")
        ask = ("ep_land",) if every(m) and every(n) else LAND       # each pad told by itself: the short way of telling it adds nothing
        off = [k for k in ask if (m.get(k) is not None or n.get(k) is not None) and not close(m.get(k), n.get(k))]
        u, v = each_pad(m), each_pad(n)
        off += [f"pad {k}" for k in sorted(set(u) | set(v)) if k not in u or k not in v or not close(u[k], v[k])]
        if (m.get("odd_shapes") or n.get("odd_shapes")) and not (m.get("shapes") and near(m["shapes"], n.get("shapes"))):
            why.append("the maker's land pattern has pads that are not plain rectangles")
        elif off:
            why.append("land pattern: " + ", ".join(f"{k} {m.get(k)} or {n.get(k)}" if k in LAND else k for k in off[:4]))
        one["land_pattern"] = {k: v for k, v in m.items() if v is not None and (v == n.get(k) or k in LAND or k in ("other_pads", "shapes"))}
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
