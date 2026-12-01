#!/usr/bin/env python3
"""Set the status and reason of ledger rows by hand.

    python3 parity/mark.py skipped "reason" src/Features/X/UnitTest.php test_a test_b
    python3 parity/mark.py adapted "reason" src/Features/X/UnitTest.php test_c

`adapted` rows still need an `// upstream:` claim on the Rust test that covers them.
"""

import csv
import sys
from pathlib import Path

LEDGER = Path(__file__).resolve().parent / "ledger.csv"

status, reason, file, *names = sys.argv[1:]
if status not in ("skipped", "adapted", "pending"):
    sys.exit("status must be skipped, adapted or pending")
with LEDGER.open(newline="", encoding="utf-8") as handle:
    rows = list(csv.DictReader(handle))
wanted = set(names)
for row in rows:
    if row["file"] == file and row["name"] in wanted:
        row["status"], row["reason"] = status, reason
        wanted.discard(row["name"])
if wanted:
    sys.exit(f"no such test in {file}: {', '.join(sorted(wanted))}")
with LEDGER.open("w", newline="", encoding="utf-8") as handle:
    writer = csv.DictWriter(handle, fieldnames=list(rows[0].keys()), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
