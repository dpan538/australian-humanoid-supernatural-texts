"""Shared, pinned offline MiniLM input and vector conventions."""
import json
import os
from pathlib import Path
import subprocess

os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1",
                  TOKENIZERS_PARALLELISM="false", OMP_NUM_THREADS="2")
import torch
from transformers import AutoModel, AutoTokenizer

base = Path(__file__).resolve().parents[1]
model_name = "sentence-transformers/all-MiniLM-L6-v2"
revision = "1110a243fdf4706b3f48f1d95db1a4f5529b4d41"
opts = dict(revision=revision, local_files_only=True)
torch.set_num_threads(2)
tokenizer = AutoTokenizer.from_pretrained(model_name, **opts)
model = AutoModel.from_pretrained(model_name, use_safetensors=True, **opts).eval()


def inputs_from_release():
    raw = subprocess.check_output([base.parent / "target/release/archive-build", "--semantic-input"])
    rows = [json.loads(line) for line in raw.splitlines()]
    assert rows and len({r[0] for r in rows}) == len(rows)
    rows.sort(key=lambda r: (len(r[1]), r[0]))
    return rows


@torch.inference_mode()
def embed(texts):
    inputs = tokenizer(texts, return_tensors="pt",
                       padding=True, truncation=True, max_length=256)
    hidden = model(**inputs).last_hidden_state
    mask = inputs.attention_mask.unsqueeze(-1)
    pooled = (hidden * mask).sum(1) / mask.sum(1).clamp(min=1)
    vec = (127 * pooled / pooled.abs().amax(1, keepdim=True).clamp(min=1e-8)).round()
    assert vec.shape == (len(texts), 384) and torch.isfinite(vec).all()
    return vec.to(torch.int8).numpy()
