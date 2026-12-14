//! Offline, deterministic reading aids. No model outputs enter public record data.
use super::{Doc, eligible, excerpt, input, separate, terms};
use crate::{
    ROOT,
    catalog::{Catalog, record_url},
    data::Fields,
    html::{esc, number, shorten},
};
use anyhow::{Result, ensure};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fmt::Write,
    path::Path,
};

const D: usize = 384;
type Vector = [f32; D];
type Vectors = Map<i64, Vector>;
const COLORS: [&str; 9] = [
    "#68bfff", "#06cf90", "#ff7046", "#fbaabb", "#ad9dff", "#ffc44d", "#48cdd2", "#f78fcd",
    "#91dc62",
];

fn normalize(v: &mut Vector) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-7);
    for x in v {
        *x /= n
    }
}
fn dot(a: &Vector, b: &Vector) -> f32 {
    // Independent lanes let LLVM vectorise the inner product.
    let mut acc = [0.; 8];
    for (l, r) in a.as_chunks::<8>().0.iter().zip(b.as_chunks::<8>().0) {
        for j in 0..8 {
            acc[j] += l[j] * r[j]
        }
    }
    acc.iter().sum::<f32>().clamp(-1., 1.)
}
fn vectors(c: &Catalog, passages: bool) -> Result<Vectors> {
    let file = if passages {
        "excerpt-v1.bin"
    } else {
        "minilm-v1.bin"
    };
    let raw = std::fs::read(Path::new(ROOT).join("website/data").join(file))?;
    ensure!(raw.starts_with(b"AUSML001"), "Bad MiniLM index");
    let (rows, trailing) = raw[8..].as_chunks::<{ D + 40 }>();
    ensure!(trailing.is_empty(), "Truncated MiniLM row");
    let mut result = Map::new();
    for row in rows {
        let id = i64::from_le_bytes(row[..8].try_into()?);
        let Some(&r) = c.ids.get(&id) else { continue };
        if !r.indexable()
            || !eligible(r)
            || terms(excerpt(r)).len() < 6
            || (if passages {
                Sha256::digest(excerpt(r).trim().as_bytes())
            } else {
                Sha256::digest(input(r).as_bytes())
            })[..]
                != row[8..40]
        {
            continue;
        }
        let mut v = std::array::from_fn(|i| row[40 + i] as i8 as f32);
        ensure!(
            v.iter().any(|x| *x != 0.) && !result.contains_key(&id),
            "Bad embedding {id}"
        );
        normalize(&mut v);
        result.insert(id, v);
    }
    Ok(result)
}

#[derive(Clone, Copy)]
struct Hit {
    id: i64,
    semantic: f32,
    lexical: f32,
}
impl Hit {
    fn rank(self) -> f32 {
        0.8 * self.semantic + 0.2 * self.lexical
    }
    fn scores(self) -> String {
        format!("MiniLM {:.3} · TF-IDF {:.3}", self.semantic, self.lexical)
    }
}
#[derive(Default)]
pub struct Studies {
    matches: Map<i64, Vec<Hit>>,
    passages: Map<(i64, i64), f32>,
    pub sensitivity: String,
    pub topics: String,
    pub(crate) groups: Vec<Group>,
    pub figures: Map<String, String>,
    pub gallery: String,
}
// Inspect a single observed maximum in each period. Keep same-source pairs here
// because repeated wording within a source is relevant to a peak.
#[derive(Default)]
struct Peak {
    year: i64,
    total: i64,
    eligible: usize,
    neighbours: Map<i64, Vec<Hit>>,
}
impl Peak {
    fn years(c: &Catalog) -> Map<i64, Self> {
        let mut by_band = Map::new();
        for r in &c.d.records {
            if let Some(y) = r.year() {
                *by_band
                    .entry(r.s("date_band"))
                    .or_insert_with(Map::new)
                    .entry(y)
                    .or_insert(0i64) += 1;
            }
        }
        by_band
            .into_values()
            .filter_map(|annual| {
                let (year, total) = annual
                    .into_iter()
                    .max_by_key(|(year, n)| (*n, std::cmp::Reverse(*year)))?;
                Some((
                    year,
                    Self {
                        year,
                        total,
                        ..Default::default()
                    },
                ))
            })
            .collect()
    }
    fn render(&self, c: &Catalog, s: &mut String) -> Result<()> {
        let Some((&anchor, others)) = self
            .neighbours
            .iter()
            .max_by_key(|(id, hits)| (hits.len(), std::cmp::Reverse(**id)))
        else {
            write!(
                s,
                r#"<div class="peak-empty"><b>{}</b> {} records · {} analysed · No pair met both thresholds</div>"#,
                self.year, self.total, self.eligible
            )?;
            return Ok(());
        };
        let strongest = others
            .iter()
            .max_by(|a, b| a.rank().total_cmp(&b.rank()))
            .unwrap();
        let mut sources = Map::new();
        for id in std::iter::once(anchor).chain(others.iter().map(|h| h.id)) {
            *sources.entry(c.ids[&id].s("source_name")).or_insert(0) += 1;
        }
        let (source, largest) = sources.iter().max_by_key(|(_, n)| **n).unwrap();
        let n = others.len() + 1;
        let share = n as f32 * 100. / self.eligible as f32;
        let r = c.ids[&anchor];
        let other = c.ids[&strongest.id];
        let common: Set<_> = terms(excerpt(r)).into_iter().collect();
        let mut seen = Set::new();
        let shared = terms(excerpt(other))
            .into_iter()
            .filter(|x| common.contains(x) && seen.insert(x.clone()))
            .take(6)
            .collect::<Vec<_>>()
            .join(" · ");
        write!(
            s,
            r#"<details data-peak="{}"><summary><b>{}</b><span>{} records</span><span class="peak-meter" style="--portion:{share:.2}%"></span><strong>{n} / {} analysed</strong></summary><p>{n} texts ({share:.1}%) from {}. The leading source is {} ({largest}). The two passages below score {}.</p><div class="semantic-side">{}{}</div><p>Shared excerpt terms · {}</p></details>"#,
            self.year,
            self.year,
            self.total,
            self.eligible,
            if sources.len() == 1 {
                "one source".to_string()
            } else {
                format!("{} sources", sources.len())
            },
            esc(source),
            strongest.scores(),
            card(r),
            card(other),
            esc(&shared)
        )?;
        Ok(())
    }
}
pub(super) struct Index {
    peaks: Map<i64, Peak>,
    vectors: Vectors,
    reviews: Studies,
}
impl Index {
    pub(super) fn new(c: &Catalog) -> Result<Self> {
        Ok(Self {
            vectors: vectors(c, false)?,
            peaks: Peak::years(c),
            reviews: Studies::default(),
        })
    }
    pub(super) fn similarity(&self, a: i64, b: i64) -> Option<f32> {
        Some(dot(self.vectors.get(&a)?, self.vectors.get(&b)?))
    }
    // TF-IDF postings provide lexical candidates. Require an independent
    // publisher AND host. Cap repetitions from any one publisher.
    pub(super) fn rerank(
        &mut self,
        a: &Doc,
        docs: &[Doc],
        indices: &[usize],
        scores: &[(f64, usize)],
    ) {
        let id = a.r.id();
        if !self.vectors.contains_key(&id) {
            return;
        }
        if let Some(peak) = a.r.year().and_then(|y| self.peaks.get_mut(&y)) {
            peak.eligible += 1;
            let words: Set<_> = terms(excerpt(a.r)).into_iter().collect();
            for &j in indices {
                let b = docs[j].r;
                let (lexical, shared) = scores[j];
                if b.year() != Some(peak.year) || lexical < 0.35 || shared < 4 {
                    continue;
                }
                let Some(v) = self.vectors.get(&b.id()) else {
                    continue;
                };
                let semantic = dot(&self.vectors[&id], v);
                if semantic >= 0.78
                    && terms(excerpt(b))
                        .into_iter()
                        .filter(|w| words.contains(w))
                        .collect::<Set<_>>()
                        .len()
                        >= 4
                {
                    peak.neighbours.entry(id).or_default().push(Hit {
                        id: b.id(),
                        semantic,
                        lexical: lexical as f32,
                    });
                }
            }
        }
        let mut pool = Vec::new();
        for &j in indices {
            let (lexical, shared) = scores[j];
            if lexical < 0.015 || shared == 0 || !separate(a, &docs[j]) {
                continue;
            }
            let other = docs[j].r.id();
            let Some(semantic) = self.similarity(id, other) else {
                continue;
            };
            if semantic >= 0.60 && (shared >= 2 || semantic >= 0.74) {
                pool.push((
                    j,
                    Hit {
                        id: other,
                        semantic,
                        lexical: lexical as f32,
                    },
                ));
            }
        }
        pool.sort_by(|(_, a), (_, b)| b.rank().total_cmp(&a.rank()).then(a.id.cmp(&b.id)));
        let mut brands = Set::new();
        let hits: Vec<_> = pool
            .into_iter()
            .filter(|(j, _)| brands.insert(&docs[*j].brand))
            .take(3)
            .map(|(_, v)| v)
            .collect();
        if !hits.is_empty() {
            self.reviews.matches.insert(id, hits);
        }
    }
    pub(super) fn finish(mut self, c: &Catalog, dir: &Path) -> Result<Studies> {
        let v = &self.vectors;
        let groups = clusters(&c.index, v, 9);
        self.reviews.topics = matrix(c, &groups, v.len(), &self.peaks)?;
        let mut fig_counts = Map::new();
        for f in &c.figures {
            if f.rows.len() * 100 < c.d.records.len() {
                continue;
            }
            let local = clusters(&f.rows, v, 4);
            let analysed = local.iter().map(|g| g.ids.len()).sum::<usize>();
            fig_counts.insert(f.slug(), analysed);
            if !local.is_empty() {
                self.reviews
                    .figures
                    .insert(f.slug().into(), figure(c, &local, analysed, f.rows.len())?);
            }
        }
        self.reviews.gallery = source_cards(c, &self.reviews.matches)?;
        let mut pairs = vec![];
        for (&a, hits) in &self.reviews.matches {
            for h in hits {
                pairs.push(json!({"a":a,"b":h.id,"semantic":h.semantic,"lexical":h.lexical}));
            }
        }
        self.reviews.groups = groups;
        let groups: Vec<_> = self
            .reviews
            .groups
            .iter()
            .map(|g| json!({"terms":g.label,"ids":g.ids}))
            .collect();
        let report = json!({"encoded":v.len(),"queries":self.reviews.matches.len(),"links":pairs,"groups":groups,"figures":fig_counts});
        // Publish denominators only. Individual candidate IDs stay in the build audit.
        let undirected = self
            .reviews
            .matches
            .iter()
            .flat_map(|(&a, hits)| hits.iter().map(move |h| (a.min(h.id), a.max(h.id))))
            .collect::<Set<_>>();
        // Freeze both retrieval and the selected pairs before measuring title
        // sensitivity. Missing or stale passage vectors leave the pair unscored.
        let passages = vectors(c, true)?;
        for &(a, b) in &undirected {
            if let (Some(x), Some(y)) = (passages.get(&a), passages.get(&b)) {
                self.reviews.passages.insert((a, b), dot(x, y));
            }
        }
        let scored = self.reviews.passages.len();
        let below = self
            .reviews
            .passages
            .values()
            .filter(|&&s| s < 0.60)
            .count();
        if scored > 0 {
            self.reviews.sensitivity = format!(
                r#"<section class="publication-section" id="title-sensitivity"><h2>How much do titles affect similarity?</h2>
                <div class="title-audit"><strong>{:.1}%</strong><p>After removing titles, {} of {} tested pairs scored below 0.60 on MiniLM. The archive has {} distinct recommended pairs.</p></div>
                <p>We held the pairs fixed and encoded each excerpt again. The comparison uses the lowest selection threshold as a reference. It measures sensitivity to titles, not the share of incorrect matches. Check the original passages before drawing conclusions.</p>
                <div class="publication-link-row"><a href="/data/methods.json">Methods and counts</a><a href="{}/blob/main/docs/methods.md#title-sensitivity">Experiment design</a></div></section>"#,
                100. * below as f64 / scored as f64,
                number(below),
                number(scored),
                number(undirected.len()),
                crate::html::REPO
            );
        }
        let methods = json!({
            "title_ablation":{"basis":"fixed unordered recommendations, excerpt only, no reranking","tested":scored,"below_060":below,"unscored":undirected.len()-scored},
            "snapshot_date":c.d.generated_at, "manifest":"/data/snapshot.json",
            "unit":"public record", "year":"publication year", "mapped":"at most one reviewed location per record",
            "records":c.d.records.len(),"searchable":c.index.len(),"analysed":v.len(),
            "exclusions":["outside search","sensitive","flagged Indigenous knowledge","metadata only","fewer than six retained excerpt terms"],
            "input":"title and available excerpt", "encoder":"sentence-transformers/all-MiniLM-L6-v2",
            "revision":"1110a243fdf4706b3f48f1d95db1a4f5529b4d41","max_tokens":256,"dimensions":D,
            "lexical":"L2-normalized TF-IDF on unigrams and bigrams", "lexical_cosine_min":0.015,
            "semantic_cosine_min":{"one_shared_term":0.74,"two_or_more":0.60},
            "ranking":"0.8 MiniLM + 0.2 TF-IDF, up to three distinct source names per query",
            "cross_source":"different source IDs, normalized names and host names",
            "queries_with_matches":self.reviews.matches.len(),"directed_links":pairs.len(),"unique_pairs":undirected.len(),
            "clustering":"spherical k-means","archive_clusters":groups.len(),
            "limits":"Exploratory retrieval. Reprints and source concentration affect similarity. Matches cannot establish independent evidence or transmission."
        });
        crate::release::write_json(&dir.join("data/methods.json"), &methods)?;
        crate::release::write_json(&dir.join("semantic-audit.json"), &report)?;
        println!(
            "MiniLM: {} encoded, {} queries with matches",
            v.len(),
            self.reviews.matches.len()
        );
        Ok(self.reviews)
    }
}

fn citation(r: &V) -> String {
    let date = r.year().map(|y| y.to_string()).unwrap_or("Undated".into());
    format!("{} · {date}", esc(r.s("source_name")))
}
/// The closest matches may share words outside the short preview.
fn overlap(a: &V, b: &V) -> String {
    let left = terms(&input(a)).into_iter().collect::<Set<_>>();
    let mut shared = terms(&input(b))
        .into_iter()
        .filter(|w| left.contains(w))
        .collect::<Set<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    shared.sort_by_key(|w| std::cmp::Reverse(w.len()));
    shared.truncate(6);
    if shared.is_empty() {
        return String::new();
    }
    format!(
        r#"<small class="match-terms">Shared terms · {}</small>"#,
        esc(&shared.join(" · "))
    )
}
fn card(r: &V) -> String {
    format!(
        r#"<a href="{}"><small>{}</small><strong>{} ↗</strong><span>{}</span></a>"#,
        record_url(r),
        citation(r),
        esc(&shorten(r.s("title"), 90)),
        esc(&shorten(
            &excerpt(r).split_whitespace().collect::<Vec<_>>().join(" "),
            158
        ))
    )
}
impl Studies {
    pub fn record(&self, c: &Catalog, id: i64) -> String {
        let Some(hits) = self.matches.get(&id) else {
            return String::new();
        };
        let mut out = String::from(
            r#"<section class="semantic-record"><header><small>TEXT SIMILARITY / MINILM</small><h2>Across sources</h2></header><p>These titles and excerpts share language or context. Check the passages before inferring a link. Cosines measure similarity, not confidence.</p><div>"#,
        );
        for hit in hits {
            let sensitivity=self.passages.get(&(id.min(hit.id),id.max(hit.id))).map(|score|format!(
                r#"<details class="score-check"><summary>Without titles · {score:.3}</summary><p>MiniLM compares the two excerpts alone. The score with titles is {:.3}. This check leaves the recommendation order unchanged.</p></details>"#,hit.semantic
            )).unwrap_or_default();
            write!(
                out,
                r#"<article><b>{}</b>{}{}{sensitivity}</article>"#,
                hit.scores(),
                card(c.ids[&hit.id]),
                overlap(c.ids[&id], c.ids[&hit.id])
            )
            .unwrap();
        }
        out.push_str("</div></section>");
        out
    }
}
// Excerpts can begin in the middle of a word. Mark the cut and
// prefer a complete sentence when the first boundary is close.
fn preview(r: &V) -> String {
    let text = excerpt(r).split_whitespace().collect::<Vec<_>>().join(" ");
    let mut paragraph = text.as_str();
    let mut prefix = "";
    if !paragraph.starts_with(char::is_uppercase) {
        if let Some((head, rest)) = paragraph.split_once(". ")
            && head.len() < 80
            && rest.len() > 100
            && rest.starts_with(char::is_uppercase)
        {
            paragraph = rest;
        } else if let Some((_, rest)) = paragraph.split_once(' ') {
            paragraph = rest;
            prefix = "… ";
        }
    }
    let snippet = shorten(paragraph, 215);
    let end = if snippet.ends_with('…') {
        snippet
            .rsplit_once(' ')
            .map_or(snippet.as_str(), |(s, _)| s)
    } else {
        &snippet
    };
    format!(
        "{prefix}{end}{}",
        if end.ends_with(['.', '!', '?', '…']) {
            ""
        } else {
            "…"
        }
    )
}

fn reading_pair(a: &V, b: &V, hit: Hit) -> String {
    let excerpts = [preview(a), preview(b)];
    let words = |r: &V, s: &str| {
        terms(&format!("{} {s}", r.s("title")))
            .into_iter()
            .collect::<Set<_>>()
    };
    let mut common = words(a, &excerpts[0])
        .intersection(&words(b, &excerpts[1]))
        .cloned()
        .collect::<Vec<_>>();
    common.sort_by_key(|w| std::cmp::Reverse(w.len()));
    common.truncate(5);
    let highlight = |s: &str| {
        static WORD: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"\p{L}+").unwrap());
        let mut html = String::new();
        let mut start = 0;
        for m in WORD.find_iter(s) {
            if common.contains(&super::normal(m.as_str())) {
                html.push_str(&esc(&s[start..m.start()]));
                html.push_str(&format!("<mark>{}</mark>", esc(m.as_str())));
                start = m.end();
            }
        }
        html.push_str(&esc(&s[start..]));
        html
    };
    let side = |r: &V, s: &str| {
        format!(
            r#"<a href="{}"><small>{}</small><strong>{} ↗</strong><span>{}</span></a>"#,
            record_url(r),
            citation(r),
            highlight(r.s("title")),
            highlight(s)
        )
    };
    let toggle = if common.is_empty() {
        String::new()
    } else {
        format!(
            r#"<button type="button" class="match-terms" aria-pressed="true">Shared terms · {}</button>"#,
            esc(&common.join(" · "))
        )
    };
    format!(
        r#"<div class="reading-scores"><div>MiniLM <small>Context</small><b>{:.3}</b><i style="--score:{:.2}%"></i></div><div>TF-IDF <small>Wording</small><b>{:.3}</b><i style="--score:{:.2}%"></i></div></div><div class="semantic-side">{}{}</div>{toggle}"#,
        hit.semantic,
        hit.semantic * 100.,
        hit.lexical,
        hit.lexical * 100.,
        side(a, &excerpts[0]),
        side(b, &excerpts[1])
    )
}

fn source_cards(c: &Catalog, matches: &Map<i64, Vec<Hit>>) -> Result<String> {
    let mut picks = Map::<i64, Vec<(i64, Hit)>>::new();
    for (&id, hits) in matches {
        let source = c.ids[&id].n("source_id");
        picks
            .entry(source)
            .or_default()
            .extend(hits.iter().map(|&hit| (id, hit)));
    }
    let mut out = String::from(
        r#"<section class="semantic-source"><header><h2>Text similarity</h2>
        <div class="reading-pager"><button type="button" data-turn="-1" aria-label="Previous reading pair">←</button><span aria-live="polite"></span><button type="button" data-turn="1" aria-label="Next reading pair">→</button></div>
        <p>Scores compare titles and excerpts across publishers. Similar language alone cannot establish a historical link.</p></header><div class="semantic-pick" aria-live="polite"></div>"#,
    );
    for (src, mut rows) in picks {
        rows.sort_by(|a, b| b.1.rank().total_cmp(&a.1.rank()));
        let mut used = Set::new();
        let mut titles = Set::new();
        write!(out, r#"<template data-semantic-source="{src}">"#)?;
        for (id, hit) in rows {
            let (a, b) = (c.ids[&id], c.ids[&hit.id]);
            if used.contains(&id)
                || used.contains(&hit.id)
                || !titles.insert((a.s("title"), b.s("title")))
            {
                continue;
            }
            used.extend([id, hit.id]);
            write!(out, "<div>{}</div>", reading_pair(a, b, hit))?;
            if titles.len() == 5 {
                break;
            }
        }
        out.push_str("</template>");
    }
    out.push_str("</section>");
    Ok(out)
}

pub(crate) struct Group {
    pub(crate) label: String,
    pub(crate) ids: Vec<i64>,
}
// Fit each scope independently. Farthest-first initialisation and stable IDs
// make repeated builds independent of input order and hash-map seeding.
fn clusters(rows: &[&V], vectors: &Vectors, k: usize) -> Vec<Group> {
    let mut set: Vec<_> = rows
        .iter()
        .filter_map(|r| vectors.get(&r.id()).map(|v| (*r, v)))
        .collect();
    if set.len() < k * 5 {
        return vec![];
    }
    set.sort_by_key(|(r, _)| r.id());
    let mut centers = vec![*set[set.len() / 2].1];
    let mut nearest = vec![-2f32; set.len()];
    for _ in 1..k {
        for (n, (_, v)) in nearest.iter_mut().zip(&set) {
            *n = n.max(dot(v, centers.last().unwrap()));
        }
        let (idx, score) = nearest
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(b.1))
            .unwrap();
        if *score > 0.99999 {
            break;
        }
        centers.push(*set[idx].1);
    }
    if centers.len() < 2 {
        return vec![];
    }
    let mut labels = vec![usize::MAX; set.len()];
    for _ in 0..32 {
        let mut next = vec![[0f32; D]; centers.len()];
        let mut changed = false;
        for (label, (_, v)) in labels.iter_mut().zip(&set) {
            let mut best = (-2., 0);
            for (j, center) in centers.iter().enumerate() {
                let sim = dot(v, center);
                if sim > best.0 {
                    best = (sim, j)
                }
            }
            changed |= *label != best.1;
            *label = best.1;
            for (x, y) in next[best.1].iter_mut().zip(v.iter()) {
                *x += y
            }
        }
        for row in &mut next {
            normalize(row)
        }
        centers = next;
        if !changed {
            break;
        }
    }
    let mut ids = vec![vec![]; centers.len()];
    static SKIP: std::sync::LazyLock<Set<&'static str>> = std::sync::LazyLock::new(|| {
        include_str!("../../data/topic-stopwords.txt")
            .split_whitespace()
            .collect()
    });
    let mut df = Map::<String, usize>::new();
    let mut inside = vec![Map::<String, usize>::new(); centers.len()];
    for ((r, v), j) in set.iter().zip(labels) {
        ids[j].push((dot(v, &centers[j]), r.id()));
        for w in terms(excerpt(r)).into_iter().collect::<Set<_>>() {
            if !(4..=15).contains(&w.len()) || SKIP.contains(w.as_str()) {
                continue;
            }
            *df.entry(w.clone()).or_default() += 1;
            *inside[j].entry(w).or_default() += 1;
        }
    }
    let mut result = vec![];
    for (mut rows, counts) in ids.into_iter().zip(inside) {
        if rows.is_empty() {
            continue;
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut terms: Vec<_> = counts
            .into_iter()
            .filter(|(_, n)| *n >= 2)
            .map(|(w, n)| {
                let weight = (n as f32).sqrt()
                    * (((n as f32 + 1.) * set.len() as f32)
                        / ((df[&w] + 2) as f32 * rows.len() as f32))
                        .ln();
                (weight, w)
            })
            .collect();
        terms.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut words = vec![];
        for (_, w) in terms {
            if words
                .iter()
                .any(|x: &String| x.trim_end_matches('s') == w.trim_end_matches('s'))
            {
                continue;
            }
            words.push(w);
            if words.len() == 3 {
                break;
            }
        }
        let label = if words.is_empty() {
            "Sparse vocabulary".into()
        } else {
            words.join(" · ")
        };
        result.push(Group {
            label,
            ids: rows.into_iter().map(|(_, id)| id).collect(),
        });
    }
    result.sort_by_key(|g| std::cmp::Reverse(g.ids.len()));
    result
}
fn examples(c: &Catalog, g: &Group) -> String {
    let mut brands = Set::new();
    let mut out = String::from(r#"<div class="cluster-examples">"#);
    for &r in g
        .ids
        .iter()
        .map(|id| &c.ids[id])
        .filter(|r| brands.insert(r.s("source_name")))
        .take(2)
    {
        write!(
            out,
            r#"<a href="{}"><small>{}</small>{} ↗</a>"#,
            record_url(r),
            citation(r),
            esc(&shorten(r.s("title"), 70))
        )
        .unwrap();
    }
    out.push_str("</div>");
    out
}
fn matrix(c: &Catalog, groups: &[Group], total: usize, peaks: &Map<i64, Peak>) -> Result<String> {
    if groups.is_empty() {
        return Ok(String::new());
    }
    let bands: Vec<_> =
        c.d.date_bands
            .iter()
            .filter(|b| b.s("id") != "undated")
            .collect();
    let counts: Vec<Vec<_>> = groups
        .iter()
        .map(|g| {
            bands
                .iter()
                .map(|b| {
                    g.ids
                        .iter()
                        .filter(|id| c.ids[id].s("date_band") == b.s("id"))
                        .count()
                })
                .collect()
        })
        .collect();
    let sums: Vec<usize> = (0..bands.len())
        .map(|i| counts.iter().map(|row| row[i]).sum())
        .collect();
    let dated = sums.iter().sum::<usize>();
    let mut s = format!(
        r#"<section class="topics" tabindex="-1"><header><div><small>TEXT ANALYSIS / MINILM</small><h2>Narrative clusters</h2></div><b>{} dated · {} groups</b></header><p>Each column shows how one period’s analysed texts divide across groups. Open a row for examples from the full archive.</p><div class="topic-grid topic-axis"><b>Distinctive terms</b>"#,
        number(dated),
        groups.len()
    );
    for (b, n) in bands.iter().zip(&sums) {
        write!(
            s,
            r#"<span data-cluster-band="{}">{}<small>n = {}</small></span>"#,
            b.s("id"),
            b.s("label"),
            number(n)
        )?;
    }
    s.push_str("</div>");
    for (i, (g, count)) in groups.iter().zip(counts).enumerate() {
        write!(
            s,
            r#"<details class="topic-row" style="--topic:{}"><summary class="topic-grid"><b><i>{:02}</i>{}</b>"#,
            COLORS[i],
            i + 1,
            esc(&g.label)
        )?;
        for ((n, &sum), b) in count.iter().zip(&sums).zip(&bands) {
            let percent = 100. * *n as f64 / sum.max(1) as f64;
            let label = if sum == 0 {
                "—".into()
            } else if *n > 0 && percent < 0.5 {
                "&lt;1%".into()
            } else {
                format!("{percent:.0}%")
            };
            write!(
                s,
                r#"<span data-cluster-band="{}" data-n="{n}" style="--portion:{percent:.3}%" title="{} · {n} of {sum} ({percent:.1}%)">{label}</span>"#,
                b.s("id"),
                b.s("label")
            )?;
        }
        let sources = g
            .ids
            .iter()
            .map(|id| c.ids[id].n("source_id"))
            .collect::<Set<_>>()
            .len();
        write!(
            s,
            r#"</summary><div class="topic-detail"><p>{} texts across {} source entries including undated material. Examples nearest the centre from distinct publishers when available.</p>{}</div></details>"#,
            number(g.ids.len()),
            sources,
            examples(c, g)
        )?;
    }
    s.push_str(r#"<section class="peak-reading"><header><div><small>ANNUAL SERIES / CLOSE WORDING</small><h2>Reading the peaks</h2></div></header><p>Each period’s busiest year by public records, using the earliest year in a tie. Bars show the largest set of close matches to one text, including that text, as a share of the analysed sample. Open a year to compare passages.</p>"#);
    for peak in peaks.values() {
        peak.render(c, &mut s)?;
    }
    s.push_str(r#"<p>Each match shares at least four excerpt terms with the first text and scores ≥ 0.78 on MiniLM and ≥ 0.35 on TF-IDF. Similar language may reflect templates or retellings. Counts remain unchanged.</p></section>"#);
    write!(
        s,
        r#"<footer>MiniLM groups {} eligible titles and excerpts by language and context. {} undated texts are excluded from the columns. Patterns can reflect editorial wording or source mix. <a href="/about">Method ↗</a></footer></section>"#,
        number(total),
        number(total - dated)
    )?;
    Ok(s)
}
fn figure(c: &Catalog, groups: &[Group], n: usize, total: usize) -> Result<String> {
    let mut s = format!(
        r#"<section class="figure-dictionary-viz-card figure-topics"><header class="figure-dictionary-viz-header"><h2>NARRATIVE CLUSTERS</h2><span>MiniLM · {} / {} texts</span></header><div class="cluster-strip" aria-hidden="true">"#,
        number(n),
        number(total)
    );
    for (g, col) in groups.iter().zip(COLORS) {
        write!(
            s,
            r#"<i style="flex:{};background:{col}"></i>"#,
            g.ids.len()
        )?;
    }
    s.push_str("</div>");
    for (i, g) in groups.iter().enumerate() {
        write!(
            s,
            r#"<details style="--topic:{}"><summary><i>{:02}</i><strong>{}</strong><b>{}</b><span>{:.1}%</span></summary>{}</details>"#,
            COLORS[i],
            i + 1,
            esc(&g.label),
            number(g.ids.len()),
            100. * g.ids.len() as f64 / n as f64,
            examples(c, g)
        )?;
    }
    s.push_str("<p>Groups fitted to this entry’s eligible texts. Open a row to compare examples. Percentages use the analysed subset.</p></section>");
    Ok(s)
}
