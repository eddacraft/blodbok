"""Linux private rehearsal. No release, no package outputs outside disposable storage."""
import base64
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from project import review


def module(path):
    spec = importlib.util.spec_from_file_location('original', path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


original = module(ROOT / 'scripts/rehearse-offline.py')
verify_only = sys.argv[1:] == ['--verify-only']
if not verify_only and len(sys.argv) != 3:
    sys.exit('usage: run.sh --verify-only | READER_SOURCE CHROME')
projector = HERE / 'project.py'
stats = {}


def compile_reader(case):
    args = (projector, case.project, case.operator)
    spec = review.approved(case.operator)
    content = review.payload(*args)
    review.require(review.sha(content) == spec['payloadSha256'])
    dest = case.operator / original.EXE
    review.require(not os.path.lexists(dest), 'E_REPLACE')
    with TemporaryDirectory(dir=case.operator) as temp:
        app = Path(temp)
        (app / 'src').mkdir()
        for name in spec['files']:
            if name == 'search.tsv':
                continue
            if name == 'mount.txt':
                data = spec['scope']['mount'].encode()
            elif name.startswith('site/'):
                data = review.read(case.operator, 'dist/' + name)
            else:
                data = review.read(ROOT, name)
            review.require(review.sha(data) == spec['files'][name]['sha256'])
            (app / name).parent.mkdir(exist_ok=True, parents=True)
            (app / name).write_bytes(data)
        (app / 'paths').write_text('\n'.join(sorted(spec['files'])))
        # This worker must also reject a missing grant in its own process.
        worker = [os.environ['LANTERN_PROJECTOR'], 'pack']
        assert subprocess.run(worker, cwd=app, timeout=5).returncode == 1
        assert not (app / 'src/site.blood').exists()
        (app / 'approval.json').write_bytes(review.read(case.operator, 'approval.json'))
        proc = subprocess.run(worker, cwd=app, timeout=5, capture_output=True)
        review.require(proc.returncode == 0, 'E_INTEGRITY')
        encoded = base64.b64encode(content)
        review.require((app / 'src/site.blood').read_bytes().count(encoded) == 1, 'E_INTEGRITY')
        if verify_only:
            return
        reader_src = Path(sys.argv[1]).resolve()
        for path, pin in [
            ('package.blood', '4bbd7e1d4be2d2e9a3d3b17f01e43c1a2b594ac4625afb667bdde480dca06d12'),
            ('reader.blood', '507f53913aeea9bea51f296eedcd4c875f23038b88fb7110638428f731fb7b5e')
        ]:
            data = review.read(reader_src, path)
            review.require(review.sha(data) == pin)
            (app / ('src' if path == 'reader.blood' else '.') / path).write_bytes(data)
        compiled = app / original.EXE
        env = dict(os.environ, HOME=temp, TMPDIR=temp, BLOOD_OFFLINE='1')
        cmd = ['blood', '--db', str(app / 'store'), 'build', 'reader.main', '-o', compiled]
        proc = subprocess.run(cmd, cwd=app, capture_output=True, timeout=90, env=env)
        review.require(proc.returncode == 0, 'E_COMPILE')
        review.require(compiled.read_bytes().count(encoded) == 1, 'E_INTEGRITY')
        review.require(review.payload(*args) == content)
        review.approved(case.operator)
        os.link(compiled, dest)
    return encoded


def refuse(action, expected):
    try:
        action()
    except review.Refusal as e:
        assert str(e) == expected, e
        return
    raise AssertionError('accepted invalid input')


def counterexamples():
    for fault in ('extra', 'changed', 'linked', 'scope', 'denied'):
        with TemporaryDirectory() as temp:
            case = original.Lantern(Path(temp), projector)
            if fault == 'extra':
                (case.docs / 'draft.md').write_text('# Draft')
            elif fault == 'changed':
                (case.docs / 'east.md').write_text('# Changed')
            elif fault == 'linked':
                (case.docs / 'east.md').unlink()
                (case.docs / 'east.md').symlink_to('west.md')
            elif fault == 'scope':
                case.request['scope']['audience'] = 'private'
                case.save()
            else:
                case.policy['denied'].append('home')
                case.save()
            assert case.build().returncode != 0 and not (case.operator / 'dist').exists()
    with TemporaryDirectory() as temp:
        case = original.Lantern(Path(temp), projector)
        assert case.build().returncode == 0
        (case.operator / 'approval.json').unlink()
        refuse(lambda: compile_reader(case), 'E_REDISTRIBUTE')
        case.grant['approved'] = False
        case.save()
        refuse(lambda: compile_reader(case), 'E_REDISTRIBUTE')
        case.grant['approved'] = True
        case.save()
        (case.operator / 'dist/site/east/index.html').write_text('damage')
        refuse(lambda: compile_reader(case), 'E_INTEGRITY')
        assert not (case.operator / original.EXE).exists()


def build(directory):
    with TemporaryDirectory() as temp:
        case = original.Lantern(Path(temp), projector)
        start = time.monotonic_ns()
        assert case.build().returncode == 0
        stats['render_ns'] = time.monotonic_ns() - start
        start = time.monotonic_ns()
        encoded = compile_reader(case)
        stats['package_ns'] = time.monotonic_ns() - start
        refuse(lambda: compile_reader(case), 'E_REPLACE')
        reader = directory / original.EXE
        shutil.copy2(case.operator / original.EXE, reader)
        damaged = case.operator / 'bad'
        damaged.write_bytes(reader.read_bytes().replace(encoded, b'Z' + encoded[1:]))
        damaged.chmod(0o700)
        p = subprocess.run([damaged, 'search', 'saffron'], capture_output=True, timeout=5)
        assert p.returncode == 1 and not p.stdout and p.stderr.strip() == b'E_INTEGRITY'
    assert not Path(temp).exists() and list(directory.iterdir()) == [reader]
    return reader


def main():
    if (not __debug__ or not sys.flags.isolated or os.getuid() == 0 or
            os.environ.get('BLODBOK_REHEARSAL') != original.PIN or
            [r.split(':')[0].strip() for r in Path('/proc/net/dev').read_text().splitlines()[2:]] != ['lo']):
        sys.exit('E_REDISTRIBUTE')
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        os.environ['LANTERN_PROJECTOR'] = str(work / 'lantern')
        subprocess.run(['blood', '--db', str(work / 'store'), 'build', 'lantern.main', '-o', work / 'lantern'],
                       cwd=HERE / 'projector', check=True, timeout=90)
        counterexamples()
        if verify_only:
            with TemporaryDirectory() as base:
                case = original.Lantern(Path(base), projector)
                assert case.build().returncode == 0
                compile_reader(case)
                assert not (case.operator / original.EXE).exists()
            print('Verified Lantern projection, private encoding and refusal controls')
            return
        # Select a hash-pinned sandboxed shell without changing browser assertions.
        shell = Path(sys.argv[2]).resolve()
        assert review.sha(shell.read_bytes()) == 'a8b58fe0879807d121e7e969032a896f890492a4a2ca125918cee67bff6665f9'
        browser = (ROOT / 'scripts/offline/browser.mjs').read_text()
        chrome = "['/usr/bin/google-chrome', '/usr/bin/chromium']"
        assert browser.count(chrome) == 1
        (work / 'scripts/offline').mkdir(parents=True)
        (work / 'scripts/offline/browser.mjs').write_text(browser.replace(chrome, json.dumps([str(shell)])))
        normal = original.browser
        def check(guard, directory):
            assert not original.run(guard.spawn('search', 'no-such-word', cwd=directory))
            original.ROOT = work
            try:
                normal(guard, directory)
            finally:
                original.ROOT = ROOT
        original.browser = check
        original.build = build
        with TemporaryDirectory() as run:
            stats.update(original.measure(Path(run)))
    print(json.dumps(stats))


if __name__ == '__main__':
    main()
