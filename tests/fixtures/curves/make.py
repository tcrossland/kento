"""Writes the loops comic-spec's Python finds in the grids `kento pixels` makes, and their corners and cubics, for
each case in cases.txt.

    python3 -I -B make.py <trace_art.py> <kento>

`tests/fixtures/README.md` says which trace_art.py, and how to get it.

Python's `x**2` calls the platform's `pow`, which on macOS is not always correctly rounded, so two squares in the
fit are written as products first, as kento computes them; a trace_art.py that already does so is used as it is.
"""
import json
import struct
import subprocess
import sys
import tempfile
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent

SQUARES = (
    ("        d = (q[0] - p[0])**2 + (q[1] - p[1])**2\n",
     "        dx, dy = q[0] - p[0], q[1] - p[1]\n        d = dx*dx + dy*dy\n"),
    ("        den = q1[0]**2 + q1[1]**2 + (q[0] - p[0])*q2[0] + (q[1] - p[1])*q2[1]\n",
     "        den = q1[0]*q1[0] + q1[1]*q1[1] + (q[0] - p[0])*q2[0] + (q[1] - p[1])*q2[1]\n"),
)
source = Path(sys.argv[1]).read_text()
for power, product in SQUARES:
    if product not in source:
        assert source.count(power) == 1, f"trace_art.py has no line {power.strip()!r} to change"
        source = source.replace(power, product)
tracer = types.ModuleType("trace_art")
tracer.__file__ = sys.argv[1]
sys.modules["trace_art"] = tracer   # the dataclass in it looks its module up by name
exec(compile(source, sys.argv[1], "exec"), tracer.__dict__)

for line in (HERE / "cases.txt").read_text().splitlines():
    case, original = line.split()
    settings_file = HERE / case / "settings.json"
    settings = json.loads(settings_file.read_text())
    curves = settings["curves"]
    # each layer's place in the trace, its name, its grid, the level it is traced at and its tolerance
    layers = [(place, name, "blocks", place, curves["tolerance"]) for place, name in enumerate(settings["names"])
              if place]
    for mask in ("line", "spray"):
        if mask in curves:
            layers.append((len(layers) + 1, mask, mask, 1, curves[mask]["tolerance"]))
    # the focus, as `trace` takes it: no boxes unless it is finer
    focus = curves.get("focus", {"boxes": [], "detail": 1})
    detail = focus["detail"]
    fw, fh = settings["frame"]
    with tempfile.TemporaryDirectory() as grids:
        subprocess.run([sys.argv[2], "pixels", settings_file, HERE.parent / original, "-o", grids], check=True)
        for place, name, grid, level, tolerance in layers:
            # kento's own header: `P5`, the width and height, and the largest value, a line each
            _, size, _, pixels = Path(grids, f"{grid}.pgm").read_bytes().split(b"\n", 3)
            width, height = map(int, size.split())
            rows = [pixels[y*width:(y + 1)*width] for y in range(height)]
            found = tracer.loops(rows, level)
            text = "".join(" ".join(f"{x},{y}" for x, y in loop) + "\n" for loop in found)
            (HERE / case / f"1-loops-{place}-{name}.txt").write_text(text)
            # the boxes in the grid's pixels, as `focused` scales them
            kx, ky = width/fw, height/fh
            boxes = [(x0*kx, y0*ky, x1*kx, y1*ky) for x0, y0, x1, y1 in focus["boxes"]] if detail != 1 else []
            sharp, fitted = [], []
            for loop in found:
                pts = tracer.midpoints(loop)
                # `outline` looks for no corners in a loop of 2*TANGENT points or fewer
                sharp.append(" ".join(map(str, tracer.corners(pts))) if len(pts) > 2*tracer.TANGENT else "-")
                cubics = tracer.outline(loop, tolerance, boxes, detail) if boxes else tracer.outline(loop, tolerance)
                fitted.append(" ".join(",".join(struct.pack(">d", v).hex() for p in c for v in p) for c in cubics))
            (HERE / case / f"2-corners-{place}-{name}.txt").write_text("".join(f"{line}\n" for line in sharp))
            (HERE / case / f"3-cubics-{place}-{name}.txt").write_text("".join(f"{line}\n" for line in fitted))
