"""Compare annual public totals independently of the Rust aggregation code."""
import csv
import hashlib
import json
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
LIVE = ROOT / "website/dist/current/data"
OLD = ROOT / "public/data"


def series(path):
    data = json.loads((path / "frontend-data.json").read_bytes())
    recorded = Counter(r["year"] for r in data["records"])
    mapped = Counter(r["year"] for r in data["map_points"])
    assert mapped == Counter(r["year"] for r in data["records"] if r["has_strict_map_point"])
    return recorded, mapped


def main():
    manifest = json.loads((LIVE / "snapshot.json").read_bytes())
    for name, path in [("frozen", OLD / "frontend-data.json"),
                       ("corrections", ROOT / "website/data/corrections.json"),
                       ("reviewed", ROOT / "website/data/reviewed.csv")]:
        assert hashlib.sha256(path.read_bytes()).hexdigest() == manifest[name + "_sha256"]
    old, pts = series(OLD)
    new, now = series(LIVE)
    years = [y for y in new if y is not None]
    span = range(min(years), max(years) + 1)
    assert json.loads((LIVE / "annual.json").read_bytes()) == [
        {"year": y, "recorded": new[y], "mapped": now[y]} for y in span
    ]
    assert [y for y in span if not new[y]] == manifest["empty_years"]
    assert [y for y in span if not now[y]] == manifest["empty_mapped_years"]
    assert all(old[y] <= new[y] and pts[y] <= now[y] <= new[y] for y in [*span, None])
    with (HERE / "annual-comparison.csv").open("w", encoding="utf-8", newline="") as stream:
        out = csv.writer(stream, lineterminator="\n")
        out.writerow(["year", "recorded_before", "mapped_before", "recorded_after",
                      "mapped_after", "new_records", "new_mapped"])
        for y in [*span, None]:
            out.writerow([y or "undated", old[y], pts[y], new[y], now[y],
                          new[y] - old[y], now[y] - pts[y]])
    for name, x in [("records_before", old), ("mapped_before", pts),
                    ("records_after", new), ("mapped_after", now)]:
        print(name, "total", sum(x.values()), "undated", x[None],
              "empty years", sum(not x[y] for y in span), "peak", x.most_common(1))


if __name__ == "__main__":
    main()
