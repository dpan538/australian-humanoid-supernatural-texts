use crate::{
    catalog::{FAMILY_STYLE, NAMES, family, human, profile, tone},
    data::Fields,
    density::{breakdown, truncate},
    html::*,
    site::Bundle,
};
use anyhow::Result;
use askama::Template;
use serde_json::Value as V;
use std::collections::BTreeMap as Map;

#[derive(Template)]
#[template(path = "search.html")]
struct Search {
    count: String,
}
#[derive(Template)]
#[template(path = "record-modal.html")]
struct RecordModal<'a> {
    id: i64,
    position: String,
    region: &'a str,
    prev: i64,
    next: i64,
    tone: &'a str,
    kind: String,
    location: String,
    source: String,
    publicness: String,
    status: String,
    year: String,
    title: String,
    body: String,
    date: &'a str,
    genre: String,
    url: &'a str,
}
#[derive(Template)]
#[template(path = "figure-modal.html")]
struct FigureModal<'a> {
    slug: &'a str,
    position: String,
    prev: &'a str,
    next: &'a str,
    description: &'a str,
    context: &'a str,
    name: &'a str,
    aliases: String,
    reference: &'a str,
    url: &'a str,
    count: String,
    mapped: String,
    first: String,
    span: String,
    region: &'a str,
    source: &'a str,
    narrative: &'a str,
}
pub fn sensitive(r: &V) -> bool {
    [
        "ethics_flag",
        "publicness_code",
        "publicness_level",
        "ingestion_status",
    ]
    .iter()
    .any(|k| {
        let v = r.s(k).to_lowercase();
        [
            "summary",
            "restricted",
            "caution_indigenous_knowledge",
            "sensitive",
        ]
        .iter()
        .any(|w| v.contains(w))
    })
}
pub fn body(r: &V) -> String {
    let src = r.first(&["publication", "source_name"], "a public source");
    let date = if r.s("date_published").is_empty() {
        r.year()
            .map(|y| y.to_string())
            .unwrap_or_else(|| "date unknown".into())
    } else {
        r.s("date_published").to_owned()
    };
    if sensitive(r) {
        return format!(
            "Summary-only public record from {src} ({date}). This card keeps the display at metadata level because the item carries publicness or sensitivity restrictions."
        );
    }
    let mut text = r
        .s("snippet")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        return format!(
            "Public record from {src} ({date}). See the source item for its published context."
        );
    }
    let c = text.chars().next().unwrap();
    let cut = text.split_whitespace().next().is_some_and(|s| {
        s.chars()
            .skip(2)
            .take(s.chars().count().saturating_sub(3))
            .any(|c| matches!(c, '-' | '–'))
    });
    if text.chars().count() > 120 && !text.trim_end_matches('"').ends_with(['.', '!', '?']) {
        text.push('…');
    }
    if c.is_ascii_lowercase() || ",;:)".contains(c) || cut {
        text.insert(0, '…');
    }
    text
}
pub fn kind(r: &V) -> &'static str {
    let code = r.first(
        &[
            "ontology_code",
            "genre",
            "canonical_figure_guess",
            "canonical_figure",
        ],
        "other",
    );
    match code {
        "cryptid_style_apeman" => "Hairy humanoid reports",
        "encounter_account" => "Encounter accounts",
        "apparition_account" | "ghost_legend" => "Ghost / apparition",
        "local_legend" => "Local legends",
        "rumour_account" => "Rumours",
        "traditional_narrative" => "Traditional narratives",
        "spirit_person_narrative" => "Spirit-person narratives",
        "giant_or_ogre_narrative" => "Giant / ogre narratives",
        "descriptive_belief_record" => "Belief records",
        "retelling_or_adaptation" => "Retellings",
        s if s.contains("ghost") || s.contains("apparition") || s.contains("spirit") => {
            "Ghost / apparition"
        }
        s if s.contains("hairy") || s.contains("yow") || s.contains("apeman") => {
            "Hairy humanoid reports"
        }
        s if s.contains("giant") || s.contains("ogre") => "Giant / ogre narratives",
        s if s.contains("retell") || s.contains("adapt") => "Retellings",
        s if s.contains("myth") || s.contains("belief") || s.contains("tradition") => {
            "Traditional narratives"
        }
        _ => "Other typed context",
    }
}
fn top<'a>(values: impl Iterator<Item = &'a str>) -> &'a str {
    let mut count = Map::new();
    for v in values {
        *count.entry(v).or_insert(0) += 1
    }
    count
        .into_iter()
        .rev()
        .max_by_key(|v| v.1)
        .map(|v| v.0)
        .unwrap_or("Unspecified")
}

pub fn publish(b: &Bundle) -> Result<()> {
    let c = b.catalog;
    b.fragment(
        "/parts/search",
        &Search {
            count: format!("{} entries", number(c.search_entries().len())),
        }
        .render()?,
    )?;
    let mut by_state = Map::<&str, Vec<&V>>::new();
    let mut profiles = Map::new();
    let mut by_figure = Map::<String, Vec<&V>>::new();
    for r in &c.d.records {
        let p = profiles
            .entry(r.label())
            .or_insert_with(|| profile(r.label()));
        by_figure.entry(p.s("slug").to_owned()).or_default().push(r);
        if !r.page() {
            continue;
        }
        by_state.entry("").or_default().push(r);
        if r.mapped() {
            by_state.entry(r.s("state_territory")).or_default().push(r);
        }
    }
    for (code, rows) in &mut by_state {
        rows.sort_by_cached_key(|r| {
            (
                r.year().unwrap_or(9999),
                r.s("title").to_lowercase(),
                r.id(),
            )
        });
        let len = rows.len();
        for (i, &r) in rows.iter().enumerate() {
            if code.is_empty() && r.mapped() {
                continue;
            }
            let region = NAMES[*code].as_str().unwrap_or("archive");
            let family = family(r.s("source_type"));
            let modal = RecordModal {
                id: r.id(),
                position: format!("{region} / {} / {len}", i + 1),
                region,
                prev: rows[(i + len - 1) % len].id(),
                next: rows[(i + 1) % len].id(),
                tone: tone(family),
                kind: FAMILY_STYLE[family].s("label").to_uppercase(),
                location: truncate(r.first(&["location_summary"], "location unverified"), 42),
                source: truncate(
                    r.first(&["source_name", "publication"], "public source"),
                    36,
                ),
                publicness: human(
                    r.first(&["publicness_code", "publicness_level"], "public review"),
                ),
                status: human(r.first(&["relevance_code"], "needs_review")),
                year: r
                    .year()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "----".into()),
                title: r
                    .s("title")
                    .trim_start_matches(|c: char| !c.is_alphanumeric())
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                body: body(r),
                date: r.first(
                    &["date_published"],
                    r["provenance"].first(&["date_text"], "date unknown"),
                ),
                genre: human(r.first(&["genre", "source_voice"], "source voice pending")),
                url: r.s("url"),
            };
            b.fragment(&format!("/parts/records/{}", r.id()), &modal.render()?)?;
        }
    }
    let [figures, _, _] = breakdown(c);
    let len = figures.len();
    for (i, f) in figures.iter().enumerate() {
        let records = &by_figure[&f.slug];
        let p = &profiles[records[0].label()];
        let first = records.iter().filter_map(|r| r.year()).min();
        let last = records.iter().filter_map(|r| r.year()).max();
        let span = match (first, last) {
            (Some(a), Some(b)) => format!("{a}-{b}"),
            _ => "undated only".into(),
        };
        let aliases = p
            .list("aliases")
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let source = top(records
            .iter()
            .map(|r| FAMILY_STYLE[family(r.s("source_type"))].s("label")));
        let share = ratio(f.mapped, f.value);
        let context = if share >= 0.75 {
            "Reading note: most records include usable place data, so regional patterns are meaningful within this archive."
        } else if share > 0. && share < 0.35 {
            "Mapping note: place coverage is partial here; compare mapped regions with caution."
        } else if source == "Repository / archive" {
            "Archive note: repository records dominate this profile; counts describe collection coverage, not sightings."
        } else if source == "Public-domain text" {
            "Text note: public-domain sources shape this profile, with older publication cycles influencing the record count."
        } else {
            "This profile summarises the public texts represented in the archive."
        };
        let modal = FigureModal {
            slug: &f.slug,
            position: format!("{} / {len}", i + 1),
            prev: &figures[(i + len - 1) % len].slug,
            next: &figures[(i + 1) % len].slug,
            description: p.s("shortDescription"),
            context,
            name: &f.label,
            aliases: if aliases.is_empty() {
                "".into()
            } else {
                format!("aliases: {aliases}")
            },
            reference: p.s("referenceLabel"),
            url: p.s("externalUrl"),
            count: number(f.value),
            mapped: number(f.mapped),
            first: first
                .map(|y| y.to_string())
                .unwrap_or_else(|| "undated".into()),
            span,
            source,
            region: top(records.iter().map(|r| {
                NAMES[r.s("state_territory")]
                    .as_str()
                    .unwrap_or("Unspecified")
            })),
            narrative: top(records.iter().map(|r| kind(r))),
        };
        b.fragment(&format!("/parts/figures/{}", f.slug), &modal.render()?)?;
    }
    Ok(())
}
