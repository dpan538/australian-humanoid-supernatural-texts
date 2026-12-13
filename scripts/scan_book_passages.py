"""Locate new narrative passages in the public OCR collections, one chunk at a time.

The gzipped research index only retains short contexts and citations. Candidate
passages are not records and are not exported by the web build.
"""
import csv
import gzip
import json
import re
import zipfile
from collections import Counter
from pathlib import Path

import duckdb

from scan_issues import NAME, STORE, WORK, hits, terms

SOURCES = ("glam_trove_book_ocr", "internet_archive_open_books", "ebook_au_public_domain", "periodical_ocr_excerpt")
INPUTS = STORE / "input"


def connect():
    return duckdb.connect(str(STORE / "harvest.duckdb"), read_only=True, config={
        "threads": 1, "memory_limit": "192MB", "max_temp_directory_size": "0B"
    })


def rows(c, sql, args=()):
    cur = c.execute(sql, args)
    while batch := cur.fetchmany(20):
        yield from batch


def known_issues():
    for path in sorted(INPUTS.glob("*.zip")):
        with zipfile.ZipFile(path) as book:
            for filename in book.namelist():
                match = NAME.search(filename)
                if match:
                    yield match.group(2)


def main():
    c = connect()
    old = set(known_issues())
    old_urls = {str(r["url"]).rstrip("/") for r in json.load(open("public/data/frontend-data.json"))["records"]}
    old_urls.update(str(r["url"]).rstrip("/") for r in csv.DictReader(open("website/data/reviewed.csv")))
    pat = terms()
    stats = Counter()
    n = 0
    WORK.mkdir(exist_ok=True)
    with gzip.open(WORK / "book-passages.gz", "wt", encoding="utf-8") as out:
        for i, name in enumerate(SOURCES):
            meta = {r[0]:r[1:] for r in rows(c, """
                SELECT item_id,source_url,title,source_date,source_year FROM source_items WHERE source=?
            """, [name])}
            for item, body, locator, sha in rows(c, """
                SELECT item_id,raw_text,locator,raw_sha256 FROM corpus_texts WHERE source=?
            """, [name]):
                if item not in meta or not body:
                    continue
                url, title, dt, year = meta[item]
                if url.rstrip("/") in old_urls or item.split(":")[0] in old:
                    continue
                contexts = list(hits(body,pat))
                if not contexts:
                    continue
                n += 1
                stats[name] += len(contexts)
                print(json.dumps([n,i,item,url,title,dt,year,locator,sha,contexts], ensure_ascii=False), file=out)
    print(n, "source segments", stats)
    c.close()


if __name__ == "__main__":
    main()
