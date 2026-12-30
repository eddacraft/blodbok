"""Private NEXT-005 observation. Run in isolation after ordinary packaging."""
from concurrent.futures import ThreadPoolExecutor, TimeoutError as FutureTimeout
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import socket
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory
import time
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "scripts/offline"), str(ROOT / "tests/offline_reader")]
from controls import Guard  # noqa: E402
from lantern import EXE, HITS, PIN, Lantern  # noqa: E402

BLODBOK = ROOT / "target/release" / ("blodbok.exe" if os.name == "nt" else "blodbok")


def archive(target):
    """Require an ordinary release with the unchanged seven-member inventory."""
    name = subprocess.check_output([BLODBOK, "--version"], text=True).strip().replace(" ", "-")
    base = name + "-" + target
    path = ROOT / "release" / (base + ".tar.gz")
    checksum = hashlib.sha256(path.read_bytes()).hexdigest()
    assert Path(str(path) + ".sha256").read_text().split() == [checksum, path.name]
    sources = {f"{base}/{p.name}": p for p in (
        BLODBOK, ROOT / "LICENSE", ROOT / "web/Inter-OFL.txt", ROOT / "README.md",
        ROOT / "CHANGELOG.md", ROOT / "THIRD-PARTY-NOTICES.txt", ROOT / "ACKNOWLEDGEMENTS.md",
    )}
    sources[f"{base}/README.md"] = ROOT / "RUST.md"
    with tarfile.open(path, "r:gz") as tar:
        for member in tar:
            if member.isdir() and member.name.rstrip("/") == base:
                continue
            assert member.isfile() and member.name in sources
            data = tar.extractfile(member).read()
            assert data == sources.pop(member.name).read_bytes()
            assert all(marker not in data for marker in (
                b"BLODBOK\0", b"The cobalt lamp pairs", b"private/registry.json",
                b"synthetic.exact", b"blodbok-B2@2-operational-witness", b"NO_EXPOSURE",
            ))
    assert not sources
    print("ordinary archive files=7 additional_payloads=0", flush=True)


def build(directory):
    # A clean, disposable source and policy. No checkout path or publication
    # directory is passed on to the native process.
    with TemporaryDirectory() as work:
        case = Lantern(Path(work), BLODBOK)
        assert case.build().returncode == 0, "governed rendering failed"
        result = case.pack()
        assert result.returncode == 0, "private rehearsal compilation refused"
        reader = directory / EXE
        shutil.copy2(case.operator / EXE, reader)
    assert not Path(work).exists() and list(directory.iterdir()) == [reader]
    return reader


def run(child):
    with child:
        try:
            out, err = child.communicate(timeout=10)
        except subprocess.TimeoutExpired:
            child.kill()
            raise
        assert child.returncode == 0 and not err, "abnormal reader exit"
        return out


def browser(guard, directory):
    # The timeout covers a silent child as well as a closed pipe.
    with guard.spawn("serve", cwd=directory) as child:
        try:
            with ThreadPoolExecutor(max_workers=1) as pool:
                try:
                    line = pool.submit(child.stdout.readline).result(timeout=10)
                except FutureTimeout:
                    child.kill()
                    raise
            url = line.decode().strip()
            parts = urlsplit(url)
            assert parts.port and url == f"http://127.0.0.1:{parts.port}/manual/"
            subprocess.run(["node", ROOT / "scripts/offline/browser.mjs", url],
                           timeout=80, check=True, cwd=directory)
            out, err = child.communicate(input=b"\n", timeout=5)
            assert not out and not err and child.returncode == 0
        finally:
            if child.poll() is None:
                child.kill()
    with socket.socket() as check:
        check.settimeout(3)
        assert check.connect_ex(("127.0.0.1", parts.port)) != 0, "listener survived exit"


def measure(directory):
    reader = build(directory)
    digest = hashlib.sha256(reader.read_bytes()).hexdigest()
    size = reader.stat().st_size
    overhead = size - 214333
    assert 0 < overhead <= 10 * 1024 * 1024
    times = []
    with Guard(reader) as guard:
        for _ in range(5):
            start = time.perf_counter_ns()
            hits = run(guard.spawn("search", "saffron", cwd=directory))
            elapsed = time.perf_counter_ns() - start
            assert hits.decode().splitlines() == HITS and elapsed <= 2_000_000_000
            times.append(elapsed)
        notices = run(guard.spawn("licences", cwd=directory))
        for path in ("LICENSE", "ACKNOWLEDGEMENTS.md", "THIRD-PARTY-NOTICES.txt", "web/Inter-OFL.txt"):
            assert (ROOT / path).read_bytes() in notices
        browser(guard, directory)
    assert hashlib.sha256(reader.read_bytes()).hexdigest() == digest
    assert list(directory.iterdir()) == [reader]
    return {"size": size, "overhead": overhead, "search_ns": times, "hits": 2,
            "external_attempts": 0, "residual_listeners": 0}


def main():
    if not __debug__ or not sys.flags.isolated or os.environ.get("BLODBOK_REHEARSAL") != PIN:
        sys.exit("E_REDISTRIBUTE")
    rust = subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
    target, = [s.split()[1] for s in rust if s.startswith("host:")]
    assert "release: 1.100.0" in rust
    assert target == {"linux": "x86_64-unknown-linux-gnu", "darwin": "aarch64-apple-darwin",
                      "win32": "x86_64-pc-windows-msvc"}[sys.platform]
    node = subprocess.check_output(["node", "--version"], text=True).strip()
    assert node.startswith("v24.")
    archive(target)
    with TemporaryDirectory() as work:
        results = measure(Path(work))
    assert not Path(work).exists()
    results.update(target=target, os=platform.system(), os_version=platform.release(),
                   machine=platform.machine(), cpus=os.cpu_count(), rust=rust[0],
                   python=platform.python_version(), node=node, revision="Lantern@1")
    print("NEXT-005 observation " + json.dumps(results, separators=(",", ":")))


if __name__ == "__main__":
    main()
