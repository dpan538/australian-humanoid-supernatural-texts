//! Axum serves only built public routes. No user path is joined to the private
//! database directory. Parameterised queries return the reviewed index subset.
use crate::{
    catalog::{SearchEntry, normal, ranked},
    html::{ORIGIN, number},
};
use anyhow::Result;
use axum::{
    Json, Router,
    body::Body,
    extract::{Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header::*},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::get,
};
use flate2::read::GzDecoder;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::{
    fs,
    io::Read,
    path::Path,
    sync::{Arc, Mutex},
};
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
};

#[path = "search_page.rs"]
mod search_page;
use search_page::search_page;

struct Store {
    // Keep the entire bundle alive across releases, including static files.
    _lease: fs::File,
    db: Mutex<Connection>,
    entries: Vec<SearchEntry>,
    directory: Vec<crate::dictionary::Item>,
}
type Shared = Arc<Store>;
type ApiResult = std::result::Result<Response, StatusCode>;
fn internal(err: impl std::fmt::Display) -> StatusCode {
    eprintln!("Archive request failed: {err}");
    StatusCode::INTERNAL_SERVER_ERROR
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Filter {
    q: String,
    source: Option<i64>,
    year: Option<i64>,
    region: Option<String>,
    kind: Option<String>,
    period: Option<String>,
    figure: Option<String>,
    mapped: Option<bool>,
    page: usize,
}
async fn search(State(st): State<Shared>, Query(f): Query<Filter>) -> ApiResult {
    let rows = records(st, f).await?;
    Ok(Json(json!({"more":rows.len()>50,"results":&rows[..rows.len().min(50)]})).into_response())
}
async fn records(st: Shared, f: Filter) -> std::result::Result<Vec<V>, StatusCode> {
    if f.q.len() > 256 || f.page > 1000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let record_id =
        f.q.trim()
            .strip_prefix('#')
            .and_then(|n| n.parse::<i64>().ok());
    let q = normal(&f.q)
        .split_whitespace()
        .take(12)
        .map(|word| format!("\"{word}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ");
    tokio::task::spawn_blocking(move || -> Result<Vec<V>> {
        let conn = st.db.lock().map_err(|_| anyhow::anyhow!("index lock"))?;
        let mut stmt = conn.prepare_cached(
            "SELECT info FROM records WHERE
          ((?10 IS NOT NULL AND id=COALESCE((SELECT canonical FROM merged_records WHERE id=?10),?10))
           OR (?10 IS NULL AND (?1='' OR id IN (SELECT rowid FROM search WHERE search MATCH ?1))))
          AND (?2 IS NULL OR source=?2) AND (?3 IS NULL OR region=?3) AND (?4 IS NULL OR kind=?4)
          AND (?5 IS NULL OR period=?5) AND (?6 IS NULL OR year=?6) AND (?7 IS NULL OR figure=?7)
          AND (?8 IS NULL OR mapped=?8) ORDER BY year DESC,id DESC LIMIT 51 OFFSET ?9",
        )?;
        let items = stmt.query_map(
            params![
                q,
                f.source,
                f.region,
                f.kind,
                f.period,
                f.year,
                f.figure,
                f.mapped,
                f.page.saturating_sub(1) * 50,
                record_id
            ],
            |r| r.get::<_, String>(0),
        )?;
        let mut out = vec![];
        for item in items {
            out.push(serde_json::from_str(&item?)?);
        }
        Ok(out)
    })
    .await
    .map_err(internal)?
    .map_err(internal)
}
async fn dictionary(State(st): State<Shared>, Query(f): Query<Filter>) -> ApiResult {
    let initial = f.figure.unwrap_or_default();
    if f.q.len() > 256
        || initial.len() > 130
        || !initial
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        return Err(StatusCode::BAD_REQUEST);
    }
    let result = tokio::task::spawn_blocking(move || {
        crate::dictionary::search(&st.directory, &f.q, f.page, &initial)
    })
    .await
    .map_err(internal)?;
    Ok(Json(result).into_response())
}
async fn suggestions(State(st): State<Shared>, Query(f): Query<Filter>, uri: Uri) -> ApiResult {
    if f.q.len() > 256 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let mobile = uri.path() == "/api/figures";
    let q = f.q.trim();
    let ranked = ranked(&st.entries, q, mobile);
    if mobile {
        return Ok(Json(ranked).into_response());
    }
    let top = &ranked[..ranked.len().min(10)];
    let output = json!([
        q,
        top.iter().map(|e| &e.name).collect::<Vec<_>>(),
        top.iter()
            .map(|e| format!("{} public-text records", number(e.record_count)))
            .collect::<Vec<_>>(),
        top.iter()
            .map(|e| format!("{ORIGIN}/figures/{}", e.slug))
            .collect::<Vec<_>>()
    ]);
    Ok(Json(output).into_response())
}

fn alias(path: &str) -> Option<String> {
    let s = match path {
        "/map" => "/",
        "/topics/yowie-records" => "/figures/yowie",
        "/topics/bunyip-public-texts" => "/figures/bunyip",
        "/topics/australian-ghosts-apparitions" | "/labels/ghosts" | "/labels/apparition" => {
            "/figures/ghost"
        }
        "/topics/spirit-person-narratives" | "/labels/spirits" => "/figures/spirit",
        "/labels" | "/topics" => "/figures",
        _ if path.starts_with("/topics/") => "/figures",
        _ if path.starts_with("/labels/") => {
            return Some(path.replacen("/labels/", "/figures/", 1));
        }
        _ if path.len() > 1 && path.ends_with('/') && !path.starts_with("//") => {
            path.trim_end_matches('/')
        }
        _ => return None,
    };
    Some(s.to_owned())
}
fn accepts_gzip(h: &HeaderMap) -> bool {
    let mut wildcard = false;
    for header in h.get_all(ACCEPT_ENCODING) {
        let Ok(value) = header.to_str() else { continue };
        for item in value.split(',') {
            let mut parts = item.split(';');
            let token = parts.next().unwrap_or_default().trim();
            let allowed = parts.all(|part| {
                let Some((key, value)) = part.split_once('=') else {
                    return false;
                };
                key.trim().eq_ignore_ascii_case("q")
                    && value.trim().parse::<f32>().is_ok_and(|q| q > 0. && q <= 1.)
            });
            if token.eq_ignore_ascii_case("gzip") {
                return allowed;
            }
            if token == "*" {
                wildcard = allowed
            }
        }
    }
    wildcard
}
async fn show(State(st): State<Shared>, h: HeaderMap, u: Uri) -> ApiResult {
    let path = u.path();
    let redirect = |p: &str| {
        let loc = if let Some(q) = u.query() {
            format!("{p}?{q}")
        } else {
            p.to_owned()
        };
        Redirect::permanent(&loc).into_response()
    };
    if let Some(s) = alias(path) {
        return Ok(redirect(&s));
    }
    let key = path;
    let data = {
        let conn = st.db.lock().map_err(internal)?;
        if let Some(slug) = key
            .strip_prefix("/source/")
            .or_else(|| key.strip_prefix("/sources/"))
            .filter(|s| !s.contains('/'))
        {
            let path = format!("/sources/{slug}");
            let dest = conn
                .query_row(
                    "SELECT path FROM source_paths WHERE path=?1 OR id=?2",
                    params![path, slug.parse::<i64>().ok()],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(internal)?;
            if let Some(dest) = dest
                && dest != key
            {
                return Ok(redirect(&dest));
            }
        }
        if let Some(slug) = key.strip_prefix("/records/").filter(|s| !s.contains('/'))
            && let Ok(id) = slug.split('-').next().unwrap_or_default().parse::<i64>()
        {
            let dest = conn
                .query_row("SELECT path FROM record_paths WHERE id=COALESCE((SELECT canonical FROM merged_records WHERE id=?1),?1)", [id], |row| {
                    row.get::<_, String>(0)
                })
                .optional()
                .map_err(internal)?;
            if let Some(dest) = dest
                && dest != path
            {
                return Ok(redirect(&dest));
            }
        }
        conn.query_row(
            "SELECT mime,etag,body,path FROM pages WHERE path IN (?1,'/404') ORDER BY path=?1 DESC LIMIT 1",
            [key],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Vec<u8>>(2)?,row.get::<_,String>(3)?,
                ))
            },
        )
        .optional()
        .map_err(internal)?
    };
    let (mime, etag, bytes, actual) = data.ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    if actual == "/search" {
        return search_page(st, u, bytes).await;
    }
    let mut res = Response::builder()
        .header(CONTENT_TYPE, mime)
        .header(ETAG, &etag)
        .header(VARY, "Accept-Encoding")
        .header(CACHE_CONTROL, "public, max-age=0, must-revalidate");
    if actual != "/404"
        && h.get_all(IF_NONE_MATCH)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(','))
            .map(str::trim)
            .any(|tag| tag == "*" || tag.trim_start_matches("W/") == etag.trim_start_matches("W/"))
    {
        return res
            .status(StatusCode::NOT_MODIFIED)
            .body(Body::empty())
            .map_err(internal);
    }
    let bytes = if accepts_gzip(&h) {
        res = res.header(CONTENT_ENCODING, "gzip");
        bytes
    } else {
        let mut decoded = vec![];
        GzDecoder::new(&bytes[..])
            .read_to_end(&mut decoded)
            .map_err(internal)?;
        decoded
    };
    if actual == "/404" {
        res = res.status(StatusCode::NOT_FOUND);
    }
    res.body(Body::from(bytes)).map_err(internal)
}

async fn policy(req: Request, next: Next) -> Response {
    if req
        .headers()
        .get(HOST)
        .is_some_and(|v| v == "www.ausfigures.com")
    {
        let tail = req
            .uri()
            .path_and_query()
            .map(|p| p.as_str())
            .unwrap_or("/");
        return Redirect::permanent(&format!("{ORIGIN}{tail}")).into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    h.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    res
}
pub fn router(dir: &Path) -> Result<Router> {
    let dir = fs::canonicalize(dir)?;
    let lease = fs::File::open(dir.join("data/snapshot.json"))?;
    lease.lock_shared()?;
    let db = Connection::open_with_flags(
        dir.join("site.sqlite"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA cache_size=-4096;")?;
    let entries = serde_json::from_slice(&fs::read(dir.join("figures.json"))?)?;
    let directory = serde_json::from_slice(&fs::read(dir.join("dictionary.json"))?)?;
    let st = Arc::new(Store {
        _lease: lease,
        db: Mutex::new(db),
        entries,
        directory,
    });
    let assets = dir.join("assets");
    let mut app = Router::new()
        .route("/api/records", get(search))
        .route("/api/figures", get(suggestions))
        .route("/api/dictionary", get(dictionary))
        .route("/search-suggestions", get(suggestions))
        .route_service("/opengraph-image", ServeFile::new(assets.join("share.png")))
        .route_service("/twitter-image", ServeFile::new(assets.join("share.png")))
        .nest_service("/assets", ServeDir::new(&assets).precompressed_gzip())
        .nest_service(
            "/data/",
            ServeDir::new(dir.join("data")).append_index_html_on_directories(false),
        );
    for name in [
        "apple-icon.png",
        "favicon.ico",
        "icon-192.png",
        "icon-512.png",
        "icon.svg",
    ] {
        app = app.route_service(&format!("/{name}"), ServeFile::new(assets.join(name)));
    }
    Ok(app
        .fallback(get(show))
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn(policy))
        .with_state(st))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_encoding_overrides_wildcard() {
        for (value, wanted) in [
            ("*;q=1, gzip;q=0", false),
            ("GZip ; q=0.1", true),
            ("br, *", true),
            ("br", false),
            ("gzip;q=0, *", false),
        ] {
            let mut h = HeaderMap::new();
            h.insert(ACCEPT_ENCODING, HeaderValue::from_static(value));
            assert_eq!(accepts_gzip(&h), wanted, "{value}");
        }
    }
}
