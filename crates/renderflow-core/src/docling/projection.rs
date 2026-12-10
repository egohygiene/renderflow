//! Deliberately partial DoclingDocument-v1 projection. Unknown upstream fields
//! remain in the retained artifact; they are never silently promoted to facts.
use std::collections::BTreeSet;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use crate::publication::local;
use super::JSON_LIMIT;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub pointer: String,
    pub provenance_index: usize,
    pub label: String,
    pub page: u32,
    /// Native order [left, top, right, bottom], in source-page points.
    pub bbox_ltrb: [f64; 4],
    pub coordinate_origin: String,
    /// Upstream span, preserved without assuming byte or Unicode units.
    pub charspan: Option<[u64; 2]>,
    pub text_sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentObservation {
    pub document_version: String,
    pub page_count: u32,
    pub page_size_pt: [f64; 2],
    pub text_items: usize,
    pub table_items: usize,
    pub picture_items: usize,
    pub unlocalized_items: usize,
    pub heading_text_observed: bool,
    pub table_cell_texts_observed: bool,
    pub picture_region_observed: bool,
    pub regions: Vec<Region>,
}

pub(super) fn project(bytes: &[u8]) -> Result<DocumentObservation> {
    ensure!(bytes.len() <= JSON_LIMIT, "docling.document.limit");
    let value = serde_json::from_slice::<crate::evidence::json::StrictValue>(bytes)?.0;
    ensure!(value.is_object() && value["schema_name"] == "DoclingDocument", "docling.document.schema");
    ensure!(value["origin"]["filename"] == "pilot.pdf" && value["origin"]["mimetype"] == "application/pdf"
        && value["origin"]["binary_hash"].as_u64().is_some(), "docling.document.origin");
    let version = value["version"].as_str().context("docling.document.version")?;
    let segments: Vec<_> = version.split('.').collect();
    ensure!(segments.len() == 3 && segments[0] == "1" && version.len() <= 32
        && segments.iter().all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())),
        "docling.document.version: v1 structural subset only");
    let pages = value["pages"].as_object().context("docling.document.pages")?;
    ensure!(pages.len() == 1 && pages.contains_key("1") && pages["1"]["page_no"] == 1, "docling.document.page_count");
    let width = number(&pages["1"]["size"]["width"])?;
    let height = number(&pages["1"]["size"]["height"])?;
    ensure!((width - 612.0).abs() <= 0.01 && (height - 792.0).abs() <= 0.01,
        "docling.document.page_size");
    let mut result = DocumentObservation {
        document_version: version.into(), page_count: 1, page_size_pt: [width, height],
        text_items: 0, table_items: 0, picture_items: 0, unlocalized_items: 0,
        heading_text_observed: false, table_cell_texts_observed: false,
        picture_region_observed: false, regions: vec![],
    };
    let mut pointers = BTreeSet::new();
    for family in ["texts", "tables", "pictures"] {
        let items = value[family].as_array().context("docling.document.items")?;
        ensure!(items.len() <= 512, "docling.document.items.limit");
        match family {
            "texts" => result.text_items = items.len(),
            "tables" => result.table_items = items.len(),
            _ => result.picture_items = items.len(),
        }
        for (index, item) in items.iter().enumerate() {
            let pointer = format!("#/{family}/{index}");
            ensure!(item.is_object() && item["self_ref"].as_str() == Some(pointer.as_str())
                && pointers.insert(pointer.clone()), "docling.document.pointer");
            let label = item["label"].as_str().context("docling.document.label")?;
            ensure!(!label.is_empty() && label.len() <= 64
                && label.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
                "docling.document.label");
            ensure!((family != "tables" || label == "table") && (family != "pictures" || label == "picture"),
                "docling.document.family");
            let text = if family == "texts" {
                let text = item["text"].as_str().context("docling.document.text")?;
                ensure!(text.len() <= 1024 * 1024, "docling.document.text.limit");
                Some(text)
            } else { None };
            let provenance = item["prov"].as_array().context("docling.document.provenance")?;
            ensure!(provenance.len() <= 8, "docling.document.provenance.limit");
            if provenance.is_empty() {
                result.unlocalized_items += 1;
            }
            for (provenance_index, prov) in provenance.iter().enumerate() {
                ensure!(prov.is_object() && prov["page_no"] == 1, "docling.document.provenance.page");
                let bbox = &prov["bbox"];
                let [left, top, right, bottom] = [
                    number(&bbox["l"])?, number(&bbox["t"])?,
                    number(&bbox["r"])?, number(&bbox["b"])?,
                ];
                let origin = bbox["coord_origin"].as_str().context("docling.document.bbox.origin")?;
                ensure!(left >= 0.0 && left < right && right <= width && top >= 0.0 && top <= height
                    && bottom >= 0.0 && bottom <= height
                    && ((origin == "BOTTOMLEFT" && bottom < top)
                        || (origin == "TOPLEFT" && top < bottom)), "docling.document.bbox");
                let charspan = if let Some(span) = prov.get("charspan") {
                    let span = span.as_array().context("docling.document.charspan")?;
                    ensure!(span.len() == 2, "docling.document.charspan");
                    let start = span[0].as_u64().context("docling.document.charspan")?;
                    let end = span[1].as_u64().context("docling.document.charspan")?;
                    ensure!(start <= end && end <= 1024 * 1024, "docling.document.charspan");
                    Some([start, end])
                } else { None };
                result.regions.push(Region {
                    pointer: pointer.clone(), provenance_index, label: label.into(), page: 1,
                    bbox_ltrb: [left, top, right, bottom], coordinate_origin: origin.into(),
                    charspan, text_sha256: text.map(|text| local::sha256(text.as_bytes())),
                });
                ensure!(result.regions.len() <= 2048, "docling.document.regions.limit");
            }
            if !provenance.is_empty() {
                if family == "texts" && matches!(label, "title" | "section_header")
                    && text == Some("Renderflow Docling Pilot") {
                    result.heading_text_observed = true;
                }
                if family == "pictures" {
                    result.picture_region_observed = true;
                }
            }
            if family == "tables" {
                let cells = item["data"]["table_cells"].as_array().context("docling.document.table_cells")?;
                ensure!(cells.len() <= 1024, "docling.document.table_cells.limit");
                let mut expected = BTreeSet::new();
                for cell in cells {
                    let text = cell["text"].as_str().context("docling.document.cell.text")?;
                    ensure!(text.len() <= 1024 * 1024, "docling.document.cell.limit");
                    if ["Item", "Count", "Alpha", "2", "Beta", "3"].contains(&text) {
                        expected.insert(text);
                    }
                }
                // Presence within one localized table only; no grid/order/fidelity claim.
                result.table_cell_texts_observed |= !provenance.is_empty() && expected.len() == 6;
            }
        }
    }
    Ok(result)
}

fn number(value: &Value) -> Result<f64> {
    let number = value.as_f64().context("docling.document.number")?;
    ensure!(number.is_finite(), "docling.document.number");
    Ok(number)
}
