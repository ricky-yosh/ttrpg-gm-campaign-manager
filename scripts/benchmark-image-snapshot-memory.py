#!/usr/bin/env python3
"""Synthetic image-heavy Open comparison for exact headless binaries.

Captures Linux VmRSS/VmHWM or macOS current resident KiB immediately after
compact Open, before any full read. Peak RSS is not available through macOS ps.
These are observations, not cross-platform performance assertions.
The seed and all trial packages are new, disposable, and never owner data.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import platform
import subprocess
from pathlib import Path
import shutil
import statistics
import tempfile
import select
import time


def digest_file(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def manifest(path):
    files = sorted(path.rglob('*'))
    assert not any(f.is_symlink() for f in files), 'unexpected symlink in synthetic package'
    return {str(f.relative_to(path)): digest_file(f) for f in files if f.is_file()}


def status_memory(pid, system=None):
    system = system or platform.system()
    if system == 'Darwin':
        # BSD ps rss is resident set size in 1024-byte units. The child
        # remains open during sampling; do not report a fabricated peak.
        sample = subprocess.run(['/bin/ps', '-p', str(pid), '-o', 'rss='],
                                check=True, capture_output=True, text=True,
                                timeout=5).stdout.strip()
        assert sample.isdecimal() and int(sample) > 0
        return {'VmRSSKiB': int(sample)}
    if system != 'Linux':
        raise ValueError(f'Unsupported memory reporting on {system}')
    rows = dict(line.split(':', 1) for line in Path(f'/proc/{pid}/status').read_text().splitlines() if ':' in line)
    result = {}
    for field in ('VmRSS', 'VmHWM'):
        value, units = rows[field].split()
        assert units == 'kB'
        result[field + 'KiB'] = int(value)
    assert 0 < result['VmRSSKiB'] <= result['VmHWMKiB']
    return result


def main():
    assert __debug__, 'assertions required'
    system = platform.system()
    assert system in ('Linux', 'Darwin'), 'Linux or macOS required'
    if system == 'Linux':
        assert Path('/proc/self/status').is_file(), 'Linux /proc required'
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('baseline', type=Path)
    p.add_argument('candidate', type=Path)
    p.add_argument('evidence', type=Path)
    p.add_argument('--seed-helper', type=Path, required=True,
                   help='repository scripts/benchmark-campaign-loading.py')
    p.add_argument('--repeats', type=int, default=3)
    args = p.parse_args()
    assert 2 <= args.repeats <= 5
    helper = args.seed_helper.resolve(strict=True)
    spec = importlib.util.spec_from_file_location('loading_seed', helper)
    seed = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(seed)
    class TimedHost(seed.Host):
        def call(self, method, **params):
            self.serial += 1
            request = dict(jsonrpc='2.0', id=self.serial, method=method, params=params)
            start = time.monotonic()
            deadline = start + 180
            wire = memoryview(json.dumps(request).encode() + b'\n')
            fd = self.process.stdin.fileno()
            os.set_blocking(fd, False)
            while wire:
                remaining = deadline - time.monotonic()
                if remaining <= 0 or not select.select([], [fd], [], remaining)[1]:
                    raise TimeoutError(f'Synthetic host write timed out for {method}')
                try:
                    sent = os.write(fd, wire)
                except BlockingIOError:
                    continue
                assert sent > 0
                wire = wire[sent:]
            chunks = bytearray()
            while not chunks.endswith(b'\n'):
                remaining = deadline - time.monotonic()
                if remaining <= 0 or not select.select([self.process.stdout], [], [], remaining)[0]:
                    raise TimeoutError(f'Synthetic host read timed out for {method}')
                chunk = os.read(self.process.stdout.fileno(), 1024 * 1024)
                if not chunk:
                    raise RuntimeError(f'Synthetic host closed before reply to {method}')
                chunks.extend(chunk)
                assert len(chunks) <= 256 * 1024 * 1024, 'synthetic reply exceeds benchmark bound'
            received = time.monotonic()
            reply = json.loads(chunks)
            parsed = time.monotonic()
            assert reply['id'] == self.serial and 'result' in reply, (method, reply.get('error'))
            return reply['result'], dict(method=method, bytes=len(chunks),
                                         wireMs=round((received-start)*1000, 2),
                                         parseMs=round((parsed-received)*1000, 2))
    seed.Host = TimedHost
    hosts = {key: value.resolve(strict=True) for key, value in
             [('baseline', args.baseline), ('candidate', args.candidate)]}
    assert all(x.is_file() and os.access(x, os.X_OK) for x in hosts.values())
    hashes = {k: digest_file(v) for k, v in hosts.items()}
    helper_hash = digest_file(helper)
    out = seed.safe_evidence_root(args.evidence)
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    source = out / 'seed.campaign'
    env = {k: v for k, v in os.environ.items() if not k.startswith('CAMPAIGN_')}
    with tempfile.TemporaryDirectory(prefix='private-image-memory-') as private:
        root = Path(private)
        for key, folder in [('HOME', 'home'), ('XDG_STATE_HOME', 'state'), ('LOCALAPPDATA', 'local'),
                            ('XDG_CACHE_HOME', 'cache'), ('XDG_DATA_HOME', 'data'), ('XDG_CONFIG_HOME', 'config'),
                            ('XDG_RUNTIME_DIR', 'runtime')]:
            path = root / folder
            path.mkdir(mode=0o700)
            env[key] = str(path)
        # One exact baseline host builds the same known synthetic 11-map fixture.
        image = seed.png_data_url()
        campaign_id, map_ids = seed.seed(hosts['baseline'], env, source, image)
        source_manifest = manifest(source)
        assert source_manifest and len(map_ids) == seed.RECORDS
        assert hashes['baseline'] == digest_file(hosts['baseline'])
        rows = []
        expected_overview = expected_summaries = None
        for trial in range(args.repeats):
            order = ('baseline', 'candidate') if trial % 2 == 0 else ('candidate', 'baseline')
            for kind in order:
                host_path = hosts[kind]
                assert hashes[kind] == digest_file(host_path)
                # Each Open gets a fresh byte-verified copy; source is never opened again.
                package = out / f'trial-{trial + 1}-{kind}.campaign'
                shutil.copytree(source, package)
                assert manifest(package) == source_manifest
                with seed.Host(host_path, env) as host:
                    overview, measurement = host.call('campaign.open', path=str(package), expectedRevision=0,
                                                       responseView='overview')
                    memory = status_memory(host.process.pid, system)
                    assert overview['revision'] == 1 and not overview['dirty']
                    assert overview['path'] == str(package) and overview['view'] == 'overview'
                    assert overview['campaign']['id'] == campaign_id
                    assert [m['id'] for m in overview['campaign']['maps']] == map_ids
                    comparable = {**overview, 'path': '<synthetic copy>'}
                    if expected_overview is None:
                        expected_overview = comparable
                    assert comparable == expected_overview
                    summaries, _ = host.call('map.list', responseView='summary')
                    assert [m['id'] for m in summaries['maps']] == map_ids
                    if expected_summaries is None:
                        expected_summaries = summaries
                    assert summaries == expected_summaries
                    raw_hashes = {}
                    for map_id in map_ids:
                        result, _ = host.call('map.get', mapId=map_id)
                        assert result['revision'] == 1 and result['map']['id'] == map_id
                        assert result['map']['image']['url'] == image
                        raw_hashes[map_id] = hashlib.sha256(json.dumps(result['map'], sort_keys=True,
                                                                        ensure_ascii=False).encode()).hexdigest()
                        del result
                    live, _ = host.call('presentation.live')
                    assert live is None
                if rows:
                    assert raw_hashes == rows[0]['exactMapHashes']
                assert manifest(source) == source_manifest
                rows.append({'trial': trial + 1, 'binary': kind, **measurement, **memory,
                             'exactMapHashes': raw_hashes, 'liveNull': True})
                # Keep every trial package and all receipts for independent review.
                assert hashes[kind] == digest_file(host_path)
        assert manifest(source) == source_manifest and helper_hash == digest_file(helper)
    fields = ('wireMs', 'VmRSSKiB', 'VmHWMKiB') if system == 'Linux' else ('wireMs', 'VmRSSKiB')
    medians = {kind: {field: statistics.median(row[field] for row in rows if row['binary'] == kind)
                      for field in fields}
               for kind in hosts}
    report = {'hostSha256': hashes, 'seedHelperSha256': helper_hash,
              'seedPackageManifest': source_manifest, 'sourceUnchanged': True,
              'overview': expected_overview, 'mapSummary': expected_summaries,
              'rows': rows, 'medians': medians,
              'scope': ('Linux synthetic compact Open, immediate child /proc VmRSS/VmHWM' if system == 'Linux' else 'macOS synthetic compact Open, immediate child ps rss; peak unavailable') + '; no physical budget claim'}
    (out / 'report.json').write_text(json.dumps(report, indent=2) + '\n')
    print(json.dumps(medians, indent=2))


if __name__ == '__main__':
    main()
