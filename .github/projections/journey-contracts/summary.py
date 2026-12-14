"""Print only validated IDs rather than arbitrary PR prose into a job summary."""

import json
import re
import sys

CASE_ID = re.compile(r"J\d+(?:-[A-Z]+)?(?:\.\d+)?\Z")
STATUS = ("added", "removed", "modified")


def summary(document):
    counts = {kind: [] for kind in STATUS}
    for change in document["comparison"]["changes"]:
        case_id = change["id"]
        if not CASE_ID.fullmatch(case_id):
            raise ValueError("Unexpected journey ID in comparison")
        if change["status"] in counts:
            counts[change["status"]].append(case_id)

    rows = [
        "## Campaign GM journey contracts", "",
        "Changed IDs in `journeys.md` (J3 counts once), including step text and linked matrix "
        "requirements, decisions and execution status. Separate checks such as diagnostics are excluded.", "",
    ]
    for kind in STATUS:
        cases = sorted(counts[kind])
        ids = ", ".join(f"`{case_id}`" for case_id in cases[:30])
        if len(cases) > 30:
            ids += f", and {len(cases) - 30} more in the artifact"
        rows.append(f"- {kind.capitalize()}: **{len(cases)}**" + (f" ({ids})" if ids else ""))
    return "\n".join(rows + ["", "Download the Projections artifact for before/after details. This is a docs report, not runtime verification.", ""])


if __name__ == "__main__":
    with open(sys.argv[1], encoding="utf-8") as source:
        print(summary(json.load(source)))
