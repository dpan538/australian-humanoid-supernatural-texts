use super::*;

// A source may have public metadata but no rows cleared for the search index.
pub(super) fn publish(b: &Bundle) -> Result<()> {
    let c = b.catalog;
    let mut groups: Map<i64, Vec<&V>> = Map::new();
    for &r in &c.index {
        groups.entry(r.n("source_id")).or_default().push(r);
    }
    let mut sources: Vec<_> =
        c.d.sources
            .iter()
            .filter(|s| c.sources.contains_key(&s.n("source_id")))
            .collect();
    sources.sort_by_cached_key(|s| s.s("source_name").to_lowercase());
    anyhow::ensure!(sources.len() == c.sources.len(), "source registry mismatch");
    let mut list = String::from(r#"<ul class="source-directory">"#);
    for s in sources {
        let id = s.n("source_id");
        let name = s.s("source_name");
        let path = format!("/sources/{id}-{}", slug(name));
        let records = &c.sources[&id];
        let indexed = groups.get(&id).map(Vec::as_slice).unwrap_or_default();
        let kind = human(s.s("source_type"));
        b.db.execute(
            "INSERT INTO source_paths VALUES(?,?,?,?)",
            rusqlite::params![id, path, name, crate::catalog::normal(name)],
        )?;
        write!(
            list,
            r#"<li><a href="{path}"><strong>{}</strong><span>{} · {} searchable</span></a></li>"#,
            esc(name),
            esc(&kind),
            number(indexed.len())
        )?;
        let pages = indexed.len().div_ceil(PER_PAGE).max(1);
        let url = |n| {
            if n == 1 {
                path.clone()
            } else {
                format!("{path}/page/{n}")
            }
        };
        for n in 1..=pages {
            let mut links = String::from(
                r#"<div class="publication-link-row"><a href="/sources">All sources</a><a href="/source">Source analysis</a>"#,
            );
            let host = s.s("base_url");
            if host.starts_with("https://") || host.starts_with("http://") {
                write!(
                    links,
                    r#"<a rel="noreferrer" href="{}">Visit source ↗</a>"#,
                    esc(host)
                )?;
            }
            links.push_str("</div>");
            let mut content = section("Source register", &links);
            if indexed.is_empty() {
                content += &section(
                    "Searchable records",
                    "<p>This source has public metadata. No records from it currently meet the archive’s search criteria.</p>",
                );
            } else {
                let mut html =
                    record_list(&indexed[(n - 1) * PER_PAGE..indexed.len().min(n * PER_PAGE)]);
                if pages > 1 {
                    html.push_str(
                        r#"<nav class="publication-link-row" aria-label="Source record pages">"#,
                    );
                    if n > 1 {
                        write!(html, r#"<a rel="prev" href="{}">Previous</a>"#, url(n - 1))?;
                    }
                    write!(html, "<span>Page {n} of {pages}</span>")?;
                    if n < pages {
                        write!(html, r#"<a rel="next" href="{}">Next</a>"#, url(n + 1))?;
                    }
                    html.push_str("</nav>");
                }
                content += &section("Searchable records", &html);
            }
            let desc =
                format!("{kind} · Public texts attributed to {name} in the AusFigures archive.");
            let body = frame(
                &[("/sources", "Sources"), (&path, name)],
                ("Source profile", name, &desc),
                &[
                    ("Public records", number(records.len())),
                    ("Searchable", number(indexed.len())),
                    ("Publication years", span(records)),
                ],
                "",
                &content,
                "",
            )?;
            b.page(
                &url(n),
                &format!("{name} | Sources | AusFigures"),
                &desc,
                &body,
            )?;
        }
    }
    list.push_str("</ul>");
    let desc =
        "Browse sources by name. Counts on each entry include only records cleared for search.";
    let content = section(
        "Source register",
        &format!(
            r#"<div class="publication-link-row"><a href="/source">Compare source families</a><a href="/search">Search the archive</a></div>{list}"#
        ),
    );
    let body = frame(
        &[("/sources", "Sources")],
        ("Archive index", "Sources", desc),
        &[
            ("Source profiles", number(c.sources.len())),
            ("With searchable records", number(groups.len())),
        ],
        "",
        &content,
        "",
    )?;
    b.page("/sources", "Sources | AusFigures", desc, &body)
}

pub(super) fn support(b: &Bundle) -> Result<()> {
    for (path, title, desc, section_title, copy) in [
        (
            "/contact",
            "Contact",
            "Report a correction or a problem using the archive.",
            "Record corrections",
            r#"<p>Include the record number, a public source link, the passage or timestamp and the proposed correction. For display bugs, include the page address and device.</p><p>GitHub issues are public. Keep personal details, restricted material and security information out of public reports.</p>
         <div class="publication-link-row"><a href="{REPO}/issues/new">Submit a public issue</a><a href="{REPO}/blob/main/SECURITY.md">Sensitive reports</a></div>"#,
        ),
        (
            "/privacy",
            "Privacy",
            "What the archive stores in your browser and sends with requests.",
            "Browsing and search",
            r#"<p>This site uses session storage for the colour theme and local storage for dashboard and source display preferences. You can clear these in your browser’s site settings.</p><p>Search terms travel in request URLs. They may appear in browser history and hosting logs. Avoid sensitive queries. Record flags use archival locations. The map does not request your device position.</p><p>Source links and GitHub open other sites with their own privacy practices.</p><a href="/contact">Report a privacy concern</a>"#,
        ),
        (
            "/terms",
            "Terms of use",
            "Rights and attribution depend on the material you use.",
            "Using archive material",
            r#"<p>Cite Dai Pan, the snapshot and the original source when reusing research information. Check source rights and cultural access restrictions before quoting or redistributing material.</p><p>The MIT licence covers non-visual infrastructure. Interface designs, interactions and screenshots have separate terms. The repository lists the scope and original notices.</p><div class="publication-link-row"><a href="{REPO}/blob/main/LICENSE.md">Licence guide</a><a href="/cite">How to cite</a></div>"#,
        ),
        (
            "/404",
            "Page not found",
            "We could not find this address in the current archive.",
            "Continue browsing",
            r#"<div class="publication-link-row"><a href="/search">Search the archive</a><a href="/records">Records</a><a href="/sources">Sources</a><a href="/figures">Figures</a><a href="/contact">Report a broken link</a></div>"#,
        ),
        (
            "/search",
            "Search",
            "Find records by title, excerpt, figure, place or source. Explore matching pages and source profiles.",
            "Search the archive",
            "<!--ARCHIVE_SEARCH-->",
        ),
    ] {
        let body = frame(
            &[],
            (
                if path == "/404" {
                    "Error 404"
                } else {
                    "AusFigures"
                },
                title,
                desc,
            ),
            &[],
            "",
            &section(section_title, &copy.replace("{REPO}", REPO)),
            " support-page",
        )?;
        b.page(path, &format!("{title} | AusFigures"), desc, &body)?;
    }
    Ok(())
}
