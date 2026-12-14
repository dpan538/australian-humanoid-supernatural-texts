//! Run against an already generated public bundle with 'make site-check'.
//! No live server, network traffic, API key or private research database is used.
use anyhow::{Result, ensure};
use ausfigures::{
    BASE_POINTS, BASE_RECORDS, ROOT,
    data::{Data, Fields, digest},
    html::{FEATURED, STATIC_PATHS},
    release::{annual, dist, progress},
    server::router,
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header::*},
};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};
use tower::ServiceExt;

#[test]
#[ignore = "requires a current bundle"]
fn snapshot_contract() -> Result<()> {
    let dir = dist().join("current").canonicalize()?;
    let read = |name: &str| -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(
            dir.join("data").join(name),
        )?)?)
    };
    let manifest = read("snapshot.json")?;
    let reviewed = fs::read(Path::new(ROOT).join("website/data/reviewed.csv"))?;
    ensure!(
        manifest["reviewed_sha256"] == digest(&reviewed),
        "Rebuild the site after editing reviewed.csv"
    );
    let additions = csv::Reader::from_reader(&reviewed[..])
        .records()
        .collect::<Result<Vec<_>, _>>()?;
    let mut d: Data = serde_json::from_slice(&fs::read(dir.join("data/frontend-data.json"))?)?;
    let corrections = fs::read(Path::new(ROOT).join("website/data/corrections.json"))?;
    assert_eq!(manifest["corrections_sha256"], digest(&corrections));
    assert_eq!(
        manifest["corrections"],
        serde_json::from_slice::<Value>(&corrections)?
    );
    let edits = manifest.list("corrections");
    assert_eq!(
        d.records.len() + edits.len(),
        BASE_RECORDS + additions.len()
    );
    assert!(d.map_points.len() >= 2 * BASE_POINTS);
    assert_eq!(manifest["progress"], progress(&d));
    // Verify that an expansion cannot silently rewrite any old record or point.
    {
        let frozen = Data::load(&Path::new(ROOT).join("public/data"))?;
        for (old, current) in [
            (&frozen.records, &d.records),
            (&frozen.map_points, &d.map_points),
            (&frozen.map_flags, &d.map_flags),
        ] {
            let by_id: std::collections::BTreeMap<_, _> =
                current.iter().map(|r| (r.id(), r)).collect();
            for r in old {
                if edits.iter().any(|e| e.n("merge") == r.id()) {
                    assert!(!by_id.contains_key(&r.id()));
                    continue;
                }
                if let Some(e) = edits.iter().find(|e| e.n("keep") == r.id()) {
                    let now = by_id[&r.id()];
                    assert_eq!(now["title"], e["title"]);
                    if r.get("url").is_some() && r.get("snippet").is_some() {
                        assert_eq!(now["original_title"], r["title"]);
                        assert_eq!(now["url"], e["url"]);
                        assert_eq!(now["merged_id"], e["merge"]);
                    }
                    for key in [
                        "map_latitude",
                        "map_longitude",
                        "latitude",
                        "longitude",
                        "state_territory",
                        "year",
                        "source_id",
                    ] {
                        assert_eq!(now[key], r[key]);
                    }
                    continue;
                }
                assert_eq!(
                    by_id.get(&r.id()).copied(),
                    Some(r),
                    "Changed ID {}",
                    r.id()
                );
            }
        }
    }
    let before = (
        &d.summary.clone(),
        &d.date_bands.clone(),
        &d.map_flags.clone(),
    );
    d.recount()?;
    assert_eq!(before, (&d.summary, &d.date_bands, &d.map_flags));
    let series = read("annual.json")?;
    assert_eq!(series.as_array().unwrap(), &annual(&d));
    let rows = series.as_array().unwrap();
    assert!(
        rows.windows(2)
            .all(|p| p[1].n("year") == p[0].n("year") + 1)
    );
    assert!(rows.iter().all(|p| p.n("recorded") >= p.n("mapped")));
    assert_eq!(
        rows.iter().map(|p| p.n("mapped")).sum::<i64>(),
        d.map_points.iter().filter(|p| p.year().is_some()).count() as i64
    );
    assert_eq!(
        rows.iter().map(|p| p.n("recorded")).sum::<i64>() + manifest.n("undated"),
        d.records.len() as i64
    );
    let db =
        Connection::open_with_flags(dir.join("site.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    assert_eq!(
        db.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))?,
        "ok"
    );
    let ids = |statement: &str| -> Result<BTreeSet<i64>> {
        Ok(db
            .prepare(statement)?
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<Result<_, _>>()?)
    };
    let searchable = d
        .records
        .iter()
        .filter(|v| v.indexable())
        .map(Fields::id)
        .collect::<BTreeSet<_>>();
    let pages = d
        .records
        .iter()
        .filter(|v| v.page())
        .map(Fields::id)
        .collect::<BTreeSet<_>>();
    assert_eq!(ids("SELECT rowid FROM search")?, searchable);
    assert_eq!(ids("SELECT id FROM records")?, searchable);
    assert_eq!(
        ids("SELECT id FROM record_paths JOIN pages USING(path)")?,
        pages
    );
    assert_eq!(
        ids("SELECT id FROM record_paths AS r JOIN pages AS p ON p.path='/parts/records/'||r.id")?,
        pages
    );
    assert_eq!(manifest.n("indexable"), searchable.len() as i64);
    assert_eq!(manifest.n("public_pages"), pages.len() as i64);
    let counts = read("release-counts.json")?;
    let cards = read("release-cards.json")?;
    let charts = read("release-charts.json")?;
    let contract = read("release-count-contract.json")?;
    assert_eq!(contract["release_id"], manifest["release_id"]);
    assert_eq!(contract["counts"], charts["contract_counts"]);
    assert_eq!(
        charts
            .list("charts")
            .iter()
            .flat_map(|chart| chart.list("data"))
            .filter(|item| item.s("layer") == "accepted_public_map")
            .map(|item| item.n("count"))
            .collect::<Vec<_>>(),
        [d.map_points.len() as i64]
    );
    assert_eq!(counts.n("accepted_public_map"), d.map_points.len() as i64);
    assert_eq!(counts.n("accepted_public_records"), d.records.len() as i64);
    assert_eq!(
        cards
            .list("cards")
            .iter()
            .filter(|c| c.s("layer_type") == "accepted_public_record")
            .count(),
        d.records.len()
    );
    Ok(())
}

async fn get(app: &Router, path: &str) -> Result<(StatusCode, Vec<u8>)> {
    let res = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty())?)
        .await?;
    Ok((
        res.status(),
        to_bytes(res.into_body(), 16 * 1024 * 1024).await?.to_vec(),
    ))
}

#[tokio::test]
#[ignore = "requires a current bundle"]
async fn routes_and_source_scope() -> Result<()> {
    let app = router(&dist().join("current"))?;
    for p in STATIC_PATHS.into_iter().chain(FEATURED).chain([
        "/records",
        "/records/page/2",
        "/places",
        "/periods",
        "/narrative-types",
        "/places/wa",
        "/narrative-types/ghost-legend",
        "/assets/site.css",
        "/assets/fonts/OFL.txt",
        "/assets/site.js",
        "/feed.xml",
        "/robots.txt",
        "/llms.txt",
        "/llms-full.txt",
        "/data/methods.json",
        "/opensearch.xml",
        "/sitemap.xml",
        "/manifest.webmanifest",
        "/opengraph-image",
        "/twitter-image",
        "/parts/search",
        "/parts/figures/ghost",
        "/parts/records/4095",
        "/parts/dashboard/locations/all/wide",
        "/parts/dashboard/sources/all/base",
        "/data/snapshot.json",
        "/data/annual.json",
        "/api/dictionary?q=yowie",
    ]) {
        let (status, bytes) = get(&app, p).await?;
        assert_eq!(status, 200, "{p}");
        assert!(!bytes.is_empty(), "{p}");
        if p.ends_with("-image") {
            assert!(bytes.starts_with(b"\x89PNG"))
        }
    }
    let (_, bytes) = get(&app, "/").await?;
    let page = String::from_utf8(bytes)?;
    let manifest: Value = serde_json::from_slice(&get(&app, "/data/snapshot.json").await?.1)?;
    assert_eq!(
        page.matches("class=\"record-flag record-flag-dot ").count(),
        manifest["progress"]["mapped_records"].n("current") as usize
    );
    assert!(!page.contains("/_next/"));
    for path in ["/text-neighbours.json", "/data/text-neighbours.json"] {
        assert_eq!(get(&app, path).await?.0, 404);
    }
    let (status, bytes) = get(&app, "/api/records?q=ghost&mapped=true&region=NSW").await?;
    assert_eq!(status, 200);
    let results: Value = serde_json::from_slice(&bytes)?;
    assert!(!results.list("results").is_empty());
    assert!(
        results
            .list("results")
            .iter()
            .all(|r| r.b("mapped") && r.s("region") == "NSW")
    );
    for p in [
        "/api/records",
        "/api/records?year=1900",
        "/api/figures?q=spirit",
        "/search-suggestions?q=ghost",
    ] {
        assert_eq!(get(&app, p).await?.0, 200, "{p}");
    }
    for p in [
        "/site.sqlite",
        "/data/reviewed.csv",
        "/data/processed",
        "/.work/reading.sqlite",
        "/not-found",
    ] {
        assert_eq!(get(&app, p).await?.0, 404, "{p}");
    }
    let redirect = app
        .clone()
        .oneshot(Request::get("/map?x=1").body(Body::empty())?)
        .await?;
    assert_eq!(redirect.headers()[LOCATION], "/?x=1");
    assert_eq!(get(&app, "/records/4095").await?.0, 308);
    let compressed = app
        .clone()
        .oneshot(
            Request::get("/")
                .header(ACCEPT_ENCODING, "gzip")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(compressed.headers()[CONTENT_ENCODING], "gzip");
    let css = app
        .clone()
        .oneshot(
            Request::get("/assets/site.css")
                .header(ACCEPT_ENCODING, "gzip")
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(css.headers()[CONTENT_ENCODING], "gzip");
    assert!(
        css.headers()[CONTENT_TYPE]
            .to_str()?
            .starts_with("text/css")
    );
    let encoded = to_bytes(css.into_body(), 1024 * 1024).await?;
    assert_eq!(
        encoded.as_ref(),
        fs::read(dist().join("current/assets/site.css.gz"))?
    );
    let mut plain = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&encoded[..]), &mut plain)?;
    assert_eq!(plain, get(&app, "/assets/site.css").await?.1);
    let cached = app
        .oneshot(
            Request::get("/")
                .header(IF_NONE_MATCH, &compressed.headers()[ETAG])
                .body(Body::empty())?,
        )
        .await?;
    assert_eq!(cached.status(), 304);
    Ok(())
}

#[test]
#[ignore = "requires a current bundle"]
fn text_candidates_use_eligible_cross_source_pairs() -> Result<()> {
    let dir = dist().join("current");
    let d: Data = serde_json::from_slice(&fs::read(dir.join("data/frontend-data.json"))?)?;
    let results: Value = serde_json::from_slice(&fs::read(dir.join("text-neighbours.json"))?)?;
    let by_id: std::collections::BTreeMap<_, _> = d.records.iter().map(|r| (r.id(), r)).collect();
    assert_eq!(results.n("public") as usize, d.records.len());
    assert_eq!(
        results.n("indexable") as usize,
        d.records.iter().filter(|r| r.indexable()).count()
    );
    assert!(results.n("vectorized") <= results.n("eligible"));
    assert!(results.n("eligible") <= results.n("indexable"));
    let mut seen = BTreeSet::new();
    let mut last = 1.;
    for pair in results.list("pairs") {
        let a = by_id[&pair.n("a")];
        let b = by_id[&pair.n("b")];
        assert!(a.id() < b.id() && seen.insert((a.id(), b.id())));
        assert_ne!(a.n("source_id"), b.n("source_id"));
        assert_ne!(a.s("source_name"), b.s("source_name"));
        assert_ne!(a.s("url"), b.s("url"));
        assert!((0.2..=last).contains(&pair.f("cosine")));
        last = pair.f("cosine");
        for r in [a, b] {
            assert!(r.indexable() && !ausfigures::dialogs::sensitive(r));
            assert_eq!(r.n("involves_indigenous_knowledge"), 0);
            assert!(!r.s("publicness_level").contains("metadata"));
        }
    }
    let published: Value = serde_json::from_str(include_str!("../data/text-parallels.json"))?;
    for row in published.as_array().unwrap() {
        assert!(seen.contains(&(row[0].as_i64().unwrap(), row[1].as_i64().unwrap())));
    }
    Ok(())
}

#[test]
#[ignore = "requires a current bundle"]
fn semantic_index_is_a_subset_and_clusters_partition_it() -> Result<()> {
    let dir = dist().join("current");
    let d: Data = serde_json::from_slice(&fs::read(dir.join("data/frontend-data.json"))?)?;
    let audit: Value = serde_json::from_slice(&fs::read(dir.join("semantic-audit.json"))?)?;
    let mut ids = BTreeSet::new();
    let rows: std::collections::BTreeMap<_, _> = d.records.iter().map(|r| (r.id(), r)).collect();
    for group in audit.list("groups") {
        assert!(!group.s("terms").is_empty());
        for value in group.list("ids") {
            let id = value.as_i64().unwrap();
            assert!(ids.insert(id));
            let r = rows[&id];
            assert!(r.indexable() && !ausfigures::dialogs::sensitive(r));
            assert!(
                !r.b("involves_indigenous_knowledge") && r.n("involves_indigenous_knowledge") == 0
            );
            assert!(!r.s("publicness_level").contains("metadata"));
        }
    }
    assert_eq!(ids.len(), audit.n("encoded") as usize);
    assert!(!ids.is_empty());
    let mut seen = std::collections::BTreeMap::<i64, BTreeSet<_>>::new();
    for pair in audit.list("links") {
        let (a, b) = (pair.n("a"), pair.n("b"));
        assert!(ids.contains(&a) && ids.contains(&b));
        assert_ne!(rows[&a].n("source_id"), rows[&b].n("source_id"));
        assert_ne!(rows[&a].s("source_name"), rows[&b].s("source_name"));
        assert!((0.59999..=1.).contains(&pair.f("semantic")));
        assert!(pair.f("lexical") >= 0.01499);
        let hits = seen.entry(a).or_default();
        assert!(hits.insert(b) && hits.len() <= 3);
    }
    assert_eq!(seen.len(), audit.n("queries") as usize);
    let meta: Value = serde_json::from_slice(&fs::read(dir.join("data/methods.json"))?)?;
    let ablation = &meta["title_ablation"];
    assert_eq!(
        ablation.n("tested") + ablation.n("unscored"),
        meta.n("unique_pairs")
    );
    assert!(ablation.n("tested") > 0 && ablation.n("below_060") <= ablation.n("tested"));
    let experiment: Value = serde_json::from_slice(include_bytes!(
        "../../docs/rust-migration/title-ablation.json"
    ))?;
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join("data/snapshot.json"))?)?;
    if experiment["snapshot"] == manifest["release_id"] {
        assert_eq!(experiment["all"]["pairs"], ablation["tested"]);
        assert_eq!(
            experiment["all"]["below_060_after_removal"],
            ablation["below_060"]
        );
        for (file, key) in [
            ("minilm-v1.bin", "index_sha256"),
            ("excerpt-v1.bin", "excerpt_index_sha256"),
        ] {
            assert_eq!(
                digest(&fs::read(Path::new(ROOT).join("website/data").join(file))?),
                experiment[key]
            );
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires a current bundle"]
async fn navigation_and_identity() -> Result<()> {
    let dir = dist().join("current");
    let app = router(&dir)?;
    for path in [
        "/",
        "/about",
        "/density",
        "/dashboard",
        "/source",
        "/figures",
        "/figures/yowie",
        "/records/5531-two-campers-compare-sounds-in-eastern-victoria",
        "/search",
        "/sources",
        "/terms",
        "/contact",
        "/privacy",
    ] {
        let (status, html) = get(&app, path).await?;
        assert_eq!(status, 200, "{path}");
        let page = String::from_utf8(html)?;
        assert_eq!(page.matches("<main").count(), 1, "{path}");
        assert_eq!(page.matches("<h1").count(), 1, "{path}");
        assert!(!page.contains("href=\"\""), "{path}");
        if path.starts_with("/records/") {
            assert!(page.contains("/sources/99-yowie-central"));
            assert!(!page.contains(">2,026<"));
        }
    }
    let db =
        Connection::open_with_flags(dir.join("site.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let missing: i64 = db.query_row(
        "SELECT COUNT(*) FROM source_paths s LEFT JOIN pages p USING (path) WHERE p.path IS NULL",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(missing, 0);
    let (_, bytes) = get(&app, "/sources/99-yowie-central").await?;
    let profile = String::from_utf8(bytes)?;
    assert!(profile.contains("<h1>Yowie Central</h1>") && profile.contains("/records/5531-"));
    for (from, to) in [
        (
            "/source/99-yowie-central?test=1",
            "/sources/99-yowie-central?test=1",
        ),
        ("/sources/99", "/sources/99-yowie-central"),
        (
            "/records/4257-tiwi-islands-prepare-for-cyclone-fina",
            "/records/4235-monte-cristo-homestead-goes-on-sale-in-junee",
        ),
    ] {
        let res = app
            .clone()
            .oneshot(Request::get(from).body(Body::empty())?)
            .await?;
        assert_eq!(res.status(), 308);
        assert_eq!(res.headers()[LOCATION], to);
    }
    for path in ["/sources/missing", "/nonexistent"] {
        let (status, html) = get(&app, path).await?;
        assert_eq!(status, 404);
        let page = String::from_utf8(html)?;
        assert!(
            page.contains("Page not found")
                && page.contains("publication-footer")
                && page.contains("noindex")
        );
    }
    let (_, bytes) = get(&app, "/search?q=yowie%20central").await?;
    let results = String::from_utf8(bytes)?;
    assert!(results.contains("/sources/99-yowie-central") && results.contains("/records/5531-"));
    let (_, bytes) = get(&app, "/search?q=%234257").await?;
    assert!(String::from_utf8(bytes)?.contains("/records/4235-monte-cristo"));
    let (_, bytes) = get(&app, "/search?q=%22%3E%3Cscript%3E").await?;
    assert!(String::from_utf8(bytes)?.contains("&quot;&gt;&lt;script&gt;"));
    Ok(())
}
