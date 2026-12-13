//! Same Lambert projection, glyphs, deterministic overlap offsets and chronological
//! ordering as the published terminal. Only display coordinates get offsets.
use crate::{
    catalog::{Catalog, FAMILIES, FAMILY_STYLE, family, tone},
    data::Fields,
    html::*,
};
use anyhow::Result;
use askama::Template;
use serde_json::Value as V;
use std::{collections::BTreeMap as Map, f64::consts::FRAC_PI_4, fmt::Write};

#[derive(Template)]
#[template(path = "map.html")]
struct Large {
    states: String,
    terrain: String,
    layer: Layer,
    buttons: String,
    mapped: usize,
    total: usize,
}
#[derive(Template)]
#[template(path = "map-mobile.html")]
struct Small {
    map: String,
    timeline: String,
    mapped: String,
    remainder: String,
    ratio: f64,
    percentage: String,
    top_three: String,
    concentration: String,
    bars: String,
    periods: String,
    coverage: String,
    peak: String,
    peak_label: String,
}
#[derive(Template)]
#[template(path = "map-small-svg.html")]
struct MobileSvg {
    mapped: String,
    coast: String,
    clips: String,
    states: String,
}

fn project(lat: f64, lon: f64) -> (f64, f64) {
    let (a, b) = ((-18f64).to_radians(), (-36f64).to_radians());
    let tan = |l: f64| (FRAC_PI_4 + l / 2.).tan();
    let n = (a.cos() / b.cos()).ln() / (tan(b) / tan(a)).ln();
    let rho0 = 6378137. * a.cos() * tan(a).powf(n) / n;
    let rho = rho0 / tan(lat.to_radians()).powf(n);
    let theta = n * (lon.to_radians() - 134f64.to_radians());
    let scale = 0.000158093982027 * 15.5;
    let x = 54. + (rho * theta.sin() + 2082021.85219) * scale * 860. / 9820.;
    let y = 36. - (rho0 - rho * theta.cos() + 1210304.51735) * scale * 640. / 9202.;
    (round3(x.clamp(58., 910.)), round3(y.clamp(40., 672.)))
}
fn round3(x: f64) -> f64 {
    (x * 1000.).round() / 1000.
}
fn unit(n: i64) -> f64 {
    let v = (n as f64 * 12.9898).sin() * 43758.5453;
    v - v.floor()
}
fn jitter(id: i64, i: i64) -> (f64, f64) {
    if i == 0 {
        return (0., 0.);
    }
    (
        round3((unit(id + i * 97) - 0.5) * 4.2),
        round3((unit(id * 3 + i * 193) - 0.5) * 3.8),
    )
}

// Preserve the source coordinates and IDs. Each slider step covers a calendar
// year, including empty years. The last, separate step includes undated records.
#[derive(Template)]
#[template(path = "map-time.html")]
struct Timeline {
    first: i64,
    last: i64,
    end: usize,
}

#[derive(Clone, Default, serde::Serialize)]
struct Frame<'a> {
    year: Option<i64>,
    public: usize,
    mapped: usize,
    regions: Map<&'a str, usize>,
    sources: Map<&'static str, usize>,
}

struct Layer {
    flags: String,
    halos: String,
    legend: String,
    timeline: String,
    series: String,
    undated: usize,
}

fn flags(c: &Catalog) -> Result<Layer> {
    let first = c.d.summary.n("earliest_year");
    let last = c.d.summary.n("latest_year");
    let end = usize::try_from(last - first + 1)?;
    let step = |r: &V| r.year().map_or(end, |y| (y - first) as usize);
    let mut years = vec![Vec::new(); end + 1];
    let mut public = vec![0usize; end + 1];
    let mut sites = Map::<_, Vec<i64>>::new();
    let coordinates = |p: &V| (p.f("y").to_bits(), p.f("x").to_bits());
    for r in &c.d.records {
        public[step(r)] += 1;
    }
    for f in &c.d.map_flags {
        sites.entry(coordinates(f)).or_default().push(f.id());
        years[step(c.ids[&f.id()])].push(f);
    }
    let mut halos = String::new();
    for (&(lat, lon), ids) in &mut sites {
        ids.sort_unstable();
        if ids.len() > 1 {
            let (x, y) = project(f64::from_bits(lat), f64::from_bits(lon));
            write!(
                halos,
                r#"<circle data-site="{}" cx="{x}" cy="{y}" r="0"/>"#,
                ids[0]
            )?;
        }
    }
    let undated = years[end].len();
    let mut flags = String::with_capacity(c.d.map_flags.len() * 300);
    let mut series = Vec::with_capacity(end + 1);
    let mut counts = Frame::default();
    for (i, group) in years.iter_mut().enumerate() {
        counts.year = (i < end).then_some(first + i as i64);
        counts.public += public[i];
        counts.mapped += group.len();
        if !group.is_empty() {
            let label = counts
                .year
                .map_or_else(|| "undated".to_owned(), |y| y.to_string());
            write!(
                flags,
                r#"<g class="map-cohort" data-step="{i}" data-year="{label}">"#
            )?;
            // Match the order of the region's previous/next controls in dialogs.rs.
            group.sort_by_cached_key(|p| (p.s("title").to_lowercase(), p.id()));
            for f in group {
                let id = f.id();
                let r = c.ids[&id];
                let code = r.s("state_territory");
                let source = family(r.s("source_type"));
                *counts.regions.entry(code).or_default() += 1;
                *counts.sources.entry(source).or_default() += 1;
                let (x, y) = project(f.f("y"), f.f("x"));
                let ids = &sites[&coordinates(f)];
                let (dx, dy) = jitter(id, ids.binary_search(&id).unwrap() as i64);
                let site = if ids.len() > 1 {
                    format!(r#" data-site="{}""#, ids[0])
                } else {
                    String::new()
                };
                let tip = crate::density::truncate(
                    f.first(&["canonical_figure", "title"], r.label()),
                    28,
                );
                write!(
                    flags,
                    r#"<circle class="record-flag record-flag-dot {}" cx="{}" cy="{}" r="3.6" data-record-id="{id}" data-state="{code}"{site} data-tip="{label} / {}" aria-label="Open mapped record {} / {label}" role="button" tabindex="0"></circle>"#,
                    tone(source),
                    round3(x + dx),
                    round3(y + dy),
                    esc(&tip),
                    esc(r.s("title"))
                )?;
            }
            flags.push_str("</g>");
        }
        series.push(counts.clone());
    }
    let mut legend = "<span>FLAG SOURCE</span>".to_owned();
    for source in FAMILIES {
        if let Some(n) = counts.sources.get(source) {
            write!(
                legend,
                r#"<div class="map-source-legend-row record-flag {}" data-family="{source}"><svg aria-hidden="true" viewBox="0 0 18 18"><circle class="record-flag-dot legend-dot" cx="9" cy="9" r="3.3"></circle></svg><b>{}</b><small>{n}</small></div>"#,
                tone(source),
                FAMILY_STYLE[source].s("label")
            )?;
        }
    }
    Ok(Layer {
        flags,
        halos,
        legend,
        undated,
        timeline: Timeline { first, last, end }.render()?,
        series: js_value(&serde_json::to_value(series)?),
    })
}

fn terrain(shapes: &[V]) -> Result<String> {
    let tiles: Vec<V> = serde_json::from_str(include_str!("../data/terrain-tiles.json"))?;
    let mut out = String::new();
    for (idx, (kind, symbol)) in [
        ("range", "+"),
        ("plateau", "@"),
        ("upland", "#"),
        ("lowland", "o"),
        ("desert", ":"),
        ("plain", "-"),
        ("basin", "$"),
    ]
    .iter()
    .enumerate()
    {
        let (w, h) = if *kind == "plain" { (36, 30) } else { (42, 38) };
        write!(
            out,
            r#"<svg aria-hidden="true" focusable="false" class="australia-map terrain-surface-layer terrain-surface-layer-{kind}" style="--kind-index:{idx}" viewBox="0 0 1000 720" preserveAspectRatio="xMidYMid meet"><defs><pattern id="terrain-pattern-{kind}" width="{w}" height="{h}" patternUnits="userSpaceOnUse" patternTransform="translate({} {})">"#,
            idx * 7,
            idx * 5
        )?;
        for (x, y) in [(5, 13), (22, 28), (31, 11)] {
            write!(
                out,
                r#"<text class="terrain-pattern-symbol terrain-pattern-{kind}" x="{x}" y="{y}">{symbol}</text>"#
            )?;
        }
        out.push_str("</pattern>");
        let mut rects = String::new();
        for st in shapes {
            let code = st.s("code");
            let mut layers = vec![];
            for t in tiles.iter().filter(|t| t.s("state") == code) {
                if !layers.contains(&t.s("kind")) {
                    layers.push(t.s("kind"));
                }
            }
            if layers.is_empty() {
                layers.push("plain");
            }
            let Some(rank) = layers.into_iter().take(3).position(|k| k == *kind) else {
                continue;
            };
            write!(
                out,
                r#"<clipPath id="terrain-{kind}-clip-{code}"><path d="{}"></path></clipPath>"#,
                st.s("d")
            )?;
            write!(
                rects,
                r#"<rect class="terrain-surface terrain-surface-{kind}" clip-path="url(#terrain-{kind}-clip-{code})" fill="url(#terrain-pattern-{kind})" height="720" width="1000" x="0" y="0" style="--terrain-rank:{rank}"></rect>"#
            )?;
        }
        write!(out, "</defs>{rects}</svg>")?;
    }
    Ok(out)
}

pub fn render(c: &Catalog) -> Result<String> {
    let shapes: Vec<V> = serde_json::from_str(include_str!("../data/state-shapes.json"))?;
    let counts = &c.d.summary["mapped_state_counts"];
    let total = c.d.records.len();
    let mapped = c.d.map_points.len();
    let share = ratio(mapped as i64, total as i64);
    let layer = flags(c)?;
    let timeline = layer.timeline.clone();
    let mut states = String::new();
    let mut buttons = String::new();
    let mut bars = String::new();
    let mut concentration = String::new();
    let mut map = MobileSvg {
        mapped: number(mapped),
        coast: String::new(),
        clips: String::new(),
        states: String::new(),
    };
    let mut ordered: Vec<_> = shapes.iter().collect();
    ordered.sort_by_key(|s| std::cmp::Reverse(counts.n(s.s("code"))));
    let peak_state = counts.n(ordered[0].s("code"));
    let mut top_three = 0;
    for s in &shapes {
        let code = s.s("code");
        let name = s.s("name");
        let n = counts.n(code);
        let d = s.s("d");
        let attrs = format!(
            r#"data-state="{code}" data-region="{name}" data-volume="{n}" aria-label="{name}, {n} mapped records""#
        );
        write!(
            states,
            r#"<path class="state-shape {}" d="{d}" {attrs}></path>"#,
            if n > 0 { "hot" } else { "" }
        )?;
        write!(
            buttons,
            r#"<button class="state-mini" type="button" {attrs}><span>{code}</span><b>{n}</b></button>"#
        )?;
        write!(map.coast, r#"<path d="{d}"></path>"#)?;
        write!(
            map.clips,
            r#"<clipPath id="mobile-au-{}"><path d="{d}"></path></clipPath>"#,
            code.to_lowercase()
        )?;
        write!(
            map.states,
            r#"<path class="state-shape" d="{d}" {attrs} role="button" tabindex="0" aria-pressed="false"></path>"#
        )?;
        write!(
            bars,
            r#"<button type="button" aria-pressed="false" {attrs}><span aria-hidden="true"><i style="--map-volume:{}"></i></span><b aria-hidden="true">{code}</b></button>"#,
            ratio(n, peak_state)
        )?;
    }
    write!(
        states,
        r#"<path class="coast-outline" d="{}"></path>"#,
        shapes
            .iter()
            .map(|s| s.s("d"))
            .collect::<Vec<_>>()
            .join(" ")
    )?;
    for (idx, s) in ordered.iter().take(3).enumerate() {
        let code = s.s("code");
        let name = s.s("name");
        let n = counts.n(code);
        top_three += n;
        write!(
            concentration,
            r#"<button type="button" aria-pressed="false" data-state="{code}" data-region="{name}" data-volume="{n}" aria-label="{name}, {n} mapped records"><span>{:02}</span><b>{code}</b><strong>{}</strong><i aria-hidden="true" style="--state-share:{}"></i></button>"#,
            idx + 1,
            number(n),
            ratio(n, peak_state)
        )?;
    }
    let mut periods = String::new();
    let mut coverage = String::new();
    let peak =
        c.d.date_bands
            .iter()
            .max_by_key(|b| b.n("mapped_count"))
            .unwrap();
    let max =
        c.d.date_bands
            .iter()
            .map(|b| b.n("record_count"))
            .max()
            .unwrap();
    for (idx, b) in c.d.date_bands.iter().enumerate() {
        let leader = if b.n("record_count") == max {
            format!(
                r#" data-leading-period="{} · {}""#,
                number(max),
                b.first(&["short_label", "label"], "")
            )
        } else {
            String::new()
        };
        write!(
            periods,
            r#"<span{leader}><i style="--map-period-volume:{}"></i><b>{}</b></span>"#,
            ratio(b.n("record_count"), max),
            idx + 1
        )?;
        write!(
            coverage,
            r#"<span><i style="--mapped-period-share:{}"></i><b>{:02}</b></span>"#,
            ratio(b.n("mapped_count"), peak.n("mapped_count")),
            idx + 1
        )?;
    }
    let desktop = Large {
        states,
        terrain: terrain(&shapes)?,
        layer,
        buttons,
        mapped,
        total,
    }
    .render()?;
    let mobile = Small {
        timeline,
        map: map.render()?,
        mapped: number(mapped),
        remainder: number(total - mapped),
        ratio: share,
        percentage: format!("{:.1}%", share * 100.),
        top_three: number(top_three),
        concentration,
        bars,
        periods,
        coverage,
        peak: number(peak.n("mapped_count")),
        peak_label: peak.first(&["short_label", "label"], "").to_owned(),
    }
    .render()?;
    terminal("map", "AusFigures public map", &desktop, &mobile)
}
#[cfg(test)]
mod tests {
    #[test]
    fn timeline_counts_match_each_calendar_year() -> anyhow::Result<()> {
        let mut d =
            crate::data::Data::load(&std::path::Path::new(crate::ROOT).join("public/data"))?;
        d.append(&std::path::Path::new(crate::ROOT).join("website/data/reviewed.csv"))?;
        let layer = super::flags(&super::Catalog::new(&d))?;
        let series: Vec<super::V> = serde_json::from_str(&layer.series)?;
        let annual = crate::release::annual(&d);
        assert_eq!(series.len(), annual.len() + 1);
        let (mut mapped, mut public) = (0, 0);
        for (row, frame) in annual.iter().zip(&series) {
            mapped += row["mapped"].as_u64().unwrap();
            public += row["recorded"].as_u64().unwrap();
            assert_eq!(row["year"], frame["year"]);
            assert_eq!(frame["mapped"], mapped);
            assert_eq!(frame["public"], public);
        }
        assert_eq!(mapped as usize + layer.undated, d.map_points.len());
        let all = series.last().unwrap();
        assert!(all["year"].is_null());
        assert_eq!(all["mapped"], d.map_points.len());
        assert_eq!(all["public"], d.records.len());
        assert_eq!(all["regions"], d.summary["mapped_state_counts"]);
        for frame in series {
            for field in ["regions", "sources"] {
                let sum = frame[field]
                    .as_object()
                    .unwrap()
                    .values()
                    .map(|n| n.as_u64().unwrap())
                    .sum::<u64>();
                assert_eq!(frame["mapped"], sum);
            }
        }
        Ok(())
    }
    #[test]
    fn projected_original() {
        assert_eq!(super::project(-28.8632035, 153.0823096), (893.792, 413.265));
        assert_eq!(super::jitter(2, 0), (0., 0.));
    }
}
