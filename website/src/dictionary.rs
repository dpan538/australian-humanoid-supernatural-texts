//! Original figure grouping, weighted related paths, and fuzzy ranking.
use crate::{
    catalog::{Catalog, Figure, NAMES, human, levenshtein, narrative, record_url, slug},
    data::Fields,
    figure_charts,
    html::*,
    publication::{ARROW, span},
    site::Bundle,
};
use anyhow::Result;
use askama::Template;
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fmt::Write,
    sync::LazyLock,
};
use unicode_normalization::UnicodeNormalization;

static DESCRIPTIONS: LazyLock<V> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/figure-description.json")).unwrap()
});
pub struct Count {
    pub label: String,
    pub n: usize,
    pub url: String,
}
pub fn quantity(n: usize, singular: &str, plural: &str) -> String {
    format!("{} {}", number(n), if n == 1 { singular } else { plural })
}
pub fn place(code: &str) -> &str {
    NAMES[code].as_str().unwrap_or(code)
}
pub fn clean(s: &str) -> String {
    s.replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn freq(
    f: &Figure,
    limit: usize,
    timeline: bool,
    func: impl Fn(&V) -> (String, String),
) -> Vec<Count> {
    let mut counts = Map::<String, Count>::new();
    for r in &f.rows {
        let (key, url) = func(r);
        let label = clean(&key);
        if label.is_empty() {
            continue;
        }
        let t = counts
            .entry(label.to_lowercase())
            .or_insert(Count { label, n: 0, url });
        t.n += 1;
    }
    let mut rows: Vec<_> = counts.into_values().collect();
    if !timeline {
        rows.sort_by_key(|r| std::cmp::Reverse(r.n));
    }
    rows.truncate(limit);
    rows
}
// A publisher can have several entries in the Source Register (e.g. full
// text and metadata). Use the register ID for both breadth and ranking.
fn registered_sources(f: &Figure) -> Vec<Count> {
    let mut sources = Map::new();
    let mut names = Map::new();
    for row in &f.rows {
        let id = row.n("source_id");
        let name = row.s("source_name");
        let (_, _, count) = sources.entry(id).or_insert_with(|| {
            *names.entry(name).or_insert(0) += 1;
            (name, row.s("source_type"), 0)
        });
        *count += 1;
    }
    let mut rows = Vec::with_capacity(sources.len());
    for (id, (name, kind, n)) in sources {
        let label = if names[name] > 1 {
            format!("{name} · {}", crate::sources::type_name(kind))
        } else {
            name.to_owned()
        };
        rows.push(Count {
            label,
            n,
            url: format!("/source?source={id}"),
        });
    }
    rows.sort_by(|a, b| b.n.cmp(&a.n).then(a.label.cmp(&b.label)));
    rows
}
pub struct Stats<'a> {
    pub f: &'a Figure<'a>,
    pub rank: usize,
    pub total: usize,
    pub sources: usize,
    pub mapped: usize,
    pub share: f64,
    pub years: String,
    pub regions: Vec<Count>,
    pub publishers: Vec<Count>,
    pub narratives: Vec<Count>,
    pub decades: Vec<Count>,
    pub summary: String,
    pub primary: String,
    pub related: Vec<&'a Figure<'a>>,
}
#[derive(Default)]
struct Categories<'a> {
    states: Set<&'a str>,
    kinds: Set<&'a str>,
    sources: Set<i64>,
    cluster: &'a str,
    degree: &'a str,
}
impl<'a> Categories<'a> {
    fn from(f: &'a Figure) -> Self {
        let mut info = Self::default();
        if let Some(t) = f.taxonomy.first() {
            info.cluster = t.s("cluster");
            info.degree = t.s("humanoid_degree");
        }
        for r in &f.rows {
            info.sources.insert(r.n("source_id"));
            if !r.s("ontology_code").is_empty() {
                info.kinds.insert(r.s("ontology_code"));
            }
            if !r.s("state_territory").is_empty() {
                info.states.insert(r.s("state_territory"));
            }
        }
        info
    }
    fn score(&self, other: &Self) -> usize {
        self.kinds.intersection(&other.kinds).count() * 6
            + self.sources.intersection(&other.sources).take(4).count() * 2
            + self.states.intersection(&other.states).count()
            + if !self.cluster.is_empty() && self.cluster == other.cluster {
                5
            } else {
                0
            }
            + if !self.degree.is_empty() && self.degree == other.degree {
                2
            } else {
                0
            }
    }
}
fn sentence(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.ends_with(['.', '?', '!']) {
        s.to_owned()
    } else {
        format!("{s}.")
    }
}
fn editorial(f: &Figure) -> String {
    if let Some(text) = f.profile["archiveDescription"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        return sentence(text);
    }
    let mut codes = Map::<&str, usize>::new();
    for r in &f.rows {
        let code = r.first(&["ontology_code", "genre"], "");
        if !code.is_empty() {
            *codes.entry(code).or_default() += 1;
        }
    }
    let mut codes: Vec<_> = codes.into_iter().collect();
    codes.sort_by_key(|r| std::cmp::Reverse(r.1));
    let label = f.name();
    let taxonomy = f
        .taxonomy
        .first()
        .map(|t| t.s("description"))
        .unwrap_or_default();
    let Some(&(top, _)) = codes.first() else {
        let description = f.profile.s("shortDescription");
        return sentence(if !taxonomy.is_empty() {
            taxonomy
        } else if description.contains("is represented here as a public-text figure category") {
            "This dictionary entry groups source-grounded public descriptions under a shared printed figure label."
        } else {
            description
        });
    };
    let secondary = codes.get(1).filter(|r| r.1 * 5 >= f.rows.len());
    if matches!(
        clean(&label.to_lowercase()).as_str(),
        "haunted" | "little man" | "little woman" | "most haunted" | "supernatural"
    ) {
        let context = secondary
            .map(|r| format!(", with the “{}” category also present", narrative(r.0)))
            .unwrap_or_default();
        return format!(
            "“{label}” functions here as a recurring printed descriptor rather than one stable named figure. The matched records most often sit within the “{}” archive category{context}; ordinary, literary, and supernatural uses may coexist, so the entry should not be read as a single sighting tradition.",
            narrative(top)
        );
    }
    let mut out = if let Some(text) = DESCRIPTIONS[top].as_str() {
        format!("{label} {text}")
    } else if !taxonomy.is_empty() {
        format!(
            "{} Records most often place the figure in {} material.",
            sentence(taxonomy),
            narrative(top).to_lowercase()
        )
    } else {
        format!(
            "{label} appears most often in {} records, which preserve how the figure is described and situated in public sources.",
            narrative(top).to_lowercase()
        )
    };
    if let Some((key, n)) = secondary {
        write!(out," A substantial secondary group ({} records) comes from the “{}” archive category, so the archive does not present the label as one uniform account type.",number(n),narrative(key)).unwrap();
    }
    out
}
impl<'a> Stats<'a> {
    fn new(c: &'a Catalog, groups: &[Categories], idx: usize) -> Self {
        let f = &c.figures[idx];
        let n = f.rows.len();
        let total = c.d.records.len();
        let sources = groups[idx].sources.len();
        let mapped = f.mapped();
        let share = (10000. * n as f64 / total as f64).round() / 100.;
        let years = span(&f.rows);
        let names = freq(f, 1, false, |r| {
            (
                r.first(&["figure_name_as_printed", "canonical_figure"], f.name())
                    .into(),
                String::new(),
            )
        });
        let primary = names
            .into_iter()
            .next()
            .map(|x| x.label)
            .unwrap_or_else(|| f.name().into());
        let regions = freq(f, 8, false, |r| {
            let state = r.s("state_territory");
            (place(state).into(), format!("/places/{}", slug(state)))
        });
        let publishers = registered_sources(f);
        let narratives = freq(f, usize::MAX, false, |r| {
            let code = r.first(&["ontology_code", "genre"], "unspecified");
            (narrative(code), format!("/narrative-types/{}", slug(code)))
        });
        let decades = freq(f, usize::MAX, true, |r| {
            (
                r.year()
                    .map(|y| format!("{}s", y / 10 * 10))
                    .unwrap_or_default(),
                String::new(),
            )
        });
        let mut candidates: Vec<_> = groups
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != idx)
            .map(|(i, g)| (groups[idx].score(g), &c.figures[i]))
            .filter(|(s, _)| *s > 0 || n == 0)
            .collect();
        candidates.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
        let related = candidates.into_iter().take(4).map(|(_, f)| f).collect();
        let mut summary = editorial(f);
        if n > 0 {
            let records = quantity(n, "public record", "public records");
            let entries = quantity(sources, "source entry", "source entries");
            let region = regions
                .first()
                .map(|g| format!("The leading coded region is {} ({})", g.label, number(g.n)))
                .unwrap_or_else(|| "No regional concentration is currently coded".into());
            let source = publishers
                .first()
                .map(|g| format!(". The leading source is {} ({})", g.label, number(g.n)))
                .unwrap_or_default();
            write!(summary," The dictionary indexes {records} from {entries}. {region}{source}. Counts measure how often the label appears in the archive.").unwrap();
        } else {
            summary.push_str(" No search-ready public record is currently available for a distribution summary, so this entry remains taxonomy-led.");
        }
        Self {
            f,
            rank: idx + 1,
            total,
            sources,
            mapped,
            share,
            years,
            regions,
            publishers,
            narratives,
            decades,
            summary,
            primary,
            related,
        }
    }
    pub fn n(&self) -> usize {
        self.f.rows.len()
    }
    pub fn date_coverage(&self) -> String {
        let dated = self.decades.iter().map(|row| row.n).sum::<usize>();
        format!(
            "{} dated · {} undated",
            number(dated),
            number(self.n() - dated)
        )
    }
    pub fn mapped_share(&self) -> String {
        percent(self.mapped as i64, self.n() as i64)
    }
    pub fn code(&self) -> String {
        format!(
            "{:03} / {}",
            self.rank,
            if self.n() > 0 { "PUBLIC" } else { "REVIEW" }
        )
    }
    fn desktop(&self, topics: &str) -> Result<String> {
        let f = self.f;
        let n = self.n();
        let name = f.name();
        let rank = self.code();
        let names = if f.aliases.is_empty() {
            format!("Primary indexed name: {}.", self.primary)
        } else {
            format!(
                "Also indexed as {}.",
                f.aliases[..f.aliases.len().min(5)].join(", ")
            )
        };
        let share = format!("{:.2}% OF PUBLIC CORPUS", self.share);
        let count = number(n);
        let kpis = [
            self.regions
                .first()
                .map(|r| r.label.clone())
                .unwrap_or_else(|| "Not coded".into()),
            self.regions
                .first()
                .map(|r| quantity(r.n, "coded record", "coded records"))
                .unwrap_or_else(|| "no regional concentration".into()),
            self.years.clone(),
            self.date_coverage(),
            number(self.mapped),
            format!("{} geographically mapped", self.mapped_share()),
        ];
        let caption = if n > 6 {
            format!("6 OF {count}")
        } else {
            quantity(n, "RECORD", "RECORDS")
        };
        let mut records = String::new();
        for (i, r) in f.rows.iter().take(6).enumerate() {
            let mut meta = r
                .year()
                .map(|y| y.to_string())
                .unwrap_or_else(|| "Undated".into());
            let state = place(r.s("state_territory"));
            if !state.is_empty() {
                write!(meta, " / {state}")?;
            }
            write!(
                records,
                r#"<li><a href="{}"><span>{:02}</span><strong>{}</strong><small>{}</small></a></li>"#,
                record_url(r),
                i + 1,
                esc(r.s("title")),
                esc(&meta)
            )?;
        }
        let mut related = String::new();
        for it in &self.related {
            write!(
                related,
                r#"<a href="/figures/{}"><strong>{}</strong><span aria-hidden="true">↗</span></a>"#,
                it.slug(),
                esc(it.name())
            )?;
        }
        let (primary, secondary) = figure_charts::desktop(self, topics)?;
        Ok(Desktop {
            rank,
            name,
            names,
            share,
            count,
            kpis,
            summary: &self.summary,
            primary,
            secondary,
            records,
            caption,
            related,
            reference: f.profile.s("referenceLabel"),
            url: f.profile.s("externalUrl"),
        }
        .render()?)
    }
}
#[derive(Template)]
#[template(path = "figure-desktop.html")]
struct Desktop<'a> {
    rank: String,
    name: &'a str,
    names: String,
    count: String,
    share: String,
    kpis: [String; 6],
    summary: &'a str,
    primary: String,
    secondary: String,
    records: String,
    caption: String,
    related: String,
    reference: &'a str,
    url: &'a str,
}
#[derive(Template)]
#[template(path = "figure-browser.html")]
struct Browser<'a> {
    tags: String,
    body: &'a str,
}
#[derive(Template)]
#[template(path = "directory.html")]
struct Directory {
    count: String,
    route: String,
    position: String,
    pages: usize,
    rows: String,
}

#[derive(Deserialize, Serialize)]
pub struct Item {
    slug: String,
    label: String,
    fields: Vec<String>,
    text: String,
    total: usize,
    content: String,
}
fn normalize(s: &str) -> String {
    s.nfkd()
        .flat_map(char::to_lowercase)
        .map(|c| if c == '-' || c == '_' { ' ' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn dice(a: &str, b: &str) -> f64 {
    if a.len() < 2 || b.len() < 2 {
        return if a == b { 1. } else { 0. };
    }
    let mut pairs = Map::<&[u8], usize>::new();
    for pair in a.as_bytes().windows(2) {
        *pairs.entry(pair).or_default() += 1;
    }
    let mut hits = 0;
    for pair in b.as_bytes().windows(2) {
        if let Some(n) = pairs.get_mut(pair).filter(|v| **v > 0) {
            *n -= 1;
            hits += 1;
        }
    }
    2. * hits as f64 / (a.len() + b.len() - 2) as f64
}
fn similarity(q: &str, s: &str) -> f64 {
    if s.is_empty() {
        return 0.;
    }
    if s == q {
        return 1.;
    }
    let part = q.len() as f64 / s.len() as f64;
    if s.starts_with(q) {
        return (0.9 + part * 0.07).min(0.97);
    }
    if s.contains(q) {
        return (0.8 + part * 0.1).min(0.9);
    }
    let words = q.split_whitespace();
    let coverage =
        words.clone().filter(|w| s.contains(*w)).count() as f64 / words.count().max(1) as f64;
    let edit = 1. - levenshtein(q, s) as f64 / q.len().max(s.len()) as f64;
    let mut other = s.bytes().enumerate();
    let mut ends = None;
    let mut first = None;
    for ch in q.bytes() {
        ends = other.find(|(_, x)| *x == ch).map(|(i, _)| i);
        if ends.is_none() {
            break;
        }
        if first.is_none() {
            first = ends
        }
    }
    let seq = ends
        .zip(first)
        .map(|(e, a)| q.len() as f64 / (1 + e - a) as f64 * part)
        .unwrap_or_default();
    (coverage * 0.82)
        .max(edit * 0.88)
        .max(dice(q, s) * 0.84)
        .max(seq * 0.72)
}
impl Item {
    fn new(s: &Stats) -> Self {
        let f = s.f;
        let mut fields = vec![f.name().to_owned()];
        fields.extend(f.aliases.iter().take(24).cloned());
        fields.extend(f.printed.iter().take(24).cloned());
        fields.extend(f.taxonomy.iter().map(|p| p.s("canonical_name").to_owned()));
        let description = f.profile.s("shortDescription");
        let mut text = format!("{} {description}", fields.join(" "));
        for p in &f.taxonomy {
            write!(
                text,
                " {} {}",
                human(p.s("cluster")),
                human(p.s("humanoid_degree"))
            )
            .unwrap();
        }
        let kinds = f
            .rows
            .iter()
            .map(|r| r.s("ontology_code"))
            .collect::<Set<_>>();
        for k in kinds {
            write!(text, " {}", narrative(k)).unwrap();
        }
        let slug = f.slug().to_string();
        let label = f.name().to_string();
        let content = format!(
            r#"<p class="mobile-figure-directory-summary">{}</p><dl class="mobile-figure-directory-stats"><div><dt>SPAN</dt><dd>{}</dd></div><div><dt>MAPPED</dt><dd>{}</dd></div><div><dt>SOURCES</dt><dd>{}</dd></div></dl><a class="mobile-figure-directory-open" href="/figures/{slug}"><span>Open {}</span>{ARROW}</a>"#,
            esc(description),
            s.years,
            number(s.mapped),
            number(s.sources),
            esc(&label)
        );
        Self {
            slug,
            label,
            fields,
            total: s.n(),
            text: normalize(&text),
            content,
        }
    }
    fn score(&self, q: &str) -> (f64, &str) {
        if q.is_empty() {
            return (1., &self.label);
        }
        let mut best = (0., self.label.as_str());
        for name in &self.fields {
            let value = similarity(q, &normalize(name));
            if value > best.0 {
                best = (value, name);
            }
        }
        if self.text.contains(q) {
            best.0 = best.0.max(0.68);
        }
        best
    }
    fn tile(&self, position: usize) -> String {
        let tone = ["mint", "coral", "yellow", "sky", "lavender"][position % 5];
        card(
            &format!("directory-{}", self.slug),
            "mobile-figure-directory-card",
            tone,
            &format!("ENTRY {:03}", position + 1),
            &self.label,
            &quantity(self.total, "record", "records"),
            &self.content,
        )
    }
}
struct Matches<'a> {
    hits: Vec<(&'a Item, f64, &'a str)>,
}
impl<'a> Matches<'a> {
    fn new(items: &'a [Item], q: &str) -> Self {
        let query = normalize(q);
        let min = match query.len() {
            0..=2 => 0.78,
            3..=4 => 0.42,
            _ => 0.34,
        };
        let mut hits = vec![];
        if query.len() <= 96 {
            for m in items {
                let (score, found) = m.score(&query);
                if score >= min {
                    hits.push((m, score, found));
                }
            }
        }
        hits.sort_by(|a, b| b.1.total_cmp(&a.1)); // stable: entries already ranked by frequency and name
        Self { hits }
    }
    fn tags(&self, slug: &str) -> String {
        let mut html = String::new();
        for (it, _, _) in self.hits.iter().take(30) {
            let class = if it.slug == slug {
                r#" class="is-active""#
            } else {
                ""
            };
            write!(
                html,
                r#"<a href="/figures/{}"{class}>{}</a>"#,
                it.slug,
                esc(&it.label)
            )
            .unwrap();
        }
        if html.is_empty() {
            html.push_str("<p>NO MATCH — TRY ANOTHER SPELLING OR ALIAS</p>");
        }
        html
    }
    fn tiles(&self, page: usize) -> String {
        if self.hits.is_empty() {
            return r#"<p class="mobile-figure-empty-state">No search-ready figure matches this term.</p>"#.into();
        }
        self.hits
            .iter()
            .enumerate()
            .skip(page * 10)
            .take(10)
            .map(|(i, v)| v.0.tile(i))
            .collect()
    }
    fn pages(&self) -> usize {
        self.hits.len().div_ceil(10).max(1)
    }
}

pub fn search(items: &[Item], q: &str, page: usize, initial: &str) -> V {
    let matches = Matches::new(items, q);
    let page = page.min(matches.pages() - 1);
    let active = if q.trim().is_empty() {
        initial
    } else {
        matches
            .hits
            .first()
            .map(|h| h.0.slug.as_str())
            .unwrap_or(initial)
    };
    let mut suggestions = String::new();
    if !q.trim().is_empty() {
        for (item, score, matched) in matches.hits.iter().take(6) {
            let label = if *matched == item.label {
                "PRIMARY LABEL".to_owned()
            } else {
                format!("MATCHED: {}", esc(matched))
            };
            write!(suggestions,r#"<li><a role="option" href="/figures/{}"><span><strong>{}</strong><small>{label}</small></span><b>{}%</b></a></li>"#,item.slug,esc(&item.label),(score*100.).round() as usize).unwrap();
        }
    }
    json!({"total":matches.hits.len(),"page":page,"pages":matches.pages(),"slug":active,"tags":matches.tags(active),
        "suggestions":suggestions,"rows":matches.tiles(page)})
}

pub fn publish(b: &Bundle, dir: &std::path::Path) -> Result<()> {
    let c = b.catalog;
    let groups = c.figures.iter().map(Categories::from).collect::<Vec<_>>();
    let stats = (0..groups.len())
        .map(|i| Stats::new(c, &groups, i))
        .collect::<Vec<_>>();
    let items: Vec<_> = stats.iter().filter(|s| s.n() > 0).map(Item::new).collect();
    crate::release::write_json(&dir.join("dictionary.json"), &items)?;
    let found = Matches::new(&items, "");
    let pages = found.pages();
    let directory = Directory {
        count: number(items.len()),
        route: format!("FIGURES · {}", number(items.len())),
        rows: found.tiles(0),
        position: format!("01 / {pages:02}"),
        pages,
    }
    .render()?;
    for s in stats.iter().filter(|s| s.n() > 0) {
        let f = s.f;
        let slug = f.slug();
        let topics = b
            .studies
            .figures
            .get(slug)
            .map(String::as_str)
            .unwrap_or_default();
        let desktop = s.desktop(topics)?;
        let mobile = figure_charts::mobile(s, items.len(), topics)?;
        let screen = Browser {
            tags: found.tags(slug),
            body: &desktop,
        }
        .render()?;
        if s.rank == 1 {
            b.primary(
                "/figures",
                "Australian Supernatural Humanoid Encyclopedia",
                &format!("{directory}{screen}"),
            )?;
        }
        b.fragment(&format!("/parts/dictionary/{slug}"), &desktop)?;
        b.fragment(&format!("/parts/mobile-figures/{slug}"), &mobile)?;
        b.page(
            &format!("/figures/{slug}"),
            &format!(
                "{} — Australian Supernatural Humanoid Encyclopedia | AusFigures",
                f.name()
            ),
            &shorten(&s.summary, 158),
            &format!("{mobile}{screen}"),
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dictionary_query() {
        assert_eq!(normalize("FíshEr’s   Ghost"), "fishers ghost");
        assert_eq!((similarity("hairy", "hairy man") * 100.).round(), 94.);
        assert_eq!((similarity("hairy", "fairy") * 100.).round(), 70.);
        assert_eq!(dice("typo", "typo"), 1.);
    }
}
