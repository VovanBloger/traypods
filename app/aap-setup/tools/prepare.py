"""Read the release as inert data. Never invoke a downloaded installer or ship its helpers."""
import argparse
import hashlib
import lzma
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
APP = HERE.parents[1]
ARCHIVE = "38cad6d4432b52d5bb9409d9ad03b72fdffc4ada4cd3a48fbeca1a2752a8518a"
FILES = (HERE.parent / "usbip-win2.sha256").read_text(encoding="ascii").splitlines()
SHA = lambda data: hashlib.sha256(data).hexdigest()


def check(condition, reason):
    if not condition:
        raise ValueError(reason)


def undo_inno_filter(data):
    """Inverse Inno Setup x86 file filter, independent 64 KiB blocks."""
    out = bytearray(data)
    next_free = 0
    for match in re.finditer(br"[\xe8\xe9]", data):
        i = match.start()
        if i < next_free or i + 5 > len(data) or i % 65536 > 65531:
            continue
        next_free = i + 5
        if data[i + 4] in (0, 255):
            low = (int.from_bytes(data[i + 1:i + 4], "little") - next_free) & 0xffffff
            out[i + 1:i + 4] = low.to_bytes(3, "little")
            if low & 0x800000:
                out[i + 4] ^= 255
    return bytes(out)


def packages(archive):
    # A deliberate pin to the exact x64 Inno 7 release. Never interpret
    # installer-supplied filenames, scripts or offsets for another release.
    check(archive.stat().st_size == 26_083_632, "wrong installer length")
    image = archive.read_bytes()
    check(SHA(image) == ARCHIVE, "unexpected upstream installer SHA-256")
    begin = 24_694_554
    check(image[begin:begin + 5] == b"zlb\x1a\x16", "wrong Inno block")
    inflater = lzma.LZMADecompressor(
        format=lzma.FORMAT_RAW, filters=[dict(id=lzma.FILTER_LZMA2, dict_size=8 << 20)]
    )
    data = inflater.decompress(image[begin + 5:begin + 4 + 90_368], max_length=246_973)
    check(inflater.eof and not inflater.unused_data and len(data) == 246_972, "Inno block length")
    check(len(FILES) == 6, "wrong number of files")
    offset = 0
    for entry in FILES:
        digest, size, name = entry.split()
        end = offset + int(size)
        raw = data[offset:end]
        offset = end
        if name.endswith(".sys"):
            raw = undo_inno_filter(raw)
        check(SHA(raw) == digest, "original bytes changed for " + name)
        yield name, raw
    check(offset == len(data), "trailing data")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--archive", required=True, type=Path)
    ap.add_argument("--service", required=True, type=Path)
    ap.add_argument("--dest", required=True, type=Path)
    args = ap.parse_args()
    blobs = list(packages(args.archive))
    service = args.service.resolve(strict=True)
    check(60_000 < service.stat().st_size <= 512 * 1024, "unsupported host image length")
    data = service.read_bytes()
    # Same boundary checks as the service's own build. No service execution.
    subprocess.run([sys.executable, "-B", str(APP / "aap-service/tools/audit.py"),
                    str(service), "--inspect-service"], check=True, stdout=subprocess.DEVNULL)
    check(service.read_bytes() == data, "service changed during audit")
    blobs.append(("TrayPods-Aap-Host.exe", data))
    dest = args.dest.resolve()
    dest.mkdir(parents=True, exist_ok=True)
    for name, content in blobs:
        check(Path(name).name == name and re.fullmatch(r"[A-Za-z0-9_.-]+", name), "bad filename")
        path = dest / (name + ".part")
        if path.exists():
            check(not path.is_symlink() and path.read_bytes() == content,
                  "stale or changed scratch file, use a fresh output directory")
        else:
            with path.open("xb") as file:
                file.write(content)
        print(SHA(content), len(content), name)


if __name__ == "__main__":
    main()
