//! Density comparisons use the same unrounded counts in each edition.
use super::{Catalog, FAMILY_STYLE, Row, Studies, family};
use crate::{data::Fields, html::*};
use anyhow::Result;
use serde_json::Value as V;
use std::fmt::Write;

// Pack each new disc against an existing perimeter. Score in an elliptical
// frame to leave space for the facing index without distorting circle areas.
fn pack(rows: &[Row]) -> Vec<(f64, f64, f64)> {
    let mut circles = Vec::new();
    for row in rows {
        let r = 100. * ratio(row.value, rows[0].value).sqrt();
        let (mut x, mut y, mut best) = (0., 0., f64::INFINITY);
        for &(a, b, r0) in &circles {
            for step in 0..96 {
                let angle = std::f64::consts::TAU * step as f64 / 96.;
                let d: f64 = r0 + r + 4.;
                let (u, v): (f64, f64) = (a + d * angle.cos(), b + d * angle.sin());
                let score = (u + 88.).powi(2) + ((v - 64.) * 1.26).powi(2);
                if score >= best
                    || circles.iter().any(|&(cx, cy, cr): &(f64, f64, f64)| {
                        (cx - u).hypot(cy - v) < cr + r + 3.9
                    })
                {
                    continue;
                }
                (x, y, best) = (u, v, score);
            }
        }
        circles.push((x, y, r));
    }
    circles
}
pub(super) fn discs(rows: &[Row]) -> Result<String> {
    let circles = pack(rows);
    let mut left = 0f64;
    let mut top = 0f64;
    let mut right = 0f64;
    let mut bottom = 0f64;
    for &(x, y, r) in &circles {
        left = left.min(x - r - 10.);
        right = right.max(x + r + 10.);
        top = top.min(y - r - 10.);
        bottom = bottom.max(y + r + 10.);
    }
    let mut out = format!(
        r#"<div class="frequency"><div class="bubble-stage"><div class="bubble-modes" role="group" aria-label="Size circles by"><button type="button" data-area="public" aria-pressed="true">Public</button><button type="button" data-area="mapped" aria-pressed="false">Mapped</button><span>Top {} by public volume</span></div>
    <svg class="bubble-pack" viewBox="{left} {top} {} {}" role="group" aria-label="Figure frequencies on a common area scale">"#,
        rows.len(),
        right - left,
        bottom - top
    );
    let mut index = String::new();
    for (i, (row, &(x, y, r))) in rows.iter().zip(&circles).enumerate() {
        let name = esc(&row.label);
        let slug = esc(&row.slug);
        let (n, m) = (number(row.value), number(row.mapped));
        let mapped = 100. * ratio(row.mapped, rows[0].value).sqrt();
        let label = if i < 3 {
            format!(r#"<text y="6">{name}</text>"#)
        } else {
            String::new()
        };
        let rank = i + 1;
        let tone = i % 6;
        let aria = format!("{name}, {n} public records, {m} mapped");
        write!(
            out,
            r#"<g class="bubble hue-{tone}" data-figure="{slug}" transform="translate({x:.2} {y:.2})" role="button" tabindex="0" aria-label="{aria}"><title>{aria}</title><circle class="outline" r="{r:.3}"/><circle class="fill" r="{r:.3}" data-mapped="{mapped:.3}"/>{label}</g>"#
        )?;
        write!(
            index,
            r#"<button class="hue-{tone}" type="button" data-figure="{slug}" aria-label="Open {aria}"{}><small>{rank:02}</small><strong>{name}</strong><span class="volume-public">{n}</span><span class="volume-mapped">{m}</span><span aria-hidden="true">↗</span></button>"#,
            if i >= 8 { " hidden" } else { "" }
        )?;
    }
    write!(
        out,
        r#"</svg><div class="bubble-note">Select a circle or name to open a figure.</div></div>
    <div class="bubble-index"><div class="bubble-heading"><span>Figure</span><span>Public</span><span>Mapped</span></div>
    <div class="disc-field">{index}</div>
    <div class="bubble-pager"><button type="button" aria-label="Previous ranks" data-page="-1">←</button><span aria-live="polite">1–8 of {}</span><button type="button" aria-label="Next ranks" data-page="1">→</button></div></div></div>"#,
        rows.len()
    )?;
    Ok(out)
}

fn share(n: i64, total: i64) -> String {
    if n > 0 && ratio(n, total) < 0.001 {
        "&lt;0.1%".into()
    } else {
        percent(n, total)
    }
}
fn swatch(r: &Row) -> String {
    let style = &FAMILY_STYLE[&r.slug];
    format!("--day:{};--night:{}", style.s("stroke"), style.s("fill"))
}

pub(super) fn rings(rows: &[Row]) -> Result<String> {
    let total = rows.iter().map(|r| r.value).sum();
    let mapped = rows.iter().map(|r| r.mapped).sum();
    let mut out =
        String::from(r#"<div class="compare-pair" data-link-chart><div class="source-rings">"#);
    for (label, sum) in [("Public", total), ("Mapped", mapped)] {
        write!(
            out,
            r#"<div class="source-ring"><svg viewBox="0 0 100 100" aria-hidden="true"><g transform="rotate(-90 50 50)">"#
        )?;
        let mut offset = 0;
        for r in rows {
            let value = if label == "Public" { r.value } else { r.mapped };
            if value > 0 {
                write!(
                    out,
                    r#"<circle data-key="{}" style="{}" cx="50" cy="50" r="41" pathLength="{sum}" stroke-dasharray="{value} {sum}" stroke-dashoffset="-{offset}"/>"#,
                    esc(&r.slug),
                    swatch(r)
                )?;
            }
            offset += value;
        }
        write!(
            out,
            r#"</g></svg><div>{label}<strong>{}</strong></div></div>"#,
            number(sum)
        )?;
    }
    out.push_str(r#"</div><table class="compare-values"><thead><tr><th scope="col">Source family</th><th scope="col">Public</th><th scope="col">Mapped</th></tr></thead><tbody>"#);
    for r in rows {
        write!(
            out,
            r#"<tr data-key="{}" style="{}"><th scope="row"><button type="button" aria-pressed="false"><i></i>{}</button></th>
            <td><span class="volume-public">{}</span> <small>{}</small></td><td><span class="volume-mapped">{}</span> <small>{}</small></td></tr>"#,
            esc(&r.slug),
            swatch(r),
            esc(&r.label),
            number(r.value),
            share(r.value, total),
            number(r.mapped),
            share(r.mapped, mapped)
        )?;
    }
    out.push_str("</tbody></table></div>");
    Ok(out)
}

// Use the same boundaries as the atlas. Labels for small territories sit offshore.
pub(super) fn regions(rows: &[Row]) -> Result<String> {
    let shapes: Vec<V> = serde_json::from_str(include_str!("../../data/state-shapes.json"))?;
    let peak = rows
        .iter()
        .filter(|r| crate::STATES.contains(&r.slug.as_str()))
        .map(|r| r.value)
        .max()
        .unwrap_or(0);
    let mut out = String::from(
        r#"<div class="compare-pair area-pair" data-link-chart><div class="region-plot"><svg viewBox="30 20 980 680" aria-hidden="true">"#,
    );
    for shape in shapes {
        let code = shape.s("code");
        let n = rows.iter().find(|r| r.slug == code).map_or(0, |r| r.value);
        write!(
            out,
            r#"<path data-key="{code}" d="{}" style="--depth:{:.2}%"/>"#,
            shape.s("d"),
            ratio(n, peak) * 100.
        )?;
    }
    out.push_str(r#"<path class="callout" d="M794 526 L878 555 H912 M705 550 L825 605 H854"/>"#);
    for (code, x, y) in [
        ("WA", 240, 335),
        ("NT", 482, 209),
        ("SA", 521, 408),
        ("QLD", 736, 293),
        ("NSW", 758, 462),
        ("VIC", 897, 605),
        ("ACT", 955, 555),
        ("TAS", 726, 641),
    ] {
        write!(
            out,
            r#"<text data-key="{code}" x="{x}" y="{y}">{code}</text>"#
        )?;
    }
    write!(
        out,
        r#"</svg><div class="map-key">0 <i></i> {} public records</div></div><table class="compare-values"><thead><tr><th scope="col">Region</th><th scope="col">Public</th><th scope="col">Mapped</th><th scope="col">Map rate</th></tr></thead><tbody>"#,
        number(peak)
    )?;
    for r in rows
        .iter()
        .filter(|r| crate::STATES.contains(&r.slug.as_str()))
        .chain(
            rows.iter()
                .filter(|r| !crate::STATES.contains(&r.slug.as_str())),
        )
    {
        let name = esc(&r.label);
        if crate::STATES.contains(&r.slug.as_str()) {
            write!(
                out,
                r#"<tr data-key="{}"><th scope="row"><button type="button" aria-pressed="false">{name}</button></th>"#,
                r.slug
            )?;
        } else {
            write!(out, r#"<tr class="unplaced"><th scope="row">{name}</th>"#)?;
        }
        write!(
            out,
            r#"<td class="volume-public">{}</td><td class="volume-mapped">{}</td><td>{}</td></tr>"#,
            number(r.value),
            number(r.mapped),
            share(r.mapped, r.value)
        )?;
    }
    out.push_str("</tbody></table></div>");
    Ok(out)
}

// First value is the whole corpus, then one value per band (including undated).
// No membership lists, vectors or source snippets are sent to the chart.
fn series(counts: &[i64]) -> String {
    std::iter::once(counts.iter().sum::<i64>())
        .chain(counts.iter().copied())
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}
pub(super) fn cross(
    c: &Catalog,
    studies: &Studies,
    sources: &[Row],
    original: &str,
) -> Result<String> {
    if studies.groups.is_empty() {
        return Ok(original.into());
    }
    let bands = &c.d.date_bands;
    let mut out = String::from(
        r#"<div class="cross-tools"><select aria-label="Comparison" data-cross-view><option value="cluster">Text clusters × sources</option><option value="figure">Figures × periods</option></select><select aria-label="Archive period" data-cross-band><option>All periods</option>"#,
    );
    for band in bands {
        write!(out, "<option>{}</option>", esc(band.s("label")))?;
    }
    out.push_str(r#"</select><select aria-label="Cell values" data-cross-unit><option>Records</option><option aria-label="Share within source">Share (%)</option></select></div>
    <div class="cross-model"><p aria-live="polite" class="cross-summary"></p><div class="matrix-scroll" tabindex="0" role="region" aria-label="Cluster and source comparison" aria-describedby="source-reading">
    <table class="cluster-sources"><thead><tr><th scope="col">Text clusters<small>Analysed / public</small></th>"#);
    let mut totals = vec![vec![0; bands.len()]; sources.len()];
    let mut cells = vec![totals.clone(); studies.groups.len()];
    for (group, g) in studies.groups.iter().enumerate() {
        for id in &g.ids {
            let r = c.ids[id];
            let key = family(r.s("source_type"));
            let col = sources
                .iter()
                .position(|s| s.slug == key)
                .expect("source in density breakdown");
            let k = bands
                .iter()
                .position(|b| b.s("id") == r.s("date_band"))
                .expect("record has a period");
            cells[group][col][k] += 1;
            totals[col][k] += 1;
        }
    }
    for (i, r) in sources.iter().enumerate() {
        let base: Vec<_> = bands
            .iter()
            .map(|b| r.bands.get(b.s("id")).copied().unwrap_or_default())
            .collect();
        let short = match r.slug.as_str() {
            "repository" => "Archive",
            "modern_web" => "Modern web",
            "public_domain" => "Public domain",
            "institutions" => "Institution",
            "academic" => "Academic",
            "community" => "Community",
            _ => &r.label,
        };
        write!(
            out,
            r#"<th scope="col" aria-label="{}">{short}<small data-sample="{}" data-base="{}">{} / {}</small></th>"#,
            esc(&r.label),
            series(&totals[i]),
            series(&base),
            number(totals[i].iter().sum::<i64>()),
            number(r.value)
        )?;
    }
    out.push_str("</tr></thead><tbody>");
    for (g, row) in studies.groups.iter().zip(cells) {
        write!(out, r#"<tr><th scope="row">{}</th>"#, esc(&g.label))?;
        for cell in row {
            write!(
                out,
                r#"<td data-series="{}">{}</td>"#,
                series(&cell),
                number(cell.iter().sum::<i64>())
            )?;
        }
        out.push_str("</tr>");
    }
    write!(
        out,
        r#"</tbody></table></div><p class="cross-note" id="source-reading">Colour and percentages show the share of analysed texts within each source. A dash means no texts were analysed.</p></div>
    <div class="cross-original" hidden><p>Public records by figure and period. Totals include undated records.</p><div class="matrix-scroll" tabindex="0" role="region" aria-label="Figure by period heatmap">{original}</div></div>"#
    )?;
    Ok(out)
}
