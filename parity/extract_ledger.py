#!/usr/bin/env python3
"""Build parity/ledger.csv: one row per unit test of upstream Livewire at the pinned tag.

Each row has a scope:

    m2       needed for the Filament port now; must be ported, adapted or skipped with a reason
             (or blocked: Laravel Rust lacks what the reason names; or deferred: waits for a
             feature of a later milestone)
    later    a real Livewire feature that Filament does not use; ported after M2
    php      tests PHP, Blade or Laravel mechanics that have no counterpart here; skipped

Re-running keeps the status, reason and rust_test of existing rows. A Rust test claims an
upstream test with a comment directly above it:

    // upstream: src/Features/SupportLifecycleHooks/UnitTest.php :: test_boot_method_is_called_on_mount_and_on_subsequent_updates

    python3 parity/extract_ledger.py            # rewrite the ledger
    python3 parity/extract_ledger.py --check    # exit 1 if the ledger is out of date
    python3 parity/extract_ledger.py --summary  # print counts only
"""

from __future__ import annotations

import csv
import re
import subprocess
import sys
from collections import Counter
from io import StringIO
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UPSTREAM = ROOT / "reference" / "livewire"
LEDGER = ROOT / "parity" / "ledger.csv"

FIELDS = ["scope", "feature", "file", "name", "status", "reason", "rust_test"]
KEY = ("file", "name")

TEST = re.compile(r"^\s*(?:public\s+)?function\s+(test\w+)\s*\(")
MARKER = re.compile(r"^\s*// upstream: (?P<file>\S+) :: (?P<name>\S+)\s*$")
RUST_FN = re.compile(r"^\s*(?:pub\s+)?(?:async\s+)?fn\s+(?P<name>\w+)")

# Path fragments, first match wins. Anything unmatched is `later`.
PHP_ONLY = {
    "Compiler/": "compiles single-file Blade components",
    "Finder/": "finds component classes and views on disk",
    "Factory/": "builds components from classes and views",
    "Drawer/": "PHP reflection and Laravel route binding",
    "SupportConsoleCommands": "artisan generators for PHP files",
    "SupportCompiledWireKeys": "Blade compiler pass",
    "SupportMorphAwareBladeCompilation": "Blade compiler pass",
    "SupportBladeAttributes": "Blade attribute bag",
    "SupportHtmlAttributeForwarding": "Blade component attributes",
    "SupportSingleAndMultiFileComponents": "single-file Blade components",
    "SupportSlots": "Blade slots",
    "SupportIslands": "Blade `@island` directive",
    "SupportCssModules": "single-file component styles",
    "SupportJsModules": "single-file component scripts",
    "SupportLegacyModels": "legacy Eloquent model binding",
    "SupportOctane": "Laravel Octane",
    "SupportAutoInjectedAssets": "injects script tags into Blade responses",
    "ExtendBlade": "Blade engine extension",
    "CompileLivewireTags": "Blade tag compiler",
    "InvadeHelper": "PHP reflection helper",
    "ComponentIsMacroable": "PHP macros",
    "LivewireRouteCaching": "Laravel route cache",
    "InlineBladeTemplates": "inline Blade templates",
    "LivewireDirective": "Blade `@livewire` directive",
    "LivewireAssetsDirective": "Blade asset directives",
    "ComponentDependencyInjection": "PHP method injection by reflection",
    "ComponentMethodBindings": "PHP implicit model binding",
    "ProviderOrder": "Laravel service provider ordering",
    "RootIndexComponent": "component class discovery",
    "ComponentUsesCustomName": "component class discovery",
}
M2 = [
    "SupportLifecycleHooks", "LifecycleHooksUnitTest", "PublicPropertyHydrationHooks",
    "SupportEvents", "SupportRedirects", "SupportLockedProperties", "SupportValidation",
    "SupportQueryString", "QueryParams", "SupportNestingComponents", "SupportReactiveProps",
    "SupportLazyLoading", "SupportFileUploads", "SupportPagination", "ComponentSkipRender",
    "ComponentsAreSecure", "HandleComponents/UnitTest", "HandleComponents/Synthesizers",
    "NestingDepth", "SecurityPolicy", "HandleRequests/", "PersistentMiddleware",
    "SupportTesting", "ResetProperties", "ComponentCanBeFilled", "ComponentCanReturnPublicProperties",
    "PublicPropertiesAreInitialized", "DirectlyAssignComponentParameters", "SupportEntangle",
    "SupportWireModelingNestedComponents",
]


def scope_of(path: str) -> tuple[str, str]:
    for fragment, reason in PHP_ONLY.items():
        if fragment in path:
            return "php", reason
    return ("m2", "") if any(fragment in path for fragment in M2) else ("later", "")


def feature_of(path: str) -> str:
    parts = Path(path).parts  # src/Features/SupportX/UnitTest.php
    return parts[2] if len(parts) > 3 and parts[1] in ("Features", "Mechanisms") else Path(path).stem


def upstream_rows() -> list[dict[str, str]]:
    rows = []
    for path in sorted((UPSTREAM / "src").rglob("*UnitTest.php")):
        relative = path.relative_to(UPSTREAM).as_posix()
        scope, reason = scope_of(relative)
        for line in path.read_text(encoding="utf-8").splitlines():
            match = TEST.match(line)
            if match:
                rows.append({
                    "scope": scope,
                    "feature": feature_of(relative),
                    "file": relative,
                    "name": match[1],
                    "status": "skipped" if scope == "php" else "pending",
                    "reason": reason,
                    "rust_test": "",
                })
    seen: Counter[tuple[str, ...]] = Counter()
    for row in rows:
        key = tuple(row[field] for field in KEY)
        seen[key] += 1
        if seen[key] > 1:
            row["name"] = f"{row['name']}#{seen[key]}"
    return rows


def merged(rows: list[dict[str, str]]) -> list[dict[str, str]]:
    existing = {}
    if LEDGER.exists():
        with LEDGER.open(newline="", encoding="utf-8") as handle:
            for row in csv.DictReader(handle):
                existing[tuple(row[field] for field in KEY)] = row
    result = []
    for row in rows:
        old = existing.pop(tuple(row[field] for field in KEY), None)
        if old and old["status"] != "removed":
            row.update({field: old[field] for field in ("status", "reason", "rust_test")})
        result.append(row)
    for old in existing.values():
        old["status"] = "removed"
        result.append(old)
    return sorted(result, key=lambda row: tuple(row[field] for field in KEY))


def claims() -> dict[tuple[str, ...], str]:
    found: dict[tuple[str, ...], str] = {}
    for base in ("crates", "playground"):
        for path in sorted((ROOT / base).rglob("*.rs")):
            if "target" in path.parts:
                continue
            lines = path.read_text(encoding="utf-8").splitlines()
            for number, line in enumerate(lines):
                marker = MARKER.match(line)
                if not marker:
                    continue
                function = next((RUST_FN.match(later) for later in lines[number + 1 : number + 6] if RUST_FN.match(later)), None)
                where = f"{path.relative_to(ROOT).as_posix()}::{function['name'] if function else '?'}"
                key = (marker["file"], marker["name"])
                if key in found:
                    sys.exit(f"{where} and {found[key]} both claim {' :: '.join(key)}")
                found[key] = where
    return found


def claimed(rows: list[dict[str, str]]) -> list[dict[str, str]]:
    found = claims()
    for row in rows:
        key = tuple(row[field] for field in KEY)
        where = found.pop(key, None)
        if where:
            if row["status"] in ("skipped", "blocked", "deferred"):
                sys.exit(f"{where} claims a test the ledger skips: {' :: '.join(key)}")
            row["rust_test"] = where
            if row["status"] != "adapted":
                row["status"] = "ported"
        elif row["status"] == "ported":
            row.update({"status": "pending", "rust_test": ""})
    if found:
        sys.exit("no upstream test matches:\n" + "\n".join(f"  {where}: {' :: '.join(key)}" for key, where in found.items()))
    return rows


def render(rows: list[dict[str, str]]) -> str:
    buffer = StringIO()
    writer = csv.DictWriter(buffer, fieldnames=FIELDS, lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return buffer.getvalue()


def summary(rows: list[dict[str, str]]) -> str:
    pin = subprocess.run(["git", "-C", str(UPSTREAM), "describe", "--tags"], capture_output=True, text=True).stdout.strip()
    statuses = sorted({row["status"] for row in rows})
    out = [f"upstream pin: {pin}", f"{'scope':8}" + "".join(f"{status:>10}" for status in statuses) + f"{'total':>10}"]
    for scope in ("m2", "later", "php"):
        counts = Counter(row["status"] for row in rows if row["scope"] == scope)
        out.append(f"{scope:8}" + "".join(f"{counts[status]:>10}" for status in statuses) + f"{sum(counts.values()):>10}")
    pending = Counter(row["feature"] for row in rows if row["scope"] == "m2" and row["status"] == "pending")
    if pending:
        out.append("m2 pending by feature: " + ", ".join(f"{feature} {count}" for feature, count in pending.most_common()))
    return "\n".join(out)


def main() -> int:
    if not (UPSTREAM / "src").is_dir():
        print(f"missing {UPSTREAM}; run `git submodule update --init`", file=sys.stderr)
        return 2
    rows = claimed(merged(upstream_rows()))
    text = render(rows)
    if "--summary" in sys.argv:
        print(summary(rows))
        return 0
    if "--check" in sys.argv:
        if not LEDGER.exists() or LEDGER.read_text(encoding="utf-8") != text:
            print("parity/ledger.csv is out of date; run parity/extract_ledger.py", file=sys.stderr)
            return 1
        return 0
    LEDGER.write_text(text, encoding="utf-8")
    print(summary(rows))
    return 0


if __name__ == "__main__":
    sys.exit(main())
