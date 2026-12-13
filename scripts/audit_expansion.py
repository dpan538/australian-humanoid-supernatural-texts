"""Verify the frozen public export and reviewed delta without altering either.

The Rust migration can begin once the public map count has doubled.
The separate acquisition target is twice the original public corpus.
"""
import csv
import hashlib
import json
from pathlib import Path
import re
from urllib.parse import urlsplit
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "public" / "data"
DELTA = ROOT / "website/data/reviewed.csv"
PILOT = ROOT / "data/interim/collection-expansion/2026-12-08"
GAZ = ROOT / "data/interim/research_query_matrix/duckdb-harvest/gazetteers/AU.zip"
STATES = dict(zip("01 02 03 04 05 06 07 08".split(), "ACT NSW NT QLD SA TAS VIC WA".split()))
MAP_ROLES = {
    "alleged_event_location", "apparition_location", "legend_associated_place",
    "narrative_setting", "rumour_circulation_place"
}
REQUIRED = {
    "candidate_status": "accepted", "publicness_status": "public",
    "ethics_review_status": "ok_public", "cultural_sensitivity": "none_identified",
    "release_status": "staged", "duplicate_check_status": "unique"
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def sha(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 512), b""):
            digest.update(chunk)
    return digest.hexdigest()


def read_csv(path):
    with path.open(encoding="utf-8-sig", newline="") as stream:
        return list(csv.DictReader(stream))


def frozen():
    for line in (PILOT / "baseline.sha256").read_text().splitlines():
        digest, name = line.split(maxsplit=1)
        require(sha(ROOT / name) == digest, f"Original changed: {name}")
    data = json.loads((BASE / "frontend-data.json").read_text())
    contract = json.loads((BASE / "release-count-contract.json").read_text())
    require(data["scope"]["public_only"] is True and contract["status"] == "PASS", "Release scope")
    records, points, flags = (
        {r["record_id"] for r in data[key]} for key in ("records", "map_points", "map_flags")
    )
    require(len(data["records"]) == len(records) == contract["counts"]["accepted_public_records"]
            == data["summary"]["record_count"] == 4265, "Original public counts")
    require(len(data["map_flags"]) == len(data["map_points"]) == len(points)
            == contract["counts"]["accepted_public_map_points"] == 1593, "Original map counts")
    require(points == flags == {r["record_id"] for r in data["records"] if r["has_strict_map_point"]},
            "Original map IDs")
    return records, points, {r["url"] for r in data["records"]}, sum(
        r["year"] is None for r in data["records"]
    )


def audit():
    records, points, original_urls, old_nulls = frozen()
    incoming = read_csv(DELTA)
    pilot = {r["external_id"]: r for r in read_csv(PILOT / "reviewed-intake.csv")}
    unique, sources, locations, geo_ids = set(), set(), set(), set()
    summaries = set()
    new_nulls = 0
    national = 0
    public = set(records)
    mapped = set(points)
    for r in incoming:
        i = int(r["record_id"])
        where = "record " + str(i)
        require(i not in public and r["external_id"] not in unique, "Duplicate ID " + where)
        public.add(i)
        unique.add(r["external_id"])
        for key, value in REQUIRED.items():
            require(r[key] == value, f"{key} in {where}")
        for key in ("source_name", "source_locator", "source_label", "source_type",
                    "source_id", "title", "humanoid_basis", "australian_relation",
                    "external_id", "publication_date_text", "rights_access_status",
                    "date_role", "location_role", "evidence_summary"):
            require(r[key].strip(), f"Missing {key} in {where}")
        uri = urlsplit(r["url"])
        require(uri.scheme in ("https", "http") and uri.hostname
                and r["url"] not in original_urls, "Invalid source " + where)
        citation = (r["url"], r["source_locator"].strip().casefold())
        summary = " ".join(re.findall(r"\w+", r["evidence_summary"].casefold()))
        require(citation not in sources and summary not in summaries, "Duplicate text " + where)
        sources.add(citation)
        summaries.add(summary)
        if r["evidence_sha256"]:
            require(re.fullmatch(r"[a-f0-9]{64}", r["evidence_sha256"]), "Digest " + where)
        if r["date_role"] == "undated":
            new_nulls += 1
        else:
            require(re.search(r"\b(?:1[6789]\d\d|20[0-2]\d)\b", r["publication_date_text"]),
                    "No explicit year " + where)
        require(bool(r["latitude"]) == bool(r["longitude"]), "Incomplete point " + where)
        if not r["latitude"]:
            require(r["geocode_verification_status"] == "pending", "Unexpected status " + where)
            continue
        require(r["location_role"] in MAP_ROLES and r["location_text"].strip()
                and r["location_precision"] in ("locality", "named_feature", "exact_site")
                and r["jurisdiction_state"] in STATES.values()
                and r["geocode_verification_status"] == "verified_gazetteer_point"
                and r["coordinate_evidence_note"].strip(), "Map evidence " + where)
        lat, lon = float(r["latitude"]), float(r["longitude"])
        require(-44.1 < lat < -9 and 112 < lon < 154, "Outside Australian study area " + where)
        reference = r["geocode_reference_url"]
        match = re.fullmatch(r"https://www.geonames.org/(\d+)/", reference)
        if match:
            geo_ids.add(match[1])
            locations.add((match[1], r["jurisdiction_state"], lat, lon))
        else:
            prior = pilot.get(r["external_id"])
            require(reference.startswith("https://services.ga.gov.au/") and prior
                    and all(prior[k] == r[k] for k in ("latitude", "longitude", "location_text",
                                                        "coordinate_evidence_note", "geocode_reference_url")),
                    "CGA pilot source " + where)
            national += 1
        mapped.add(i)
    with ZipFile(GAZ) as z, z.open("AU.txt") as stream:
        for line in stream:
            key = line.split(b"\t", 1)[0].decode("ascii")
            if key in geo_ids:
                fields = line.decode().split("\t")
                require(fields[8] == "AU", f"Non-Australian gazetteer entry {key}")
                locations.discard((key, STATES[fields[10]], float(fields[4]), float(fields[5])))
    require(not locations, f"Coordinate mismatches: {sorted(locations)[:8]}")
    return {
        "original_files_unchanged": True, "delta_sha256": sha(DELTA),
        "public": len(public), "mapped": len(mapped), "new": len(incoming),
        "new_mapped": len(mapped) - len(points), "new_unmapped": len(incoming) - len(mapped) + len(points),
        "gazetteer_entries_checked": len(geo_ids), "cga_pilot_rows_checked": national,
        "original_undated": old_nulls, "new_undated": new_nulls,
        "migration_ready": len(mapped) >= len(points) * 2,
        "remaining_mapped": max(0, len(points) * 2 - len(mapped)),
        "remaining_records": max(0, len(records) * 2 - len(public)),
    }


if __name__ == "__main__":
    print(json.dumps(audit(), indent=2))

