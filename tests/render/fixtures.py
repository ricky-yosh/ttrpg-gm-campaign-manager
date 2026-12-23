"""Authored synthetic inputs and independent expected opaque RGB planes."""
from hashlib import sha256


def scan():
    # "SECRET" is printed directly into the private P6 samples.
    letters = (
        "111 111 111 110 111 111 ",
        "100 100 100 101 100 010 ",
        "111 111 100 110 110 010 ",
        "001 100 100 101 100 010 ",
        "111 111 111 101 111 010 ",
    )
    text = "".join(letters).ljust(24 * 12)
    return b"P6\n24 12\n255\n" + b"".join(b"\xff\xff\xff" if c == "1" else b"\x31\x02\x03" for c in text)


def town(t):
    image = scan()
    digest = sha256(image).hexdigest()
    assert t.cli("media.put", dict(digest=digest, hex=image.hex())) == {"digest": digest}
    return {
        "map:m": dict(name="Private scan", width=24, height=12, image=digest,
                      publicImage=False, fogWidth=2, fogHeight=1),
        "fog:f": dict(map="map:m", cells="c"),
        "session:s": dict(name="GM"),
        "note:n": dict(session="session:s", text="Private draft"),
        "pin:p": dict(map="map:m", target="note:n", hidden=False, x=12, y=3),
        "token:t": dict(map="map:m", hidden=True, x=14, y=10),
    }


def tracing(x, end):
    # Only private geometry varies. The three hand-authored details are tied
    # to a hidden anchor, including one with its own visibility bit set.
    floor = dict(id="floor", kind="floor", x=0, y=0, width=3, height=2, color="70aabb")
    clue = dict(id="clue", kind="mark", x=1, y=0, width=1, height=1, color="ffffff")
    asset = dict(id="asset:inn", name="Inn", version="1", origin="tracing", kind="group",
                 width=3, height=2, parts=[floor, clue])
    roads = [
        dict(kind="brush", id="stone", recipe=dict(width=1, paving=1, left=1, right=1,
                                                  stones=["ff0000"], curb="aa1100")),
        dict(kind="node", id="west", node=dict(site=dict(x=2, y=5), visible=True)),
        dict(kind="node", id="east", node=dict(site=dict(x=22, y=5), visible=True)),
        dict(kind="draw", id="lane", brush="stone", line=["west", "east"], visible=True),
        dict(kind="node", id="gap", node=dict(site=dict(x=x, y=6))),
        dict(kind="node", id="end", node=dict(site=dict(x=x, y=end))),
        dict(kind="draw", id="route", brush="stone", line=["gap", "end"]),
        dict(kind="clear", id="opening", opening=dict(site=dict(x=x, y=6), width=1,
                                                      height=1, purpose="private entry")),
    ]
    for offset, (name, color) in enumerate([("tracks", "735324"), ("foliage", "256633"),
                                            ("shadow", "353535")], start=2):
        roads.append(dict(kind="detail", id=name, detail=dict(anchor="end", dx=offset,
                          kind="mark", color=color, visible=name == "tracks")))
    return [dict(asset=asset), dict(place=dict(id="inn", asset="asset:inn", x=0, y=1)),
            dict(reveal=dict(group="inn", part="floor", visible=True)),
            *[dict(road=road) for road in roads]]


def private_geometry(scene, x, end):
    roads = scene["roads"]
    lane = roads["runs"]["lane"]["legs"][0]["pieces"]
    curb = [piece["start"]["x"] for piece in lane if piece["kind"] == "right"]
    assert curb == [i for i in range(2, 22) if i != x]
    assert roads["nodes"]["end"]["site"] == dict(x=x, y=end)
    assert not roads["runs"]["route"]["visible"]
    for i, name in enumerate(["tracks", "foliage", "shadow"], start=2):
        assert roads["details"][name]["site"] == dict(x=x + i, y=end)


def expected(clue):
    black = "000000"
    blank = black * 24
    inn = "70aabb" * 3 + black * 21
    first = "70aabbffffff70aabb" + black * 21 if clue else inn
    curb = black * 2 + "aa1100" * 20 + black * 2
    lane = black * 2 + "ff0000" * 20 + black * 2
    return blank + first + inn + blank + curb + lane + curb + blank * 5


def clue_floor(side):
    size = dict(width=side, height=side)
    point = dict(x=side * 3 // 4, y=side // 2)
    parts = [dict(id="ground", kind="floor", x=0, y=0, color="163344", **size),
             dict(id="clue", kind="mark", width=1, height=1, color="ffffff", **point)]
    asset = dict(id="asset:plain", name="Landscape", version="1", origin="manual",
                 kind="group", parts=parts, **size)
    return [dict(asset=asset), dict(place=dict(id="field", asset="asset:plain", x=0, y=0)),
            dict(reveal=dict(group="field", part="ground", visible=True)),
            dict(reveal=dict(group="field", part="clue", visible=True))]


def halves(side):
    row = "163344" * (side // 2) + "0000ff" * (side // 2)
    clue = (side // 2) * side + side * 3 // 4
    return row * side, "163344" * clue + "ffffff" + "163344" * (side * side - clue - 1)
