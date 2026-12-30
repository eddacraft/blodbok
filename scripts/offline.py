"""Compile the reviewed private rehearsal. This is never a release build step."""
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
INVENTORY = "f79efc230c913af8c3705393d19c12525301d87fba656bd01781c64533567a5a"
READER = "reader.exe" if os.name == "nt" else "reader"


class Refusal(Exception):
    pass


def require(ok, error="E_REDISTRIBUTE"):
    if not ok:
        raise Refusal(error)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(root, name, error="E_REDISTRIBUTE"):
    # All names are fixed here or come from the pinned inventory. Refuse
    # redirection at intermediate components too, including NTFS junctions.
    path = root
    try:
        for part in name.split("/"):
            path = path / part
            info = path.lstat()
            require(not stat.S_ISLNK(info.st_mode)
                    and not getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT, error)
        require(stat.S_ISREG(info.st_mode), error)
        return path.read_bytes()
    except OSError:
        raise Refusal(error) from None


def unique(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs))
    return result


def approved(operator):
    data = read(ROOT, "plans/verification/offline/inventory.json")
    require(sha(data) == INVENTORY)
    spec = json.loads(data)
    expected = {
        "scope": spec["scope"], "destination": spec["destination"],
        "inventorySha256": INVENTORY, "payloadSha256": spec["payloadSha256"],
        "approved": True, "cannotRecall": True,
    }
    grant = json.loads(read(operator, "approval.json"), object_pairs_hook=unique)
    require(json.dumps(grant, sort_keys=True) == json.dumps(expected, sort_keys=True))
    return spec


def encode(files):
    result = bytearray(b"BLODBOK\0")
    for name, data in sorted(files.items()):
        key = name.encode("ascii")
        result.extend(struct.pack(">HI", len(key), len(data)))
        result.extend(key)
        result.extend(data)
    return bytes(result)


def dependencies(data):
    # Diagnostic classification only. Exact byte equality is mandatory even
    # when a difference contains no recognizable external URL.
    return Counter(re.findall(rb"//[a-zA-Z0-9][a-zA-Z0-9.:_-]*", data))


def payload(blodbok, project, operator):
    # A warm publication is evidence only after regenerating from the entire
    # current request. Never use a filtered inventory or a project dist tree.
    spec = approved(operator)
    for slot in (".blodbok-building", ".blodbok-previous"):
        require(not os.path.lexists(operator / slot), "E_REPLACE")
    inputs = {key: read(operator, key + ".json") for key in ("request", "policy")}
    with TemporaryDirectory(dir=operator) as review:
        fresh = Path(review)
        for key, data in inputs.items():
            (fresh / (key + ".json")).write_bytes(data)
        built = subprocess.run([blodbok, "build", project, "--policy", fresh],
                               capture_output=True, timeout=30)
        if built.returncode:
            # Preserve known governed failures without disclosing private logs.
            safe = ("E_REDISTRIBUTE", "E_ASSET", "E_POLICY", "E_ROUTE", "E_AUDIENCE",
                    "E_LINK", "E_METADATA", "E_REVISION", "E_REPLACE")
            for code in safe:
                if built.stderr.strip() == ("blodbok: " + code).encode():
                    raise Refusal(code)
            raise Refusal("E_POLICY")
        manifest = read(fresh, "dist/manifest.json", "E_REVISION")
        view = json.loads(manifest)
        require(view.get("offline") == {"records": spec["records"], "assets": spec["assets"]})
        require(manifest == read(operator, "dist/manifest.json", "E_REVISION"), "E_REVISION")
        require(view["scope"] == spec["scope"] and sha(manifest) == spec["manifestSha256"])
        for key, data in inputs.items():
            require(sha(data) == spec[key + "Sha256"])
        for name, item in spec["sources"].items():
            require(sha(read(project, "docs/" + name)) == item["sha256"])
        files = {"mount.txt": spec["scope"]["mount"].encode()}
        for name in ("LICENSE", "THIRD-PARTY-NOTICES.txt", "ACKNOWLEDGEMENTS.md"):
            files[name] = read(ROOT, name)
        for name, item in spec["files"].items():
            if name.startswith("site/"):
                data = read(fresh, "dist/" + name, "E_INTEGRITY")
                installed = read(operator, "dist/" + name, "E_INTEGRITY")
                if data != installed and name.endswith((".js", ".css", ".html", ".svg")):
                    require(not dependencies(installed) - dependencies(data), "E_EXTERNAL")
                require(data == installed and sha(data) == item["sha256"], "E_INTEGRITY")
                files[name] = data
    rows = json.loads(files["site/assets/search.json"])
    files["search.tsv"] = "".join("\t".join(row) + "\n" for row in rows).encode()
    result = encode(files)
    require(sha(result) == spec["payloadSha256"], "E_INTEGRITY")
    return result


def main(blodbok, project, operator, check=None):
    project, operator = Path(project).resolve(), Path(operator).resolve()
    require(project != operator and project not in operator.parents and operator not in project.parents)
    content = payload(blodbok, project, operator)
    if check == "--check":
        return
    with TemporaryDirectory(dir=operator) as temp:
        work = Path(temp)
        (work / "manual.bin").write_bytes(content)
        for name in ("reader.rs", "digest.rs", "view.rs"):
            (work / name).write_bytes(read(ROOT, "scripts/offline/" + name))
        compiled = subprocess.run(["rustc", "--edition=2024", "-C", "opt-level=s",
                                   "-C", "strip=symbols", "reader.rs", "-o", READER],
                                  cwd=work, capture_output=True, timeout=90,
                                  env={**os.environ, "RUSTUP_TOOLCHAIN": "1.100.0",
                                       "BLODBOK_PAYLOAD_SHA256": sha(content)})
        require(compiled.returncode == 0, "E_COMPILE")
        require(payload(blodbok, project, operator) == content)
        approved(operator)
        # Publish a new file atomically. Never replace an earlier copy.
        os.link(work / READER, operator / READER)


if __name__ == "__main__":
    try:
        require(len(sys.argv) == 4 or (len(sys.argv) == 5 and sys.argv[-1] == "--check"))
        main(*sys.argv[1:])
    except Refusal as err:
        sys.exit(str(err))
    except (ValueError, TypeError):
        sys.exit("E_REDISTRIBUTE")
    except (OSError, subprocess.SubprocessError):
        sys.exit("E_REPLACE")
