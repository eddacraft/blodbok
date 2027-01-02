"""Verify the pinned toolchain before running any Blood code."""
import hashlib
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / 'target'
CACHE = TARGET / 'cache'
VERSION = '0.0.30'
HOSTS = {
    ('Linux', 'x86_64'): ('linux-x86_64', '634709a5df3dcea0b6922ad6d48c426cfe92987f1457c4a13e678ab4915cf1ab'),
    ('Linux', 'aarch64'): ('linux-arm64', 'db755c912a1de54152ba1cb7bebcc0cf7266356416df4f29e650df3bae96a387'),
    ('Darwin', 'arm64'): ('macos-arm64', '302e8fa1c7cdf15822870f8c4577eb7fd1f4796f06beedba6f545f2ac55007ed'),
    ('Windows', 'amd64'): ('windows-x86_64', 'cd2afe5aeeb4a63d72cf7800b27bb349a99b069ddbae7592852778dbf9fddbec'),
}
SOURCE_SHA256 = '29e0f3b40f6ef090eb334f1909a25c95c7194065a64277b2a367e8b742040b26'


def archive(temp, name, url, expected):
    cached = CACHE / name
    path = cached if cached.exists() else temp / name
    if path != cached:
        subprocess.run(['curl', '-fsSL', '--retry', '3', url, '-o', path], check=True)
    digest = hashlib.sha256()
    with path.open('rb') as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b''):
            digest.update(chunk)
    if digest.hexdigest() != expected:
        raise SystemExit(f'SHA-256 mismatch for {path} (received {digest.hexdigest()})')
    if path != cached:
        path.replace(cached)
    return cached


def main(action):
    key = platform.system(), platform.machine().lower()
    if key not in HOSTS:
        raise SystemExit(f'No pinned Blood compiler for {key}')
    cc = shutil.which(os.environ.get('BLOOD_CC', 'clang'))
    if not cc:
        raise SystemExit('Set BLOOD_CC to Clang 19 or later')
    banner = subprocess.check_output([cc, '--version'], text=True).splitlines()[0]
    version = re.search(r'\bclang version (\d+)\.', banner)
    if not version or int(version[1]) < 19:
        raise SystemExit(f'Clang 19 or later required, found {banner}')
    host, digest = HOSTS[key]
    windows = key[0] == 'Windows'
    suffix = '.exe' if windows else ''
    name = f'blood-{VERSION}-{host}' + ('.zip' if windows else '.tar.gz')
    CACHE.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=TARGET, prefix='build-') as scratch:
        temp = Path(scratch)
        compiler = archive(temp, name,
                           f'https://github.com/anomalyco/blood/releases/download/v{VERSION}/{name}', digest)
        if action == 'build':
            sources = archive(temp, f'blood-{VERSION}-src.tar.gz',
                              f'https://codeload.github.com/anomalyco/blood/tar.gz/refs/tags/v{VERSION}',
                              SOURCE_SHA256)
        tool = temp / 'tool'
        tool.mkdir()
        # Just may inherit Git Bash's GNU tar, which interprets a drive
        # letter as a remote host. Windows ships bsdtar with ZIP support.
        tar = str(Path(os.environ['SystemRoot']) / 'System32' / 'tar.exe') if windows else 'tar'
        subprocess.run([tar, 'xf', compiler, '-C', tool], check=True)
        blood = tool / ('bin/blood.exe' if windows else 'blood')
        env = dict(os.environ, BLOOD_OFFLINE='1', BLOOD_CC=cc)

        # Isolate the runner's compiler store from the generator workspace.
        runner = temp / 'runner'
        shutil.copytree(ROOT / 'scripts/tasks', runner / 'tasks')
        (runner / 'workspace.blood').write_text('Workspace { members: ["tasks"] }\n', encoding='utf-8')
        tasks = TARGET / ('tasks' + suffix)
        subprocess.run([blood, 'build', 'tasks.main', '-o', 'runner' + suffix],
                       check=True, cwd=runner, env=env)
        (runner / ('runner' + suffix)).replace(tasks)
        if action == 'build':
            # The Blood build extracts in scratch. Keep the archive path
            # relative to that directory, even when it is on a Windows drive.
            subprocess.run([tasks, 'build', temp, blood, host, os.path.relpath(sources, temp).replace(os.sep, '/')],
                           check=True, cwd=ROOT, env=env)


if __name__ == '__main__':
    if sys.argv[1:] not in (['build'], ['tasks']):
        raise SystemExit('usage: bootstrap.py build|tasks')
    main(sys.argv[1])
