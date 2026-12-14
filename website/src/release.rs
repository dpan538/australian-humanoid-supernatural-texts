//! Build a new read-only bundle alongside the last working one. A server holds
//! its resolved path so it never mixes data, HTML or an index from two builds.
use crate::{
    BASE_POINTS, BASE_RECORDS, ROOT,
    data::{CORRECTIONS, Data, FROZEN, Fields, digest},
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value as V, json};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
};

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut file = BufWriter::new(fs::File::create(path)?);
    serde_json::to_writer(&mut file, value)?;
    file.flush()?;
    Ok(())
}

fn metadata(base: &Path, file: &str) -> Result<V> {
    let bytes = fs::read(base.join(file))?;
    if file == "release-count-contract.json" {
        ensure!(
            digest(&bytes) == "03234f55def2d1cbf5dfdd9c37122057115a01a1e533a37975144c2e90faa59f",
            "wrong contract"
        );
    }
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn progress(d: &Data) -> V {
    let r = d.records.len();
    let m = d.map_points.len();
    let row = |n: usize, b: usize| json!({"current":n,"net_added":n-b,"target":b*2,"remaining":(b*2).saturating_sub(n)});
    json!({"decision":if r>=BASE_RECORDS*2 && m>=BASE_POINTS*2 {"STOP"} else {"CONTINUE"},
        "migration_ready":m>=BASE_POINTS*2,
        "records":row(r,BASE_RECORDS),"mapped_records":row(m,BASE_POINTS)})
}

pub fn annual(d: &Data) -> Vec<V> {
    let min = d.summary.n("earliest_year");
    let max = d.summary.n("latest_year");
    let mut items = vec![(0, 0); (max - min + 1) as usize];
    for r in &d.records {
        if let Some(y) = r.year() {
            let p = &mut items[(y - min) as usize];
            p.0 += 1;
            if r.mapped() {
                p.1 += 1;
            }
        }
    }
    items
        .into_iter()
        .enumerate()
        .map(|(i, (n, m))| json!({"year":min+i as i64,"recorded":n,"mapped":m}))
        .collect()
}

fn write_cards(out: &Path, base: &Path, d: &Data) -> Result<()> {
    let mut doc = metadata(base, "release-cards.json")?;
    doc["generated_at"] = json!(d.generated_at);
    let list = doc["cards"].as_array_mut().context("release cards")?;
    let start = list
        .iter()
        .position(|c| c.s("layer_type") != "accepted_public_record")
        .context("missing layers")?;
    ensure!(start == BASE_RECORDS, "old accepted layer mismatch");
    let added=d.records.iter().filter(|r|r.id()>4674).map(|r|json!({
        "id":format!("accepted_record_{}",r.id()), "canonical_id":r.id().to_string(),
        "canonical_url":r["url"],"url":r["url"],"badge":"Accepted record","card_type":"accepted_record_card",
        "caveat":"A public text documents an account. It does not verify the claim.",
        "display_label":"Accepted public record","layer_type":"accepted_public_record",
        "map_display_status":if r.mapped(){"accepted_public_map_point"}else{"not_public_map"},
        "public_record_status":"accepted_public_record","redirect_target":"",
        "source_family":r["source_type"],"source_name":r["source_name"],"state_or_region":r.s("state_territory"),
        "subtitle":r.first(&["publication","source_name"],""),"title":r["title"],
        "year_or_range":r.year().map(|y|y.to_string()).unwrap_or_else(||"undated".into())
    }));
    list.splice(start..start, added);
    for r in d.records.iter().filter(|r| r.n("merged_id") > 0) {
        let keep = r.id().to_string();
        let merge = r.n("merged_id").to_string();
        let accepted = |card: &V| card.s("layer_type") == "accepted_public_record";
        list.retain(|card| !accepted(card) || card.s("canonical_id") != merge);
        let card = list
            .iter_mut()
            .find(|card| accepted(card) && card.s("canonical_id") == keep)
            .context("canonical release card")?;
        card["title"] = r["title"].clone();
        card["subtitle"] = r["original_title"].clone();
    }
    ensure!(
        list.iter()
            .filter(|c| c.s("layer_type") == "accepted_public_record")
            .count()
            == d.records.len(),
        "accepted card count mismatch"
    );
    write_json(&out.join("release-cards.json"), &doc)
}

fn publish_data(out: &Path, base: &Path, d: &Data, id: &str, delta: &str) -> Result<()> {
    fs::create_dir_all(out)?;
    let n = d.records.len();
    let m = d.map_points.len();
    let mut counts = metadata(base, "release-counts.json")?;
    counts["accepted_public_map"] = json!(m);
    counts["accepted_public_records"] = json!(n);
    counts["generated_at"] = json!(d.generated_at);
    let mut contract = metadata(base, "release-count-contract.json")?;
    contract["release_id"] = json!(id);
    contract["generated_at"] = json!(d.generated_at);
    contract["counts"]["accepted_public_records"] = json!(n);
    contract["counts"]["accepted_public_map_points"] = json!(m);
    contract["comparisons"]["canonical"] = contract["counts"].clone();
    contract["comparisons"]["frontend"] =
        json!({"accepted_public_records":n,"accepted_public_map_points":m});
    contract["comparisons"]["map"]["accepted_public_map"] = json!(m);
    contract["comparisons"]["release_package"] = counts.clone();
    contract["comparisons"]["reviewed_delta"] =
        json!({"records":n-BASE_RECORDS,"points":m-BASE_POINTS});
    contract["warnings"] = json!([
        "The SQLite research inventory and the multi-layer 1926–2011 coverage audit are frozen reference layers. Public totals use the reviewed export."
    ]);
    ensure!(
        contract.s("status") == "PASS" && contract.list("failures").is_empty(),
        "source contract failed"
    );
    let mut charts = metadata(base, "release-charts.json")?;
    charts["generated_at"] = json!(d.generated_at);
    charts["contract_counts"] = contract["counts"].clone();
    // Coverage (37,964), redirects, leads and metadata are independent, previously
    // published research audits. Do not pretend to have re-run that research.
    let mut changed = 0;
    for c in charts["charts"].as_array_mut().context("charts")? {
        for r in c["data"].as_array_mut().context("chart layer")? {
            if r.s("layer") == "accepted_public_map" {
                r["count"] = json!(m);
                changed += 1;
            }
        }
        if c.list("data")
            .iter()
            .any(|v| v.s("layer") == "accepted_public_map")
        {
            c["generated_at"] = json!(d.generated_at);
        }
    }
    ensure!(changed == 1, "missing accepted chart");
    let annual = annual(d);
    ensure!(
        annual.iter().map(|r| r.n("recorded")).sum::<i64>() == d.summary.n("dated_record_count"),
        "annual total mismatch"
    );
    let gaps: Vec<_> = annual
        .iter()
        .filter(|r| r.n("recorded") == 0)
        .map(|r| r.year())
        .collect();
    let map_gaps: Vec<_> = annual
        .iter()
        .filter(|r| r.n("mapped") == 0)
        .map(|r| r.year())
        .collect();
    let corrections: Vec<V> = if delta.is_empty() {
        vec![]
    } else {
        serde_json::from_slice(CORRECTIONS)?
    };
    let manifest = json!({"corrections":corrections,"corrections_sha256":if delta.is_empty(){String::new()}else{digest(CORRECTIONS)},"release_id":id,"snapshot_date":d.generated_at,"frozen_sha256":FROZEN,
        "reviewed_sha256":delta,"progress":progress(d),"undated":d.summary["undated_record_count"],
        "unmapped":n-m,"empty_years":gaps,"empty_mapped_years":map_gaps,
        "indexable":d.records.iter().filter(|r|r.indexable()).count(),
        "public_pages":d.records.iter().filter(|r|r.page()).count()});
    write_json(&out.join("frontend-data.json"), d)?;
    write_json(&out.join("annual.json"), &annual)?;
    write_json(&out.join("release-counts.json"), &counts)?;
    write_json(&out.join("release-count-contract.json"), &contract)?;
    write_json(&out.join("release-charts.json"), &charts)?;
    write_json(&out.join("snapshot.json"), &manifest)?;
    write_cards(out, base, d)?;
    println!("{}", manifest["progress"]);
    Ok(())
}

pub fn dist() -> PathBuf {
    std::env::var_os("AUSFIGURES_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(ROOT).join("website/dist"))
}

pub fn build(baseline: bool) -> Result<PathBuf> {
    let root = Path::new(ROOT);
    let base = root.join("public/data");
    let mut data = Data::load(&base)?;
    let delta = if baseline {
        String::new()
    } else {
        data.append(&root.join("website/data/reviewed.csv"))?
    };
    let id = if baseline {
        "ausfigures-frozen".to_owned()
    } else {
        format!(
            "ausfigures-{}",
            &digest(format!("{FROZEN}:{delta}:{}", digest(CORRECTIONS)).as_bytes())[..12]
        )
    };
    let link = if baseline { "baseline" } else { "current" };
    let dist = dist();
    fs::create_dir_all(&dist)?;
    // Two builds must never rotate a release underneath one another.
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dist.join(".build.lock"))?;
    lock.try_lock()
        .context("another archive-build is running")?;
    let tick = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_nanos();
    let staging = format!("bundle-{link}-{}-{tick}", std::process::id());
    let dir = dist.join(&staging);
    fs::create_dir(&dir)?;
    let next = dist.join(format!(".{staging}"));
    let target = dist.join(link);
    let old = fs::read_link(&target).ok();
    let result = (|| -> Result<()> {
        publish_data(&dir.join("data"), &base, &data, &id, &delta)?;
        // Render from this exact in-memory snapshot.
        crate::site::publish(&dir, &data)?;
        std::os::unix::fs::symlink(&staging, &next)?;
        fs::rename(&next, &target)?;
        Ok(())
    })();
    if let Err(err) = result {
        let _ = fs::remove_file(&next);
        let _ = fs::remove_dir_all(&dir);
        return Err(err);
    }
    // Retain a single rollback copy. Only our generated, marked bundles can be pruned.
    if let Some(old) = old {
        let previous = dist.join(format!("{link}-previous"));
        if let Ok(stale) = fs::read_link(&previous) {
            let expected = format!("bundle-{link}-");
            if stale != old
                && stale != Path::new(&staging)
                && stale.components().count() == 1
                && stale.to_str().is_some_and(|s| s.starts_with(&expected))
                && let Ok(lease) = fs::File::open(dist.join(&stale).join("data/snapshot.json"))
                && lease.try_lock().is_ok()
            {
                fs::remove_dir_all(dist.join(&stale))?;
            }
            fs::remove_file(&previous)?;
        }
        std::os::unix::fs::symlink(old, &previous)?;
    }
    Ok(target)
}
