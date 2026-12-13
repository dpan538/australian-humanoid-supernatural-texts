//! SVG, chart scales and accessible tables for large and sparse dictionary entries.
use crate::{
    catalog::record_url,
    data::Fields,
    dictionary::{Count, Stats, place, quantity},
    html::*,
    publication::ARROW,
};
use anyhow::Result;
use askama::Template;
use std::fmt::Write;

fn panel(class: &str, heading: &str, note: &str, body: &str) -> String {
    format!(
        r#"<section class="figure-dictionary-viz-card figure-dictionary-{class}"><header class="figure-dictionary-viz-header"><h2>{heading}</h2><span>{note}</span></header>{body}</section>"#
    )
}
fn cells(total: usize, filled: usize, class: &str) -> String {
    let n = filled.min(total);
    format!(r#"<i class="{class}"></i>"#).repeat(n) + &"<i></i>".repeat(total - n)
}
fn pc(n: usize, total: usize) -> f64 {
    n as f64 / total.max(1) as f64 * 100.
}
fn share(s: &Stats) -> String {
    let count = number(s.n());
    let part = s.share;
    if part < 1. {
        let threshold = s.total.div_ceil(100).max(1);
        panel(
            "archive-signal",
            "ARCHIVE SIGNAL",
            "one dot per record / 1% threshold",
            &format!(
                r#"<div class="figure-dictionary-threshold-waffle"><div class="figure-dictionary-threshold-dots" role="img" aria-label="{count} active record dots out of a one-percent threshold of {threshold}">{}</div><div><strong>{count}</strong><span>OF {threshold} RECORDS</span><small>Each filled point is one accepted public record.</small></div></div><footer><strong>{:.1}%</strong><span>of the 1% archive threshold</span><b>1% = {threshold} records</b></footer><small>Scale describes archive representation, not real-world prevalence.</small>"#,
                cells(threshold, s.n(), "is-active"),
                pc(s.n(), threshold).min(100.)
            ),
        )
    } else {
        let filled = (part / 100. * 28.).round().max(1.) as usize;
        panel(
            "share-card",
            "CORPUS PRESENCE",
            "record share",
            &format!(
                r#"<div class="figure-dictionary-share-value"><strong>{part:.2}%</strong><span>{count} / {}</span></div><div class="figure-dictionary-segment-meter" aria-label="{part:.2} percent">{}</div><small>Archive frequency, not a prevalence estimate.</small>"#,
                number(s.total),
                cells(28, filled, "is-active")
            ),
        )
    }
}
fn timeline(s: &Stats) -> Result<String> {
    let rows = &s.decades;
    let peak = rows.iter().map(|r| r.n).max().unwrap_or(1);
    if rows.len() < 3 {
        let mut content = String::new();
        if rows.is_empty() {
            write!(
                content,
                r#"<p class="figure-dictionary-viz-empty">{} undated {}.</p>"#,
                number(s.n()),
                if s.n() == 1 { "record" } else { "records" }
            )?;
        } else {
            let text = if sum(rows) == 1 {
                "dated record in one coded decade"
            } else if rows.len() == 1 {
                "records concentrated in one coded decade"
            } else {
                "records distributed across 2 coded decades"
            };
            write!(
                content,
                r#"<div class="figure-dictionary-cluster-summary"><strong>{}</strong><span>{text}</span></div><ol aria-label="Document count by coded decade">"#,
                number(sum(rows))
            )?;
            for t in rows {
                let name = &t.label;
                let n = number(t.n);
                write!(
                    content,
                    r#"<li><span>{name}</span><div title="{name}: {n} records">{}</div><b>{n}</b></li>"#,
                    "<i></i>".repeat(t.n)
                )?;
            }
            content.push_str("</ol><small>Individual points retain small-sample scale; they do not imply a continuous trend.</small>");
        }
        return Ok(panel(
            "document-clusters",
            "DOCUMENT CLUSTERS",
            "one point per record",
            &content,
        ));
    }
    if s.n() >= 12 {
        let mut bars = String::from(
            r#"<div class="figure-dictionary-timeline-bars" aria-label="Occurrence count by decade">"#,
        );
        for row in rows {
            write!(
                bars,
                r#"<i title="{}: {} records" style="--figure-bar-height:{}%"></i>"#,
                row.label,
                number(row.n),
                pc(row.n, peak).max(7.)
            )?;
        }
        write!(
            bars,
            r#"</div><div class="figure-dictionary-timeline-axis"><span>{}</span><b>PEAK {}</b><span>{}</span></div>"#,
            rows[0].label,
            number(peak),
            rows.last().unwrap().label
        )?;
        return Ok(panel(
            "timeline-card",
            "OCCURRENCE TIMELINE",
            "records by decade",
            &bars,
        ));
    }
    let mut points = Vec::new();
    let mut content = String::new();
    for (i, row) in rows.iter().enumerate() {
        let x = 26. + i as f64 / (rows.len() - 1) as f64 * 368.;
        let y = 142. - row.n as f64 / peak as f64 * 94.;
        points.push(format!("{x},{y}"));
        write!(
            content,
            r#"<g><line class="is-guide" x1="{x}" x2="{x}" y1="{y}" y2="142"></line><circle cx="{x}" cy="{y}" r="5"></circle><text class="is-count" x="{x}" y="{}">{}</text><text class="is-label" x="{x}" y="164">{}</text></g>"#,
            y - 12.,
            number(row.n),
            row.label
        )?;
    }
    let pts = points.join(" ");
    Ok(panel(
        "sparse-timeline",
        "SPARSE TEMPORAL TRACE",
        "exact dated counts",
        &format!(
            r#"<svg viewBox="0 0 420 180" role="img" aria-label="Sparse dated record trace"><line class="is-baseline" x1="26" x2="394" y1="142" y2="142"></line><polygon points="26,142 {pts} 394,142"></polygon><polyline points="{pts}"></polyline>{content}</svg><small>Each vertex is an observed decade count; the filled field only joins coded observations.</small>"#
        ),
    ))
}
fn sum(rows: &[Count]) -> usize {
    rows.iter().map(|r| r.n).sum()
}
fn apportion(rows: &[Count], total: usize) -> Vec<usize> {
    let mut cells = vec![0; rows.len()];
    if total == 0 {
        return cells;
    }
    let mut remainders = Vec::new();
    for (i, r) in rows.iter().enumerate() {
        let precise = pc(r.n, total);
        cells[i] = precise.floor() as usize;
        remainders.push((i, precise.fract()));
    }
    remainders.sort_by(|a, b| b.1.total_cmp(&a.1));
    let remaining = 100 - cells.iter().sum::<usize>();
    for &(i, _) in remainders.iter().take(remaining) {
        cells[i] += 1;
    }
    cells
}
fn major(s: &Stats, topics: &str) -> Result<String> {
    let total = sum(&s.regions);
    let mut sources = String::new();
    let mut grid = String::new();
    let mut list = String::new();
    let coded = number(total);
    let counts = apportion(&s.regions, total);
    for (i, r) in s.regions.iter().enumerate() {
        let name = esc(&r.label);
        let k = i + 1;
        grid += &format!(r#"<i aria-hidden="true" class="is-region-{k}" title="{name}"></i>"#)
            .repeat(counts[i]);
        write!(
            list,
            r#"<li><span>{k:02}</span><strong>{name}</strong><b>{}</b><small>{:.1}%</small></li>"#,
            number(r.n),
            pc(r.n, total)
        )?;
    }
    let region = if total > 0 {
        format!(
            r#"<div class="figure-dictionary-region-field-body"><div class="figure-dictionary-region-plot"><div class="figure-dictionary-region-waffle" aria-label="Regional composition of {coded} coded records. Each cell represents one percent of the region-coded subset." role="img">{grid}</div><p><strong>{:.1}%</strong><span>of this figure's records include a coded region</span></p></div><ol>{list}</ol><small class="figure-dictionary-region-note">One cell equals 1% of the region-coded subset; exact record counts remain listed at right.</small></div>"#,
            pc(total, s.n())
        )
    } else {
        r#"<p class="figure-dictionary-viz-empty">No coded regional distribution.</p>"#.into()
    };
    let region = panel(
        "region-field",
        "REGIONAL FIELD",
        &format!("{coded} region-coded records"),
        &region,
    );
    let region = if topics.is_empty() {
        region
    } else {
        format!(
            r#"<div class="figure-reading">{topics}<details class="region-backup"><summary>Regional counts · {coded} coded</summary>{region}</details></div>"#
        )
    };
    let peak = s.publishers.first().map_or(0, |p| p.n);
    write!(
        sources,
        r#"<div class="figure-dictionary-source-summary"><strong>{:.1}%</strong><span>held by the leading source</span></div><ol>"#,
        pc(peak, s.n())
    )?;
    for (i, r) in s.publishers.iter().take(5).enumerate() {
        write!(
            sources,
            r#"<li><span>{:02}</span><div><strong>{}</strong><i><b style="--figure-source-width:{}%"></b></i></div><b>{}</b></li>"#,
            i + 1,
            esc(&r.label),
            pc(r.n, peak).max(3.),
            number(r.n)
        )?;
    }
    sources.push_str("</ol>");
    let source = panel(
        "source-concentration",
        "SOURCE CONCENTRATION",
        &quantity(s.sources, "source entry", "source entries"),
        &sources,
    );
    Ok(format!(
        r#"<div class="figure-dictionary-secondary-visuals" aria-label="{} secondary archive statistics">{region}{source}</div>"#,
        esc(s.f.name())
    ))
}

#[derive(Template)]
#[template(path = "figure-rare.html")]
struct Rare<'a> {
    name: &'a str,
    plots: [String; 2],
    lists: [String; 2],
    metrics: [usize; 3],
    coverage: String,
    caption: String,
}
fn offsets(n: usize) -> Vec<(i32, i32)> {
    let extent = ((n as f64).sqrt().ceil() as i32).max(2);
    let mut all = vec![];
    for y in -extent..=extent {
        for x in -extent..=extent {
            if x != 0 || y != 0 {
                all.push((x, y));
            }
        }
    }
    all.sort_by_key(|&(x, y)| (x * x + y * y, y, x));
    all.truncate(n);
    all
}
fn minor(s: &Stats) -> Result<String> {
    let mut plots: [String; 2] = Default::default();
    let mut lists: [String; 2] = Default::default();
    for (i, rows) in [&s.publishers, &s.narratives].into_iter().enumerate() {
        let total = sum(rows);
        let mut compact: Vec<_> = rows.iter().map(|r| (r.label.as_str(), r.n)).collect();
        if rows.len() > 4 {
            compact.truncate(3);
            compact.push(("Other coded rows", sum(&rows[3..])));
        }
        let centers: &[(i32, i32)] = match compact.len() {
            1 => &[(180, 105)],
            2 => &[(110, 105), (250, 105)],
            3 => &[(180, 62), (105, 145), (255, 145)],
            _ => &[(105, 62), (255, 62), (105, 145), (255, 145)],
        };
        for (j, &(label, n)) in compact.iter().enumerate() {
            let tone = j + 1;
            let share = n as f64 / total.max(1) as f64;
            let pct = (share * 100.).round() as usize;
            write!(
                lists[i],
                r#"<li><i class="tone-{tone}" aria-hidden="true"></i><strong>{}</strong><b>{}</b><small>{pct}%</small></li>"#,
                esc(label),
                number(n)
            )?;
            let svg = &mut plots[i];
            write!(svg, r#"<g class="tone-{tone}">"#)?;
            if i == 0 {
                let (x, y) = centers[j];
                write!(
                    svg,
                    r#"<line class="is-stem" x1="{x}" x2="{x}" y1="{y}" y2="198"></line>"#
                )?;
                for (idx, (dx, dy)) in offsets(n).iter().enumerate() {
                    write!(
                        svg,
                        r#"<circle class="is-record" cx="{}" cy="{}" r="{}"></circle>"#,
                        x + dx * 17,
                        y + dy * 17,
                        if idx % 5 == 4 { "5" } else { "3.4" }
                    )?;
                }
                write!(
                    svg,
                    r#"<circle class="is-centroid" cx="{x}" cy="{y}" r="{}"></circle><text x="{x}" y="{}">{}</text>"#,
                    7. + (n as f64).sqrt().min(3.),
                    y + 4,
                    number(n)
                )?;
            } else {
                let x = 30. + 300. / compact.len() as f64 * (j as f64 + 0.5);
                let radius = (17. + share.sqrt() * 48.).min(58.);
                let y = 158. - radius;
                write!(
                    svg,
                    r#"<circle cx="{x}" cy="{y}" r="{radius}"></circle><text class="is-index" x="{x}" y="{}">{tone:02}</text><line class="is-stem" x1="{x}" x2="{x}" y1="158" y2="218"></line><text class="is-count" x="{x}" y="181">{}</text><text class="is-share" x="{x}" y="207">{pct}%</text>"#,
                    y + 4.,
                    number(n)
                )?;
            }
            svg.push_str("</g>");
        }
    }
    let mut coverage = String::new();
    for (label, n) in [
        ("DATED", sum(&s.decades)),
        ("REGION CODED", sum(&s.regions)),
        ("MAPPED", s.mapped),
    ] {
        let width = if n == 0 { 0. } else { pc(n, s.n()).max(4.) };
        write!(
            coverage,
            r#"<div><span>{label}</span><i><b style="--figure-completeness-width:{width}%"></b></i><strong>{} / {}</strong></div>"#,
            number(n),
            number(s.n())
        )?;
    }
    Ok(Rare {
        name: s.f.name(),
        plots,
        lists,
        metrics: [s.decades.len(), s.sources, s.regions.len()],
        coverage,
        caption: format!("{} record sample", s.n()),
    }
    .render()?)
}
pub fn desktop(s: &Stats, topics: &str) -> Result<(String, String)> {
    if s.n() == 0 {
        return Ok((
            panel(
                "archive-signal",
                "ARCHIVE SIGNAL",
                "taxonomy only",
                "No search-ready public records.",
            ),
            String::new(),
        ));
    }
    Ok((
        share(s) + &timeline(s)?,
        if s.share < 1. {
            minor(s)?
        } else {
            major(s, topics)?
        },
    ))
}

#[derive(Template)]
#[template(path = "figure-mobile.html")]
struct Mobile<'a> {
    topics: &'a str,
    name: &'a str,
    route: String,
    rank: String,
    count: String,
    summary: &'a str,
    years: &'a str,
    mapped: String,
    sources: String,
    share: String,
    dated: String,
    coverage: String,
    selected: String,
    paths: String,
    ranking: String,
    mapped_share: String,
    first: &'a str,
    peak: &'a str,
    last: &'a str,
    position: f64,
    top: String,
    regions_shown: usize,
    sources_shown: usize,
    portion: f64,
    presence: String,
    dots: String,
    total: String,
    timeline: String,
    matrix: String,
    records: String,
    related: String,
    bars: String,
}

pub fn mobile(s: &Stats, entries: usize, topics: &str) -> Result<String> {
    let n = s.n();
    let decades = &s.decades;
    let mut ranked: Vec<_> = decades.iter().enumerate().collect();
    ranked.sort_by_key(|(_, r)| std::cmp::Reverse(r.n));
    let (idx, peak, maximum) = ranked
        .first()
        .map(|(i, r)| (*i, r.label.as_str(), r.n))
        .unwrap_or((0, "—", 0));
    let mut timeline = String::new();
    for (_, r) in ranked.into_iter().take(5) {
        write!(
            timeline,
            r#"<li><span>{}</span><i><em style="--timeline-ratio:{}"></em></i><b>{}</b></li>"#,
            esc(&r.label),
            r.n as f64 / maximum.max(1) as f64,
            number(r.n)
        )?;
    }
    let regions_shown = s.regions.len().min(5);
    let sources_shown = s.publishers.len().min(5);
    let mut matrix =
        String::from("<header><span>REGIONAL FIELD</span><span>SOURCE REGISTER</span></header>");
    for i in 0..regions_shown.max(sources_shown) {
        matrix.push_str("<div>");
        for rows in [&s.regions, &s.publishers] {
            let (label, value) = rows
                .get(i)
                .map(|r| (esc(&r.label), number(r.n)))
                .unwrap_or_else(|| ("—".into(), "—".into()));
            write!(
                matrix,
                "<span><small>{:02}</small><b>{label}</b><strong>{value}</strong></span>",
                i + 1
            )?;
        }
        matrix.push_str("</div>");
    }
    let mut records = String::new();
    for (i, r) in s.f.rows.iter().take(6).enumerate() {
        let year = r
            .year()
            .map(|y| y.to_string())
            .unwrap_or_else(|| "Undated".into());
        let meta = [&year, r.s("source_name"), place(r.s("state_territory"))]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        write!(
            records,
            r#"<li><a href="{}"><span>{:02}</span><b>{}</b><small>{}</small>{ARROW}</a></li>"#,
            record_url(r),
            i + 1,
            esc(r.s("title")),
            esc(&meta)
        )?;
    }
    let mut bars = String::new();
    let mut related = String::new();
    let max = s
        .related
        .iter()
        .map(|r| r.rows.len())
        .max()
        .unwrap_or_default()
        .max(1);
    for f in &s.related {
        write!(
            related,
            r#"<a href="/figures/{}"><span>{}</span><b>{}</b>{ARROW}</a>"#,
            f.slug(),
            esc(f.name()),
            number(f.rows.len())
        )?;
        write!(
            bars,
            r#"<i style="--preview-progress:{}"></i>"#,
            f.rows.len() as f64 / max as f64
        )?;
    }
    let portion = s.share / 100.;
    Ok(Mobile {
        topics,
        name: s.f.name(),
        route: format!("FIGURES · {}", number(entries)),
        rank: format!("ENTRY {}", s.code()),
        count: number(n),
        summary: &s.summary,
        years: &s.years,
        mapped: number(s.mapped),
        sources: number(s.sources),
        share: format!("{:.2}%", s.share),
        dated: s.date_coverage(),
        coverage: format!(
            "{} · {}",
            quantity(s.regions.len(), "region", "regions"),
            quantity(s.sources, "source", "sources")
        ),
        selected: format!("{} shown", n.min(6)),
        paths: format!("{} paths", s.related.len()),
        ranking: format!("#{}", s.rank),
        mapped_share: s.mapped_share(),
        first: decades.first().map(|r| r.label.as_str()).unwrap_or("—"),
        peak,
        last: decades.last().map(|r| r.label.as_str()).unwrap_or("—"),
        position: if decades.len() < 2 {
            0.5
        } else {
            idx as f64 / (decades.len() - 1) as f64
        },
        top: number(maximum),
        regions_shown,
        sources_shown,
        portion,
        presence: format!("{:.2}", s.share),
        dots: cells(40, (portion * 40.).round() as usize, "is-filled"),
        total: number(s.total),
        timeline,
        matrix,
        records,
        related,
        bars,
    }
    .render()?)
}
