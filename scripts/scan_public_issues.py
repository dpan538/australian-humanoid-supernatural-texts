"""Read the OCR layer of public PDFs received via the collection browser.

All access is local. Files are parsed one by one without extracting a ZIP,
running embedded code, copying scans, or changing the originals. The private
reading index can be discarded once the source descriptions are reviewed.
"""
from pathlib import Path
import argparse
import csv
import gzip
import hashlib
import json
import re
import sqlite3
import zipfile
from contextlib import closing
from urllib.parse import urlsplit

import fitz

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "website/.work/printed.sqlite"
MAX_DOCUMENT = 38 * 1024**2
MAX_BUNDLE = 195 * 1024**2


def documents(path):
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as archive:
            members = sorted(archive.infolist(), key=lambda e: e.filename)
            assert sum(e.file_size for e in members) <= MAX_BUNDLE
            for entry in members:
                if entry.filename.lower().endswith(".pdf") and entry.file_size <= MAX_DOCUMENT:
                    yield Path(entry.filename).name, archive.read(entry)
    elif path.suffix.lower() == ".pdf" and path.stat().st_size <= MAX_DOCUMENT:
        yield path.name, path.read_bytes()


def clean(p):
    s = re.sub(r"(?<=\w)[\u00ad-]\s*\n\s*(?=[a-z])", "", p)
    return re.sub(r"\s+", " ", s).strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path)
    parser.add_argument("series")
    parser.add_argument("source", help="Verified public folder or article URL")
    parser.add_argument("--iapsop", action="store_true", help="Use verified canonical IAPSOP series path")
    args = parser.parse_args()
    assert urlsplit(args.source).scheme in ("http", "https")
    assert re.fullmatch(r"[a-z0-9_]+", args.series)
    if args.iapsop:
        assert urlsplit(args.source).hostname in ("drive.google.com", "iapsop.com")
    OUT.parent.mkdir(exist_ok=True, parents=True)
    stats = []
    with closing(sqlite3.connect(OUT)) as c, c:
        c.execute("""create table if not exists pdf(
                    id integer primary key, series text, file text, url text, source text,
                    digest text unique, pages int, data blob, unique(series,file))""")
        for file, buf in documents(args.path):
            digest = hashlib.sha256(buf).hexdigest()
            if c.execute("select 1 from pdf where digest=?", (digest,)).fetchone():
                continue
            url = args.source
            if args.iapsop:
                assert re.fullmatch(r"[-a-zA-Z0-9_.]+\.pdf", file)
                url = "https://iapsop.com/archive/materials/" + args.series + "/" + file
            with fitz.open(stream=buf,filetype="pdf") as doc:
                if doc.needs_pass or len(doc)>600:
                    continue
                text = [clean(p.get_text()) for p in doc]
            data = gzip.compress(json.dumps(text,ensure_ascii=False).encode(),compresslevel=2,mtime=0)
            res = c.execute("insert into pdf values(NULL,?,?,?,?,?,?,?)", (
                args.series, file, url, args.source, digest, len(text), data))
            stats.append((res.lastrowid,len(text),sum(map(len,text)),len(data)))
    if stats:
        print(f"Documents {len(stats)} ({stats[0][0]}–{stats[-1][0]}), "
              f"pages {sum(x[1] for x in stats)}, characters {sum(x[2] for x in stats)}, "
              f"temporary reading bytes {sum(x[3] for x in stats)}")
    else:
        print("No new documents")


if __name__ == "__main__":
    main()
