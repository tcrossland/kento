"""Writes the bench's settings and manifest from comic-spec at one commit: for each public-domain artwork it
traces, kento's settings at each of its four levels, `settings/<artwork>-<level>.json`, and `artworks.json`, which
names each original, its source and licence, and the SHA-256 of comic-spec's committed trace at each level.

    python3 -I -B bench/export.py <comic-spec checkout> <commit>

It reads comic-spec's `scripts/trace_art.py`, `scripts/artworks.toml`, `src/comicspec/art/README.md` and the
committed traces from the commit's objects with `git show`, so the checkout's working tree is left alone. The
settings are made by trace_art.py's own functions, as its tracing does: `pixel_settings` of the entry, then
`curve_settings` of the entry at each level, which is the file it gives `kento curves`. `kento trace` given that
file writes the same trace.
"""
import gzip
import hashlib
import json
import re
import subprocess
import sys
import tomllib
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent

# The artworks comic-spec's README marks public domain with no term still running. Left out: soup-can,
# aneto-caldo and avecrem, which are in copyright; taj-mahal-mist, hirosaki-castle, yomei-gate and
# toshogu-shrine, whose term may still run in the United States; and pop-mona, which has no URL.
KEPT = (
    "great-wave", "mona-lisa", "takiyasha-left", "takiyasha-centre", "takiyasha-right", "red-fuji", "young-woman",
    "wheat-field", "grande-jatte-study", "rhinoceros", "madame-x", "sudden-shower", "glittering-sea",
    "sailing-boats-evening", "sailing-boats-night", "sailing-boats-mist", "harvesters", "mada-primavesi",
    "dance-class",
)


def shown(repo: str, commit: str, path: str) -> bytes:
    return subprocess.run(["git", "-C", repo, "show", f"{commit}:{path}"], check=True, capture_output=True).stdout


def sections(readme: str) -> dict[str, str]:
    """The art README's sections by heading."""
    parts = re.split(r"^## (.+)$", readme, flags=re.M)
    return {parts[i].strip(): parts[i + 1] for i in range(1, len(parts), 2)}


def field(section: str, name: str) -> str:
    """A bullet's text, `- **Name:** …`, joined onto one line."""
    found = re.search(rf"^- \*\*{name}:\*\* (.*?)(?=^- \*\*|^\S|\Z)", section, flags=re.M | re.S)
    if found is None:
        raise ValueError(f"no {name} in {section[:60]!r}")
    return " ".join(found.group(1).split())


def credited(readme: dict[str, str], name: str, key: str) -> str:
    """A field of the artwork's README section, with a reference to another section followed: a trace's section
    may say its work is "the same print as `great-wave.jpg`, above", or its source "the same object and the same
    file as `takiyasha-left.*.trace.json.gz`". A sheet of a triptych keeps its own words after the whole work's
    first sentence."""
    own = field(readme[f"{name}.*.trace.json.gz"], key)
    named = re.search(r"`([^`]+)`", own)
    if named is None or named.group(1) not in readme or not re.search(r"\b(same|as for|see)\b", own):
        return own
    theirs = field(readme[named.group(1)], key)
    if own.startswith("the same") or own.startswith(theirs.split(",")[0]) or key != "Work":
        return theirs
    whole = re.split(r"(?<!\bc)\. (?=[A-Z])", theirs)[0].rstrip(".") + "."   # "c. 1844" ends no sentence
    part = re.sub(r";? see `[^`]+`,? above\.?$", "", own).rstrip(".")
    return f"{whole} {part[0].upper()}{part[1:]}."


def main(repo: str, commit: str) -> None:
    commit = subprocess.run(["git", "-C", repo, "rev-parse", "--verify", f"{commit}^{{commit}}"], check=True,
                            capture_output=True, text=True).stdout.strip()
    # trace_art.py reads the entries beside it when it is loaded, so both go where it looks: `scripts/` under a
    # folder of their own in kento's ignored `target/`
    scripts = HERE.parent / "target" / "comic-spec" / commit / "scripts"
    scripts.mkdir(parents=True, exist_ok=True)
    for file in ("trace_art.py", "artworks.toml"):
        (scripts / file).write_bytes(shown(repo, commit, f"scripts/{file}"))
    tracer = types.ModuleType("trace_art")
    tracer.__file__ = str(scripts / "trace_art.py")
    sys.modules["trace_art"] = tracer   # its dataclasses look their module up by name
    exec(compile((scripts / "trace_art.py").read_bytes(), tracer.__file__, "exec"), tracer.__dict__)
    tables = tomllib.loads((scripts / "artworks.toml").read_text())
    readme = sections(shown(repo, commit, "src/comicspec/art/README.md").decode())

    settings_dir = HERE / "settings"
    settings_dir.mkdir(exist_ok=True)
    for old in settings_dir.glob("*.json"):
        old.unlink()
    manifest = []
    for name in KEPT:
        art = tracer.ARTWORKS[name]
        licence = credited(readme, name, "Licence")
        if not licence.startswith(("Public Domain", "CC0 1.0")):   # CC0 dedicates a work to it
            raise ValueError(f"{name}: its licence isn't stated public domain: {licence[:80]}")
        pixel = tracer.pixel_settings(art)
        px = tracer.Pixels(tuple(tracer.laying(art)), ())
        levels = {}
        for level in tracer.LEVELS:
            settings = tracer.curve_settings(tracer.at_level(art, level), px, pixel)
            path = settings_dir / f"{name}-{level}.json"
            path.write_text(json.dumps(settings, allow_nan=False) + "\n")
            trace = gzip.decompress(shown(repo, commit, f"src/comicspec/art/{name}.{level}.trace.json.gz"))
            levels[level] = {"settings": f"settings/{path.name}", "trace_bytes": len(trace),
                             "trace_sha256": hashlib.sha256(trace).hexdigest()}
        manifest.append({"name": name, "kind": tables[name]["kind"], "url": art.url, "sha256": art.sha256,
                         "work": credited(readme, name, "Work"), "source": credited(readme, name, "Source"),
                         "licence": licence,
                         "levels": levels})
    (HERE / "artworks.json").write_text(json.dumps({"comic-spec": commit, "artworks": manifest}, indent=2,
                                                   ensure_ascii=False) + "\n")
    readme_path = HERE / "README.md"
    start, end = "<!-- artworks: written by export.py -->\n", "<!-- end of artworks -->\n"
    text = readme_path.read_text()
    before, rest = text.split(start)
    after = rest.split(end)[1]
    readme_path.write_text(before + start + table(manifest) + end + after)
    print(f"{len(manifest)} artworks, {4*len(manifest)} settings files, from comic-spec {commit[:7]}")


def table(manifest: list[dict]) -> str:
    """The README's table of the artworks: each one's name, work, source and licence, shortened from the
    manifest's sentences, the full ones staying there."""
    rows = ["| Artwork | Work | Source | Licence |", "|---|---|---|---|"]
    for art in manifest:
        work = art["work"]
        title = re.search(r"\*([^*]+)\*", work)
        # the date after the title, which may hold years of its own
        date = re.search(r"\b(?:c\. )?\d{4}(?:–\d{2,4})?\b", work[title.end() if title else 0:])
        said = ", ".join(filter(None, (work.split(", ")[0], title and f"*{title.group(1)}*", date and date.group(0))))
        museum = art["source"].split(",")[0]
        page = re.search(r"<(https?://[^>]+)>", art["source"])
        source = f"[{museum}]({page.group(1)})" if page else museum
        licence = "CC0 1.0" if art["licence"].startswith("CC0") else "Public Domain"
        rows.append(f"| `{art['name']}` | {said} | {source} | {licence} |")
    return "\n".join(rows) + "\n"


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
