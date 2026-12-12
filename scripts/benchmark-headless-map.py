#!/usr/bin/env python3
"""Measure a fixed synthetic tabletop map journey through the real local CLI.

Requires Pillow. No real campaign can be supplied; temporary data is removed.
Timings are end-to-end JSON-RPC wall time (including serialization). This is a
headless baseline, not an agreed budget, native frame-rate or release claim.
"""
from __future__ import annotations

import base64
from collections import defaultdict
import io
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import resource
import statistics
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
def peak_child_rss_kib(value, system):
    """getrusage reports bytes on Darwin, KiB on Linux."""
    if system == "Darwin":
        return (value + 1023) // 1024
    if system == "Linux":
        return value
    raise ValueError(f"Unsupported peak RSS units on {system}")


WIDTH, HEIGHT = 4096, 3072
PINS = 256
QUERIES = 40
CANARY = "PRIVATE_BENCH_"
FOG = (20, 22, 27)


class Host:
    def __init__(self, binary: Path):
        self.binary = binary
        self.child = subprocess.Popen([str(binary), "serve"], stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, text=True)
        self.id = 0
        self.revision = 0
        self.times = defaultdict(list)
        self.reply_bytes = defaultdict(list)

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc, tb):
        self.child.stdin.close()
        self.child.stdout.close()
        try:
            code = self.child.wait(timeout=15)
        except subprocess.TimeoutExpired:
            self.child.terminate()
            code = self.child.wait(timeout=15)
        if exc is None and code != 0:
            raise RuntimeError(f"host exited {code}")

    def call(self, method, *, expect_error=False, **params):
        self.id += 1
        start = time.perf_counter()
        self.child.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.id,
                                           "method": method, "params": params}) + "\n")
        self.child.stdin.flush()
        line = self.child.stdout.readline()
        msg = json.loads(line)
        assert msg["id"] == self.id, (method, msg)
        if expect_error:
            assert "error" in msg, method
            return msg["error"]
        assert "result" in msg, (method, msg)
        result = msg["result"]
        self.times[method].append((time.perf_counter() - start) * 1000)
        self.reply_bytes[method].append(len(line.encode("utf-8")))
        if isinstance(result, dict) and "revision" in result:
            self.revision = result["revision"]
        return result

    def edit(self, method, **params):
        return self.call(method, expectedRevision=self.revision, **params)

    def present(self, method, **params):
        status = self.call("presentation.status")
        return self.call(method, campaignId=status["campaignId"],
                         expectedPresentationRevision=status["presentationRevision"], **params)

    def report(self):
        return {method: {"count": len(times), "medianMs": round(statistics.median(times), 2),
                         "p95Ms": round(sorted(times)[math.ceil(len(times)*.95)-1], 2),
                         "maxMs": round(max(times), 2), "maxReplyBytes": max(self.reply_bytes[method])}
                for method, times in sorted(self.times.items())}


def fixture_png():
    from PIL import Image, ImageDraw

    image = Image.new("RGB", (WIDTH, HEIGHT), (215, 19, 175))
    draw = ImageDraw.Draw(image)
    for y in range(0, HEIGHT, 64):
        for x in range(0, WIDTH // 2, 64):
            color = (26 + (x // 64 % 3)*20, 90 + (y // 64 % 4)*15, 100)
            draw.rectangle((x, y, x+63, y+63), fill=color)
            draw.line((x, y, x+63, y+63), fill=(120, 160, 155), width=2)
    buf = io.BytesIO()
    image.save(buf, format="PNG")
    return buf.getvalue()


def point(x, y):
    return {"x": x, "y": y}


def validate_frame(frame, *, full):
    from PIL import Image

    assert frame["kind"] == "map" and frame["title"] == "Lantern atlas"
    assert set(frame) == {"kind", "title", "width", "height", "imageUrl", "markers"}
    assert (frame["width"], frame["height"]) == (WIDTH, HEIGHT)
    public_meta = json.dumps({k: v for k, v in frame.items() if k != "imageUrl"})
    assert CANARY not in public_meta
    assert len(frame["markers"]) == (32 if full else 16)
    assert all(set(m) <= {"kind", "x", "y", "label"} for m in frame["markers"])
    raster = Image.open(io.BytesIO(base64.b64decode(frame["imageUrl"].split(",", 1)[1]))).convert("RGB")
    assert raster.size == (WIDTH, HEIGHT)
    assert raster.getpixel((WIDTH // 4, HEIGHT // 2)) != FOG
    right = raster.crop((WIDTH//2, 0, WIDTH, HEIGHT))
    if full:
        assert right.getpixel((100, 100)) != FOG
    else:
        assert right.getextrema() == tuple((v, v) for v in FOG), right.getextrema()
    return frame["imageUrl"]


def main():
    if not __debug__:
        raise RuntimeError("benchmark assertions must be enabled; do not use python -O")
    binary = Path(os.environ.get("CAMPAIGN_HOST", str(ROOT / "target/debug/campaign"))).resolve(strict=True)
    png = fixture_png()
    with tempfile.TemporaryDirectory(prefix="campaign-large-map-benchmark-") as temp:
        path = str(Path(temp) / "synthetic.campaign")
        with Host(binary) as h:
            h.edit("campaign.new", name=CANARY + "CAMPAIGN")
            location = h.edit("location.create", name=CANARY + "LOCATION")["location"]["id"]
            h.edit("campaign.save", path=path)
            prepared = h.call("asset.prepareImage", base64=base64.b64encode(png).decode())
            assert (prepared["width"], prepared["height"]) == (WIDTH, HEIGHT)
            asset = h.call("asset.import", data=prepared["dataUrl"])["url"]
            pins = [{"id": f"{CANARY}PIN_ID_{i}", "label": f"{CANARY}PIN_LABEL_{i}",
                     "x": ((i % 16)+.5)/16, "y": ((i // 16)+.5)/16,
                     "locationId": location, "destinationMapId": None} for i in range(PINS)]
            map_id = h.edit("map.create", name=CANARY + "ATLAS", kind="World", width=WIDTH,
                            height=HEIGHT, image={"type": "img", "url": asset}, pins=pins,
                            party=None)["map"]["id"]
            h.edit("map.configure", mapId=map_id, grid={"mode": "hex", "visible": True,
                   "size": 27., "offsetX": 0., "offsetY": 0., "orientation": "pointy"}, snap=True)
            # 128 bounded reveal rectangle inputs per half; no extrapolation.
            for pin in pins[:32]:
                h.edit("map.visibility.set", mapId=map_id,
                       target={"kind": "pin", "pinId": pin["id"]}, visible=True,
                       publicLabel="Landmark")
            h.edit("map.visibility.setTitle", mapId=map_id, publicTitle="Lantern atlas")
            h.edit("map.fog.paint", mapId=map_id, mode="reveal", rects=[
                {"min": point(i/256, 0.), "max": point((i+1)/256, 1.)} for i in range(128)])
            h.edit("campaign.save")
            before = h.call("campaign.inspect")
            history = h.call("history.status")
            points = [point(.1 + .8*((i*13)%251)/250, .1 + .8*((i*17)%251)/250)
                      for i in range(256)]
            for i in range(QUERIES):
                h.call("map.snap", mapId=map_id, point=points[i])
                measured = h.call("map.measure", mapId=map_id, points=points,
                                  metric="hex-steps", snap=True)
                assert len(measured["segments"]) == 255
            h.call("map.measure", mapId=map_id, points=points + points[:1],
                   metric="hex-steps", snap=True, expect_error=True)
            assert h.call("campaign.inspect") == before
            assert h.call("history.status") == history
            h.present("presentation.stage", selection={"kind": "map", "mapId": map_id})
            h.present("presentation.play")
            old = h.call("presentation.live")
            old_raster = validate_frame(old, full=False)
            h.present("presentation.pause")
            h.edit("map.fog.paint", mapId=map_id, mode="reveal", rects=[
                {"min": point(i/256, 0.), "max": point((i+1)/256, 1.)} for i in range(128, 256)])
            h.edit("campaign.save")
            assert h.call("presentation.live") == old
            h.present("presentation.resume")
            new = h.call("presentation.live")
            assert validate_frame(new, full=True) != old_raster
            h.present("presentation.stop")
            assert h.call("presentation.live") is None
            measured = h.report()
        with Host(binary) as reopen:
            opened = reopen.edit("campaign.open", path=path)
            assert not opened["dirty"] and len(opened["campaign"]["maps"][0]["pins"]) == PINS
            assert reopen.call("presentation.live") is None
            status = reopen.call("presentation.status")
            assert status["status"] == "stopped" and status["live"] == new
            reopen_report = reopen.report()
    with binary.open("rb") as executable:
        binary_hash = hashlib.file_digest(executable, "sha256").hexdigest()
    report = {"fixture": {"width": WIDTH, "height": HEIGHT, "pins": PINS,
                           "explicitlyVisiblePins": 32, "fogRectsPerStroke": 128,
                           "waypoints": 256, "repeatedQueriesPerMethod": QUERIES,
                           "inputPngBytes": len(png)},
              "environment": {"platform": platform.platform(), "binaryName": binary.name,
                              "binarySha256": binary_hash},
              "timing": "wall-clock ms incl JSON-RPC pipe; p95 nearest rank; concurrent load not controlled",
              "maxChildRssKiB": peak_child_rss_kib(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, platform.system()),
              "calls": measured, "freshProcess": reopen_report,
              "checks": ["bounded query rejection and read-only revision/history",
                         "exact held pause, all hidden-half raster pixels concealed", "private marker fields absent",
                         "saved reopen and stopped endpoint"]}
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
