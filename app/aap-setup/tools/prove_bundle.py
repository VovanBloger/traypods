"""Check both on-disk PE files as data against the vendor release and local host."""
import argparse
import ctypes as C
from pathlib import Path
import sys
from prepare import packages, check, SHA


def compressed(raw):
    # Only the Windows system compression library is loaded. The two PEs
    # under inspection and the downloaded archive are just byte strings.
    cabinet = C.WinDLL("cabinet.dll", winmode=0x800)  # LOAD_LIBRARY_SEARCH_SYSTEM32
    pointer, number = C.c_void_p, C.c_size_t
    create = cabinet.CreateCompressor
    create.argtypes = [C.c_uint32, pointer, C.POINTER(pointer)]
    create.restype = C.c_int
    run = cabinet.Compress
    run.argtypes = [pointer, pointer, number, pointer, number, C.POINTER(number)]
    run.restype = C.c_int
    close = cabinet.CloseCompressor
    close.argtypes = [pointer]
    close.restype = C.c_int
    handle, size = pointer(), number()
    check(create(5, None, C.byref(handle)), "LZMS unavailable")
    try:
        dst = C.create_string_buffer(len(raw) * 2 + 16384)
        check(run(handle, raw, len(raw), dst, len(dst), C.byref(size)), "LZMS compression")
        return dst.raw[:size.value]
    finally:
        close(handle)


def prove(image, blob, originals):
    data = image.read_bytes()
    check(len(data) < 500_000, "setup exceeds 0.5 MB")
    check(data.count(blob) == 1, "missing, duplicated or changed package")
    check(all(raw not in data for raw in originals), "uncompressed copy")
    print(f"{image.name} bytes={len(data)} sha256={SHA(data)} exact_payload=true")


def main():
    check(sys.platform == "win32", "Windows x64 only")
    ap = argparse.ArgumentParser()
    ap.add_argument("--archive", type=Path, required=True)
    ap.add_argument("--service", type=Path, required=True)
    ap.add_argument("--stand", type=Path, required=True)
    ap.add_argument("--native", type=Path, required=True)
    args = ap.parse_args()
    original = [raw for _, raw in packages(args.archive)]
    service = args.service.read_bytes()
    check(len(original) == 6 and 60_000 < len(service) <= 512 * 1024, "input set")
    combined = b"".join(original) + service
    blob = compressed(combined)
    print(f"driver_bytes={len(combined) - len(service)} service_bytes={len(service)} "
          f"raw={len(combined)} packed={len(blob)} sha256={SHA(blob)}")
    prove(args.stand, blob, [*original, service])
    prove(args.native, blob, [*original, service])


if __name__ == "__main__":
    main()
