//! Offline TF-IDF retrieval on eligible public titles and excerpts.
//! Posting lists avoid a dense record × record matrix. Keep candidates private.
use crate::{
    catalog::{Catalog, normal, record_url},
    data::Fields,
    dialogs::sensitive,
    html::{esc, number},
};
mod semantic;
use anyhow::Result;
pub use semantic::Studies;
use serde_json::{Value as V, json};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

fn excerpt(r: &V) -> &str {
    let s = r.s("snippet");
    if s.starts_with("Public AYR report page") {
        return s
            .split_once("Body excerpt retained for review:")
            .map_or("", |(_, s)| s.trim());
    }
    if [
        "Public AYR",
        "Public OpenAlex",
        "Public-domain full-text section",
        "Public Crossref",
    ]
    .iter()
    .any(|p| s.starts_with(p))
    {
        return "";
    }
    s
}
fn host(url: &str) -> &str {
    url.split_once("://")
        .map_or(url, |(_, v)| v)
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches("www.")
}
fn terms(s: &str) -> Vec<String> {
    let text = normal(s);
    static SKIP: std::sync::LazyLock<std::collections::HashSet<&'static str>> =
        std::sync::LazyLock::new(|| {
            "the that then from his her and not did like but how which they there this here while when with who you your our its were into had has have for their some would could without was him said she been are can these about over after before more than where being under all one out told them other what only public page report reports figure text article newspaper archive australian australia new south wales victoria queensland record location source first".split_whitespace().collect()
        });
    text.split_whitespace()
        .filter(|w| w.len() > 2 && !w.bytes().all(|c| c.is_ascii_digit()) && !SKIP.contains(w))
        .map(str::to_owned)
        .collect()
}
fn eligible(r: &V) -> bool {
    !sensitive(r)
        && !r.b("involves_indigenous_knowledge")
        && r.n("involves_indigenous_knowledge") == 0
        && !r.s("publicness_level").contains("metadata")
}
fn input(r: &V) -> String {
    format!("{}\n{}", r.s("title").trim(), excerpt(r).trim())
}
/// Only the local encoder reads this stream. Never publish it.
pub fn encoder_input() -> Result<()> {
    let path = crate::release::dist().join("current/data/frontend-data.json");
    let data: crate::data::Data =
        serde_json::from_reader(std::io::BufReader::new(std::fs::File::open(path)?))?;
    for r in data
        .records
        .iter()
        .filter(|r| r.indexable() && eligible(r) && terms(excerpt(r)).len() >= 6)
    {
        println!("{}", json!([r.id(), input(r)]));
    }
    Ok(())
}
struct Doc<'a> {
    r: &'a V,
    host: String,
    brand: String,
    weights: Vec<(usize, f64)>,
}
fn separate(a: &Doc, b: &Doc) -> bool {
    a.r.n("source_id") != b.r.n("source_id") && a.brand != b.brand && a.host != b.host
}
pub fn build(c: &Catalog, dir: &Path) -> Result<(String, Studies)> {
    let mut index = semantic::Index::new(c)?;
    let mut docs = Vec::new();
    let mut vocab = HashMap::<String, usize>::new();
    let mut df = vec![];
    let mut allowed = 0;
    for &r in &c.index {
        if !eligible(r) {
            continue;
        }
        allowed += 1;
        let body = terms(excerpt(r));
        if body.len() < 6 {
            continue;
        }
        let title = terms(r.s("title"));
        let mut counts = BTreeMap::<usize, usize>::new();
        for words in [&title, &body] {
            for i in 0..words.len() {
                let mut add = |s: String| {
                    let n = vocab.len();
                    let t = *vocab.entry(s).or_insert(n);
                    if t == n {
                        df.push(0usize)
                    }
                    *counts.entry(t).or_default() += 1;
                };
                add(words[i].clone());
                if i > 0 {
                    add(format!("{} {}", words[i - 1], words[i]))
                }
            }
        }
        let weights = counts
            .into_iter()
            .map(|(t, n)| {
                df[t] += 1;
                (t, 1. + (n as f64).ln())
            })
            .collect();
        docs.push(Doc {
            r,
            host: host(r.s("url")).to_lowercase(),
            brand: normal(r.s("source_name")),
            weights,
        });
    }
    let total = docs.len();
    let mut names = vec![String::new(); df.len()];
    for (s, k) in vocab {
        names[k] = s
    }
    let mut postings = vec![vec![]; df.len()];
    for (i, doc) in docs.iter_mut().enumerate() {
        let mut norm = 0.;
        for (t, w) in &mut doc.weights {
            let idf = 1. + ((total + 1) as f64 / (df[*t] + 1) as f64).ln();
            *w *= idf * if names[*t].contains(' ') { 0.75 } else { 1.0 };
            norm += *w * *w;
        }
        for (t, w) in &mut doc.weights {
            *w /= norm.sqrt();
            if df[*t] > 1 {
                postings[*t].push((i, *w))
            }
        }
    }
    let mut pairs = BTreeMap::new();
    let mut queries = 0;
    let mut scores = vec![(0., 0usize); docs.len()];
    let mut touched = vec![];
    for (i, a) in docs.iter().enumerate() {
        for &(t, w) in &a.weights {
            for &(j, v) in &postings[t] {
                if i == j {
                    continue;
                }
                if scores[j].0 == 0. {
                    touched.push(j)
                }
                scores[j].0 += w * v;
                scores[j].1 += usize::from(!names[t].contains(' '));
            }
        }
        index.rerank(a, &docs, &touched, &scores);
        let mut hits = vec![];
        for j in touched.drain(..) {
            let (score, shared) = std::mem::take(&mut scores[j]);
            if score >= 0.20 && shared >= 3 && separate(a, &docs[j]) {
                hits.push((j, score))
            }
        }
        hits.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        queries += usize::from(!hits.is_empty());
        for (j, score) in hits.into_iter().take(5) {
            let b = &docs[j];
            let (l, r) = (a.r.id().min(b.r.id()), a.r.id().max(b.r.id()));
            pairs.entry((l,r)).or_insert_with(||{
                let mut common=vec![];
                for &(t,w) in &a.weights{
                    if let Ok(idx)=b.weights.binary_search_by_key(&t,|x|x.0){
                        common.push((w*b.weights[idx].1,&names[t]));
                    }
                }
                common.sort_by(|a,b|b.0.total_cmp(&a.0));
                json!({"a":l,"b":r,"cosine":(score.clamp(0.,1.)*100000.).round()/100000.,"terms":common.iter().take(6).map(|e|e.1).collect::<Vec<_>>()})
            });
        }
    }
    let mut rows: Vec<_> = pairs.into_values().collect();
    rows.sort_by(|a, b| b.f("cosine").total_cmp(&a.f("cosine")));
    let report = json!({"public":c.d.records.len(),"indexable":c.index.len(),"eligible":allowed,"vectorized":total,"with_hits":queries,"pairs":rows});
    crate::release::write_json(&dir.join("text-neighbours.json"), &report)?;
    let legacy = gallery(c, &report, &index)?;
    let studies = index.finish(c, dir)?;
    Ok((format!("{}{legacy}", studies.gallery), studies))
}

// Only display selected comparisons that are still returned by this release.
// The public names, links and scores always come from the current corpus.
fn gallery(c: &Catalog, report: &V, model: &semantic::Index) -> Result<String> {
    use std::fmt::Write;
    type Example = (i64, i64, String, String, String);
    let picks: Vec<Example> = serde_json::from_str(include_str!("../data/text-parallels.json"))?;
    let mut menu = String::new();
    let mut cards = String::new();
    let mut shared = String::new();
    let mut first_shared = false;
    let mut index = 0;
    for (a, b, label, kind, note) in picks {
        let Some(pair) = report
            .list("pairs")
            .iter()
            .find(|p| p.n("a") == a && p.n("b") == b)
        else {
            continue;
        };
        let score = pair.f("cosine");
        let context = model.similarity(a, b);
        let semantic = context
            .map(|v| format!("{v:.3}"))
            .unwrap_or_else(|| "—".into());
        write!(
            menu,
            r#"<button type="button" data-example="{index}" aria-controls="text-pair-{index}" data-context="{semantic}" data-wording="{score:.3}" aria-pressed="{}"><span>{}</span><i></i><b>{semantic}</b></button>"#,
            index == 0,
            esc(&label)
        )?;
        let is_shared = kind == "Shared detail";
        if index == 0 {
            first_shared = is_shared;
        }
        let cards = if is_shared { &mut shared } else { &mut cards };
        let hidden = if index == 0 || is_shared {
            ""
        } else {
            " hidden"
        };
        write!(
            cards,
            r#"<article id="text-pair-{index}" data-kind="{}"{hidden}><header><b>{}</b><span>{}</span></header>
            <div class="reading-scores case-scores"><div>MiniLM <small>Context</small><b>{semantic}</b><i style="--score:{:.2}%"></i><small data-rank="context"></small></div>
            <div>TF-IDF <small>Wording</small><b>{score:.3}</b><i style="--score:{:.2}%"></i><small data-rank="wording"></small></div></div>
            <div class="pair-links">"#,
            esc(&kind),
            esc(&kind),
            esc(&label),
            context.unwrap_or_default() * 100.,
            score * 100.
        )?;
        for id in [a, b] {
            let r = c.ids[&id];
            let year = r.year().map(|v| v.to_string()).unwrap_or("Undated".into());
            write!(
                cards,
                r#"<a href="{}"><small>{year} · {}</small><strong>{}&nbsp;↗</strong><span>{}</span></a>"#,
                record_url(r),
                esc(r.s("source_name")),
                esc(r.s("title")),
                esc(excerpt(r))
            )?;
        }
        let words = pair
            .list("terms")
            .iter()
            .filter_map(|v| v.as_str())
            .take(4)
            .collect::<Vec<_>>()
            .join("  /  ");
        write!(
            cards,
            r#"</div><p>{}</p><small>Shared terms · {}</small></article>"#,
            esc(&note),
            esc(&words)
        )?;
        index += 1;
    }
    if index == 0 {
        return Ok(String::new());
    }
    if !shared.is_empty() {
        let hidden = if first_shared { "" } else { " hidden" };
        write!(
            cards,
            r#"<section class="shared-cases" aria-label="Shared details across sources"{hidden}><header><h3>Shared detail</h3><button type="button" aria-expanded="false" aria-controls="shared-studies">Show excerpts</button></header><div id="shared-studies">{shared}</div></section>"#
        )?;
    }
    Ok(format!(
        r#"<section class="text-pairs" aria-label="Cross-source text comparisons">
<header><h2>Cross-source matches</h2><p>{index} examples from {} records</p><p>MiniLM compares context. TF-IDF weighs shared words and phrases. Compare ranks within these examples to see where the models disagree.</p>
<div class="score-mode" role="group" aria-label="Rank examples by similarity"><button type="button" data-score="context" aria-pressed="true">MiniLM</button><button type="button" data-score="wording" aria-pressed="false">TF-IDF</button></div>
<div class="pair-menu" role="group" aria-label="Choose a comparison">{menu}</div></header>
<div aria-live="polite">{cards}</div></section>"#,
        number(report.n("vectorized"))
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removes_templates_before_vectorising() {
        let s = json!({"snippet":"Public AYR report page for title. Body excerpt retained for review: the hill"});
        assert_eq!(excerpt(&s), "the hill");
        assert!(excerpt(&json!({"snippet":"Public AYR Yowie map marker: title"})).is_empty());
        assert_eq!(terms("The old Theatre 1983"), vec!["old", "theatre"]);
        assert_eq!(
            host("https://www.example.org/a?b"),
            host("http://example.org/b")
        );
    }
}
