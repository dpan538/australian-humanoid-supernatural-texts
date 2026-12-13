"""Stream the ACD-Engine Event file. Store small original-item locators for review.

An Australian performance does not locate a supernatural story on a map.
The candidate extract is private. No acceptance or publication happens here.
"""
from __future__ import annotations
import argparse
import csv
from collections import Counter
import gzip
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
MATRIX = ROOT / 'docs/rust-migration/query-matrix.csv'
PROVENANCE = 'https://www.acd-engine.org/datasets'
DOWNLOAD = 'https://drive.google.com/file/d/1mYKIO7Ic6QJByE-xSP8c5FMeheCmIrhA/view'
# Related labels are seeded from the original AusFigures categories.
RELATED = ['ghostly', 'spirits?', 'devil', 'devils', 'ogres?', 'giant', 'giants',
           'dwarfs?', 'dwarves', 'demons?', 'sorcer(?:er|ess)', 'witchcraft',
           'wizards?', 'goblins?', 'genies?', 'elves', 'elf', 'mermaids?',
           'vampires?', 'werewolv?e?s?', 'werewolf', 'zombies?', 'angels?',
           'fairy godmother', 'dracula', 'frankenstein', 'mephistopheles',
           'oberon', 'titania', 'puck', 'ariel', 'caliban', 'poltergeist',
           'wraiths?', 'spectres?', 'phantoms?', 'apparitions?', 'succubus',
           'evil queen', 'bunyips?', 'little people', 'goddess', 'gods?', 'nargun']
def scan(archive, out):
    csv.field_size_limit(32 * 1024 * 1024)
    with MATRIX.open(encoding="utf-8") as matrix:
        seeds = {k: row["query_id"] for row in csv.DictReader(matrix)
                 for k in row["variants"].split("|") if not row['query_id'].startswith("unlabelled")}
    pat = re.compile(r"\b(?:" + "|".join([*map(re.escape, seeds), *RELATED]) + r")\b",re.I)
    with archive.open('rb') as stream:
        digest = hashlib.file_digest(stream,'sha256').hexdigest()
    seen, title, desc, titles = Counter(), Counter(), Counter(), Counter()
    tmp = out.with_suffix('.part')
    with gzip.open(archive,'rt',encoding='utf-8-sig') as fh, gzip.open(tmp,'wt',encoding='utf-8') as w:
        for x in csv.DictReader(fh):
            src = x["data_source"].strip('"')
            seen[src] += 1
            name, description = x['title'], x['description']
            if not name or not x['ori_url']:
                continue
            t, d = pat.findall(name), pat.findall(description)
            if not d and not t:
                continue
            ranges = json.loads(x['coverage_ranges'] or "[]") or []
            actual = [p for p in ranges if (p.get("place") or {}).get('address',{}).get("country")=='Australia']
            if not actual:
                continue
            if t:
                title.update(set(i.lower() for i in t))
            if d:
                desc.update(set(i.lower() for i in d))
            if not description and not x['related_works']:
                continue
            row = {k:json.loads(x[k]) for k in ('ori_id','ori_url','title','description','description_source','text_nationality','production_nationality','estimated_dates','part_of_a_tour','types') if x[k]}
            row['source'] = src
            row['hits'] = list(dict.fromkeys(t+d))
            row['date'] = [r.get('date_range',{}).get('date_start',{}) for r in actual]
            row['related'] = [a.get('object',{}).get('label') for a in json.loads(x['related_works'] or '[]')]
            row['stage'] = [r['place'].get('display_name') for r in actual]
            row['state'] = [r['place']['address'].get('state') for r in actual]
            row['description_sha256'] = hashlib.sha256(description.encode()).hexdigest()
            titles[name] += 1
            print(json.dumps(row,ensure_ascii=False),file=w)
    tmp.replace(out)
    stats = dict(collection=PROVENANCE,source_url=DOWNLOAD,sha256=digest,
                 scanned=seen,total=sum(seen.values()),title_labels=title,description_labels=desc,
                 candidates=sum(titles.values()),titles=len(titles),notes='Discovery only. Australian stage locations are not narrative settings.')
    print(json.dumps([stats["scanned"], stats["total"],stats["candidates"],stats["titles"],desc.most_common(14)]))
    out.with_suffix('').with_suffix('.summary.json').write_text(json.dumps(stats,ensure_ascii=False,indent=2)+'\n')

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('archive', type=Path)
    p.add_argument('out', type=Path)
    args=p.parse_args()
    scan(args.archive, args.out)
