"""The bench's artworks and their originals: the manifest `export.py` writes, and each original fetched once from
its museum into `target/bench/originals/`, kept under its SHA-256 and refused if it has one not accepted for it."""
import hashlib
import http.client
import json
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CACHE = ROOT / "target" / "bench" / "originals"
MOST_BYTES = 512 << 20   # what kento reads of an original at most
TRIES = 3
AGENT = "kento-bench (https://github.com/tcrossland/kento)"

# Other files a museum has served of the same picture, by the SHA-256 the manifest records. On 2026-12-21 the Met
# served these three with metadata the recorded files lack, and great-wave encoded another way. Each decodes to the
# recorded file's pixels and gives the same traces. They are here because `export.py` rewrites the manifest.
SAME_PICTURE = {
    # great-wave
    "cbb9988f2f18b9180a1cc0cf5dbb0e3bbf8f2e85d17930cf6ca9ab36fac36303":
        ("530cef0c7f4b516e5a0aea566cbf2616711bfde0d2e341bb94b14756094d682a",),
    # grande-jatte-study
    "8a29dffca27e38032e364ca47542759da3e5943be9836311e07e9a5a708c55b0":
        ("451b2653e54c23af9e5062bea0f38abd01345b936fcaedf8649878b6bbda03e3",),
    # madame-x
    "ecab5a2ec286266f190149823b54cbbfb591f8fad7066c1ab86ef21f94fb9aeb":
        ("a0f92ccd4b66a76e7f6ddab6d39fa6dc0454f523cf0d05caeef9c70fa8c6e6c5",),
}


def manifest() -> dict:
    return json.loads((HERE / "artworks.json").read_text())


def chosen(names: list[str]) -> list[dict]:
    """The manifest's artworks named, in its order, or all of them; a name it lacks is refused."""
    artworks = manifest()["artworks"]
    unknown = set(names) - {a["name"] for a in artworks}
    if unknown:
        raise SystemExit(f"not in bench/artworks.json: {', '.join(sorted(unknown))}")
    return [a for a in artworks if not names or a["name"] in names]


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(1 << 20):
            digest.update(chunk)
    return digest.hexdigest()


def accepted(art: dict) -> tuple[str, ...]:
    """The SHA-256s the artwork's original may have: the manifest's, then those of the same picture's other files."""
    return (art["sha256"], *SAME_PICTURE.get(art["sha256"], ()))


def fetched(art: dict) -> bytes:
    """The original's bytes from its museum, with a SHA-256 accepted for it. A dropped connection, a short body, a
    server error or a wrong hash is tried again, up to `TRIES` times; a refusal such as a 404 is not."""
    request = urllib.request.Request(art["url"], headers={"User-Agent": AGENT})
    for attempt in range(1, TRIES + 1):
        try:
            with urllib.request.urlopen(request, timeout=120) as response:
                data = response.read(MOST_BYTES + 1)
            if len(data) > MOST_BYTES:
                raise SystemExit(f"{art['name']}: {art['url']} is over {MOST_BYTES} bytes")
            digest = hashlib.sha256(data).hexdigest()
            if digest in accepted(art):
                return data
            failed = f"it has SHA-256 {digest}, not {' or '.join(accepted(art))}"
        except urllib.error.HTTPError as e:
            if e.code < 500 and e.code not in (408, 429):
                raise SystemExit(f"{art['name']}: {art['url']} can't be fetched: {e}")
            failed = str(e)
        except (OSError, http.client.HTTPException) as e:   # URLError, a timeout or reset, a short body
            failed = f"{type(e).__name__}: {e}"
        if attempt < TRIES:
            time.sleep(5 * attempt)
    raise SystemExit(f"{art['name']}: {art['url']} failed {TRIES} times; the last: {failed}")


def original(art: dict) -> Path:
    """The artwork's original, fetched unless the cache holds a file accepted for it, its SHA-256 checked again."""
    for digest in accepted(art):
        path = CACHE / digest
        if path.is_file() and sha256(path) == digest:
            return path
    CACHE.mkdir(parents=True, exist_ok=True)
    data = fetched(art)
    path = CACHE / hashlib.sha256(data).hexdigest()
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
