"""Temporary Windows Filtering Platform observation for disposable Windows runners."""

import ctypes
import os
import shutil
import subprocess
import sys
import tempfile
import time
import uuid
from contextlib import ExitStack, contextmanager
from pathlib import Path


# Audit Filtering Platform Connection, independent of the Windows display language.
SUBCATEGORY = uuid.UUID("0CCE9226-69AE-11D9-BED3-505054503030")
Guid = ctypes.c_ubyte * 16


class AuditPolicy(ctypes.Structure):
    _fields_ = [("subcategory", Guid), ("flags", ctypes.c_uint32), ("category", Guid)]


def run(label, *cmd, **env):
    result = subprocess.run(cmd, env={**os.environ, **env}, capture_output=True, timeout=45)
    if result.returncode:
        # Report only known control failures. Never expose event data or paths.
        for reason in ("reader block missing", "firewall inactive", "log reset",
                       "lost audit records", "reader attempt", "unexpected denial",
                       "incomplete window"):
            if reason.encode() in result.stderr:
                raise RuntimeError(reason)
        raise RuntimeError(f"Windows {label} failed")
    return result.stdout.decode("oem").strip()


def powershell(label, script, **env):
    return run(label, "powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
               "$ErrorActionPreference = 'Stop'\n" + script, **env)


def failure_audit():
    # Read AUDIT_POLICY_INFORMATION directly. The text report can contain
    # extra rows and localised column values even for a single subcategory.
    api = ctypes.windll.advapi32
    query = api.AuditQuerySystemPolicy
    query.argtypes = [ctypes.POINTER(Guid), ctypes.c_uint32,
                      ctypes.POINTER(ctypes.POINTER(AuditPolicy))]
    query.restype = ctypes.c_ubyte
    api.AuditFree.argtypes = [ctypes.c_void_p]
    api.AuditFree.restype = None
    key = Guid.from_buffer_copy(SUBCATEGORY.bytes_le)
    result = ctypes.POINTER(AuditPolicy)()
    if not query(ctypes.byref(key), 1, ctypes.byref(result)) or not result:
        raise RuntimeError("Windows audit query failed")
    try:
        policy = result.contents
        if bytes(policy.subcategory) != SUBCATEGORY.bytes_le or policy.flags not in (0, 1, 2, 3, 4):
            raise RuntimeError("unknown audit setting")
        return bool(policy.flags & 2)  # POLICY_AUDIT_EVENT_FAILURE
    finally:
        api.AuditFree(result)


def set_failure_audit(enabled):
    mode = "enable" if enabled else "disable"
    run("audit change", "auditpol.exe", "/set",
        "/subcategory:{" + str(SUBCATEGORY) + "}", "/failure:" + mode)
    if failure_audit() != enabled:
        raise RuntimeError("audit setting did not take effect")


RULE_CHECK = """
$rule = Get-NetFirewallRule -PolicyStore ActiveStore -Name $env:FJ_RULE
$app = $rule | Get-NetFirewallApplicationFilter
if ($rule.Enabled -ne 'True' -or $rule.Action -ne 'Block' -or
    $rule.Direction -ne 'Outbound' -or $app.Program -ne $env:FJ_READER) {
    throw 'reader block missing'
}
if (Get-NetFirewallProfile -PolicyStore ActiveStore | Where-Object Enabled -ne 'True') {
    throw 'firewall inactive'
}
"""

# Inspect only record continuity, loss indicators and denied connection fields.
# No event contents leave PowerShell. Check IDs as well as paths so that an
# unexpected identity or a second process at this exact path fails closed.
CHECK_WINDOW = """
$first = [long]$env:FJ_FIRST
$last = (Get-WinEvent -LogName Security -MaxEvents 1).RecordId
if ($last -lt $first) { throw 'log reset' }
$seen = $first
$hits = 0
if ($last -gt $first) {
    $filter = '*[System[EventRecordID > {0} and EventRecordID <= {1}]]' -f $first,$last
    Get-WinEvent -LogName Security -FilterXPath $filter -Oldest | ForEach-Object {
        $seen++
        if ($_.RecordId -ne $seen -or $_.Id -in 1100,1101,1102,1104,1108,4612) {
            throw 'lost audit records'
        }
        if ($_.Id -eq 5157) {
            $fields = @{}
            foreach ($field in ([xml]$_.ToXml()).Event.EventData.Data) {
                $fields[$field.Name] = $field.InnerText
            }
            $owner = [long]$fields.ProcessID
            $ours = $fields.Application -eq $env:FJ_DEVICE
            if ($env:FJ_MEASURED -and [string]$owner -in ($env:FJ_MEASURED -split ',')) {
                throw 'reader attempt'
            }
            if ($ours -or $owner -eq [long]$env:FJ_PROBE) {
                if (-not $ours -or $owner -ne [long]$env:FJ_PROBE -or
                    $fields.DestAddress -ne '192.0.2.1' -or $fields.DestPort -ne '443' -or
                    $fields.Protocol -ne '6' -or $fields.Direction -ne '%%14593') {
                    throw 'unexpected denial'
                }
                $hits++
            }
        }
    }
}
if ($seen -ne $last) { throw 'incomplete window' }
'{0},{1}' -f $last,$hits
"""


class Observer:
    def __init__(self, reader, rule):
        self.reader = reader
        self.rule = dict(FJ_RULE=rule, FJ_READER=str(reader))
        device = ctypes.create_unicode_buffer(1024)
        if not ctypes.windll.kernel32.QueryDosDeviceW(reader.drive, device, len(device)):
            raise RuntimeError("cannot resolve reader device path")
        self.device = device.value + str(reader)[len(reader.drive):]
        self.start = int(powershell("audit cursor",
                                    "(Get-WinEvent -LogName Security -MaxEvents 1).RecordId"))

    def check_probe(self, probe, launch, measured):
        powershell("active block check", RULE_CHECK, **self.rule)
        if not failure_audit():
            raise RuntimeError("missing failure audit")
        # Run a different image at the *same* program path. Always put the
        # original back, even when the probe times out or fails to launch.
        saved = self.reader.with_name(self.rule["FJ_RULE"] + ".saved")
        self.reader.rename(saved)
        try:
            shutil.copyfile(probe, self.reader)
            with launch(self.reader, [], probe.parent) as p:
                try:
                    _, marker = p.communicate(timeout=5)
                except subprocess.TimeoutExpired:
                    p.kill()
                    raise RuntimeError("Windows probe timed out") from None
                if p.returncode or b"tcp" not in marker.splitlines() or p.pid in measured:
                    raise RuntimeError("unexpected Windows probe exit or PID reuse")
        finally:
            saved.replace(self.reader)

        deadline = time.monotonic() + 15
        while True:
            counts = powershell("audit window", CHECK_WINDOW,
                                FJ_FIRST=str(self.start), FJ_DEVICE=self.device,
                                FJ_MEASURED=",".join(map(str, measured)), FJ_PROBE=str(p.pid))
            end, hits = map(int, counts.split(","))
            if hits:
                self.start = end
                return
            if time.monotonic() >= deadline:
                raise RuntimeError("missing Windows probe event 5157")
            time.sleep(0.25)


@contextmanager
def firewall(reader):
    if (sys.platform != "win32" or os.environ.get("GITHUB_ACTIONS") != "true" or
            os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted" or
            not any(reader.is_relative_to(Path(root).resolve())
                    for root in (tempfile.gettempdir(), os.environ["RUNNER_TEMP"]))):
        raise RuntimeError("Windows controls require an isolated hosted runner and temporary reader")
    rule = "blodbok-" + uuid.uuid4().hex
    with ExitStack() as cleanup:
        if not failure_audit():
            cleanup.callback(set_failure_audit, False)
            set_failure_audit(True)
        cleanup.callback(powershell, "rule cleanup",
                         "Remove-NetFirewallRule -Name $env:FJ_RULE", FJ_RULE=rule)
        powershell("reader block", """
New-NetFirewallRule -Name $env:FJ_RULE -DisplayName $env:FJ_RULE -Direction Outbound -Action Block -Program $env:FJ_READER -Enabled True -Profile Any | Out-Null
""", FJ_RULE=rule, FJ_READER=str(reader))
        yield Observer(reader, rule)
