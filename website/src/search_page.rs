//! Server-rendered navigation and search. Record matches use the same eligibility
//! checks and SQLite query as the public API, even when JavaScript is disabled.
use super::*;
use crate::{catalog::url_component, data::Fields, html::esc};
use std::fmt::Write;

#[derive(Deserialize, Default)]
#[serde(default)]
struct QueryPage {
    q: String,
    page: usize,
}

pub(super) async fn search_page(st: Shared, uri: Uri, bytes: Vec<u8>) -> ApiResult {
    let Query(QueryPage { q, page }) =
        Query::<QueryPage>::try_from_uri(&uri).map_err(|_| StatusCode::BAD_REQUEST)?;
    let q = q.trim();
    let page = page.max(1);
    if q.len() > 256 || page > 1000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mut content = format!(
        r#"<form class="archive-search" action="/search" role="search"><input aria-label="Search terms" type="search" name="q" value="{}" maxlength="256" placeholder="Junee, Yowie Central or #5531"><button>Search</button></form>"#,
        esc(q)
    );
    let term = normal(q);
    let mut links = String::new();
    for (url, name) in [
        ("/", "Map"),
        ("/figures", "Figures"),
        ("/records", "Records"),
        ("/sources", "Sources"),
        ("/about", "About"),
        ("/dashboard", "Dashboard"),
        ("/density", "Narrative clusters and density"),
        ("/source", "Source analysis"),
        ("/data", "Data and methods"),
        ("/cite", "Citation"),
        ("/contact", "Contact"),
        ("/privacy", "Privacy"),
        ("/terms", "Terms of use"),
    ] {
        if normal(name).contains(&term) {
            write!(links, r#"<a href="{url}">{name}</a>"#).unwrap();
        }
    }
    if !term.is_empty() {
        let conn = st.db.lock().map_err(internal)?;
        let mut stmt = conn
            .prepare_cached(
                "SELECT path,name FROM source_paths WHERE instr(term,?1)>0 ORDER BY name LIMIT 12",
            )
            .map_err(internal)?;
        let matches = stmt
            .query_map([&term], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(internal)?;
        for entry in matches {
            let (path, name) = entry.map_err(internal)?;
            write!(
                links,
                r#"<a href="{}">Source · {}</a>"#,
                esc(&path),
                esc(&name)
            )
            .unwrap();
        }
        drop(stmt);
        drop(conn);
        for f in ranked(&st.entries, &term, false).into_iter().take(5) {
            write!(
                links,
                r#"<a href="/figures/{}">Figure · {}</a>"#,
                esc(&f.slug),
                esc(&f.name)
            )
            .unwrap();
        }
    }
    if !links.is_empty() {
        write!(
            content,
            r#"<nav aria-label="Archive pages" class="publication-link-row">{links}</nav>"#
        )
        .unwrap();
    }
    if !term.is_empty() {
        let rows = records(
            st,
            Filter {
                q: q.into(),
                page,
                ..Default::default()
            },
        )
        .await?;
        if rows.is_empty() {
            content.push_str("<p>No searchable records on this page. Try a shorter name or check the spelling.</p>");
        } else {
            content.push_str(r#"<h3>Records by publication year</h3><ol class="archive-matches">"#);
            for r in rows.iter().take(50) {
                let year = r["year"]
                    .as_i64()
                    .map(|x| x.to_string())
                    .unwrap_or_else(|| "Undated".into());
                write!(content,r#"<li><a href="{}"><strong>{}</strong><span>#{id} · {year} · {} · {}</span></a></li>"#,esc(r.s("path")),esc(r.s("title")),esc(r.s("source")),esc(r.s("place")),id=r.n("id")).unwrap();
            }
            content.push_str("</ol>");
        }
        let query = url_component(q);
        content.push_str(r#"<nav aria-label="Search results" class="publication-link-row">"#);
        if page > 1 {
            write!(
                content,
                r#"<a rel="prev" href="/search?q={query}&amp;page={}">Previous</a>"#,
                page - 1
            )
            .unwrap();
        }
        if rows.len() > 50 {
            write!(
                content,
                r#"<a rel="next" href="/search?q={query}&amp;page={}">Next</a>"#,
                page + 1
            )
            .unwrap();
        }
        content.push_str("</nav>");
    } else if !q.is_empty() {
        content.push_str("<p>Enter a name or term using letters or numbers.</p>");
    }
    let mut template = String::new();
    GzDecoder::new(&bytes[..])
        .read_to_string(&mut template)
        .map_err(internal)?;
    Ok((
        [(CACHE_CONTROL, "private, no-store")],
        axum::response::Html(template.replace("<!--ARCHIVE_SEARCH-->", &content)),
    )
        .into_response())
}
