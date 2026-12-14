# Methods for the 14 December 2026 snapshot

**Research question.** How do published descriptions of supernatural figures vary across periods and sources in the Australian archive? The sampling frame comprises accessible texts located through the project's searches and reviewed source collections. The population of all Australian accounts and the probability of inclusion are unknown.

## From a source to a record

1. Begin with the 6 July public export. The [loader](../website/src/data.rs) checks its SHA-256 digest. The [intake checks](../website/src/intake.rs) apply to the reviewed addition ledger. They check identifiers, source evidence, dates, access and location fields before publication. The ledger preserves the link back to the source.
2. Count each accepted ID once. Reprints may have separate IDs. Unresolved leads and the separate metadata overlay contribute no records to these counts. Restrictions on individual pages and internal search explain why 7,225 public records yield 7,223 detail pages and 6,666 searchable entries.
3. Use publication year for the annual series. Sum within six non-overlapping periods. Exclude 63 undated records from dated denominators. Keep years with zero observations. The periods have unequal lengths, so a comparison of totals differs from a comparison of annual rates.
4. Check the location evidence separately. Display at most one point per record. Of 3,191 mapped records, 3,164 have a year. Map coverage is the mapped count divided by the public count in the same scope. Records without a coded state can remain in the national total. Display offsets separate co-located marks.

**Editorial corrections.** The [ledger](../website/data/corrections.json) consolidates records 4235 and 4257. The [ABC running order](https://www.abc.net.au/listen/programs/australia-wide/australia-wide/106015874) for 20 November 2025 places the Tiwi Islands storm, the Kempsey health service and the Junee homestead in different stories. The archive follows the final story. We retain the programme title, Junee location, NSW code and a redirect from the retired ID. The original July export remains unchanged.

Run `python3 -B website/tools/inspect_release.py` after building to list records with identical trimmed URLs, case-folded titles and case-folded nonempty excerpts. This edition has 65 such groups. A single programme can discuss several places. Check the original passage, date and location before merging any of these records.

[Annual comparison](rust-migration/annual-comparison.csv) · [Public counts](https://ausfigures.com/data/release-counts.json) · [Map eligibility](release/MAP_ELIGIBILITY.md)

## From a record to a comparison

**Eligibility.** Begin with internal search. Exclude sensitive material, records flagged for Indigenous knowledge, metadata-only material and excerpts with fewer than six retained terms. The [extraction rules](../website/src/similarity.rs) remove known catalogue boilerplate and isolate the retained text of report excerpts. The resulting sample has 6,329 records. Text length, transcription and OCR quality affect eligibility.

**TF-IDF.** Fold case and accents, split on non-ASCII-alphanumeric boundaries and drop numeric tokens, tokens shorter than three characters and a fixed stop list. Count unigrams and adjacent bigrams within each field, keeping the title and excerpt boundary intact. For frequency `f`, document frequency `df` and sample size `N`, weight each present feature by

```text
(1 + ln(f)) × (1 + ln((N + 1) / (df + 1)))
```

Multiply bigram weights by 0.75. Normalise each vector to unit length and compute cosine similarity over shared features.

**MiniLM.** The [offline encoder](../website/tools/encode.py) uses the trimmed title and extracted excerpt separated by a newline, preserving the wording. It runs `sentence-transformers/all-MiniLM-L6-v2` at revision `1110a243fdf4706b3f48f1d95db1a4f5529b4d41` in inference mode. Tokenisation truncates at 256 tokens. Mean pooling excludes padding. Each 384-dimensional vector is scaled by its largest absolute component and rounded to signed 8-bit values. Rust checks the record ID and input digest and normalises vectors before scoring. Truncation and quantisation can change close rankings.

**Retrieval.** The [ranking code](../website/src/similarity/semantic.rs) requires different source IDs, normalised source names and URL hosts. It screens for a TF-IDF cosine of at least 0.015 and a shared unigram. With one shared unigram the minimum MiniLM cosine is 0.74. With two or more it is 0.60. Rank by `0.8 × MiniLM + 0.2 × TF-IDF` and keep up to three distinct source names per query. Of 6,329 queries, 1,583 yield matches. The 2,372 directed recommendations represent 1,940 distinct unordered pairs.

The Source page illustrates why the two scores can disagree. Its selected examples come from a separate lexical shortlist with TF-IDF cosine of at least 0.20, at least three shared unigrams and up to five candidates per query. The scores have different distributions. Neither is a calibrated probability. The selection cannot estimate either method's accuracy.

**Grouping.** Spherical k-means partitions the archive sample into nine exploratory clusters. The implementation orders records by ID, starts at the middle row, chooses subsequent centres by farthest-first selection and runs up to 32 iterations. Figure-specific models fit their own subsets. The dashboard network instead counts records sharing catalogue categories. Shared categories and similar language can reflect syndication, OCR or editorial practice. Neither establishes historical transmission.

## Title sensitivity

How much of the apparent similarity persists when the title is removed? We fixed the original 1,940 unordered pairs and encoded the excerpts of their 1,583 distinct records again. The model revision, pooling, quantisation and 256-token limit stayed the same. Removing the title may admit additional excerpt tokens at that limit. The experiment leaves retrieval, the lexical screen, rank order and cluster assignments unchanged.

| Original TF-IDF cosine | Pairs | Median with title | Median excerpt only | Median paired change | Excerpt only below 0.60 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Below 0.10 | 1,810 | 0.6321 | 0.4832 | −0.1567 | 1,642 |
| At least 0.10 | 130 | 0.6463 | 0.5789 | −0.0707 | 80 |
| All | 1,940 | 0.6324 | 0.4887 | −0.1506 | 1,722 |

These are descriptive results for selected pairs. Each pair contributes once, but texts and publishers recur across pairs. The 0.10 split is exploratory. The reference value 0.60 is the lowest original MiniLM threshold. The 88.8% below it after removal cannot be interpreted as a false-positive rate. Titles may carry useful geographic and narrative context. Measuring recall also requires sampling outside the retained set.

**Reproduction.** After a full build, run `python3 -B website/tools/title_ablation.py` with the offline model described below. Compare the output in `website/.work/title-ablation/` with the [aggregate report](rust-migration/title-ablation.json). The script checks the original cosine values against the cached input hashes. To refresh the optional excerpt scores after a corpus change, inspect the output, copy `excerpt-v1.bin` from that directory to `website/data/` and rebuild. Rust skips a score if either excerpt fingerprint is missing or stale.

**Human review.** The same run produces 69 local items without titles, machine scores or source IDs. The queue crosses the two lexical strata with the excerpt-only 0.60 split, taking up to 20 items per cell in snapshot-seeded hash order. It avoids repeating an ID, exact URL, normalised excerpt or source combination. The four cells supplied 20, 20, 20 and 9 cases. All judgments are pending. Keep the key separate and retain the passages locally. Ask two readers to code specific narrative parallels, shared topic only, unrelated or insufficient context. Record agreement before adjudication, then check original publications for reprints. This purposive sample supports error analysis. Estimating population performance would require a separate sampling design.

## Reproducing a result

Run `make site site-check`. Compare the frozen, reviewed and corrections digests in `website/dist/current/data/snapshot.json` and inspect `data/methods.json` in the same bundle. The [contract tests](../website/tests/snapshot.rs) check counts, pair eligibility and cluster membership. They do not measure relevance. Reproducing the retrieval evaluation would require independently labelled examples and an explicit sampling design.

Ordinary builds use the stored vectors. To regenerate them, first build the site and cache the specified model revision, tokenizer and safetensors locally. Use a separate Python environment with PyTorch, Transformers and NumPy. Run `python3 website/tools/encode.py` and rebuild. The encoder replaces the vector file and runs offline. Preserve the original snapshot and record dependency versions when comparing runs. Historical acquisition caches are outside the public build.
