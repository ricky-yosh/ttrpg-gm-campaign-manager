"""Shared synthetic replay evidence path admission; never write to campaigns."""
import os
from pathlib import Path


def safe_output(requested: Path) -> Path:
    requested = requested.expanduser()
    if any(part.lower().endswith('.campaign') for part in requested.absolute().parts):
        raise ValueError('Replay evidence must be outside all campaign packages.')
    out = requested.resolve()
    if any(parent.suffix.lower() == '.campaign' or os.path.lexists(parent / 'campaign.sqlite')
           for parent in (out, *out.parents)):
        raise ValueError('Resolved replay evidence destination is inside a campaign package.')
    if os.path.lexists(requested) and requested.is_symlink():
        raise ValueError('Choose a non-symlink evidence directory.')
    if out.exists() and (not out.is_dir() or any(out.iterdir())):
        raise ValueError('Choose an unused or empty evidence directory.')
    return out
