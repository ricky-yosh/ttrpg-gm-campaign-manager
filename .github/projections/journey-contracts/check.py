"""Check the in-memory comparison from the read-only PR job. Only totals leave the job."""

import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts"))
import projection_native as native


def summary(document, base, head):
    saved = native.inputs(native.LocalBlobs(), base, head)
    changes = native.verify(document, saved, producer=True)
    counts = native.counts(changes)
    return ("## Campaign GM journey contracts\n\n"
            "Changed IDs in `journeys.md` (J3 counts once), including steps and linked matrix "
            "requirements, decisions and execution status. Separate checks such as diagnostics "
            "are excluded. These checks do not run the app.\n\n"
            + " · ".join(f"{k.capitalize()} **{n}**" for k, n in counts.items()))


if __name__ == "__main__":
    try:
        print(summary(json.load(sys.stdin), *sys.argv[1:]))
    except (ValueError, TypeError, KeyError, OSError, RecursionError):
        sys.exit("Journey comparison could not be verified.")
