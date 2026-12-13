"""Compile reviewed acquisition notes, never raw hits, into an append-only public delta.

No network access. Full downloads and reading buffers are disposable. Only
the accepted public fields, provenance and individual text digests survive.
"""
from __future__ import annotations
import csv
import gzip
import json
import re
import zipfile
from datetime import date
from pathlib import Path
from urllib.parse import urlsplit

from collect_v2_batch import has_required_acceptance_fields, strict_geo_gate, canonicalize_url

ROOT = Path(__file__).resolve().parents[1]
BATCHES = ROOT / "data/interim/collection-expansion"
HERE = BATCHES / "2026-12-12"
PILOT = BATCHES / "2026-12-08/reviewed-intake.csv"
PUBLIC = ROOT / "website/data/reviewed.csv"
GAZ = ROOT / "data/interim/research_query_matrix/duckdb-harvest/gazetteers/AU.zip"
STATES = dict(zip("01 02 03 04 05 06 07 08".split(), "ACT NSW NT QLD SA TAS VIC WA".split()))
PROV = "https://prov.vic.gov.au/explore-collection/provenance-journal/provenance-2014/playing-ghost"
CAT = "https://www.project1947.com/kbcat/kbmoreintoz.htm"
CREDIT = ("© AusStage and Contributors, via Australian Cultural Data Engine, events export 2023-07-25. "
          "CC BY-NC-SA 4.0 (https://creativecommons.org/licenses/by-nc-sa/4.0/). "
          "Selected fields, normalised dates and original summaries.")
SOURCES = {
    "prov": ("Public Record Office Victoria", "institutional_history_article",
             "David Waldron", "Provenance, no. 13 (2014)", PROV),
    "kb": ("Project 1947", "research_catalogue",
           "Keith Basterfield", "A Catalogue of the More Interesting Australian UAP Reports (2016)", CAT),
}
for suffix, path, label in (
    ("ac", "kbabduct0505", "Australian abduction catalogue"),
    ("sa1", "kbsaufo05-1", "South Australian catalogue, part one"),
    ("sa2", "kbsaufo05-2", "South Australian catalogue, part two"),
):
    SOURCES[suffix] = ("Project 1947", "research_catalogue", "Keith Basterfield", label,
                       "https://www.project1947.com/kbcat/" + path + ".htm")

# Cairns, Warragamba, Waikerie and Ivy Tanks have since been matched to
# individually numbered cases or printed page references in reviewed.psv.
HOLD: set[str] = set()
# Only new staging IDs can be withdrawn. Preserve the earlier, precisely dated
# catalogue citation for the Sydney account (TV, five visitors, lost time).
RETIRED = {
    "nla-periodical:nla.obj-525621185:266642": "nla-periodical:nla.obj-525621185:272083",
    "qchapter:c9fc451cfd8b1bfdf0a0-458": "auspol:be707e5bc42c20b7ca17-johnson",
    "qchapter:c9fc451cfd8b1bfdf0a0-460": "auspol:be707e5bc42c20b7ca17-chem",
    "qchapter:c9fc451cfd8b1bfdf0a0-461": "auspol:be707e5bc42c20b7ca17-tent",
    "rosales:113": "ac:31"}


def table(path, sep=","):
    with path.open(encoding="utf-8-sig", newline="") as f:
        yield from csv.DictReader(f, delimiter=sep)


def unique(v):
    return re.sub(r"\W+", " ", v.casefold()).strip()


def geonames(ids):
    result = {}
    if ids:
        with zipfile.ZipFile(GAZ) as z, z.open("AU.txt") as f:
            for line in f:
                if line.split(b"\t", 1)[0].decode() in ids:
                    row = line.decode().split("\t")
                    assert row[8] == "AU" and row[10] in STATES
                    result[row[0]] = row
    assert result.keys() == ids
    return result


def geo(row, place, state, geoname, gaz):
    row.update(location_text=place, jurisdiction_state=state,
               location_precision="unverified", geocode_verification_status="pending")
    if geoname:
        g = gaz[geoname]
        assert STATES[g[10]] == state and unique(g[1]) == unique(place) and (g[6] == "P" or (g[0], g[7]) in {("8810497", "HMSD"), ("2167397", "HMSD"), ("2172242", "HMSD"), ("2160912", "HMSD"), ("2164005", "HMSD"), ("10234792", "HTL")} or (g[6], g[7]) in {("S","BDG"), ("S","HSTS"), ("S","PRN"), ("S","THR"), ("L","PRK"), ("H","INLT"), ("T","MT"), ("H","FLLS"), ("H","LK"), ("S","RSTN"), ("S","DAM"), ("S","THTR"), ("H","BAY"), ("T","BCH"), ("T","ISL"), ("S","MN"), ("S","RECG"), ("T","RKS"), ("S","MUS"), ("S","HSP"), ("H","MRSH"), ("H","WTRH"), ("T","CAPE"), ("S","STDM")}), (place, g[:2], g[6:11])
        row.update(latitude=g[4], longitude=g[5], location_precision="locality" if g[6] == "P" else "named_feature",
                   geocode_source="GeoNames (CC BY 4.0)",
                   geocode_verification_status="verified_gazetteer_point",
                   coordinate_evidence_note=f"GeoNames {geoname} identifies {place}, {state} ({g[7]})." + (" Locality only." if g[6] == "P" else " Named feature."),
                   geocode_reference_url=f"https://www.geonames.org/{geoname}/")
        # The present-day suburb named Sandhurst is a different place.
        if geoname == "2176187" and "sandhurst" in row.get("source_locator", "").casefold():
            row["coordinate_evidence_note"] += (
                " Sandhurst was the official name of Bendigo from 1854 to 1891. "
                "Goldfields Libraries, https://www.ncgrl.vic.gov.au/wp-content/uploads/2025/01/Historic-Rates-User-Guide.pdf#page=1"
            )
        if geoname in {"2146460", "8347951"} and "Port Stephens LEP" in row.get("source_locator", ""):
            row["coordinate_evidence_note"] += (
                " Locality checked against Schedule 5 of the Port Stephens Local Environmental Plan 2013. "
                "https://legislation.nsw.gov.au/view/whole/pdf/inforce/2025-11-08/epi-2013-0755#page=98"
            )


def reviewed(**kwargs):
    return dict(candidate_status="accepted", access_date="2026-12-12",
                source_tier="B", quality_class="B", publicness_status="public",
                ethics_review_status="ok_public", cultural_sensitivity="none_identified",
                duplicate_check_status="unique", release_status="staged", **kwargs)


def histories():
    notes = list(table(HERE / "reviewed.psv", "|"))
    gaz = geonames({x["geoname"] for x in notes if x["key"] not in HOLD and x["geoname"]})
    for x in notes:
        key = x["key"]
        if key in HOLD:
            continue
        family = key.split("-")[0]
        name, kind, author, publication, url = SOURCES[family]
        hoax = family == "prov"
        state = x["state"] if key not in {"kb-eucla", "kb-clifton"} and x["place"] else ""
        date_role = "reported event" if not hoax and key != "kb-penrith" else "cited publication"
        if key == "kb-melb91":
            # The catalogue heading conflicts with the elapsed time given by the reporter.
            date_role = "year of recounting"
        if family in ("ac", "sa1", "sa2"):
            date_role = "catalogue entry year" if key in {"ac-9", "ac-3", "ac-7", "ac-43", "ac-59", "ac-78"} else "reported event"
        if key in {"sa1-29", "ac-21", "sa2-3"}:
            date_role = "approximate reported event"
        row = reviewed(source_name=name, source_type=kind, author=author,
                       title=x["title"], publication_or_organisation=publication,
                       publication_date_text=x["date"], url=url,
                       external_id=family + ":" + key.split("-", 1)[1],
                       rights_access_status="Public secondary account. Citation and original summary.",
                       narrative_type="local_legend" if hoax else "encounter_account",
                       secondary_role="historical commentary on impersonations" if hoax else "cited research catalogue",
                       australian_relation="Australian account documented by " + author + ".",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role="alleged_event_location" if x["place"] else "no_specific_place",
                       date_role=date_role, source_locator=x["locator"],
                       query_id="ghost-site" if hoax else "unlabelled-form")
        geo(row, x["place"], state, x["geoname"], gaz)
        yield row


def press():
    notes = list(table(HERE / "press.psv", "|"))
    gaz = geonames({x["geoname"] for x in notes if x["geoname"]})
    for x in notes:
        key = x["key"]
        vol = key.split("-")[0]
        url = "https://home.yowieocalypse.com/Reports_of_the_Wild_Hairy_Man" + ("" if vol == "1" else "_" + vol) + "/"
        journal = x["locator"].split(", p.")[0]
        kind = {"1-16": "giant_or_ogre_narrative", "4-14": "retelling_or_adaptation",
                "7-7": "ghost_legend", "12-7": "satire"}.get(key, "rumour_account")
        row = reviewed(source_name=journal, source_type="historical_periodical",
                       title=x["title"], publication_or_organisation=journal,
                       publication_date_text=x["date"], url=url, external_id="press-wild:" + key,
                       rights_access_status="Original press citation and summary from a public transcription hosted by Yowieocalypse.",
                       narrative_type=kind, secondary_role="historical press transcription",
                       australian_relation="Australian press account concerning Australia.",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role=("legend_associated_place" if key in {"7-7", "12-7"} else
                                      "narrative_setting" if x["place"] else "no_specific_place"),
                       date_role="publication", source_locator=x["locator"] + ", " + x["date"],
                       query_id="hairy" if x["figure"] == "Hairy Man" else "wild")
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def folklore():
    notes = list(table(HERE / "folklore.psv", "|"))
    gaz = geonames({x["geoname"] for x in notes if x["geoname"]})
    for x in notes:
        slsa = x["source"] == "manning"
        label = "State Library of South Australia" if slsa else "Australian Folklore Unit"
        book = "A Colonial Experience, 2001. Extract in Manning Index of South Australian History" if slsa else "Superstitions, Ghost Stories & Urban Myths"
        url = ("https://manning.collections.slsa.sa.gov.au/sa/misc/ghosts.htm#ghosts" if slsa else
               "https://warrenfahey.com.au/superstitions-ghost-stories-urban-myths/")
        row = reviewed(source_name=label, source_type="institutional_history_article" if slsa else "folklore_archive",
                       author="Geoffrey H. Manning" if slsa else "Warren Fahey (collector)",
                       title=x["title"], publication_or_organisation=book,
                       publication_date_text=x["date"], url=url, external_id=x["source"] + ":" + x["key"],
                       rights_access_status="Public source. Citation and original summary.",
                       narrative_type=x["type"], secondary_role="historical retelling with fictional narrator" if slsa else "attributed folklore correspondence",
                       australian_relation="Australian local history" if slsa else "Australian folklore collection",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role=x["role"], date_role=x["basis"],
                       source_locator=x["locator"] + ("; edition date listed in SLSA, The Place Names of South Australia, Introduction, p. 2" if x["date"] == "2001" else ""),
                       query_id="apparition" if x["type"] == "apparition_account" else "ghost-site")
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def encounter_interviews():
    for x in table(HERE / "yowie-news.psv", "|"):
        key = x["url"].split("/")[-1].split("-")[0]
        row = reviewed(source_name="Yowie Sightings News", source_type="yowie_report",
                       author="Yowie Researcher", title=x["title"],
                       publication_or_organisation="Yowie Stories, attributed witness accounts",
                       publication_date_text=x["date"], url=x["url"], external_id="ysn:" + key,
                       rights_access_status="Public authored account, original summary. No witness contact details.",
                       narrative_type="cryptid_style_apeman", secondary_role="published witness retelling",
                       australian_relation="Account set in " + x["state"],
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role="alleged_event_location", date_role="publication",
                       source_locator=x["title"] + " — " + x["date"] + ", Yowie Stories, https://yowiesightings.com/yowie-stories.html",
                       query_id="yowie")
        row.update(quality_class="C", source_tier="C")
        geo(row, x["place"], x["state"], "", {})
        yield row


def narrative(code):
    return {
        "p": ("spirit_person_narrative", "reported spirit communication", "narrative_setting"),
        "r": ("retelling_or_adaptation", "literary or dramatic representation", "narrative_setting"),
        "l": ("ghost_legend", "local ghost tradition", "legend_associated_place"),
        "a": ("apparition_account", "reported apparition", "apparition_location"),
        "e": ("encounter_account", "published encounter account", "alleged_event_location"),
        "h": ("rumour_account", "reported impersonation or hoax", "alleged_event_location"),
        "s": ("satire", "satirical representation", "narrative_setting"),
        "c": ("descriptive_belief_record", "media_commentary", "legend_associated_place"),
        "b": ("descriptive_belief_record", "description of a belief", "narrative_setting"),
        "f": ("local_legend", "published local narrative", "legend_associated_place"),
        "u": ("rumour_account", "reported story", "rumour_circulation_place"),
        "g": ("giant_or_ogre_narrative", "published narrative", "narrative_setting"),
    }[code]


def issues():
    """Independent articles and delineated accounts, not issue counts or keyword hits."""
    if not (HERE / "issues.psv").is_file():
        return
    selected = list(table(HERE / "issues.psv", "|"))
    gaz = geonames({x["geoname"] for x in selected if x["geoname"]})
    for x in selected:
        kind, role, location = narrative(x["kind"])
        locator = (f"{x['source']}, issue dated {x['issue']}, {x['oid']}. "
                   f"GLAM Workbench issue OCR, character {x['pos']} (zero based). Descriptive record title.")
        row = reviewed(source_name=x["source"], source_type="historical_periodical",
                       title=x["title"], publication_or_organisation=x["source"],
                       publication_date_text=x["issue"][:4], url="https://nla.gov.au/" + x["oid"],
                       external_id=f"nla-periodical:{x['oid']}:{x['pos']}",
                       rights_access_status="Public Australian periodical, National Library of Australia. Original summary using GLAM Workbench OCR. Source rights retained.",
                       narrative_type=kind, secondary_role=role,
                       australian_relation="Australian periodical item concerning " + (x["place"] or "an Australian narrative or adaptation") + ".",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role=location if x["place"] else "no_specific_place",
                       date_role="issue publication", source_locator=locator,
                       query_id=x["query"], evidence_sha256=x["digest"])
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def local_history():
    selected = list(table(HERE / "tiller.psv", "|"))
    gaz = geonames({x["geoname"] for x in selected if x["geoname"]})
    for x in selected:
        kind, role, location = narrative(x["kind"])
        assert urlsplit(x["url"]).hostname == "hauntedadelaide.blogspot.com"
        year = urlsplit(x["url"]).path.split("/")[1]
        basis = "retelling publication" if x["date"].startswith(year) else "reported episode in retrospective account"
        label = x["figure"].lower()
        query = ("witch" if "witch" in label else "white-lady" if "in white" in label
                 else "apparition" if "apparition" in label else "ghost-site")
        row = reviewed(source_name="The Haunts of Adelaide", source_type="local_history_article",
                       author="Allen Tiller", title=x["title"],
                       publication_or_organisation="The Haunts of Adelaide: History, Mystery and the Paranormal",
                       publication_date_text=x["date"], url=x["url"], external_id="tiller:" + x["key"],
                       rights_access_status="© Allen Tiller. Citation and independent descriptive summary only.",
                       narrative_type=kind, secondary_role="Local history column, " + role,
                       australian_relation="Australian narrative recorded by Allen Tiller.",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role=location if x["place"] else "no_specific_place",
                       date_role=basis, source_locator=x["locator"], query_id=query,
                       evidence_sha256=x["digest"])
        row.update(quality_class="C", source_tier="C")
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def rosales():
    notes = list(table(HERE / "rosales.psv", "|"))
    gaz = geonames({x["geoname"] for x in notes if x["geoname"]})
    for x in notes:
        if "rosales:" + x["key"] in RETIRED:
            continue
        assert x["url"].endswith("/#/case/" + x["key"]) and "Cites " in x["locator"]
        row = reviewed(source_name="The Humanoid Contact Database", source_type="research_catalogue",
                       author="Albert S. Rosales (compiler)", title=x["title"],
                       publication_or_organisation="The Humanoid Contact Database (online edition, 2026)",
                       publication_date_text=x["date"], url=x["url"], external_id="rosales:" + x["key"],
                       rights_access_status="Public secondary catalogue. Original summary with entry and source attribution.",
                       narrative_type="encounter_account", secondary_role="cited research catalogue",
                       australian_relation="Australian report catalogued by Rosales.",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role="alleged_event_location" if x["place"] else "no_specific_place",
                       date_role="reported event", source_locator=x["locator"],
                       query_id="unlabelled-form", evidence_sha256=x["digest"])
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def stories():
    """Signed articles, institutional texts and clearly attributed reprints."""
    path = HERE / "stories.psv"
    if not path.exists():
        return
    notes = list(table(path, "|"))
    gaz = geonames({x["geoname"] for x in notes if x["geoname"]})
    for x in notes:
        kind, role, location = narrative(x["kind"])
        assert x["basis"] and x["source"] and x["publication"] and x["locator"]
        row = reviewed(source_name=x["source"], source_type=x["type"],
                       author=x["author"], title=x["title"],
                       publication_or_organisation=x["publication"],
                       publication_date_text=x["date"], url=x["url"], external_id=x["key"],
                       rights_access_status="Public citation with an original descriptive summary. Source rights retained.",
                       narrative_type=kind, secondary_role=role,
                       australian_relation=x["relation"], humanoid_basis=x["note"],
                       source_label=x["figure"], evidence_summary=x["note"],
                       location_role=location if x["place"] else "no_specific_place",
                       date_role=x["basis"], source_locator=x["locator"], query_id=x["query"],
                       evidence_sha256=x["digest"])
        row.update(source_tier=x["tier"], quality_class=x["tier"])
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def printed():
    path = HERE / "printed.psv"
    if not path.exists():
        return
    notes = list(table(path, "|"))
    gaz = geonames({x["geoname"] for x in notes if x["geoname"]})
    for x in notes:
        kind, role, location = narrative(x["kind"])
        assert x["date"] and x["publication"] and x["locator"] and x["source"]
        row = reviewed(source_name=x["publication"], source_type="historical_periodical",
                       title=x["title"], publication_or_organisation=x["publication"],
                       publication_date_text=x["date"], url=x["url"], external_id=x["key"],
                       rights_access_status="Scans via IAPSOP (CC BY-NC 4.0, https://creativecommons.org/licenses/by-nc/4.0/). Original summary and citation.",
                       narrative_type=kind, secondary_role=role,
                       australian_relation="Australian periodical account of " + (x["place"] or "a local narrative") + ".",
                       humanoid_basis=x["note"], source_label=x["figure"], evidence_summary=x["note"],
                       location_role=location if x["place"] else "no_specific_place",
                       date_role="issue publication", source_locator=x["locator"],
                       query_id=x["query"], evidence_sha256=x["digest"])
        geo(row, x["place"], x["state"], x["geoname"], gaz)
        yield row


def productions():
    requested = {x["id"]: x for x in table(HERE / "stage.psv", "|")}
    settings = {x["id"]: x for x in table(HERE / "stage-settings.psv", "|")}
    assert settings.keys() <= requested.keys()
    gaz = geonames({x["geoname"] for x in settings.values() if x["geoname"]})
    buffer = ROOT / "website/.work/ausstage.jsonl.gz"
    seen = set()
    if buffer.exists():
        for line in gzip.open(buffer, "rt"):
            v = json.loads(line)
            key = str(v.get("ori_id"))
            if key not in requested or v["source"] != "AusStage":
                continue
            x = requested[key]
            assert "Australia" in (v.get("production_nationality") or []) and v["description"]
            assert v["description_sha256"] not in seen
            seen.add(v["description_sha256"])
            d = v["date"][0]
            state = v["state"][0]
            assert state in STATES.values()
            when = "-".join(str(d[t]).zfill(2) for t in ["year", "month", "day"] if d.get(t))
            figure = x["figure"]
            row = reviewed(source_name="AusStage", source_type="institutional_web",
                           title=" ".join(v["title"].split()), publication_or_organisation="AusStage and Contributors",
                           publication_date_text=when, url=v["ori_url"], external_id="ausstage:" + key,
                           rights_access_status=CREDIT, narrative_type="retelling_or_adaptation",
                           secondary_role="staged representation", australian_relation=f"Australian production catalogued in {state}.",
                           humanoid_basis=x["note"], source_label=figure, evidence_summary=x["note"],
                           location_role="performance_only", date_role="Australian production",
                           source_locator=f"AusStage event {key}, " + (v.get("description_source") or "event description"),
                           query_id=figure if figure in {"fairy", "witch"} else "theatre",
                           evidence_sha256=v["description_sha256"])
            if key in settings:
                place = settings[key]
                assert unique(place["printed"]) in unique(v["description"]), (key, place)
                row["location_role"] = "narrative_setting"
                row["source_locator"] += ". Story setting in description: " + place["printed"] + "."
                geo(row, place["place"], place["state"], place["geoname"], gaz)
            else:
                geo(row, "", "", "", {})
            yield row
            del requested[key]
    if requested:
        raise ValueError(f"Missing selected AusStage descriptions: {list(requested)}")


def verify_new_localities(rows):
    """Resolve named sites in the current collection, retaining the original text."""
    manifest = list(table(HERE / "location-evidence.psv", "|"))
    pending = {item["key"]: item for item in manifest}
    assert len(pending) == len(manifest)
    gaz = geonames({item["geoname"] for item in manifest})
    for row in rows:
        item = pending.pop(row["external_id"], None)
        if not item:
            continue
        assert row["location_text"] == item["printed"] and not row.get("latitude")
        assert row["jurisdiction_state"] == item["state"] and item["evidence"]
        geo(row, item["locality"], item["state"], item["geoname"], gaz)
        row["coordinate_evidence_note"] += " " + item["evidence"]
        row["source_locator"] += " Setting: " + item["printed"] + "."
    assert not pending, sorted(pending)


def main():
    prior = list(table(PUBLIC)) if PUBLIC.exists() else []
    old = {r["external_id"]: r for r in prior}
    base = json.loads((ROOT / "public/data/frontend-data.json").read_text())
    rows = list(table(PILOT))
    for row in rows:
        row["date_role"] = "undated" if row["publication_date_text"].startswith("Undated") else row["date_role"]
    rows.extend(histories())
    rows.extend(press())
    rows.extend(folklore())
    rows.extend(encounter_interviews())
    rows.extend(issues())
    rows.extend(rosales())
    rows.extend(local_history())
    rows.extend(stories())
    rows.extend(printed())
    stages = list(table(HERE / "stage.psv", "|"))
    if (ROOT / "website/.work/ausstage.jsonl.gz").exists():
        rows.extend(productions())
    else:
        rows.extend(old["ausstage:" + item["id"]] for item in stages)
    for f in sorted(HERE.glob("intake-*.csv")):
        rows.extend(table(f))
    verify_new_localities(rows)
    fields = ["record_id", "source_id", "author", *rows[0].keys(), "evidence_sha256"]
    sources = {(s["source_name"], s["source_type"]): int(s["source_id"]) for s in base["sources"]}
    sources.update({(r["source_name"], r["source_type"]): int(r["source_id"]) for r in prior})
    next_id = max([r["record_id"] for r in base["records"]] + [int(r["record_id"]) for r in prior])
    base_urls = {canonicalize_url(r["url"]) for r in base["records"] if r["url"]}
    urls = set()
    ids = set()
    summaries = set()
    for r in rows:
        ex = r["external_id"]
        key = (r["source_name"], r["source_type"])
        ok, reason = has_required_acceptance_fields(r)
        assert ok, (ex, reason)
        assert r["candidate_status"] == "accepted" and r["ethics_review_status"] == "ok_public"
        if r.get("latitude") or r.get("longitude"):
            ok, reason = strict_geo_gate(r)
            assert ok, (ex, reason)
        url = canonicalize_url(r["url"])
        pair = (url, unique(r["source_locator"]))
        summary = unique(r["evidence_summary"])
        assert urlsplit(url).netloc and url not in base_urls and pair not in urls, pair
        assert ex and ex not in ids and summary not in summaries, ex
        ids.add(ex)
        summaries.add(summary)
        urls.add(pair)
        if ex not in old:
            next_id += 1
            r["record_id"] = str(next_id)
        else:
            r["record_id"] = old[ex]["record_id"]
        # Preserve the review day on rebuild, including after clearing the reading index.
        if ex in old:
            r["access_date"] = old[ex]["access_date"]
        elif prior and r["access_date"] == "2026-12-12":
            r["access_date"] = date.today().isoformat()
        r["source_id"] = str(sources.setdefault(key, max(sources.values()) + 1))
    assert old.keys() - RETIRED.keys() <= ids, "A previously assigned ID has disappeared"
    assert all(retired not in ids and keeper in ids for retired, keeper in RETIRED.items())
    rows.sort(key=lambda r: int(r["record_id"]))
    PUBLIC.parent.mkdir(parents=True, exist_ok=True)
    with PUBLIC.with_suffix(".tmp").open("w", encoding="utf-8", newline="") as f:
        w = csv.DictWriter(f, fieldnames=fields, lineterminator="\n")
        w.writeheader()
        w.writerows(rows)
    PUBLIC.with_suffix(".tmp").replace(PUBLIC)
    print(f"Reviewed {len(rows)}, verified coordinates {sum(bool(r.get('latitude')) for r in rows)}, "
          f"undated {sum(r['date_role']=='undated' for r in rows)}")


if __name__ == "__main__":
    main()
