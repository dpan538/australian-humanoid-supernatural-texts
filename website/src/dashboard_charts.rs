//! Record and geographic breakdowns mirror the published dashboard.
use crate::{
    STATES,
    dashboard::{Scope, pc, ratio},
    data::Fields,
    density::truncate,
    dialogs::kind,
    html::{esc, number},
    network::track_name,
};
use anyhow::Result;
use askama::Template;
use serde_json::Value as V;
use std::{cmp::Reverse, collections::BTreeMap as Map, fmt::Write};
const TYPES: [&str; 9] = [
    "Hairy humanoid reports",
    "Spirit-person narratives",
    "Ghost / apparition records",
    "Traditional narratives",
    "Retellings and adaptations",
    "Giant / ogre narratives",
    "Local legends",
    "Encounter accounts",
    "Other typed context",
];
const ROLES: [&str; 5] = [
    "Event location",
    "Apparition location",
    "Legend-associated place",
    "Narrative setting",
    "Rumour circulation place",
];
const PRECISION: [&str; 7] = [
    "Exact site",
    "Road segment",
    "Named feature",
    "Locality",
    "Town / suburb",
    "Broad region",
    "Unmapped",
];

#[derive(Template)]
#[template(path = "dashboard-records.html")]
struct Records<'a> {
    scope: &'a str,
    n: usize,
    share: usize,
    families: usize,
    timeline: String,
    matrix: String,
    bars: String,
    records: String,
}
#[derive(Template)]
#[template(path = "dashboard-geo.html")]
struct Geo<'a> {
    scope: &'a str,
    coverage: String,
    precision: String,
    roles: String,
}

fn group(r: &V) -> &'static str {
    match kind(r) {
        "Ghost / apparition" => TYPES[2],
        "Retellings" => TYPES[4],
        s if TYPES.contains(&s) => s,
        _ => TYPES[8],
    }
}
fn place_role(r: &V) -> &'static str {
    match r.s("map_location_role") {
        "apparition_location" => ROLES[1],
        "legend_associated_place" => ROLES[2],
        "narrative_setting" => ROLES[3],
        "mentioned_place" | "source_visible_place" | "source_visible_place_hint" => ROLES[4],
        _ => ROLES[0],
    }
}
fn category(r: &V) -> usize {
    match r
        .first(&["map_location_type", "location_precision_status"], "")
        .to_ascii_lowercase()
        .as_str()
    {
        "exact_site" => 0,
        "road_segment" => 1,
        "named_feature" => 2,
        "locality" => 3,
        "town" | "suburb" => 4,
        "unmapped" | "country" => 6,
        _ if !r.mapped() => 6,
        _ => 5,
    }
}

fn grid(s: &Scope, roles: bool) -> Result<String> {
    let labels = if roles { &ROLES[..] } else { &TYPES[..] };
    let mut table = Map::new();
    for r in &s.rows {
        let band = r.s("date_band");
        if band == "undated" {
            continue;
        }
        *table
            .entry((if roles { place_role(r) } else { group(r) }, band))
            .or_insert(0usize) += 1;
    }
    let max = table.values().copied().max().unwrap_or(1);
    let mut html = if roles {
        String::from("<span></span>")
    } else {
        String::from(r#"<span class="matrix-corner"></span>"#)
    };
    let col_class = if roles {
        ""
    } else {
        r#" class="matrix-column-label""#
    };
    for i in 1..=s.periods.len() {
        let period = s.periods[i - 1].s("label");
        write!(html, r#"<b{col_class} title="{period}">{i}</b>"#)?;
    }
    for &label in labels {
        let (row, key) = if roles {
            ("place-role-row", "")
        } else {
            ("matrix-row-fragment", r#" class="matrix-row-label""#)
        };
        write!(html, r#"<div class="{row}"><span{key}>{label}</span>"#)?;
        for b in &s.periods {
            let n = *table.get(&(label, b.s("id"))).unwrap_or(&0);
            let intensity = ratio(n, max);
            let title = format!("{label}, {}: {}", b.s("label"), number(n));
            if roles {
                write!(
                    html,
                    r#"<i style="--heat:{intensity}" title="{title}" data-selected="{}"><span class="paper-only">{}</span></i>"#,
                    s.band == b.s("id"),
                    number(n)
                )?;
            } else {
                write!(
                    html,
                    r#"<i class="matrix-bubble" data-animate="matrix-cell" data-count="{}" data-selected="{}" style="--level:{}%;--bubble-size:{}px;--bubble-alpha:{}" title="{title}"></i>"#,
                    number(n),
                    s.band == b.s("id"),
                    intensity * 100.,
                    7. + intensity * 24.,
                    0.18 + intensity * 0.76
                )?;
            }
        }
        html.push_str("</div>");
    }
    Ok(html)
}

#[derive(Clone, Default)]
struct Bin {
    a: i64,
    b: i64,
    n: usize,
    m: usize,
    types: Map<&'static str, usize>,
}
fn bins(s: &Scope, limit: usize) -> Vec<Bin> {
    let years = s.rows.iter().filter_map(|r| r.year());
    let Some(low) = years.clone().min() else {
        return vec![];
    };
    let high = years.max().unwrap();
    let span = (high - low + 1) as usize;
    let n = span.min(limit);
    let mut bins = (0..n)
        .map(|i| {
            let start = low + (i * span).div_ceil(n) as i64;
            let end = low + ((i + 1) * span).div_ceil(n) as i64 - 1;
            Bin {
                a: start,
                b: end,
                ..Bin::default()
            }
        })
        .collect::<Vec<_>>();
    // Half-open intervals start at ceil(i * span / n), matching the integer assignment below.
    for r in &s.rows {
        if let Some(y) = r.year() {
            let i = (y - low) as usize * n / span;
            let bin = &mut bins[i.min(n - 1)];
            bin.n += 1;
            bin.m += usize::from(r.mapped());
            *bin.types.entry(kind(r)).or_default() += 1;
        }
    }
    bins
}
fn timeline(bins: &[Bin], wide: bool) -> Result<String> {
    let len = bins.len();
    let max = bins.iter().map(|v| v.n).max().unwrap_or(1);
    let diversity = bins.iter().map(|v| v.types.len()).max().unwrap_or(1);
    let (left, width, top, height) = if wide {
        (76., 934., 58., 308.)
    } else {
        (44., 578., 24., 80.)
    };
    let x = |i| left + ratio(i, len.saturating_sub(1)) * width;
    let y = |v: f64| top + height - v / max as f64 * height;
    let w = (width / len.max(1) as f64 * 0.58).clamp(5., 20.);
    let mut html = String::new();
    for tick in [0., 0.5, 1.] {
        let value = max as f64 * tick;
        let pos = y(value);
        write!(
            html,
            r#"<g><line class="timeline-grid-line" x1="{left}" x2="{}" y1="{pos}" y2="{pos}"></line><text class="dashboard-svg-micro timeline-y-label" x="{}" y="{}">{}</text></g>"#,
            left + width,
            if wide { 16 } else { 8 },
            pos + 4.,
            number(value.round())
        )?;
    }
    let mut totals = vec![];
    let mut mapped = vec![];
    for (i, b) in bins.iter().enumerate() {
        let cy = y(b.n as f64);
        let cx = x(i);
        let high = top + height - cy;
        write!(
            html,
            r#"<rect class="record-timeline-bar" data-animate="record-bar" x="{}" y="{cy}" width="{w}" height="{high}"></rect>"#,
            cx - w / 2.
        )?;
        totals.push(format!("{cx:.1},{cy:.1}"));
        mapped.push(format!("{cx:.1},{:.1}", y(b.m as f64)));
    }
    for (k, pts) in [("total", totals), ("mapped", mapped)] {
        write!(
            html,
            r#"<polyline class="timeline-{k}-line dashboard-draw-path" points="{}"></polyline>"#,
            pts.join(" ")
        )?;
    }
    for (i, b) in bins.iter().enumerate() {
        write!(
            html,
            r#"<circle class="timeline-diversity-dot" cx="{}" cy="{}" r="{}"></circle>"#,
            x(i),
            top + height + 8. - ratio(b.types.len(), diversity) * 12.,
            if wide { 2.25 } else { 1.62 }
        )?;
    }
    let mut peaks: Vec<_> = (0..len).collect();
    peaks.sort_by_key(|&i| Reverse(bins[i].n));
    peaks.truncate(if wide { 3 } else { 1 });
    peaks.sort_unstable();
    for i in peaks {
        let n = bins[i].n;
        let y = y(n as f64);
        let x = x(i);
        write!(
            html,
            r#"<g><circle class="dashboard-highlight-point" cx="{x}" cy="{y}" r="{}"></circle>"#,
            if wide { 4.5 } else { 3.6 }
        )?;
        if wide {
            write!(
                html,
                r#"<text class="timeline-peak-label" x="{}" y="{}">{}</text>"#,
                (x + 7.).min(970.),
                (y - 6.).max(18.),
                number(n)
            )?;
        }
        html.push_str("</g>");
    }
    if wide {
        html.push_str(include_str!("../templates/record-legend.html"));
    }
    let step = len.div_ceil(if wide { 5 } else { 3 }).max(1);
    for (i, b) in bins.iter().enumerate() {
        if i % step != 0 && i + 1 != len {
            continue;
        }
        let label = if b.a == b.b {
            b.a.to_string()
        } else if wide {
            format!("{}-{}", b.a, b.b)
        } else {
            format!("{}-{:02}", b.a, b.b % 100)
        };
        let (class, anchor) = if i + 1 == len {
            (" timeline-axis-end", "end")
        } else if i == 0 {
            (" timeline-axis-start", "start")
        } else {
            ("", "middle")
        };
        write!(
            html,
            r#"<text class="console-axis-label timeline-axis-label{class}" x="{}" y="{}" text-anchor="{anchor}">{label}</text>"#,
            x(i),
            if wide { 410 } else { 124 }
        )?;
    }
    Ok(html)
}

// The matrix and the line plot use the very same dated records and intervals.
fn narrative_matrix(bins: &[Bin], public: usize) -> String {
    let dated = bins.iter().map(|b| b.n).sum::<usize>();
    if dated == 0 {
        return String::new();
    }
    let mut counts = Map::new();
    for bin in bins {
        for (&name, &n) in &bin.types {
            *counts.entry(name).or_insert(0usize) += n;
        }
    }
    let mut ranked = counts.into_iter().collect::<Vec<_>>();
    ranked.sort_by_key(|row| Reverse(row.1));
    let mut out = String::from(
        r#"<figure class="preview-breakdown mix"><figcaption><strong>Narrative families</strong><span>Share of each interval</span><span class="heat-key">0% <i></i> 100%</span></figcaption>
    <table aria-label="Dated records by narrative family and publication interval"><thead><tr><th scope="col">Starting year</th>"#,
    );
    for b in bins {
        write!(
            out,
            r#"<th scope="col" aria-label="{}–{}"><span>{}</span></th>"#,
            b.a, b.b, b.a
        )
        .unwrap();
    }
    out.push_str(r#"<th scope="col">Total</th></tr></thead><tbody>"#);
    for (name, total) in ranked {
        let short = crate::network::compact(name);
        write!(out, r#"<tr><th scope="row">{short}</th>"#).unwrap();
        for b in bins {
            let n = b.types.get(name).copied().unwrap_or(0);
            if n == 0 {
                out.push_str(r#"<td aria-label="0"></td>"#);
                continue;
            }
            let share = ratio(n, b.n);
            let tone = if share >= 0.40 {
                "deep"
            } else if share >= 0.2 {
                "medium"
            } else {
                "low"
            };
            write!(out,r#"<td class="{tone}" style="--share:{:.2}%" aria-label="{short} · {}–{} · {} of {} records ({:.1}%)">{}</td>"#,100.*share,b.a,b.b,n,b.n,100.*share,n).unwrap();
        }
        write!(out, "<td>{}</td></tr>", number(total)).unwrap();
    }
    write!(out,"</tbody></table><small>Cells show record counts. Colour shows each family’s share of the {} dated records by interval.",number(dated)).unwrap();
    if public > dated {
        write!(out, " {} undated records excluded.", number(public - dated)).unwrap();
    }
    out.push_str("</small></figure>");
    out
}

fn precision_strip(s: &Scope) -> String {
    if s.mapped == 0 {
        return String::new();
    }
    let mut counts = [0usize; PRECISION.len()];
    for r in s.rows.iter().filter(|r| r.mapped()) {
        counts[category(r)] += 1;
    }
    let mut keys = String::new();
    let mut out = format!(
        r#"<figure class="preview-breakdown precision-strip"><figcaption><strong>Location precision</strong><span>{} mapped records</span></figcaption><div aria-hidden="true">"#,
        number(s.mapped)
    );
    for (i, &n) in counts.iter().enumerate().rev().filter(|(_, n)| **n > 0) {
        let share = ratio(n, s.mapped) * 100.;
        write!(
            out,
            r#"<i class="level-{i}" style="width:{share:.4}%"></i>"#
        )
        .unwrap();
        write!(
            keys,
            r#"<li class="level-{i}"><span>{}</span><b>{}</b> {:.1}%</li>"#,
            PRECISION[i],
            number(n),
            share
        )
        .unwrap();
    }
    write!(out, "</div><ul>{keys}</ul></figure>").unwrap();
    out
}

fn preview(s: &Scope, geo: bool, plot: &str, breakdown: &str) -> String {
    let (name, area, svg, w, h, aria, total, n, share) = if geo {
        (
            "geo",
            "state-coverage",
            "state-coverage-chart compact",
            520,
            184,
            "State and territory mapped coverage",
            "MAPPED",
            s.mapped,
            "MAP SHARE",
        )
    } else {
        (
            "records",
            "record-timeline",
            "record-timeline-chart",
            640,
            132,
            "Record timeline",
            "RECORDS",
            s.total(),
            "MAPPED SHARE",
        )
    };
    let rate = pc(s.mapped, s.total());
    let detail = if geo {
        coverage_table(s)
    } else {
        String::from(
            r#"<div class="timeline-key"><span>Public records</span><span>Mapped records</span><span>Narrative families</span></div>"#,
        )
    };
    format!(
        r#"<div class="dashboard-field-view {name}-field-view {name}-field-preview">
        <section class="dashboard-chart-module {area}-module">
        <div class="preview-reading paper-only"><div class="coverage-head"><strong>{rate}%</strong> <span>{} of {} records mapped</span></div>{detail}</div>
        <svg class="{svg}" viewBox="0 0 {w} {h}" role="img" aria-label="{aria} for {}">{plot}</svg></section><div class="field-preview-metrics"><div class="mini-control"><span>{total}</span><b>{n}</b></div><div class="mini-control"><span>{share}</span><b>{rate}%</b></div></div>{breakdown}</div>"#,
        number(s.mapped),
        number(s.total()),
        s.label
    )
}
pub fn records(s: &Scope, wide: bool) -> Result<String> {
    let bins = bins(s, if wide { 20 } else { 12 });
    let timeline = timeline(&bins, wide)?;
    if !wide {
        return Ok(preview(
            s,
            false,
            &timeline,
            &narrative_matrix(&bins, s.total()),
        ));
    }
    let mut counts = Map::new();
    for r in &s.rows {
        *counts.entry(group(r)).or_insert(0) += 1;
    }
    let mut ranked = counts.into_iter().collect::<Vec<_>>();
    ranked.sort_by_key(|r| Reverse(r.1));
    let mut bars = String::new();
    for &(name, n) in ranked.iter().take(5) {
        let meter = (ratio(n, ranked[0].1) * 100.).max(6.);
        write!(
            bars,
            r#"<span><b>{name}</b><i style="--detail-meter:{meter}%"></i><em>{}</em></span>"#,
            number(n)
        )?;
    }
    let mut examples = s.rows.clone();
    examples.sort_by_cached_key(|r| {
        (
            r.year().unwrap_or(9999),
            r.s("title").to_lowercase(),
            r.id(),
        )
    });
    let mut records = String::new();
    for r in examples.iter().take(4) {
        let year = r
            .year()
            .map(|y| y.to_string())
            .unwrap_or_else(|| "----".into());
        let title = esc(&truncate(&track_name(r), 46));
        let place = esc(&truncate(
            r.first(
                &["state_territory", "map_place_name", "location_summary"],
                "uncoded",
            ),
            18,
        ));
        write!(
            records,
            "<span><b>{year}</b><i>{title}</i><em>{place}</em></span>"
        )?;
    }
    Ok(Records {
        scope: s.label,
        n: s.total(),
        share: pc(s.mapped, s.total()),
        families: s.active(),
        timeline,
        matrix: grid(s, false)?,
        bars,
        records,
    }
    .render()?)
}

fn state_counts(s: &Scope) -> Vec<(&'static str, usize, usize)> {
    STATES
        .map(|state| {
            let records = s
                .rows
                .iter()
                .filter(|r| r.s("state_territory").eq_ignore_ascii_case(state));
            let total = records.clone().count();
            let mapped = records.filter(|r| r.mapped()).count();
            (state, total, mapped)
        })
        .to_vec()
}

// Keep text in table columns instead of positioning it in the scaled plot.
fn coverage_table(s: &Scope) -> String {
    let mut rows = state_counts(s);
    rows.sort_by_key(|r| (Reverse(r.1), r.0));
    let max = rows[0].1.max(1);
    let mut out = format!(
        r#"<table class="state-index" style="--overall:{:.3}%" aria-label="Mapped records by state or territory"><thead><tr><th scope="col">Region</th><th scope="col" class="volume-key"><span>Mapped</span> <span>Unmapped</span></th><th scope="col">Public</th><th scope="col">Mapped</th><th scope="col"><span class="rate-key">Overall {}%</span>Rate</th></tr></thead><tbody>"#,
        100. * ratio(s.mapped, s.total()),
        pc(s.mapped, s.total()),
    );
    let mut unassigned = s.total();
    for (code, n, m) in rows {
        unassigned -= n;
        let rate = if n == 0 {
            "—".into()
        } else {
            format!(
                r#"<span class="rate-line" aria-hidden="true" style="--rate:{:.3}%"></span>{}%"#,
                100. * ratio(m, n),
                pc(m, n)
            )
        };
        write!(out, r#"<tr><th scope="row">{code}</th><td aria-hidden="true"><i style="width:{:.3}%"><b style="width:{:.3}%"></b></i></td><td>{}</td><td>{}</td><td>{rate}</td></tr>"#,
            100. * ratio(n, max), 100. * ratio(m,n), number(n), number(m)).unwrap();
    }
    out.push_str("</tbody></table>");
    if unassigned > 0 {
        write!(
            out,
            r#"<small>{} records without a coded state or territory</small>"#,
            number(unassigned)
        )
        .unwrap();
    }
    out
}

fn state_plot(s: &Scope, wide: bool) -> Result<String> {
    let mut states = state_counts(s);
    let max = states.iter().map(|r| r.1).max().unwrap_or(1).max(1);
    if wide {
        states.sort_by_key(|r| (Reverse(r.2), Reverse(r.1), r.0));
    }
    let (left, width, top, height) = if wide {
        (108., 594., 24., 244.)
    } else {
        (96., 363., 15., 154.)
    };
    let mut html = String::new();
    for factor in [0.25, 0.5, 0.75, 1.] {
        let x = left + factor * width;
        write!(
            html,
            r#"<line class="state-coverage-grid-line" x1="{x}" x2="{x}" y1="{}" y2="{}"></line>"#,
            top - 8.,
            top + height + 8.
        )?;
    }
    let mut points = vec![];
    let mut marks = String::new();
    let step = height / (states.len() - 1) as f64;
    for (i, &(state, n, m)) in states.iter().enumerate() {
        let y = top + step * i as f64;
        let text = y + 4.;
        let tx = left + ratio(n, max) * width;
        let mx = left + ratio(m, max) * width;
        points.push(format!("{mx:.1},{y:.1}"));
        let count = number(m);
        let share = if n == 0 {
            "—".to_owned()
        } else {
            format!("{}%", pc(m, n))
        };
        let tip = format!(
            "{state} · {count} mapped records · {} public records · {share}",
            number(n)
        );
        write!(
            marks,
            r#"<g class="state-coverage-mark" data-animate="geo-lollipop" tabindex="0" role="img" aria-label="{tip}"><text class="state-coverage-label" x="8" y="{text}">{state}</text><text class="state-coverage-count" text-anchor="end" x="{}" y="{text}">{count}</text><line class="state-total-rail" x1="{left}" x2="{tx}" y1="{y}" y2="{y}"></line><line class="state-mapped-rail" x1="{left}" x2="{mx}" y1="{y}" y2="{y}"></line><circle class="state-total-point" cx="{tx}" cy="{y}" r="{}"></circle><circle class="state-mapped-point" cx="{mx}" cy="{y}" r="{}"></circle><text class="state-coverage-share" x="{}" y="{text}" text-anchor="end">{share}</text></g>"#,
            if wide { 96 } else { 84 },
            if wide { 2.7 } else { 2. },
            if wide { 4.2 } else { 3.2 },
            if wide { 752 } else { 512 }
        )?;
    }
    if wide {
        write!(
            html,
            r#"<polyline class="state-mapped-profile dashboard-draw-path" points="{}"></polyline>"#,
            points.join(" ")
        )?;
    }
    Ok(html + &marks)
}
pub fn geo(s: &Scope, wide: bool) -> Result<String> {
    let coverage = state_plot(s, wide)?;
    if !wide {
        return Ok(preview(s, true, &coverage, &precision_strip(s)));
    }
    let mut counts = [0usize; 7];
    for r in &s.rows {
        counts[category(r)] += 1;
    }
    let max = *counts.iter().max().unwrap();
    let mut precision = String::new();
    for (label, n) in PRECISION.iter().zip(counts) {
        let dots = if n == 0 {
            0
        } else {
            (ratio(n, max) * 14.).round().max(1.) as usize
        };
        write!(
            precision,
            r#"<div class="precision-row"><span>{label}</span><i>"#
        )?;
        for i in 0..14 {
            write!(
                precision,
                r#"<b class="precision-dot{}" data-animate="precision-dot"></b>"#,
                if i < dots { " lit" } else { "" }
            )?;
        }
        write!(
            precision,
            "</i><em>{} · {}%</em></div>",
            number(n),
            pc(n, s.total())
        )?;
    }
    Ok(Geo {
        scope: s.label,
        coverage,
        precision,
        roles: grid(s, true)?,
    }
    .render()?)
}
