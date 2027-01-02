#!/usr/bin/env -S python3 -IB
"""Disposable Lantern@1 operator. Accept exactly the reviewed public input tree."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / 'scripts'))
import offline as review

GENERATOR = ROOT / 'target/blood/blodbok'


def project(source, operator):
    check = review.require
    check(source.resolve() == source and operator.resolve() == operator)
    check(source != operator and source not in operator.parents and operator not in source.parents)
    check(set(p.name for p in source.iterdir()) == {'blodbok.toml', 'docs'})
    check(review.read(source, 'blodbok.toml') == b'')
    check(not os.path.lexists(operator / 'dist'), 'E_REPLACE')
    inventory = review.read(ROOT, 'plans/verification/offline/inventory.json')
    check(review.sha(inventory) == review.INVENTORY)
    spec = json.loads(inventory)
    docs = source / 'docs'
    check(not docs.is_symlink() and docs.is_dir())
    check({f.relative_to(docs).as_posix() for f in docs.rglob('*')} == set(spec['sources']) | {'fonts'})
    with TemporaryDirectory(dir=operator) as scratch:
        work = Path(scratch)
        for name in ('policy', 'request'):
            raw = review.read(operator, name + '.json')
            check(review.sha(raw) == spec[name + 'Sha256'], 'E_POLICY')
            (work / (name + '.json')).write_bytes(raw)
        for name, item in spec['sources'].items():
            data = review.read(source, 'docs/' + name)
            check(review.sha(data) == item['sha256'], 'E_REVISION')
            dest = work / 'docs' / name
            dest.parent.mkdir(exist_ok=True, parents=True)
            if name.endswith('.md'):
                # Map governed defaults to explicit public-generator metadata
                # in a private workspace. Nothing in this intermediate is served.
                first = b'sidebar_position: 1\n' if name == 'index.md' else b''
                data = b'---\nicon: file\ngroup: Documentation\n' + first + b'---\n' + data
            dest.write_bytes(data)
        (work / 'blodbok.toml').write_bytes(b'name = "Documentation"\nmount = "/manual/"\n')
        for cmd in ([GENERATOR, 'build', work], [os.environ['LANTERN_PROJECTOR'], 'project']):
            child = subprocess.run(cmd, cwd=work, timeout=15, capture_output=True)
            check(child.returncode == 0, 'E_POLICY')
        bundle = work / 'bundle'
        bundle.mkdir()
        manifest = review.read(work, 'manifest.json')
        check(review.sha(manifest) == spec['manifestSha256'], 'E_REVISION')
        (bundle / 'manifest.json').write_bytes(manifest)
        site = work / 'dist'
        files = [key for key in spec['files'] if key.startswith('site/')]
        check({p.relative_to(site).as_posix() for p in site.rglob('*') if not p.is_dir()}
              == {p[5:] for p in files} | {'.blodbok-output'})
        for key in files:
            data = review.read(work, 'dist/' + key[5:])
            check(review.sha(data) == spec['files'][key]['sha256'], 'E_INTEGRITY')
            (bundle / key).parent.mkdir(parents=True, exist_ok=True)
            (bundle / key).write_bytes(data)
        check(not os.path.lexists(operator / 'dist'), 'E_REPLACE')
        bundle.rename(operator / 'dist')


if __name__ == '__main__':
    try:
        review.require(len(sys.argv) == 5 and sys.argv[1] == 'build' and sys.argv[3] == '--policy')
        project(Path(sys.argv[2]), Path(sys.argv[4]))
    except review.Refusal as e:
        sys.exit('blodbok: ' + str(e))
    except (KeyError, OSError, subprocess.SubprocessError):
        sys.exit('blodbok: E_POLICY')
