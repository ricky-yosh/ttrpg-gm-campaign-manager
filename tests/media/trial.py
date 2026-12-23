"""Original media helpers used by the Mac diagnostics comparison."""
import hashlib

from lab import host

MAP = "map:harbor"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def image(width, height, pixel):
    return f"P6\n{width} {height}\n255\n".encode() + pixel * (width * height)


def refused(kind, send, method, params=None):
    try:
        send(method, params)
    except host.Problem as error:
        assert error.kind == kind, (method, error.kind, kind)
        return
    raise AssertionError(f"{method} accepted a request expected to fail with {kind}")


def inventory(package):
    files = (package / "assets").iterdir()
    result = {}
    for path in files:
        assert path.is_file() and not path.is_symlink()
        data = path.read_bytes()
        assert path.name == digest(data)
        result[path.name] = len(data)
    return result


def set_map(t, data, width, height, public=False, before="0"):
    body = dict(name="Harbor", width=width, height=height, image=digest(data), publicImage=public)
    edit = t.mutation("create" if before == "0" else "private", {MAP: before}, rows=[dict(id=MAP, body=body)])
    result = t.rpc("campaign.edit", edit)
    assert result["versions"] == {MAP: str(int(before) + 1)} and result["undoable"] is True
