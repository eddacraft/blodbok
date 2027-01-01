"""Linux integration check. Stop a real renderer and confirm the parent reaps it."""
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

EXE = Path("target/blood/blodbok").resolve()


def interrupt_worker(parent, sig):
    children = Path(f"/proc/{parent.pid}/task/{parent.pid}/children")
    deadline = time.monotonic() + 3
    while parent.poll() is None and time.monotonic() < deadline:
        for pid in children.read_text().split():
            try:
                fd = os.pidfd_open(int(pid))
                try:
                    args = Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0")
                    if args[1:2] == [b"--render-mermaid"] and pid in children.read_text().split():
                        signal.pidfd_send_signal(fd, sig)
                        return int(pid)
                finally:
                    os.close(fd)
            except (ProcessLookupError, FileNotFoundError):
                continue
    raise AssertionError("No active Mermaid worker observed")


def snapshot(project):
    return {p: p.read_bytes() for p in (project / "dist").rglob("*") if p.is_file()}


with tempfile.TemporaryDirectory() as folder:
    project = Path(folder) / "docs site"
    subprocess.run([EXE, "init", project], check=True)
    subprocess.run([EXE, "build", project], check=True)
    before = snapshot(project)
    (project / "docs/index.md").write_text("# Changed\n" + "".join(
        f"\n```mermaid\nflowchart LR\n A --> B{i}\n```\n" for i in range(64)
    ))
    for command, sig, expected in [
        ("check", signal.SIGKILL, "worker failed"),
        ("build", signal.SIGSTOP, "exceeded 4 seconds"),
    ]:
        with subprocess.Popen([EXE, command, project], stderr=subprocess.PIPE, text=True) as parent:
            worker = interrupt_worker(parent, sig)
            started = time.monotonic()
            try:
                _, error = parent.communicate(timeout=9)
            except subprocess.TimeoutExpired:
                parent.kill()
                raise
            elapsed = time.monotonic() - started
            assert parent.returncode == 1 and expected in error and "index.md" in error, error
            if sig == signal.SIGSTOP:
                assert elapsed >= 3.5, elapsed
            assert not Path(f"/proc/{worker}").exists()
            assert snapshot(project) == before and not (project / ".blodbok-building").exists()
            print(f"{command} preserved dist and reaped worker in {elapsed:.2f}s")
