//! Source family panels. The nested chart uses the most recent period in
//! the published period list, even when another period is selected.
use crate::{
    catalog::FAMILY_STYLE,
    dashboard::{Family, Scope, pc, ratio},
    data::Fields,
    html::{esc, number, percent},
};
use anyhow::Result;
use askama::Template;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Template)]
#[template(path = "dashboard-sources-preview.html")]
struct Preview<'a> {
    dominant: &'a str,
    metric: String,
    ribbon: String,
    diversity: String,
    donut: String,
}
#[derive(Template)]
#[template(path = "dashboard-sources.html")]
struct Sources<'a> {
    dominant: &'a str,
    metric: String,
    scope: &'a str,
    ribbon: String,
    diversity: String,
    donut: String,
    recent: String,
    legend: String,
    ranking: String,
}

// A positive count can round to zero at whole-percent precision.
fn share_label(count: usize, total: usize) -> String {
    match pc(count, total) {
        0 if count > 0 => "&lt;1".into(),
        p => p.to_string(),
    }
}

impl Family {
    fn style(&self) -> String {
        let rgb = &FAMILY_STYLE[self.id];
        format!(
            "--source-color:{};--source-stroke:{}",
            rgb.s("fill"),
            rgb.s("stroke")
        )
    }
    fn tip(&self, total: usize) -> String {
        format!(
            "{} · {} records · {}%",
            self.label,
            number(self.n),
            share_label(self.n, total)
        )
    }
    fn detail(&self, band: &str, i: usize, n: usize) -> String {
        format!(
            "{band}\n{}\n{} records\n{}% within this period",
            self.label,
            number(self.counts[i]),
            share_label(self.counts[i], n),
        )
    }
}
fn ribbon(s: &Scope, wide: bool) -> Result<String> {
    let (base, left, w, h, y) = if wide {
        (186., 38., 660., 146., 212)
    } else {
        (158., 24., 498., 138., 182)
    };
    let width = w / s.periods.len().max(1) as f64;
    let mut out = String::new();
    for (i, b) in s.periods.iter().enumerate() {
        let mut cursor = base;
        let x = left + width * i as f64;
        let n = s.families.iter().map(|f| f.counts[i]).sum();
        write!(out, r#"<g data-period-key="{}">"#, b.s("id"))?;
        for f in &s.families {
            let count = f.counts[i];
            let part = ratio(count, n) * h;
            cursor -= part;
            let tip = f.detail(b.s("label"), i, n);
            write!(
                out,
                r#"<rect class="source-ribbon-segment source-period-segment" data-animate="source-ribbon" tabindex="0" role="img" aria-label="{tip}" x="{}" y="{cursor}" width="{}" height="{}" style="{}"></rect>"#,
                x + 4.,
                (width - 8.).max(4.),
                part.max(if count > 0 { 1.5 } else { 0. }),
                f.style()
            )?;
        }
        write!(
            out,
            r#"<text class="console-axis-label dashboard-axis-label" x="{}" y="{y}">{}</text></g>"#,
            x + width / 2.,
            i + 1
        )?;
    }
    if wide {
        out.push_str(r#"<text class="dashboard-svg-micro dashboard-axis-label" x="8" y="44">100%</text><text class="dashboard-svg-micro dashboard-axis-label" x="12" y="186">0</text>"#);
    }
    Ok(out)
}
fn arc(start: f64, end: f64) -> String {
    let point = |radius: f64, angle: f64| {
        let a = angle.to_radians();
        format!(
            "{:.3} {:.3}",
            120. + a.cos() * radius,
            120. + a.sin() * radius
        )
    };
    let large = u8::from(end - start > 180.);
    format!(
        "M {} A 94 94 0 {large} 1 {} L {} A 56 56 0 {large} 0 {} Z",
        point(94., start),
        point(94., end),
        point(56., end),
        point(56., start)
    )
}
fn donut(s: &Scope, recent: bool) -> Result<String> {
    let Some(b) = s.periods.last() else {
        return Ok(String::new());
    };
    let last = s.periods.len() - 1;
    let label = b.s("label");
    let values: Vec<_> = s
        .families
        .iter()
        .map(|f| (f, if recent { f.counts[last] } else { f.n }))
        .filter(|v| v.1 > 0)
        .collect();
    if recent && values.is_empty() {
        return Ok(String::new());
    }
    let n: usize = values.iter().map(|v| v.1).sum();
    let mut out = String::new();
    let mut start = -90.;
    if recent {
        write!(
            out,
            r#"<div class="source-donut-secondary-panel"><span>RECENT PERIOD MIX</span><small>{label}</small><svg class="source-donut source-donut-secondary" viewBox="0 0 240 240" role="img" aria-label="Source family composition for {label}">"#
        )?;
    }
    out.push_str(r#"<circle class="source-donut-hole" cx="120" cy="120" r="54"></circle>"#);
    for (i, &(f, v)) in values.iter().enumerate() {
        let raw = ratio(v, n) * 360.;
        let sweep = if i + 1 == values.len() {
            270. - start
        } else {
            raw
        };
        let path = arc(start, start + sweep.clamp(0.01, 359.99));
        start += raw;
        let tip = if recent {
            f.detail(label, last, n)
        } else {
            f.tip(n)
        };
        write!(
            out,
            r#"<path data-slice="{}" data-center="{}" data-value="{} / {}%" class="source-donut-segment" d="{path}" role="img" tabindex="0" aria-label="{tip}" style="{}"></path>"#,
            f.id,
            // The ring has 108 SVG units across, even on the expanded chart.
            match f.id {
                "repository" => "Repository",
                "modern_web" => "Modern web",
                "public_domain" => "Public domain",
                "institutions" => "Institution",
                "academic" => "Academic",
                "community" => "Community",
                _ => f.label,
            },
            number(f.n),
            share_label(f.n, s.total()),
            f.style()
        )?;
    }
    let center = if recent {
        format!("Period {}", last + 1)
    } else {
        "Sources".into()
    };
    write!(
        out,
        r#"<text class="source-donut-center-label" x="120" y="114" text-anchor="middle">{center}</text><text class="source-donut-center-value" x="120" y="134" text-anchor="middle">{}</text>"#,
        number(n)
    )?;
    if recent {
        out.push_str("</svg><p>Later records make modern public web sources visible while repository records remain present.</p></div>");
    }
    Ok(out)
}
pub fn render(s: &Scope, wide: bool) -> Result<String> {
    let n = s.total();
    let f = &s.families[0];
    let dominant = if f.n > 0 {
        f.label
    } else {
        "No public records"
    };
    let metric = format!("{} records / {}%", number(f.n), pc(f.n, n));
    // Rank within the cutter. Compare periods using the same full archive
    // in both layouts, even when the ranking changes order or loses a row.
    let full = (s.band != "all").then(|| Scope::new(s.archive, "all"));
    let reference = full.as_ref().unwrap_or(s);
    let ribbon = ribbon(reference, wide)?;
    let diversity = diversity(s)?;
    let donut = donut(s, false)?;
    if !wide {
        return Ok(Preview {
            dominant,
            metric,
            ribbon,
            diversity,
            donut,
        }
        .render()?);
    }
    let mut legend = String::new();
    let mut ranking = String::new();
    for f in s.families.iter().filter(|f| f.n > 0) {
        let label = f.label;
        let id = f.id;
        let style = f.style();
        let count = number(f.n);
        let share = share_label(f.n, n);
        let text = f.tip(n);
        write!(
            legend,
            r#"<span data-source-family="{id}" tabindex="0" role="img" aria-label="{text}"><b class="source-donut-slice" style="{style}"></b><i>{label}</i><em>{count} · {share}%</em></span>"#
        )?;
        let profile = reference
            .families
            .iter()
            .find(|row| row.id == id)
            .expect("both scopes use the same source families");
        let peak = profile
            .counts
            .iter()
            .enumerate()
            .rev()
            .max_by_key(|(_, v)| *v)
            .filter(|(_, v)| **v > 0)
            .map(|(i, _)| s.periods[i].s("label"))
            .unwrap_or("no dated period");
        let years = profile
            .years
            .map(|(a, b)| format!(" · {a}-{b}"))
            .unwrap_or_default();
        let title = format!("{text} · archive peak {peak}{years}");
        let meter = 100. * ratio(f.n, n);
        let undated = profile.n - profile.counts.iter().sum::<usize>();
        let total = number(profile.n);
        write!(
            ranking,
            r#"<div class="source-rank-row source-family-row" data-animate="source-bar" data-source-family="{id}" tabindex="0" aria-label="{title}"><span>{label}<span class="family-extent">{total} total · {undated} undated</span></span><b>{count} · {share}%</b><i tabindex="0" aria-label="{title}" style="--source-meter:{meter}%;{style}"></i><em>"#
        )?;
        for (i, b) in s.periods.iter().enumerate() {
            let val = profile.counts[i];
            let ti = i + 1;
            let key = b.s("id");
            let years = b.s("label");
            let active = key == s.band;
            let level = 100. * ratio(val, profile.n);
            let count = number(val);
            let share = if val > 0 && level < 0.1 {
                "&lt;0.1%".to_owned()
            } else {
                format!("{level:.1}%")
            };
            let tip = format!(
                "{years} · {label}\n{count} of {total} records ({share})\nFamily total includes {undated} undated"
            );
            write!(
                ranking,
                r#"<small class="source-profile-cell" role="img" tabindex="0" data-period="{ti}" data-period-key="{key}" data-value="{val}" aria-current="{active}" style="--level:{level:.4}%;{style}" aria-label="{tip}"><span>{years}</span><strong>{count}</strong><span class="profile-bar"></span></small>"#
            )?;
        }
        ranking.push_str("</em></div>");
    }
    Ok(Sources {
        dominant,
        metric,
        scope: s.label,
        ribbon,
        diversity,
        donut,
        recent: self::donut(reference, true)?,
        legend,
        ranking,
    }
    .render()?)
}

// The comparison always keeps all six periods. A time-cutter selection changes
// the surrounding panel and highlights one column without erasing its peers.
pub(super) fn diversity(s: &Scope) -> Result<String> {
    let mut rows: [String; 3] = Default::default();
    let mut head = String::new();
    let peak = s
        .periods
        .iter()
        .map(|b| {
            s.archive
                .records
                .iter()
                .filter(|r| r.s("date_band") == b.s("id"))
                .map(|r| r.n("source_id"))
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        })
        .max()
        .unwrap_or_default();
    for (i, b) in s.periods.iter().enumerate() {
        let id = b.s("id");
        let label = b.s("label");
        let mut sources = BTreeMap::<i64, usize>::new();
        let mut n = 0;
        let mut mapped = 0;
        for r in s.archive.records.iter().filter(|r| r.s("date_band") == id) {
            n += 1;
            mapped += usize::from(r.mapped());
            *sources.entry(r.n("source_id")).or_default() += 1;
        }
        let mut counts: Vec<_> = sources.values().copied().collect();
        counts.sort_unstable_by(|a, b| b.cmp(a));
        let top = counts.iter().take(3).sum::<usize>();
        let brief = format!(
            "{label} · {} records · {} in top 3 · {} mapped",
            number(n),
            number(top),
            number(mapped)
        );
        let on = s.band == id;
        write!(
            head,
            r#"<th scope="col" data-period-key="{id}"><button type="button" data-compare="{id}" data-brief="{}" aria-pressed="{on}" aria-label="{label}, {} sources, {} of {n} records in the top three, {mapped} mapped">{:02}</button></th>"#,
            esc(&brief),
            counts.len(),
            top,
            i + 1
        )?;
        for (k, (value, total)) in [(counts.len(), peak), (top, n), (mapped, n)]
            .into_iter()
            .enumerate()
        {
            let display = if n == 0 {
                "–".to_owned()
            } else if k == 0 {
                number(value)
            } else {
                percent(value as i64, n as i64)
            };
            write!(
                rows[k],
                r#"<td data-period-key="{id}" style="--level:{:.3}%">{display}<i></i></td>"#,
                ratio(value, total) * 100.
            )?;
        }
    }
    let missing = s
        .archive
        .records
        .iter()
        .filter(|r| r.year().is_none())
        .count();
    let mut out = format!(
        r#"<section class="diversity" aria-label="Source diversity across all dated periods"><header><b>SOURCE DIVERSITY</b><small>ALL PERIODS</small></header><table><thead><tr>{head}</tr></thead><tbody>"#
    );
    for (k, (label, row)) in ["Active sources", "Top 3 share", "Mapped share"]
        .iter()
        .zip(rows)
        .enumerate()
    {
        write!(
            out,
            r#"<tr><th colspan="6">{label}</th></tr><tr class="metric-{k}">{row}</tr>"#
        )?;
    }
    write!(
        out,
        r#"</tbody></table><p data-default="{} undated records excluded.">{0} undated records excluded.</p></section>"#,
        number(missing)
    )?;
    Ok(out)
}
