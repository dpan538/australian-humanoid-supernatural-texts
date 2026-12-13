//! Geometry for three linked views of the public register. Both cumulative
//! paths use the register's public-volume order, including tied sources.
use crate::{STATES, data::Fields, html::*, sources::Register};
use anyhow::Result;
use askama::Template;
use serde_json::json;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Template)]
#[template(path = "source-plots.html")]
struct Plots {
    parallels: String,
    options: String,
    curves: String,
    scatter: String,
    regions: String,
    values: String,
    families: String,
    share: String,
    rate: String,
    first: usize,
    singles: usize,
}
fn x(n: usize, maximum: usize) -> f64 {
    56. + 282. * (n.max(1) as f64).ln() / (maximum.max(2) as f64).ln()
}
fn y(k: usize, n: usize) -> f64 {
    216. - 196. * k as f64 / n.max(1) as f64
}
fn pct(k: usize, n: usize) -> String {
    percent(k as i64, n as i64)
}
fn axes(max: usize, ticks: &[usize], title: &str) -> Result<String> {
    let mut svg = String::new();
    for t in [0, 25, 50, 75, 100] {
        let row = y(t, 100);
        write!(
            svg,
            r#"<path class="lab-grid" d="M56 {row}H338"/><text x="33" y="{}" text-anchor="end">{t}%</text>"#,
            row + 4.
        )?;
    }
    for &n in ticks.iter().filter(|&&n| n <= max) {
        let col = x(n, max);
        write!(
            svg,
            r#"<path class="lab-grid" d="M{col:.2} 20V216"/><text x="{col:.2}" y="239" text-anchor="middle">{}</text>"#,
            number(n)
        )?;
    }
    write!(
        svg,
        r#"<text x="190" y="254" text-anchor="middle">{title}</text>"#
    )?;
    Ok(svg)
}
pub(super) fn render(reg: &Register, parallels: &str) -> Result<String> {
    let entries = &reg.entries;
    let n = entries.len();
    let total: usize = entries.iter().map(|e| e.rows.len()).sum();
    let peak = entries[0].rows.len();
    let first = n.min(5);
    let head: usize = entries.iter().take(first).map(|e| e.rows.len()).sum();
    let mut archive = [0usize; 8];
    let mut profiles = Vec::new();
    for e in entries {
        let mut profile = [0usize; 8];
        for r in e.rows.iter().filter(|r| r.mapped()) {
            let Some(k) = STATES.iter().position(|s| *s == r.s("state_territory")) else {
                anyhow::bail!("Mapped record {} has no state", r.id());
            };
            profile[k] += 1;
            archive[k] += 1;
        }
        profiles.push(profile);
    }
    let mapped = archive.iter().sum::<usize>();
    let mut opts = String::new();
    let mut lines = [String::new(), String::new()];
    let (mut acc, mut geo) = (0, 0);
    let mut values = vec![];
    let mut groups = BTreeMap::<(usize, usize), Vec<usize>>::new();
    for (i, e) in entries.iter().enumerate() {
        let rows = e.rows.len();
        let marks = profiles[i].iter().sum::<usize>();
        let rank = i + 1;
        acc += rows;
        geo += marks;
        let col = x(rank, n);
        let y1 = y(acc, total);
        let y2 = y(geo, mapped);
        for (line, pos) in lines.iter_mut().zip([y1, y2]) {
            let key = if i == 0 { 'M' } else { 'L' };
            write!(line, "{key}{col:.2} {pos:.2}")?;
        }
        write!(
            opts,
            r#"<option value="{}">{rank:02} / {} · {}</option>"#,
            e.id(),
            esc(e.name()),
            esc(&e.kind)
        )?;
        let colour = e.style.s("fill");
        groups.entry((rows, marks)).or_default().push(i);
        let regions=profiles[i].iter().zip(archive).map(|(&v,t)|{
            let rate=100.*v as f64/marks.max(1) as f64;
            json!({"x":43.+rate*2.43,"share":pct(v,marks),"count":v,"delta":rate-100.*t as f64/mapped.max(1) as f64})
        }).collect::<Vec<_>>();
        values.push(json!({"id":e.id(),"name":e.name(),"type":e.kind,"family":e.style.s("label"),"ink":colour,
        "n":rows,"mapped":marks,"rate":pct(marks,rows),"regions":regions,
        "rankX":col,"y1":y1,"y2":y2,"cumulative":[pct(acc,total),pct(geo,mapped)],
        "point":[x(rows,peak),y(marks,rows)],"undated":e.rows.iter().filter(|r|r.year().is_none()).count()}));
    }
    let mut curves = axes(n, &[1, 2, 5, 10, 25, 50, 100, n], "SOURCE RANK")?;
    let mut scatter = axes(peak, &[1, 3, 10, 30, 100, 300, 1000], "PUBLIC RECORDS")?;
    for (line, code) in lines.iter().zip(["a", "b"]) {
        write!(
            curves,
            r#"<path class="lab-area lab-{code}" d="{line}V216H56Z"/><path class="lab-trace lab-{code}" pathLength="1" d="{line}"/>"#
        )?;
    }
    for (i, item) in values.iter().enumerate() {
        let pos = x(i + 1, n);
        let y1 = item["y1"].as_f64().unwrap();
        if i < 10 || [24, 49, 99, n - 1].contains(&i) {
            write!(
                curves,
                r#"<circle class="lab-node lab-a" cx="{pos:.2}" cy="{y1:.2}" r="2.2"/>"#
            )?;
        }
        let left = if i == 0 { 43. } else { (x(i, n) + pos) / 2. };
        let right = if i + 1 == n {
            338.
        } else {
            (x(i + 2, n) + pos) / 2.
        };
        write!(
            curves,
            r#"<rect class="rank-pick" data-pick="{i}" x="{left:.3}" width="{:.3}" y="12" height="212"/>"#,
            right - left
        )?;
    }
    write!(
        scatter,
        r#"<path d="M56 {:.2}H338" class="lab-average"/>"#,
        y(mapped, total)
    )?;
    let mut groups = groups.into_iter().collect::<Vec<_>>();
    groups.sort_by_key(|(_, group)| std::cmp::Reverse(group.len()));
    for ((count, hits), ids) in groups {
        let (cx, cy) = (x(count, peak), y(hits, count));
        let k = ids.len();
        let r = 3.3 + 1.65 * (k as f64).log2();
        let list = ids
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(" ");
        let name = if k > 1 {
            format!("{k} sources")
        } else {
            esc(entries[ids[0]].name())
        };
        let tone = entries[ids[0]].style.s("fill");
        let kind = if count < 5 { "sparse" } else { "full" };
        write!(
            scatter,
            r#"<g class="lab-point {kind}" data-pick="{list}" transform="translate({cx:.2} {cy:.2})" style="--tone:{tone}"><title>{name} · {hits} / {count} mapped</title><circle r="{}" fill="transparent"/>"#,
            r.max(6.)
        )?;
        if k == 1 {
            write!(scatter, r#"<circle class="single" r="{r}"/>"#)?;
        } else {
            // One segmented ring at the true (n, mapped) coordinate, without jitter.
            let mut colors = BTreeMap::new();
            for i in ids {
                *colors.entry(entries[i].style.s("fill")).or_insert(0usize) += 1
            }
            let mut offset = 0;
            for (color, num) in colors {
                write!(
                    scatter,
                    r#"<circle fill="none" r="{r:.2}" stroke="{color}" stroke-width="2.5" pathLength="{k}" stroke-dasharray="{num} {k}" stroke-dashoffset="-{offset}"/>"#
                )?;
                offset += num;
            }
            if k >= 5 {
                write!(scatter, r#"<text y="3" text-anchor="middle">{k}</text>"#)?;
            }
        }
        scatter.push_str("</g>");
    }
    let mut regions = String::new();
    for tick in [0, 25, 50, 75, 100] {
        let pos = 43. + 2.43 * tick as f64;
        write!(
            regions,
            r#"<path class="lab-grid" d="M{pos} 12V216"/><text x="{pos}" y="235" text-anchor="middle">{tick}%</text>"#
        )?;
    }
    regions
        .push_str(r#"<text x="165" y="254" text-anchor="middle">SHARE OF MAPPED RECORDS</text>"#);
    let mut order = [0, 1, 2, 3, 4, 5, 6, 7];
    order.sort_by_key(|&i| std::cmp::Reverse(archive[i]));
    for (k, i) in order.into_iter().enumerate() {
        let pos = 43. + 243. * archive[i] as f64 / mapped.max(1) as f64;
        write!(
            regions,
            r#"<g transform="translate(0 {})" data-state-index="{i}" data-label="{}" data-overall="{}"><title></title><text x="34" y="4" text-anchor="end">{}</text><path class="lab-grid" d="M43 0H286"/><line class="lab-link" x1="{pos:.2}" x2="{pos:.2}"/><path class="lab-diamond" d="M{pos:.2} -5l5 5-5 5-5-5Z"/><circle class="lab-state" r="4"/><text class="lab-state-share" x="353" y="4" text-anchor="end"></text></g>"#,
            24 + k * 26,
            STATES[i],
            pct(archive[i], mapped),
            STATES[i]
        )?;
    }
    let mut families = String::new();
    for f in &reg.families {
        write!(
            families,
            r#"<span><i style="--tone:{}"></i>{}</span>"#,
            f.style.s("fill"),
            esc(&f.title)
        )?;
    }
    Ok(Plots {
        parallels: parallels.to_owned(),
        options: opts,
        curves,
        scatter,
        regions,
        families,
        values: js_value(&json!(values)),
        share: pct(head, total),
        first,
        rate: pct(mapped, total),
        singles: entries.iter().filter(|e| e.rows.len() == 1).count(),
    }
    .render()?)
}
