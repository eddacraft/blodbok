"""Observe the private reader's own outbound attempts, independently of its output."""

import ctypes as c
import os
import signal
import subprocess
import sys
import tempfile
import threading
from contextlib import ExitStack
from pathlib import Path


# Separate executable. Deliberately ignore all network errors, including WSAEACCES.
PROBE = b"""
use std::{net::{SocketAddr, TcpStream, UdpSocket}, time::Duration};
fn main() {
    let dst = SocketAddr::from(([192, 0, 2, 1], 443));
    if std::env::args().nth(1).as_deref() == Some("udp") {
        let s = UdpSocket::bind("0.0.0.0:0").unwrap();
        eprintln!("udp");
        let _ = s.send_to(b"x", dst);
    } else {
        eprintln!("tcp");
        let _ = TcpStream::connect_timeout(&dst, Duration::from_secs(1));
    }
}
"""


def linux_filter(stack):
    """Prepare in the parent. Only load into the single-threaded child before exec."""
    import resource

    class Comparison(c.Structure):
        _fields_ = [("arg", c.c_uint), ("op", c.c_int),
                    ("a", c.c_uint64), ("b", c.c_uint64)]

    lib = c.CDLL("libseccomp.so.2")
    lib.seccomp_init.restype = c.c_void_p
    lib.seccomp_release.argtypes = [c.c_void_p]
    lib.seccomp_release.restype = None
    lib.seccomp_load.argtypes = [c.c_void_p]
    lib.seccomp_rule_add_array.argtypes = [
        c.c_void_p, c.c_uint32, c.c_int, c.c_uint, c.POINTER(Comparison)
    ]
    allow, kill_process, not_equal = 0x7FFF0000, 0x80000000, 1
    ctx = lib.seccomp_init(allow)
    if not ctx:
        raise RuntimeError("seccomp unavailable")
    stack.callback(lib.seccomp_release, ctx)
    # Keep replies on accepted streams (sendto with a null destination).
    # sendmsg and sendmmsg carry addresses behind pointers. Deny both outright.
    for name in (b"connect", b"sendto", b"sendmsg", b"sendmmsg", b"io_uring_setup"):
        nr = lib.seccomp_syscall_resolve_name(name)
        cmp = Comparison(4, not_equal, 0, 0) if name == b"sendto" else None
        if nr < 0 or lib.seccomp_rule_add_array(ctx, kill_process, nr, int(cmp is not None), cmp):
            raise RuntimeError("seccomp rule unavailable")

    def install():
        resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
        if lib.seccomp_load(ctx):
            os._exit(125)

    return install


class Guard:
    """Own all native launches, controls, probe binaries and disposable application state."""

    def __init__(self, reader: Path):
        self.reader = reader.resolve(strict=True)
        self.children = []
        self.stack = ExitStack()
        self.prefix = []
        self.install = None
        self.windows = None
        self.active = False

    def __enter__(self):
        try:
            self.scratch = Path(self.stack.enter_context(tempfile.TemporaryDirectory()))
            self.probe = self.scratch / ("probe.exe" if sys.platform == "win32" else "probe")
            build = subprocess.run(
                ["rustc", "--edition=2024", "--crate-name", "probe", "-o", self.probe, "-"],
                input=PROBE, capture_output=True, cwd=Path(__file__).resolve().parent, timeout=90,
            )
            if build.returncode:
                raise RuntimeError("native negative probe compilation failed")

            if sys.platform == "linux":
                self.install = linux_filter(self.stack)
                self.signal = signal.SIGSYS
            elif sys.platform == "darwin":
                profile = ('(version 1)(allow default)'
                           '(deny network-outbound (remote ip "*:*") (with send-signal SIGKILL))')
                self.prefix = ["/usr/bin/sandbox-exec", "-p", profile]
                self.signal = signal.SIGKILL
            elif sys.platform == "win32":
                from windows_guard import firewall
                self.windows = self.stack.enter_context(firewall(self.reader))
            else:
                raise RuntimeError("unsupported observation platform")

            self.check_probe()
            self.active = True
            return self
        except BaseException:
            self.stack.close()
            raise

    def launch(self, binary, args, cwd):
        home = tempfile.mkdtemp(dir=self.scratch)
        env = dict.fromkeys(("HOME", "USERPROFILE", "XDG_CACHE_HOME", "XDG_CONFIG_HOME",
                             "APPDATA", "LOCALAPPDATA", "TMP", "TEMP", "TMPDIR"), home)
        if self.windows:
            env["SystemRoot"] = os.environ["SystemRoot"]
        if self.install and threading.active_count() != 1:
            raise RuntimeError("seccomp launch requires a single-threaded harness")
        return subprocess.Popen(
            [*self.prefix, binary, *args], cwd=cwd, env=env, preexec_fn=self.install,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )

    def check_probe(self):
        if self.windows:
            self.windows.check_probe(self.probe, self.launch, [p.pid for p in self.children])
            return
        for mode in (("tcp", "udp") if self.install else ("tcp",)):
            with self.launch(self.probe, [mode], self.scratch) as p:
                try:
                    _, marker = p.communicate(timeout=5)
                except subprocess.TimeoutExpired:
                    p.kill()
                    raise RuntimeError("native probe timed out") from None
                if p.returncode != -self.signal or mode.encode() not in marker.splitlines():
                    raise RuntimeError(f"missing {self.signal.name} on blocked {mode} probe")

    def spawn(self, *args: str, cwd: Path):
        if not self.active:
            raise RuntimeError("inactive observation guard")
        child = self.launch(self.reader, args, cwd)
        self.children.append(child)
        return child

    def __exit__(self, exc_type, exc, tb):
        self.active = False
        try:
            for p in self.children:
                if p.poll() is None:
                    p.kill()
                p.wait(timeout=5)
            self.check_probe()
            if not self.children or any(p.returncode != 0 for p in self.children):
                raise RuntimeError("missing or abnormal native reader exit")
            if exc_type is None:
                witness = "WFP-5157" if self.windows else self.signal.name
                print(f"native witness={witness} probes=before+after "
                      f"clean_exits={len(self.children)} denied_attempts=0")
        finally:
            self.stack.close()
