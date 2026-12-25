#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Refresh the PCBWay layer build-up catalogue (fabs/pcbway-stackups.json).

  pcbway_stackups.py fetch FILE         keep PCBWay's page of standard build-ups in FILE (one request)
  pcbway_stackups.py build FILE         turn that page into the catalogue

PCBWay gives every build-up on one public page, each ply with its thickness before and after pressing and
its dielectric constant. The catalogue holds the pressed thickness: where two sheets of prepreg share one
pressed figure it is divided between them in the ratio of their thickness before pressing. Outer copper is
the finished weight the page names (its table gives the foil before plating).
"""
import html
import json
import os
import re
import subprocess
import sys

URL = "https://www.pcbway.com/multi-layer-laminated-structure.html"
CAPABILITIES = "https://www.pcbway.com/capabilities.html"
OZ = 0.035
TWO_LAYER = (0.4, 0.6, 0.8, 1.0, 1.2, 1.6, 2.0, 2.4)


def text(x):
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", x))).strip()


def cells(row):
    out = []
    for attrs, body in re.findall(r"(?s)<td([^>]*)>(.*?)</td>", row):
        span = re.search(r'rowspan="(\d+)"', attrs)
        out.append((int(span[1]) if span else 1, text(body)))
    return out


def read(part):
    layers = int(re.match(r"(\d+)-layers PCB", part)[1])
    what = {k.strip(": "): v for k, v in re.findall(r'<dd class="val-des-title">\s*([^<]*?)\s*<span class="val-finish">([^<]*)</span>', part)}
    number = lambda k: float(re.match(r"[\d.]+", what[k])[0])
    nominal, outer, inner, left = number("Thickness"), number("Finished Outer Copper"), number("Inner Copper"), int(number("Inner layer Residual copper ratio"))
    rows = [cells(r) for r in re.findall(r"(?s)<tr[^>]*>(.*?)</tr>", re.search(r"(?s)<tbody>(.*?)</tbody>", part)[1])]
    finished = float(re.search(r"Finished PCB Thickness: ([\d.]+)\s*mm", text(part[part.index("</tbody>"):][:4000]))[1])
    stack, i = [], 0
    while i < len(rows):
        name, material, raw = rows[i][0][1], rows[i][1][1], float(rows[i][2][1])
        if name == "PP":
            n, pressed = rows[i][3][0], float(rows[i][3][1])
            plies = rows[i:i + n]
            assert all(p[0][1] == "PP" for p in plies), (layers, what)
            total = sum(float(p[2][1]) for p in plies)
            for p in plies:
                kind, dk = re.match(r"(.*?) DK:([\d.]+)", p[1][1]).groups()
                stack.append({"type": "prepreg", "thickness": round(pressed * float(p[2][1]) / total, 4), "material": kind, "epsilon_r": float(dk)})
            i += n
            continue
        if name == "CORE":
            stack.append({"type": "core", "thickness": raw, "material": "FR4 core", "epsilon_r": float(re.search(r"DK:([\d.]+)", material)[1])})
        else:
            first_or_last = name in ("L1-CU", f"L{layers}-CU")
            stack.append({"type": "copper", "thickness": round((outer if first_or_last else inner) * OZ, 4)})
        i += 1
    return {"layers": layers, "thickness": nominal, "outer_oz": outer, "inner_oz": inner, "left": left, "finished": finished, "stack": stack}


def build(path):
    page = open(path, encoding="utf8", errors="replace").read()
    found = [read(p) for p in re.split(r'<span class="num-title">', page)[1:] if re.match(r"\d+-layers PCB", p)]
    num = lambda v: int(v) if float(v).is_integer() else v
    out = []
    for t in TWO_LAYER:
        out.append({"layers": 2, "thickness": num(t), "outer_oz": 1, "inner_oz": 0, "name": f"2 layers, {t} mm", "default": True, "source": CAPABILITIES,
                    "stack": [{"type": "copper", "thickness": OZ}, {"type": "core", "thickness": round(t - 2 * OZ, 4), "material": "FR4", "epsilon_r": 4.5}, {"type": "copper", "thickness": OZ}],
                    "note": "core thickness not published by the fab: the finished thickness less the copper"})
    seen, usual, odd = {}, set(), []
    for b in found:
        g = (b["layers"], b["thickness"], b["outer_oz"], b["inner_oz"])
        key = g + (b["left"],)
        seen[key] = seen.get(key, 0) + 1
        name = f"PCBWay {b['layers']}L {num(b['thickness'])} {num(b['outer_oz'])}/{num(b['inner_oz'])} oz, {b['left']} %" + (f" ({seen[key]})" if seen[key] > 1 else "")
        # solder mask and plating make the finished board about 0.1 mm thicker than the pressed plies
        total = sum(p["thickness"] for p in b["stack"])
        if abs(total - b["finished"]) > 0.12 * b["finished"]:
            odd.append(f"{name}: plies {total:.2f} mm, finished {b['finished']} mm")
        out.append({"layers": b["layers"], "thickness": num(b["thickness"]), "outer_oz": num(b["outer_oz"]), "inner_oz": num(b["inner_oz"]), "name": name, "default": g not in usual,
                    "inner_copper_pct": b["left"], "finished": b["finished"], "source": URL, "stack": b["stack"]})
        usual.add(g)
    for o in odd:
        print("odd       ", o)
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "pcbway-stackups.json")
    with open(here, "w") as f:
        f.write("[\n" + ",\n".join(json.dumps(e, ensure_ascii=False) for e in out) + "\n]\n")
    print(f"{len(found)} build-ups on the page, {len(out)} in the catalogue, {len(odd)} odd")


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "fetch":
        sys.exit(subprocess.call(["curl", "-sSfL", "-m", "60", "-A", "Mozilla/5.0", "-o", sys.argv[2], URL]))
    if len(sys.argv) == 3 and sys.argv[1] == "build":
        build(sys.argv[2])
    else:
        sys.exit(__doc__)
