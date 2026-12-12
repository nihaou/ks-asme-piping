//! SolidCraft KS·ASME 배관·형강 도킹 패널 & 실시간 BOM 요약 모듈 (v0.3.0)
//!
//! `ui@0.1` + `design@0.1` (`panel-plugin` 월드)를 구현하며,
//! `design.changed` 리스너 및 모든 모델링 명령 완료 후 `document.inspect` / `inspect.measure`
//! 결과를 집계해 도킹 패널(`piping-bom`)의 요약 폼과 BOM 테이블(재질 포함)을 갱신하고,
//! 행 클릭 시 `select.set`으로 해당 바디를 3D 뷰포트에서 즉시 강조 선택합니다.

use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::craft::plugin::design_state;
use crate::craft::plugin::log::{self, Level};
use crate::craft::plugin::types::{Datum, PluginError, Value as UiValue};
use crate::craft::plugin::ui::{
    self, ButtonSpec, Column, Declarations, DockZone, EventKind, Field, FieldKind, FormSpec,
    Layout, Node, PanelSpec, SelectionMode, TableSpec, Widget,
};
use crate::exports::craft::plugin::ui_provider::UiEvent;
use crate::run_cmd;

pub const BOM_PANEL_ID: &str = "piping-bom";

macro_rules! tr_panel {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

/// 매니페스트의 `runtime.ui`와 1:1로 일치해야 하는 정적 UI 선언을 반환합니다.
pub fn describe_declarations() -> Declarations {
    let nodes = vec![
        Node {
            widget: Widget::Group(vec![1, 2, 3, 4]),
        },
        Node {
            widget: Widget::Toolbar(vec![ButtonSpec {
                label: tr_panel!("BOM 새로고침", "Refresh BOM").to_string(),
                icon: None,
                entry: "refresh-bom".to_string(),
            }]),
        },
        Node {
            widget: Widget::Text(
                tr_panel!(
                    "활성 도면의 배관 · 피팅 · 플랜지 · 밸브 · 형강 실시간 물량(BOM) 요약",
                    "Live piping, fittings, flanges, valves & steel BOM summary"
                )
                .to_string(),
            ),
        },
        Node {
            widget: Widget::Form(FormSpec {
                bind: "/summary".to_string(),
                fields: vec![
                    Field {
                        key: "design_name".to_string(),
                        label: tr_panel!("활성 도면", "Active Design").to_string(),
                        kind: FieldKind::Text,
                        choices: Vec::new(),
                        on_change: None,
                    },
                    Field {
                        key: "total_items".to_string(),
                        label: tr_panel!("총 부재 수", "Total Items").to_string(),
                        kind: FieldKind::Number,
                        choices: Vec::new(),
                        on_change: None,
                    },
                    Field {
                        key: "total_mass_kg".to_string(),
                        label: tr_panel!("총 중량 (kg)", "Total Mass (kg)").to_string(),
                        kind: FieldKind::Number,
                        choices: Vec::new(),
                        on_change: None,
                    },
                    Field {
                        key: "total_volume_cm3".to_string(),
                        label: tr_panel!("총 체적 (cm³)", "Total Volume (cm³)").to_string(),
                        kind: FieldKind::Number,
                        choices: Vec::new(),
                        on_change: None,
                    },
                ],
            }),
        },
        Node {
            widget: Widget::Table(TableSpec {
                bind: "/bom".to_string(),
                row_id: "id".to_string(),
                columns: vec![
                    Column {
                        key: "category".to_string(),
                        label: tr_panel!("구분", "Category").to_string(),
                        unit: None,
                    },
                    Column {
                        key: "name".to_string(),
                        label: tr_panel!("품명 / 규격", "Part / Spec").to_string(),
                        unit: None,
                    },
                    Column {
                        key: "qty".to_string(),
                        label: tr_panel!("수량", "Qty").to_string(),
                        unit: None,
                    },
                    Column {
                        key: "material".to_string(),
                        label: tr_panel!("재질", "Material").to_string(),
                        unit: None,
                    },
                    Column {
                        key: "dims".to_string(),
                        label: tr_panel!("외형 치수 (mm)", "Dimensions (mm)").to_string(),
                        unit: None,
                    },
                    Column {
                        key: "mass_kg".to_string(),
                        label: tr_panel!("중량 (kg)", "Mass (kg)").to_string(),
                        unit: None,
                    },
                    Column {
                        key: "volume_cm3".to_string(),
                        label: tr_panel!("체적 (cm³)", "Volume (cm³)").to_string(),
                        unit: None,
                    },
                ],
                select: SelectionMode::Single,
                on_select: Some("select-bom-row".to_string()),
                on_edit: None,
            }),
        },
    ];

    Declarations {
        ui_version: 1,
        panels: vec![PanelSpec {
            id: BOM_PANEL_ID.to_string(),
            title: tr_panel!("배관·형강 BOM 요약", "Piping & Steel BOM").to_string(),
            zones: vec![DockZone::Right, DockZone::Bottom],
            layout: Layout { root: 0, nodes },
        }],
        workspaces: Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartKind {
    Pipe,
    Fitting,
    Flange,
    Gasket,
    Valve,
    Steel,
    Other,
}

impl PartKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pipe => tr_panel!("배관", "Pipe"),
            Self::Fitting => tr_panel!("피팅", "Fitting"),
            Self::Flange => tr_panel!("플랜지", "Flange"),
            Self::Gasket => tr_panel!("가스켓", "Gasket"),
            Self::Valve => tr_panel!("밸브", "Valve"),
            Self::Steel => tr_panel!("형강", "Steel"),
            Self::Other => tr_panel!("기타", "Part"),
        }
    }
}

pub fn classify_body_name(name: &str) -> PartKind {
    let low = name.to_ascii_lowercase();
    if low.starts_with("h-")
        || low.starts_with("c-")
        || low.starts_with("l-")
        || low.starts_with("ipe")
        || low.starts_with("shs")
        || low.contains("steel_")
        || low.contains("hbeam")
        || low.contains("channel")
        || low.contains("angle")
    {
        PartKind::Steel
    } else if low.contains("gasket") {
        PartKind::Gasket
    } else if low.contains("flange")
        || low.starts_with("ks_10k")
        || low.starts_with("ks_20k")
        || low.starts_with("asme_cl")
    {
        PartKind::Flange
    } else if low.contains("valve")
        || matches!(
            low.as_str(),
            "gate" | "ball" | "globe" | "check" | "butterfly"
        )
    {
        PartKind::Valve
    } else if low.contains("elbow")
        || low.contains("reducer")
        || low.contains("cap")
        || low == "tee"
        || low.starts_with("tee ")
        || low.contains(" tee")
        || low.contains("_tee")
    {
        PartKind::Fitting
    } else if low.contains("pipe") {
        PartKind::Pipe
    } else {
        PartKind::Other
    }
}

#[derive(Debug, Clone)]
pub struct BodyMetric {
    pub name: String,
    pub material: String,
    pub dims: String,
    pub mass_kg: f64,
    pub volume_cm3: f64,
}

#[derive(Debug, Clone)]
pub struct BomRow {
    pub kind: PartKind,
    pub name: String,
    pub material: String,
    pub qty: usize,
    pub dims: String,
    pub mass_kg: f64,
    pub volume_cm3: f64,
    pub raw_body_names: Vec<String>,
}

pub fn normalize_bom_name(name: &str) -> String {
    if let Some(idx) = name.rfind(" (Piping_Library:") {
        return name[..idx].trim_end().to_string();
    }
    name.trim().to_string()
}

pub fn aggregate_bom_rows(items: &[BodyMetric]) -> Vec<BomRow> {
    let mut grouped: BTreeMap<(PartKind, String, String, String), BomRow> = BTreeMap::new();
    for b in items {
        let norm_name = normalize_bom_name(&b.name);
        let kind = classify_body_name(&norm_name);
        let mat = if b.material.trim().is_empty() {
            "Default".to_string()
        } else {
            b.material.trim().to_string()
        };
        let key = (kind.clone(), norm_name.clone(), mat.clone(), b.dims.clone());
        let entry = grouped.entry(key).or_insert_with(|| BomRow {
            kind,
            name: norm_name,
            material: mat,
            qty: 0,
            dims: b.dims.clone(),
            mass_kg: 0.0,
            volume_cm3: 0.0,
            raw_body_names: Vec::new(),
        });
        entry.qty += 1;
        entry.mass_kg += b.mass_kg;
        entry.volume_cm3 += b.volume_cm3;
        if !entry.raw_body_names.iter().any(|x| x == &b.name) {
            entry.raw_body_names.push(b.name.clone());
        }
    }
    grouped.into_values().collect()
}

fn format_bbox_dims(body_measure: &Value) -> String {
    if let Some(bbox) = body_measure.get("bbox") {
        let min = bbox.get("min").and_then(|v| v.as_array());
        let max = bbox.get("max").and_then(|v| v.as_array());
        if let (Some(mn), Some(mx)) = (min, max) {
            if mn.len() >= 3 && mx.len() >= 3 {
                let dx = (mx[0].as_f64().unwrap_or(0.0) - mn[0].as_f64().unwrap_or(0.0)).abs();
                let dy = (mx[1].as_f64().unwrap_or(0.0) - mn[1].as_f64().unwrap_or(0.0)).abs();
                let dz = (mx[2].as_f64().unwrap_or(0.0) - mn[2].as_f64().unwrap_or(0.0)).abs();
                return format!("{dx:.1} x {dy:.1} x {dz:.1}");
            }
        }
    }
    "-".to_string()
}

fn collect_body_metrics(measure_info: &Value) -> Vec<BodyMetric> {
    let mut metrics = Vec::new();
    if let Some(bodies) = measure_info.get("bodies").and_then(|v| v.as_array()) {
        for b in bodies {
            let name = b
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Body")
                .to_string();
            let material = b
                .get("material")
                .and_then(|v| v.as_str())
                .unwrap_or("Default")
                .to_string();
            let vol_mm3 = b.get("volume_mm3").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let mass_g = b.get("mass_g").and_then(|v| v.as_f64()).unwrap_or(0.0);
            metrics.push(BodyMetric {
                name,
                material,
                dims: format_bbox_dims(b),
                mass_kg: (mass_g / 1000.0).max(0.0),
                volume_cm3: (vol_mm3 / 1000.0).max(0.0),
            });
        }
    }
    metrics
}

/// 현재 열려 있는 도면을 검사/계측해 도킹 BOM 패널 데이터를 갱신하고 JSON 요약을 반환합니다.
pub fn collect_and_update_bom(is_preview: bool) -> Result<Value, PluginError> {
    let token_json = design_state::get_token().ok();
    let doc_info = run_cmd("document.inspect", json!({}))?;
    let measure_info = run_cmd("inspect.measure", json!({}))?;

    let doc_name = doc_info
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled")
        .to_string();

    let metrics = collect_body_metrics(&measure_info);
    let rows = aggregate_bom_rows(&metrics);
    let total_items: usize = rows.iter().map(|r| r.qty).sum();
    let total_mass_kg: f64 = rows.iter().map(|r| r.mass_kg).sum();
    let total_volume_cm3: f64 = rows.iter().map(|r| r.volume_cm3).sum();

    let mut datums = vec![
        Datum {
            path: "/summary/design_name".to_string(),
            value: UiValue::Text(doc_name.clone()),
        },
        Datum {
            path: "/summary/total_items".to_string(),
            value: UiValue::Integer(total_items as i64),
        },
        Datum {
            path: "/summary/total_mass_kg".to_string(),
            value: UiValue::Number((total_mass_kg * 1000.0).round() / 1000.0),
        },
        Datum {
            path: "/summary/total_volume_cm3".to_string(),
            value: UiValue::Number((total_volume_cm3 * 10.0).round() / 10.0),
        },
    ];

    for (idx, row) in rows.iter().enumerate() {
        datums.push(Datum {
            path: format!("/bom/{idx}/id"),
            value: UiValue::Text(format!("row-{idx}")),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/category"),
            value: UiValue::Text(row.kind.label().to_string()),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/name"),
            value: UiValue::Text(row.name.clone()),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/qty"),
            value: UiValue::Integer(row.qty as i64),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/material"),
            value: UiValue::Text(row.material.clone()),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/dims"),
            value: UiValue::Text(row.dims.clone()),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/mass_kg"),
            value: UiValue::Text(format!("{:.2}", row.mass_kg)),
        });
        datums.push(Datum {
            path: format!("/bom/{idx}/volume_cm3"),
            value: UiValue::Text(format!("{:.1}", row.volume_cm3)),
        });
    }

    if !is_preview {
        let _ = ui::clear_data(BOM_PANEL_ID);
        if let Err(e) = ui::set_data(BOM_PANEL_ID, &datums) {
            log::log(
                Level::Debug,
                &format!("BOM panel update skipped: {e:?}"),
            );
        }
    }

    Ok(json!({
        "status": "ok",
        "panel": BOM_PANEL_ID,
        "design_name": doc_name,
        "design_token": token_json,
        "total_items": total_items,
        "bom_row_count": rows.len(),
        "total_mass_kg": (total_mass_kg * 1000.0).round() / 1000.0,
        "total_volume_cm3": (total_volume_cm3 * 10.0).round() / 10.0,
    }))
}

/// BOM 테이블에서 클릭한 행(`row-N`)에 해당하는 3D 바디들을 뷰포트에서 강조 선택합니다.
pub fn select_bom_row(row_id: Option<&str>) -> Result<Value, PluginError> {
    let Some(rid) = row_id.and_then(|s| s.strip_prefix("row-")) else {
        return Ok(json!({ "status": "ok", "selected": 0 }));
    };
    let Ok(idx) = rid.parse::<usize>() else {
        return Ok(json!({ "status": "ok", "selected": 0 }));
    };

    let measure_info = run_cmd("inspect.measure", json!({}))?;
    let metrics = collect_body_metrics(&measure_info);
    let rows = aggregate_bom_rows(&metrics);
    let Some(row) = rows.get(idx) else {
        return Ok(json!({ "status": "ok", "selected": 0 }));
    };

    let items: Vec<Value> = row
        .raw_body_names
        .iter()
        .map(|name| json!({ "type": "body", "name": name }))
        .collect();
    if items.is_empty() {
        return Ok(json!({ "status": "ok", "selected": 0 }));
    }

    let sel_res = run_cmd("select.set", json!({ "items": items }))?;
    let selected = sel_res.get("selected").and_then(|v| v.as_u64()).unwrap_or(0);
    Ok(json!({
        "status": "ok",
        "row": format!("row-{idx}"),
        "part": row.name,
        "selected": selected
    }))
}

pub fn handle_ui_event(event: UiEvent) -> Result<(), PluginError> {
    if event.panel == BOM_PANEL_ID && event.event == EventKind::Press && event.path == "refresh-bom"
    {
        let _ = collect_and_update_bom(false)?;
    } else if event.panel == BOM_PANEL_ID
        && event.event == EventKind::Select
        && event.path == "/bom"
    {
        let _ = select_bom_row(event.row.as_deref())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_classification_covers_all_categories() {
        assert_eq!(classify_body_name("Pipe KS DN50 SCH40 L1000"), PartKind::Pipe);
        assert_eq!(classify_body_name("Flange KS 10K DN100 SO-RF"), PartKind::Flange);
        assert_eq!(classify_body_name("Flange_KS_10K_SO_RF"), PartKind::Flange);
        assert_eq!(classify_body_name("Elbow90 LR KS DN50"), PartKind::Fitting);
        assert_eq!(classify_body_name("Reducer KS DN80xDN50"), PartKind::Fitting);
        assert_eq!(classify_body_name("Valve GATE KS 10K DN50"), PartKind::Valve);
        assert_eq!(classify_body_name("H-200x200x8x12 L1000"), PartKind::Steel);
        assert_eq!(classify_body_name("Steel_hbeam"), PartKind::Steel);
    }

    #[test]
    fn aggregate_bom_groups_identical_parts() {
        let items = vec![
            BodyMetric {
                name: "Flange_KS_10K_SO_RF (Piping_Library:1/ks_10k_so_rf:2)".into(),
                material: "SUS304".into(),
                dims: "210.0 x 210.0 x 18.5".into(),
                mass_kg: 2.869,
                volume_cm3: 365.4,
            },
            BodyMetric {
                name: "Flange_KS_10K_SO_RF (Piping_Library:1/ks_10k_so_rf:2)".into(),
                material: "SUS304".into(),
                dims: "210.0 x 210.0 x 18.5".into(),
                mass_kg: 2.869,
                volume_cm3: 365.4,
            },
            BodyMetric {
                name: "H-200x200x8x12 L1000".into(),
                material: "Structural Steel (SS275/SS400)".into(),
                dims: "200.0 x 200.0 x 1000.0".into(),
                mass_kg: 49.9,
                volume_cm3: 6356.7,
            },
        ];
        let rows = aggregate_bom_rows(&items);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].qty, 2);
        assert_eq!(rows[0].material, "SUS304");
        assert!((rows[0].mass_kg - 5.738).abs() < 1e-6);
        assert_eq!(rows[1].qty, 1);
    }
}
