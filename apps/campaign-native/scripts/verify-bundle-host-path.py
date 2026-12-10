#!/usr/bin/env python3
"""Debug Rune replay of bundle host resolution on a synthetic .app layout.

The GUI/host must be a matching runnable pair for the current OS. A Linux
layout replay is not a Mach-O, Finder launch or native macOS acceptance test.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from replay_evidence import safe_output


def sha(path):
    with path.open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def main():
    assert __debug__, 'assertions required'
    host = Path(os.environ['CAMPAIGN_HOST']).resolve(strict=True)
    gui = Path(os.environ['CAMPAIGN_NATIVE_BIN']).resolve(strict=True)
    out = safe_output(Path(sys.argv[1])) if len(sys.argv) == 2 else Path(tempfile.mkdtemp(prefix='bundle-host-replay-'))
    out.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix='synthetic-', dir=out))
    bundle = work / 'Example.APP' / 'Contents' / 'MacOS'
    bundle.mkdir(parents=True)
    executable = bundle / 'campaign-native'
    sibling = bundle / 'campaign'

    def exact_copy(source, destination):
        try:
            os.link(source, destination)
        except OSError:
            shutil.copy2(source, destination)
        assert sha(source) == sha(destination)

    exact_copy(gui, executable)
    env = {key: value for key, value in os.environ.items() if not key.startswith('CAMPAIGN_')}
    for key, folder in [('HOME', 'home'), ('XDG_STATE_HOME', 'state'), ('XDG_CONFIG_HOME', 'config'),
                        ('XDG_CACHE_HOME', 'cache'), ('XDG_DATA_HOME', 'data'), ('XDG_RUNTIME_DIR', 'runtime')]:
        value = work / folder
        value.mkdir(mode=0o700)
        env[key] = str(value)

    def replay(name, override, expected):
        tree = work / (name + '.json')
        with (work / (name + '.log')).open('w') as log:
            subprocess.run([executable, '--realtime', '--window', 'gm', '--scale', '1', '--size', '1600x1000',
                            '--at', '2.0', '--tree', tree, '--snap', work / (name + '.png')],
                           env=dict(env, CAMPAIGN_HOST=str(override)), cwd=work, stdout=log,
                           stderr=subprocess.STDOUT, check=True, timeout=90)
        rows = [e.get('text') for e in json.loads(tree.read_text())['elements'] if e.get('key') == 'status' and not e.get('exiting', False)]
        assert len(rows) == 1 and expected in rows[0], (name, rows)
        return rows[0]

    rejected = 'The app bundle is missing its campaign host.'
    results = {'missing': replay('missing', host, rejected)}
    sibling.symlink_to(host)
    results['symlink'] = replay('symlink', host, rejected)
    sibling.unlink()  # removes only the synthetic link, never the host
    exact_copy(host, sibling)
    results['sibling'] = replay('sibling', work / 'missing-override', 'Ready. Create or open a campaign.')
    report = {'passed': True, 'scope': 'synthetic bundle path replay, not Finder launch',
              'nativeSha256': sha(gui), 'hostSha256': sha(host), 'results': results}
    (work / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(report))


if __name__ == '__main__':
    main()
