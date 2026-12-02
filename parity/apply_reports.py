#!/usr/bin/env python3
"""Apply translators' reports (parity/reports/*.txt) to the ledger.

Each line is `STATUS|file|test|reason`. ADAPTED and SKIPPED rows get that status and reason;
PORTED rows are claimed by the tests themselves; PENDING rows stay pending and keep their
reason in the report as the note of what is missing. BLOCKED rows cannot be ported until
Laravel Rust offers what the reason names; DEFERRED rows wait for a feature of a later
milestone.
"""

import csv
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LEDGER = ROOT / "ledger.csv"

with LEDGER.open(newline="", encoding="utf-8") as handle:
    rows = list(csv.DictReader(handle))
index = {(row["file"], row["name"]): row for row in rows}

unknown = []
for report in sorted((ROOT / "reports").glob("*.txt")):
    for line in report.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        status, file, name, reason = line.split("|", 3)
        row = index.get((file, name))
        if row is None:
            unknown.append(f"{report.name}: {file} :: {name}")
        elif status in ("ADAPTED", "SKIPPED", "BLOCKED", "DEFERRED"):
            row["status"], row["reason"] = status.lower(), reason
        elif status in ("PORTED", "PENDING") and row["status"] in ("adapted", "skipped", "blocked", "deferred"):
            row["status"], row["reason"] = "pending", ""

with LEDGER.open("w", newline="", encoding="utf-8") as handle:
    writer = csv.DictWriter(handle, fieldnames=list(rows[0].keys()), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
if unknown:
    print("not in the ledger:\n  " + "\n  ".join(unknown))
