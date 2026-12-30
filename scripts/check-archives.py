"""Inspect the three native job downloads against a pinned blodbok commit."""

import argparse
import hashlib
from pathlib import Path
import subprocess
import tarfile
import tomllib


def git(*args):
    return subprocess.check_output(["git", *args])


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def inspect(root, revision):
    commit = git("rev-parse", "--verify", "--end-of-options", revision + "^{commit}").decode().strip()
    require(commit == revision, "Pass the full candidate SHA")

    def source(path):
        return git("show", f"{commit}:{path}")

    package = tomllib.loads(source("Cargo.toml").decode())["package"]
    version = package["version"]
    lock = tomllib.loads(source("Cargo.lock").decode())
    require([p["version"] for p in lock["package"] if p["name"] == package["name"]] == [version],
            "Candidate version differs from Cargo.lock")
    require(package["publish"] is False, "Crate publication must remain disabled")
    require(f"## {version} " in source("CHANGELOG.md").decode(), "Missing candidate notes")
    require(source("RUST.md").decode().splitlines()[0] == f"# blodbok {version} (Rust compatibility build)", "README version mismatch")
    documents = {name: source("RUST.md" if name == "README.md" else name) for name in (
        "README.md", "CHANGELOG.md", "LICENSE", "ACKNOWLEDGEMENTS.md", "THIRD-PARTY-NOTICES.txt"
    )}
    documents["Inter-OFL.txt"] = source("web/Inter-OFL.txt")
    targets = {
        "ubuntu": "x86_64-unknown-linux-gnu",
        "macos": "aarch64-apple-darwin",
        "windows": "x86_64-pc-windows-msvc",
    }
    folders = {f"blodbok-{os}-latest" for os in targets}
    require({p.name for p in root.iterdir()} == folders, "Expected exactly three native job directories")
    verified = []
    for os, target in targets.items():
        directory = root / f"blodbok-{os}-latest"
        stem = f"blodbok-{version}-{target}"
        archive = directory / f"{stem}.tar.gz"
        checksum = directory / f"{archive.name}.sha256"
        require(set(directory.iterdir()) == {archive, checksum}, f"{os}: unexpected files")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        require(checksum.read_bytes() == f"{digest}  {archive.name}\n".encode(), f"{os}: bad sidecar")
        exe = "blodbok.exe" if os == "windows" else "blodbok"
        files = {f"{stem}/{name}" for name in [*documents, exe]}
        with tarfile.open(archive, "r:gz") as tar:
            seen_root = False
            for entry in tar:
                if entry.isdir() and entry.name == stem and not seen_root:
                    seen_root = True
                    continue
                require(entry.isfile() and entry.name in files, f"{os}: unexpected or duplicate member")
                files.remove(entry.name)
                name = Path(entry.name).name
                if name == exe:
                    require(entry.size and (os == "windows" or entry.mode & 0o111), f"{os}: bad executable")
                else:
                    require(tar.extractfile(entry).read() == documents[name], f"{os}: {name} differs from Git")
        require(not files, f"{os}: missing member")
        verified.append(f"{digest}  {archive.name}")
    print(*verified, sep="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("downloads", type=Path, help="Fresh gh run download directory")
    parser.add_argument("revision", help="Full commit SHA from the native push run")
    args = parser.parse_args()
    inspect(args.downloads, args.revision)
