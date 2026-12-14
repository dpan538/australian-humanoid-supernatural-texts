//! The SQLite file is a private read-only page store, not a dump of the research DB.
//! Publication takes place in a single transaction. A build never fetches data.
use crate::{
    ROOT,
    catalog::{Catalog, record_url},
    data::{Data, Fields, digest},
    html::*,
};
use anyhow::Result;
use flate2::{Compression, write::GzEncoder};
use rusqlite::{Connection, params};
use serde_json::json;
use std::{fmt::Write as Format, fs, io::Write, path::Path};

pub struct Bundle<'a> {
    pub studies: &'a crate::similarity::Studies,
    pub db: &'a Connection,
    pub catalog: &'a Catalog<'a>,
}
impl Bundle<'_> {
    pub fn put(&self, path: &str, content_type: &str, body: &str) -> Result<()> {
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(body.as_bytes())?;
        let bytes = encoder.finish()?;
        let etag = format!("W/\"{}\"", &digest(&bytes)[..24]);
        self.db
            .prepare_cached("INSERT INTO pages VALUES (?1,?2,?3,?4)")?
            .execute(params![path, content_type, etag, bytes])?;
        Ok(())
    }
    pub fn fragment(&self, path: &str, html: &str) -> Result<()> {
        self.put(path, "text/html; charset=utf-8", html)
    }
    pub fn page(&self, path: &str, title: &str, desc: &str, body: &str) -> Result<()> {
        let doc = page(self.catalog, path, title, desc, body)?;
        self.fragment(path, &doc)
    }
    pub fn primary(&self, path: &str, title: &str, body: &str) -> Result<()> {
        self.page(path, &format!("{title} | AusFigures"), DESCRIPTION, body)
    }
}

fn assets(root: &Path, dir: &Path) -> Result<()> {
    let assets = dir.join("assets");
    fs::create_dir_all(assets.join("fonts"))?;
    for file in [
        "apple-icon.png",
        "favicon.ico",
        "icon-192.png",
        "icon-512.png",
    ] {
        fs::copy(root.join("public").join(file), assets.join(file))?;
    }
    fs::copy(root.join("app/icon.svg"), assets.join("icon.svg"))?;
    let src = root.join("website/assets");
    fs::copy(src.join("share.png"), assets.join("share.png"))?;
    fs::copy(src.join("fonts/OFL.txt"), assets.join("fonts/OFL.txt"))?;
    for file in fs::read_dir(src.join("fonts"))? {
        let f = file?;
        if f.path().extension().is_some_and(|ext| ext == "woff2") {
            fs::copy(f.path(), assets.join("fonts").join(f.file_name()))?;
        }
    }
    for file in fs::read_dir(&src)? {
        let f = file?;
        if f.path().extension().is_some_and(|ext| ext == "js") && f.file_name() != "theme.js" {
            fs::copy(f.path(), assets.join(f.file_name()))?;
        }
    }
    let mut css = fs::File::create(assets.join("site.css"))?;
    for path in [
        "website/assets/font.css",
        "app/globals.css",
        "app/mobile.css",
        "website/assets/motion.css",
        "website/assets/analysis.css",
        "website/assets/reading.css",
        "website/assets/white.css",
        "website/assets/comparisons.css",
        "website/assets/relationships.css",
        "website/assets/edition.css",
        "website/assets/phone.css",
    ] {
        writeln!(css, "{}", fs::read_to_string(root.join(path))?)?;
    }
    drop(css);
    // The inherited stylesheets are large. Compress them once at publication
    // instead of spending CPU on every navigation to a new page.
    for entry in fs::read_dir(&assets)? {
        let path = entry?.path();
        if matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("css" | "js")
        ) {
            let mut name = path.as_os_str().to_owned();
            name.push(".gz");
            let mut output = GzEncoder::new(fs::File::create(name)?, Compression::best());
            std::io::copy(&mut fs::File::open(&path)?, &mut output)?;
            output.finish()?;
        }
    }
    Ok(())
}

fn publish_metadata(b: &Bundle, root: &Path) -> Result<()> {
    let c = b.catalog;
    let date = &c.d.generated_at[..10];
    let mut sitemap = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">"#,
    );
    for path in STATIC_PATHS.into_iter().chain(FEATURED) {
        write!(
            sitemap,
            "<url><loc>{ORIGIN}{path}</loc><lastmod>{date}</lastmod></url>"
        )?;
    }
    sitemap.push_str("</urlset>");
    b.put("/sitemap.xml", "application/xml; charset=utf-8", &sitemap)?;
    b.put(
        "/opensearch.xml",
        "application/opensearchdescription+xml; charset=utf-8",
        include_str!("../meta/opensearch.xml"),
    )?;
    b.put(
        "/manifest.webmanifest",
        "application/manifest+json",
        include_str!("../meta/manifest.webmanifest"),
    )?;
    b.put(
        "/robots.txt",
        "text/plain; charset=utf-8",
        include_str!("../meta/robots.txt"),
    )?;
    for file in ["llms.txt", "llms-full.txt"] {
        let guide = fs::read_to_string(root.join("public").join(file))?;
        let content = format!(
            "{guide}\n## Release of {date}\n\n{} public records, {} mapped, {} dated, {} undated. The internal search covers {} records.\n",
            number(c.d.records.len()),
            number(c.d.map_flags.len()),
            number(c.d.summary.n("dated_record_count")),
            number(c.d.summary.n("undated_record_count")),
            number(c.index.len())
        );
        b.put(&format!("/{file}"), "text/plain; charset=utf-8", &content)?;
    }
    let mut feed = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>AusFigures — {TITLE}</title><link>{ORIGIN}</link><description>{DESCRIPTION}</description><language>en-AU</language>"#
    );
    for r in c.index.iter().take(50) {
        let link = format!("{ORIGIN}{}", record_url(r));
        write!(
            feed,
            "<item><title>{}</title><link>{link}</link><guid isPermaLink=\"true\">{link}</guid><description>{}</description><category>{}</category></item>",
            esc(r.s("title")),
            esc(r.s("snippet")),
            esc(r.first(&["ontology_code", "genre"], "public-text record"))
        )?;
    }
    feed.push_str("</channel></rss>");
    b.put("/feed.xml", "application/rss+xml; charset=utf-8", &feed)?;
    Ok(())
}

pub fn publish(dir: &Path, data: &Data) -> Result<()> {
    let root = Path::new(ROOT);
    assets(root, dir)?;
    let c = Catalog::new(data);
    let mut db = Connection::open(dir.join("site.sqlite"))?;
    db.execute_batch("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF; PRAGMA cache_size=-4096;")?;
    let tx = db.transaction()?;
    tx.execute_batch("CREATE TABLE pages(path TEXT PRIMARY KEY,mime TEXT,etag TEXT,body BLOB) WITHOUT ROWID;
      CREATE TABLE source_paths(id INTEGER PRIMARY KEY,path TEXT UNIQUE NOT NULL,name TEXT NOT NULL,term TEXT NOT NULL);
      CREATE TABLE record_paths(id INTEGER PRIMARY KEY,path TEXT UNIQUE NOT NULL);
      CREATE TABLE merged_records(id INTEGER PRIMARY KEY,canonical INTEGER NOT NULL);
      CREATE TABLE records(id INTEGER PRIMARY KEY,year INTEGER,source INTEGER,region TEXT,kind TEXT,period TEXT,figure TEXT,mapped INTEGER,info TEXT);
      CREATE VIRTUAL TABLE search USING fts5(title,label,source,location,snippet,tokenize='unicode61 remove_diacritics 2');")?;
    for r in data.records.iter().filter(|r| r.page()) {
        let path = record_url(r);
        tx.prepare_cached("INSERT INTO record_paths VALUES(?,?)")?
            .execute(params![r.id(), path])?;
        if r.n("merged_id") > 0 {
            tx.execute(
                "INSERT INTO merged_records VALUES(?,?)",
                params![r.n("merged_id"), r.id()],
            )?;
        }
        if !r.indexable() {
            continue;
        }
        let label = r.label();
        let place = r.first(
            &["map_place_name", "location_summary", "state_territory"],
            "",
        );
        let info = json!({"id":r.id(),"path":path,"title":r["title"],"label":label,"source":r["source_name"],
            "year":r["year"],"region":r["state_territory"],"mapped":r.mapped(),"place":place});
        tx.prepare_cached("INSERT INTO records VALUES(?,?,?,?,?,?,?,?,?)")?
            .execute(params![
                r.id(),
                r.year(),
                r.n("source_id"),
                r.s("state_territory"),
                r.s("ontology_code"),
                r.s("date_band"),
                label,
                r.mapped(),
                info.to_string()
            ])?;
        let terms = if crate::dialogs::sensitive(r) {
            String::new()
        } else {
            format!(
                "{} {}",
                r.s("snippet"),
                r["provenance"].s("figure_description")
            )
        };
        tx.prepare_cached(
            "INSERT INTO search(rowid,title,label,source,location,snippet) VALUES(?,?,?,?,?,?)",
        )?
        .execute(params![
            r.id(),
            r.s("title"),
            label,
            r.s("source_name"),
            place,
            terms
        ])?;
    }
    let (parallels, studies) = crate::similarity::build(&c, dir)?;
    let b = Bundle {
        studies: &studies,
        db: &tx,
        catalog: &c,
    };
    crate::release::write_json(&dir.join("figures.json"), &c.search_entries())?;
    b.primary(
        "/",
        "Australian Supernatural Humanoid Public-Text Archive",
        &crate::map::render(&c)?,
    )?;
    b.primary(
        "/density",
        "Density Explorer",
        &crate::density::render(&c, &studies)?,
    )?;
    publish_metadata(&b, root)?;
    crate::dialogs::publish(&b)?;
    crate::publication::publish(&b)?;
    crate::sources::publish(&b, &parallels)?;
    crate::dictionary::publish(&b, dir)?;
    crate::dashboard::publish(&b)?;
    tx.commit()?;
    Ok(())
}
