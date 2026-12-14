use crate::catalog::Catalog;
use anyhow::Result;
use askama::Template;
use serde_json::{Value as V, json};
use std::fmt::Write;
pub const ORIGIN: &str = "https://ausfigures.com";
pub const DESCRIPTION: &str = "Source-grounded public-text archive of Australian supernatural humanoid narratives, encounters, apparitions, legends, and retellings.";
pub const STATIC_PATHS: [&str; 12] = [
    "/",
    "/dashboard",
    "/density",
    "/source",
    "/about",
    "/figures",
    "/data",
    "/cite",
    "/sources",
    "/terms",
    "/contact",
    "/privacy",
];
pub const FEATURED: [&str; 4] = [
    "/figures/yowie",
    "/figures/hairy-man",
    "/figures/fishers-ghost",
    "/figures/bunyip",
];
pub const REPO: &str = "https://github.com/dpan538/australian-humanoid-supernatural-texts";
pub const TITLE: &str =
    "Australian Public Text Archive of Supernatural Humanoid Narratives and Encounters";

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}
pub fn number(value: impl ToString) -> String {
    let text = value.to_string();
    let mut out = String::new();
    for (i, c) in text.char_indices() {
        if i > 0 && (text.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
pub fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_owned();
    }
    let s = s.chars().take(n.saturating_sub(1)).collect::<String>();
    format!("{}…", s.trim_end())
}
pub fn ratio(n: i64, total: i64) -> f64 {
    n as f64 / (total.max(1) as f64)
}
pub fn percent(n: i64, total: i64) -> String {
    format!("{:.1}%", ratio(n, total) * 100.)
}
pub fn ordinal(n: usize) -> String {
    format!("{n:02}")
}
pub fn js_value(v: &V) -> String {
    v.to_string()
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

#[derive(Template)]
#[template(path = "page.html")]
struct Page<'a> {
    title: &'a str,
    path: &'a str,
    description: &'a str,
    route: &'a str,
    index: bool,
    split_view: bool,
    body: &'a str,
    structured: String,
    theme: &'a str,
}
pub fn page(c: &Catalog, path: &str, title: &str, description: &str, body: &str) -> Result<String> {
    let canonical = format!("{ORIGIN}{path}");
    let route = match path.split('/').nth(1).unwrap_or_default() {
        "" => "map",
        s => s,
    };
    let index = STATIC_PATHS.contains(&path) || FEATURED.contains(&path);
    let mut graph = vec![
        json!({"@type":"WebPage","name":title,"description":description,"url":canonical,
        "inLanguage":"en-AU","isPartOf":{"@id":format!("{ORIGIN}/#website")}}),
    ];
    if index {
        graph.push(json!({"@type":"WebSite","@id":format!("{ORIGIN}/#website"),"name":"AusFigures",
            "url":ORIGIN,"alternateName":TITLE,"creator":{"@type":"Person","name":"Dai Pan"},"description":DESCRIPTION,
            "inLanguage":"en-AU","potentialAction":{"@type":"SearchAction","target":format!("{ORIGIN}/figures?q={{search_term_string}}"),"query-input":"required name=search_term_string"}}));
        if path == "/data" || path == "/" {
            graph.push(json!({"@type":"Dataset","name":TITLE,"url":format!("{ORIGIN}/data"),"description":DESCRIPTION,
                "dateModified":&c.d.generated_at[..10],"license":format!("{REPO}/blob/main/LICENSE.md"),
                "creator":{"@type":"Person","name":"Dai Pan"},"spatialCoverage":"Australia",
            "temporalCoverage":format!("{}/{}",c.d.summary["earliest_year"],c.d.summary["latest_year"]),
            "measurementTechnique":"Publication-year counts, reviewed geocoding and exploratory retrieval on eligible public titles and excerpts",
            "subjectOf":format!("{ORIGIN}/data/methods.json"),"variableMeasured":["Public records","Mapped records"],
                "distribution":{"@type":"DataDownload","encodingFormat":"application/json","contentUrl":format!("{ORIGIN}/data/frontend-data.json")}}));
        }
    }
    Ok(Page {
        title,
        path,
        description,
        body,
        index,
        route,
        theme: include_str!("../assets/theme.js"),
        split_view: body.contains("mobile-archive-shell"),
        structured: js_value(&json!({"@context":"https://schema.org","@graph":graph})),
    }
    .render()?)
}
#[derive(Template)]
#[template(path = "toolbar.html")]
struct Toolbar<'a> {
    route: &'a str,
}
pub fn navigation(route: &str) -> String {
    let nav = include_str!("../templates/navigation.html");
    let attr = format!("class=\"mobile-archive-link\" data-nav-view=\"{route}\"");
    nav.replace(&attr,&format!("class=\"mobile-archive-link is-active\" data-nav-view=\"{route}\" aria-current=\"page\""))
}
pub fn dock(route: &str) -> &'static str {
    match route {
        "map" => include_str!("../templates/dock-map.html"),
        "density" => include_str!("../templates/dock-density.html"),
        "dashboard" => include_str!("../templates/dock-dashboard.html"),
        "source" => include_str!("../templates/dock-source.html"),
        "figures" => include_str!("../templates/dock-figures.html"),
        "about" => include_str!("../templates/dock-about.html"),
        _ => include_str!("../templates/dock-records.html"),
    }
}
pub fn terminal(route: &str, desktop: &str, mobile: &str) -> Result<String> {
    let mut out = String::with_capacity(desktop.len() + mobile.len() + 4500);
    let toolbar = Toolbar {
        route: &route.to_uppercase(),
    }
    .render()?;
    let nav = navigation(route);
    let dock = dock(route);
    write!(
        out,
        r#"<div class="terminal-shell mobile-archive-shell mobile-view-{route}"><div class="noise-layer" aria-hidden="true"></div>{toolbar}<section aria-label="AusFigures {route} mobile view" class="mobile-archive-page">{mobile}</section>{nav}</div><div class="terminal-shell desktop-shell"><div class="noise-layer" aria-hidden="true"></div><div class="terminal-stage"><section aria-label="{route} data view" class="view-area view-area-{route}">{desktop}</section>{dock}</div></div>"#
    )?;
    Ok(out)
}

pub const TONES: [&str; 6] = ["mint", "coral", "sky", "lime", "lavender", "yellow"];
pub fn card(
    id: &str,
    class: &str,
    tone: &str,
    eyebrow: &str,
    title: &str,
    value: &str,
    content: &str,
) -> String {
    format!(
        r#"<article class="mobile-expand-card {class}" data-card-id="{id}" data-tone="{tone}"><button aria-controls="panel-{id}" aria-expanded="false" class="mobile-expand-trigger" type="button"><span class="mobile-expand-title"><small>{}</small><b>{}</b></span><strong>{}</strong><i aria-hidden="true" class="mobile-expand-icon"><svg focusable="false" viewBox="0 0 24 24"><path d="m6.5 9 5.5 5.5L17.5 9"></path></svg></i></button><div aria-hidden="true" class="mobile-expand-panel" id="panel-{id}" inert role="region" style="height:0;opacity:0"><div class="mobile-expand-content">{content}</div></div></article>"#,
        esc(eyebrow),
        esc(title),
        esc(value)
    )
}
