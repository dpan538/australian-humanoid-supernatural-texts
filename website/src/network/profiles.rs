//! Relationships, not individual texts, are the units of this analysis.
//! Fit the independence model *before* filtering sparse pairs. Keep observed
//! and expected counts on the same dated population in every period.
use super::{Data, FAMILY_STYLE, Fields, STATES, compact, family, kind};
use crate::html::{esc, number};
use anyhow::Result;
use std::{collections::BTreeMap as Map, fmt::Write};

type Profile = [f64; 6];
const MIN_COUNT: usize = 10;
const K: usize = 3;

#[derive(Default)]
struct Pair<'a> {
    left: &'a str,
    right: &'a str,
    n: usize,
    examples: super::Examples<'a>,
    observed: Profile,
    expected: Profile,
    feature: Profile,
    group: usize,
}
impl Pair<'_> {
    fn fitted(&self) -> f64 {
        self.expected.iter().sum()
    }
    fn name(&self) -> String {
        format!("{} × {}", compact(self.left), compact(self.right))
    }
}

#[derive(Copy, Clone, PartialEq)]
enum Axis {
    All,
    Source,
    Region,
    Origin,
}
fn pairs(d: &Data, axis: Axis) -> (Vec<Pair<'_>>, usize) {
    if axis == Axis::All {
        // Cluster profiles, never pool the marginal counts of different tables.
        let (mut all, n) = pairs(d, Axis::Source);
        for dim in [Axis::Region, Axis::Origin] {
            all.extend(pairs(d, dim).0);
        }
        all.sort_by_key(|p| std::cmp::Reverse(p.n));
        return (all, n);
    }
    let mut table = Map::new();
    let mut row = Map::<_, Profile>::new();
    let mut col = Map::<_, Profile>::new();
    let bands: Map<_, _> = d
        .date_bands
        .iter()
        .filter(|b| b.s("id") != "undated")
        .enumerate()
        .map(|(i, b)| (b.s("id"), i))
        .collect();
    assert_eq!(bands.len(), 6, "relation analysis requires six date bands");
    let mut total = [0.; 6];
    for r in &d.records {
        let Some(&b) = bands.get(r.s("date_band")) else {
            continue;
        };
        let code = r.s("state_territory");
        if axis != Axis::Source && !STATES.contains(&code) {
            continue;
        }
        let src = FAMILY_STYLE[family(r.s("source_type"))].s("label");
        let (a, z) = match axis {
            Axis::Source => (src, kind(r)),
            Axis::All => unreachable!(),
            Axis::Region => (code, kind(r)),
            Axis::Origin => (src, code),
        };
        let p = table.entry((a, z)).or_insert_with(|| Pair {
            left: a,
            right: z,
            ..Default::default()
        });
        p.n += 1;
        p.observed[b] += 1.;
        p.examples.add(r);
        row.entry(a).or_default()[b] += 1.;
        col.entry(z).or_default()[b] += 1.;
        total[b] += 1.;
    }
    let mut output = vec![];
    for mut p in table.into_values().filter(|p| p.n >= MIN_COUNT) {
        p.feature = p.observed.map(|v| (v / p.n as f64).sqrt());
        p.expected =
            std::array::from_fn(|i| row[p.left][i] * col[p.right][i] / f64::max(total[i], 1.));
        output.push(p);
    }
    output.sort_by_key(|p| std::cmp::Reverse(p.n));
    (output, total.iter().sum::<f64>() as usize)
}
fn distance(a: &Profile, b: &Profile) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum()
}
// Deterministic farthest-first k-means on square-root shares (Hellinger geometry).
fn cluster(points: &mut [Pair]) -> Vec<Profile> {
    let mut centres = vec![points[0].feature];
    let nearest = |p: &Pair, centres: &[Profile]| {
        centres
            .iter()
            .enumerate()
            .map(|(i, c)| (i, distance(&p.feature, c)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    };
    while centres.len() < K {
        let Some((p, dist)) = points
            .iter()
            .map(|p| (p, nearest(p, &centres).1))
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        if dist < 1e-12 {
            break;
        }
        centres.push(p.feature);
    }
    for step in 0..60 {
        let mut changed = false;
        let mut sums = vec![[0.; 6]; centres.len()];
        let mut counts = vec![0.; centres.len()];
        for p in points.iter_mut() {
            let idx = nearest(p, &centres).0;
            changed |= idx != p.group;
            p.group = idx;
            counts[idx] += 1.;
            for (x, y) in sums[idx].iter_mut().zip(p.feature) {
                *x += y
            }
        }
        if !changed && step > 0 {
            break;
        }
        for (k, sum) in sums.iter().enumerate() {
            if counts[k] > 0. {
                centres[k] = sum.map(|n| n / counts[k])
            }
        }
    }
    // Group summaries give each pair equal weight, regardless of source volume.
    let mut profiles = vec![];
    for k in 0..centres.len() {
        let group: Vec<_> = points.iter().filter(|p| p.group == k).collect();
        if group.is_empty() {
            continue;
        }
        let mean: Profile = std::array::from_fn(|i| {
            group
                .iter()
                .map(|p| p.observed[i] / p.n as f64)
                .sum::<f64>()
                / group.len() as f64
        });
        let time = mean
            .iter()
            .enumerate()
            .map(|(i, x)| i as f64 * x)
            .sum::<f64>();
        profiles.push((k, mean, time));
    }
    profiles.sort_by(|a, b| a.2.total_cmp(&b.2));
    for p in points {
        p.group = profiles.iter().position(|(k, _, _)| *k == p.group).unwrap()
    }
    profiles.into_iter().map(|(_, m, _)| m).collect()
}

fn point(i: usize, p: &Pair, x: f64, y: f64, r: f64) -> String {
    format!(
        r#"<g class="pair-mark group-{}" data-pair="{i}" role="button" tabindex="0" aria-label="{}, {} records, {:.1} expected" aria-pressed="{}" transform="translate({x:.2} {y:.2})"><circle class="pair-target" r="{}"/><circle class="pair-disc" r="{r:.2}"/></g>"#,
        p.group,
        esc(&p.name()),
        p.n,
        p.fitted(),
        i == 0,
        r + 4.
    )
}
fn nearest_pair(points: &[Pair], i: usize) -> Option<usize> {
    let p = &points[i];
    (0..points.len())
        .filter(|&j| j != i && points[j].group == p.group)
        .min_by(|&a, &b| {
            distance(&p.feature, &points[a].feature)
                .total_cmp(&distance(&p.feature, &points[b].feature))
        })
}
// Use the same feature space as k-means. The most frequent pair need
// not be the one that best describes the cluster's timing.
fn representatives(points: &[Pair], group: &[usize]) -> Vec<usize> {
    let centre: Profile = std::array::from_fn(|b| {
        group.iter().map(|&i| points[i].feature[b]).sum::<f64>() / group.len() as f64
    });
    let mut ranked = group.to_vec();
    ranked.sort_by(|&a, &b| {
        distance(&points[a].feature, &centre).total_cmp(&distance(&points[b].feature, &centre))
    });
    ranked.truncate(3);
    ranked
}

// A shared canvas. Label space belongs to each representative, so text never
// depends on the order in which neighbouring circles are painted.
fn islands(points: &[Pair], means: &[Profile], labels: &[&str]) -> Result<String> {
    use std::collections::BTreeSet;
    let mut edges = BTreeSet::new();
    let mut reps = Vec::new();
    let mut legend = String::new();
    let dist = |a: usize, b: usize| distance(&points[a].feature, &points[b].feature);
    for (k, mean) in means.iter().enumerate() {
        let group: Vec<_> = (0..points.len())
            .filter(|&i| points[i].group == k)
            .collect();
        let peak = (0..6).max_by(|&a, &b| mean[a].total_cmp(&mean[b])).unwrap();
        write!(
            legend,
            r#"<span class="group-{k}">{} <small>· {} pairs</small></span>"#,
            labels[peak],
            group.len()
        )?;
        let mut central = representatives(points, &group);
        if !central.contains(&group[0]) {
            central[2] = group[0];
        }
        reps.extend(central.iter().enumerate().map(|(j, &i)| (3 * k + j, i)));
        // Prim's tree connects the local neighbourhoods even if the nearest
        // neighbour graph alone would split a cluster into unrelated islands.
        let mut tree = vec![central[0]];
        while tree.len() < group.len() {
            let (a, b) = tree
                .iter()
                .flat_map(|&a| group.iter().map(move |&b| (a, b)))
                .filter(|&(_, b)| !tree.contains(&b))
                .min_by(|&(a, b), &(c, d)| dist(a, b).total_cmp(&dist(c, d)))
                .unwrap();
            edges.insert((a.min(b), a.max(b)));
            tree.push(b);
        }
        for &i in &group {
            let mut order = group.clone();
            order.retain(|&j| j != i);
            order.sort_by(|&a, &b| dist(i, a).total_cmp(&dist(i, b)));
            for &j in order.iter().take(2) {
                edges.insert((i.min(j), i.max(j)));
            }
        }
        // For each pair of groups, bridge the closest profiles sharing one
        // category. Never draw a connection solely to fill empty space.
        for other in 0..k {
            let mut cross = Vec::new();
            for &a in &group {
                for (b, p) in points.iter().enumerate().filter(|(_, p)| p.group == other) {
                    if [p.left, p.right]
                        .iter()
                        .any(|key| [points[a].left, points[a].right].contains(key))
                    {
                        cross.push((a, b));
                    }
                }
            }
            cross.sort_by(|&(a, b), &(c, d)| dist(a, b).total_cmp(&dist(c, d)));
            for &(a, b) in cross.iter().take(3) {
                edges.insert((a.min(b), a.max(b)));
            }
        }
    }
    let mut out = format!(
        r#"<div class="pair-islands"><div class="fit-legend map-legend">Peak {legend}</div><svg class="pair-map" viewBox="0 0 980 468" role="group" aria-label="Relations grouped by their distribution over time">"#
    );
    for (a, b) in edges {
        let k = points[a].group;
        let bridge = if k != points[b].group { " bridge" } else { "" };
        write!(
            out,
            r#"<line class="pair-tie group-{k}{bridge}" data-ends="{a} {b}"/>"#
        )?;
    }
    for (i, p) in points.iter().enumerate() {
        let hub = reps.iter().find(|&&(_, id)| id == i);
        let slot = hub
            .unwrap_or_else(|| {
                reps.iter()
                    .filter(|(slot, _)| slot / 3 == p.group)
                    .min_by(|&&(_, a), &&(_, b)| dist(i, a).total_cmp(&dist(i, b)))
                    .unwrap()
            })
            .0;
        let radius = 5.0 + 12.0 * (p.n as f64 / points[0].n as f64).sqrt();
        let label = if hub.is_some() {
            format!(
                r#"<text class="map-name" text-anchor="start" y="-4">{} × <tspan dy="18">{}</tspan></text>"#,
                esc(compact(p.left)),
                esc(compact(p.right))
            )
        } else {
            String::new()
        };
        write!(
            out,
            r#"<g class="pair-mark group-{}" data-pair="{i}" data-slot="{slot}" role="button" tabindex="0" aria-label="{}, {} records, {:.1} expected" aria-pressed="{}"><circle class="pair-target" r="{:.2}"/><circle class="pair-disc" r="{radius:.2}"/>{label}</g>"#,
            p.group,
            esc(&p.name()),
            p.n,
            p.fitted(),
            i == 0,
            radius + 4.
        )?;
    }
    out.push_str("</svg></div>");
    Ok(out)
}

fn deviations(points: &[Pair], labels: &[&str]) -> Result<String> {
    let mut html = String::from(
        r#"<figure class="deviations"><figcaption><strong>Pairs by period</strong>
    <span class="delta-key">Below <i></i> Above expected</span></figcaption><div class="delta-chart">"#,
    );
    let mut first_dot = true;
    for (b, label) in labels.iter().enumerate() {
        let mut sides = [Vec::new(), Vec::new()];
        for (i, p) in points.iter().enumerate() {
            let (n, f) = (p.observed[b], p.expected[b]);
            if f > 0. && (n - f).abs() > 1e-9 {
                sides[usize::from(n < f)].push((i, n, f));
            }
        }
        write!(html, r#"<div class="delta-band"><small>{label}</small>"#)?;
        for (side, rows) in sides.iter_mut().enumerate() {
            rows.sort_by(|a, b| (a.1 / a.2).total_cmp(&(b.1 / b.2)));
            write!(
                html,
                r#"<div class="delta-{}">"#,
                if side == 0 { "up" } else { "down" }
            )?;
            if side == 1 {
                rows.reverse()
            }
            for &(i, n, f) in rows.iter() {
                let level = [0.25, 0.5, 0.8, 1., 1.25, 2., 4.].partition_point(|v| *v <= n / f);
                let tab = if first_dot { 0 } else { -1 };
                first_dot = false;
                write!(
                    html,
                    r#"<button type="button" tabindex="{tab}" data-delta-pair="{i}" class="delta-{level}" aria-pressed="{}" aria-label="{} · {label} · {n} observed / {f:.2} expected"></button>"#,
                    i == 0,
                    esc(&points[i].name())
                )?;
            }
            html.push_str("</div>");
        }
        html.push_str("</div>");
    }
    html.push_str(r#"</div><small>Each dot is one pair above or below its expected count. Outlines follow your selection.</small></figure>"#);
    Ok(html)
}

fn scatter(points: &[Pair]) -> Result<String> {
    let max = points
        .iter()
        .map(|p| (p.n as f64).max(p.fitted()))
        .fold(0., f64::max);
    let scale = |v: f64| v.ln_1p() / (max * 1.2).ln_1p();
    let mut s = String::from(
        r#"<svg class="pair-fit" viewBox="0 0 780 330" role="group" aria-label="Observed against fitted records, log one plus count scales">"#,
    );
    for tick in [0, 2, 10, 50, 250, 1000, 5000] {
        if tick as f64 > max * 1.2 {
            break;
        }
        let t = scale(tick as f64);
        let x = 76. + 665. * t;
        let y = 266. - 242. * t;
        write!(
            s,
            r#"<path class="fit-grid" d="M76 {y} H741 M{x} 266 V24"/><text x="{x}" y="288">{}</text><text x="65" y="{}" text-anchor="end">{}</text>"#,
            number(tick),
            y + 4.,
            number(tick)
        )?;
    }
    s.push_str(r#"<path class="fit-line" d="M76 266 L741 24"/><text x="410" y="320">Expected records</text><text transform="translate(15 148) rotate(-90)">Observed</text>"#);
    for (i, p) in points.iter().enumerate() {
        s.push_str(&point(
            i,
            p,
            76. + 665. * scale(p.fitted()),
            266. - 242. * scale(p.n as f64),
            8.,
        ));
    }
    s.push_str("</svg>");
    Ok(s)
}

fn layer(d: &Data, axis: Axis) -> Result<String> {
    let (key, description) = match axis {
        Axis::All => ("all", "pair of categories from source, narrative or region"),
        Axis::Source => ("source", "source family and a narrative type"),
        Axis::Region => ("region", "region and a narrative type"),
        Axis::Origin => ("origin", "source family and a region"),
    };
    let regional = matches!(axis, Axis::Region | Axis::Origin);
    let (mut pairs, n) = pairs(d, axis);
    if pairs.is_empty() {
        return Ok("<p>Too few repeated pairs for comparison.</p>".into());
    }
    let means = cluster(&mut pairs);
    let labels: Vec<_> = d
        .date_bands
        .iter()
        .filter(|b| b.s("id") != "undated")
        .map(|b| b.s("label"))
        .collect();
    let mut legend = String::new();
    for (k, mean) in means.iter().enumerate() {
        let peak = (0..6).max_by(|&i, &j| mean[i].total_cmp(&mean[j])).unwrap();
        write!(legend, r#"<span class="group-{k}">{}</span>"#, labels[peak])?;
    }
    let mut out = format!(
        r#"<div class="pair-layer" data-scope-pair="{}"{}><div class="pair-plot">
    <p class="island-key">Each cluster labels its largest pair and two typical pairs. Darker lines connect clusters through a shared category.</p>
    <p class="fit-key">Above the line, pairs occur more often than expected.</p>
    {}{}<div class="fit-key fit-legend">Peak {legend}</div></div><div class="pair-reading"><select aria-label="Inspect a pair">"#,
        key,
        if axis != Axis::All { " hidden" } else { "" },
        islands(&pairs, &means, &labels)?,
        scatter(&pairs)?
    );
    for (i, p) in pairs.iter().enumerate() {
        write!(out, r#"<option value="{i}">{}</option>"#, esc(&p.name()))?;
    }
    out.push_str("</select>");
    for (i, p) in pairs.iter().enumerate() {
        let expected = p.fitted();
        let multiple = p.n as f64 / expected;
        let factor = if multiple < 0.01 {
            "&lt;0.01".into()
        } else {
            format!("{multiple:.2}")
        };
        let max = p
            .observed
            .iter()
            .chain(&p.expected)
            .copied()
            .fold(1., f64::max);
        let decimal = format!("{expected:.1}");
        let (whole, frac) = decimal.split_once('.').unwrap();
        let estimate = format!("{}.{frac}", number(whole));
        write!(
            out,
            r#"<section class="pair-stats group-{}" data-stats="{i}"{}><div class="pair-tally"><div><b>{}</b>Observed</div><div><b>{estimate}</b>Expected</div><div><b>{factor}×</b>Ratio</div></div>
          <div class="pair-periods">"#,
            p.group,
            if i == 0 { "" } else { " hidden" },
            number(p.n)
        )?;
        for (b, label) in labels.iter().enumerate() {
            let (v, f) = (p.observed[b], p.expected[b]);
            write!(
                out,
                r#"<span aria-label="{label}, {v} observed, {f:.1} expected" title="{label} · {v} observed / {f:.1} expected"><i style="height:{:.2}%"></i><em style="bottom:{:.2}%"{}></em><small>{}</small></span>"#,
                v / max * 100.,
                f / max * 100.,
                if f == 0. { " hidden" } else { "" },
                &label[..4]
            )?;
        }
        out.push_str("</div>");
        if let Some(other) = nearest_pair(&pairs, i) {
            write!(
                out,
                r#"<button type="button" class="pair-nearest" data-near="{other}"><small>Similar timing</small> {} ↗</button>"#,
                esc(&pairs[other].name())
            )?;
        }
        for k in 0..means.len() {
            if k == p.group {
                continue;
            }
            let related = pairs
                .iter()
                .enumerate()
                .filter(|(_, q)| {
                    q.group == k
                        && [p.left, p.right]
                            .iter()
                            .any(|v| [q.left, q.right].contains(v))
                })
                .min_by(|(_, q), (_, r)| {
                    distance(&p.feature, &q.feature).total_cmp(&distance(&p.feature, &r.feature))
                });
            if let Some((j, peer)) = related {
                write!(
                    out,
                    r#"<button class="pair-peer group-{k}" data-near="{j}" type="button"><small>Shared category</small><span>{} ↗</span></button>"#,
                    esc(&peer.name())
                )?;
            }
        }
        out.push_str(&p.examples.link(&p.name()));
        out.push_str("</section>");
    }
    let coverage = pairs.iter().map(|p| p.n).sum::<usize>();
    let totals = if axis == Axis::All {
        "3 comparisons".to_string()
    } else {
        format!("{} records", number(coverage))
    };
    let base = if axis == Axis::All {
        "Each comparison has its own baseline. Regional comparisons require a coded region. One record can contribute to several pairs.".to_owned()
    } else {
        format!(
            "The baseline uses {} dated records{}.",
            number(n),
            if regional { " with a coded region" } else { "" }
        )
    };
    write!(
        out,
        r#"</div><details class="fit-method" open><summary>How it works <small>{} pairs · {totals}</small></summary>
    <div class="fit-explanation"><div>
    <p><b>Pairs</b> Each dot represents a {description} with at least {MIN_COUNT} dated records. Shared category shows the closest timing match in each other cluster with a label in common.</p>
    <p><b>Clusters</b> K-means uses square roots of period shares. Labels mark the largest pair and the two other pairs nearest the centre. Larger dots mean more records. Lines join nearby profiles within groups. Up to three bridges between groups connect the closest pairs with a shared category. Positions leave room for names.</p>
    <p><b>Fit</b> Multiply the category counts and divide by the period total. {base} Axes use log(1 + count).</p>
    </div>{}</div></details></div>"#,
        pairs.len(),
        deviations(&pairs, &labels)?
    )?;
    Ok(out)
}
pub(super) fn render(d: &Data) -> Result<String> {
    Ok(format!(
        r#"<div class="pair-tools"><div role="group" aria-label="Relationship view">
    <button type="button" data-lens="clusters" aria-pressed="true">Clusters</button>
    <button type="button" data-lens="fit" aria-pressed="false">Fit</button>
    <button type="button" data-lens="paths" aria-pressed="false">Paths</button></div>
    <select aria-label="Pair dimensions" class="pair-dimension"><option value="all">All relations</option><option value="source">Source × narrative</option><option value="region">Region × narrative</option><option value="origin">Source × region</option></select></div>
    <div class="pair-layers">{}{}{}{}</div>"#,
        layer(d, Axis::All)?,
        layer(d, Axis::Source)?,
        layer(d, Axis::Region)?,
        layer(d, Axis::Origin)?
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_includes_pairs_below_display_threshold() {
        let mut data = Data::load(&std::path::Path::new(crate::ROOT).join("public/data")).unwrap();
        data.records.clear();
        for (b, state, kind, n) in [
            (0, "NSW", "local_legend", 10),
            (0, "VIC", "retelling_or_adaptation", 5),
            (1, "NSW", "retelling_or_adaptation", 3),
            (1, "VIC", "local_legend", 3),
            (6, "NSW", "local_legend", 4),
            (0, "", "local_legend", 5),
        ] {
            let record = serde_json::json!({"state_territory":state,"ontology_code":kind,"date_band":data.date_bands[b].s("id")});
            data.records.extend(std::iter::repeat_n(record, n));
        }
        let (p, n) = pairs(&data, Axis::Region);
        assert_eq!(n, 21);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].n, 10);
        assert!((p[0].fitted() - (100. / 15. + 9. / 6.)).abs() < 1e-9);
    }
    #[test]
    fn central_pairs_follow_timing_instead_of_volume() {
        let points: Vec<_> = [0.10f64, 0.45, 0.50, 0.55, 0.9]
            .into_iter()
            .enumerate()
            .map(|(i, x)| Pair {
                n: if i == 0 { 1000 } else { 12 },
                feature: [x.sqrt(), (1. - x).sqrt(), 0., 0., 0., 0.],
                ..Default::default()
            })
            .collect();
        let ids = representatives(&points, &[0, 1, 2, 3, 4]);
        assert_eq!(ids[0], 2);
        assert!(ids.contains(&1) && ids.contains(&3));
    }

    #[test]
    fn dots_omit_empty_margins_and_exact_fits() {
        let pair = Pair {
            observed: [0., 1., 2., 0., 0., 0.],
            expected: [0., 1., 1., 0.75, 0., 0.],
            ..Default::default()
        };
        let html = deviations(&[pair], &["a", "b", "c", "d", "e", "f"]).unwrap();
        assert_eq!(html.matches("data-delta-pair").count(), 2);
        assert!(html.contains("c · 2 observed / 1.00 expected"));
        assert!(html.contains("d · 0 observed / 0.75 expected"));
    }

    #[test]
    fn repeated_profiles_cluster_even_at_different_volumes() {
        let mut ps = vec![];
        for b in 0..3 {
            for n in [10usize, 700] {
                let mut p = Pair {
                    n,
                    ..Default::default()
                };
                p.observed[b] = n as f64;
                p.feature[b] = 1.;
                ps.push(p);
            }
        }
        let means = cluster(&mut ps);
        assert_eq!(means.len(), 3);
        for (i, p) in ps.iter().enumerate() {
            assert_eq!(p.group, i / 2);
            assert_eq!(means[p.group][p.group], 1.);
        }
    }
}
