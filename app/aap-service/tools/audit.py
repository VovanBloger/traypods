"""Host build split. Only an audited offline simulator is eligible to run."""
import sys
from pathlib import Path
from hashlib import sha256
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "aap" / "tools"))
from verify_lab import imports

if not __debug__:
    raise SystemExit("Do not disable PE checks")
p=Path(sys.argv[1])
data=p.read_bytes()
tab=imports(data)
names={name.lower() for items in tab.values() for name in items}
native="--inspect-service" in sys.argv
print(f"image={p.name} size={len(data)} sha256={sha256(data).hexdigest()} service={native}")
print("imports:",", ".join(sorted(tab)))
assert names and all(s in names for s in ["createprocessw","createnamedpipew","setinformationjobobject","bind","listen"])
if native:
    assert all(s in names for s in ["startservicectrldispatcherw","diinstalldevice","winusb_initialize","regflushkey","deviceiocontrol"])
    assert not any(n.startswith(("createservice","deleteservice","changeserviceconfig","diinstalldriver","diuninstalldriver","updateDriverForPlugAndPlayDevices".lower())) for n in names)
    assert {"setupdisetselecteddriverw","setupdigetselecteddriverw","getsystemwindowsdirectoryw"} <= names
    assert not any(n.startswith(("setupdisetdeviceregistryproperty","setupdisetdeviceproperty", "cm_set_devnode")) for n in names)
    assert b"TP-RETURN-3" in data and b"winusb.inf" in data
    assert b"TP-AAP-1" in data
    assert b"isolated fixture" not in data
    assert "TrayPods.Aap.2".encode("utf-8") in data
    assert not any(n.startswith(("setupcopyoeminf", "setupinstall", "shellexecute", "winexec", "startservicew", "startservicea", "exitwindows", "initiatesystemshutdown", "netcfg", "createprocessasuser")) for n in names)
else:
    deny=("setupdi","bluetooth","winusb","bth","reg","openservice","startservice","createservice","openscmanager","controlservice","cm_","deviceiocontrol","diinstall","loadlibrary","getprocaddress","setservice","ntdeviceio")
    for name in names:
        assert not name.startswith(deny),name
    assert set(tab) <= {"kernel32.dll","advapi32.dll","ws2_32.dll","bcrypt.dll","msvcrt.dll","ntdll.dll","ucrtbase.dll","api-ms-win-security-base-l1-1-0.dll"}, sorted(tab)
    assert b"isolated fixture" in data
    assert b"TrayPods.Aap.2" not in data
    assert "PendingReboot".encode("utf-16-le") not in data
for lib,syms in sorted(tab.items()):
    print(lib," ".join(sorted(syms)))
