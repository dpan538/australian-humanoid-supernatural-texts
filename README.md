# AusFigures

**Australian Public Text Archive of Supernatural Humanoid Narratives and Encounters**

How do accounts of supernatural figures change across Australian newspapers, books, catalogues and websites? AusFigures links texts to their sources and lets readers compare publication dates, language and places. A record documents what a source reports. It cannot establish that the reported event occurred.

[Search records](https://ausfigures.com/search) · [Browse sources](https://ausfigures.com/sources) · [Explore the map](https://ausfigures.com/) · [Compare texts](https://ausfigures.com/source#matches) · [View publication patterns](https://ausfigures.com/density) · [Inspect the network](https://ausfigures.com/dashboard#relations)

## Corpus at 14 December 2026

The [release manifest](https://ausfigures.com/data/snapshot.json) identifies snapshot `ausfigures-54e66a9ab79e`. The unit of analysis is one accepted public record. Reprints and retellings can describe the same account.

| Population | Records | Inclusion rule |
| --- | ---: | --- |
| Public corpus | 7,225 | 4,265 in the July export plus 2,961 additions, less one duplicate segment |
| Publication series | 7,162 | Dated 1825–2026. The other 63 remain in the corpus |
| Map | 3,191 | One reviewed location per eligible record, including 27 undated records |
| Internal search | 6,666 | Records that meet the search policy |
| Text comparison | 6,329 | Searchable records that pass the access and excerpt filters |

The [counts](https://ausfigures.com/data/release-counts.json) keep 1,552 metadata entries and 1,448 leads outside the public total. Coverage depends on digitisation, access, source selection and repeated publication. A rise in counts can reflect one prolific publisher. Check the [source distribution](https://ausfigures.com/source#distribution) before interpreting a peak.

## Methods

The builder checks the frozen input digest, validates [reviewed additions](website/data/reviewed.csv) and applies a [reviewed corrections ledger](website/data/corrections.json) before aggregation. Publication year and location evidence are assessed separately. The map excludes inferred coordinates based only on a publisher or holding institution.

TF-IDF measures overlap in words and phrases. A fixed MiniLM encoder measures similarity in context. The system ranks candidate pairs from different sources and groups texts for exploratory reading. Of 6,329 eligible records, 1,583 have a retained recommendation. These figures measure retrieval coverage. No labelled benchmark establishes precision, recall or historical transmission.

Removing titles lowered MiniLM similarity below 0.60 for 1,722 of 1,940 recommended pairs. The [paired analysis](docs/methods.md#title-sensitivity) measures sensitivity to the input fields. Readers can expand **Without titles** on a matched record to inspect both scores.

[Preprocessing, thresholds and limitations](docs/methods.md) · [Machine-readable parameters](https://ausfigures.com/data/methods.json) · [Annual counts](https://ausfigures.com/data/annual.json) · [Reading guide](https://ausfigures.com/llms-full.txt)

## Reproduce the site

Use stable Rust with Cargo, a C toolchain, Make and Python 3.11+ on macOS or Linux. Run from the repository root.

```sh
make site
make site-check
make site-serve
```

Open [localhost](http://127.0.0.1:3187/). Compare `website/dist/current/data/snapshot.json` with the published manifest. The build uses the checked-in public inputs and vectors. It requires no collection credentials or model download.

[Rust](website/src) builds the charts, Askama templates, SQLite search index and compressed pages. Axum serves the same routes locally and in the [Vercel function](website/src/bin/archive-vercel.rs). JavaScript handles browser interaction. Python supports research preparation and optional embedding regeneration. The previous Next.js frontend remains available through `make legacy-frontend-build`.

[Build and test notes](website/README.md) · [Research and access policy](https://ausfigures.com/about)

## Cite and reuse

Pan, Dai (2026). *Australian Public Text Archive of Supernatural Humanoid Narratives and Encounters*. AusFigures, 14 December snapshot. [Citation metadata](CITATION.cff).

For a result, include the snapshot ID, file or view, filters and access date. For a passage, also cite the record ID and original publication. The [licence guide](LICENSE.md) distinguishes infrastructure, research, interface design and third-party materials.
