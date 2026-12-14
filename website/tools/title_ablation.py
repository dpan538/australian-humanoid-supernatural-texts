"""Re-score every retained, unordered MiniLM pair without its titles.

Keep evaluation files out of the web bundle. Only aggregate values belong in
the public report. Run from a built snapshot with the pinned model cached.
"""
import csv
import hashlib
import json
import statistics
import struct

from encoder import base, embed, inputs_from_release, model_name, revision
import numpy as np
import torch
import transformers


def digest(b):
    return hashlib.sha256(b).hexdigest()


def unit(v):
    x = v.astype(np.float64)
    return x / np.linalg.norm(x)


def summarise(pairs):
    return {
        "pairs": len(pairs),
        "title_plus_excerpt_median": round(statistics.median(x[0] for x in pairs), 4),
        "excerpt_only_median": round(statistics.median(x[1] for x in pairs), 4),
        "median_paired_change": round(statistics.median(b-a for a, b in pairs), 4),
        "below_060_after_removal": sum(b < .60 for _, b in pairs),
        "drop_at_least_010": sum(b-a <= -.10 for a, b in pairs),
        "gain_at_least_010": sum(b-a >= .10 for a, b in pairs),
    }


def main():
    root = base / "dist/current"
    snapshot = json.loads((root / "data/snapshot.json").read_bytes())
    methods = json.loads((root / "data/methods.json").read_bytes())
    assert methods["revision"] == revision and methods["encoder"] == model_name
    audit = json.loads((root / "semantic-audit.json").read_bytes())
    records = {r["record_id"]: r for r in json.loads(
        (root / "data/frontend-data.json").read_bytes())["records"]}
    pairs = {}
    for link in audit["links"]:
        key = tuple(sorted((link["a"], link["b"])))
        assert key[0] != key[1]
        pairs[key] = (link["semantic"], link["lexical"])
    assert len(pairs) == methods["unique_pairs"]
    endpoints = {i for pair in pairs for i in pair}
    raw = (base / "data/minilm-v1.bin").read_bytes()
    assert raw[:8] == b"AUSML001" and len(raw) == 8 + methods["analysed"] * 424
    cache = {raw[i:i+40]: raw[i+40:i+424] for i in range(8, len(raw), 424)}
    full, passages = {}, {}
    for rid, text in inputs_from_release():
        if rid not in endpoints:
            continue
        key = struct.pack("<q", rid) + hashlib.sha256(text.encode()).digest()
        full[rid] = unit(np.frombuffer(cache[key], dtype=np.int8))
        title = records[rid]["title"].strip() + "\n"
        assert text.startswith(title)
        passages[rid] = text[len(title):]
    assert set(full) == endpoints
    for (a, b), (score, _) in pairs.items():
        assert abs(float(full[a] @ full[b]) - score) < 1e-5
    order = sorted(endpoints, key=lambda i: (len(passages[i]), i))
    masked = {}
    index = bytearray(b'AUSML001')
    for pos in range(0, len(order), 16):
        batch = order[pos:pos+16]
        for i, v in zip(batch, embed([passages[i] for i in batch])):
            index.extend(struct.pack("<q", i) + hashlib.sha256(passages[i].encode()).digest() + v.tobytes())
            masked[i] = unit(v)
        if pos % 160 == 0:
            print(pos, "/", len(order), flush=True)
    scores = {}
    strata = {}
    for (a, b), (score, lexical) in sorted(pairs.items()):
        masked_score = float(masked[a] @ masked[b])
        scores[a, b] = (score, masked_score)
        group = "lexical_lt_010" if lexical < .10 else "lexical_ge_010"
        strata.setdefault(group, []).append((score, masked_score))
    report = {
        "snapshot": snapshot["release_id"], "model": model_name, "revision": revision,
        "torch": torch.__version__, "transformers": transformers.__version__, "numpy": np.__version__,
        "index_sha256": digest(raw), "distinct_records": len(endpoints),
        "all": summarise(list(scores.values())),
        "by_original_tfidf": {k: summarise(v) for k, v in sorted(strata.items())},
    }
    out = base / ".work/title-ablation"
    out.mkdir(parents=True, exist_ok=True)
    (out / "excerpt-v1.bin").write_bytes(index)
    report["excerpt_index_sha256"] = digest(index)
    (out / "summary.json").write_text(json.dumps(report, indent=2) + "\n")
    # Keep one pair per source combination and avoid repeating records or
    # identical excerpts. Reviewer order does not disclose score or stratum.
    def rank(pair):
        return digest(f"{report['snapshot']}|{pair}".encode())
    used, sample, counts = set(), [], {}
    for a, b in sorted(scores, key=rank):
        x, y = scores[a, b]
        group = (y < .60, pairs[a, b][1] < .10)
        keys = {(k, records[i][k]) for i in (a, b) for k in ("record_id", "url") if records[i].get(k)}
        keys.update(("passage", " ".join(passages[i].casefold().split())) for i in (a, b))
        keys.add(("sources", tuple(sorted(records[i]["source_id"] for i in (a, b)))))
        if used.intersection(keys) or counts.get(group, 0) >= 20:
            continue
        used.update(keys)
        counts[group] = counts.get(group, 0) + 1
        sample.append((a, b))
    with (out / "review.jsonl").open("w") as blind, (out / "key.csv").open("w", newline="") as key:
        writer = csv.writer(key)
        writer.writerow(["item", "a", "b", "title_and_excerpt", "excerpt_only", "lexical"])
        for n, (a, b) in enumerate(sample, 1):
            blind.write(json.dumps({"item": n, "left": passages[a], "right": passages[b],
                                    "judgment": None, "notes": ""}) + "\n")
            writer.writerow([n, a, b, *scores[a, b], pairs[a, b][1]])
    print(report, counts)


if __name__ == "__main__":
    main()
