#!/usr/bin/env python3
"""SourceCraft's own 3D models, for parts KiCad's libraries have no model of: python3 models/make.py

Plain likenesses made from the measures in the makers' datasheets (named with each), standing on the footprint
they are for, with a small mark on top. They are for the board's 3D view and the room in a box; where a part must
fit to a tenth, measure the part.
"""
import os
import step
from step import box, disc, mark, octagon, plate

HERE = os.path.dirname(os.path.abspath(__file__))
C = {"black": (.09, .09, .10), "mark": (.42, .42, .45), "steel": (.76, .76, .78), "etch": (.50, .50, .53),
     "brass": (.80, .63, .28), "tin": (.80, .80, .80), "green": (.12, .33, .20), "pale": (.45, .62, .50), "white": (.88, .88, .86)}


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


if __name__ == "__main__":
    for name, make in {"SW_Push_1P1T_XKB_TS-1187A": ts1187a, "SW_SPDT_CK_JS102011SAQN": js102011saqn, "Fuse_1812_4532Metric": fuse1812}.items():
        solids, what = make()
        used = {k: v for k, v in C.items() if any(s[0] == k for s in solids)}
        step.write(os.path.join(HERE, name + ".step"), name, what, solids, used)
        print(f"{name}.step: {len(solids)} solids, {os.path.getsize(os.path.join(HERE, name + '.step')) // 1024} kB")
