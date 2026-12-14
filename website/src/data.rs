//! Read only the released public snapshot and explicitly reviewed additions.
//! A narrative and a place assertion are different units. In particular, a
//! performance, an author's address and a publication city cannot make a flag.
use crate::{BASE_POINTS, BASE_RECORDS, STATES};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value as V, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap as Map, BTreeSet as Set},
    fs,
    path::Path,
};

pub const FROZEN: &str = "bd2a0f0c9d838e8df5950884333d8d0853cf80c69c34b42f1b7bb32e323c374d";
pub const CORRECTIONS: &[u8] = include_bytes!("../data/corrections.json");

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Version-one fields are intentionally retained verbatim for old record IDs.
#[derive(Serialize, Deserialize)]
pub struct Data {
    pub schema_version: String,
    pub generated_at: String,
    pub scope: V,
    pub summary: V,
    pub date_bands: Vec<V>,
    pub attention_windows: Vec<V>,
    pub records: Vec<V>,
    pub locations: Vec<V>,
    pub map_points: Vec<V>,
    pub map_flags: Vec<V>,
    pub map_clusters: Vec<V>,
    pub broad_locations: Vec<V>,
    pub figures: Vec<V>,
    pub queries: Vec<V>,
    pub sources: Vec<V>,
    pub attention_series: Vec<V>,
}

pub trait Fields {
    fn s(&self, key: &str) -> &str;
    fn n(&self, key: &str) -> i64;
    fn f(&self, key: &str) -> f64;
    fn b(&self, key: &str) -> bool;
    fn list(&self, key: &str) -> &[V];
    fn id(&self) -> i64 {
        self.n("record_id")
    }
    fn year(&self) -> Option<i64>;
    fn mapped(&self) -> bool {
        self.b("has_strict_map_point")
    }
    fn label(&self) -> &str {
        self.first(&["canonical_figure_guess", "canonical_figure"], "uncoded")
    }
    fn first<'a>(&'a self, keys: &[&str], default: &'a str) -> &'a str {
        keys.iter()
            .map(|k| self.s(k))
            .find(|v| !v.is_empty())
            .unwrap_or(default)
    }
    fn page(&self) -> bool {
        !matches!(self.s("include_status"), "control_only" | "exclude_core")
            && self.s("ontology_code") != "non_humanoid_control"
            && ["title", "url", "source_name"]
                .iter()
                .all(|k| !self.s(k).is_empty())
    }
    fn indexable(&self) -> bool {
        let flag = self.s("ethics_flag");
        self.page() && (flag == "ok_public" || flag.starts_with("public_"))
    }
}
impl Fields for V {
    fn s(&self, k: &str) -> &str {
        self[k].as_str().unwrap_or("")
    }
    fn n(&self, k: &str) -> i64 {
        self[k].as_i64().unwrap_or(0)
    }
    fn f(&self, k: &str) -> f64 {
        self[k].as_f64().unwrap_or(0.)
    }
    fn b(&self, k: &str) -> bool {
        self[k].as_bool().unwrap_or(false)
    }
    fn list(&self, k: &str) -> &[V] {
        self[k].as_array().map(Vec::as_slice).unwrap_or_default()
    }
    fn year(&self) -> Option<i64> {
        self["year"].as_i64()
    }
}

fn state(v: &V) -> &str {
    v.s("state_territory")
}

#[derive(Debug, Deserialize)]
struct Addition {
    record_id: i64,
    source_id: i64,
    author: String,
    candidate_status: String,
    source_name: String,
    source_type: String,
    source_tier: String,
    title: String,
    publication_or_organisation: String,
    publication_date_text: String,
    access_date: String,
    url: String,
    external_id: String,
    publicness_status: String,
    rights_access_status: String,
    narrative_type: String,
    secondary_role: String,
    australian_relation: String,
    humanoid_basis: String,
    source_label: String,
    location_text: String,
    location_role: String,
    ethics_review_status: String,
    cultural_sensitivity: String,
    evidence_summary: String,
    latitude: Option<f64>,
    longitude: Option<f64>,
    location_precision: String,
    geocode_source: String,
    geocode_verification_status: String,
    coordinate_evidence_note: String,
    duplicate_check_status: String,
    quality_class: String,
    jurisdiction_state: String,
    date_role: String,
    source_locator: String,
    query_id: String,
    geocode_reference_url: String,
    release_status: String,
    evidence_sha256: String,
}

fn nonblank(values: &[&str]) -> bool {
    values.iter().all(|s| !s.trim().is_empty())
}
fn safe_url(s: &str) -> bool {
    s.parse::<axum::http::Uri>().is_ok_and(|url| {
        matches!(url.scheme_str(), Some("https" | "http"))
            && url.host().is_some()
            && !url.authority().unwrap().as_str().contains('@')
    })
}

impl Addition {
    fn validate(&self) -> Result<Option<i64>> {
        ensure!(
            self.candidate_status == "accepted"
                && self.release_status == "staged"
                && self.publicness_status == "public"
                && self.ethics_review_status == "ok_public"
                && self.cultural_sensitivity == "none_identified"
                && self.duplicate_check_status == "unique"
                && matches!(self.quality_class.as_str(), "A" | "B" | "C")
                && matches!(self.source_tier.as_str(), "A" | "B" | "C")
                && self.source_type != "academic_metadata"
                && !matches!(
                    self.secondary_role.as_str(),
                    "catalogue_metadata" | "source_pointer" | "unresolved_lead"
                ),
            "not a reviewed, public narrative"
        );
        ensure!(
            nonblank(&[
                &self.external_id,
                &self.title,
                &self.source_name,
                &self.source_type,
                &self.publication_or_organisation,
                &self.publication_date_text,
                &self.date_role,
                &self.access_date,
                &self.rights_access_status,
                &self.source_locator,
                &self.australian_relation,
                &self.humanoid_basis,
                &self.source_label,
                &self.narrative_type,
                &self.location_role,
                &self.evidence_summary,
                &self.query_id
            ]) && safe_url(&self.url),
            "incomplete evidence"
        );
        ensure!(
            self.jurisdiction_state.is_empty()
                || STATES.contains(&self.jurisdiction_state.as_str()),
            "unknown jurisdiction"
        );
        match (self.latitude, self.longitude) {
            (None, None) => ensure!(
                self.geocode_verification_status == "pending",
                "verified with no coordinate"
            ),
            (Some(lat), Some(lon)) => {
                ensure!(
                    (-44.5..=-9.).contains(&lat)
                        && (112.0..=154.5).contains(&lon)
                        && matches!(
                            self.location_role.as_str(),
                            "alleged_event_location"
                                | "apparition_location"
                                | "legend_associated_place"
                                | "narrative_setting"
                                | "rumour_circulation_place"
                        )
                        && matches!(
                            self.location_precision.as_str(),
                            "exact_site" | "town" | "locality" | "named_feature"
                        )
                        && matches!(
                            self.geocode_verification_status.as_str(),
                            "verified_gazetteer_point"
                                | "verified_place"
                                | "verified_locality"
                                | "verified_institutional_coordinate"
                        )
                        && nonblank(&[
                            &self.location_text,
                            &self.geocode_source,
                            &self.coordinate_evidence_note,
                            &self.jurisdiction_state
                        ])
                        && safe_url(&self.geocode_reference_url),
                    "unverified map evidence"
                );
            }
            _ => anyhow::bail!("partial coordinate"),
        }
        if self.date_role == "undated" {
            return Ok(None);
        }
        let y: i64 = self
            .publication_date_text
            .split('-')
            .next()
            .unwrap_or_default()
            .parse()?;
        ensure!(
            (1825..=2026).contains(&y),
            "outside the published date bands"
        );
        Ok(Some(y))
    }
}

impl Data {
    pub fn load(base: &Path) -> Result<Self> {
        let bytes = fs::read(base.join("frontend-data.json"))?;
        ensure!(
            digest(&bytes) == FROZEN,
            "The baseline has changed. Review the release and its two targets."
        );
        let mut data: Data = serde_json::from_slice(&bytes)?;
        drop(bytes);
        ensure!(
            data.scope.b("public_only") && data.schema_version == "frontend-data/v1",
            "not a public export"
        );
        ensure!(
            data.records.len() == BASE_RECORDS && data.map_points.len() == BASE_POINTS,
            "unexpected frozen counts"
        );
        let summary = data.summary.clone();
        let bands = data.date_bands.clone();
        let flags = std::mem::take(&mut data.map_flags);
        data.recount()?;
        ensure!(summary == data.summary, "baseline summary regression");
        ensure!(bands == data.date_bands, "baseline period regression");
        ensure!(flags == data.map_flags, "baseline flag regression");
        Ok(data)
    }

    // Only explicit, source-checked decisions can supersede frozen IDs.
    // A shared URL by itself is insufficient (anthologies and reprints).
    fn correct_segments(&mut self) -> Result<()> {
        let changes: Vec<V> = serde_json::from_slice(CORRECTIONS)?;
        for row in changes {
            let (keep, merge) = (row.n("keep"), row.n("merge"));
            ensure!(
                keep != merge && row.s("url").starts_with("https://"),
                "invalid merge"
            );
            for id in [keep, merge] {
                let r = self
                    .records
                    .iter()
                    .find(|r| r.id() == id)
                    .context("missing segment")?;
                ensure!(
                    r["url"] == row["url"]
                        && r["title"] == row["episode"]
                        && r.mapped()
                        && r.indexable(),
                    "segment mismatch {id}"
                );
            }
            self.records.retain(|r| r.id() != merge);
            let r = self
                .records
                .iter_mut()
                .find(|r| r.id() == keep)
                .context("canonical segment")?;
            r["title"] = row["title"].clone();
            r["snippet"] = row["snippet"].clone();
            r["merged_id"] = json!(merge);
            r["original_title"] = row["episode"].clone();
            r["location_summary"] = json!("Monte Cristo Homestead, Junee, NSW");
            r["provenance"] = json!({"source_locator":row["locator"],"review_date":row["date"],"correction":row["reason"]});
            r["map_evidence_text"] = row["locator"].clone();
            for layer in [
                &mut self.map_points,
                &mut self.locations,
                &mut self.broad_locations,
            ] {
                layer.retain(|p| p.id() != merge);
                for p in layer.iter_mut().filter(|p| p.id() == keep) {
                    p["title"] = row["title"].clone();
                    p["evidence_text"] = row["locator"].clone();
                }
            }
            if self.generated_at[..10] < *row.s("date") {
                self.generated_at = format!("{}T00:00:00+00:00", row.s("date"));
            }
        }
        Ok(())
    }

    pub fn append(&mut self, path: &Path) -> Result<String> {
        let bytes = fs::read(path)?;
        let mut csv = csv::Reader::from_reader(&bytes[..]);
        let mut citations = Set::new();
        let mut summaries = Set::new();
        let mut keys: Set<String> = self
            .records
            .iter()
            .map(|r| r.s("external_id").to_owned())
            .collect();
        let mut ids: Set<i64> = self.records.iter().map(Fields::id).collect();
        let mut newest = String::new();
        let existing_urls: Set<_> = self.records.iter().map(|r| url_key(r.s("url"))).collect();
        for row in csv.deserialize::<Addition>() {
            let row = row?;
            let year = row
                .validate()
                .with_context(|| format!("invalid review {}", row.external_id))?;
            let url = url_key(&row.url);
            ensure!(
                row.record_id > 4674
                    && ids.insert(row.record_id)
                    && keys.insert(row.external_id.clone())
                    && !existing_urls.contains(&url)
                    && citations.insert((url, normal(&row.source_locator)))
                    && summaries.insert(normal(&row.evidence_summary)),
                "duplicate source, locator, text or ID in {}",
                row.external_id
            );
            if row.access_date > newest {
                newest = row.access_date.clone();
            }
            self.add(row, year)?;
        }
        if !newest.is_empty() {
            self.generated_at = format!("{newest}T00:00:00+00:00");
        }
        self.correct_segments()?;
        self.records
            .sort_by_key(|r| (r.year().unwrap_or(i64::MAX), r.id()));
        self.recount()?;
        Ok(digest(&bytes))
    }

    fn add(&mut self, a: Addition, year: Option<i64>) -> Result<()> {
        let source = self
            .sources
            .iter()
            .find(|s| s.n("source_id") == a.source_id);
        if let Some(s) = source {
            ensure!(
                s.s("source_name") == a.source_name && s.s("source_type") == a.source_type,
                "source ID collision"
            );
        } else {
            ensure!(a.source_id > 54, "reserved source ID");
            self.sources.push(json!({"source_id":a.source_id,"source_name":a.source_name,
                "source_type":a.source_type,"base_url":a.url.split('/').take(3).collect::<Vec<_>>().join("/"),
                "access_method":"public_source_review","publicness_level":"public_page","ethics_notes":a.rights_access_status}));
        }
        let band = match year {
            None => "undated",
            Some(y) => self
                .date_bands
                .iter()
                .find(|b| b.n("start") <= y && y <= b.n("end"))
                .context("missing band")?
                .s("id"),
        };
        let mapped = a.latitude.is_some();
        let jurisdiction = (!a.jurisdiction_state.is_empty()).then_some(&a.jurisdiction_state);
        let precision = if mapped {
            &a.location_precision
        } else if jurisdiction.is_some() {
            "state_or_territory"
        } else {
            "unmapped"
        };
        // A date on a catalogue entry is often the reported year. Never label it a publication date.
        let publication_date = a
            .date_role
            .contains("publication")
            .then_some(&a.publication_date_text);
        let (label, label_basis) = crate::intake::label(&a.source_label, &a.narrative_type);
        let mut r = json!({
            "record_id":a.record_id,"source_id":a.source_id,"query_id":null,"figure_id":null,
            "external_id":a.external_id,"title":a.title,"publication":a.publication_or_organisation,
            "author":a.author,"date_published":publication_date,"year":year,"url":a.url,
            "snippet":a.evidence_summary,"publicness_level":"public_page","ingestion_status":"reviewed_public",
            "source_name":a.source_name,"source_type":a.source_type,"canonical_figure":null,"cluster":null,
            "tier":null,"include_status":null,"figure_humanoid_degree":null,"ontology_default":null,
            "involves_indigenous_knowledge":0,"canonical_figure_guess":label,"figure_name_as_printed":null,
            "ontology_code":a.narrative_type,"humanoid_degree_code":"explicit_humanoid",
            "source_voice":a.secondary_role,"genre":a.narrative_type,"publicness_code":"public_source",
            "relevance_code":"relevant","ethics_flag":"ok_public","coding_notes":a.source_locator
        });
        let more = json!({
            "location_summary":a.location_text,"state_territory":jurisdiction,"location_precision_status":precision,
            "has_strict_map_point":mapped,"map_latitude":a.latitude,"map_longitude":a.longitude,
            "map_place_name":mapped.then_some(&a.location_text),"map_location_role":mapped.then_some(&a.location_role),
            "map_location_type":mapped.then_some(precision),"map_geocode_source":mapped.then_some(&a.geocode_source),
            "map_verification_status":mapped.then_some(&a.geocode_verification_status),"map_confidence":mapped.then_some("medium"),
            "map_evidence_text":mapped.then_some(&a.location_text),"date_band":band,
            "provenance":{"access_date":a.access_date,"source_locator":a.source_locator,"date_role":a.date_role,
             "date_text":a.publication_date_text,"rights":a.rights_access_status,"query":a.query_id,
             "figure_description":a.source_label,"label_basis":label_basis,
             "australian_relation":a.australian_relation,"role":a.location_role,
             "coordinate_citation":a.geocode_reference_url,"coordinate_evidence":a.coordinate_evidence_note,
             "source_digest":a.evidence_sha256}
        });
        r.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        if jurisdiction.is_some() {
            let loc = json!({
                "record_id":a.record_id,"relation_type":a.location_role,"evidence_text":a.location_text,
                "confidence":if mapped {"medium"} else {"broad"},"notes":a.coordinate_evidence_note,
                "place_name":a.location_text,"region":null,"state_territory":jurisdiction,"country":"Australia",
                "latitude":a.latitude,"longitude":a.longitude,"location_type":precision,
                "geocode_source":a.geocode_source,"verification_status":a.geocode_verification_status,
                "year":year,"title":a.title,"canonical_figure":label,"date_band":band,
                "source_name":a.source_name,"source_type":a.source_type,"publication":a.publication_or_organisation,
                "url":a.url,"ingestion_status":"reviewed_public"
            });
            self.locations.push(loc.clone());
            if mapped {
                self.map_points.push(loc)
            } else {
                self.broad_locations.push(loc)
            }
        }
        self.records.push(r);
        Ok(())
    }

    pub fn recount(&mut self) -> Result<()> {
        let records = &self.records;
        let points = &self.map_points;
        let by_id: Map<_, _> = records.iter().map(|r| (r.id(), r)).collect();
        ensure!(by_id.len() == records.len(), "duplicate record ID");
        let eligible: Set<_> = records
            .iter()
            .filter(|r| r.mapped())
            .map(Fields::id)
            .collect();
        ensure!(
            eligible.len() == points.len() && eligible == points.iter().map(Fields::id).collect(),
            "strict record and point IDs differ"
        );
        for p in points {
            let r = by_id[&p.id()];
            ensure!(
                STATES.contains(&state(p))
                    && state(p) == state(r)
                    && p.year() == r.year()
                    && p["latitude"].is_number()
                    && p["longitude"].is_number()
                    && p["latitude"] == r["map_latitude"]
                    && p["longitude"] == r["map_longitude"],
                "record/coordinate mismatch {}",
                p.id()
            );
        }
        self.map_flags=points.iter().map(|p|json!({
            "flag_id":format!("mapped:{}",p.id()), "record_id":p.id(),"state_territory":p["state_territory"],
            "x":p["longitude"],"y":p["latitude"],"stem_dx":0,"stem_dy":0,"display_precision":"precise_point",
            "source_location_type":p["location_type"],"confidence":p["confidence"],"title":p["title"],
            "year":p["year"],"canonical_figure":p["canonical_figure"]
        })).collect();
        let mut all_states = Map::new();
        let mut corpus_states = Map::new();
        let mut mapped_states = Map::new();
        for code in STATES {
            let n = self
                .locations
                .iter()
                .filter(|l| state(l) == code)
                .map(Fields::id)
                .collect::<Set<_>>()
                .len();
            all_states.insert(code, n);
            corpus_states.insert(code, records.iter().filter(|r| state(r) == code).count());
            mapped_states.insert(code, points.iter().filter(|p| state(p) == code).count());
            let c = self
                .map_clusters
                .iter_mut()
                .find(|c| state(c) == code)
                .context("state cluster missing")?;
            c["record_count"] = json!(n);
        }
        let mut years = Map::new();
        let mut labels = Map::new();
        let mut ontology = Map::new();
        let mut ethics = Map::new();
        let mut types = Map::new();
        let mut rollup: Map<&str, Map<&str, usize>> = Map::new();
        for r in records {
            if let Some(year) = r.year() {
                *years.entry(year).or_insert(0usize) += 1;
            }
            *labels.entry(r.label()).or_insert(0usize) += 1;
            *ontology
                .entry(r.first(&["ontology_code", "ontology_default"], "uncoded"))
                .or_insert(0usize) += 1;
            *ethics
                .entry(r.first(&["ethics_flag"], "uncoded"))
                .or_insert(0usize) += 1;
            *types
                .entry(r.first(&["source_type"], "unknown"))
                .or_insert(0usize) += 1;
        }
        for (rows, key) in [(records, "record_count"), (&self.queries, "query_count")] {
            for row in rows {
                let ty = row.first(&["source_type"], "unknown");
                *rollup
                    .entry(ty)
                    .or_insert_with(|| Map::from([("record_count", 0), ("query_count", 0)]))
                    .get_mut(key)
                    .unwrap() += 1;
            }
        }
        for b in &mut self.date_bands {
            let n = records.iter().filter(|r| r["date_band"] == b["id"]).count();
            let m = points.iter().filter(|r| r["date_band"] == b["id"]).count();
            b["record_count"] = json!(n);
            b["mapped_count"] = json!(m);
            if b.s("id") != "undated" {
                let span = b.n("end") - b.n("start") + 1;
                b["mapped_share"] = if n > 0 {
                    json!(m as f64 / n as f64)
                } else {
                    json!(0)
                };
                b["records_per_year"] = json!(n as f64 / span as f64);
            }
        }
        for figure in &mut self.figures {
            let members: Vec<_> = records
                .iter()
                .filter(|r| r["figure_id"] == figure["figure_id"])
                .collect();
            figure["record_count"] = json!(members.len());
            figure["earliest_year"] = json!(members.iter().filter_map(|r| r.year()).min());
            figure["latest_year"] = json!(members.iter().filter_map(|r| r.year()).max());
        }
        let dated = years.values().sum::<usize>();
        self.summary = json!({
            "record_count":records.len(),"figure_count":self.figures.len(),"query_count":self.queries.len(),
            "source_count":self.sources.len(),"location_count":self.locations.len(),"mapped_record_count":points.len(),
            "dated_record_count":dated,"undated_record_count":records.len()-dated,
            "broad_location_count":self.broad_locations.len(),"map_cluster_count":self.map_clusters.len(),
            "map_flag_count":self.map_flags.len(),"earliest_year":years.keys().next(),"latest_year":years.keys().next_back(),
            "state_record_counts":all_states, "corpus_state_counts":corpus_states,
            "mapped_state_counts":mapped_states,
            // Historical schema means "without a jurisdiction" here. The actual
            // number without a point is always records.len() - points.len().
            "unmapped_record_count":records.len()-corpus_states.values().sum::<usize>(),
            "records_by_figure":labels,"records_by_year":years,"ontology_counts":ontology,
            "ethics_counts":ethics,"source_type_counts":types,"source_rollup":rollup
        });
        Ok(())
    }
}

fn url_key(value: &str) -> String {
    let s = value
        .split('#')
        .next()
        .unwrap_or_default()
        .trim_end_matches('/');
    let s = s.split_once("://").map_or(s, |p| p.1);
    s.strip_prefix("www.").unwrap_or(s).to_ascii_lowercase()
}
fn normal(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn baseline_and_review_gate() -> Result<()> {
        let root = Path::new(crate::ROOT);
        let mut d = Data::load(&root.join("public/data"))?;
        assert_eq!(d.records.iter().filter(|r| r.page()).count(), 4263);
        assert_eq!(d.records.iter().filter(|r| r.indexable()).count(), 3706);
        assert_eq!(d.summary["records_by_year"]["1878"], 218);
        let file = root.join("website/data/reviewed.csv");
        let mut example = csv::Reader::from_path(&file)?
            .deserialize::<Addition>()
            .map(Result::unwrap)
            .find(|a| a.latitude.is_some())
            .unwrap();
        assert!(example.validate().is_ok());
        example.location_role = "publication_location".into();
        assert!(example.validate().is_err());
        example.latitude = None;
        assert!(example.validate().is_err());
        example.longitude = None;
        example.ethics_review_status = "pending".into();
        assert!(example.validate().is_err());
        d.append(&file)?;
        assert!(d.records.len() > BASE_RECORDS && d.map_flags.len() > BASE_POINTS);
        assert!(d.append(&file).is_err());
        d.map_points[0]["latitude"] = json!(0);
        assert!(d.recount().is_err());
        Ok(())
    }
}
