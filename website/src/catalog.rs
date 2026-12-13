use crate::data::{Data, Fields};
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    sync::LazyLock,
};
use unicode_normalization::UnicodeNormalization;

pub static PROFILES: LazyLock<Vec<V>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/figure-profiles.json")).unwrap());
pub static NAMES: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/state-names.json")).unwrap());
pub static NARRATIVES: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/narrative-type-names.json")).unwrap()
});
pub static FAMILY_STYLE: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/source-family-styles.json")).unwrap()
});

pub const FAMILIES: [&str; 7] = [
    "repository",
    "modern_web",
    "public_domain",
    "institutions",
    "academic",
    "community",
    "other",
];
pub fn family(t: &str) -> &'static str {
    if let Some(id) = crate::intake::source_family(t) {
        return id;
    }
    let t = t.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|s| t.contains(s));
    if has(&["community"]) {
        return "community";
    }
    if has(&["repository", "archive", "trove", "newspaper", "magazine"]) {
        return "repository";
    }
    if has(&[
        "modern_web",
        "seeded_public_web",
        "public_web",
        "haunted_places",
        "yowie_report",
        "yowie_state",
    ]) {
        return "modern_web";
    }
    if has(&["public_domain", "gutenberg", "wikisource", "sacred_texts"]) {
        return "public_domain";
    }
    if has(&["institutional", "municipal"]) {
        return "institutions";
    }
    if has(&[
        "academic",
        "catalogue",
        "metadata",
        "andc",
        "openalex",
        "crossref",
        "wikidata",
        "openlibrary",
    ]) {
        return "academic";
    }
    "other"
}
pub fn tone(family: &str) -> &'static str {
    match family {
        "repository" => "source-tone-archive",
        "modern_web" => "source-tone-web",
        "public_domain" => "source-tone-candidate",
        "institutions" => "source-tone-institutional",
        "academic" => "source-tone-academic",
        "community" => "source-tone-community",
        _ => "source-tone-default",
    }
}
fn deaccent(s: &str) -> String {
    s.nfkd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn slug(s: &str) -> String {
    deaccent(s)
        .replace('&', " and ")
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(84)
        .collect::<String>()
        .trim_end_matches('-')
        .to_owned()
}
pub fn normal(s: &str) -> String {
    deaccent(s)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn figure_slug(s: &str) -> String {
    s.to_lowercase()
        .replace('_', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
pub fn record_url(r: &V) -> String {
    let s = slug(r.s("title"));
    format!(
        "/records/{}-{}",
        r.id(),
        if s.is_empty() {
            "public-text-record"
        } else {
            &s
        }
    )
}
pub fn title(s: &str) -> String {
    s.replace('_', " ")
        .split_whitespace()
        .map(|w| {
            let mut it = w.chars();
            let c = it.next().unwrap();
            format!("{}{}", c.to_uppercase(), it.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn human(s: &str) -> String {
    if s.is_empty() {
        "Unspecified".to_string()
    } else {
        title(&s.replace('-', " "))
    }
}
pub fn narrative(code: &str) -> String {
    NARRATIVES[code]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| human(code))
}
pub fn url_component(s: &str) -> String {
    let mut out = String::new();
    for c in s.bytes() {
        if c.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&c) {
            out.push(c as char)
        } else {
            out.push_str(&format!("%{c:02X}"))
        }
    }
    out
}
pub fn profile(label: &str) -> V {
    let slug = figure_slug(label);
    if let Some(p) = PROFILES.iter().find(|p| {
        p.s("slug") == slug
            || figure_slug(p.s("label")) == slug
            || p.list("aliases")
                .iter()
                .any(|a| figure_slug(a.as_str().unwrap_or_default()) == slug)
    }) {
        return p.clone();
    }
    let display = title(label);
    json!({"slug":if slug.is_empty(){"uncoded-figure"}else{&slug},
        "label":display,"shortDescription":format!("{display} is represented here as a public-text figure category. This card summarises how records using or implying this label appear in the archive, including period coverage, mapped share, source context, and regional concentration. It does not verify the underlying supernatural claim."),
        "externalUrl":format!("https://en.wikipedia.org/w/index.php?search={}",url_component(&display)),"referenceLabel":"Reference search"})
}

#[derive(Default)]
pub struct Group<'a> {
    pub key: String,
    pub label: String,
    pub rows: Vec<&'a V>,
}
#[derive(Default)]
pub struct Figure<'a> {
    pub profile: V,
    pub rows: Vec<&'a V>,
    pub taxonomy: Vec<&'a V>,
    pub aliases: Vec<String>,
    pub printed: Vec<String>,
}
impl Figure<'_> {
    pub fn slug(&self) -> &str {
        self.profile.s("slug")
    }
    pub fn name(&self) -> &str {
        self.profile.s("label")
    }
    pub fn mapped(&self) -> usize {
        self.rows.iter().filter(|r| r.mapped()).count()
    }
    pub fn series(&self) -> SearchEntry {
        SearchEntry {
            name: self.name().into(),
            slug: self.slug().into(),
            description: self.profile.s("shortDescription").into(),
            aliases: self.aliases.clone(),
            record_count: self.rows.len(),
            earliest_year: self.rows.iter().filter_map(|r| r.year()).min(),
            latest_year: self.rows.iter().filter_map(|r| r.year()).max(),
        }
    }
}

pub struct Catalog<'a> {
    pub d: &'a Data,
    pub ids: Map<i64, &'a V>,
    pub index: Vec<&'a V>,
    pub figures: Vec<Figure<'a>>,
    pub places: Vec<Group<'a>>,
    pub types: Vec<Group<'a>>,
    pub periods: Vec<Group<'a>>,
    pub sources: Map<i64, Vec<&'a V>>,
}

fn newest(rows: &mut [&V]) {
    rows.sort_by_key(|r| std::cmp::Reverse((r.year().unwrap_or(-1), r.id())));
}
fn groups<'a>(rows: &[&'a V], key: &str, name: impl Fn(&str) -> String) -> Vec<Group<'a>> {
    let mut g = Map::<&str, Group<'a>>::new();
    for &r in rows {
        let k = r.s(key);
        if !k.is_empty() {
            g.entry(k)
                .or_insert_with(|| Group {
                    key: k.to_string(),
                    label: name(k),
                    rows: vec![],
                })
                .rows
                .push(r);
        }
    }
    let mut all: Vec<_> = g.into_values().collect();
    all.sort_by_cached_key(|g| (std::cmp::Reverse(g.rows.len()), g.label.to_lowercase()));
    all
}

impl<'a> Catalog<'a> {
    pub fn new(d: &'a Data) -> Self {
        let ids = d.records.iter().map(|r| (r.id(), r)).collect();
        let mut index: Vec<_> = d.records.iter().filter(|r| r.indexable()).collect();
        let mut sources = Map::<i64, Vec<&V>>::new();
        let mut by_slug = Map::<String, Figure>::new();
        let mut profiles = Map::new();
        for r in &d.records {
            sources.entry(r.n("source_id")).or_default().push(r);
        }
        for &r in &index {
            let label = r
                .first(&["canonical_figure_guess", "canonical_figure"], "")
                .trim();
            if label.is_empty() {
                continue;
            }
            let p = profiles.entry(label).or_insert_with(|| profile(label));
            let entry = by_slug
                .entry(p.s("slug").to_owned())
                .or_insert_with(|| Figure {
                    profile: p.clone(),
                    ..Default::default()
                });
            entry.rows.push(r);
            if !entry.printed.iter().any(|s| s == label) {
                entry.printed.push(label.to_string())
            }
        }
        for f in &d.figures {
            if matches!(f.s("include_status"), "control_only" | "exclude_core")
                || f.s("humanoid_degree") == "non_humanoid"
            {
                continue;
            }
            let p = profile(f.s("canonical_name"));
            let entry = by_slug
                .entry(p.s("slug").to_owned())
                .or_insert_with(|| Figure {
                    profile: p,
                    ..Default::default()
                });
            entry.taxonomy.push(f);
            entry.printed.push(f.s("canonical_name").to_owned());
        }
        let mut figures: Vec<_> = by_slug.into_values().collect();
        for g in &mut figures {
            newest(&mut g.rows);
            g.printed.sort_by_cached_key(|s| s.to_lowercase());
            g.printed.dedup();
            let mut aliases: Set<String> = g.printed.iter().cloned().collect();
            for a in g.profile.list("aliases") {
                if let Some(s) = a.as_str() {
                    aliases.insert(s.to_owned());
                }
            }
            for f in &g.taxonomy {
                for a in f.list("aliases") {
                    aliases.insert(a.s("alias").to_owned());
                }
            }
            let name = figure_slug(g.name());
            g.aliases = aliases
                .into_iter()
                .filter(|a| figure_slug(a) != name)
                .collect();
            g.aliases.sort_by_cached_key(|a| {
                (
                    a.to_lowercase(),
                    a.chars().map(char::is_uppercase).collect::<Vec<_>>(),
                )
            });
        }
        figures.sort_by_cached_key(|g| (std::cmp::Reverse(g.rows.len()), g.name().to_lowercase()));
        newest(&mut index);
        let types = groups(&index, "ontology_code", narrative);
        let places = groups(&index, "state_territory", |s| {
            NAMES[s].as_str().unwrap_or(s).to_owned()
        });
        let periods = d
            .date_bands
            .iter()
            .map(|p| Group {
                key: p.s("id").into(),
                label: p.s("label").into(),
                rows: index
                    .iter()
                    .copied()
                    .filter(|r| r["date_band"] == p["id"])
                    .collect(),
            })
            .filter(|g| !g.rows.is_empty())
            .collect();
        Self {
            d,
            ids,
            index,
            figures,
            places,
            types,
            periods,
            sources,
        }
    }
    pub fn search_entries(&self) -> Vec<SearchEntry> {
        self.figures
            .iter()
            .filter(|g| !g.rows.is_empty())
            .map(Figure::series)
            .collect()
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchEntry {
    pub name: String,
    pub slug: String,
    pub aliases: Vec<String>,
    pub record_count: usize,
    pub description: String,
    pub earliest_year: Option<i64>,
    pub latest_year: Option<i64>,
}

pub fn ranked<'a>(items: &'a [SearchEntry], q: &str, mobile: bool) -> Vec<&'a SearchEntry> {
    let query = normal(q);
    let mut scored = vec![];
    if query.len() > 96 {
        return vec![];
    }
    for e in items {
        let mut score = std::iter::once(&e.name)
            .chain(e.aliases.iter())
            .map(|a| similarity(&query, &normal(a), mobile))
            .max()
            .unwrap_or_default();
        if mobile && score < 104 && !query.is_empty() {
            score = score.max(similarity(&query, &normal(&e.description), true) - 16);
        }
        if score > 0 {
            scored.push((score, e));
        }
    }
    scored.sort_by_key(|(score, e)| std::cmp::Reverse((*score, e.record_count)));
    scored.into_iter().map(|(_, e)| e).collect()
}
fn similarity(q: &str, t: &str, mobile: bool) -> i32 {
    if q.is_empty() {
        return 1;
    }
    if t.is_empty() {
        return 0;
    }
    if q == t {
        return if mobile { 120 } else { 100 };
    }
    let len = t.len().saturating_sub(q.len()) as i32;
    if t.starts_with(q) {
        return (if mobile { 104 } else { 90 }) - len.min(20);
    }
    if t.split(' ').any(|w| w.starts_with(q)) {
        return if mobile { 92 } else { 78 };
    }
    if let Some(p) = t.find(q) {
        return if mobile { 82 - (p as i32).min(24) } else { 68 };
    }
    let mut it = t.bytes();
    if q.bytes().all(|c| it.any(|b| b == c)) {
        return if mobile { 60 - len.min(28) } else { 42 };
    }
    if !mobile {
        return 0;
    }
    let eps = 1.max(q.len() * 34 / 100);
    let d = t
        .split(' ')
        .filter(|w| w.len().abs_diff(q.len()) <= eps)
        .map(|w| levenshtein(q, w))
        .min()
        .unwrap_or(usize::MAX);
    if d <= eps { 46 - 6 * d as i32 } else { 0 }
}
pub fn levenshtein(a: &str, b: &str) -> usize {
    let mut prev: Vec<_> = (0..=b.len()).collect();
    for (i, ch) in a.bytes().enumerate() {
        let mut diag = prev[0];
        prev[0] = i + 1;
        for (j, other) in b.bytes().enumerate() {
            let above = prev[j + 1];
            prev[j + 1] = (above + 1)
                .min(prev[j] + 1)
                .min(diag + usize::from(ch != other));
            diag = above;
        }
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dictionary() {
        assert_eq!(slug("Fisher’s Ghost & Café"), "fishers-ghost-and-cafe");
        let data = Data::load(&std::path::Path::new(crate::ROOT).join("public/data")).unwrap();
        let c = Catalog::new(&data);
        assert_eq!(c.sources.len(), 45);
        assert_eq!(c.search_entries().len(), 140);
        let y = &c.figures[0];
        assert_eq!((y.name(), y.rows.len(), y.mapped()), ("Yowie", 1047, 920));
        let e = c.search_entries();
        let names: Vec<_> = ranked(&e, "hairy", true)
            .into_iter()
            .take(4)
            .map(|x| x.name.as_str())
            .collect();
        assert_eq!(
            names,
            ["Hairy Man", "Hairy People", "Hairy Stories", "Yowie"]
        );
    }
}
