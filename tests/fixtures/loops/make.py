"""Writes the loops comic-spec's Python finds in the grids `kento pixels` makes, for each case in cases.txt.

    python3 -I -B make.py <trace_art.py> <kento>

`tests/fixtures/README.md` says which trace_art.py, and how to get it.
"""
import importlib.util
import json
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent

spec = importlib.util.spec_from_file_location("trace_art", sys.argv[1])
tracer = importlib.util.module_from_spec(spec)
sys.modules["trace_art"] = tracer   # the dataclass in it looks its module up by name
spec.loader.exec_module(tracer)

for line in (HERE / "cases.txt").read_text().splitlines():
    case, original = line.split()
    settings_file = HERE / case / "settings.json"
    settings = json.loads(settings_file.read_text())
    # each layer's place in the trace, its name, its grid and the level it is traced at
    layers = [(place, name, "blocks", place) for place, name in enumerate(settings["names"]) if place]
    for mask in ("line", "spray"):
        if mask in settings["curves"]:
            layers.append((len(layers) + 1, mask, mask, 1))
    with tempfile.TemporaryDirectory() as grids:
        subprocess.run([sys.argv[2], "pixels", settings_file, HERE.parent / original, "-o", grids], check=True)
        for place, name, grid, level in layers:
            # kento's own header: `P5`, the width and height, and the largest value, a line each
            _, size, _, pixels = Path(grids, f"{grid}.pgm").read_bytes().split(b"\n", 3)
            width, height = map(int, size.split())
            rows = [pixels[y*width:(y + 1)*width] for y in range(height)]
            text = "".join(" ".join(f"{x},{y}" for x, y in loop) + "\n" for loop in tracer.loops(rows, level))
            (HERE / case / f"1-loops-{place}-{name}.txt").write_text(text)
