"""Writes the gallery's source into `target/site/`: the hand-written pages in `site/`, and for each artwork in the
bench a page with its original, rectified as kento sees it, beside its trace at each level.

    python3 -I -B bench/gallery.py [--kento PATH] [artwork ...]

Each artwork's original is fetched as `run.py` fetches it. Its traces are made by `kento trace` with the bench's
settings; one that isn't byte for byte comic-spec's committed trace is reported, and its page says so, but the
gallery is still written (`run.py` is the check that fails). The scan is `kento rectify` at the frame's size, as
PNG; each trace is `kento svg`'s. A run that stops part way leaves `target/site/` part written. Then, from the
repository:

    target/site-venv/bin/zensical build --strict -f target/site/zensical.toml

writes the site to `target/site/build/`.
"""
import argparse
import hashlib
import html
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))   # run with -I, which leaves the script's folder out
from originals import HERE, ROOT, chosen, manifest, original, png

SITE = ROOT / "site"
OUT = ROOT / "target" / "site"
TRACING_PAGE = "../../.."   # the tracing page, from an artwork's page at docs/artworks/<name>/


def kento(args: argparse.Namespace, *rest: object) -> str:
    done = subprocess.run([args.kento, *map(str, rest)], capture_output=True, text=True)
    if done.returncode != 0:
        raise SystemExit(f"kento {' '.join(map(str, rest))}: {done.stderr.strip()}")
    return done.stdout


def title(art: dict) -> str:
    """The work's title: the first italic in its credit, without its original-language title in brackets, and
    which sheet it is when the artwork is one sheet of a triptych."""
    work = art["work"]
    found = re.search(r"\*([^*]+)\*", work)
    said = re.sub(r"\s*\([^)]*\)$", "", found.group(1)) if found else work.split(",")[0]
    sheet = re.search(r"-(left|centre|right)$", art["name"])
    return f"{said}, {sheet.group(1)} sheet" if sheet else said


def artist(work: str) -> str:
    return work.split(",")[0]


def linked(text: str) -> str:
    """A credit's `<https://…>` written as a Markdown link."""
    return re.sub(r"<(https?://[^>]+)>", r"[\1](\1)", text)


def page(art: dict, levels: dict[str, dict], commit: str) -> str:
    name = art["name"]
    frame = levels["rough"]["frame"]
    tabs = []
    for level, got in levels.items():
        tabs.append(f'=== "{level.capitalize()}"\n\n'
                    f'    <div class="pair" markdown>\n'
                    f'    ![{title(art)}, rectified as kento sees it](scan.png){{ width="{frame[0]}" }}\n'
                    f'    ![The {level} trace]({level}.svg){{ width="{frame[0]}" }}\n'
                    f'    </div>\n\n'
                    f'    {got["bytes"]:,} bytes of trace, colour {got["colour"]:.2f}, structure '
                    f'{got["structure"]:.4f}. [The settings]({name}-{level}.json)\n'
                    + ("" if got["same"] else
                       "\n    This trace differs from the one comic-spec has committed for these settings, which was made with "
                       "the release of kento it pins: [a later release may trace differently]"
                       "(https://github.com/tcrossland/kento#why-it-gives-the-same-bytes-everywhere).\n"))
    return f"""# {title(art)}

{artist(art['work'])}. The original, rectified as kento sees it, beside kento's trace at each of four levels of
detail. Each trace is drawn in its own few flat inks.

{chr(10).join(tabs)}
Colour and structure are what `kento score` gives the trace against the original: colour is the root mean square
difference in CIELAB times 100, and structure is (1 − SSIM)/2. Both are 0 for a perfect copy. The
[README](https://github.com/tcrossland/kento#try-it) says more.

## Trace it yourself

Save the [original]({art['url']}) from the museum and open the file in the [tracing page]({TRACING_PAGE}/), then
open a level's settings there with **Open settings**. The page traces it as on this page, byte for byte.

## Credits

- **Work:** {art['work']}
- **Source:** {linked(art['source'])}
- **Licence:** {art['licence']}
- **Settings:** comic-spec's, at commit
  [`{commit[:7]}`](https://github.com/tcrossland/comic-spec/tree/{commit}), exported by kento's `bench/export.py`.
"""


def index(arts: list[dict]) -> str:
    cards = "\n".join(f'<a class="card" href="{a["name"]}/">'
                      f'<img src="{a["name"]}/rough.svg" alt="{html.escape(title(a))}, traced" loading="lazy">'
                      f'<span>{html.escape(title(a))}</span><small>{html.escape(artist(a["work"]))}</small></a>'
                      for a in arts)
    return f"""# Gallery

{len(arts)} paintings and prints in the public domain, each traced by kento at four levels of detail with the
settings [comic-spec](https://github.com/tcrossland/comic-spec) uses for it. Each page shows the original beside
its traces, with their sizes and scores.

<div class="cards">
{cards}
</div>
"""


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("artwork", nargs="*", help="an artwork in bench/artworks.json; all of them if none")
    parser.add_argument("--kento", default=str(ROOT / "target" / "release" / "kento"), metavar="PATH",
                        help="the kento to run; target/release/kento if not given")
    args = parser.parse_args()
    arts = chosen(args.artwork)
    commit = manifest()["comic-spec"]

    if OUT.exists():
        shutil.rmtree(OUT)
    shutil.copytree(SITE, OUT)
    gallery = OUT / "docs" / "artworks"
    for art in arts:
        name, source = art["name"], original(art)
        folder = gallery / name
        folder.mkdir(parents=True)
        levels, traces = {}, []
        for level, given in art["levels"].items():
            settings = HERE / given["settings"]
            trace = folder / f"{level}.json"
            kento(args, "trace", settings, source, "-o", trace)
            same = hashlib.sha256(trace.read_bytes()).hexdigest() == given["trace_sha256"]
            if not same:
                print(f"warning: {name} {level}: the trace isn't comic-spec's", file=sys.stderr, flush=True)
            kento(args, "svg", trace, "-o", folder / f"{level}.svg")
            shutil.copy(settings, folder / f"{name}-{level}.json")
            levels[level] = {"bytes": trace.stat().st_size, "same": same,
                             "frame": json.loads(settings.read_text())["frame"]}
            traces.append(trace)
        first = HERE / art["levels"]["rough"]["settings"]
        for (level, got), line in zip(levels.items(), kento(args, "score", first, source, *traces).splitlines()):
            score = json.loads(line)
            got["colour"], got["structure"] = score["colour"], score["structure"]
        w, h = levels["rough"]["frame"]
        kento(args, "rectify", first, source, "-o", folder / "scan.ppm", "--size", f"{w}x{h}")
        (folder / "scan.png").write_bytes(png((folder / "scan.ppm").read_bytes()))
        for leftover in (*traces, folder / "scan.ppm"):
            leftover.unlink()
        (folder / "index.md").write_text(page(art, levels, commit))
        print(name, flush=True)
    (gallery / "index.md").write_text(index(arts))
    print(f"{len(arts)} artworks written to {OUT.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
