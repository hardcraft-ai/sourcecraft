"""Plain 3D models written as STEP: prisms and a small mark, nothing but Python's own library.

A model is a list of (colour, polygon a, polygon b): the solid between two polygons of as many corners in the
same order. Frame: KiCad's model frame, x right, y up the board (a footprint's y the other way), z up, in mm.
"""
import math


def box(col, x1, x2, y1, y2, z1, z2):
    return plate(col, [(x1, y1), (x2, y1), (x2, y2), (x1, y2)], z1, z2)


def plate(col, poly, z1, z2, top=1.0):
    """A plate lying flat; `top` draws its upper face in (1.0: straight sides)."""
    return (col, [(x, y, z1) for x, y in poly], [(x * top, y * top, z2) for x, y in poly])


def octagon(w, cut):
    h = w / 2
    return [(h - cut, -h), (h, -h + cut), (h, h - cut), (h - cut, h), (-h + cut, h), (-h, h - cut), (-h, -h + cut), (-h + cut, -h)]


def disc(r, n=32):
    return [(r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n)) for k in range(n)]


# Letters of straight strokes on a field 2 wide, 4 high.
LETTERS = {
    "A": [(0, 0, 1, 4), (1, 4, 2, 0), (.4, 1.4, 1.6, 1.4)],
    "C": [(2, 3.4, 1.4, 4), (1.4, 4, .6, 4), (.6, 4, 0, 3.4), (0, 3.4, 0, .6), (0, .6, .6, 0), (.6, 0, 1.4, 0), (1.4, 0, 2, .6)],
    "E": [(2, 4, 0, 4), (0, 4, 0, 0), (0, 0, 2, 0), (0, 2, 1.5, 2)],
    "F": [(2, 4, 0, 4), (0, 4, 0, 0), (0, 2, 1.5, 2)],
    "O": [(.6, 4, 1.4, 4), (1.4, 4, 2, 3.4), (2, 3.4, 2, .6), (2, .6, 1.4, 0), (1.4, 0, .6, 0), (.6, 0, 0, .6), (0, .6, 0, 3.4), (0, 3.4, .6, 4)],
    "R": [(0, 0, 0, 4), (0, 4, 1.5, 4), (1.5, 4, 2, 3.4), (2, 3.4, 2, 2.6), (2, 2.6, 1.5, 2), (1.5, 2, 0, 2), (1, 2, 2, 0)],
    "S": [(2, 3.5, 1.5, 4), (1.5, 4, .5, 4), (.5, 4, 0, 3.4), (0, 3.4, 0, 2.6), (0, 2.6, .5, 2), (.5, 2, 1.5, 2), (1.5, 2, 2, 1.4), (2, 1.4, 2, .6), (2, .6, 1.5, 0), (1.5, 0, .5, 0), (.5, 0, 0, .5)],
    "T": [(0, 4, 2, 4), (1, 4, 1, 0)],
    "U": [(0, 4, 0, .6), (0, .6, .6, 0), (.6, 0, 1.4, 0), (1.4, 0, 2, .6), (2, .6, 2, 4)],
}


# The same for a mark too small for its corners to be seen.
PLAIN = {"S": [(2, 4, 0, 4), (0, 4, 0, 2), (0, 2, 2, 2), (2, 2, 2, 0), (2, 0, 0, 0)], "C": [(2, 4, 0, 4), (0, 4, 0, 0), (0, 0, 2, 0)]}


def mark(col, x, y, z, high, text="SC", thick=0.02):
    """The small mark of a model of our own: `text` lying on a top face at z, its middle at x, y, `high` mm
    high. It stands out by `thick`, 0.02 mm: seen, and too thin to matter to a height."""
    s, wide = high / 4, 2.9
    x0, y0, w = x - ((len(text) - 1) * wide + 2) * s / 2, y - high / 2, 0.16 * high / 2
    out = []
    for k, c in enumerate(text):
        for a, b, c2, d in (PLAIN if high < 1 and c in PLAIN else LETTERS)[c]:
            p, q = (x0 + (k * wide + a) * s, y0 + b * s), (x0 + (k * wide + c2) * s, y0 + d * s)
            l = math.hypot(q[0] - p[0], q[1] - p[1])
            ux, uy = (q[0] - p[0]) / l * w, (q[1] - p[1]) / l * w
            poly = [(p[0] - ux + uy, p[1] - uy - ux), (q[0] + ux + uy, q[1] + uy - ux), (q[0] + ux - uy, q[1] + uy + ux), (p[0] - ux - uy, p[1] - uy + ux)]
            out.append(plate(col, poly, z, z + thick))
    return out


def write(path, name, what, solids, colours):
    """Write the solids as one STEP part (AP214), each in its colour {name: (r, g, b)}."""
    L, same = [], {}

    def e(s):
        # Directions repeat endlessly in boxes: each is written once.
        if s.startswith(("DIRECTION", "VECTOR")):
            if s not in same:
                L.append(s)
                same[s] = f"#{len(L)}"
            return same[s]
        L.append(s)
        return f"#{len(L)}"

    def pt(p): return e("CARTESIAN_POINT('',(%s))" % ",".join(f"{c + 0:.4f}" for c in p))
    def dr(v): return e("DIRECTION('',(%s))" % ",".join(f"{c + 0:.4f}" if abs(c) > 1e-9 else "0." for c in v))
    def sub(a, b): return [p - q for p, q in zip(a, b)]
    def cross(a, b): return [a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]]
    def unit(a):
        d = sum(c * c for c in a) ** .5; return [c / d for c in a]

    def newell(ps):
        s = [0, 0, 0]
        for a, b in zip(ps, ps[1:] + ps[:1]):
            s = [p + q for p, q in zip(s, cross(a, b))]
        return s

    def solid(a, b):
        """The prism as a boundary with shared vertices and edges (OpenCascade wants them shared to make a solid)."""
        n = len(a); P = a + b
        faces = [list(range(n)), [n + k for k in reversed(range(n))]] + [[k, n + k, n + (k+1) % n, (k+1) % n] for k in range(n)]
        c = [sum(p[k] for p in P) / len(P) for k in range(3)]
        if sum(p * q for p, q in zip(newell([P[k] for k in faces[0]]), sub(a[0], c))) < 0:
            faces = [f[::-1] for f in faces]
        V = [pt(p) for p in P]; vx = [e(f"VERTEX_POINT('',{v})") for v in V]; ed = {}
        def edge(i, j):
            if (j, i) in ed: return e(f"ORIENTED_EDGE('',*,*,{ed[j, i]},.F.)")
            if (i, j) not in ed:
                ln = e(f"LINE('',{V[i]},{e(f'VECTOR(chr,{dr(unit(sub(P[j], P[i])))},1.)'.replace('chr', chr(39) * 2))})")
                ed[i, j] = e(f"EDGE_CURVE('',{vx[i]},{vx[j]},{ln},.T.)")
            return e(f"ORIENTED_EDGE('',*,*,{ed[i, j]},.T.)")
        fs = []
        for f in faces:
            lp = e("EDGE_LOOP('',(%s))" % ",".join([edge(i, j) for i, j in zip(f, f[1:] + f[:1])]))
            ps = [P[k] for k in f]
            ax = e(f"AXIS2_PLACEMENT_3D('',{V[f[0]]},{dr(unit(newell(ps)))},{dr(unit(sub(ps[1], ps[0])))})")
            fs.append(e(f"ADVANCED_FACE('',({e(f'FACE_OUTER_BOUND({chr(39)*2},{lp},.T.)')}),{e(f'PLANE({chr(39)*2},{ax})')},.T.)"))
        return e(f"MANIFOLD_SOLID_BREP('',{e('CLOSED_SHELL({0},({1}))'.format(chr(39)*2, ','.join(fs)))})")

    app = e("APPLICATION_CONTEXT('automotive design')")
    e(f"APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,{app})")
    prod = e(f"PRODUCT('{name}','{name}','',({e(f'PRODUCT_CONTEXT({chr(39)*2},{app},{chr(39)}mechanical{chr(39)})')}))")
    form = e(f"PRODUCT_DEFINITION_FORMATION('','',{prod})")
    pdef = e(f"PRODUCT_DEFINITION('design','',{form},{e(f'PRODUCT_DEFINITION_CONTEXT({chr(39)}part definition{chr(39)},{app},{chr(39)}design{chr(39)})')})")
    shape = e(f"PRODUCT_DEFINITION_SHAPE('','',{pdef})")
    mm = e("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))")
    rad = e("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))")
    sr = e("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())")
    unc = e(f"UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-05),{mm},'distance_accuracy_value','')")
    ctx = e(f"(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT(({unc}))GLOBAL_UNIT_ASSIGNED_CONTEXT(({mm},{rad},{sr}))REPRESENTATION_CONTEXT('',''))")
    org = e(f"AXIS2_PLACEMENT_3D('',{pt((0, 0, 0))},{dr((0, 0, 1))},{dr((1, 0, 0))})")
    psa = {}
    for k, c in colours.items():
        rgb = e("COLOUR_RGB('',%.3f,%.3f,%.3f)" % c)
        fas = e(f"FILL_AREA_STYLE('',({e(f'FILL_AREA_STYLE_COLOUR({chr(39)*2},{rgb})')}))")
        sfa = e(f"SURFACE_STYLE_FILL_AREA({fas})")
        sss = e(f"SURFACE_SIDE_STYLE('',({sfa}))")
        ssu = e(f"SURFACE_STYLE_USAGE(.BOTH.,{sss})")
        psa[k] = e(f"PRESENTATION_STYLE_ASSIGNMENT(({ssu}))")
    bs, st = [], []
    for col, a, b in solids:
        s = solid(a, b); bs.append(s); st.append(e(f"STYLED_ITEM('',({psa[col]}),{s})"))
    rep = e(f"ADVANCED_BREP_SHAPE_REPRESENTATION('',({org},{','.join(bs)}),{ctx})")
    e(f"SHAPE_DEFINITION_REPRESENTATION({shape},{rep})")
    e(f"MECHANICAL_DESIGN_GEOMETRIC_PRESENTATION_REPRESENTATION('',({','.join(st)}),{ctx})")
    with open(path, "w") as f:
        f.write(f"ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('{what}'),'2;1');\n"
                f"FILE_NAME('{name}.step','2026-12-26T00:00:00',('SourceCraft'),('hardcraft.ai'),'','','');\n"
                "FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));\nENDSEC;\nDATA;\n")
        f.writelines(f"#{k}={s};\n" for k, s in enumerate(L, 1))
        f.write("ENDSEC;\nEND-ISO-10303-21;\n")
