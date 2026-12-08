#!/usr/bin/env python3
"""Benchmark exact ordinary vs compact campaign loading using only synthetic data.

Usage: python scripts/benchmark-campaign-loading.py /path/to/campaign /tmp/new-evidence
Use an immutable/pinned executable. The same saved synthetic package is opened
in independent child hosts, with executable hashes checked at phase boundaries.
No original campaign is read. Wall-clock observations are environment dependent;
serialized reply sizes and exact content assertions are deterministic.
"""
import argparse
import base64
from collections import defaultdict
import hashlib
import json
import os
from pathlib import Path
import random
import statistics
import struct
import subprocess
import tempfile
import time
import zlib

WIDTH, HEIGHT, RECORDS = 1800, 1800, 11
LIMIT = 128 * 1024 * 1024


def png_data_url():
    """Valid deterministic, nearly incompressible RGB PNG under 10 MiB."""
    def chunk(tag, payload):
        return struct.pack(">I", len(payload)) + tag + payload + struct.pack(">I", zlib.crc32(tag + payload))
    stride = WIDTH * 3
    pixels = random.Random(32007).randbytes(stride * HEIGHT)
    rows = b"".join(b"\0" + pixels[y:y+stride] for y in range(0, len(pixels), stride))
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(rows, 1)) + chunk(b"IEND", b"")
    assert len(png) < 10 * 1024 * 1024
    data_url = "data:image/png;base64," + base64.b64encode(png).decode("ascii")
    assert len(data_url) * RECORDS > LIMIT
    return data_url


class Host:
    def __init__(self, binary, env):
        self.process = subprocess.Popen([binary, "serve"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.serial = 0

    def __enter__(self):
        return self

    def __exit__(self, exc_type, _exc, _traceback):
        # Stop only our own synthetic child, even on a parse/assertion failure.
        try:
            self.process.stdin.close()
        except BrokenPipeError:
            pass
        finally:
            self.process.stdout.close()
        try:
            status = self.process.wait(timeout=60)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
            if exc_type is None:
                raise
        else:
            if status != 0 and exc_type is None:
                raise RuntimeError("Synthetic benchmark host did not exit normally")

    def call(self, method, **params):
        self.serial += 1
        request = dict(jsonrpc="2.0", id=self.serial, method=method, params=params)
        wire = json.dumps(request).encode() + b"\n"
        start = time.monotonic()
        self.process.stdin.write(wire)
        self.process.stdin.flush()
        raw = self.process.stdout.readline()
        received = time.monotonic()
        reply = json.loads(raw)
        parsed = time.monotonic()
        assert reply["id"] == self.serial and "result" in reply, (method, reply.get("error"))
        evidence = dict(method=method, bytes=len(raw), wireMs=round((received-start)*1000, 2),
                        parseMs=round((parsed-received)*1000, 2))
        return reply["result"], evidence


def seed(binary, env, package, image):
    with Host(binary, env) as host:
        created, _ = host.call("campaign.new", name="Synthetic loading benchmark", expectedRevision=0)
        rev = created["revision"]
        identity = created["campaign"]["id"]
        npc, _ = host.call("npc.create", name="Synthetic benchmark guard", expectedRevision=rev)
        rev = npc["revision"]
        ids = []
        for i in range(RECORDS):
            made, _ = host.call("map.create", name=f"Synthetic raster {i}", kind="City",
                                image=dict(type="img", url=image), width=WIDTH, height=HEIGHT, expectedRevision=rev)
            ids.append(made["map"]["id"])
            rev = made["revision"]
        saved, _ = host.call("campaign.save", path=str(package), expectedRevision=rev)
        assert not saved["dirty"] and len(saved["campaign"]["maps"]) == RECORDS
        assert [m["id"] for m in saved["campaign"]["maps"]] == ids
        assert all(m["image"]["url"] == image for m in saved["campaign"]["maps"])
    assert len(list((package / "assets").iterdir())) == 1
    return identity, ids


def benchmark(binary, env, package, image, identity, ids, repeats, mode):
    rows = []
    with Host(binary, env) as host:
        campaign_view = dict(responseView="overview") if mode == "compact" else {}
        map_view = dict(responseView="summary") if mode == "compact" else {}
        calls = [("campaign.open", dict(path=str(package), expectedRevision=0, **campaign_view))]
        calls += [("campaign.inspect", campaign_view), ("map.list", map_view)] * repeats
        for method, params in calls:
            result, receipt = host.call(method, **params)
            rows.append(receipt)
            assert result["revision"] == 1
            if method == "map.list":
                maps = result["maps"]
            else:
                assert not result["dirty"] and result["path"] == str(package)
                assert result["campaign"]["id"] == identity
                maps = result["campaign"]["maps"]
            assert [m["id"] for m in maps] == ids
            if mode == "full":
                assert "view" not in result and all(m["image"]["url"] == image for m in maps)
                assert receipt["bytes"] > LIMIT
            elif method == "map.list":
                assert result["view"] == "summary"
                assert maps == [dict(id=i, name=f"Synthetic raster {n}", kind="City", width=WIDTH, height=HEIGHT)
                                for n, i in enumerate(ids)]
                assert receipt["bytes"] < LIMIT // 100
            else:
                assert result["view"] == "overview"
                assert maps == [dict(id=i, name=f"Synthetic raster {n}", locationIds=[], pins=[])
                                for n, i in enumerate(ids)]
                assert receipt["bytes"] < LIMIT // 100
            del maps, result
        on_demand, _ = host.call("map.get", mapId=ids[-1])
        assert on_demand["map"]["image"]["url"] == image and on_demand["revision"] == 1
        live, _ = host.call("presentation.live")
        assert live is None
    return rows


def binary_digest(binary):
    digest = hashlib.sha256()
    with binary.open("rb") as file:
        while chunk := file.read(1024 * 1024):
            digest.update(chunk)
    return digest.hexdigest()


def unchanged_binary(binary, expected):
    actual = binary_digest(binary)
    if actual != expected:
        raise RuntimeError("Host executable changed during benchmark.")
    return actual


def safe_evidence_root(path):
    out = path.resolve()
    if any(parent.suffix.lower() == ".campaign" or (parent / "campaign.sqlite").exists()
           for parent in (out, *out.parents)):
        raise ValueError("Benchmark evidence must not be placed in a campaign package.")
    return out


def main():
    if not __debug__:
        raise RuntimeError("Benchmark verification requires assertions enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", type=Path)
    parser.add_argument("evidence", type=Path, help="Unused synthetic-only directory")
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    assert 1 <= args.repeats <= 10
    binary = args.host.resolve(strict=True)
    before = binary_digest(binary)
    out = safe_evidence_root(args.evidence)
    out.mkdir(parents=True, exist_ok=False)
    env = {key: value for key, value in os.environ.items() if not key.startswith("CAMPAIGN_")}
    with tempfile.TemporaryDirectory(prefix="campaign-loading-bench-") as private:
        profile = Path(private)
        for key, folder in (("HOME", "home"), ("XDG_STATE_HOME", "state"), ("LOCALAPPDATA", "local"),
                            ("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data"), ("XDG_CONFIG_HOME", "config")):
            (profile / folder).mkdir(mode=0o700)
            env[key] = str(profile / folder)
        image = png_data_url()
        package = out / "synthetic.campaign"
        phase_hashes = {"beforeSeed": unchanged_binary(binary, before)}
        identity, ids = seed(binary, env, package, image)
        phase_hashes["afterSeed"] = unchanged_binary(binary, before)
        rows = {}
        for mode in ("full", "compact"):
            phase_hashes[f"before-{mode}"] = unchanged_binary(binary, before)
            rows[mode] = benchmark(binary, env, package, image, identity, ids, args.repeats, mode)
            phase_hashes[f"after-{mode}"] = unchanged_binary(binary, before)
    medians = defaultdict(dict)
    for mode, mode_rows in rows.items():
        for method in ("campaign.open", "campaign.inspect", "map.list"):
            method_rows = [row for row in mode_rows if row["method"] == method]
            medians[method][mode] = {
                "observations": len(method_rows),
                **{field: statistics.median(row[field] for row in method_rows)
                   for field in ("bytes", "wireMs", "parseMs")}
            }
    for method in medians:
        assert medians[method]["compact"]["bytes"] < medians[method]["full"]["bytes"] / 100
    phase_hashes["final"] = unchanged_binary(binary, before)
    report = dict(hostSha256=before, phaseHostSha256=phase_hashes, methodMedians=medians,
                  rows=rows, mapRecords=RECORDS, assetCount=1, imageUrlSha256=hashlib.sha256(image.encode()).hexdigest(),
                  scope="Synthetic map-heavy package; exact full and compact replies in independent host processes; not physical hardware qualification.",
                  timingScope="One independent Open observation per mode; warm Inspect and map.list medians per mode. Wall time depends on host contention and disk/page cache.")
    (out / "report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(medians, indent=2))


if __name__ == "__main__":
    main()
