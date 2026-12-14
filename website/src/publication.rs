//! Publication, review and index eligibility remain separate. Related records
//! follow the order of the source export, while the index is newest first.
use crate::{
    catalog::{Catalog, Group, NAMES, human, narrative, profile, record_url, slug},
    data::Fields,
    dialogs,
    html::*,
    site::Bundle,
};
use anyhow::Result;
use askama::Template;
use serde_json::Value as V;
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fmt::Write,
    sync::LazyLock,
};

mod directory;
const PER_PAGE: usize = 100;
const PREVIEW: usize = 60;
pub const ARROW: &str = r#"<svg aria-hidden="true" class="mobile-link-arrow" focusable="false" viewBox="0 0 24 24"><path d="M8 16 16 8"></path><path d="M9 8h7v7"></path></svg>"#;
static COPY: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/publication-copy.json")).unwrap());

#[derive(Template)]
#[template(path = "publication.html")]
struct Frame<'a> {
    variant: &'a str,
    crumbs: String,
    eyebrow: &'a str,
    title: &'a str,
    intro: &'a str,
    stats: String,
    notice: String,
    content: &'a str,
    controls: &'a str,
}
#[derive(Template)]
#[template(path = "publication-data.html")]
struct Inventory {
    inventory: [usize; 10],
}

pub fn definition(list: &[(&str, String)]) -> String {
    let mut dl = String::new();
    for (dt, dd) in list {
        if !dd.is_empty() {
            write!(dl, "<div><dt>{}</dt><dd>{}</dd></div>", esc(dt), esc(dd)).unwrap();
        }
    }
    dl
}
pub fn section(title: &str, content: &str) -> String {
    format!(
        r#"<section class="publication-section"><h2>{}</h2>{content}</section>"#,
        esc(title)
    )
}
pub fn span(rows: &[&V]) -> String {
    let mut years = rows.iter().filter_map(|r| r.year());
    let Some(y) = years.next() else {
        return "Undated".into();
    };
    let (lo, hi) = years.fold((y, y), |(lo, hi), y| (lo.min(y), hi.max(y)));
    format!("{lo}–{hi}")
}
pub fn frame(
    crumbs: &[(&str, &str)],
    hero: (&str, &str, &str),
    stats: &[(&str, String)],
    notice: &str,
    content: &str,
    variant: &str,
) -> Result<String> {
    let mut nav = String::from(r#"<span><a href="/">AusFigures</a></span>"#);
    for (url, text) in crumbs {
        write!(
            nav,
            r#"<span><i aria-hidden="true">/</i><a href="{}">{}</a></span>"#,
            esc(url),
            esc(text)
        )?;
    }
    let (eyebrow, title, intro) = hero;
    let notice = if notice.is_empty() {
        String::new()
    } else {
        format!(r#"<p class="publication-notice">{}</p>"#, esc(notice))
    };
    Ok(Frame {
        variant,
        crumbs: nav,
        eyebrow,
        title,
        intro,
        stats: definition(stats),
        notice,
        content,
        controls: dock("records"),
    }
    .render()?)
}
fn index(b: &Bundle, key: &str, stats: &[(&str, String)], content: &str) -> Result<()> {
    let t = &COPY[key];
    let path = format!("/{key}");
    let intro = t.s("intro");
    let body = frame(
        &[(&path, t.s("parent"))],
        (t.s("eyebrow"), t.s("title"), intro),
        stats,
        t.s("notice"),
        content,
        "",
    )?;
    b.page(&path, t.s("tab"), &shorten(intro, 170), &body)
}
pub fn compact(s: &str, n: usize) -> String {
    shorten(&s.split_whitespace().collect::<Vec<_>>().join(" "), n)
}
fn excerpt(r: &V) -> String {
    if dialogs::sensitive(r) {
        dialogs::body(r)
    } else {
        r.s("snippet").to_string()
    }
}
fn year(r: &V) -> String {
    r.year()
        .map(|y| y.to_string())
        .unwrap_or_else(|| "Undated".into())
}
fn kind(r: &V) -> String {
    narrative(r.first(&["ontology_code", "genre"], "unspecified"))
}

pub fn record_list(rows: &[&V]) -> String {
    let mut list = String::from(r#"<ol class="publication-record-list">"#);
    for r in rows {
        let detail = [
            &year(r),
            r.s("source_name"),
            r.s("state_territory"),
            &kind(r),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" / ");
        write!(list,r#"<li><a href="{}"><span class="record-list-heading"><strong>{}</strong><b>#{}</b></span><span class="record-list-meta">{}</span>"#,record_url(r),esc(r.s("title")),r.id(),esc(&detail)).unwrap();
        let snippet = compact(&excerpt(r), 220);
        if !snippet.is_empty() {
            write!(
                list,
                r#"<span class="record-list-snippet">{}</span>"#,
                esc(&snippet)
            )
            .unwrap();
        }
        list.push_str("</a></li>");
    }
    list.push_str("</ol>");
    list
}

fn collection(
    b: &Bundle,
    key: &str,
    detail: &str,
    groups: &[Group],
    stats: &[(&str, String)],
) -> Result<()> {
    let mut grid = String::from(r#"<div class="publication-collection-grid">"#);
    let t = &COPY[detail];
    let parent = format!("/{key}");
    for g in groups {
        let name = &g.label;
        let path = format!("/{key}/{}", slug(&g.key));
        let rows = &g.rows;
        let n = rows.len();
        let hint = match key {
            "periods" => b
                .catalog
                .d
                .date_bands
                .iter()
                .find(|d| d.s("id") == g.key)
                .map(|d| d.first(&["context"], "Public-text records grouped by source date."))
                .unwrap_or_default()
                .into(),
            "places" => "Public-text place association; not supernatural distribution.".into(),
            _ => format!(
                "Source-grounded {} in the public archive.",
                name.to_lowercase()
            ),
        };
        write!(
            grid,
            r#"<a href="{path}"><span><strong>{}</strong><b>{}</b></span><small>{}</small></a>"#,
            esc(name),
            number(n),
            esc(&hint)
        )?;
        let intro = t.s("intro").replace("{name}", name);
        let sources = rows
            .iter()
            .map(|r| r.n("source_id"))
            .collect::<Set<_>>()
            .len();
        let states = rows
            .iter()
            .map(|r| r.s("state_territory"))
            .filter(|v| !v.is_empty())
            .collect::<Set<_>>()
            .len();
        let mut main = section(
            if n > PREVIEW {
                "Representative records — first 60"
            } else {
                "Public records"
            },
            &record_list(&rows[..n.min(PREVIEW)]),
        );
        if n > PREVIEW {
            write!(
                main,
                r#"<p class="publication-more-note">This collection contains {} search-ready records. The complete record set remains discoverable through the paginated <a href="/records">public record index</a>.</p>"#,
                number(n)
            )?;
        }
        let page = frame(
            &[(&parent, t.s("parent")), (&path, name)],
            (t.s("eyebrow"), name, &intro),
            &[
                ("Search-ready records", number(n)),
                ("Public sources", number(sources)),
                ("States / territories", number(states)),
                ("Dated span", span(rows)),
            ],
            t.s("notice"),
            &main,
            "",
        )?;
        b.primary(&path, &format!("{name} — {}", t.s("parent")), &page)?;
    }
    grid.push_str("</div>");
    index(b, key, stats, &section(COPY[key].s("heading"), &grid))
}

fn records_path(n: usize) -> String {
    if n == 1 {
        "/records".to_owned()
    } else {
        format!("/records/page/{n}")
    }
}
fn record_indexes(b: &Bundle) -> Result<()> {
    let t = &COPY["records"];
    let c = b.catalog;
    let pages = c.index.len().div_ceil(PER_PAGE);
    for (i, rows) in c.index.chunks(PER_PAGE).enumerate() {
        let num = i + 1;
        let mut content = section(
            &format!("Records {}–{}", i * PER_PAGE + 1, i * PER_PAGE + rows.len()),
            &record_list(rows),
        );
        let prev = if i > 0 {
            format!(r#"<a href="{}">← Previous</a>"#, records_path(i))
        } else {
            "<span></span>".into()
        };
        let next = if num < pages {
            format!(r#"<a href="{}">Next →</a>"#, records_path(num + 1))
        } else {
            "<span></span>".into()
        };
        write!(
            content,
            r#"<nav class="publication-pagination" aria-label="Record index pagination">{prev}<a href="/records">Record index</a>{next}</nav>"#
        )?;
        let stats = [
            ("Search-ready records", number(c.index.len())),
            ("Page", format!("{num} / {pages}")),
            ("Records on page", number(rows.len())),
            ("Archive generated", c.d.generated_at[..10].into()),
        ];
        if i == 0 {
            index(b, "records", &stats, &content)?;
            continue;
        }
        let path = records_path(num);
        let body = frame(
            &[("/records", "Records"), (&path, &format!("Page {num}"))],
            (
                t.s("eyebrow"),
                &format!("Public records — page {num}"),
                t.s("intro"),
            ),
            &stats,
            t.s("notice"),
            &content,
            "",
        )?;
        b.primary(
            &path,
            &format!("Australian Supernatural Humanoid Public-Text Records — Page {num}"),
            &body,
        )?;
    }
    Ok(())
}

fn label_key(r: &V) -> String {
    r.first(&["canonical_figure_guess", "canonical_figure"], "")
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
#[derive(Default)]
struct Related<'a> {
    labels: Map<String, Vec<&'a V>>,
    types: Map<&'a str, Vec<&'a V>>,
    states: Map<&'a str, Vec<&'a V>>,
    sources: Map<i64, Vec<&'a V>>,
}
impl<'a> Related<'a> {
    fn from(c: &Catalog<'a>) -> Self {
        let mut this = Self::default();
        for r in c.d.records.iter().filter(|r| r.indexable()) {
            let label = label_key(r);
            if !label.is_empty() && label != "unspecified" {
                this.labels.entry(label).or_default().push(r);
            }
            if let Some(k) = r["ontology_code"].as_str() {
                this.types.entry(k).or_default().push(r);
            }
            if let Some(k) = r["state_territory"].as_str().filter(|s| !s.is_empty()) {
                this.states.entry(k).or_default().push(r);
            }
            this.sources.entry(r.n("source_id")).or_default().push(r);
        }
        this
    }
    fn get(&self, r: &V) -> Vec<&'a V> {
        let mut seen = Set::from([r.id()]);
        [
            self.labels.get(&label_key(r)),
            self.types.get(r.s("ontology_code")),
            self.states.get(r.s("state_territory")),
            self.sources.get(&r.n("source_id")),
        ]
        .into_iter()
        .flatten()
        .flatten()
        .filter(|v| seen.insert(v.id()))
        .take(6)
        .copied()
        .collect()
    }
}

#[derive(Template)]
#[template(path = "record-mobile.html")]
struct Mobile<'a> {
    matches: &'a str,
    id: i64,
    title: &'a str,
    description: &'a str,
    route: String,
    year: String,
    place: &'a str,
    source: &'a str,
    figure: &'a str,
    kind: &'a str,
    printed: &'a str,
    publication: &'a str,
    author: &'a str,
    excerpt: &'a str,
    url: &'a str,
    links: String,
    related: String,
    paths: String,
    descriptor: &'a str,
    date_basis: &'a str,
    source_date: &'a str,
    locator: &'a str,
    original_title: &'a str,
    correction: &'a str,
    rights: &'a str,
    coordinates: &'a str,
}
fn mobile_link(url: &str, type_name: &str, name: &str) -> String {
    format!(
        r#"<a href="{}"><span><small>{type_name}</small><b>{}</b></span>{ARROW}</a>"#,
        esc(url),
        esc(name)
    )
}
fn one_record(b: &Bundle, r: &V, related: &[&V], fig: &V) -> Result<()> {
    let id = r.id();
    let title = r.s("title");
    let source = r.s("source_name");
    let url = r.s("url");
    let path = record_url(r);
    let source_path = format!("/sources/{}-{}", r.n("source_id"), slug(source));
    let narrative_path = format!(
        "/narrative-types/{}",
        slug(r.first(&["ontology_code", "genre"], "unspecified"))
    );
    let name = fig.first(&["label"], "Unspecified");
    let kind = kind(r);
    let excerpt = excerpt(r);
    let desc = if excerpt.is_empty() {
        format!("{title} is a source-grounded public-text record in the AusFigures archive.")
    } else {
        compact(&excerpt, 300)
    };
    let mut links = String::new();
    let mut browse = format!(
        r#"<div class="publication-link-row"><a href="{narrative_path}">Narrative type: {}</a>"#,
        esc(&kind)
    );
    if let Some(slug) = fig["slug"].as_str() {
        let target = format!("/figures/{slug}");
        write!(
            browse,
            r#"<a href="{target}">Encyclopedia profile: {}</a>"#,
            esc(name)
        )?;
        links += &mobile_link(&target, "FIGURE", name);
    }
    write!(
        browse,
        r#"<a href="{source_path}">Source: {}</a><a href="{}" rel="noopener noreferrer" target="_blank">Open original public source</a></div>"#,
        esc(source),
        esc(url)
    )?;
    links += &mobile_link(&narrative_path, "NARRATIVE TYPE", &kind);
    links += &mobile_link(&source_path, "SOURCE", source);
    let mut paths = String::new();
    for (i, item) in related.iter().enumerate() {
        write!(
            paths,
            r#"<li><a href="{}"><span>{:02}</span><b>{}</b><small>{} · {}</small>{ARROW}</a></li>"#,
            record_url(item),
            i + 1,
            esc(item.s("title")),
            year(item),
            esc(item.s("source_name"))
        )?;
    }
    let state = r.s("state_territory");
    let place = NAMES[state]
        .as_str()
        .unwrap_or_else(|| r.first(&["state_territory", "map_place_name"], "Not mapped"));
    let province = &r["provenance"];
    let matches = b.studies.record(b.catalog, id);
    let mut body = Mobile {
        matches: &matches,
        id,
        title,
        description: &desc,
        route: format!("RECORD · {id}"),
        year: year(r),
        place,
        source,
        figure: name,
        kind: &kind,
        printed: r.first(&["figure_name_as_printed"], "Not retained"),
        publication: r.first(&["publication"], "Not specified"),
        author: r.first(&["author"], "Not specified"),
        excerpt: if excerpt.is_empty() { &desc } else { &excerpt },
        url,
        links,
        related: paths,
        paths: format!("{} paths", related.len()),
        descriptor: province.s("figure_description"),
        date_basis: province.s("date_role"),
        source_date: province.s("date_text"),
        locator: province.s("source_locator"),
        original_title: r.s("original_title"),
        correction: province.s("correction"),
        rights: province.s("rights"),
        coordinates: province.s("coordinate_evidence"),
    }
    .render()?;
    let published = if province.is_object() {
        r.s("date_published").to_owned()
    } else {
        r.first(
            &["date_published"],
            &r.year().map(|s| s.to_string()).unwrap_or_default(),
        )
        .to_string()
    };
    let date_role = province.s("date_role");
    let fields = definition(&[
        ("Record ID", id.to_string()),
        ("Source", source.into()),
        ("Publication", r.s("publication").into()),
        ("Author", r.s("author").into()),
        ("Published", published),
        (
            "Source date",
            if date_role.is_empty() || date_role.contains("publication") {
                String::new()
            } else {
                province.s("date_text").into()
            },
        ),
        (
            "Date basis",
            if date_role.is_empty() {
                String::new()
            } else {
                human(date_role)
            },
        ),
        ("Original programme title", r.s("original_title").into()),
        ("Source locator", province.s("source_locator").into()),
        ("Editorial correction", province.s("correction").into()),
        ("Rights and access", province.s("rights").into()),
        (
            "Figure description",
            province.s("figure_description").into(),
        ),
        ("Map evidence", province.s("coordinate_evidence").into()),
        ("Narrative type", kind),
        (
            "Public-text label",
            r.first(
                &[
                    "figure_name_as_printed",
                    "canonical_figure_guess",
                    "canonical_figure",
                ],
                "",
            )
            .into(),
        ),
        ("Archive period", human(r.s("date_band"))),
        ("Location", r.s("location_summary").into()),
        ("State or territory", state.into()),
        ("Source voice", human(r.s("source_voice"))),
        (
            "Publicness",
            human(r.first(&["publicness_code", "publicness_level"], "")),
        ),
    ]);
    let mut content = section(
        "Record context",
        &format!(r#"<dl class="publication-definition-list">{fields}</dl>"#),
    );
    if !excerpt.is_empty() {
        let label = if province.is_object() || dialogs::sensitive(r) {
            "Source-grounded summary"
        } else {
            "Source-grounded excerpt"
        };
        let caveat = if province.is_object() {
            "This summary describes the cited public text. The archive does not verify the reported claim."
        } else {
            "The excerpt is presented as public-source context. Terminology belongs to the cited source and may be historical, contested, culturally specific, or outdated."
        };
        content += &section(
            label,
            &format!(
                r#"<blockquote class="publication-excerpt">{}</blockquote><p class="publication-caveat">{caveat}</p>"#,
                esc(&excerpt)
            ),
        );
    }
    content += &matches;
    content += &section("Browse this record", &browse);
    if !related.is_empty() {
        content += &section("Related public records", &record_list(related));
    }
    let notice = if r.indexable() {
        "This reviewed public record supports the curated archive pages but intentionally remains outside the search sitemap."
    } else {
        "This accepted public record remains outside the search sitemap while its public or cultural-sensitivity review is incomplete."
    };
    body += &frame(
        &[("/records", "Records"), (&path, &format!("#{id}"))],
        ("PUBLIC-TEXT RECORD", title, &desc),
        &[
            ("Record ID", id.to_string()),
            ("Year", year(r)),
            ("Source", source.into()),
            ("Index status", "Archive detail (not indexed)".into()),
        ],
        notice,
        &content,
        " record-publication-desktop",
    )?;
    b.page(
        &path,
        &format!("{title} — Public-Text Record #{id} | AusFigures"),
        &compact(&desc, 158),
        &body,
    )
}

pub fn citation(date: &str) -> String {
    let year = &date[..4];
    let month = &date[5..7];
    let day = &date[8..10];
    let name = [
        "",
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ][month.parse::<usize>().unwrap()];
    let d = day.trim_start_matches('0');
    include_str!("../templates/publication-cite.html")
        .replace("July 6, 2026", &format!("{name} {d}, {year}"))
        .replace("6 July 2026", &format!("{d} {name} {year}"))
        .replace("2026-07-06", date)
        .replace("2026-09-01", date)
        .replace("1 September 2026", &format!("{d} {name} {year}"))
        .replace("= {07}", &format!("= {{{month}}}"))
        .replace("= {06}", &format!("= {{{day}}}"))
        .replace("2026", year)
        .replace("Accessed ", r#"Accessed <span data-access-date>"#)
        .replace(
            &format!("{d} {name} {year}.</pre>"),
            &format!("{d} {name} {year}</span>.</pre>"),
        )
        .replace("urldate      = {", "urldate      = {<span data-access-iso>")
        .replace("},\n  note", "</span>},\n  note")
}

pub fn publish(b: &Bundle) -> Result<()> {
    let c = b.catalog;
    let related = Related::from(c);
    directory::publish(b)?;
    directory::support(b)?;
    let reviewed = c.index.len();
    let pages = c.d.records.iter().filter(|r| r.page()).count();
    let date = &c.d.generated_at[..10];
    let live = c.figures.iter().filter(|f| !f.rows.is_empty()).count();
    let inventory = [
        reviewed.div_ceil(PER_PAGE),
        c.types.len(),
        related.labels.values().filter(|r| r.len() >= 4).count(),
        c.figures.len(),
        live,
        c.figures.len() - live,
        related.sources.len(),
        c.places.len(),
        c.periods.len(),
        c.sources.len(),
    ];
    index(
        b,
        "data",
        &[
            ("Accepted public records", number(c.d.records.len())),
            ("Record pages", number(pages)),
            ("Public reviewed records", number(reviewed)),
            ("Review-only record pages", number(pages - reviewed)),
        ],
        &format!(
            "{}{}",
            b.studies.sensitivity,
            Inventory { inventory }.render()?
        ),
    )?;
    index(
        b,
        "cite",
        &[
            ("Public record pages", number(pages)),
            ("Public reviewed records", number(reviewed)),
            ("Data generated", date.into()),
            ("Maintainer", "Dai Pan".into()),
        ],
        &citation(date),
    )?;
    collection(
        b,
        "periods",
        "year",
        &c.periods,
        &[
            ("Published periods", number(c.periods.len())),
            ("Dated and undated records", number(reviewed)),
            ("Archive span", span(&c.index)),
        ],
    )?;
    collection(
        b,
        "places",
        "place",
        &c.places,
        &[
            ("States / territories", number(c.places.len())),
            (
                "Search-ready located records",
                number(c.places.iter().map(|g| g.rows.len()).sum::<usize>()),
            ),
            ("Geographic scope", "Australia".into()),
        ],
    )?;
    collection(
        b,
        "narrative-types",
        "narrative",
        &c.types,
        &[
            ("Narrative types", number(c.types.len())),
            ("Search-ready records", number(reviewed)),
            ("Archive scope", "Australia".into()),
        ],
    )?;
    record_indexes(b)?;
    let mut cache = Map::new();
    let known = c.figures.iter().map(|g| g.slug()).collect::<Set<_>>();
    for r in c.d.records.iter().filter(|r| r.page()) {
        let label = r.first(&["canonical_figure_guess", "canonical_figure"], "");
        let fig = cache.entry(label).or_insert_with(|| {
            let p = profile(label);
            if known.contains(p.s("slug")) {
                p
            } else {
                V::Null
            }
        });
        one_record(b, r, &related.get(r), fig)?;
    }
    Ok(())
}
