"""Writes what comic-spec's Python makes of the grids `kento pixels` makes, for each case in cases.txt: the loops
it finds, their corners and cubics, and the traces its `document` writes.

    python3 -I -B make.py <trace_art.py> <kento>

`tests/fixtures/README.md` says which trace_art.py, and how to get it.

Python's `x**2` calls the platform's `pow`, which on macOS is not always correctly rounded, so two squares in the
fit, and the detail's square in `trace` and `layers`, are written as products first, as kento computes them; a
trace_art.py that already does so is used as it is.

Each case has four traces: `trace-<decimals>.json` without a focus and `trace-<decimals>-focus.json` with one, at 0
and 1 decimals. The focus is the case's own, or else `focus.json`.
"""
import json
import struct
import subprocess
import sys
import tempfile
import types
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent

SQUARES = (
    ("        d = (q[0] - p[0])**2 + (q[1] - p[1])**2\n",
     "        dx, dy = q[0] - p[0], q[1] - p[1]\n        d = dx*dx + dy*dy\n"),
    ("        den = q1[0]**2 + q1[1]**2 + (q[0] - p[0])*q2[0] + (q[1] - p[1])*q2[1]\n",
     "        den = q1[0]*q1[0] + q1[1]*q1[1] + (q[0] - p[0])*q2[0] + (q[1] - p[1])*q2[1]\n"),
    ("    least = min_area/detail**2 if", "    least = min_area/(detail*detail) if"),
    ("min_area)/art.focus_detail**2,", "min_area)/(art.focus_detail*art.focus_detail),"),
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


@dataclass(frozen=True)
class Art:
    """The parts of an `Artwork` that `layers` and `document` read, with its sizes given in pixels, not worked out."""
    frame: tuple
    grid: int
    decimals: int
    focus: tuple
    focus_detail: float
    line: str | None
    spray: str | None
    sizes: types.SimpleNamespace
    finest: types.SimpleNamespace   # what `layers` takes a line's and a spray's least area from
    coarseness: float = 2           # so that `layers` asking for the finest, at 1, can be told apart


tracer.sizes = lambda art: art.finest if art.coarseness == 1 else art.sizes


def document(settings, grids, decimals, focus):
    """The trace Python's `document` writes from the grids, at `decimals` places and with `focus`, if any."""
    curves = settings["curves"]
    overs = {name: curves[name] for name in ("line", "spray") if name in curves}
    tolerances = {over["tolerance"] for over in overs.values()}
    assert len(tolerances) <= 1, "Python traces the line and the spray to one tolerance"
    # kento takes a line's or a spray's least area as given; `layers` takes the greater of the level's least over
    # the detail's square and the finest level's, so the given one is the finest's, or none is
    finest = {f"{name}_min_area": over.get("least", 0) for name, over in overs.items()}
    if focus:
        for name, over in overs.items():
            least = over.get("least")
            assert least is None or least >= over["min_area"]/(focus["detail"]*focus["detail"]), name
    art = Art(
        frame=tuple(settings["frame"]), grid=curves["grid"], decimals=decimals,
        focus=tuple(map(tuple, focus["boxes"])) if focus else (), focus_detail=focus["detail"] if focus else 1,
        line=overs.get("line", {}).get("fill"), spray=overs.get("spray", {}).get("fill"),
        sizes=types.SimpleNamespace(
            tolerance=curves["tolerance"], min_area=curves["min_area"],
            key_tolerance=next(iter(tolerances), None),
            key_min_area=overs.get("line", {}).get("min_area"), spray_min_area=overs.get("spray", {}).get("min_area")),
        finest=types.SimpleNamespace(key_min_area=finest.get("line_min_area"),
                                     spray_min_area=finest.get("spray_min_area")))
    px = tracer.Pixels(tuple(zip(settings["names"], settings["inks"])), grids["blocks"],
                       tuple((name, grids[name]) for name in overs))
    return tracer.document(art, px)


lent = json.loads((HERE / "focus.json").read_text())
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
    with tempfile.TemporaryDirectory() as made:
        subprocess.run([sys.argv[2], "pixels", settings_file, HERE.parent / original, "-o", made], check=True)
        grids = {}
        for grid in dict.fromkeys(grid for _, _, grid, _, _ in layers):
            # kento's own header: `P5`, the width and height, and the largest value, a line each
            _, size, _, pixels = Path(made, f"{grid}.pgm").read_bytes().split(b"\n", 3)
            width, height = map(int, size.split())
            grids[grid] = tuple(pixels[y*width:(y + 1)*width] for y in range(height))
        for decimals in (0, 1):
            for suffix, focused in (("", None), ("-focus", settings["curves"].get("focus") or lent)):
                (HERE / case / f"trace-{decimals}{suffix}.json").write_text(document(settings, grids, decimals, focused))
        for place, name, grid, level, tolerance in layers:
            rows = grids[grid]
            width, height = len(rows[0]), len(rows)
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
