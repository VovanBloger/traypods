"""Build the Pages renderer from trusted Rust and versioned v1 model data.

Usage: python tools/pages/base.py <model-packs checkout> <output model.wasm>
The default file and a single revision may coexist. To replace a revision,
remove that revision and add its successor in the same model-packs commit.
"""

import ctypes
import hashlib
import os
from pathlib import Path
import re
import shutil
import stat
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
WASM = ROOT / "model.wasm"
TARGET = "wasm32-unknown-unknown"

# The geometry in the checked-in WASM, in mesh::pack::Family order. These
# hashes are independent of the Windows client's release-specific pins.
DEFAULT = {
    "airpods-max": "7713743dbf4701e3d163628159e346aedae14332214837860d8f334389a50abd",
    "airpods-pro": "6a96effb1db76477a59c8d098c882476325cb0907aa6966d6db25dba9fbd66a2",
    "airpods-classic": "cc464cac03d2fdc64a68c28a21a359ede788a1e00eded60db4b256aa9b3f1175",
    "airpods-open-fit": "cdd9bf187b1053d142c42c244f98f5a24ebffd46dadc0265514a03f603b13388",
    "over-ear": "f24670fa6bfc583191a6712d8dbda8f6a6e17418a0c6ae7ea0ecf5e2cbda91bd",
    "beats-wire": "39aa9179c728504b33fff9f83ac425cd562e1ada56f59ae74ba823bf1a608d5e",
    "beats-hook": "b30a05a8182104d6b40d3ada7ebac4ed26ff1a5615dba26bbdb38bd395fbbfc4",
    "beats-sport": "cc44022b0175085207ddca7b5bbb606baa5eac71329caf66b9e4369ab62c3f8e",
    "beats-in-ear": "21006137afb274bb046d3d2300140d8226b5f5dc3b04984f6a83469b10d944f9",
    "beats-wing": "5855771da17f89722db6158d4279c830cd40d67f21270b1db412879c2735439a",
    "station-mini-2": "7af0143c95ffb2aa29c1246b2d6ae07436888fa5f833eaf106a589bdb079f139",
    "station-max": "0f3dd6bb8a97b40f10b897f61bf48466e7470462a040823b98a87fb8b8277f55",
    "ardor-vault-white": "3f6b4d9e1152f1f4b0c4cf3f43214cea50b7d3809db5fe58d1f60d7982cb0d53",
    "fifine": "91fba6d021e8758943b120e984a273bea65e01a020f6eea9637b28c290fbbce9",
    "monitor": "f5bb5aa8d2c968070f50c65b6160b2c45bb6abe0feccdf75e8c12d3af760f1f5",
}


def checked_stat(path):
    info = path.lstat()
    reparse = getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    if stat.S_ISLNK(info.st_mode) or reparse:
        raise ValueError(f"Links are not allowed: {path!r}")
    return info


def changed_packs(checkout):
    folder = checkout / "v1"
    if not all(stat.S_ISDIR(checked_stat(d).st_mode) for d in (checkout, folder)):
        raise ValueError("Expected a model-packs checkout with a v1 directory")
    seen = set()
    changes = {}
    for path in folder.iterdir():
        if path.suffix.lower() != ".tpmesh":
            continue
        match = re.fullmatch(r"([a-z0-9-]+)-([a-f0-9]{16})\.tpmesh", path.name)
        if not match or match[1] not in DEFAULT:
            raise ValueError(f"Invalid file or unsupported v1 family: {path.name!r}")
        slug = match[1]
        info = checked_stat(path)
        if not stat.S_ISREG(info.st_mode) or not 6 < info.st_size <= 65536:
            raise ValueError(f"Expected a regular v1 pack up to 64 KiB: {slug}")
        data = path.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        if digest[:16] != match[2] or data[:4] != b"TPZ\x01":
            raise ValueError(f"Invalid v1 signature or SHA-256 in {path.name}")
        seen.add(slug)
        if digest == DEFAULT[slug]:
            continue
        if slug in changes:
            raise ValueError(f"Ambiguous v1 revisions for {slug}. Remove the old revision "
                             "and add its replacement in the same commit.")
        changes[slug] = data
    if missing := DEFAULT.keys() - seen:
        raise ValueError(f"Missing v1 families: {sorted(missing)}")
    return changes


def decode(data, family):
    # Same bounded TPZ / LZMS format as app/desktop/src/library/compression.rs.
    size = int.from_bytes(data[4:6], "little")
    if size < 23:
        raise ValueError("Truncated v1 header")
    api = ctypes.WinDLL("cabinet.dll", winmode=0x800)  # LOAD_LIBRARY_SEARCH_SYSTEM32
    handle = ctypes.c_void_p()
    if not api.CreateDecompressor(5, None, ctypes.byref(handle)):  # COMPRESS_ALGORITHM_LZMS
        raise OSError("Cannot create LZMS decompressor")
    try:
        out = ctypes.create_string_buffer(size)
        n = ctypes.c_size_t()
        ok = api.Decompress(handle, data[6:], ctypes.c_size_t(len(data) - 6),
                            out, ctypes.c_size_t(size), ctypes.byref(n))
        if not ok or n.value != size:
            raise ValueError(f"Invalid LZMS data for family {family}")
        magic, ident, parts = struct.unpack_from("<4sBH", out)
        if magic != b"TPM\x01" or ident != family or not 1 <= parts <= 384:
            raise ValueError(f"Invalid v1 geometry header for family {family}")
        return out.raw
    finally:
        api.CloseDecompressor(handle)


def compile_renderer(changes, tmp):
    # Only binary bytes and a fixed-size offset table cross into rustc.
    geometry = bytearray()
    table = bytearray()
    start = 4 * (len(DEFAULT) + 1)
    for family, slug in enumerate(DEFAULT):
        table += struct.pack("<I", start + len(geometry))
        if slug in changes:
            geometry += decode(changes[slug], family)
    table += struct.pack("<I", start + len(geometry))
    packs = tmp / "geometry.bin"
    packs.write_bytes(table + geometry)

    if os.environ.get("GITHUB_ACTIONS") == "true":
        subprocess.run(["rustup", "target", "add", TARGET], check=True)
    built = tmp / "model.wasm"
    subprocess.run([
        "rustc", "--edition", "2021", "--target", TARGET, "--crate-type=cdylib",
        "--cfg", "traypods_pages", "-C", "panic=abort", "-C", "opt-level=z",
        "-C", "lto=fat", "-C", "codegen-units=1", "-C", "strip=symbols",
        "app/desktop/src/studio.rs", "-o", str(built),
    ], cwd=ROOT, env={**os.environ, "TRAYPODS_PAGES_PACKS": str(packs)}, check=True)
    # The actual WASM reader rejects malformed geometry. Exercise every family
    # and finish before replacing the output, including the homepage gallery.
    subprocess.run(["node", "app/preview/check.mjs", str(built)], cwd=ROOT, check=True)
    return built


def main(checkout, dest):
    if dest.resolve() == WASM or (dest.exists() and dest.samefile(WASM)):
        raise ValueError("Choose a separate Pages output directory")
    changes = changed_packs(checkout)
    dest.parent.mkdir(parents=True, exist_ok=True)
    if not changes:
        shutil.copyfile(WASM, dest)
        print("v1 matches the bundled geometry. Using checked-in model.wasm.")
        return
    print("Building v1 replacements:", ", ".join(sorted(changes)), flush=True)
    with tempfile.TemporaryDirectory(dir=dest.parent.resolve(), prefix=".tpmesh-") as tmp:
        shutil.copyfile(compile_renderer(changes, Path(tmp)), dest)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), Path(sys.argv[2]))
