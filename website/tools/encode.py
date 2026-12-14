"""Encode a built release offline. Rebuild the site after running this file."""
import hashlib
from pathlib import Path
import struct
import sys
import tempfile

from encoder import base, embed, inputs_from_release, model_name, revision

rows = inputs_from_release()
target = base / "data/minilm-v1.bin"
if sys.argv[1:] not in ([], ["--incremental"]):
    raise SystemExit("usage: encode.py [--incremental]")
# Use only for the same pinned model, tokenizer, pooling and quantisation.
cache = {}
if "--incremental" in sys.argv:
    data = target.read_bytes()
    if data[:8] != b"AUSML001" or (len(data)-8) % 424:
        raise ValueError("Invalid source vector index")
    for pos in range(8, len(data), 424):
        key = data[pos:pos+40]
        cache[key] = data[pos+40:pos+424]


def key_for(row):
    rid, text = row
    return struct.pack("<q", rid) + hashlib.sha256(text.encode()).digest()

# One 424-byte row per input. Recheck the text fingerprint in the Rust build.
with tempfile.TemporaryDirectory(dir=target.parent) as tmp:
    path = Path(tmp) / "vectors"
    with path.open("wb") as f:
        f.write(b"AUSML001")
        missing = [row for row in rows if key_for(row) not in cache]
        print(len(missing), "new inputs /",len(rows),flush=True)
        for i in range(0, len(missing), 16):
            batch = missing[i:i+16]
            vec = embed([text for _, text in batch])
            for row, v in zip(batch, vec):
                cache[key_for(row)] = v.tobytes()
            if i % 1024 == 0:
                print(i, "/", len(missing), flush=True)
        for row in rows:
            key = key_for(row)
            f.write(key + cache[key])
    path.replace(target)
print(model_name, revision, len(rows), target.stat().st_size)
