"""Times kento on the bench's artworks, and records what it traced.

    python3 -I -B bench/run.py [--kento PATH] [--repeat N] [artwork ...]

For each artwork (all of them by default) and each of its four levels, it runs `kento trace` on the original N
times (3 by default) and records the best and the median wall-clock seconds, the trace's bytes, whether its
SHA-256 is that of comic-spec's committed trace, and the colour and structure `kento score` gives it. kento's time
covers all of a trace: decoding the full original, rectifying it, sorting the inks and fitting the curves.

The table goes to standard output and `target/bench/results.csv`. The originals are fetched once into
`target/bench/originals/`.
"""
import argparse
import csv
import hashlib
import json
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))   # run with -I, which leaves the script's folder out
from originals import HERE, ROOT, chosen, original


def timed(command: list[str]) -> float:
    start = time.perf_counter()
    done = subprocess.run(command, capture_output=True)
    seconds = time.perf_counter() - start
    if done.returncode != 0:
        raise SystemExit(f"{' '.join(map(str, command))}: {done.stderr.decode().strip()}")
    return seconds


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("artwork", nargs="*", help="an artwork in bench/artworks.json; all of them if none")
    parser.add_argument("--kento", default=str(ROOT / "target" / "release" / "kento"), metavar="PATH",
                        help="the kento to run; target/release/kento if not given")
    parser.add_argument("--repeat", type=int, default=3, metavar="N", help="how many times to time each trace")
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be at least 1")
    try:
        ran = subprocess.run([args.kento, "--version"], capture_output=True).returncode == 0
    except OSError:
        ran = False
    if not ran:
        parser.error(f"{args.kento} doesn't run")

    rows = []
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        for art in chosen(args.artwork):
            source = original(art)
            traces = []
            for level, given in art["levels"].items():
                settings = HERE / given["settings"]
                trace = work / f"{art['name']}-{level}.json"
                times = [timed([args.kento, "trace", settings, source, "-o", trace]) for _ in range(args.repeat)]
                text = trace.read_bytes()
                row = {"artwork": art["name"], "level": level, "best": round(min(times), 3),
                       "median": round(statistics.median(times), 3), "bytes": len(text),
                       "matches": hashlib.sha256(text).hexdigest() == given["trace_sha256"]}
                rows.append(row)
                traces.append(trace)
            # every level's settings sort the same pixels, so one score call reads the original once for all four
            first = HERE / next(iter(art["levels"].values()))["settings"]
            said = subprocess.run([args.kento, "score", first, source, *traces], check=True, capture_output=True,
                                  text=True).stdout.splitlines()
            for row, line in zip(rows[-len(traces):], said):
                score = json.loads(line)
                row["colour"], row["structure"] = score["colour"], score["structure"]
            for row in rows[-len(traces):]:
                print(line_of(row), flush=True)

    out = ROOT / "target" / "bench" / "results.csv"
    out.parent.mkdir(parents=True, exist_ok=True)
    with out.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)
    total = sum(r["best"] for r in rows)
    print(f"{len(rows)} traces, {total:.1f} s at best in all, "
          f"{sum(r['matches'] for r in rows)} the same as comic-spec's; written to {out.relative_to(ROOT)}")
    return 0 if all(r["matches"] for r in rows) else 1


def line_of(row: dict) -> str:
    return (f"{row['artwork']:22} {row['level']:6} {row['best']:7.3f} s  {row['bytes']:9,} bytes  "
            f"colour {row['colour']:6.2f}  structure {row['structure']:.4f}  "
            + ("same" if row["matches"] else "DIFFERS"))


if __name__ == "__main__":
    sys.exit(main())
