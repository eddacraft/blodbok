"""End-to-end witnesses, invoked via the locked Cargo integration target."""
import hashlib
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from urllib.parse import urlsplit

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lantern import EXE, FIXTURE, HITS, PAYLOAD, ROOT, Lantern, write  # noqa: E402


def accepted(name):
    print(f"NEXT-005/{name}-twin accepted")


def refused(case, name, phase, result, code):
    assert result.returncode == 1 and not result.stdout, (name, result.returncode)
    expected = "blodbok: " + code if phase in {"governed", "resolution"} else code
    assert result.stderr.decode().splitlines() == [expected], name
    assert not (case.operator / EXE).exists()
    assert {p.name for p in case.operator.iterdir()} <= {
        "request.json", "policy.json", "approval.json", "dist"
    }, "package staging survived"
    print(f"refusal {name} during {phase}")
    print(f"NEXT-005/{name} rejected {code}")


def browse(reader, case):
    with subprocess.Popen([reader, "serve"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        try:
            url = urlsplit(child.stdout.readline().decode().strip())
            assert url.hostname == "127.0.0.1" and url.port and url.path == "/manual/"

            def get(path, host=url.netloc):
                conn = HTTPConnection(url.hostname, url.port, timeout=5)
                try:
                    conn.request("GET", path, headers={"Host": host})
                    response = conn.getresponse()
                    return response.status, response.read(), response.headers
                finally:
                    conn.close()

            for key, item in case.inventory["files"].items():
                if key.startswith("site/"):
                    status, body, headers = get(url.path + key[5:])
                    assert status == 200 and hashlib.sha256(body).hexdigest() == item["sha256"]
                    assert "connect-src 'self'" in headers["Content-Security-Policy"]
            assert b"colour-key" in get(url.path + "east/")[1]
            assert get(url.path, "example.invalid")[0] == 403
            for path in ["/", "/manual/../LICENSE", "/manual/manifest.json", "/manual/unselected.html"]:
                assert get(path)[0] == 404
        finally:
            child.communicate(input=b"\n", timeout=5)
        assert child.returncode == 0


def public(case):
    assert case.build().returncode == 0
    result = case.pack()
    assert result.returncode == 0, "NEXT-005@1 requires an approved standalone reader"
    reader = case.operator / EXE
    expected = bytearray(b"BLODBOK\0")
    for name, item in sorted(case.inventory["files"].items()):
        if name == "mount.txt":
            content = b"/manual/"
        elif name == "search.tsv":
            data = (case.operator / "dist/site/assets/search.json").read_bytes()
            content = "".join("\t".join(row) + "\n" for row in json.loads(data)).encode()
        else:
            base = case.operator / "dist" if name.startswith("site/") else ROOT
            content = (base / name).read_bytes()
        assert len(content) == item["bytes"]
        assert hashlib.sha256(content).hexdigest() == item["sha256"]
        expected += struct.pack(">HI", len(name), len(content)) + name.encode() + content
    assert hashlib.sha256(expected).hexdigest() == PAYLOAD
    assert reader.read_bytes().count(expected) == 1
    assert reader.stat().st_size - 214312 <= 10 * 1024 * 1024
    text = subprocess.check_output([reader, "licences"], timeout=5)
    for path in ["LICENSE", "THIRD-PARTY-NOTICES.txt", "ACKNOWLEDGEMENTS.md", "web/Inter-OFL.txt"]:
        assert (ROOT / path).read_bytes() in text
    result = subprocess.run([reader, "search", "saffron"], capture_output=True, timeout=5)
    assert result.returncode == 0 and result.stdout.decode().splitlines() == HITS
    reader.unlink()
    (case.operator / "dist/site/unselected.html").write_bytes(b"UNSELECTED_NON_MANUAL")
    assert case.pack().returncode == 0
    assert expected in reader.read_bytes() and b"UNSELECTED_NON_MANUAL" not in reader.read_bytes()
    browse(reader, case)
    print("NEXT-005/public accepted")


def approval(case):
    assert case.build().returncode == 0
    grant = case.operator / "approval.json"
    # Change the reviewed file separately from the grant's reference to it.
    copy = case.root / "tool"
    for name in ("scripts/offline.py", "plans/verification/offline/inventory.json", "LICENSE",
                 "ACKNOWLEDGEMENTS.md", "THIRD-PARTY-NOTICES.txt"):
        (copy / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, copy / name)
    case.script = copy / "scripts/offline.py"
    inventory = copy / "plans/verification/offline/inventory.json"
    old = "0" * 64
    for name, change in {
        "approval": None, "revoked": {"approved": False}, "digest": {"payloadSha256": old},
        "recall": {"cannotRecall": False}, "inventory": {},
        "grant-inventory": {"inventorySha256": old},
        "scope": {"scope": {**case.grant["scope"], "source": "S0"}},
        "destination": {"destination": "release"}, "no-request": {},
    }.items():
        case.save()
        assert case.pack("--check").returncode == 0
        accepted(name)
        if name == "inventory":
            inventory.write_bytes((FIXTURE / "inventory.json").read_bytes() + b" ")
        elif name == "no-request":
            write(case.operator / "request.json", {**case.request, "offline": False})
        elif change is None:
            grant.unlink()
        else:
            write(grant, {**case.grant, **change})
        refused(case, name, "preflight", case.pack("--check"), "E_REDISTRIBUTE")
        shutil.copyfile(FIXTURE / "inventory.json", inventory)

    case.save()
    assert case.build().returncode == 0
    accepted("no-policy")
    write(case.operator / "policy.json", {**case.policy, "offline": False})
    refused(case, "no-policy", "governed", case.build(), "E_REDISTRIBUTE")

    case.script = ROOT / "scripts/offline.py"
    case.save()
    # Synchronize at the real compiler's return, with no sleeps or product test flags.
    driver = """
import runpy, subprocess, sys
from pathlib import Path
withdraw = sys.argv.pop(1)
sys.argv.pop(0)
run = subprocess.run
def observe(*args, **kwargs):
    result = run(*args, **kwargs)
    if not result.returncode and args[0][0] == 'rustc':
        Path('compiled').touch()
        if withdraw == 'yes':
            (Path(sys.argv[3]) / 'approval.json').unlink()
    return result
subprocess.run = observe
runpy.run_path(sys.argv[0], run_name='__main__')
"""
    for withdraw in ("no", "yes"):
        result = subprocess.run([sys.executable, "-I", "-c", driver, withdraw, case.script,
                                 case.blodbok, case.project, case.operator],
                                cwd=case.root, capture_output=True, timeout=120)
        (case.root / "compiled").unlink()
        if withdraw == "no":
            assert result.returncode == 0
            (case.operator / EXE).unlink()
            accepted("late")
        else:
            refused(case, "late", "commit", result, "E_REDISTRIBUTE")


def governed_pair(case, name, change, code, phase="governed"):
    assert case.build().returncode == 0
    installed = case.operator / "dist/manifest.json"
    before = installed.read_bytes()
    assert json.loads(before)["offline"]["records"] == ["first", "home", "second"]
    accepted(name)
    change(case)
    case.save()
    refused(case, name, phase, case.build(), code)
    assert installed.read_bytes() == before
    # The actual consumer must also refuse to reuse the warm publication.
    result = case.pack("--check")
    assert result.returncode == 1 and not result.stdout and result.stderr.decode().strip() == code


def gated(case):
    def restrict(case, name):
        path = case.docs / "east.md"
        if name == "absent":
            path.unlink()
        elif name == "denied":
            case.policy["eligible"].remove("first")
            case.policy["denied"].append("first")
        elif name in {"direct", "draft"}:
            field = b"unlisted" if name == "direct" else b"draft"
            path.write_bytes(b"---\n" + field + b": true\n---\n" + path.read_bytes())
        elif name == "empty":
            case.request["records"] = []
        else:
            audience = "signed-in" if name == "gated" else "licensed"
            for data in [case.policy, case.request]:
                data["scope"]["audience"] = audience

    for linked in (False, True):
        controls = ["direct", "draft", "denied", "absent"]
        for name in controls if linked else controls + ["gated", "licensed", "empty"]:
            test = Lantern(case.root / (str(linked) + name), case.blodbok)
            if not linked:
                index = test.docs / "index.md"
                links = b"[east station](east.md#colour-key) or the [west station](west.md#colour-key)"
                index.write_bytes(index.read_bytes().replace(links, b"matching station"))
            governed_pair(test, ("linked-" if linked else "") + name, lambda c: restrict(c, name),
                          "E_LINK" if linked else "E_REDISTRIBUTE")


def assets(case):
    for name, asset in [("font", "fonts/inter.woff2"), ("image", "lamps.svg")]:
        test = Lantern(case.root / name, case.blodbok)
        governed_pair(test, name, lambda c: c.policy.update(deniedAssets=[asset]),
                      "E_ASSET", "resolution")


def remote(case):
    assert case.build().returncode == 0
    assert case.pack("--check").returncode == 0
    accepted("remote")
    script = case.operator / "dist/site/assets/blodbok.js"
    script.write_bytes(script.read_bytes() + b"\nfetch('https://reader.invalid/index')\n")
    refused(case, "remote", "packaging", case.pack(), "E_EXTERNAL")


def integrity(case):
    assert case.build().returncode == 0
    assert case.pack().returncode == 0
    reader = case.operator / EXE
    executable = reader.read_bytes()
    reader.unlink()
    start = executable.index(b"BLODBOK\0\x00\x13")  # ACKNOWLEDGEMENTS.md
    frame = executable[start:start + case.inventory["payloadBytes"]]
    assert hashlib.sha256(frame).hexdigest() == PAYLOAD
    # Compile the damaged frame with unchanged reader code and expected digest.
    # Editing a Mach-O file in place could trip the OS loader before the guard.
    for name, offset in [("integrity", frame.index(b"saffron")), ("length", 12)]:
        for damaged in [False, True]:
            data = bytearray(frame)
            if damaged:
                data[offset] ^= 1
            work = case.root / (name + str(damaged))
            work.mkdir()
            (work / "manual.bin").write_bytes(data)
            for path in (ROOT / "scripts/offline").glob("*.rs"):
                shutil.copyfile(path, work / path.name)
            subprocess.run(["rustc", "--edition=2024", "reader.rs", "-o", EXE],
                           cwd=work, env={**os.environ, "BLODBOK_PAYLOAD_SHA256": PAYLOAD},
                           check=True, timeout=90)
            result = subprocess.run([work / EXE, "search", "saffron"],
                                    capture_output=True, timeout=5)
            if damaged:
                refused(case, name, "reader", result, "E_INTEGRITY")
            else:
                assert result.returncode == 0 and result.stdout.decode().splitlines() == HITS
                accepted(name)

    assert case.pack("--check").returncode == 0
    accepted("selected")
    logo = case.operator / "dist/site/assets/media/lamps.svg"
    logo.write_bytes(logo.read_bytes() + b" ")
    refused(case, "selected", "packaging", case.pack(), "E_INTEGRITY")


def current(case):
    assert case.build().returncode == 0
    manifest = case.operator / "dist/manifest.json"
    original = manifest.read_bytes()
    assert case.pack("--check").returncode == 0
    accepted("stale")
    manifest.write_bytes(original.replace(b'"S1"', b'"S0"'))
    refused(case, "stale", "preflight", case.pack(), "E_REVISION")
    manifest.write_bytes(original)
    for name in [".blodbok-building", ".blodbok-previous"]:
        slot = case.operator / name
        slot.mkdir()
        assert case.pack("--check").stderr.strip() == b"E_REPLACE"
        slot.rmdir()

    domain = json.loads((FIXTURE.parent / "publication.json").read_bytes())
    scopes = [(c, a, m) for c in domain["collections"] for a in domain["audiences"]
              for m in domain["mounts"]]
    assert len(set(scopes)) == 12
    for index, (collection, audience, mount) in enumerate(scopes):
        item = Lantern(case.root / str(index), case.blodbok)
        scope = dict(item.request["scope"], collection=collection, audience=audience, mount=mount)
        item.request["scope"] = item.policy["scope"] = scope
        item.save()
        # No alternate scope is allowed to inherit the approved public package.
        if audience == "public":
            assert item.build().returncode == 0
        result = item.pack("--check")
        if scope == case.grant["scope"]:
            assert not result.returncode
        else:
            assert result.returncode and result.stderr.strip() == b"E_REDISTRIBUTE"
        mixed_sequence(item, domain)
    print("NEXT-005/current accepted")


def mixed_sequence(case, domain):
    def snapshot():
        tree = case.operator / "dist"
        return {f.relative_to(tree).as_posix(): f.read_bytes()
                for f in tree.rglob("*") if f.is_file()}

    for key in ("link", "draft", "denied", "removed"):
        entry = domain["records"][key]
        path = entry["route"].strip("/") + ".md"
        case.request["records"].append({"id": key, "path": path, "policy": "P1"})
        if key != "removed":
            flag = entry.get("visibility")
            front = f"---\n{flag}: true\n---\n" if flag else ""
            (case.docs / path).write_bytes((front + "# Restricted\n").encode())
        if key in ("draft", "link"):
            case.policy["eligible"].append(key)
        if key == "denied":
            case.policy["denied"].append(key)
    scope = case.request["scope"]
    listed = {"home", "first", "second"}
    previous = None
    for step in domain["changes"]:
        scope.update(source=step["source"], policy=step["policy"])
        for r in case.request["records"]:
            r["policy"] = step["policy"]
        if step["action"] == "remove second":
            (case.docs / "west.md").unlink()
            p = case.docs / "index.md"
            p.write_bytes(p.read_bytes().replace(
                b"[east station](east.md#colour-key) or the [west station](west.md#colour-key)",
                b"matching station"))
            listed.remove("second")
        for key in domain["operatorPolicy"][step["policy"]].get("revoke", []):
            listed.remove(key)
            case.policy["eligible"].remove(key)
            case.policy["denied"].append(key)
        case.request["offline"] = case.policy["offline"] = False
        case.save()
        if step.get("error"):
            slot = case.operator / ".blodbok-building"
            slot.mkdir()
            assert case.build().stderr.strip() == b"blodbok: E_REPLACE"
            assert snapshot() == previous
            assert case.pack("--check").stderr.strip() == b"E_REPLACE"
            slot.rmdir()
            assert case.pack("--check").returncode != 0
        assert case.build().returncode == 0
        after = snapshot()
        if step["action"] == "repeat":
            assert after == previous
        view = json.loads(after["manifest.json"])
        assert view["scope"] == scope and "offline" not in view
        assert {k for k, v in view["records"].items() if v["reason"] == "listed"} == listed
        pages = {"home": "index.html", "first": "east/index.html", "second": "west/index.html"}
        expected = {"site/" + pages[k] for k in listed} | {"site/direct/index.html"}
        assert {k for k in after if k.endswith("/index.html")} == expected
        rows = json.loads(after["site/assets/search.json"])
        assert {r[0].split("#")[0] for r in rows} == {pages[k][:-10] for k in listed}
        if not listed:
            assert not any(k.startswith(("site/assets/media/", "site/assets/diagram-")) for k in after)
        case.request["offline"] = case.policy["offline"] = True
        case.save()
        result = case.pack("--check")
        assert result.returncode and result.stderr.strip() == b"E_REDISTRIBUTE"
        assert not (case.operator / EXE).exists() and snapshot() == after
        previous = after


def inactive(case):
    executable = case.blodbok.read_bytes()
    assert b"BLODBOK\0" not in executable and b"Lantern log" not in executable
    assert b"blodbok-B2@2-operational-witness" not in executable
    target = case.root / "demo"
    subprocess.run([case.blodbok, "demo", target], capture_output=True, check=True, timeout=10)
    def contents(base):
        return {p.relative_to(base).as_posix(): p.read_bytes()
                for p in base.rglob("*") if p.is_file()}
    assert contents(target / "docs") == contents(ROOT / "example/docs")
    assert (target / "blodbok.toml").read_bytes() == (ROOT / "example/blodbok.toml").read_bytes()
    assert not (case.operator / EXE).exists()
    print("NEXT-005/inactive accepted")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("assertions must be enabled")
    checks = {fn.__name__: fn for fn in (
        public, approval, gated, assets, remote, integrity, current, inactive
    )}
    with TemporaryDirectory() as folder:
        checks[sys.argv[1]](Lantern(Path(folder), sys.argv[2]))
