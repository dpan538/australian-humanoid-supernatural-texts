//! Source register and the public methodology page share one aggregation.
use crate::{
    catalog::{Catalog, FAMILY_STYLE, family, human},
    data::Fields,
    html::*,
    publication::citation,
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
#[path = "source_plots.rs"]
mod plots;
static TYPES: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/source-type.json")).unwrap());
static NARRATIVES: LazyLock<V> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/source-narrative.json")).unwrap());
pub fn type_name(code: &str) -> String {
    if code.is_empty() {
        return "Public source".into();
    }
    TYPES[code]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| human(code))
}
pub fn narrative_name(code: &str) -> String {
    NARRATIVES[code]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| human(code))
}
fn role(s: &V, f: &'static V) -> &'static str {
    let k = s.s("publicness_level").to_lowercase();
    if k.contains("metadata") || k.contains("catalogue") {
        "Metadata source"
    } else if k.contains("public_domain") {
        "Public-domain source"
    } else if k.contains("media") {
        "Public media source"
    } else {
        f.s("role")
    }
}
struct Entry<'a> {
    s: &'a V,
    style: &'static V,
    kind: String,
    role: &'static str,
    rows: &'a [&'a V],
}
impl Entry<'_> {
    fn name(&self) -> &str {
        self.s.s("source_name")
    }
    fn id(&self) -> i64 {
        self.s.n("source_id")
    }
    fn row(&self, selected: bool) -> String {
        let name = esc(self.name());
        let kind = esc(&self.kind);
        let records = number(self.rows.len());
        let color = self.style.s("color");
        let public = esc(self.s.s("publicness_level"));
        let source_type = esc(self.s.s("source_type"));
        let label = esc(self.style.s("label"));
        let role = esc(self.role);
        let active = if selected { " is-selected" } else { "" };
        let search = esc(&[
            self.name(),
            self.s.s("source_type"),
            self.s.s("publicness_level"),
            self.role,
            &self.kind,
            self.style.s("label"),
        ]
        .join(" ")
        .to_lowercase());
        format!(
            r#"<button aria-label="{name}, {role}, {records} records" aria-pressed="{selected}" class="source-registry-row{active}" data-source-id="{}" data-search="{search}" style="--source-color:{color}" title="{name} / {source_type}" type="button"><i aria-hidden="true" class="source-selection-bracket"></i><span class="source-org-name"><b>{name}</b><small>{label}</small></span><span class="source-role-cell">{role}</span><strong>{records}</strong><span class="source-type-cell"><b>{kind}</b><small>{public}</small></span></button>"#,
            self.id()
        )
    }
    fn inspector(&self) -> String {
        let mut text = format!(
            r#"<aside class="source-inspector" aria-label="Selected source inspector"><div class="source-inspector-line" aria-hidden="true"></div><header><span>SELECTED SOURCE</span><b><a href="/sources/{}-{}">{}</a></b></header><div class="source-inspector-grid">"#,
            self.id(),
            crate::catalog::slug(self.name()),
            esc(self.name())
        );
        let lo = self.rows.iter().filter_map(|r| r.year()).min();
        let hi = self.rows.iter().filter_map(|r| r.year()).max();
        let span = match (lo, hi) {
            (Some(a), Some(b)) if a == b => a.to_string(),
            (Some(a), Some(b)) => format!("{a}-{b}"),
            _ => "undated / mixed".into(),
        };
        let labels = self
            .rows
            .iter()
            .map(|r| {
                r.first(
                    &[
                        "ontology_code",
                        "genre",
                        "canonical_figure_guess",
                        "canonical_figure",
                    ],
                    "",
                )
            })
            .filter(|s| !s.is_empty())
            .map(narrative_name)
            .collect::<Set<_>>()
            .into_iter()
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
        let states = self
            .rows
            .iter()
            .map(|r| r.s("state_territory"))
            .filter(|s| !s.is_empty())
            .collect::<Set<_>>()
            .into_iter()
            .take(8)
            .collect::<Vec<_>>()
            .join(" ");
        let n = number(self.rows.len());
        for (label, value) in [
            ("PUBLIC ROLE", self.role),
            ("FAMILY", self.style.s("label")),
            ("RECORDS", &n),
            ("DATE SPAN", &span),
            (
                "NARRATIVES",
                if labels.is_empty() {
                    "uncoded"
                } else {
                    &labels
                },
            ),
            (
                "JURISDICTIONS",
                if states.is_empty() {
                    "not mapped"
                } else {
                    &states
                },
            ),
            ("SOURCE URL", self.s.s("base_url")),
            ("PUBLICNESS", self.s.s("publicness_level")),
        ] {
            if value.is_empty() {
                continue;
            }
            let v = esc(value);
            let href = if label == "SOURCE URL" && value.starts_with("http") {
                format!(r#"<a href="{v}" title="{v}" target="_blank" rel="noreferrer">{v}</a>"#)
            } else {
                format!(r#"<i title="{v}">{v}</i>"#)
            };
            write!(text, "<span><b>{label}</b>{href}</span>").unwrap();
        }
        text.push_str("</div></aside>");
        text
    }
}
pub struct Total {
    pub title: String,
    pub style: &'static V,
    pub records: usize,
    pub orgs: usize,
}
pub struct Register<'a> {
    entries: Vec<Entry<'a>>,
    pub families: Vec<Total>,
    pub types: Vec<Total>,
    pub type_count: usize,
}
impl<'a> Register<'a> {
    pub fn new(c: &'a Catalog<'a>) -> Self {
        let mut entries = vec![];
        for s in &c.d.sources {
            let Some(rows) = c.sources.get(&s.n("source_id")) else {
                continue;
            };
            let id = family(s.s("source_type"));
            let style = &FAMILY_STYLE[id];
            entries.push(Entry {
                s,
                style,
                role: role(s, style),
                kind: type_name(s.s("source_type")),
                rows,
            });
        }
        entries.sort_by_cached_key(|r| (std::cmp::Reverse(r.rows.len()), r.name().to_lowercase()));
        let aggregate = |types: bool| {
            let mut map = Map::<String, Total>::new();
            for e in &entries {
                let title = if types {
                    e.kind.clone()
                } else {
                    e.style.s("label").to_owned()
                };
                let item = map.entry(title.clone()).or_insert(Total {
                    title,
                    style: e.style,
                    records: 0,
                    orgs: 0,
                });
                item.records += e.rows.len();
                item.orgs += 1;
            }
            let mut result: Vec<_> = map.into_values().collect();
            result.sort_by_cached_key(|r| (std::cmp::Reverse(r.records), r.title.to_lowercase()));
            result
        };
        let type_count =
            c.d.records
                .iter()
                .map(|r| r.s("source_type"))
                .filter(|v| !v.is_empty())
                .collect::<Set<_>>()
                .len();
        Self {
            families: aggregate(false),
            types: aggregate(true),
            type_count,
            entries,
        }
    }
    fn desktop(&self, total: usize, parallels: &str) -> Result<String> {
        let mut rollup = String::new();
        let peak = self.families[0].records;
        for t in &self.families {
            let marker = t.style.s("marker");
            let color = t.style.s("color");
            let name = esc(&t.title);
            let portion = t.records as f64 / peak as f64;
            let active = if t.records == peak { " is-active" } else { "" };
            let n = number(t.records);
            let pct = (t.records as f64 / total as f64 * 100.).round() as usize;
            write!(
                rollup,
                r#"<div class="source-rollup-row" style="--source-color:{color};--source-meter:{}%"><span aria-hidden="true" class="source-family-marker source-family-marker-{marker}{active}"></span><div class="source-rollup-name"><b title="{name}">{name}</b><i aria-hidden="true"></i></div><strong>{n}</strong><em>{pct}%</em><small>{:02}</small><span class="source-dot-train" aria-hidden="true">"#,
                (portion * 100.).max(6.),
                t.orgs
            )?;
            let count = (portion * 10.).round().max(1.) as usize;
            for i in 0..10 {
                rollup.push_str(if i < count {
                    r#"<i class="lit"></i>"#
                } else {
                    "<i></i>"
                });
            }
            rollup.push_str("</span></div>");
        }
        rollup.push_str(r#"<div aria-hidden="true" class="source-rollup-subhead"><span>TYPE MIX</span><small>TOP PUBLIC DISPLAY TYPES</small></div>"#);
        for t in self.types.iter().take(18) {
            let name = esc(&t.title);
            write!(
                rollup,
                r#"<div class="source-type-rollup-row" style="--source-color:{}"><span aria-hidden="true" class="source-family-marker source-family-marker-hollow"></span><div class="source-rollup-name"><b title="{name} / {}">{name}</b><i aria-hidden="true"></i></div><strong>{}</strong><small>{:02}</small></div>"#,
                t.style.s("color"),
                esc(t.style.s("label")),
                number(t.records),
                t.orgs
            )?;
        }
        let registry = self
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| e.row(i == 0))
            .collect();
        let mut html = Desktop {
            plots: plots::render(self, parallels)?,
            orgs: number(self.entries.len()),
            records: number(total),
            types: number(self.type_count),
            rollup,
            registry,
            inspector: self.entries[0].inspector(),
        }
        .render()?;
        for e in &self.entries {
            write!(
                html,
                r#"<template id="source-{}">{}</template>"#,
                e.id(),
                e.inspector()
            )?;
        }
        Ok(html)
    }
    fn mobile(&self) -> Result<String> {
        let max = self.families[0].records;
        let top = &self.entries[0];
        let mut bars = String::new();
        let mut lists: [String; 3] = Default::default();
        for (i, rows) in [&self.families, &self.types].iter().enumerate() {
            for t in rows.iter() {
                let share = t.records as f64 / max as f64;
                let color = t.style.s("color");
                let prefix = if i == 0 {
                    write!(
                        bars,
                        r#"<div><span>{}</span><i aria-hidden="true" style="--public:{:.3}%;--family:{}"></i><b>{}</b><b>{}</b></div>"#,
                        esc(&t.title),
                        share * 100.,
                        esc(color),
                        number(t.records),
                        t.orgs
                    )?;
                    String::new()
                } else {
                    format!("{} · ", esc(t.style.s("label")))
                };
                write!(
                    lists[i],
                    r#"<div class="source-rollup-row"><i style="--source-color:{color}"></i><span><b>{}</b><small>{prefix}{} source entries</small></span><strong>{}</strong></div>"#,
                    esc(&t.title),
                    t.orgs,
                    number(t.records)
                )?;
            }
        }
        for e in &self.entries {
            write!(
                lists[2],
                r#"<details class="phone-entry"><summary><span>{}</span><b>{}</b></summary>{}<button type="button" data-inspect="{}">Compare this source ↑</button></details>"#,
                esc(e.name()),
                number(e.rows.len()),
                e.inspector(),
                e.id()
            )?;
        }
        Ok(Mobile {
            entries: number(self.entries.len()),
            records: number(self.entries.iter().map(|e| e.rows.len()).sum::<usize>()),
            largest: number(top.rows.len()),
            top: top.name(),
            bars,
            details: format!(
                "{} families · {} types",
                self.families.len(),
                self.type_count
            ),
            lists,
        }
        .render()?)
    }
}

#[derive(Template)]
#[template(path = "source.html")]
struct Desktop {
    plots: String,
    rollup: String,
    registry: String,
    inspector: String,
    orgs: String,
    records: String,
    types: String,
}
#[derive(Template)]
#[template(path = "source-mobile.html")]
struct Mobile<'a> {
    entries: String,
    records: String,
    largest: String,
    top: &'a str,
    bars: String,
    details: String,
    lists: [String; 3],
}

fn meter(values: &[usize], height: usize) -> String {
    let peak = values.iter().copied().max().unwrap_or(1).max(1) as f64;
    let colors = [
        "analysis-sky",
        "analysis-lime",
        "analysis-coral",
        "analysis-violet",
        "lime",
    ];
    let mut html = String::from(r#"<div class="mobile-dot-meter" role="img">"#);
    for (i, &v) in values.iter().enumerate() {
        let lit = if v > 0 {
            ((v as f64 / peak * height as f64).round() as usize).max(1)
        } else {
            0
        };
        html.push_str(r#"<div class="mobile-dot-meter-col"><div class="mobile-dot-meter-dots" aria-hidden="true">"#);
        for row in 0..height {
            if height - row <= lit {
                write!(
                    html,
                    r#"<em class="is-lit" style="--dot-meter-color:var(--m-{})"></em>"#,
                    colors[i % colors.len()]
                )
                .unwrap();
            } else {
                html.push_str("<em></em>");
            }
        }
        html.push_str("</div></div>");
    }
    html.push_str("</div>");
    html
}

#[derive(Template)]
#[template(path = "about.html")]
struct About<'a> {
    records: String,
    mapped: String,
    indexed: String,
    dated: String,
    undated: String,
    mapped_dated: String,
    mapped_undated: String,
    orgs: String,
    types: String,
    span: String,
    figures: String,
    periods: usize,
    regions: usize,
    citations: &'a str,
    version: &'a str,
    date: &'a str,
    register: String,
    rows: String,
    meter: String,
    bars: String,
    timeline: String,
}
fn about(c: &Catalog, r: &Register) -> Result<String> {
    let d = c.d;
    let date = &d.generated_at[..10];
    let cites = citation(date);
    let citations = cites
        .split_once(r#"class="citation-samples citation-samples-compact">"#)
        .unwrap()
        .1
        .split_once("</div></section>")
        .unwrap()
        .0;
    let summary = &d.summary;
    let cell_count = (d.map_flags.len() as f64 / d.records.len() as f64 * 10.).round() as usize;
    let register = (0..10)
        .map(|i| {
            if i < cell_count {
                r#"<em class="is-active"></em>"#
            } else {
                "<em></em>"
            }
        })
        .collect();
    let labels = [
        ("cryptid_style_apeman", "Encounter accounts"),
        ("apparition_account", "Apparition records"),
        ("ghost_legend", "Ghost legends"),
        ("local_legend", "Local legends"),
        ("traditional_narrative", "Traditional narratives"),
        ("spirit_person_narrative", "Spirit-person narratives"),
        ("retelling_or_adaptation", "Retellings"),
    ];
    let mut values: Vec<_> = labels
        .iter()
        .map(|&(k, label)| (summary["ontology_counts"].n(k), label))
        .filter(|v| v.0 > 0)
        .collect();
    values.sort_by_key(|v| std::cmp::Reverse(v.0));
    let mut rows = String::new();
    for (i, (v, label)) in values.iter().take(6).enumerate() {
        write!(
            rows,
            r#"<article><span>{:02}</span><b>{label}</b><strong>{}</strong><i aria-hidden="true" class="about-typology-bar" style="--share:{:.3}"></i></article>"#,
            i + 1,
            number(v),
            ratio(*v, values[0].0)
        )?;
    }
    let periods: Vec<_> = d
        .date_bands
        .iter()
        .filter(|p| p.s("id") != "undated")
        .collect();
    let peak = periods
        .iter()
        .map(|d| d.n("record_count"))
        .max()
        .unwrap_or(1);
    let bars = periods
        .iter()
        .map(|p| {
            format!(
                r#"<em style="--about-period-share:{}"></em>"#,
                ratio(p.n("record_count"), peak)
            )
        })
        .collect();
    let orgs: Vec<_> = r.families.iter().map(|row| row.orgs).collect();
    let mapped_undated = d
        .records
        .iter()
        .filter(|r| r.mapped() && r.year().is_none())
        .count();
    let mut timeline = String::new();
    for period in &periods {
        let count = period.n("record_count");
        write!(
            timeline,
            r#"<div><b>{}</b><i style="--size:{:.2}%"></i><span>{}</span></div>"#,
            number(count),
            ratio(count, peak) * 100.,
            esc(period.s("label"))
        )?;
    }
    Ok(About {
        timeline,
        records: number(d.records.len()),
        mapped: number(d.map_flags.len()),
        indexed: number(c.figures.iter().map(|f| f.rows.len()).sum::<usize>()),
        dated: number(summary.n("dated_record_count")),
        undated: number(summary.n("undated_record_count")),
        mapped_dated: number(d.map_flags.len() - mapped_undated),
        mapped_undated: number(mapped_undated),
        orgs: number(r.entries.len()),
        types: number(r.type_count),
        span: format!(
            "{}-{}",
            summary.n("earliest_year"),
            summary.n("latest_year")
        ),
        figures: number(c.figures.iter().filter(|v| !v.rows.is_empty()).count()),
        periods: periods.len(),
        regions: c.places.len(),
        citations,
        version: &d.schema_version,
        date,
        register,
        rows,
        meter: meter(&orgs, 5),
        bars,
    }
    .render()?)
}

pub fn publish(b: &Bundle, parallels: &str) -> Result<()> {
    let r = Register::new(b.catalog);
    let total = b.catalog.d.records.len();
    anyhow::ensure!(
        r.families.iter().map(|f| f.records).sum::<usize>() == total,
        "source with missing or duplicate id"
    );
    let page = terminal("source", &r.desktop(total, parallels)?, &r.mobile()?)?;
    b.primary("/source", "Source Register", &page)?;
    b.page(
        "/about",
        "About AusFigures",
        DESCRIPTION,
        &about(b.catalog, &r)?,
    )
}
