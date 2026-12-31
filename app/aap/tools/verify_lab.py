"""Check an x64 PE import table before starting the synthetic, console-only lab."""
from pathlib import Path
from struct import unpack_from
from hashlib import sha256
import argparse

def imports(raw):
    def at(fmt, offset):
        return unpack_from("<" + fmt, raw, offset)
    (pe,) = at("I", 0x3c)
    assert raw[:2] == b'MZ' and raw[pe:pe+4]==b'PE\0\0'
    machine, n = at("HH", pe+4)
    optional = pe+24
    assert machine == 0x8664 and at("H",optional)==(0x20b,)
    assert at("H", optional+68)==(3,), "expected console subsystem"
    dirs = optional+112
    assert at("II",dirs+13*8)==(0,0), "unexpected delay imports"
    first = optional + at("H",pe+20)[0]
    sections = [at("IIII", first+40*i+8) for i in range(n)]
    def resolve(rva):
        for _, base, size, offset in sections:
            if base<=rva<base+size:
                return offset+rva-base
        raise ValueError("unmapped import")
    def symbol(rva):
        pos=resolve(rva)
        return raw[pos:raw.index(b'\0',pos,pos+512)].decode("ascii")
    pos = resolve(at("I",dirs+8)[0])
    out={}
    while True:
        thunk,_,_,lib,iat=at("IIIII",pos)
        if not lib: break
        path=symbol(lib).lower()
        start=resolve(thunk or iat)
        names=out.setdefault(path,[])
        while True:
            idx=at("Q",start)[0]
            if idx==0: break
            assert not idx>>63,"unexpected ordinal import"
            names.append(symbol(idx+2))
            start+=8
        pos+=20
    return out

def inspect(path, harness=False):
    raw=path.read_bytes()
    libraries=imports(raw)
    assert libraries, "missing import information"
    if harness:
        # The standard Rust test harness uses additional OS libraries. Check
        # that its ABI emulator never actually links to the device layer.
        forbidden = {"winusb.dll","setupapi.dll","bthprops.cpl","cfgmgr32.dll","bluetoothapis.dll"}
        assert not forbidden.intersection(libraries), sorted(libraries)
        for lib,names in libraries.items():
            assert not any(s.lower().startswith(("winusb","bluetooth","setupdi","cm_get_","openscmanager")) for s in names), lib
        print("mock harness: no WinUSB, Bluetooth or device enumeration imports")
        return libraries
    assert all(lib in ("kernel32.dll","msvcrt.dll","ucrtbase.dll","ntdll.dll") or
        lib.startswith("api-ms-win-crt-") for lib in libraries),sorted(libraries)
    denied=("Bluetooth","WinUsb", "SetupDi", "CM_Get_", "CreateFile", "OpenSCManager", "OpenService",
            "RegSet", "DeviceIoControl", "CreateNamedPipe","CreateProcess", "ShellExecute", "WSA", "socket",
            "WinHttp", "wave", "GetAdapters", "LoadLibrary", "GetProcAddress", "LdrLoadDll", "OpenProcess", "NtCreateFile")
    for lib,names in libraries.items():
        assert not any(s.startswith(denied) for s in names),lib
    print(f"{path.name} bytes={len(raw)} sha256={sha256(raw).hexdigest()}")
    print("imports: "+", ".join(sorted(libraries)))
    return libraries

if __name__ == '__main__':
    if not __debug__: raise SystemExit("assertions required")
    parser=argparse.ArgumentParser()
    parser.add_argument("path",type=Path)
    parser.add_argument("--verbose",action="store_true")
    parser.add_argument("--test-harness", action="store_true")
    args=parser.parse_args()
    for lib,names in sorted(inspect(args.path, args.test_harness).items()):
        if args.verbose: print(lib, *sorted(names))
