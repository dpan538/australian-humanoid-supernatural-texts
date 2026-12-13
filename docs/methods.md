# Methods for the 13 December 2026 snapshot

**Research question.** How do published descriptions of supernatural figures vary across periods and sources in the Australian archive? The sampling frame comprises accessible texts located through the project's searches and reviewed source collections. The population of all Australian accounts and the probability of inclusion are unknown.

## From a source to a record

1. Begin with the 6 July public export. The [loader](../website/src/data.rs) checks its SHA-256 digest. The [intake checks](../website/src/intake.rs) apply to the reviewed addition ledger. They check identifiers, source evidence, dates, access and location fields before publication. The ledger preserves the link back to the source.
2. Count each accepted ID once. Reprints may have separate IDs. Unresolved leads and the separate metadata overlay contribute no records to these counts. Restrictions on individual pages and internal search explain why 7,226 public records yield 7,224 detail pages and 6,667 searchable entries.
3. Use publication year for the annual series. Sum within six non-overlapping periods. Exclude 63 undated records from dated denominators. Keep years with zero observations. The periods have unequal lengths, so a comparison of totals differs from a comparison of annual rates.
4. Check the location evidence separately. Display at most one point per record. Of 3,192 mapped records, 3,165 have a year. Map coverage is the mapped count divided by the public count in the same scope. Records without a coded state can remain in the national total. Display offsets separate co-located marks.

[Annual comparison](rust-migration/annual-comparison.csv) · [Public counts](https://ausfigures.com/data/release-counts.json) · [Map eligibility](release/MAP_ELIGIBILITY.md)

## From a record to a comparison

**Eligibility.** Begin with internal search. Exclude sensitive material, records flagged for Indigenous knowledge, metadata-only material and excerpts with fewer than six retained terms. The [extraction rules](../website/src/similarity.rs) remove known catalogue boilerplate and isolate the retained text of report excerpts. The resulting sample has 6,330 records. Text length, transcription and OCR quality affect eligibility.

**TF-IDF.** Fold case and accents, split on non-ASCII-alphanumeric boundaries and drop numeric tokens, tokens shorter than three characters and a fixed stop list. Count unigrams and adjacent bigrams within each field, keeping the title and excerpt boundary intact. For frequency `f`, document frequency `df` and sample size `N`, weight each present feature by

```text
(1 + ln(f)) × (1 + ln((N + 1) / (df + 1)))
```

Multiply bigram weights by 0.75. Normalise each vector to unit length and compute cosine similarity over shared features.

**MiniLM.** The [offline encoder](../website/tools/encode.py) uses the trimmed title and extracted excerpt separated by a newline, preserving the wording. It runs `sentence-transformers/all-MiniLM-L6-v2` at revision `1110a243fdf4706b3f48f1d95db1a4f5529b4d41` in inference mode. Tokenisation truncates at 256 tokens. Mean pooling excludes padding. Each 384-dimensional vector is scaled by its largest absolute component and rounded to signed 8-bit values. Rust checks the record ID and input digest and normalises vectors before scoring. Truncation and quantisation can change close rankings.

**Retrieval.** The [ranking code](../website/src/similarity/semantic.rs) requires different source IDs, normalised source names and URL hosts. It screens for a TF-IDF cosine of at least 0.015 and a shared unigram. With one shared unigram the minimum MiniLM cosine is 0.74. With two or more it is 0.60. Rank by `0.8 × MiniLM + 0.2 × TF-IDF` and keep up to three distinct source names per query. Of 6,330 queries, 1,583 yield matches. The 2,373 directed recommendations represent 1,941 distinct unordered pairs.

The Source page illustrates why the two scores can disagree. Its selected examples come from a separate lexical shortlist with TF-IDF cosine of at least 0.20, at least three shared unigrams and up to five candidates per query. The scores have different distributions. Neither is a calibrated probability. The selection cannot estimate either method's accuracy.

**Grouping.** Spherical k-means partitions the archive sample into nine exploratory clusters. The implementation orders records by ID, starts at the middle row, chooses subsequent centres by farthest-first selection and runs up to 32 iterations. Figure-specific models fit their own subsets. The dashboard network instead counts records sharing catalogue categories. Shared categories and similar language can reflect syndication, OCR or editorial practice. Neither establishes historical transmission.

## Reproducing a result

Run `make site site-check`. Compare both input digests in `website/dist/current/data/snapshot.json` and inspect `data/methods.json` in the same bundle. The [contract tests](../website/tests/snapshot.rs) check counts, pair eligibility and cluster membership. They do not measure relevance. Reproducing the retrieval evaluation would require independently labelled examples and an explicit sampling design.

Ordinary builds use the stored vectors. To regenerate them, first build the site and cache the specified model revision, tokenizer and safetensors locally. Use a separate Python environment with PyTorch, Transformers and NumPy. Run `python3 website/tools/encode.py` and rebuild. The encoder replaces the vector file and runs offline. Preserve the original snapshot and record dependency versions when comparing runs. Historical acquisition caches are outside the public build.
