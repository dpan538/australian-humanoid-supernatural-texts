//! The console has three existing views and seven scopes (whole corpus or
//! one of the six published time cutters). Store each view as a compressed
//! fragment so a change of scope does not require any client-side analytics.
use crate::{
    catalog::{Catalog, FAMILIES, FAMILY_STYLE, family},
    dashboard_charts, dashboard_sources,
    data::{Data, Fields},
    html::*,
    network,
    site::Bundle,
};
use anyhow::Result;
use askama::Template;
use serde_json::Value as V;
use std::fmt::Write;

const MODES: [&str; 3] = ["records", "locations", "sources"];
pub(crate) fn ratio(value: usize, total: usize) -> f64 {
    value as f64 / total.max(1) as f64
}
pub(crate) fn pc(value: usize, total: usize) -> usize {
    (ratio(value, total) * 100.).round() as usize
}

pub struct Family {
    pub id: &'static str,
    pub label: &'static str,
    pub n: usize,
    pub years: Option<(i64, i64)>,
    pub counts: Vec<usize>,
}
pub struct Scope<'a> {
    pub band: &'a str,
    pub archive: &'a Data,
    pub label: &'a str,
    pub periods: Vec<&'a V>,
    pub rows: Vec<&'a V>,
    pub mapped: usize,
    pub families: Vec<Family>,
}
impl<'a> Scope<'a> {
    pub fn new(d: &'a Data, band: &'a str) -> Self {
        let periods = d
            .date_bands
            .iter()
            .filter(|b| b.s("id") != "undated")
            .collect::<Vec<_>>();
        let label = periods
            .iter()
            .find(|b| b.s("id") == band)
            .map(|b| b.s("label"))
            .unwrap_or("complete archive");
        let rows = d
            .records
            .iter()
            .filter(|r| band == "all" || r.s("date_band") == band)
            .collect::<Vec<_>>();
        let mut families = FAMILIES
            .iter()
            .map(|&id| Family {
                id,
                label: FAMILY_STYLE[id].s("label"),
                n: 0,
                years: None,
                counts: vec![0; periods.len()],
            })
            .collect::<Vec<_>>();
        let mut mapped = 0;
        for r in &rows {
            mapped += usize::from(r.mapped());
            let id = family(r.s("source_type"));
            let f = families.iter_mut().find(|f| f.id == id).unwrap();
            f.n += 1;
            if let Some(y) = r.year() {
                let (a, b) = f.years.unwrap_or((y, y));
                f.years = Some((a.min(y), b.max(y)));
            }
            if let Some(i) = periods.iter().position(|b| b.s("id") == r.s("date_band")) {
                f.counts[i] += 1;
            }
        }
        families.sort_by(|a, b| b.n.cmp(&a.n).then(a.label.cmp(b.label)));
        Self {
            archive: d,
            band,
            label,
            periods,
            rows,
            mapped,
            families,
        }
    }
    pub fn total(&self) -> usize {
        self.rows.len()
    }
    pub fn active(&self) -> usize {
        self.families.iter().filter(|f| f.n > 0).count()
    }
    fn panel(&self, index: usize, wide: bool, topics: &str) -> Result<String> {
        let mode = MODES[index];
        let heading = ["RECORDS", "GEO FIELD", "SOURCE FIELD"][index];
        let time_heading = format!(
            "TIME CUTTER / {}",
            if self.band == "all" {
                "ALL PUBLIC RECORDS"
            } else {
                self.label
            }
        );
        let mut bands = String::new();
        for (i, b) in self.periods.iter().enumerate() {
            let id = b.s("id");
            let label = b.s("label");
            let n = b.n("record_count");
            let selected = id == self.band;
            let on = if selected { " active" } else { "" };
            let mark = if n > 0 { "lit" } else { "" };
            let action = if selected { "Clear" } else { "Show" };
            write!(
                bands,
                r#"<button type="button" class="{mark}{on}" data-band="{id}" aria-pressed="{selected}" aria-label="{action} {label} records" title="{label}: {n} archive records"><b class="time-cutter-number">{}</b><small class="time-cutter-period">{label}</small><em class="time-cutter-count">{}<span> records</span></em></button>"#,
                i + 1,
                number(n)
            )?;
        }
        let field_name = ["Records", "Geography", "Sources"][index];
        let action = if wide { "Collapse" } else { "Expand" };
        let control = format!(
            r#"<button type="button" aria-expanded="{wide}" aria-label="{action} {field_name}" class="dashboard-expand-control dashboard-expand-right dashboard-expand-inline">{}</button>"#,
            if wide { "×" } else { "&lt;" }
        );
        let mut field = match mode {
            "records" => dashboard_charts::records(self, wide)?,
            "locations" => dashboard_charts::geo(self, wide)?,
            _ => dashboard_sources::render(self, wide)?,
        };
        if wide && (mode == "sources" || mode == "records") && !topics.is_empty() {
            field.insert_str(0,r#"<button type="button" class="topic-jump">Narrative clusters &amp; peak years ↓</button>"#);
            field.push_str(topics)
        }
        Ok(Console {
            mode,
            band: self.band,
            heading,
            time_heading,
            field_name,
            scope_label: self.label,
            bands,
            control,
            field,
            totals: [self.total(), self.mapped, self.active()],
            status: if wide { "is-expanded" } else { "" },
            classes: MODES.map(|t| if t == mode { "active" } else { "" }),
            pressed: MODES.map(|t| t == mode),
        }
        .render()?)
    }
}
#[derive(Template)]
#[template(path = "dashboard-console.html")]
struct Console<'a> {
    mode: &'a str,
    band: &'a str,
    heading: &'a str,
    status: &'a str,
    totals: [usize; 3],
    pressed: [bool; 3],
    classes: [&'a str; 3],
    control: String,
    time_heading: String,
    field_name: &'a str,
    scope_label: &'a str,
    bands: String,
    field: String,
}
#[derive(Template)]
#[template(path = "dashboard-mobile.html")]
struct Mobile<'a> {
    diversity: String,
    total: String,
    mapped: String,
    matrix: String,
    columns: String,
    treemap: String,
    inner: String,
    outer: String,
    period: &'a str,
    period_count: String,
    family: &'a str,
    family_count: String,
    figure: &'a str,
    figure_count: String,
}
fn mobile(c: &Catalog, s: &Scope) -> Result<String> {
    let lead =
        c.d.date_bands
            .iter()
            .rev()
            .max_by_key(|b| b.n("record_count"))
            .unwrap();
    let fig = &c.figures[0];
    let family = &s.families[0];
    let mut columns = String::new();
    for b in &c.d.date_bands {
        let n = b.n("record_count") as f64;
        let volume = n / lead.n("record_count").max(1) as f64;
        let share = b.n("mapped_count") as f64 / n.max(1.);
        write!(
            columns,
            r#"<span style="--analysis-volume:{volume};--analysis-mapped:{share}"><i><em></em></i></span>"#
        )?;
    }
    let mut treemap = String::new();
    for f in c.figures.iter().take(4) {
        let w = ratio(f.rows.len(), fig.rows.len());
        write!(
            treemap,
            r#"<span style="--analysis-height:{}%;--analysis-weight:{}"></span>"#,
            (32. + w * 68.).round(),
            w.max(0.18)
        )?;
    }
    let cells = (ratio(s.mapped, s.total()) * 20.).round() as usize;
    let matrix = r#"<i class="is-filled"></i>"#.repeat(cells) + &"<i></i>".repeat(20 - cells);
    let ring = |n| {
        let share = ratio(n, s.total()) * 100.;
        format!("{share} {}", 100. - share)
    };
    Ok(Mobile {
        diversity: dashboard_sources::diversity(s)?,
        total: number(s.total()),
        mapped: number(s.mapped),
        matrix,
        columns,
        treemap,
        inner: ring(s.families.iter().take(3).map(|f| f.n).sum()),
        outer: ring(family.n),
        period: lead.s("short_label"),
        period_count: number(lead.n("record_count")),
        family: family.label,
        family_count: number(family.n),
        figure: fig.name(),
        figure_count: number(fig.rows.len()),
    }
    .render()?)
}

pub fn publish(b: &Bundle) -> Result<()> {
    let c = b.catalog;
    let d = c.d;
    let left = network::render(d, false)?;
    b.fragment("/parts/dashboard/network/base", &left)?;
    b.fragment("/parts/dashboard/network/wide", &network::render(d, true)?)?;
    for band in std::iter::once("all").chain(
        d.date_bands
            .iter()
            .map(|t| t.s("id"))
            .filter(|&id| id != "undated"),
    ) {
        let scope = Scope::new(d, band);
        for (i, mode) in MODES.iter().enumerate() {
            for wide in [false, true] {
                let right = scope.panel(i, wide, &b.studies.topics)?;
                let size = if wide { "wide" } else { "base" };
                b.fragment(&format!("/parts/dashboard/{mode}/{band}/{size}"), &right)?;
                if band == "all" && *mode == "sources" && !wide {
                    let layout = format!(
                        r#"<div class="dashboard-view" data-dashboard-layout="balanced">{left}{right}</div>"#
                    );
                    let body = terminal(
                        "dashboard",
                        "AusFigures research dashboard",
                        &layout,
                        &format!("{}{}", mobile(c, &scope)?, b.studies.topics),
                    )?;
                    b.primary("/dashboard", "Research Dashboard", &body)?;
                }
            }
        }
    }
    Ok(())
}
