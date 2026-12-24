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
            widget: Widget::Toolbar(vec![
                ButtonSpec {
                    label: tr_panel!("BOM 새로고침", "Refresh BOM").to_string(),
                    icon: None,
                    entry: "refresh-bom".to_string(),
                },
                ButtonSpec {
                    label: tr_panel!("간섭·유량 검증", "Audit Clash & Flow").to_string(),
                    icon: None,
                    entry: "check-piping".to_string(),
                },
            ]),
        },
        Node {
            widget: Widget::Text(
                tr_panel!(
                    "활성 도면의 배관 · 피팅 · 플랜지 · 밸브 · 서포트 · 보온재 · 형강 실시간 BOM",
                    "Live piping, fittings, flanges, valves, supports, insulation & steel BOM"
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
                    Field {
                        key: "library_status".to_string(),
                        label: tr_panel!("라이브러리 상태", "Library Status").to_string(),
                        kind: FieldKind::Text,
                        choices: Vec::new(),
                        on_change: None,
                    },
                    Field {
                        key: "audit_status".to_string(),
                        label: tr_panel!("간섭·유량 검증", "Piping Audit").to_string(),
                        kind: FieldKind::Text,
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
    Support,
    Insulation,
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
            Self::Support => tr_panel!("서포트", "Support"),
            Self::Insulation => tr_panel!("보온재", "Insulation"),
            Self::Steel => tr_panel!("형강", "Steel"),
            Self::Other => tr_panel!("기타", "Part"),
        }
    }
}

pub fn classify_body_name(name: &str) -> PartKind {
    let low = name.to_ascii_lowercase();
    if low.contains("insulation") {
        PartKind::Insulation
    } else if low.contains("u-bolt")
        || low.contains("ubolt")
        || low.contains("pipe shoe")
        || low.contains("pipeshoe")
        || low.contains("clamp hanger")
        || low.contains("clamphanger")
        || low.contains("trunnion")
        || low.contains("support")
    {
        PartKind::Support
    } else if low.starts_with("h-")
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
        || low.contains("branchtap")
        || low.contains("wye")
        || low.contains("cross")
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
    let mut s = name.trim().to_string();
    // 1) `(Piping_Library:...)` 인스턴스 경로 꼬리 제거
    if let Some(idx) = s.rfind(" (Piping_Library:") {
        s = s[..idx].trim_end().to_string();
    }
    // 2) `Valve ... MatingFlangeIn` / `MatingFlangeOut` → 동일 규격 상대 플랜지로 통일
    if let Some(m_idx) = s.find(" MatingFlange") {
        let prefix = s[..m_idx].trim();
        // `Valve GATE KS 10K DN50 #2` -> `KS 10K DN50` 추출
        let tokens: Vec<&str> = prefix
            .split_whitespace()
            .filter(|t| !t.starts_with('#'))
            .collect();
        if tokens.len() >= 5 && tokens[0].eq_ignore_ascii_case("valve") {
            return format!("Flange {} (Mating)", tokens[2..].join(" "));
        }
        return format!("{prefix} MatingFlange");
    }
    // 3) `[End]`, `[MidPipe]`, `[In]`, `[Ext1]`, `[Sketch "..."]` 등 위치 태그 제거
    while let Some(open) = s.find('[') {
        if let Some(rel_close) = s[open..].find(']') {
            let before = s[..open].trim_end();
            let after = s[open + rel_close + 1..].trim_start();
            // 맞댐쌍 꼬리표 `A` / `B` 만 단독으로 남았을 경우 함께 제거
            let after_clean = match after {
                "A" | "B" => "",
                other => other,
            };
            s = if after_clean.is_empty() {
                before.to_string()
            } else {
                format!("{before} {after_clean}")
            };
        } else {
            break;
        }
    }
    // 4) 다중 배치 번호 꼬리(` #1`, ` #2`) 제거
    if let Some(hash_idx) = s.rfind(" #") {
        if s[hash_idx + 2..].chars().all(|c| c.is_ascii_digit()) && !s[hash_idx + 2..].is_empty() {
            s = s[..hash_idx].trim_end().to_string();
        }
    }
    s.trim().to_string()
}

/// X/Y/Z 축 방향이 달라도 동일 형상 부품이 한 줄로 합산되도록 치수 3축을 오름차순 정렬해 키로 사용합니다.
fn canonical_dims_key(dims: &str) -> String {
    let parts: Vec<f64> = dims
        .split('x')
        .filter_map(|p| p.trim().parse::<f64>().ok())
        .collect();
    if parts.len() == 3 {
        let mut sorted = parts;
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        format!("{:.1} x {:.1} x {:.1}", sorted[0], sorted[1], sorted[2])
    } else {
        dims.trim().to_string()
    }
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
        let norm_dims = canonical_dims_key(&b.dims);
        let key = (kind.clone(), norm_name.clone(), mat.clone(), norm_dims.clone());
        let entry = grouped.entry(key).or_insert_with(|| BomRow {
            kind,
            name: norm_name,
            material: mat,
            qty: 0,
            dims: norm_dims,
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
                let mut dims = [
                    (mx[0].as_f64().unwrap_or(0.0) - mn[0].as_f64().unwrap_or(0.0)).abs(),
                    (mx[1].as_f64().unwrap_or(0.0) - mn[1].as_f64().unwrap_or(0.0)).abs(),
                    (mx[2].as_f64().unwrap_or(0.0) - mn[2].as_f64().unwrap_or(0.0)).abs(),
                ];
                dims.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                return format!("{:.1} x {:.1} x {:.1}", dims[0], dims[1], dims[2]);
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
    collect_and_update_bom_with_status(is_preview, None)
}

/// 라이브러리 상태 텍스트(`lib_status`)를 함께 반영해 도킹 BOM 패널을 갱신합니다.
pub fn collect_and_update_bom_with_status(
    is_preview: bool,
    lib_status: Option<&str>,
) -> Result<Value, PluginError> {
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
    let status_text = lib_status.unwrap_or(tr_panel!(
        "정상 (모델링 실행 시 piping-lib 버전 자동 점검)",
        "Ready (piping-lib version auto-checked on part placement)"
    ));
    let audit_text = crate::library::load_design_storage()
        .and_then(|doc| {
            doc.get("last_audit")
                .and_then(|a| a.get("summary"))
                .and_then(|s| s.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| {
            tr_panel!(
                "미실행 (상단 [간섭·유량 검증] 클릭)",
                "Not run yet (click [Audit Clash & Flow])"
            )
            .to_string()
        });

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
        Datum {
            path: "/summary/library_status".to_string(),
            value: UiValue::Text(status_text.to_string()),
        },
        Datum {
            path: "/summary/audit_status".to_string(),
            value: UiValue::Text(audit_text),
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
        && event.event == EventKind::Press
        && event.path == "check-piping"
    {
        if let Ok(def_p) = serde_json::from_str::<crate::UnifiedParams>("{}") {
            let _ = crate::support::check_piping_entry(&def_p, false);
        }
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
        assert_eq!(classify_body_name("BranchTap KS DN50xDN25 SCHSPP L250 [Ext1]"), PartKind::Fitting);
        assert_eq!(classify_body_name("EccReducer BOP KS DN50xDN40 SCHSPP [Ext1]"), PartKind::Fitting);
        assert_eq!(classify_body_name("Wye45 KS DN50 SCHSPP [Ext1]"), PartKind::Fitting);
        assert_eq!(classify_body_name("Cross KS DN50 SCHSPP [Ext1]"), PartKind::Fitting);
        assert_eq!(classify_body_name("U-Bolt KS DN50 [Sup1]"), PartKind::Support);
        assert_eq!(classify_body_name("Pipe Shoe KS DN50 H100 [Sup1]"), PartKind::Support);
        assert_eq!(classify_body_name("Insulation KS DN50 t40mm [Edge GuideBox]"), PartKind::Insulation);
        assert_eq!(classify_body_name("Valve GATE KS 10K DN50"), PartKind::Valve);
        assert_eq!(classify_body_name("H-200x200x8x12 L1000"), PartKind::Steel);
        assert_eq!(classify_body_name("Steel_hbeam"), PartKind::Steel);
    }

    #[test]
    fn aggregate_bom_groups_identical_parts() {
        let items = vec![
            BodyMetric {
                name: "Flange KS 10K DN50 SO-RF [MidPipe] A".into(),
                material: "SUS304".into(),
                dims: "16.0 x 155.0 x 155.0".into(),
                mass_kg: 1.70,
                volume_cm3: 215.0,
            },
            BodyMetric {
                name: "Flange KS 10K DN50 SO-RF [MidPipe] B".into(),
                material: "SUS304".into(),
                dims: "155.0 x 16.0 x 155.0".into(),
                mass_kg: 1.70,
                volume_cm3: 215.0,
            },
            BodyMetric {
                name: "Flange KS 10K DN50 SO-RF [End]".into(),
                material: "SUS304".into(),
                dims: "155.0 x 155.0 x 16.0".into(),
                mass_kg: 1.70,
                volume_cm3: 215.0,
            },
            BodyMetric {
                name: "Valve GATE KS 10K DN50 MatingFlangeIn".into(),
                material: "Carbon Steel (SPP/A106)".into(),
                dims: "16.0 x 155.0 x 155.0".into(),
                mass_kg: 1.70,
                volume_cm3: 215.0,
            },
            BodyMetric {
                name: "Valve GATE KS 10K DN50 MatingFlangeOut".into(),
                material: "Carbon Steel (SPP/A106)".into(),
                dims: "155.0 x 16.0 x 155.0".into(),
                mass_kg: 1.70,
                volume_cm3: 215.0,
            },
            BodyMetric {
                name: "Gasket KS 10K DN50 [In]".into(),
                material: "PTFE / EPDM Gasket".into(),
                dims: "2.0 x 96.0 x 96.0".into(),
                mass_kg: 0.02,
                volume_cm3: 9.5,
            },
            BodyMetric {
                name: "Gasket KS 10K DN50 [Out]".into(),
                material: "PTFE / EPDM Gasket".into(),
                dims: "96.0 x 2.0 x 96.0".into(),
                mass_kg: 0.02,
                volume_cm3: 9.5,
            },
            BodyMetric {
                name: "Valve GATE KS 10K DN50 #1".into(),
                material: "Ductile Cast Iron".into(),
                dims: "178.0 x 155.0 x 237.5".into(),
                mass_kg: 11.2,
                volume_cm3: 1550.0,
            },
            BodyMetric {
                name: "Valve GATE KS 10K DN50 #2".into(),
                material: "Ductile Cast Iron".into(),
                dims: "155.0 x 178.0 x 237.5".into(),
                mass_kg: 11.2,
                volume_cm3: 1550.0,
            },
        ];
        let rows = aggregate_bom_rows(&items);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].name, "Flange KS 10K DN50 (Mating)");
        assert_eq!(rows[0].qty, 2);
        assert_eq!(rows[1].name, "Flange KS 10K DN50 SO-RF");
        assert_eq!(rows[1].qty, 3);
        assert_eq!(rows[1].dims, "16.0 x 155.0 x 155.0");
        assert_eq!(rows[2].name, "Gasket KS 10K DN50");
        assert_eq!(rows[2].qty, 2);
        assert_eq!(rows[3].name, "Valve GATE KS 10K DN50");
        assert_eq!(rows[3].qty, 2);
    }
}
