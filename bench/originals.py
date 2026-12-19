"""The bench's artworks and their originals: the manifest `export.py` writes, and each original fetched once from
its museum into `target/bench/originals/`, kept under its SHA-256 and refused if it has another."""
import hashlib
import json
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CACHE = ROOT / "target" / "bench" / "originals"
MOST_BYTES = 512 << 20   # what kento reads of an original at most


def manifest() -> dict:
    return json.loads((HERE / "artworks.json").read_text())


def chosen(names: list[str]) -> list[dict]:
    """The manifest's artworks named, in its order, or all of them; a name it lacks is refused."""
    artworks = manifest()["artworks"]
    unknown = set(names) - {a["name"] for a in artworks}
    if unknown:
        raise SystemExit(f"not in bench/artworks.json: {', '.join(sorted(unknown))}")
    return [a for a in artworks if not names or a["name"] in names]


def original(art: dict) -> Path:
    """The artwork's original, fetched if the cache lacks it."""
    path = CACHE / art["sha256"]
    if path.is_file():
        return path
    CACHE.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(art["url"], headers={"User-Agent": "kento-bench"})
    with urllib.request.urlopen(request, timeout=120) as response:
        data = response.read(MOST_BYTES + 1)
    if len(data) > MOST_BYTES:
        raise SystemExit(f"{art['name']}: {art['url']} is over {MOST_BYTES} bytes")
    digest = hashlib.sha256(data).hexdigest()
    if digest != art["sha256"]:
        raise SystemExit(f"{art['name']}: {art['url']} has SHA-256 {digest}, not {art['sha256']}")
    part = path.with_name(path.name + ".part")   # written whole, then moved: a stopped run leaves no half file
    part.write_bytes(data)
    part.replace(path)
    return path


def png(ppm: bytes) -> bytes:
    """A binary PPM, as `kento rectify` writes it, as a PNG: 8-bit RGB, each row filtered by the pixel to its
    left (PNG's Sub), which packs a scan smaller than no filter does."""
    import struct
    import zlib
    import re
    header = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", ppm)   # one whitespace byte, then the pixels
    if header is None:
        raise ValueError("not an 8-bit binary PPM")
    w, h, pixels = int(header.group(1)), int(header.group(2)), ppm[header.end():]
    if len(pixels) != w*h*3:
        raise ValueError(f"a {w} × {h} PPM holds {len(pixels)} bytes of pixels")

    def sub(row: bytes) -> bytes:
        return b"\1" + bytes((a - b) & 255 for a, b in zip(row, b"\0\0\0" + row[:-3]))
    rows = b"".join(sub(pixels[y*w*3:(y + 1)*w*3]) for y in range(h))

    def chunk(kind: bytes, body: bytes) -> bytes:
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))
