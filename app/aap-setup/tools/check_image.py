"""Inspect a PE, never activate the native installer or the service."""
from pathlib import Path
import sys
import hashlib
import struct

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "aap/tools"))
from verify_lab import imports  # noqa: E402


def inspect(image, native):
    if not __debug__:
        raise ValueError("do not disable checks")
    raw = image.read_bytes()
    pe = struct.unpack_from("<I", raw, 60)[0]
    offset = pe + 24 + 68
    subsystem = struct.unpack_from("<H", raw, offset)[0]
    assert subsystem == (2 if native else 3), "unexpected subsystem"
    # The shared read-only PE parser expects a console file. Normalize its
    # input in memory after checking the real subsystem above.
    view = raw[:offset] + b"\x03\x00" + raw[offset + 2:]
    table = imports(view)
    symbols = {s.lower() for entries in table.values() for s in entries}
    assert b'level="asInvoker"' in raw and b'requireAdministrator' not in raw
    assert b'Vadym Hrynchyshyn' in raw and b'BSD 2-Clause License' in raw
    assert b'Copyright (c) Microsoft Corporation' in raw and b'TrayPods.AirPods' in raw
    assert {"decompress", "bcrypthash"} <= symbols
    assert not any(s.startswith(("winusb_", "bluetooth", "initiatesystemshutdown", "exitwindows",
                                 "certaddcertificate", "cryptcatadminaddcatalog", "updateDriverForPlugAndPlayDevices".lower(),
                                 "winexec", "createprocess", "diinstalldriver")) for s in symbols)
    assert not {"ws2_32.dll", "winusb.dll", "winhttp.dll", "wininet.dll", "bthprops.cpl", "vcruntime140.dll"} & set(table)
    if native:
        assert "shellexecuteexw" in symbols and "runas".encode("utf-16-le") in raw
        assert b"--review-v1=" in raw
        assert {"cm_get_device_id_listw", "cm_get_device_id_list_sizew"} <= symbols
        assert {"createservicew", "deleteservice", "setupcopyoeminfw", "setupuninstalloeminfw",
                "diinstalldevice", "diuninstalldevice", "diuninstalldriverw", "winverifytrust", "taskdialogindirect"} <= symbols
        assert b"LABONLY" not in raw and b"PASS setup synthetic" not in raw
    else:
        assert b"PASS setup synthetic" in raw and b"LABONLY" in raw
        assert set(table) <= {"kernel32.dll", "bcrypt.dll", "cabinet.dll", "advapi32.dll",
                              "msvcrt.dll", "ntdll.dll", "ucrtbase.dll"}
        assert not any(s.startswith(("reg", "cm_", "setupdi", "startservice", "openservice", "openscmanager",
                                     "createservice", "deviceiocontrol", "shellexecute", "loadlibrary",
                                     "createfile", "writeprocess", "getprocaddress")) for s in symbols)
    print(f"native={native} size={len(raw)} sha256={hashlib.sha256(raw).hexdigest()}")
    for name in sorted(table):
        print(name, " ".join(sorted(table[name])))


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[2] not in ("--stand", "--static-only"):
        raise SystemExit("check_image.py PATH --stand | --static-only")
    inspect(Path(sys.argv[1]), sys.argv[2] == "--static-only")
