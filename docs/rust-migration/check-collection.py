"""Check both collection targets, or only the approved migration threshold."""

import argparse
import json
from pathlib import Path


# Frozen public release of 2026-07-06. Never rebase targets on the latest batch.
BASE_RECORDS, BASE_MAPPED = 4265, 1593
DEFAULT_EXPORT = Path(__file__).resolve().parents[2] / "public" / "data"


def unique_ids(data, key):
    rows = data[key]
    ids = {row["record_id"] for row in rows}
    if len(ids) != len(rows) or any(type(i) is not int for i in ids):
        raise ValueError(f"{key}: duplicate or invalid record_id")
    return ids


def check(data, contract):
    if data["scope"]["public_only"] is not True or contract["status"] != "PASS":
        raise ValueError("expected a public export and a passing release count contract")
    records = unique_ids(data, "records")
    mapped = unique_ids(data, "map_points")
    if any(type(r["has_strict_map_point"]) is not bool for r in data["records"]):
        raise ValueError("invalid has_strict_map_point")
    eligible = {r["record_id"] for r in data["records"] if r["has_strict_map_point"]}
    if not mapped == unique_ids(data, "map_flags") == eligible:
        raise ValueError("map points, flags and eligible public IDs disagree")
    counts = contract["counts"]
    if not len(records) == data["summary"]["record_count"] == counts["accepted_public_records"]:
        raise ValueError("public record counts disagree")
    if len(mapped) != counts["accepted_public_map_points"]:
        raise ValueError("mapped record counts disagree")

    def progress(current, baseline, target):
        return dict(current=current, net_added=current - baseline,
                    target=target, remaining=max(0, target - current))

    totals = progress(len(records), BASE_RECORDS, BASE_RECORDS * 2)
    points = progress(len(mapped), BASE_MAPPED, BASE_MAPPED * 2)
    done = totals["remaining"] == points["remaining"] == 0
    return dict(decision="STOP" if done else "CONTINUE", migration_ready=points["remaining"] == 0,
                records=totals, mapped_records=points)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--require-mapped", action="store_true", help="Only gate migration on Mapped")
    parser.add_argument("export_dir", type=Path, nargs="?", default=DEFAULT_EXPORT)
    args = parser.parse_args()
    directory = args.export_dir
    try:
        with (directory / "frontend-data.json").open(encoding="utf-8") as data, (
            directory / "release-count-contract.json"
        ).open(encoding="utf-8") as contract:
            result = check(json.load(data), json.load(contract))
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(json.dumps(dict(decision="INVALID", error=str(error))))
        return 2
    print(json.dumps(result, indent=2))
    if args.require_mapped:
        return 0 if result["migration_ready"] else 1
    return 0 if result["decision"] == "STOP" else 1


if __name__ == "__main__":
    raise SystemExit(main())
