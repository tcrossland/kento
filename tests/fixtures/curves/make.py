"""Writes what comic-spec's Python makes of the grids `kento pixels` makes, for each case in cases.txt: the loops
it finds, their corners and cubics, and the traces its `document` writes.

    python3 -I -B make.py <trace_art.py> <kento>

`tests/fixtures/README.md` says which trace_art.py, and how to get it.

Python's `x**2` calls the platform's `pow`, which on macOS is not always correctly rounded, so two squares in the
fit, and the detail's square in `trace` and `layers`, are written as products first, as kento computes them; a
trace_art.py that already does so is used as it is.

Each case has four traces: `trace-<decimals>.json` without a focus and `trace-<decimals>-focus.json` with one, at 0
and 1 decimals. The focus is the case's own, or else `focus.json`.

The cases in `SEARCHED` also have the traces comic-spec's `within` finds for a budget, `budget-<n>.json`, made with
its own `within`, `coarser` and `sizes`, and `budgets.json` lists each search: its case, its curves settings for
kento, its budget and finest coarseness, and the `by` and trace found, or the coarsest trace's length if that is
over the budget.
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
    # a trace_art.py from after comic-spec squared by multiplying has neither form as it stands here
    if power in source:
        assert source.count(power) == 1, f"trace_art.py has {power.strip()!r} more than once"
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


@dataclass(frozen=True)
class Searched:
    """The parts of an `Artwork` that `within`, `layers` and comic-spec's own `sizes` read. Each width is 1,000, so
    `sizes`' `round(value*width/1000, 3)` is the value itself, in pixels, and kento is given the same numbers."""
    name: str
    frame: tuple
    grid: int
    decimals: int
    focus: tuple
    focus_detail: float
    line: str | None
    spray: str | None
    tolerance: float
    key_tolerance: float
    min_area: float
    key_min_area: float
    spray_min_area: float
    coarseness: float
    fills_width: int = 1000
    key_width: int = 1000
    median: float = 0   # windows `sizes` works out too, none of which tracing reads
    mode: float = 0
    key_smooth: float = 0
    key_window: float = 0


own_sizes = tracer.sizes
tracer.sizes = lambda art: (own_sizes(art) if isinstance(art, Searched) else
                            art.finest if art.coarseness == 1 else art.sizes)

# The searches: for each case, its coarseness and the finest a search tries, as comic-spec's `found_levels` sets
# them (its levels' steps over `high`, and `FINER`), each searched with three budgets: the finest trace's length,
# halfway to the coarsest's, and one byte under the coarsest's
SEARCHED = {"png-line-spray": ((1.4, .25), (1.0, 1.0)), "png-discs": ((1.0, 1.0),), "jpeg-only": ((2.0, .25),)}


def searches(case, settings, grids):
    """`within` on the case's grids, each search's entry for `budgets.json` and its trace, if it finds one."""
    curves = settings["curves"]
    overs = {name: curves[name] for name in ("line", "spray") if name in curves}
    tolerances = {over["tolerance"] for over in overs.values()}
    assert len(tolerances) <= 1, "Python traces the line and the spray to one tolerance"
    sized = [curves["tolerance"], curves["min_area"], *tolerances, *(o["min_area"] for o in overs.values())]
    assert all(round(v, 3) == v for v in sized), "a size `sizes` would round"
    focus = curves.get("focus")
    px = tracer.Pixels(tuple(zip(settings["names"], settings["inks"])), grids["blocks"],
                       tuple((name, grids[name]) for name in overs))
    out = []
    for coarseness, finest in SEARCHED[case]:
        art = Searched(
            name=case, frame=tuple(settings["frame"]), grid=curves["grid"], decimals=1,
            focus=tuple(map(tuple, focus["boxes"])) if focus else (), focus_detail=focus["detail"] if focus else 1,
            line=overs.get("line", {}).get("fill"), spray=overs.get("spray", {}).get("fill"),
            tolerance=curves["tolerance"], key_tolerance=next(iter(tolerances), 0), min_area=curves["min_area"],
            key_min_area=overs.get("line", {}).get("min_area", 0),
            spray_min_area=overs.get("spray", {}).get("min_area", 0), coarseness=coarseness)
        # kento's settings for the same: the sizes at a coarseness of 1, the coarseness, and each speck as
        # `layers` works it out from the finest sizes
        finest_sizes = tracer.sizes(tracer.dataclasses.replace(art, coarseness=1))
        given = {"grid": art.grid, "decimals": art.decimals, "coarseness": coarseness,
                 "tolerance": curves["tolerance"], "min_area": curves["min_area"]}
        if focus:
            given["focus"] = focus
        for name, over in overs.items():
            speck = getattr(finest_sizes, f"{'key' if name == 'line' else 'spray'}_min_area")*tracer.FOCUS_SPECK
            given[name] = {"fill": over["fill"], "tolerance": over["tolerance"], "min_area": over["min_area"],
                           "speck": speck}
        weigh = lambda by: len(tracer.document(tracer.coarser(art, by), px))
        coarsest, finest_weight = weigh(8.0), weigh(finest)
        for budget in (finest_weight, (finest_weight + coarsest)//2, coarsest - 1):
            entry = {"case": case, "curves": given, "budget": budget, "finest": finest}
            try:
                text, by = tracer.within(art, px, budget, finest=finest)
            except SystemExit:
                out.append(({**entry, "coarsest": coarsest}, None))
                continue
            out.append(({**entry, "by": by, "trace": f"budget-{len(out)}.json"}, text))
    return out


listed = []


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
        if case in SEARCHED:
            for entry, text in searches(case, settings, grids):
                listed.append(entry)
                if text is not None:
                    (HERE / case / entry["trace"]).write_text(text)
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
(HERE / "budgets.json").write_text(json.dumps(listed, indent=1) + "\n")
