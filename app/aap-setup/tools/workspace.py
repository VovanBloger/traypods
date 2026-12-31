"""Make local crate IDs stable across checkout paths without changing the other apps."""
import hashlib
from pathlib import Path
import re
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
MEMBERS = ("aap", "aap-service", "aap-setup")
PROFILE = "[profile.release]"


def inputs():
    # A positive list. Never copy a local plan, a compiled file, an arbitrary
    # .cargo override, or a previous target directory into this workspace.
    files = {}
    for name in ("LICENSE", "THIRD-PARTY-NOTICES.txt", "assets/icons/TrayPods.ico",
                 "checks/resources.rs", "aap-setup/Setup.manifest", "aap-setup/build.rs",
                 "aap-setup/USBIP-LICENSE.txt", "aap-setup/usbip-win2.sha256"):
        files[name] = (ROOT / name).read_bytes()
    for crate in MEMBERS:
        directory = ROOT / crate
        for sub, suffixes in (("src", {".rs"}), ("examples", {".rs"}), ("tests", {".rs"}), ("tools", {".ps1", ".py"})):
            for f in (directory / sub).rglob("*"):
                if f.suffix in suffixes and f.is_file():
                    if f.is_symlink() or not f.resolve().is_relative_to(directory):
                        raise ValueError("unexpected link in source")
                    files[f.relative_to(ROOT).as_posix()] = f.read_bytes()
        manifest = (directory / "Cargo.toml").read_text(encoding="utf-8")
        local, sep, profiles = manifest.partition(PROFILE)
        if not sep or not re.fullmatch(r'(?:\s*\[profile\.(?:release|dev)\]\n[^\[]*){2}\s*',
                                       PROFILE + profiles):
            raise ValueError("review changed Cargo profiles in " + crate)
        files[crate + "/Cargo.toml"] = (local.rstrip() + "\n").encode()
        if crate == "aap-setup":
            files["Cargo.lock"] = (directory / "Cargo.lock").read_bytes()
            files["Cargo.toml"] = (
                '[workspace]\nresolver = "2"\nmembers = ["aap", "aap-service", "aap-setup"]\n\n'
                + PROFILE + profiles).encode()
    return files


def stage(target):
    files = inputs()
    digest = hashlib.sha256()
    for name, data in sorted(files.items()):
        digest.update(name.encode() + b"\x00" + hashlib.sha256(data).digest())
    target.mkdir(exist_ok=True, parents=True)
    dest = target / ("sources-" + digest.hexdigest()[:16])
    if not dest.exists():
        temp = Path(tempfile.mkdtemp(dir=target, prefix="prepare-"))
        for name, data in files.items():
            path = temp / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as stream:
                stream.write(data)
        temp.rename(dest)
    # A stale build script or an injected config must not be run from the cache.
    if dest.is_symlink() or dest.resolve() != dest:
        raise ValueError("unexpected workspace path")
    names = set()
    for p in dest.rglob("*"):
        if p.is_symlink() or not p.resolve().is_relative_to(dest):
            raise ValueError("unexpected workspace link")
        if p.is_file():
            name = p.relative_to(dest).as_posix()
            if name not in files or p.read_bytes() != files[name]:
                raise ValueError("workspace changed, select a clean target")
            names.add(name)
    if names != set(files):
        raise ValueError("incomplete source workspace")
    print(dest.name)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("workspace.py TARGET")
    stage(Path(sys.argv[1]).resolve())
