//! Paths count exact combinations of all four fields, including unspecified places.
use crate::{
    STATES,
    catalog::{FAMILY_STYLE, family},
    data::{Data, Fields},
    density::truncate,
    dialogs::kind,
    html::*,
};
use anyhow::Result;
use askama::Template;
use regex::Regex;
use serde_json::Value as V;
use std::{cmp::Reverse, collections::BTreeMap as Map, fmt::Write, sync::LazyLock};

mod profiles;
#[derive(Template)]
#[template(path = "network-base.html")]
struct Base {
    records: String,
    graph: String,
    tracks: String,
    profiles: String,
}
#[derive(Template)]
#[template(path = "network-wide.html")]
struct Wide {
    records: String,
    graph: String,
    tracks: String,
    profiles: String,
}
const LANES: [&str; 4] = ["source", "period", "narrative", "place"];
const BROAD: &str = "Broad / unmapped";
type Counts<'a> = Map<&'a str, usize>;
fn classes(id: &str) -> &'static str {
    match id {
        "repository" => "source-repository",
        "public_domain" => "source-public-domain",
        "modern_web" => "source-modern-web",
        "institutions" => "source-institution",
        "academic" => "source-academic",
        "community" => "source-community",
        _ => "source-other",
    }
}
fn label<'a>(d: &'a Data, lane: usize, key: &'a str) -> &'a str {
    match lane {
        0 => FAMILY_STYLE[key].s("label"),
        1 => d
            .date_bands
            .iter()
            .find(|v| v.s("id") == key)
            .map(|b| b.s("label"))
            .unwrap_or("Undated"),
        _ => key,
    }
}
fn keys(r: &V) -> [&str; 4] {
    [
        family(r.s("source_type")),
        r.first(&["date_band"], "undated"),
        kind(r),
        r.first(&["state_territory"], BROAD),
    ]
}
struct Relation<'a> {
    key: [&'a str; 4],
    rows: Vec<&'a V>,
}
pub(crate) fn track_name(r: &V) -> String {
    static CLEAN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^[\s\p{P}\p{S}]+|^\s*(?:ca\.?\s*)?\d{4}\s*[-–:]\s*|\s*/\s*\d{4}\s*$")
            .unwrap()
    });
    let raw = r.first(
        &[
            "title",
            "canonical_figure_guess",
            "canonical_figure",
            "source_name",
            "publication",
        ],
        "Public record",
    );
    let title = CLEAN
        .replace_all(raw, "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let fig = r.label();
    if title.is_empty()
        || (title.to_lowercase().starts_with("record ") || title.eq_ignore_ascii_case(fig))
            && !matches!(
                fig.to_lowercase().as_str(),
                "ghost" | "yowie" | "hairy man" | "apparition" | "uncoded"
            )
    {
        fig.into()
    } else {
        title
    }
}
pub(crate) fn compact(s: &str) -> &str {
    match s {
        "Repository / archive" => "Archive",
        "Modern public web" => "Modern web",
        "Public-domain text" => "Public domain",
        "Academic / catalogue metadata" => "Academic",
        "Community-controlled public source" => "Community",
        "Ghost / apparition" => "Ghosts",
        "Spirit-person narratives" => "Spirit-person",
        "Traditional narratives" => "Traditional",
        "Giant / ogre narratives" => "Giant / ogre",
        "Hairy humanoid reports" => "Hairy humanoid",
        "Encounter accounts" => "Encounters",
        "Other typed context" => "Other",
        _ => s,
    }
}
// Use a small, stable set of distinct public works from this exact selection.
// Adjacent archive IDs often refer to different mentions in the same book.
#[derive(Default)]
struct Examples<'a>(Vec<&'a V>);
impl<'a> Examples<'a> {
    fn add(&mut self, r: &'a V) {
        if self.0.len() < 8
            && r.page()
            && !crate::dialogs::sensitive(r)
            && !r.s("snippet").trim().is_empty()
            && !r.s("url").is_empty()
            && !self.0.iter().any(|x| {
                x.s("url") == r.s("url")
                    || x.s("title") == r.s("title")
                    || x.s("snippet") == r.s("snippet")
            })
        {
            self.0.push(r);
        }
    }
    fn link(&self, label: &str) -> String {
        let Some(first) = self.0.first() else {
            return String::new();
        };
        let ids = self
            .0
            .iter()
            .map(|r| r.id().to_string())
            .collect::<Vec<_>>()
            .join(",");
        format!(
            r#"<button type="button" class="pair-example" data-record-id="{}" data-examples="{ids}" data-selection="{}">Read one text ↗</button>"#,
            first.id(),
            esc(label)
        )
    }
}

impl Relation<'_> {
    fn caption(&self, d: &Data) -> String {
        self.key
            .iter()
            .enumerate()
            .map(|(i, key)| compact(label(d, i, key)))
            .collect::<Vec<_>>()
            .join(" → ")
    }
    fn examples(&self) -> Examples<'_> {
        let mut examples = Examples::default();
        for &r in &self.rows {
            examples.add(r);
        }
        examples
    }
}
fn node_width(wide: bool) -> i32 {
    if wide { 212 } else { 134 }
}
struct Node<'a> {
    lane: usize,
    key: &'a str,
    count: usize,
    x: i32,
    y: f64,
    relation: usize,
}
impl Node<'_> {
    fn path(&self, to: &Self, wide: bool) -> String {
        let x = self.x + node_width(wide) / 2;
        let x2 = to.x - node_width(wide) / 2;
        let c = (x + x2) / 2;
        let y = self.y;
        let y2 = to.y;
        format!("M {x} {y} C {c} {y}, {c} {y2}, {x2} {y2}")
    }
    fn render(&self, d: &Data, i: usize, active: bool, wide: bool) -> String {
        let full = label(d, self.lane, self.key);
        let key = esc(full);
        let lane = LANES[self.lane];
        let class = if self.lane == 0 {
            classes(self.key)
        } else {
            ""
        };
        let a = if active { " is-active" } else { "" };
        let w = node_width(wide);
        let (h, r, limit) = if wide { (44, 4.6, 38) } else { (29, 3.8, 19) };
        let x = self.x - w / 2;
        let y = self.y - h as f64 / 2.;
        let num = number(self.count);
        format!(
            r#"<g data-node="{i}" data-relation="{}" aria-label="{lane} node {key}, {} records" class="relation-node relation-node-{lane} {class}{a}" role="button" tabindex="0"><title>{key}: {num} records</title><rect class="relation-node-hitbox" x="{}" y="{}" width="{}" height="{}"></rect><circle class="relation-node-anchor" cx="{}" cy="{}" r="{r}"></circle><rect class="relation-node-box" x="{x}" y="{y}" width="{w}" height="{h}"></rect><text class="relation-node-label relation-network-node" x="{}" y="{}">{}</text><text class="relation-node-count" x="{}" y="{}">{num}</text></g>"#,
            self.relation,
            self.count,
            x - 10,
            y - 6.,
            w + 20,
            h + 3,
            x - 7,
            self.y,
            x + 10,
            self.y - 3.,
            esc(&truncate(compact(full), limit)),
            x + 10,
            self.y + 12.
        )
    }
}

pub fn render(d: &Data, wide: bool) -> Result<String> {
    let mut groups: Vec<Relation> = vec![];
    let mut index = Map::new();
    let mut counts: [Counts; 4] = Default::default();
    for r in &d.records {
        let key = keys(r);
        for (i, k) in key.iter().enumerate() {
            *counts[i].entry(k).or_default() += 1;
        }
        let pos = *index.entry(key).or_insert_with(|| {
            groups.push(Relation { key, rows: vec![] });
            groups.len() - 1
        });
        let g = &mut groups[pos];
        g.rows.push(r);
    }
    for g in &mut groups {
        g.rows.sort_by_cached_key(|r| {
            (
                r.year().unwrap_or(9999),
                r.first(&["publication", "source_name"], "").to_lowercase(),
                r.s("title").to_lowercase(),
            )
        });
    }
    groups.sort_by_cached_key(|g| {
        (
            Reverse(g.rows.len()),
            label(d, 0, g.key[0]).to_lowercase(),
            label(d, 1, g.key[1]).to_lowercase(),
        )
    });
    let mut nodes = Vec::new();
    let mut by_key = Map::new();
    for (lane, items) in counts.iter().enumerate() {
        let mut names: Vec<&str> = items.keys().copied().collect();
        names.sort_by_cached_key(|k| (Reverse(items[k]), label(d, lane, k).to_lowercase()));
        if lane == 1 {
            names = d.date_bands.iter().map(|b| b.s("id")).collect();
        }
        if lane == 3 {
            names = STATES
                .into_iter()
                .filter(|s| items.contains_key(s))
                .collect();
            names.sort_by_key(|k| Reverse(items[k]));
            if items.contains_key(BROAD) {
                names.push(BROAD);
            }
        }
        let x = if wide {
            [196, 590, 991, 1392]
        } else {
            [86, 279, 474, 667]
        }[lane];
        let (top, height) = if wide { (92., 540.) } else { (67., 357.) };
        for (i, &key) in names.iter().enumerate() {
            let count = *items.get(key).unwrap_or(&0);
            let y = top
                + if names.len() <= 1 {
                    0.5
                } else {
                    i as f64 / (names.len() - 1) as f64
                } * height;
            let relation = groups
                .iter()
                .position(|g| g.key[lane] == key)
                .unwrap_or_default();
            by_key.insert((lane, key), nodes.len());
            nodes.push(Node {
                lane,
                key,
                count,
                x,
                y,
                relation,
            });
        }
    }
    let mut tracks = format!(
        r#"<div class="route-tools"><label>Paths · {} <select aria-label="Browse recorded paths">"#,
        number(groups.len())
    );
    for (ri, g) in groups.iter().enumerate() {
        let ids = g
            .key
            .iter()
            .enumerate()
            .map(|(i, k)| by_key[&(i, *k)].to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let examples = g
            .examples()
            .0
            .iter()
            .map(|r| r.id().to_string())
            .collect::<Vec<_>>()
            .join(",");
        write!(
            tracks,
            r#"<option value="{ri}" data-nodes="{ids}" data-examples="{examples}" data-count="{}">{} · {}</option>"#,
            g.rows.len(),
            esc(&g.caption(d)),
            number(g.rows.len())
        )?;
    }
    tracks.push_str(r#"</select></label><button type="button" class="network-links" aria-pressed="false">Show all links</button></div>"#);
    let first = &groups[0];
    let name = first.caption(d);
    write!(
        tracks,
        r#"<div class="route-summary"><span>{}</span><strong>{} records</strong>{}</div>"#,
        esc(&name),
        number(first.rows.len()),
        first.examples().link(&name)
    )?;
    let mut edge_order = vec![];
    let mut edges = Map::new();
    for r in &d.records {
        let key = keys(r);
        for lane in 0..3 {
            if let (Some(&i), Some(&j)) = (
                by_key.get(&(lane, key[lane])),
                by_key.get(&(lane + 1, key[lane + 1])),
            ) {
                *edges.entry((i, j)).or_insert_with(|| {
                    edge_order.push((i, j));
                    0usize
                }) += 1;
            }
        }
    }
    let active = |n: &Node| groups[0].key[n.lane] == n.key;
    let mut graph = String::new();
    let mut halos = String::new();
    for (i, j) in edge_order {
        let (p, q) = (&nodes[i], &nodes[j]);
        let path = p.path(q, wide);
        let color = if p.lane == 0 {
            classes(p.key)
        } else {
            "source-other"
        };
        let state = if active(p) && active(q) {
            write!(
                halos,
                r#"<path class="relation-edge-halo" d="{path}"></path>"#
            )?;
            " is-active"
        } else if active(p) || active(q) {
            " is-related"
        } else {
            ""
        };
        let weight = (0.7 + (edges[&(i, j)] as f64).sqrt() / 18.).min(2.4);
        write!(
            graph,
            r#"<path class="relation-edge relation-network-edge relation-edge-{}-{} {color}{state}" data-from="{i}" data-to="{j}" d="{path}" style="--edge-weight:{weight}"></path>"#,
            LANES[p.lane], LANES[q.lane]
        )?;
    }
    write!(graph, r#"<g class="relation-active-path">{halos}</g>"#)?;
    for (i, n) in nodes.iter().enumerate() {
        graph.push_str(&n.render(d, i, active(n), wide));
    }
    let records = number(d.records.len());
    // The explorer moves with its selection when expanding. Only the initial
    // panel embeds the profiles, rather than sending the same graph twice.
    let profiles = if wide {
        String::new()
    } else {
        profiles::render(d)?
    };
    Ok(if wide {
        Wide {
            records,
            graph,
            tracks,
            profiles,
        }
        .render()?
    } else {
        Base {
            records,
            graph,
            tracks,
            profiles,
        }
        .render()?
    })
}
