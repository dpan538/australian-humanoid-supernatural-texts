"""Check generated HTML and list exact source matches for local editorial review."""
import collections
import gzip
import json
from pathlib import Path
import re
import sqlite3

base = Path(__file__).resolve().parents[1]
bundle = base / "dist/current"


def pages():
    with sqlite3.connect(f"{(bundle / 'site.sqlite').as_uri()}?mode=ro", uri=True) as db:
        paths = {p for p, in db.execute("SELECT path FROM pages")}
        tag = re.compile(rb"<a(?=[\s>])[^>]*>", re.I)
        ref = re.compile(rb"""\shref=["']([^"']*)["']""", re.I)
        count = links = 0
        for path, body in db.execute("SELECT path, body FROM pages WHERE mime LIKE 'text/html%'"):
            page = gzip.decompress(body)
            count += 1
            if not path.startswith("/parts/"):
                assert page.count(b"<main>") == page.count(b"<h1") == 1, path
            for anchor in tag.finditer(page):
                attr = ref.search(anchor.group())
                assert attr and attr[1].strip() not in (b"", b"#"), (path, anchor.group())
                links += 1
                url = attr[1].decode()
                if url.startswith("/sources/"):
                    assert url in paths, (path, url)
        print(f"{count} HTML documents and fragments, {links} nonempty links")


def duplicate_queue():
    data = json.loads((bundle / "data/frontend-data.json").read_bytes())
    grouped = collections.defaultdict(list)
    for r in data["records"]:
        key = (r["url"].strip(), r["title"].strip().casefold(), (r.get("snippet") or "").strip().casefold())
        if all(key):
            grouped[key].append(r["record_id"])
    # The same programme or book can contain many places or passages.
    # A display match alone gives no authority to remove a record.
    groups = sorted(sorted(v) for v in grouped.values() if len(v) > 1)
    out = base / ".work/duplicate-candidates.json"
    out.parent.mkdir(exist_ok=True)
    out.write_text(json.dumps(groups, indent=2) + "\n")
    print(f"{len(groups)} groups ({sum(map(len, groups))} records) need editorial review")


if __name__ == "__main__":
    pages()
    duplicate_queue()
