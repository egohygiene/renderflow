//! Source-bound fixture geometry observations; no semantic or adoption verdict.
use anyhow::{ensure,Result};
use serde::{Deserialize,Serialize};
use super::{DocumentObservation,Region};

const TABLE:[f64;4]=[72.0,540.0,312.0,648.0];
const TRIANGLE:[f64;4]=[120.0,370.0,280.0,480.0];
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionComparison {
    pub pointer:String,
    pub provenance_index:usize,
    pub label:String,
    /// Both boxes use [left,bottom,right,top] in original PDF page points.
    pub source_bbox_lbrt:[f64;4],
    pub observed_bbox_lbrt:[f64;4],
    pub intersection_over_union:f64,
}
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixtureComparison {
    pub schema:String,
    pub source_sha256:String,
    pub document_sha256:String,
    pub heading_text_observed:bool,
    pub expected_table_cell_texts_observed:bool,
    pub table_items:usize,
    pub picture_items:usize,
    pub unlocalized_items:usize,
    pub regions:Vec<RegionComparison>,
    pub semantic_quality:String,
    pub adoption_authority:String,
    pub review_required:bool,
}
fn bottom_left(region:&Region,height:f64)->Result<[f64;4]> {
    let [left,top,right,bottom]=region.bbox_ltrb;
    let result=match region.coordinate_origin.as_str() {
        "BOTTOMLEFT"=>[left,bottom,right,top],
        "TOPLEFT"=>[left,height-bottom,right,height-top],
        _=>anyhow::bail!("docling.comparison.origin"),
    };
    ensure!(result.iter().all(|v|v.is_finite())&&result[0]<result[2]&&result[1]<result[3],
        "docling.comparison.box");
    Ok(result)
}
fn overlap(a:[f64;4],b:[f64;4])->Result<f64> {
    let area=|v:[f64;4]|(v[2]-v[0])*(v[3]-v[1]);
    let intersection=(a[2].min(b[2])-a[0].max(b[0])).max(0.0)
        *(a[3].min(b[3])-a[1].max(b[1])).max(0.0);
    let union=area(a)+area(b)-intersection;
    ensure!(union.is_finite()&&union>0.0,"docling.comparison.area");
    Ok(intersection/union)
}
/// Projects the exact retained bytes itself; callers cannot substitute flags,
/// boxes or digests from a purported previous result.
pub fn compare_document(bytes:&[u8])->Result<FixtureComparison> {
    let observed:DocumentObservation=super::projection::project(bytes)?;
    let mut regions=Vec::new();
    for region in &observed.regions {
        let expected=match region.label.as_str() {
            "table" if region.pointer.starts_with("#/tables/")=>TABLE,
            "picture" if region.pointer.starts_with("#/pictures/")=>TRIANGLE,
            _=>continue,
        };
        let actual=bottom_left(region,observed.page_size_pt[1])?;
        regions.push(RegionComparison {pointer:region.pointer.clone(),provenance_index:region.provenance_index,
            label:region.label.clone(),source_bbox_lbrt:expected,observed_bbox_lbrt:actual,
            intersection_over_union:overlap(expected,actual)?});
    }
    Ok(FixtureComparison {schema:"renderflow.docling-fixture-comparison/v1".into(),
        source_sha256:crate::publication::local::sha256(super::FIXTURE),
        document_sha256:crate::publication::local::sha256(bytes),
        heading_text_observed:observed.heading_text_observed,
        expected_table_cell_texts_observed:observed.table_cell_texts_observed,
        table_items:observed.table_items,picture_items:observed.picture_items,
        unlocalized_items:observed.unlocalized_items,regions,
        semantic_quality:"unmeasured; text presence and region overlap are not reading-order, table-grid, image or general-document fidelity".into(),
        adoption_authority:"none; actual maintainer evaluation remains required".into(),review_required:true})
}
