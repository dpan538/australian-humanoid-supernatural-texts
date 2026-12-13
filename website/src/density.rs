//! Density has a distinct scope: all accepted rows, with aliases grouped before
//! ranking. Both plots sample observed years only, just like the original chart.
use crate::{
    catalog::{Catalog, FAMILY_STYLE, NAMES, family, profile},
    data::Fields,
    html::*,
    release::annual,
    similarity::Studies,
};
use anyhow::Result;
use askama::Template;
use serde_json::Value as V;
use std::{collections::BTreeMap as Map, fmt::Write};

mod comparisons;

#[derive(Template)]
#[template(path = "density.html")]
struct Desktop {
    summary: String,
    bands: String,
    metrics: String,
    figures: String,
    charts: String,
}
#[derive(Template)]
#[template(path = "density-mobile.html")]
struct Mobile {
    total: String,
    mapped: String,
    dated: String,
    start: i64,
    end: i64,
    peak: i64,
    peak_year: i64,
    peak_x: f64,
    peak_percent: f64,
    points: String,
    volumes: String,
    cards: String,
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}...", s.chars().take(n - 3).collect::<String>())
    } else {
        s.to_owned()
    }
}
fn quantile(values: &[i64], q: f64) -> f64 {
    if values.is_empty() {
        return 0.;
    }
    let pos = (values.len() - 1) as f64 * q;
    let i = pos.floor() as usize;
    let a = values[i];
    let b = values.get(i + 1).copied().unwrap_or(a);
    a as f64 + (pos - i as f64) * (b - a) as f64
}
fn peak<'a>(rows: &'a [V], col: &str) -> &'a V {
    rows.iter().rev().max_by_key(|x| x.n(col)).unwrap()
}
fn ticks(low: i64, high: i64) -> [i64; 5] {
    std::array::from_fn(|i| low + ((high - low) as f64 * i as f64 / 4.).round() as i64)
}

#[derive(Default)]
pub struct Row {
    pub label: String,
    pub value: i64,
    pub mapped: i64,
    pub bands: Map<String, i64>,
    pub slug: String,
}
impl Row {
    fn add(&mut self, r: &V) {
        self.value += 1;
        self.mapped += i64::from(r.mapped());
        *self.bands.entry(r.s("date_band").to_string()).or_default() += 1;
    }
}
pub fn breakdown(c: &Catalog) -> [Vec<Row>; 3] {
    let mut figures = Map::<String, Row>::new();
    let mut sources = Map::<String, Row>::new();
    let mut regions = Map::<String, Row>::new();
    let mut aliases = Map::new();
    for r in &c.d.records {
        let p = aliases
            .entry(r.label())
            .or_insert_with(|| profile(r.label()));
        let slug = p.s("slug");
        figures
            .entry(slug.into())
            .or_insert_with(|| Row {
                label: p.s("label").into(),
                slug: slug.into(),
                ..Default::default()
            })
            .add(r);
        let source = family(r.s("source_type"));
        sources
            .entry(source.into())
            .or_insert_with(|| Row {
                label: FAMILY_STYLE[source].s("label").into(),
                slug: source.into(),
                ..Default::default()
            })
            .add(r);
        let region = r.s("state_territory");
        regions
            .entry(region.into())
            .or_insert_with(|| Row {
                label: NAMES[region].as_str().unwrap_or("Unspecified").into(),
                slug: region.into(),
                ..Default::default()
            })
            .add(r);
    }
    [figures, sources, regions].map(|g| {
        let mut rows: Vec<_> = g.into_values().collect();
        rows.sort_by_cached_key(|r| (std::cmp::Reverse(r.value), r.label.to_lowercase()));
        rows
    })
}
const TITLES: [(&str, &str); 6] = [
    ("ANNUAL TREND", "Dated public records by year"),
    (
        "PERIOD DISTRIBUTION",
        "Per-year record counts inside each band",
    ),
    ("FIGURE FREQUENCY", "Circle area shows record count"),
    (
        "SOURCE COMPOSITION",
        "Share of each collection by source family",
    ),
    (
        "REGIONAL CONCENTRATION",
        "Record volume by state or territory",
    ),
    ("CROSS-ANALYSIS", "Compare language, sources and periods"),
];
fn plot_svg(i: usize, kind: &str, height: usize, title: &str, desc: &str, body: &str) -> String {
    let legend = if i == 0 {
        r#"<div class="density-chart-legend"><span><i class="legend-public"></i> public records</span><span><i class="legend-mapped"></i> mapped records</span></div>"#
    } else {
        ""
    };
    format!(
        r#"<svg aria-labelledby="title-{i}" aria-describedby="desc-{i}" class="density-{kind}-chart" role="img" viewBox="0 0 1500 {height}"><title id="title-{i}">{}</title><desc id="desc-{i}">{}</desc>{body}</svg>{legend}"#,
        esc(title),
        esc(desc)
    )
}
fn panel(i: usize, content: &str) -> String {
    let (heading, sub) = TITLES[i];
    let main = if i > 1 { " density-comparison" } else { "" };
    let hidden = if i == 0 { "" } else { " hidden" };
    format!(
        r#"<article id="chart-{i}" role="tabpanel" aria-label="{heading}" class="density-chart-card{main}"{hidden}><header><span>{heading}</span><b>{sub}</b></header>{content}</article>"#
    )
}

fn line(series: &[V]) -> Result<String> {
    let (start, end) = (series[0].n("year"), series.last().unwrap().n("year"));
    let p = peak(series, "recorded");
    let m = peak(series, "mapped");
    let max = p.n("recorded");
    let x = |y| 60. + ratio(y - start, end - start) * 1404.;
    let y = |v| 202. - ratio(v, max) * 184.;
    let mut body = String::new();
    for tick in ticks(0, max) {
        let a = y(tick);
        write!(
            body,
            r#"<g><line class="density-chart-grid" x1="60" x2="1464" y1="{a}" y2="{a}"></line><text class="density-chart-axis" x="50" y="{}" text-anchor="end">{tick}</text></g>"#,
            a + 4.
        )?;
    }
    for tick in ticks(start, end) {
        let a = x(tick);
        write!(
            body,
            r#"<g><line class="density-chart-tick" x1="{a}" x2="{a}" y1="202" y2="208"></line><text class="density-chart-axis" x="{a}" y="224" text-anchor="middle">{tick}</text></g>"#
        )?;
    }
    body.push_str(r#"<line class="density-chart-axis-line" x1="60" x2="1464" y1="202" y2="202"></line><line class="density-chart-axis-line" x1="60" x2="60" y1="18" y2="202"></line>"#);
    for (key, k) in [("recorded", "public"), ("mapped", "mapped")] {
        let pts = series
            .iter()
            .map(|a| format!("{},{}", x(a.n("year")), y(a.n(key))))
            .collect::<Vec<_>>()
            .join(" ");
        write!(
            body,
            r#"<polyline class="density-line-{k} density-chart-path" points="{pts}" fill="none"></polyline>"#
        )?;
    }
    let desc = format!(
        "Dated public records from {start} to {end}. Public records peak at {max} in {}. Mapped records peak at {} in {}.",
        p.n("year"),
        m.n("mapped"),
        m.n("year")
    );
    Ok(panel(
        0,
        &plot_svg(
            0,
            "line",
            240,
            "Annual public and mapped record trend line chart",
            &desc,
            &body,
        ),
    ))
}
fn grid(max: i64, height: usize) -> Result<String> {
    let (left, width, top, bottom) = (156., 1284., 14, 34);
    let mut out = String::new();
    for tick in ticks(0, max) {
        let x = left + ratio(tick, max) * width;
        write!(
            out,
            r#"<g><line class="density-chart-grid" x1="{x}" x2="{x}" y1="{top}" y2="{}"></line><text class="density-chart-axis" x="{x}" y="{}" text-anchor="middle">{tick}</text></g>"#,
            height - bottom,
            height - 12
        )?;
    }
    Ok(out)
}
fn boxes(series: &[V], periods: &[V]) -> Result<String> {
    let height = 56 + periods.len() * 30;
    let max = peak(series, "recorded").n("recorded");
    let x = |n: f64| 156. + n / (max.max(1) as f64) * 1284.;
    let mut body = grid(max, height)?;
    for (i, b) in periods.iter().enumerate() {
        let mut counts: Vec<_> = series
            .iter()
            .filter(|s| (b.n("start")..=b.n("end")).contains(&s.n("year")))
            .map(|s| s.n("recorded"))
            .collect();
        counts.sort_unstable();
        let [min, lo, med, hi, max] = [0., 0.25, 0.5, 0.75, 1.].map(|q| x(quantile(&counts, q)));
        let y = 37 + i * 30;
        write!(
            body,
            r#"<g><text class="density-box-label" x="142" y="{}" text-anchor="end">{}</text><line class="density-box-whisker" x1="{min}" x2="{max}" y1="{y}" y2="{y}"></line>"#,
            y + 5,
            b.s("label")
        )?;
        for a in [min, max] {
            write!(
                body,
                r#"<line class="density-box-cap" x1="{a}" x2="{a}" y1="{}" y2="{}"></line>"#,
                y - 8,
                y + 8
            )?;
        }
        write!(
            body,
            r#"<rect class="density-box-rect density-box" x="{lo}" y="{}" width="{}" height="20"></rect><line class="density-box-median" x1="{med}" x2="{med}" y1="{}" y2="{}"></line><text class="density-box-count" x="1440" y="{}" text-anchor="end">{}</text></g>"#,
            y - 10,
            (hi - lo).max(2.),
            y - 12,
            y + 12,
            y + 5,
            number(b.n("record_count"))
        )?;
    }
    let high = peak(periods, "record_count");
    Ok(panel(
        1,
        &plot_svg(
            1,
            "box",
            height,
            "Period distribution box plot",
            &format!(
                "Annual records grouped by archive period. The largest band is {} with {} records.",
                high.s("label"),
                number(high.n("record_count"))
            ),
            &body,
        ),
    ))
}

fn heatmap(periods: &[V], figures: &[Row]) -> Result<String> {
    let mut body = String::new();
    let mut max = 0;
    let mut top = String::new();
    for (j, p) in periods.iter().enumerate() {
        write!(
            body,
            r#"<text class="density-chart-axis" x="{}" y="24" text-anchor="middle">{}</text>"#,
            315 + 190 * j,
            p.s("label")
        )?;
        for f in figures {
            let v = f.bands.get(p.s("id")).copied().unwrap_or(0);
            if v > max {
                max = v;
                top = format!("{} in {} with {} records", f.label, p.s("label"), number(v));
            }
        }
    }
    for (i, row) in figures.iter().enumerate() {
        let y = 42 + i * 26;
        write!(
            body,
            r#"<g><text class="density-box-label" x="206" y="{}" text-anchor="end">{}</text>"#,
            y + 19,
            esc(&truncate(&row.label, 20))
        )?;
        for (j, p) in periods.iter().enumerate() {
            let v = row.bands.get(p.s("id")).copied().unwrap_or(0);
            write!(
                body,
                r#"<g><rect class="density-heatmap-cell density-box" x="{}" y="{}" width="180" height="18" style="--cell-opacity:{}"><title>{}, {}: {} records</title></rect>"#,
                225 + j * 190,
                y + 3,
                0.14 + ratio(v, max) * 0.78,
                esc(&row.label),
                p.s("label"),
                number(v)
            )?;
            if v > 0 {
                write!(
                    body,
                    r#"<text class="density-heatmap-value" x="{}" y="{}" text-anchor="middle">{}</text>"#,
                    315 + j * 190,
                    y + 17,
                    number(v)
                )?;
            }
            body.push_str("</g>");
        }
        write!(
            body,
            r#"<text class="density-box-count" x="1438" y="{}" text-anchor="end">{}</text></g>"#,
            y + 19,
            number(row.value)
        )?;
    }
    Ok(plot_svg(
        5,
        "heatmap",
        64 + 26 * figures.len(),
        "Figure by period heatmap",
        &format!("Top figures across periods. The strongest cell is {top}."),
        &body,
    ))
}

pub fn render(c: &Catalog, studies: &Studies) -> Result<String> {
    let topics = &studies.topics;
    let d = c.d;
    let all = &d.date_bands;
    let periods = &all[..all.len() - 1];
    let series: Vec<_> = annual(d)
        .into_iter()
        .filter(|r| r.n("recorded") > 0)
        .collect();
    let [figures, sources, regions] = breakdown(c);
    let charts = [
        line(&series)?,
        boxes(&series, periods)?,
        panel(2, &comparisons::discs(&figures[..figures.len().min(32)])?),
        panel(3, &comparisons::rings(&sources)?),
        panel(4, &comparisons::regions(&regions)?),
        panel(
            5,
            &comparisons::cross(c, studies, &sources, &heatmap(periods, &figures[..7])?)?,
        ),
    ]
    .join("");
    let total = d.summary.n("record_count");
    let mapped = d.summary.n("mapped_record_count");
    let dated = d.summary.n("dated_record_count");
    let queries = periods
        .iter()
        .map(|b| b.n("planned_query_count"))
        .sum::<i64>();
    let start = d.summary.n("earliest_year");
    let end = d.summary.n("latest_year");
    let p = peak(&series, "recorded");
    let peak_year = p.n("year");
    let peak = p.n("recorded");
    let peak_position = ratio(peak_year - start, end - start);
    let points = series
        .iter()
        .map(|r| {
            format!(
                "{:.1},{:.1}",
                ratio(r.n("year") - start, end - start) * 316. + 12.,
                136. - ratio(r.n("recorded"), peak) * 122.
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let mut cards = String::new();
    let mut bands = String::new();
    let mut volumes = String::new();
    let mut ranks: Vec<_> = all.iter().collect();
    ranks.sort_by_key(|b| std::cmp::Reverse(b.n("record_count")));
    let maximum = ranks[0].n("record_count");
    for (idx, b) in all.iter().enumerate() {
        let id = b.s("id");
        let label = b.s("label");
        let name = b.first(&["short_label", "label"], "");
        let n = b.n("record_count");
        let m = b.n("mapped_count");
        let q = b.n("planned_query_count");
        let count = number(n);
        let pts = number(m);
        let leads = number(q);
        let share = (ratio(m, n) * 100.).round();
        let rank = ranks.iter().position(|p| p.s("id") == id).unwrap() + 1;
        let period = if id == "undated" { "Undated" } else { label };
        write!(
            volumes,
            r#"<div><span>{}</span><i aria-hidden="true" style="--public:{:.3}%;--mapped:{:.3}%"></i><b>{count}</b><b>{pts}</b></div>"#,
            esc(period),
            ratio(n, maximum) * 100.,
            ratio(m, maximum) * 100.
        )?;
        {
            let content = format!(
                r#"<dl class="mobile-card-stats"><div><dt>MAPPED</dt><dd>{pts} / {share}%</dd></div><div><dt>CORPUS SHARE</dt><dd>{}</dd></div><div><dt>VOLUME RANK</dt><dd>#{rank} / {}</dd></div><div><dt>SEARCH LEADS</dt><dd>{leads}</dd></div></dl>"#,
                percent(n, total),
                all.len()
            );
            cards.push_str(&card(
                &format!("density-{id}"),
                "density-band",
                TONES[idx % 6],
                &format!("ARCHIVE PERIOD {:02}", idx + 1),
                name,
                &format!("{count} records"),
                &content,
            ));
        }
        if id == "undated" {
            continue;
        }
        let sample = d
            .records
            .iter()
            .find(|r| r.s("date_band") == id && r.page());
        let attrs=sample.map(|r|format!(r#"class="density-band clickable-record" data-record-id="{}" role="button" tabindex="0" aria-label="Open sample record for {label}""#,r.id())).unwrap_or_else(||"class=\"density-band\"".to_owned());
        let rw = ratio(n, dated) * 100.;
        let qw = ratio(q, queries) * 100.;
        write!(
            bands,
            r#"<section {attrs}><div class="band-meta"><span>{label}</span><b>{count}</b><small>{pts} mapped / {share}%</small></div><div class="density-band-bars" aria-hidden="true"><i class="density-bar-fill" style="--bar-width:{}%" title="{label}: {count} public records · {}% of dated records"></i><em class="density-bar-fill" style="--bar-width:{}%" title="{label}: {leads} planned queries · {}% of planned queries"></em></div><dl class="density-band-stats"><div><dt>Public records</dt><dd>{count}</dd></div><div><dt>Planned queries</dt><dd>{leads}</dd></div></dl><span class="density-band-action">OPEN SAMPLE</span></section>"#,
            rw.max(2.),
            rw.round(),
            qw.max(2.),
            qw.round()
        )?;
    }
    let mut metrics = String::new();
    let locations = d.summary.n("location_count");
    let mut values = [
        ("map_flags", mapped),
        ("broad_or_review", total - mapped),
        ("undated_records", total - dated),
        ("locations_total", locations),
    ];
    values.sort_by_key(|v| std::cmp::Reverse(v.1));
    for (key, n) in values {
        let label = match key {
            "map_flags" => "Mapped records",
            "broad_or_review" => "Broad or in review",
            "undated_records" => "Undated records",
            _ => "Locations",
        };
        write!(
            metrics,
            r#"<div class="density-metric-row"><span class="terminal-title">{key}</span><span class="paper-only">{label}</span><i style="--metric-width:{}%"></i><b>{n}</b></div>"#,
            (ratio(n, values[0].1) * 100.).max(8.)
        )?;
    }
    let mut rail = String::new();
    for (i, row) in figures.iter().take(8).enumerate() {
        write!(
            rail,
            r#"<button class="rail-mark{}" data-figure="{}" type="button"><b>{}</b><span>{}</span></button>"#,
            if i % 3 == 0 { " strong" } else { "" },
            esc(&row.slug),
            esc(&truncate(&row.label, 18)),
            number(row.value)
        )?;
    }
    let total = number(total);
    let mapped = number(mapped);
    let summary = format!("{start}-{end} / {total} PUBLIC RECORDS / {mapped} MAPPED");
    let desktop = Desktop {
        summary,
        bands,
        metrics,
        figures: rail,
        charts,
    }
    .render()?;
    let mobile = Mobile {
        total,
        mapped,
        dated: number(dated),
        start,
        end,
        peak,
        peak_year,
        peak_x: peak_position * 316. + 12.,
        peak_percent: peak_position * 100.,
        points,
        volumes,
        cards,
    }
    .render()?;
    let mut body = terminal("density", "AusFigures density explorer", &desktop, &mobile)?;
    body.push_str(concat!(
        "<script>",
        include_str!("../templates/density-reader.js"),
        "</script>"
    ));
    if !topics.is_empty() {
        write!(
            body,
            r#"<dialog class="topic-dialog" aria-label="Narrative clusters"><form method="dialog"><button aria-label="Close narrative clusters">Close ×</button></form>{topics}</dialog>"#
        )?;
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolation_for_box_only() {
        assert_eq!(quantile(&[1, 2, 9, 10], 0.25), 1.75);
        assert_eq!(ticks(1825, 2026), [1825, 1875, 1926, 1976, 2026]);
    }
}
