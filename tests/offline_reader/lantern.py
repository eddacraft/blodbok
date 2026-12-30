"""Independent synthetic operator. No application imports or real grants."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "plans/verification/offline"
PIN = "c7dcf2e490e5f12eb35c79fbe17b02559ceaa61d2748b2d69b2d96c38de0d54f"
PAYLOAD = "8f36a41c0dd6b9beeef5c147fe5664f5892c679fe6217188e22a05a1669e48f8"
HITS = ["/manual/east/#colour-key", "/manual/west/#colour-key"]
EXE = "reader.exe" if sys.platform == "win32" else "reader"


def write(path, value):
    path.write_bytes((json.dumps(value, sort_keys=True, indent=2) + "\n").encode())


class Lantern:
    def __init__(self, root, blodbok):
        self.root = root
        self.script = ROOT / "scripts/offline.py"
        self.blodbok = Path(blodbok).resolve()
        self.project = root / "project"
        self.docs = self.project / "docs"
        self.docs.mkdir(parents=True)
        (self.project / "blodbok.toml").write_bytes(b"")
        self.operator = root / "operator"
        self.operator.mkdir()
        raw = (FIXTURE / "inventory.json").read_bytes()
        assert hashlib.sha256(raw).hexdigest() == PIN
        self.inventory = json.loads(raw)
        fixture = json.loads((FIXTURE / "manual.json").read_bytes())
        for key, text in fixture["sources"].items():
            (self.docs / key).write_bytes(text.encode())
        for key, source in fixture["copies"].items():
            path = self.docs / key
            path.parent.mkdir(exist_ok=True)
            folder = ROOT if source.startswith("web/") else self.docs
            path.write_bytes((folder / source).read_bytes())
        self.request, self.policy = fixture["request"], fixture["policy"]
        self.grant = {
            "scope": dict(self.request["scope"]), "approved": True, "cannotRecall": True,
            "inventorySha256": PIN, "payloadSha256": PAYLOAD, "destination": "private-rehearsal",
        }
        self.save()

    def save(self):
        write(self.operator / "request.json", self.request)
        write(self.operator / "policy.json", self.policy)
        write(self.operator / "approval.json", self.grant)

    def build(self):
        return subprocess.run([self.blodbok, "build", self.project, "--policy", self.operator],
                              capture_output=True, timeout=30)

    def pack(self, *args, **kwargs):
        return subprocess.run([sys.executable, "-I", self.script,
                               self.blodbok, self.project, self.operator, *args],
                              capture_output=True, timeout=120, **kwargs)
