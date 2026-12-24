//! SolidCraft KS·ASME 배관·피팅·플랜지·밸브·서포트·형강 3D 생성 & 공학 검증 플러그인 v0.9.0 (craft:plugin@0.2.0)

mod dialog;
mod edit_pipe;
mod library;
mod panel;
mod path;
mod routing;
mod specs;
mod support;

use library::{
    create_cylindrical_joint_along_axis, create_rigid_group, create_rigid_joint_on_face,
    find_occurrence_for_body, find_pipe_end_face_point, is_preview_mode, BomOverride,
    MaterialPreset, PartSourceMode, PipingLibraryContext,
};
use path::{
    add3, allocate_unique_prefix, build_associative_edge_sketches, collect_existing_document_names,
    create_sketch_on_normal, dist3, dot3, hide_browser_items, resolve_anchor_frame,
    resolve_path_selection, resolve_pipe_targets, scale3, sub3, PathAnchor, PipePickTarget,
    ResolvedPath,
};
use serde::Deserialize;
use serde_json::{json, Value};
use specs::{
    detect_dn_from_diameter, find_angle, find_channel, find_fitting, find_flange, find_hbeam,
    find_ipe, find_pipe, find_pipe_default, find_sq_tube, find_valve, FluidService, FlangeSpec,
    Standard,
};

wit_bindgen::generate!({
    world: "panel-dialog-plugin",
    path: "wit/plugin.wit",
});

use craft::plugin::commands;
use craft::plugin::log::{self, Level};
use craft::plugin::types::{FieldFailure, PluginError};
use exports::craft::plugin::dialog_provider::Guest as DialogGuest;
use exports::craft::plugin::entry::Guest;
use exports::craft::plugin::ui_provider::{
    Declarations as UiDeclarations, Guest as UiGuest, UiEvent,
};

struct PipingPlugin;

export!(PipingPlugin);

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct UnifiedParams {
    #[serde(default)]
    pub(crate) category: Option<String>,

    // 공통 (배관 / 피팅 / 플랜지)
    #[serde(default)]
    pub(crate) standard: Option<String>,
    #[serde(default)]
    pub(crate) dn: Option<String>,
    #[serde(default)]
    pub(crate) auto_detect_dn: Option<bool>,
    #[serde(default)]
    pub(crate) schedule_ks: Option<String>,
    #[serde(default)]
    pub(crate) schedule_asme: Option<String>,

    // 배관 직관 및 스케치/끝단 플랜지 옵션
    #[serde(default)]
    pub(crate) pipe_length: Option<f64>,
    #[serde(default)]
    pub(crate) placement_mode: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    pub(crate) sketch_ref: Option<String>,
    #[serde(default)]
    pub(crate) path_selection: Option<Vec<Value>>,
    #[serde(default)]
    pub(crate) auto_elbow: Option<bool>,
    #[serde(default)]
    pub(crate) pipe_elbow_radius: Option<String>,
    #[serde(default)]
    elbow_apply_mode: Option<String>,
    #[serde(default)]
    close_loop_elbow: Option<bool>,
    #[serde(default)]
    corner_1_elbow: Option<String>,
    #[serde(default)]
    corner_2_elbow: Option<String>,
    #[serde(default)]
    corner_3_elbow: Option<String>,
    #[serde(default)]
    corner_4_elbow: Option<String>,
    #[serde(default)]
    corner_5_elbow: Option<String>,
    #[serde(default)]
    corner_6_elbow: Option<String>,
    #[serde(default)]
    pub(crate) custom_elbow_radius: Option<f64>,
    #[serde(default)]
    corner_1_radius: Option<f64>,
    #[serde(default)]
    corner_2_radius: Option<f64>,
    #[serde(default)]
    corner_3_radius: Option<f64>,
    #[serde(default)]
    corner_4_radius: Option<f64>,
    #[serde(default)]
    corner_5_radius: Option<f64>,
    #[serde(default)]
    corner_6_radius: Option<f64>,
    #[serde(default)]
    add_branch_tee: Option<bool>,
    #[serde(default)]
    branch_selection: Option<Vec<Value>>,
    #[serde(default)]
    pub(crate) branch_dn: Option<String>,
    #[serde(default)]
    branch_end_flange: Option<bool>,
    #[serde(default)]
    add_reducer: Option<bool>,
    #[serde(default)]
    reducer_selection: Option<Vec<Value>>,
    #[serde(default)]
    reducer_dn: Option<String>,
    #[serde(default)]
    reducer_position: Option<String>,
    #[serde(default)]
    reducer_end_flange: Option<bool>,

    // 솔리드웍스 스타일 라우팅 / 개별 바디 / 경로 플랜지 / 밸브 옵션
    #[serde(default)]
    separate_bodies: Option<bool>,
    #[serde(default)]
    pub(crate) gasket_gap: Option<f64>,
    #[serde(default)]
    pub(crate) attach_position: Option<String>,
    #[serde(default)]
    pub(crate) custom_t_ratio: Option<f64>,
    #[serde(default)]
    pub(crate) flange_offset: Option<f64>,
    #[serde(default)]
    pub(crate) flip_direction: Option<bool>,
    #[serde(default)]
    pub(crate) pair_mating_flange: Option<bool>,
    #[serde(default)]
    pub(crate) auto_pair_mid_pipe: Option<bool>,
    #[serde(default)]
    pub(crate) valve_type: Option<String>,
    #[serde(default)]
    pub(crate) valve_position: Option<String>,
    #[serde(default)]
    pub(crate) valve_offset: Option<f64>,
    #[serde(default)]
    pub(crate) include_mating_flanges: Option<bool>,
    #[serde(default)]
    pub(crate) mating_flange_type: Option<String>,
    #[serde(default)]
    pub(crate) include_gasket: Option<bool>,
    #[serde(default)]
    pub(crate) cut_existing_pipe: Option<bool>,
    #[serde(default)]
    pub(crate) pipe_cut_mode: Option<String>,
    #[serde(default)]
    pub(crate) stem_angle_deg: Option<f64>,
    #[serde(default)]
    pub(crate) joint_mode: Option<String>,
    // 기존 배관 경로 수정 (`edit-pipe`)
    #[serde(default)]
    pub(crate) elbow_action: Option<String>,
    #[serde(default)]
    pub(crate) spec_action: Option<String>,
    #[serde(default)]
    pub(crate) path_edit_mode: Option<String>,
    #[serde(default)]
    pub(crate) new_path_selection: Option<Vec<Value>>,
    // 파이프 끝단 이어 붙이기 (`extend-pipe`)
    #[serde(default)]
    pub(crate) extend_type: Option<String>,
    #[serde(default)]
    pub(crate) straight_length: Option<f64>,
    #[serde(default)]
    pub(crate) tee_branch_length: Option<f64>,
    #[serde(default)]
    pub(crate) bend_angle_deg: Option<f64>,
    #[serde(default)]
    sketch_length: Option<f64>,
    #[serde(default)]
    add_end_flange: Option<bool>,
    #[serde(default)]
    end_flange_sides: Option<String>,
    #[serde(default)]
    start_flange_enabled: Option<bool>,
    #[serde(default)]
    start_flange_type_ks: Option<String>,
    #[serde(default)]
    start_flange_type_asme: Option<String>,
    #[serde(default)]
    start_flange_facing: Option<String>,
    #[serde(default)]
    start_flange_offset: Option<f64>,
    #[serde(default)]
    end_flange_enabled: Option<bool>,
    #[serde(default)]
    end_flange_type_ks: Option<String>,
    #[serde(default)]
    end_flange_type_asme: Option<String>,
    #[serde(default)]
    end_flange_facing: Option<String>,
    #[serde(default)]
    end_flange_offset: Option<f64>,

    // 배관 피팅
    #[serde(default)]
    pub(crate) fitting_type: Option<String>,
    #[serde(default)]
    pub(crate) elbow_radius: Option<String>,
    #[serde(default)]
    pub(crate) reducer_dn2: Option<String>,

    // 플랜지 (KS / ASME 분리)
    #[serde(default)]
    pub(crate) rating_ks: Option<String>,
    #[serde(default)]
    pub(crate) rating_asme: Option<String>,
    #[serde(default)]
    pub(crate) flange_type_ks: Option<String>,
    #[serde(default)]
    pub(crate) flange_type_asme: Option<String>,
    #[serde(default)]
    pub(crate) facing: Option<String>,

    // 형강
    #[serde(default)]
    pub(crate) steel_type: Option<String>,
    #[serde(default)]
    pub(crate) hbeam_size: Option<String>,
    #[serde(default)]
    pub(crate) channel_size: Option<String>,
    #[serde(default)]
    pub(crate) angle_size: Option<String>,
    #[serde(default)]
    pub(crate) ipe_size: Option<String>,
    #[serde(default)]
    pub(crate) shs_size: Option<String>,
    #[serde(default)]
    pub(crate) steel_length: Option<f64>,
    #[serde(default)]
    pub(crate) steel_path_selection: Option<Vec<Value>>,
    #[serde(default)]
    pub(crate) steel_roll_angle: Option<f64>,
    #[serde(default)]
    pub(crate) part_source: Option<String>,
    #[serde(default)]
    pub(crate) material: Option<String>,

    // v0.9.0 상용 실무 배관 확장 (보온재 · 라인번호 · 유체 서비스 · 편심 레듀서 · 서포트 · 공학 검증)
    #[serde(default)]
    pub(crate) insulation_thickness: Option<f64>,
    #[serde(default)]
    pub(crate) line_number: Option<String>,
    #[serde(default)]
    pub(crate) fluid_service: Option<String>,
    #[serde(default)]
    pub(crate) reducer_kind: Option<String>,
    #[serde(default)]
    pub(crate) support_type: Option<String>,
    #[serde(default)]
    pub(crate) shoe_height: Option<f64>,
    #[serde(default)]
    pub(crate) rod_length: Option<f64>,
    #[serde(default)]
    pub(crate) repeat_spacing_mm: Option<f64>,
    #[serde(default)]
    pub(crate) min_clearance_mm: Option<f64>,
    #[serde(default)]
    pub(crate) flow_rate_m3h: Option<f64>,
    #[serde(default)]
    pub(crate) highlight_clashes: Option<bool>,
}

macro_rules! tr {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

pub(crate) fn invalid_input(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.to_string(),
        reason: reason.into(),
    })
}

pub(crate) fn parse_standard(opt: &Option<String>) -> Result<Standard, PluginError> {
    match opt.as_deref().unwrap_or("ks") {
        "ks" => Ok(Standard::Ks),
        "asme" => Ok(Standard::Asme),
        other => Err(invalid_input("standard", tr!(format!("지원하지 않는 규격입니다: {other}"), format!("Unsupported standard: {other}")))),
    }
}

pub(crate) fn parse_dn(field: &str, opt: &Option<String>, default_val: &str) -> Result<u16, PluginError> {
    let s = opt.as_deref().unwrap_or(default_val);
    s.parse::<u16>()
        .map_err(|_| invalid_input(field, tr!(format!("호칭경(DN) 형식이 올바르지 않습니다: {s}"), format!("Invalid nominal size (DN): {s}"))))
}

pub(crate) fn resolve_schedule(std: Standard, p: &UnifiedParams) -> (&'static str, &str) {
    match std {
        Standard::Ks => ("schedule_ks", p.schedule_ks.as_deref().unwrap_or("SPP")),
        Standard::Asme => ("schedule_asme", p.schedule_asme.as_deref().unwrap_or("40")),
    }
}

pub(crate) fn run_cmd(command: &str, args: Value) -> Result<Value, PluginError> {
    let payload = args.to_string();
    let res_str = commands::run(command, &payload)?;
    serde_json::from_str::<Value>(&res_str)
        .map_err(|e| PluginError::Trap(tr!(format!("명령 응답 JSON 파싱 실패 ({command}): {e}"), format!("Failed to parse command response JSON ({command}): {e}"))))
}

// ============================================================================
// 1. 배관 파이프 (전체 길이 포함 플랜지 + 양단 개별 옵션 + 관통 볼트홀)
// ============================================================================
pub(crate) fn resolve_end_flange_spec(
    std: Standard,
    dn: u16,
    p: &UnifiedParams,
    is_start: bool,
) -> Result<(&'static FlangeSpec, String, String, f64), PluginError> {
    let (rating_field, rating) = match std {
        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
    };
    let (ftype_field, ftype) = if is_start {
        match std {
            Standard::Ks => (
                "start_flange_type_ks",
                p.start_flange_type_ks
                    .as_deref()
                    .or(p.flange_type_ks.as_deref())
                    .unwrap_or("so"),
            ),
            Standard::Asme => (
                "start_flange_type_asme",
                p.start_flange_type_asme
                    .as_deref()
                    .or(p.flange_type_asme.as_deref())
                    .unwrap_or("so"),
            ),
        }
    } else {
        match std {
            Standard::Ks => (
                "end_flange_type_ks",
                p.end_flange_type_ks
                    .as_deref()
                    .or(p.flange_type_ks.as_deref())
                    .unwrap_or("so"),
            ),
            Standard::Asme => (
                "end_flange_type_asme",
                p.end_flange_type_asme
                    .as_deref()
                    .or(p.flange_type_asme.as_deref())
                    .unwrap_or("so"),
            ),
        }
    };
    let facing = if is_start {
        p.start_flange_facing
            .as_deref()
            .or(p.facing.as_deref())
            .unwrap_or("rf")
            .to_string()
    } else {
        p.end_flange_facing
            .as_deref()
            .or(p.facing.as_deref())
            .unwrap_or("rf")
            .to_string()
    };

    let spec = find_flange(std, rating, dn).ok_or_else(|| {
        invalid_input(
            rating_field,
            tr!(format!("선택한 플랜지 규격({std:?} {rating} DN{dn})은 지원되지 않습니다."), format!("Unsupported flange spec ({std:?} {rating} DN{dn}).")),
        )
    })?;

    match ftype {
        "so" => {
            if spec.y_so.is_none() || spec.bore_so.is_none() {
                return Err(invalid_input(
                    ftype_field,
                    tr!(format!("{} DN{dn} 규격은 Slip-On(SO) 형식이 존재하지 않습니다.", spec.rating), format!("Slip-On (SO) flange is not available for {} DN{dn}.", spec.rating)),
                ));
            }
        }
        "wn" => {
            if spec.y_wn.is_none() || spec.bore_wn.is_none() {
                return Err(invalid_input(
                    ftype_field,
                    tr!(format!("{} DN{dn} 규격은 Weld Neck(WN) 데이터가 없습니다.", spec.rating), format!("Weld Neck (WN) data is not available for {} DN{dn}.", spec.rating)),
                ));
            }
        }
        "bl" => {}
        other => return Err(invalid_input(ftype_field, tr!(format!("알 수 없는 형식: {other}"), format!("Unknown flange type: {other}")))),
    }

    let is_rf = facing == "rf";
    let rf_h = if is_rf { spec.rf_h } else { 0.0 };
    let z_rf = rf_h;
    let z_back = match std {
        Standard::Ks => spec.tf.max(z_rf + 0.5),
        Standard::Asme => rf_h + spec.tf,
    };
    let z_end = match ftype {
        "so" => {
            let y_so = spec.y_so.unwrap();
            match std {
                Standard::Ks => y_so.max(z_back),
                Standard::Asme => {
                    if spec.rating == "CL150" || spec.rating == "CL300" {
                        if is_rf {
                            y_so.max(z_back)
                        } else {
                            (y_so - spec.rf_h).max(z_back)
                        }
                    } else {
                        (z_rf + y_so).max(z_back)
                    }
                }
            }
        }
        "wn" => {
            let y_wn = spec.y_wn.unwrap();
            match std {
                Standard::Ks => y_wn.max(z_back),
                Standard::Asme => {
                    if spec.rating == "CL150" || spec.rating == "CL300" {
                        if is_rf {
                            y_wn.max(z_back)
                        } else {
                            (y_wn - spec.rf_h).max(z_back)
                        }
                    } else {
                        (z_rf + y_wn).max(z_back)
                    }
                }
            }
        }
        _ => z_back,
    };

    let axial_span = z_end.max(z_back).max(z_rf).max(spec.tf);
    Ok((spec, ftype.to_string(), facing, axial_span))
}

/// Z축 평면에서 단일 스케치로 N개 플랜지 볼트홀을 일괄 관통 절삭합니다.
fn cut_flange_bolt_holes_z(
    spec: &FlangeSpec,
    hole_base: f64,
    hole_len: f64,
    target_body: &str,
    prefix: &str,
) -> Result<(), PluginError> {
    let r_pcd = spec.pcd / 2.0;
    let n = spec.bolt_qty as usize;
    if n == 0 {
        return Ok(());
    }
    run_cmd(
        "sketch.create",
        json!({ "plane": "XY", "offset": hole_base, "name": format!("{prefix} HolesSk") }),
    )?;
    for i in 0..n {
        let angle = std::f64::consts::PI / (n as f64)
            + (i as f64) * (2.0 * std::f64::consts::PI / (n as f64));
        run_cmd(
            "sketch.circle.center",
            json!({
                "center": [r_pcd * angle.cos(), r_pcd * angle.sin()],
                "radius": spec.bolt_hole_d / 2.0
            }),
        )?;
    }
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": hole_len,
            "operation": "cut",
            "targets": [target_body],
            "name": format!("{prefix} Holes")
        }),
    )?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn attach_flange_at_z(
    std: Standard,
    dn: u16,
    p: &UnifiedParams,
    ftype: &str,
    facing: &str,
    z_anchor: f64,
    z_dir: f64, // +1.0 (양의 Z방향으로 연장), -1.0 (음의 Z방향으로 연장)
    pipe_id: f64,
    target_body: &str,
    prefix: &str,
) -> Result<(), PluginError> {
    let (rating_field, rating) = match std {
        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
    };
    let spec = find_flange(std, rating, dn).ok_or_else(|| {
        invalid_input(
            rating_field,
            tr!(format!("선택한 플랜지 규격({std:?} {rating} DN{dn})은 지원되지 않습니다."), format!("Unsupported flange spec ({std:?} {rating} DN{dn}).")),
        )
    })?;

    let is_rf = facing == "rf";
    let rf_h = if is_rf { spec.rf_h } else { 0.0 };
    let z_rf = rf_h;
    let z_back = match std {
        Standard::Ks => spec.tf.max(z_rf + 0.5),
        Standard::Asme => rf_h + spec.tf,
    };

    let z_at = |local_z: f64| -> f64 {
        if z_dir >= 0.0 {
            z_anchor + local_z
        } else {
            z_anchor - local_z
        }
    };
    let z_span = |z0: f64, z1: f64| -> (f64, f64) {
        let a = z_at(z0);
        let b = z_at(z1);
        if a <= b { (a, b - a) } else { (b, a - b) }
    };

    // 1) 플랜지 판/RF/허브·웰드넥 형상을 파이프(target_body)에 확실히 겹쳐서(overlap) 결합
    //    Plate가 파이프 본체와 반드시 겹치도록 make_pipe에서 파이프 끝단을 플랜지 안쪽으로 연장해 둠
    let (p_base, p_h) = z_span(z_rf, z_back);
    if p_h > 0.05 {
        run_cmd(
            "solid.cylinder",
            json!({
                "diameter": spec.od,
                "height": p_h,
                "base": [0.0, 0.0, p_base],
                "operation": "join",
                "targets": [target_body],
                "name": format!("{prefix} Plate")
            }),
        )?;
    }

    if is_rf && rf_h > 0.0 {
        // RF와 Plate 사이 0.2mm 겹침을 두어 면 접촉(tangent) Boolean 오류 방지
        let (rf_base, rf_len) = z_span(0.0, rf_h + 0.2);
        run_cmd(
            "solid.cylinder",
            json!({
                "diameter": spec.rf_od,
                "height": rf_len,
                "base": [0.0, 0.0, rf_base],
                "operation": "join",
                "targets": [target_body],
                "name": format!("{prefix} RF")
            }),
        )?;
    }

    let mut z_end = z_back;
    match ftype {
        "so" => {
            let y_so = spec.y_so.unwrap();
            z_end = match std {
                Standard::Ks => y_so.max(z_back),
                Standard::Asme => {
                    if spec.rating == "CL150" || spec.rating == "CL300" {
                        if is_rf {
                            y_so.max(z_back)
                        } else {
                            (y_so - spec.rf_h).max(z_back)
                        }
                    } else {
                        (z_rf + y_so).max(z_back)
                    }
                }
            };
            if let Some(hub_x) = spec.hub_x {
                if z_end > z_back + 0.1 {
                    let (h_base, h_len) = z_span(z_back - 0.5, z_end);
                    run_cmd(
                        "solid.cylinder",
                        json!({
                            "diameter": hub_x,
                            "height": h_len,
                            "base": [0.0, 0.0, h_base],
                            "operation": "join",
                            "targets": [target_body],
                            "name": format!("{prefix} Hub")
                        }),
                    )?;
                }
            }
        }
        "wn" => {
            let y_wn = spec.y_wn.unwrap();
            let hub_x = spec.hub_x.unwrap();
            let neck_ah = spec.neck_ah.unwrap();
            let hub_h = spec.hub_h.unwrap_or((y_wn - spec.tf) * 0.65);

            z_end = if spec.rating == "CL150" || spec.rating == "CL300" {
                if is_rf {
                    y_wn.max(z_back)
                } else {
                    (y_wn - spec.rf_h).max(z_back)
                }
            } else {
                (z_rf + y_wn).max(z_back)
            };

            let z_taper = (z_back + hub_h).min(z_end - 1.0);
            if z_taper > z_back + 0.1 {
                let (t_base, t_len) = z_span(z_back - 0.5, z_taper);
                run_cmd(
                    "solid.cone",
                    json!({
                        "radius": hub_x / 2.0,
                        "top_radius": neck_ah / 2.0,
                        "height": t_len,
                        "base": [0.0, 0.0, t_base],
                        "operation": "join",
                        "targets": [target_body],
                        "name": format!("{prefix} Taper")
                    }),
                )?;
            }
            if z_end > z_taper + 0.1 {
                let (n_base, n_len) = z_span(z_taper - 0.5, z_end);
                run_cmd(
                    "solid.cylinder",
                    json!({
                        "diameter": neck_ah,
                        "height": n_len,
                        "base": [0.0, 0.0, n_base],
                        "operation": "join",
                        "targets": [target_body],
                        "name": format!("{prefix} Neck")
                    }),
                )?;
            }
        }
        _ => {}
    }

    // 2) 내경 관통 절삭 (SO/WN 전용):
    //    중요! bore_so는 파이프 외경(OD)보다 크므로, 이전처럼 z_end+4mm까지 자르면 파이프가 절단되어
    //    플랜지가 파이프에서 분리되고 이후 볼트홀 cut이 누락되는 원인이 됨.
    //    파이프에 용접된 상태이므로 파이프 내경(pipe_id)으로만 플랜지 앞면부터 안쪽까지 깔끔하게 관통!
    if ftype == "so" || ftype == "wn" {
        let bore_d = match ftype {
            "wn" => spec.bore_wn.unwrap_or(pipe_id).min(pipe_id),
            _ => pipe_id,
        };
        if bore_d > 0.1 {
            let (b_base, b_len) = z_span(-2.0, z_end + 3.0);
            run_cmd(
                "solid.cylinder",
                json!({
                    "diameter": bore_d,
                    "height": b_len,
                    "base": [0.0, 0.0, b_base],
                    "operation": "cut",
                    "targets": [target_body],
                    "name": format!("{prefix} Bore")
                }),
            )?;
        }
    }

    // 3) 고정 볼트홀 관통 절삭 (단일 스케치 일괄 관통으로 타임라인 피처 수 최소화)
    let (hole_base, hole_len) = z_span(-2.0, z_back + 2.0);
    cut_flange_bolt_holes_z(spec, hole_base, hole_len, target_body, prefix)?;

    Ok(())
}

fn extract_fillet_arc_id(res: &Value) -> Option<String> {
    for key in ["curve", "arc", "id", "entity", "created_curve"] {
        if let Some(s) = res.get(key).and_then(|v| v.as_str()) {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    for arr_key in ["created", "curves", "created_curves", "entities"] {
        if let Some(s) = res
            .get(arr_key)
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.as_str())
        {
            if !s.is_empty() {
                return Some(s.to_string());
            }
        }
    }
    None
}

fn is_arc_curve_id(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    lower.starts_with('a') || lower.contains("arc")
}

fn resolve_corner_radii(
    p: &UnifiedParams,
    dn: u16,
    corner_count: usize,
) -> Vec<Option<f64>> {
    let lr = find_fitting(dn)
        .map(|f| f.lr_radius)
        .unwrap_or((dn as f64 * 1.5).max(15.0));
    let sr = find_fitting(dn)
        .and_then(|f| f.sr_radius)
        .unwrap_or((dn as f64).max(12.0));
    let fallback_custom_r = p.custom_elbow_radius.unwrap_or(lr).max(1.0);
    let apply_mode = p.elbow_apply_mode.as_deref().unwrap_or("uniform");

    if apply_mode == "per_corner" {
        let per_opts: [Option<&str>; 6] = [
            p.corner_1_elbow.as_deref(),
            p.corner_2_elbow.as_deref(),
            p.corner_3_elbow.as_deref(),
            p.corner_4_elbow.as_deref(),
            p.corner_5_elbow.as_deref(),
            p.corner_6_elbow.as_deref(),
        ];
        let per_radii: [Option<f64>; 6] = [
            p.corner_1_radius,
            p.corner_2_radius,
            p.corner_3_radius,
            p.corner_4_radius,
            p.corner_5_radius,
            p.corner_6_radius,
        ];
        (0..corner_count)
            .map(|i| {
                let choice = if i < 6 {
                    per_opts[i].unwrap_or("lr")
                } else {
                    "lr"
                };
                match choice {
                    "none" => None,
                    "sr" => Some(sr),
                    "custom" => {
                        let r = if i < 6 {
                            per_radii[i].unwrap_or(fallback_custom_r)
                        } else {
                            fallback_custom_r
                        };
                        Some(r.max(1.0))
                    }
                    _ => Some(lr),
                }
            })
            .collect()
    } else {
        let r_mode = p.pipe_elbow_radius.as_deref().unwrap_or("lr");
        let r = match r_mode {
            "sr" => sr,
            "custom" => fallback_custom_r,
            _ => lr,
        };
        vec![Some(r); corner_count]
    }
}

/// 본관 경로(`main_path`)와 분기(T) 경로(`b_path`)의 3D 교차 접합점 `(center, run_dir, branch_dir)`을
/// 기준 평면 없이 순수 해석 기하로 탐색합니다.
fn find_tee_junction_frame(
    main_path: &ResolvedPath,
    b_path: &ResolvedPath,
    main_od: f64,
) -> Option<([f64; 3], [f64; 3], [f64; 3])> {
    let mut main_segs: Vec<([f64; 3], [f64; 3], [f64; 3])> = Vec::new();
    match main_path {
        ResolvedPath::Edges { edges, .. } => {
            for e in edges {
                if let (Some(s), Some(t)) = (e.start, e.end) {
                    if let Some(d) = path::norm3(sub3(t, s)) {
                        main_segs.push((s, t, d));
                    }
                }
            }
        }
        ResolvedPath::Sketch { sketch, curves } => {
            for c in curves {
                let a0 = PathAnchor::SketchCurve {
                    sketch: sketch.clone(),
                    curve: c.clone(),
                    t: 0.0,
                };
                let a1 = PathAnchor::SketchCurve {
                    sketch: sketch.clone(),
                    curve: c.clone(),
                    t: 1.0,
                };
                if let (Ok((p0, _)), Ok((p1, _))) = (
                    resolve_anchor_frame(&a0, "TeeMain0"),
                    resolve_anchor_frame(&a1, "TeeMain1"),
                ) {
                    if let Some(d) = path::norm3(sub3(p1, p0)) {
                        main_segs.push((p0, p1, d));
                    }
                }
            }
        }
    }
    if main_segs.is_empty() {
        return None;
    }

    let mut branch_ends: Vec<([f64; 3], [f64; 3])> = Vec::new();
    let (bs_a, bs_in) = b_path.start_anchor();
    if let Ok((pt, n)) = resolve_anchor_frame(&bs_a, "TeeBrStart") {
        branch_ends.push((pt, scale3(n, bs_in)));
    }
    let (be_a, be_in) = b_path.end_anchor();
    if let Ok((pt, n)) = resolve_anchor_frame(&be_a, "TeeBrEnd") {
        branch_ends.push((pt, scale3(n, be_in)));
    }

    struct TeeJunc {
        dist: f64,
        center: [f64; 3],
        run_dir: [f64; 3],
        branch_dir: [f64; 3],
    }
    let max_tol = (main_od * 0.65).max(12.0);
    let mut best: Option<TeeJunc> = None;
    for (bpt, bdir) in branch_ends {
        for &(s, t, rdir) in &main_segs {
            let slen = dist3(s, t);
            if slen < 1.0 {
                continue;
            }
            let u = dot3(sub3(bpt, s), rdir).clamp(0.0, slen);
            let proj = add3(s, scale3(rdir, u));
            let d = dist3(bpt, proj);
            // 거의 수직인 T 교차만 인정 (동일 축 직선 연장은 제외)
            if d <= max_tol
                && dot3(rdir, bdir).abs() < 0.35
                && best.as_ref().map(|b| d < b.dist).unwrap_or(true)
            {
                best = Some(TeeJunc {
                    dist: d,
                    center: proj,
                    run_dir: rdir,
                    branch_dir: bdir,
                });
            }
        }
    }
    best.map(|b| (b.center, b.run_dir, b.branch_dir))
}

fn parse_line_num(id: &str) -> Option<u32> {
    let s = id.trim();
    if let Some(rest) = s.strip_prefix('l').or_else(|| s.strip_prefix('L')) {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return rest.parse::<u32>().ok();
        }
    }
    None
}

/// 사용자가 직사각형/연속선에서 선을 임의 순서(예: l3, l4, l2, l1 또는 l3, l4, l2)로 클릭해도
/// 평행한 마주보는 선끼리 필렛이 시도되지 않도록 실제 연결(인접) 순서대로 자동 정렬합니다.
pub(crate) fn reorder_connected_curves(curves: &[String]) -> Vec<String> {
    // 1) 중복 제거 (클릭 순서 유지)
    let mut dedup: Vec<String> = Vec::with_capacity(curves.len());
    for c in curves {
        if !dedup.contains(c) {
            dedup.push(c.clone());
        }
    }
    if dedup.len() <= 2 {
        return dedup;
    }

    // 2) 모든 선택 항목이 직선 ID(l1, l2, l3, ...)인 경우 연결 체인 복원
    let mut parsed: Vec<(u32, String)> = Vec::with_capacity(dedup.len());
    for c in &dedup {
        match parse_line_num(c) {
            Some(n) => parsed.push((n, c.clone())),
            None => return dedup,
        }
    }
    parsed.sort_by_key(|(n, _)| *n);

    // 연속 번호 차이(gap) 검사
    let mut gap_indices: Vec<usize> = Vec::new();
    for i in 0..(parsed.len() - 1) {
        if parsed[i + 1].0 != parsed[i].0 + 1 {
            gap_indices.push(i);
        }
    }

    if gap_indices.is_empty() {
        // 예: [l3, l4, l2] -> [l2, l3, l4], [l3, l4, l2, l1] -> [l1, l2, l3, l4]
        return parsed.into_iter().map(|(_, s)| s).collect();
    }

    // 직사각형(l1~l4) 등 닫힌 루프에서 1번과 끝번이 맞닿아 감싸는 경우(예: l4, l1, l2 -> [1, 2, 4])
    // gap이 1곳뿐이고 시작이 1이며 끝이 4(사각형)이면 gap 뒤쪽부터 앞으로 회전하여 연결 순서 복원
    if gap_indices.len() == 1 {
        let first_n = parsed.first().map(|(n, _)| *n).unwrap_or(0);
        let last_n = parsed.last().map(|(n, _)| *n).unwrap_or(0);
        if last_n >= first_n && (last_n - first_n) == 3 {
            let split = gap_indices[0] + 1;
            let mut rotated: Vec<String> = Vec::with_capacity(parsed.len());
            for (_, s) in &parsed[split..] {
                rotated.push(s.clone());
            }
            for (_, s) in &parsed[..split] {
                rotated.push(s.clone());
            }
            return rotated;
        }
    }

    dedup
}

fn apply_elbow_fillets_per_corner(
    path_sketch: &Value,
    curves: &[String],
    corner_radii: &[Option<f64>],
    close_loop: bool,
) -> Vec<String> {
    if curves.len() < 2 {
        return curves.to_vec();
    }

    let ordered = reorder_connected_curves(curves);
    if ordered != curves {
        log::log(
            Level::Info,
            &tr!(format!("경로 선 연결 순서 자동 정렬: {:?} -> {:?}", curves, ordered), format!("Auto-sorted path curves: {:?} -> {:?}", curves, ordered)),
        );
    }

    let pair_count = if close_loop && ordered.len() >= 3 {
        ordered.len()
    } else {
        ordered.len() - 1
    };

    // 실제 필렛을 적용할 직선-직선 코너가 1개 이상 있는지 사전 확인
    let mut has_work = false;
    for i in 0..pair_count {
        let a = &ordered[i];
        let b = &ordered[(i + 1) % ordered.len()];
        if let Some(r) = corner_radii.get(i).copied().flatten() {
            if r > 0.1 && !is_arc_curve_id(a) && !is_arc_curve_id(b) {
                has_work = true;
                break;
            }
        }
    }
    if !has_work {
        return ordered;
    }

    match run_cmd("sketch.edit", json!({ "sketch": path_sketch })) {
        Ok(edit_res) => {
            log::log(Level::Info, &tr!(format!("sketch.edit 응답: {edit_res}"), format!("sketch.edit response: {edit_res}")));
        }
        Err(e) => {
            log::log(
                Level::Warn,
                &tr!(format!("연결부 엘보우용 sketch.edit 실패({e:?}), 기존 경로로 진행합니다."), format!("sketch.edit for corner elbow failed ({e:?}), continuing with original path.")),
            );
            return ordered;
        }
    }

    let mut result_curves: Vec<String> = Vec::with_capacity(ordered.len() * 2);
    for i in 0..ordered.len() {
        result_curves.push(ordered[i].clone());
        let is_last_open = i + 1 == ordered.len() && !close_loop;
        if is_last_open || (ordered.len() < 3 && i + 1 == ordered.len()) {
            continue;
        }
        let a = &ordered[i];
        let b = &ordered[(i + 1) % ordered.len()];
        if is_arc_curve_id(a) || is_arc_curve_id(b) {
            continue;
        }
        if let Some(r) = corner_radii.get(i).copied().flatten() {
            if r > 0.1 {
                match run_cmd(
                    "sketch.fillet",
                    json!({
                        "a": a,
                        "b": b,
                        "radius": r
                    }),
                ) {
                    Ok(res) => {
                        log::log(
                            Level::Info,
                            &tr!(format!("{}번 코너 엘보우 필렛({a}-{b}, R={r}) 적용 완료", i + 1), format!("Applied corner {} elbow fillet ({a}-{b}, R={r})", i + 1)),
                        );
                        if let Some(arc_id) = extract_fillet_arc_id(&res) {
                            result_curves.push(arc_id);
                        }
                    }
                    Err(e) => {
                        log::log(
                            Level::Warn,
                            &tr!(format!("{}번 코너 엘보우 필렛({a}-{b}, R={r}) 건너뜀: {e:?}", i + 1), format!("Skipped corner {} elbow fillet ({a}-{b}, R={r}): {e:?}", i + 1)),
                        );
                    }
                }
            }
        }
    }

    if let Err(e) = run_cmd("sketch.finish", json!({})) {
        log::log(Level::Warn, &tr!(format!("sketch.finish 경고: {e:?}"), format!("sketch.finish warning: {e:?}")));
    }

    result_curves
}

fn flange_sc_rel_path(std: Standard, rating: &str, ftype: &str, facing: &str) -> String {
    let std_str = match std {
        Standard::Ks => "ks",
        Standard::Asme => "asme",
    };
    format!(
        "flanges/{}_{}_{}_{}.sc",
        std_str,
        rating.to_ascii_lowercase(),
        ftype.to_ascii_lowercase(),
        facing.to_ascii_lowercase()
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn attach_flange_on_path_end(
    std: Standard,
    dn: u16,
    p: &UnifiedParams,
    ftype: &str,
    facing: &str,
    anchor: &PathAnchor,
    inward_sign: f64,  // +1.0 (기준 평면 +Z 방향으로 형성), -1.0 (-Z 방향으로 형성)
    axial_offset: f64, // 기준 평면에서의 축 방향 오프셋 (mm)
    pipe_id: f64,
    target_body: Option<&str>, // None이면 독립 바디(솔리드웍스 방식)로 생성
    prefix: &str,
    lib_ctx: &mut PipingLibraryContext,
) -> Result<String, PluginError> {
    Ok(attach_flange_on_path_end_placed(
        std,
        dn,
        p,
        ftype,
        facing,
        anchor,
        inward_sign,
        axial_offset,
        pipe_id,
        target_body,
        prefix,
        true,
        lib_ctx,
    )?
    .0)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn attach_flange_on_path_end_placed(
    std: Standard,
    dn: u16,
    p: &UnifiedParams,
    ftype: &str,
    facing: &str,
    anchor: &PathAnchor,
    inward_sign: f64,  // +1.0 (기준 평면 +Z 방향으로 형성), -1.0 (-Z 방향으로 형성)
    axial_offset: f64, // 기준 평면에서의 축 방향 오프셋 (mm)
    pipe_id: f64,
    target_body: Option<&str>, // None이면 독립 바디(솔리드웍스 방식)로 생성
    prefix: &str,
    grounded: bool,
    lib_ctx: &mut PipingLibraryContext,
) -> Result<(String, Option<u64>), PluginError> {
    let (rating_field, rating) = match std {
        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
    };
    let spec = find_flange(std, rating, dn).ok_or_else(|| {
        invalid_input(
            rating_field,
            tr!(format!("선택한 플랜지 규격({std:?} {rating} DN{dn})은 지원되지 않습니다."), format!("Unsupported flange spec ({std:?} {rating} DN{dn}).")),
        )
    })?;

    let is_rf = facing == "rf";
    let rf_h = if is_rf { spec.rf_h } else { 0.0 };
    let z_rf = rf_h;
    let z_back = match std {
        Standard::Ks => spec.tf.max(z_rf + 0.5),
        Standard::Asme => rf_h + spec.tf,
    };
    let plate_h = (z_back - z_rf).max(1.0);

    // 앵커의 정확한 월드 (origin, normal) 산출 (OriginNormal은 기준 평면 미생성, 스케치/모서리 임시 평면은 즉시 숨김)
    let (a_orig, a_norm) = resolve_anchor_frame(anchor, prefix)?;
    let flange_origin = add3(a_orig, scale3(a_norm, axial_offset));
    // flange_dir: 가스켓 면(z=0)에서 플랜지 판/허브(+z)로 향하는 단위 벡터
    let flange_dir = scale3(a_norm, if inward_sign >= 0.0 { 1.0 } else { -1.0 });

    if target_body.is_none() {
        let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
        let std_code = if std == Standard::Ks { "KS B 1503" } else { "ASME B16.5" };
        let pn = format!(
            "FLG-{std_str}-{}-DN{dn}-{}-{}",
            spec.rating,
            ftype.to_uppercase(),
            facing.to_uppercase()
        );
        let desc = format!(
            "Flange {std_str} {} DN{dn} {}-{} ({std_code})",
            spec.rating,
            ftype.to_uppercase(),
            facing.to_uppercase()
        );
        let bolt_spec = spec.bolt_spec_label();
        let bom = BomOverride {
            part_number: &pn,
            description: &desc,
            standard: std_code,
            category: tr!("플랜지", "Flange"),
            bolt_spec: Some(&bolt_spec),
        };
        let rel = flange_sc_rel_path(std, spec.rating, ftype, facing);
        let cfg = format!("DN{dn}");
        if let Some(item) = lib_ctx.insert_or_copy_sc_with_bom(&rel, Some(&cfg), None, prefix, Some(&bom))? {
            lib_ctx.place_at_frame(&item, flange_origin, flange_dir, 0.0)?;
            let occ_id = item.occ_id();
            return Ok((item.name, occ_id));
        }
    }

    let comp_occ = if target_body.is_none() {
        let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
        let std_code = if std == Standard::Ks { "KS B 1503" } else { "ASME B16.5" };
        let pn = format!(
            "FLG-{std_str}-{}-DN{dn}-{}-{}",
            spec.rating,
            ftype.to_uppercase(),
            facing.to_uppercase()
        );
        let desc = format!(
            "Flange {std_str} {} DN{dn} {}-{} ({std_code})",
            spec.rating,
            ftype.to_uppercase(),
            facing.to_uppercase()
        );
        let bolt_spec = spec.bolt_spec_label();
        lib_ctx.begin_parametric_component_with_bom_opts(
            prefix,
            &pn,
            &desc,
            std_code,
            tr!("플랜지", "Flange"),
            None,
            Some(&bolt_spec),
            grounded,
        )?
    } else {
        None
    };
    let comp_id = comp_occ.map(|(cid, _)| cid);
    let occ_id = comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

    let pt_at = |z: f64| add3(flange_origin, scale3(flange_dir, z));

    // 1) 플랜지 판 본체 돌출 (인라인 평면 스케치 — 기준 평면 미생성, 항상 양수 distance로 돌출)
    create_sketch_on_normal(pt_at(z_rf), flange_dir, &format!("{prefix} PlateSketch"))?;
    run_cmd(
        "sketch.circle.center",
        json!({ "center": [0.0, 0.0], "radius": spec.od / 2.0 }),
    )?;
    run_cmd("sketch.finish", json!({}))?;

    let actual_body = if let Some(tb) = target_body {
        run_cmd(
            "solid.extrude",
            json!({
                "distance": plate_h,
                "operation": "join",
                "targets": [tb],
                "name": format!("{prefix} Plate")
            }),
        )?;
        tb.to_string()
    } else {
        let out = run_cmd(
            "solid.extrude",
            json!({
                "distance": plate_h,
                "operation": "new",
                "body_name": prefix,
                "name": format!("{prefix} Plate")
            }),
        )?;
        out.get("created_bodies")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.as_str())
            .unwrap_or(prefix)
            .to_string()
    };

    // 2) RF 돌출면 (선택 시)
    if is_rf && rf_h > 0.05 {
        create_sketch_on_normal(pt_at(0.0), flange_dir, &format!("{prefix} RFSketch"))?;
        run_cmd(
            "sketch.circle.center",
            json!({ "center": [0.0, 0.0], "radius": spec.rf_od / 2.0 }),
        )?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": rf_h + 0.2,
                "operation": "join",
                "targets": [actual_body],
                "name": format!("{prefix} RF")
            }),
        )?;
    }

    // 3) SO 허브 / WN 웰드넥 추가 (flange_dir 기준 항상 양수 distance)
    let mut z_end = z_back;
    match ftype {
        "so" => {
            if let Some(y_so) = spec.y_so {
                z_end = match std {
                    Standard::Ks => y_so.max(z_back),
                    Standard::Asme => {
                        if spec.rating == "CL150" || spec.rating == "CL300" {
                            if is_rf { y_so.max(z_back) } else { (y_so - spec.rf_h).max(z_back) }
                        } else {
                            (z_rf + y_so).max(z_back)
                        }
                    }
                };
                if let Some(hub_x) = spec.hub_x {
                    if z_end > z_back + 0.2 {
                        create_sketch_on_normal(pt_at(z_back - 0.3), flange_dir, &format!("{prefix} HubSketch"))?;
                        run_cmd(
                            "sketch.circle.center",
                            json!({ "center": [0.0, 0.0], "radius": hub_x / 2.0 }),
                        )?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": z_end - z_back + 0.3,
                                "operation": "join",
                                "targets": [actual_body],
                                "name": format!("{prefix} Hub")
                            }),
                        )?;
                    }
                }
            }
        }
        "wn" => {
            if let (Some(y_wn), Some(hub_x), Some(neck_ah)) = (spec.y_wn, spec.hub_x, spec.neck_ah) {
                let hub_h = spec.hub_h.unwrap_or((y_wn - spec.tf) * 0.65);
                z_end = if spec.rating == "CL150" || spec.rating == "CL300" {
                    if is_rf { y_wn.max(z_back) } else { (y_wn - spec.rf_h).max(z_back) }
                } else {
                    (z_rf + y_wn).max(z_back)
                };
                let z_taper = (z_back + hub_h).min(z_end - 1.0);
                if z_taper > z_back + 0.5 {
                    let t_len = z_taper - z_back;
                    let r_start = hub_x / 2.0;
                    let r_end = neck_ah / 2.0;
                    let taper_deg = ((r_end - r_start) / (t_len + 0.2)).atan().to_degrees();
                    create_sketch_on_normal(pt_at(z_back - 0.2), flange_dir, &format!("{prefix} TaperSk"))?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": r_start }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": t_len + 0.2,
                            "taper": format!("{taper_deg:.4} deg"),
                            "operation": "join",
                            "targets": [actual_body],
                            "name": format!("{prefix} Taper")
                        }),
                    )?;
                }
                if z_end > z_taper + 0.2 {
                    create_sketch_on_normal(pt_at(z_taper - 0.2), flange_dir, &format!("{prefix} NeckSk"))?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": neck_ah / 2.0 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": z_end - z_taper + 0.2,
                            "operation": "join",
                            "targets": [actual_body],
                            "name": format!("{prefix} Neck")
                        }),
                    )?;
                }
            }
        }
        _ => {}
    }

    // 4) 관통 절삭 (끝면 바깥쪽 -2mm 위치에서 안쪽으로 전체 관통)
    let total_ax = z_end.max(z_back).max(z_rf);
    let cut_orig = pt_at(-2.0);

    // 4-1) SO/WN 내경 관통
    if ftype == "so" || ftype == "wn" {
        let bore_d = if target_body.is_none() {
            match ftype {
                "so" => spec.bore_so.unwrap_or(pipe_id),
                "wn" => spec.bore_wn.unwrap_or(pipe_id),
                _ => pipe_id,
            }
        } else {
            match ftype {
                "wn" => spec.bore_wn.unwrap_or(pipe_id).min(pipe_id),
                _ => pipe_id,
            }
        };
        if bore_d > 0.1 {
            create_sketch_on_normal(cut_orig, flange_dir, &format!("{prefix} BoreSketch"))?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": bore_d / 2.0 }),
            )?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": total_ax + 6.0,
                    "operation": "cut",
                    "targets": [actual_body],
                    "name": format!("{prefix} Bore")
                }),
            )?;
        }
    }

    // 4-2) 고정 볼트홀 전체 관통
    let r_pcd = spec.pcd / 2.0;
    let n = spec.bolt_qty as usize;
    create_sketch_on_normal(cut_orig, flange_dir, &format!("{prefix} HolesSketch"))?;
    for i in 0..n {
        let angle = std::f64::consts::PI / (n as f64)
            + (i as f64) * (2.0 * std::f64::consts::PI / (n as f64));
        let bx = r_pcd * angle.cos();
        let by = r_pcd * angle.sin();
        run_cmd(
            "sketch.circle.center",
            json!({ "center": [bx, by], "radius": spec.bolt_hole_d / 2.0 }),
        )?;
    }
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": z_back + 6.0,
            "operation": "cut",
            "targets": [actual_body],
            "name": format!("{prefix} Holes")
        }),
    )?;

    if target_body.is_none() {
        lib_ctx.apply_material_to_body(&actual_body)?;
    }
    lib_ctx.finish_parametric_component(comp_id);
    Ok((actual_body, occ_id))
}

/// 두 경로(스케치 직선 또는 3D 모서리)가 만나는 접합점에 KS/ASME 규격 매끄러운 원뿔형 동심 레듀샤를 배치합니다.
#[allow(clippy::too_many_arguments)]
fn attach_reducer_at_junction(
    anchor: &PathAnchor,
    forward_sign: f64,
    od1: f64,
    id1: f64,
    od2: f64,
    id2: f64,
    red_h: f64,
    pos_mode: &str,
    target_body: &str,
    prefix: &str,
) -> Result<(), PluginError> {
    let h = red_h.max(10.0);
    let s_start = match pos_mode {
        "front" => 0.0,
        "back" => -h,
        _ => -h / 2.0,
    };

    let (a_orig, a_norm) = resolve_anchor_frame(anchor, prefix)?;
    let fwd_dir = scale3(a_norm, if forward_sign >= 0.0 { 1.0 } else { -1.0 });
    let start_orig = add3(a_orig, scale3(fwd_dir, s_start));
    let (r_out_start, r_out_end, r_in_start, r_in_end) =
        (od1 / 2.0, od2 / 2.0, id1 / 2.0, id2 / 2.0);

    let outer_taper_deg = ((r_out_end - r_out_start) / h).atan().to_degrees();
    let outer_taper_str = format!("{outer_taper_deg:.4} deg");

    // 1) 매끄러운 외경 테이퍼 원뿔대 결합 (인라인 평면 스케치)
    create_sketch_on_normal(start_orig, fwd_dir, &format!("{prefix} OutSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": r_out_start }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": h,
            "taper": outer_taper_str,
            "operation": "join",
            "targets": [target_body],
            "name": format!("{prefix} OuterCone")
        }),
    )?;

    // 2) 외벽 정리 슬리브 툴
    let max_od = od1.max(od2);
    let trim_tool = format!("{prefix} TrimTool");
    create_sketch_on_normal(start_orig, fwd_dir, &format!("{prefix} TrimOutSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": (max_od / 2.0) + 3.0 }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": h,
            "operation": "new",
            "body_name": trim_tool,
            "name": format!("{prefix} TrimBlank")
        }),
    )?;

    create_sketch_on_normal(start_orig, fwd_dir, &format!("{prefix} TrimInSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": r_out_start }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": h,
            "taper": outer_taper_str,
            "operation": "cut",
            "targets": [trim_tool],
            "name": format!("{prefix} TrimConeCut")
        }),
    )?;

    run_cmd(
        "solid.combine",
        json!({
            "target": target_body,
            "tools": [trim_tool],
            "operation": "cut",
            "name": format!("{prefix} OuterTrim")
        }),
    )?;

    // 3) 매끄러운 내경 테이퍼 관통 절삭
    if id1 > 0.1 && id2 > 0.1 {
        let inner_taper_deg = ((r_in_end - r_in_start) / h).atan().to_degrees();
        let inner_taper_str = format!("{inner_taper_deg:.4} deg");

        create_sketch_on_normal(start_orig, fwd_dir, &format!("{prefix} BoreSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": r_in_start }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": h,
                "taper": inner_taper_str,
                "operation": "cut",
                "targets": [target_body],
                "name": format!("{prefix} InnerBoreCone")
            }),
        )?;
    }

    Ok(())
}

fn make_pipe(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    let std = parse_standard(&p.standard)?;
    let dn = parse_dn("dn", &p.dn, "50")?;
    let (sch_field, sch) = resolve_schedule(std, p);
    let mode = p.placement_mode.as_deref().unwrap_or("sketch");
    let total_length = if mode == "sketch" {
        p.sketch_length.or(p.pipe_length).unwrap_or(1000.0)
    } else {
        p.pipe_length.unwrap_or(1000.0)
    };

    let spec = find_pipe(std, dn, sch).ok_or_else(|| {
        invalid_input(
            sch_field,
            tr!(format!("선택한 규격({std:?} DN{dn} SCH {sch})은 데이터베이스에 존재하지 않습니다."), format!("Selected pipe spec ({std:?} DN{dn} SCH {sch}) not found in database.")),
        )
    })?;

    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };

    // 스케치/3D 모서리 경로 선택 모드: 스케치 선분(path_sketch + path)과 3D 바디 모서리(path_body + path_edges) 모두 지원
    if mode == "sketch" {
        if let Some(sel) = p.path_selection.as_ref().filter(|s| !s.is_empty()) {
            log::log(
                Level::Info,
                &tr!(format!("선택된 경로 데이터(path_selection): {}", json!(sel)), format!("Selected path_selection: {}", json!(sel))),
            );
            let raw_main = resolve_path_selection(sel, "path_selection")?;

            // 0) 스케치 경로인 경우 루트 컴포넌트 활성 상태에서 선분 정렬 및 엘보우 필렛(sketch.fillet) 선행 처리
            let mut elbow_applied_count = 0usize;
            let mut applied_elbow_radius_mm: Option<f64> = None;
            let close_loop: bool;
            let mut edge_corner_radii: Vec<Option<f64>> = Vec::new();
            let main_path = match raw_main {
                ResolvedPath::Sketch { sketch, curves: raw_curves } => {
                    let ordered_raw = reorder_connected_curves(&raw_curves);
                    close_loop = p.close_loop_elbow.unwrap_or(false) && ordered_raw.len() >= 3;
                    let corner_total = if close_loop {
                        ordered_raw.len()
                    } else {
                        ordered_raw.len().saturating_sub(1)
                    };
                    let final_curves = if p.auto_elbow.unwrap_or(false) && ordered_raw.len() >= 2 {
                        let radii = resolve_corner_radii(p, dn, corner_total);
                        elbow_applied_count = radii.iter().filter(|r| r.is_some()).count();
                        applied_elbow_radius_mm = radii.iter().flatten().copied().next();
                        apply_elbow_fillets_per_corner(&sketch, &ordered_raw, &radii, close_loop)
                    } else {
                        ordered_raw
                    };
                    ResolvedPath::Sketch {
                        sketch,
                        curves: final_curves,
                    }
                }
                ResolvedPath::Edges { body, edges } => {
                    close_loop = p.close_loop_elbow.unwrap_or(false) && edges.len() >= 3;
                    if p.auto_elbow.unwrap_or(false) && edges.len() >= 2 {
                        let corner_total = if close_loop {
                            edges.len()
                        } else {
                            edges.len().saturating_sub(1)
                        };
                        edge_corner_radii = resolve_corner_radii(p, dn, corner_total);
                        applied_elbow_radius_mm = edge_corner_radii.iter().flatten().copied().next();
                    }
                    ResolvedPath::Edges { body, edges }
                }
            };

            // 분기(T) 배관 정보 파싱 (스케치 선분 및 3D 바디 모서리 모두 지원)
            let branch_info = if p.add_branch_tee.unwrap_or(false) {
                if let Some(bsel) = p.branch_selection.as_ref().filter(|s| !s.is_empty()) {
                    let b_raw = resolve_path_selection(bsel, "branch_selection")?;
                    let b_dn = match p.branch_dn.as_deref() {
                        Some("same") | None => dn,
                        Some(other) => parse_dn("branch_dn", &Some(other.to_string()), "50")?,
                    };
                    let b_spec = find_pipe(std, b_dn, sch).ok_or_else(|| {
                        invalid_input(
                            "branch_dn",
                            tr!(format!("분기 관경({std:?} DN{b_dn} SCH {sch})이 데이터베이스에 없습니다."), format!("Branch pipe spec ({std:?} DN{b_dn} SCH {sch}) not found in database.")),
                        )
                    })?;
                    let b_path = match b_raw {
                        ResolvedPath::Sketch { sketch, curves: raw_c } => {
                            let ordered = reorder_connected_curves(&raw_c);
                            let curves = if p.auto_elbow.unwrap_or(false) && ordered.len() >= 2 {
                                let radii = resolve_corner_radii(p, b_dn, ordered.len() - 1);
                                apply_elbow_fillets_per_corner(&sketch, &ordered, &radii, false)
                            } else {
                                ordered
                            };
                            ResolvedPath::Sketch { sketch, curves }
                        }
                        other => other,
                    };
                    Some((b_path, b_dn, b_spec))
                } else {
                    None
                }
            } else {
                None
            };

            // 직선 이경 연결(레듀샤) 정보 파싱 (스케치 선분 및 3D 바디 모서리 모두 지원)
            let reducer_info = if p.add_reducer.unwrap_or(false) {
                if let Some(rsel) = p.reducer_selection.as_ref().filter(|s| !s.is_empty()) {
                    let r_raw = resolve_path_selection(rsel, "reducer_selection")?;
                    let r_dn = parse_dn("reducer_dn", &p.reducer_dn, "40")?;
                    let r_spec = find_pipe(std, r_dn, sch).ok_or_else(|| {
                        invalid_input(
                            "reducer_dn",
                            tr!(format!("이경 연결 관경({std:?} DN{r_dn} SCH {sch})이 데이터베이스에 없습니다."), format!("Reducer outlet pipe spec ({std:?} DN{r_dn} SCH {sch}) not found in database.")),
                        )
                    })?;
                    let r_path = match r_raw {
                        ResolvedPath::Sketch { sketch, curves: raw_c } => {
                            let ordered = reorder_connected_curves(&raw_c);
                            let curves = if p.auto_elbow.unwrap_or(false) && ordered.len() >= 2 {
                                let radii = resolve_corner_radii(p, r_dn, ordered.len() - 1);
                                apply_elbow_fillets_per_corner(&sketch, &ordered, &radii, false)
                            } else {
                                ordered
                            };
                            ResolvedPath::Sketch { sketch, curves }
                        }
                        other => other,
                    };
                    let max_dn = dn.max(r_dn);
                    let red_h = find_fitting(max_dn).map(|f| f.red_h).unwrap_or(76.0);
                    let pos_mode = p
                        .reducer_position
                        .as_deref()
                        .unwrap_or("center")
                        .to_string();
                    Some((r_path, r_dn, r_spec, red_h, pos_mode))
                } else {
                    None
                }
            } else {
                None
            };

            let req_body = format!("Pipe {std_str} DN{dn} SCH{} {}", spec.sch, main_path.short_ref_tag());
            let pipe_comp_label = format!("Pipe {std_str} DN{dn} SCH{}", spec.sch);

            // Piping_Library 서브어셈블리 아래 개별 배관 컴포넌트로 생성해 도면 Parts List(assembly.bom) 자동 집계 및 조인트 연동 보장
            let pipe_comp_occ = lib_ctx.begin_parametric_component_opts(&pipe_comp_label, true)?;
            let pipe_comp_id = pipe_comp_occ.map(|(cid, _)| cid);
            let pipe_occ_id = pipe_comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

            // 1) 3D 가이드 바디 모서리인 경우 평면 면별 exact_face 자동 투영 스케치로 3축 연동 배관 구성 시도
            let assoc_plan = match &main_path {
                ResolvedPath::Edges { body, edges } => {
                    build_associative_edge_sketches(body, edges, &req_body, &edge_corner_radii, close_loop)
                }
                ResolvedPath::Sketch { .. } => None,
            };
            let is_associative = assoc_plan.is_some();

            // 1-B) 본관 외경(OD) 파이프 생성 후 실제 바디명(created_bodies[0]) 확보
            let actual_body = if let Some(ref plan) = assoc_plan {
                elbow_applied_count = plan.total_elbows;
                let first_run = &plan.runs[0];
                let pipe_out = run_cmd(
                    "solid.pipe",
                    json!({
                        "path_sketch": first_run.sketch_name,
                        "path": first_run.curves,
                        "diameter": spec.od,
                        "operation": "new",
                        "body_name": req_body,
                        "name": format!("{req_body} Outer")
                    }),
                )?;
                let base_body = pipe_out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req_body)
                    .to_string();

                // 다중 평면 3D 경로인 경우 각 면 구간을 별도 new 바디로 생성 후 solid.combine(join)으로 결합
                // (solid.pipe join은 접촉 중인 가이드 바디를 의도치 않게 합칠 수 있으므로 명시적 combine 사용!)
                if plan.runs.len() >= 2 {
                    let mut leg_bodies: Vec<String> = Vec::new();
                    for (r_idx, run) in plan.runs.iter().enumerate().skip(1) {
                        let leg_name = format!("{base_body} Leg{}", r_idx + 1);
                        let leg_out = run_cmd(
                            "solid.pipe",
                            json!({
                                "path_sketch": run.sketch_name,
                                "path": run.curves,
                                "diameter": spec.od,
                                "operation": "new",
                                "body_name": leg_name,
                                "name": format!("{base_body} OuterF{}", r_idx + 1)
                            }),
                        )?;
                        let actual_leg = leg_out
                            .get("created_bodies")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.first())
                            .and_then(|v| v.as_str())
                            .unwrap_or(&leg_name)
                            .to_string();
                        leg_bodies.push(actual_leg);
                    }
                    if !leg_bodies.is_empty() {
                        run_cmd(
                            "solid.combine",
                            json!({
                                "operation": "join",
                                "target": base_body,
                                "tools": leg_bodies,
                                "name": format!("{base_body} JoinLegs")
                            }),
                        )?;
                    }
                }
                log::log(
                    Level::Info,
                    &tr!(
                        format!("3축 연동 가이드 바디 배관 생성 완료: {base_body} (평면 {}개, 자동 엘보우 {}개, 기준 평면 0개)", plan.runs.len(), plan.total_elbows),
                        format!("Created 3-axis associative guide-body pipe: {base_body} ({} planar face(s), {} associative elbow(s), 0 datum planes)", plan.runs.len(), plan.total_elbows)
                    ),
                );
                base_body
            } else {
                let pipe_out = run_cmd(
                    "solid.pipe",
                    main_path.solid_pipe_args(
                        spec.od,
                        "new",
                        None,
                        &format!("{req_body} Outer"),
                        Some(&req_body),
                    ),
                )?;
                pipe_out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&req_body)
                    .to_string()
            };

            // 2) T 분기관 외경(OD) 결합 + KS/ASME 단조 티 피팅 교차부 칼라 형성
            //    (내경 절삭 전에 먼저 결합해야 T 교차부 내부 유로가 막히지 않으며,
            //     3D 가이드 바디 모서리인 경우 solid.pipe(new) + solid.combine(join)으로 가이드 바디 오염 방지)
            let mut tee_joined = false;
            if let Some((ref b_path, b_dn, b_spec)) = branch_info {
                let br_tmp = format!("{actual_body} TeeBranchTmp");
                let br_out = run_cmd(
                    "solid.pipe",
                    b_path.solid_pipe_args(
                        b_spec.od,
                        "new",
                        None,
                        &format!("{actual_body} TeeBranch DN{b_dn} Outer"),
                        Some(&br_tmp),
                    ),
                )?;
                let actual_br = br_out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&br_tmp)
                    .to_string();
                run_cmd(
                    "solid.combine",
                    json!({
                        "operation": "join",
                        "target": actual_body,
                        "tools": [actual_br],
                        "name": format!("{actual_body} TeeBranchJoin")
                    }),
                )?;
                // T 교차부에 KS B 1522 / ASME B16.9 규격 단조 티 보강 칼라 추가 (0 기준 평면)
                if let Some((j_center, j_run, j_branch)) =
                    find_tee_junction_frame(&main_path, b_path, spec.od)
                {
                    let c_run = find_fitting(dn)
                        .map(|f| f.tee_c)
                        .unwrap_or((spec.od * 1.05).max(25.0));
                    let m_branch = specs::tee_branch_m(dn, b_dn, spec.od);
                    let _ = routing::build_forged_tee_solid(
                        j_center,
                        j_run,
                        j_branch,
                        spec.od,
                        spec.id(),
                        spec.wt,
                        b_spec.od,
                        b_spec.id(),
                        b_spec.wt,
                        c_run,
                        m_branch,
                        &format!("{actual_body} TeeFitting"),
                        Some(&actual_body),
                    );
                }
                tee_joined = true;
            }

            // 2-2) 직선 이경 연결 배관 외경(OD2) 결합
            let mut reducer_joined = false;
            if let Some((ref r_path, r_dn, r_spec, _, _)) = reducer_info {
                let red_tmp = format!("{actual_body} RedPipeTmp");
                let red_out = run_cmd(
                    "solid.pipe",
                    r_path.solid_pipe_args(
                        r_spec.od,
                        "new",
                        None,
                        &format!("{actual_body} ReducerPipe DN{r_dn} Outer"),
                        Some(&red_tmp),
                    ),
                )?;
                let actual_red = red_out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&red_tmp)
                    .to_string();
                run_cmd(
                    "solid.combine",
                    json!({
                        "operation": "join",
                        "target": actual_body,
                        "tools": [actual_red],
                        "name": format!("{actual_body} ReducerPipeJoin")
                    }),
                )?;
                reducer_joined = true;
            }

            // 3) 본관 내경(ID) 관통 절삭
            let id = spec.id();
            let mut hollowed = false;
            if id > 0.1 {
                if let Some(ref plan) = assoc_plan {
                    let mut bore_bodies: Vec<String> = Vec::new();
                    let mut bore_ok = true;
                    for (r_idx, run) in plan.runs.iter().enumerate() {
                        let b_name = format!("{actual_body} BoreTool{}", r_idx + 1);
                        match run_cmd(
                            "solid.pipe",
                            json!({
                                "path_sketch": run.sketch_name,
                                "path": run.curves,
                                "diameter": id,
                                "operation": "new",
                                "body_name": b_name,
                                "name": format!("{actual_body} BoreF{}", r_idx + 1)
                            }),
                        ) {
                            Ok(bo) => {
                                let ab = bo
                                    .get("created_bodies")
                                    .and_then(|v| v.as_array())
                                    .and_then(|arr| arr.first())
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(&b_name)
                                    .to_string();
                                bore_bodies.push(ab);
                            }
                            Err(e) => {
                                bore_ok = false;
                                log::log(
                                    Level::Warn,
                                    &tr!(format!("연동 배관 내경 툴 생성 실패 (ID={id}): {e:?}"), format!("Associative pipe bore tool failed (ID={id}): {e:?}")),
                                );
                                break;
                            }
                        }
                    }
                    if bore_ok && !bore_bodies.is_empty() {
                        match run_cmd(
                            "solid.combine",
                            json!({
                                "operation": "cut",
                                "target": actual_body,
                                "tools": bore_bodies,
                                "name": format!("{actual_body} Bore")
                            }),
                        ) {
                            Ok(_) => hollowed = true,
                            Err(e) => {
                                log::log(
                                    Level::Warn,
                                    &tr!(format!("연동 배관 내경 절삭 실패 (ID={id}): {e:?}"), format!("Associative pipe bore cut failed (ID={id}): {e:?}")),
                                );
                            }
                        }
                    }
                    // 내부 연동 경로 스케치를 뷰포트에서 즉시 숨김 (기준 평면 0개 + 잔여 스케치 0개)
                    let sk_refs: Vec<&str> = plan.all_sketches.iter().map(|s| s.as_str()).collect();
                    hide_browser_items(&sk_refs);
                } else {
                    match run_cmd(
                        "solid.pipe",
                        main_path.solid_pipe_args(
                            id,
                            "cut",
                            Some(&[actual_body.as_str()]),
                            &format!("{actual_body} Bore"),
                            None,
                        ),
                    ) {
                        Ok(_) => {
                            hollowed = true;
                        }
                        Err(e) => {
                            log::log(
                                Level::Warn,
                                &tr!(format!("solid.pipe 본관 내경(ID={id}) 절삭 실패: {e:?}"), format!("solid.pipe main bore cut (ID={id}) failed: {e:?}")),
                            );
                        }
                    }
                }
            } else if let Some(ref plan) = assoc_plan {
                let sk_refs: Vec<&str> = plan.all_sketches.iter().map(|s| s.as_str()).collect();
                hide_browser_items(&sk_refs);
            }

            // 4) T 분기관 내경(ID) 관통 절삭 (new + combine cut으로 가이드 바디 안전 보호)
            if let Some((ref b_path, b_dn, b_spec)) = branch_info {
                let b_id = b_spec.id();
                if b_id > 0.1 {
                    let br_bore_tmp = format!("{actual_body} TeeBoreTmp");
                    match run_cmd(
                        "solid.pipe",
                        b_path.solid_pipe_args(
                            b_id,
                            "new",
                            None,
                            &format!("{actual_body} TeeBranch DN{b_dn} BoreTool"),
                            Some(&br_bore_tmp),
                        ),
                    ) {
                        Ok(bo) => {
                            let ab = bo
                                .get("created_bodies")
                                .and_then(|v| v.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|v| v.as_str())
                                .unwrap_or(&br_bore_tmp)
                                .to_string();
                            if let Err(e) = run_cmd(
                                "solid.combine",
                                json!({
                                    "operation": "cut",
                                    "target": actual_body,
                                    "tools": [ab],
                                    "name": format!("{actual_body} TeeBranch DN{b_dn} Bore")
                                }),
                            ) {
                                log::log(
                                    Level::Warn,
                                    &tr!(format!("solid.pipe 분기관 내경(ID={b_id}) 절삭 실패: {e:?}"), format!("solid.pipe branch bore cut (ID={b_id}) failed: {e:?}")),
                                );
                            }
                        }
                        Err(e) => {
                            log::log(
                                Level::Warn,
                                &tr!(format!("solid.pipe 분기관 내경 툴(ID={b_id}) 생성 실패: {e:?}"), format!("solid.pipe branch bore tool (ID={b_id}) failed: {e:?}")),
                            );
                        }
                    }
                }
            }

            // 4-2) 이경 연결 배관 내경(ID2) 관통 절삭 및 접합부 레듀샤(중간점/앞면/뒷면) 형성
            if let Some((ref r_path, r_dn, r_spec, red_h, ref pos_mode)) = reducer_info {
                let r_id = r_spec.id();
                if r_id > 0.1 {
                    let r_bore_tmp = format!("{actual_body} RedBoreTmp");
                    match run_cmd(
                        "solid.pipe",
                        r_path.solid_pipe_args(
                            r_id,
                            "new",
                            None,
                            &format!("{actual_body} ReducerPipe DN{r_dn} BoreTool"),
                            Some(&r_bore_tmp),
                        ),
                    ) {
                        Ok(bo) => {
                            let ab = bo
                                .get("created_bodies")
                                .and_then(|v| v.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|v| v.as_str())
                                .unwrap_or(&r_bore_tmp)
                                .to_string();
                            if let Err(e) = run_cmd(
                                "solid.combine",
                                json!({
                                    "operation": "cut",
                                    "target": actual_body,
                                    "tools": [ab],
                                    "name": format!("{actual_body} ReducerPipe DN{r_dn} Bore")
                                }),
                            ) {
                                log::log(
                                    Level::Warn,
                                    &tr!(format!("solid.pipe 이경 배관 내경(ID={r_id}) 절삭 실패: {e:?}"), format!("solid.pipe reducer pipe bore cut (ID={r_id}) failed: {e:?}")),
                                );
                            }
                        }
                        Err(e) => {
                            log::log(
                                Level::Warn,
                                &tr!(format!("solid.pipe 이경 배관 내경 툴(ID={r_id}) 생성 실패: {e:?}"), format!("solid.pipe reducer pipe bore tool (ID={r_id}) failed: {e:?}")),
                            );
                        }
                    }
                }

                if (spec.od - r_spec.od).abs() > 0.1 {
                    let (junc_anchor, end_inward) = main_path.end_anchor();
                    // end_inward는 배관 안쪽 방향이므로 본관 진행 방향(forward)은 -end_inward
                    attach_reducer_at_junction(
                        &junc_anchor,
                        -end_inward,
                        spec.od,
                        id,
                        r_spec.od,
                        r_id,
                        red_h,
                        pos_mode,
                        &actual_body,
                        &format!("{actual_body} Reducer DN{dn}xDN{r_dn}"),
                    )?;
                }
            }

            // 5) 끝단 플랜지 옵션 활성화 시 양단(+분기/이경 끝단) 플랜지 부착
            let add_flange = p.add_end_flange.unwrap_or(false);
            let sep = p.separate_bodies.unwrap_or(false);
            // 3축 연동 가이드 바디 배관에 끝단 플랜지가 켜져 있으면 자동으로 개별 컴포넌트 + 끝단면 강체 조인트로
            // 연결해 가이드 바디 크기 변경 시 파이프와 양쪽 플랜지가 모두 함께 이동하도록 보장!
            let use_sep_flanges = sep || (is_associative && add_flange && !lib_ctx.is_preview);
            let attach_rigid_end_joints = use_sep_flanges && !lib_ctx.is_preview && pipe_occ_id.is_some();
            let gap = p.gasket_gap.unwrap_or(0.0).max(0.0);
            let (side_start, side_end) = match p.end_flange_sides.as_deref() {
                Some("start") => (true, false),
                Some("end") => (false, true),
                Some("both") => (true, true),
                _ => (
                    p.start_flange_enabled.unwrap_or(true),
                    p.end_flange_enabled.unwrap_or(true),
                ),
            };
            // 닫힌 루프(close_loop)일 때는 시작/끝단 플랜지 충돌을 방지
            let use_start = add_flange && !close_loop && side_start;
            // 직선 이경 레듀샤가 본관 끝단에 붙으면 본관 끝단 플랜지는 자동 생략(레듀샤 끝단 플랜지 옵션 사용)
            let use_end = add_flange && !close_loop && !reducer_joined && side_end;

            let ins_t = p.insulation_thickness.unwrap_or(0.0).max(0.0);
            let line_no = p
                .line_number
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let fluid = FluidService::from_opt(p.fluid_service.as_deref());

            // 플랜지를 개별 컴포넌트/바디로 분리하는 경우 배관 컴포넌트를 먼저 닫고 형제 컴포넌트로 생성
            if use_sep_flanges {
                if lib_ctx.material.is_some() {
                    lib_ctx.apply_material_to_body(&actual_body)?;
                } else if let Some(fl) = fluid {
                    lib_ctx.apply_service_color_to_body(&actual_body, fl)?;
                }
                if let Some(cid) = pipe_comp_id {
                    library::attach_line_service_metadata(cid, line_no, fluid, ins_t);
                }
                lib_ctx.finish_parametric_component(pipe_comp_id);
            }

            let f_target = if use_sep_flanges { None } else { Some(actual_body.as_str()) };
            let mut start_flange_ok = false;
            let mut end_flange_ok = false;
            let mut branch_flange_ok = false;
            let mut reducer_flange_ok = false;
            let mut joints_created = 0usize;

            if use_start {
                let (_, start_ftype, start_facing, _) = resolve_end_flange_spec(std, dn, p, true)?;
                let (s_anchor, s_inward) = main_path.start_anchor();
                let (s_orig, s_norm) = resolve_anchor_frame(&s_anchor, &format!("{actual_body} Start"))?;
                let s_resolved = PathAnchor::OriginNormal {
                    origin: s_orig,
                    normal: s_norm,
                };
                let (_, flg_occ) = attach_flange_on_path_end_placed(
                    std,
                    dn,
                    p,
                    &start_ftype,
                    &start_facing,
                    &s_resolved,
                    s_inward,
                    s_inward * gap,
                    id,
                    f_target,
                    &format!("{actual_body} FlangeStart"),
                    !attach_rigid_end_joints,
                    lib_ctx,
                )?;
                if attach_rigid_end_joints {
                    if let (Some(p_occ), Some(f_occ)) = (pipe_occ_id, flg_occ) {
                        let fp = find_pipe_end_face_point(&actual_body, s_orig, Some(s_norm));
                        if create_rigid_joint_on_face(
                            p_occ,
                            f_occ,
                            fp,
                            s_orig,
                            s_norm,
                            &format!("{actual_body} StartFlangeRigid"),
                        ) {
                            joints_created += 1;
                        }
                    }
                }
                start_flange_ok = true;
            }

            if use_end {
                let (_, end_ftype, end_facing, _) = resolve_end_flange_spec(std, dn, p, false)?;
                let (e_anchor, e_inward) = main_path.end_anchor();
                let (e_orig, e_norm) = resolve_anchor_frame(&e_anchor, &format!("{actual_body} End"))?;
                let e_resolved = PathAnchor::OriginNormal {
                    origin: e_orig,
                    normal: e_norm,
                };
                let (_, flg_occ) = attach_flange_on_path_end_placed(
                    std,
                    dn,
                    p,
                    &end_ftype,
                    &end_facing,
                    &e_resolved,
                    e_inward,
                    e_inward * gap,
                    id,
                    f_target,
                    &format!("{actual_body} FlangeEnd"),
                    !attach_rigid_end_joints,
                    lib_ctx,
                )?;
                if attach_rigid_end_joints {
                    if let (Some(p_occ), Some(f_occ)) = (pipe_occ_id, flg_occ) {
                        let fp = find_pipe_end_face_point(&actual_body, e_orig, Some(e_norm));
                        if create_rigid_joint_on_face(
                            p_occ,
                            f_occ,
                            fp,
                            e_orig,
                            e_norm,
                            &format!("{actual_body} EndFlangeRigid"),
                        ) {
                            joints_created += 1;
                        }
                    }
                }
                end_flange_ok = true;
            }

            if add_flange && p.branch_end_flange.unwrap_or(false) {
                if let Some((ref b_path, b_dn, b_spec)) = branch_info {
                    let (_, end_ftype, end_facing, _) = resolve_end_flange_spec(std, b_dn, p, false)?;
                    let (b_anchor, b_inward) = b_path.end_anchor();
                    let (b_orig, b_norm) = resolve_anchor_frame(&b_anchor, &format!("{actual_body} BranchEnd"))?;
                    let b_resolved = PathAnchor::OriginNormal {
                        origin: b_orig,
                        normal: b_norm,
                    };
                    let (_, flg_occ) = attach_flange_on_path_end_placed(
                        std,
                        b_dn,
                        p,
                        &end_ftype,
                        &end_facing,
                        &b_resolved,
                        b_inward,
                        b_inward * gap,
                        b_spec.id(),
                        f_target,
                        &format!("{actual_body} FlangeBranch"),
                        !attach_rigid_end_joints,
                        lib_ctx,
                    )?;
                    if attach_rigid_end_joints {
                        if let (Some(p_occ), Some(f_occ)) = (pipe_occ_id, flg_occ) {
                            let fp = find_pipe_end_face_point(&actual_body, b_orig, Some(b_norm));
                            if create_rigid_joint_on_face(
                                p_occ,
                                f_occ,
                                fp,
                                b_orig,
                                b_norm,
                                &format!("{actual_body} BranchFlangeRigid"),
                            ) {
                                joints_created += 1;
                            }
                        }
                    }
                    branch_flange_ok = true;
                }
            }

            if add_flange && p.reducer_end_flange.unwrap_or(false) {
                if let Some((ref r_path, r_dn, r_spec, _, _)) = reducer_info {
                    let (_, end_ftype, end_facing, _) = resolve_end_flange_spec(std, r_dn, p, false)?;
                    let (r_anchor, r_inward) = r_path.end_anchor();
                    let (r_orig, r_norm) = resolve_anchor_frame(&r_anchor, &format!("{actual_body} RedEnd"))?;
                    let r_resolved = PathAnchor::OriginNormal {
                        origin: r_orig,
                        normal: r_norm,
                    };
                    let (_, flg_occ) = attach_flange_on_path_end_placed(
                        std,
                        r_dn,
                        p,
                        &end_ftype,
                        &end_facing,
                        &r_resolved,
                        r_inward,
                        r_inward * gap,
                        r_spec.id(),
                        f_target,
                        &format!("{actual_body} FlangeReducerEnd"),
                        !attach_rigid_end_joints,
                        lib_ctx,
                    )?;
                    if attach_rigid_end_joints {
                        if let (Some(p_occ), Some(f_occ)) = (pipe_occ_id, flg_occ) {
                            let fp = find_pipe_end_face_point(&actual_body, r_orig, Some(r_norm));
                            if create_rigid_joint_on_face(
                                p_occ,
                                f_occ,
                                fp,
                                r_orig,
                                r_norm,
                                &format!("{actual_body} ReducerFlangeRigid"),
                            ) {
                                joints_created += 1;
                            }
                        }
                    }
                    reducer_flange_ok = true;
                }
            }

            // 플랜지를 파이프와 결합(!use_sep_flanges)한 경우 결합 완료 후 배관 컴포넌트에 재질 적용 및 마무리
            if !use_sep_flanges {
                if lib_ctx.material.is_some() {
                    lib_ctx.apply_material_to_body(&actual_body)?;
                } else if let Some(fl) = fluid {
                    lib_ctx.apply_service_color_to_body(&actual_body, fl)?;
                }
                if let Some(cid) = pipe_comp_id {
                    library::attach_line_service_metadata(cid, line_no, fluid, ins_t);
                }
                lib_ctx.finish_parametric_component(pipe_comp_id);
            }

            // 라인 번호·유체 서비스·보온 사양을 도면 내 storage@0.1에 기록
            if line_no.is_some() || fluid.is_some() || ins_t >= 1.0 {
                library::save_design_storage_patch(
                    json!({
                        "last_line": {
                            "line_number": line_no.unwrap_or(""),
                            "fluid_service": fluid.map(|f| f.code()).unwrap_or("none"),
                            "dn": dn,
                            "insulation_mm": ins_t
                        }
                    }),
                    lib_ctx.is_preview,
                );
            }

            // 6) 반투명 배관 보온재 피복 (insulation_thickness >= 1mm, 형제 컴포넌트, 기준 평면 0개, 0.2mm 간극으로 간섭 오탐 방지)
            let mut insulation_body: Option<String> = None;
            if ins_t >= 1.0 {
                let ins_od = spec.od + 2.0 * ins_t;
                let ins_id = spec.od + 0.4;
                let ins_label = format!("Insulation {std_str} DN{dn} t{ins_t:.0}mm {}", main_path.short_ref_tag());
                let ins_pn = format!("INS-{std_str}-DN{dn}-T{ins_t:.0}");
                let ins_desc = format!(
                    "Pipe Insulation {std_str} DN{dn} t={ins_t:.0}mm (OD {ins_od:.1}mm, KS L 9102 / ASTM C547)"
                );
                let ins_comp = lib_ctx.begin_parametric_component_with_bom(
                    &ins_label,
                    &ins_pn,
                    &ins_desc,
                    "KS L 9102 / ASTM C547",
                    tr!("보온재", "Insulation"),
                    Some(MaterialPreset::Insulation.material_name()),
                    None,
                )?;
                let ins_plan = match &main_path {
                    ResolvedPath::Edges { body, edges } => {
                        build_associative_edge_sketches(body, edges, &ins_label, &edge_corner_radii, close_loop)
                    }
                    ResolvedPath::Sketch { .. } => None,
                };
                let actual_ins = if let Some(ref iplan) = ins_plan {
                    let first_r = &iplan.runs[0];
                    let io = run_cmd(
                        "solid.pipe",
                        json!({
                            "path_sketch": first_r.sketch_name,
                            "path": first_r.curves,
                            "diameter": ins_od,
                            "operation": "new",
                            "body_name": ins_label,
                            "name": format!("{ins_label} Outer")
                        }),
                    )?;
                    let base_ins = io
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&ins_label)
                        .to_string();
                    if iplan.runs.len() >= 2 {
                        let mut legs: Vec<String> = Vec::new();
                        for (ri, r) in iplan.runs.iter().enumerate().skip(1) {
                            let ln = format!("{base_ins} Leg{}", ri + 1);
                            if let Ok(lo) = run_cmd(
                                "solid.pipe",
                                json!({
                                    "path_sketch": r.sketch_name,
                                    "path": r.curves,
                                    "diameter": ins_od,
                                    "operation": "new",
                                    "body_name": ln,
                                    "name": format!("{base_ins} OuterF{}", ri + 1)
                                }),
                            ) {
                                let al = lo
                                    .get("created_bodies")
                                    .and_then(|v| v.as_array())
                                    .and_then(|a| a.first())
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(&ln)
                                    .to_string();
                                legs.push(al);
                            }
                        }
                        if !legs.is_empty() {
                            let _ = run_cmd(
                                "solid.combine",
                                json!({
                                    "operation": "join",
                                    "target": base_ins,
                                    "tools": legs,
                                    "name": format!("{base_ins} JoinLegs")
                                }),
                            );
                        }
                    }
                    let mut ibores: Vec<String> = Vec::new();
                    for (ri, r) in iplan.runs.iter().enumerate() {
                        let bn = format!("{base_ins} BoreTool{}", ri + 1);
                        if let Ok(bo) = run_cmd(
                            "solid.pipe",
                            json!({
                                "path_sketch": r.sketch_name,
                                "path": r.curves,
                                "diameter": ins_id,
                                "operation": "new",
                                "body_name": bn,
                                "name": format!("{base_ins} BoreF{}", ri + 1)
                            }),
                        ) {
                            let ab = bo
                                .get("created_bodies")
                                .and_then(|v| v.as_array())
                                .and_then(|a| a.first())
                                .and_then(|v| v.as_str())
                                .unwrap_or(&bn)
                                .to_string();
                            ibores.push(ab);
                        }
                    }
                    if !ibores.is_empty() {
                        let _ = run_cmd(
                            "solid.combine",
                            json!({
                                "operation": "cut",
                                "target": base_ins,
                                "tools": ibores,
                                "name": format!("{base_ins} Bore")
                            }),
                        );
                    }
                    let sk_refs: Vec<&str> = iplan.all_sketches.iter().map(|s| s.as_str()).collect();
                    hide_browser_items(&sk_refs);
                    base_ins
                } else {
                    let io = run_cmd(
                        "solid.pipe",
                        main_path.solid_pipe_args(
                            ins_od,
                            "new",
                            None,
                            &format!("{ins_label} Outer"),
                            Some(&ins_label),
                        ),
                    )?;
                    let base_ins = io
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&ins_label)
                        .to_string();
                    let _ = run_cmd(
                        "solid.pipe",
                        main_path.solid_pipe_args(
                            ins_id,
                            "cut",
                            Some(&[base_ins.as_str()]),
                            &format!("{base_ins} Bore"),
                            None,
                        ),
                    );
                    base_ins
                };
                lib_ctx.apply_preset_material_to_body(&actual_ins, MaterialPreset::Insulation)?;
                if let Some(cid) = ins_comp {
                    library::attach_line_service_metadata(cid, line_no, fluid, ins_t);
                }
                lib_ctx.finish_parametric_component(ins_comp);
                insulation_body = Some(actual_ins);
            }

            let path_info = main_path.summary_json();
            log::log(
                Level::Info,
                &tr!(
                    format!("경로 배관 라우팅 완료: {actual_body} (mode={}, associative={is_associative}, joints={joints_created}, path={path_info}, elbow_corners={elbow_applied_count}, tee={tee_joined}, reducer={reducer_joined}, insulation={ins_t:.0}mm, hollowed={hollowed}, flanges={start_flange_ok}/{end_flange_ok}/{branch_flange_ok}/{reducer_flange_ok})", main_path.mode_tag()),
                    format!("Route pipe completed: {actual_body} (mode={}, associative={is_associative}, joints={joints_created}, path={path_info}, elbow_corners={elbow_applied_count}, tee={tee_joined}, reducer={reducer_joined}, insulation={ins_t:.0}mm, hollowed={hollowed}, flanges={start_flange_ok}/{end_flange_ok}/{branch_flange_ok}/{reducer_flange_ok})", main_path.mode_tag())
                ),
            );
            let mut reply = json!({
                "status": "ok",
                "mode": main_path.mode_tag(),
                "associative": is_associative,
                "joints_created": joints_created,
                "body": actual_body,
                "path": path_info,
                "material": lib_ctx.material_name(),
                "elbow_corners": elbow_applied_count,
                "tee_branch": tee_joined,
                "reducer": reducer_joined,
                "od_mm": spec.od,
                "wt_mm": spec.wt,
                "id_mm": id,
                "hollowed": hollowed,
                "start_flange": start_flange_ok,
                "end_flange": end_flange_ok,
                "branch_flange": branch_flange_ok,
                "reducer_flange": reducer_flange_ok
            });
            if let Some(obj) = reply.as_object_mut() {
                if let Some(r_mm) = applied_elbow_radius_mm {
                    obj.insert("elbow_radius_mm".into(), json!(r_mm));
                }
                if ins_t >= 1.0 {
                    obj.insert("insulation_mm".into(), json!(ins_t));
                    if let Some(ib) = insulation_body {
                        obj.insert("insulation_body".into(), json!(ib));
                    }
                }
                if let Some(ln) = line_no {
                    obj.insert("line_number".into(), json!(ln));
                }
                if let Some(fl) = fluid {
                    obj.insert("fluid_service".into(), json!(fl.code()));
                }
            }
            return Ok(reply.to_string());
        }
    }

    if total_length <= 0.0 {
        let field = if mode == "sketch" {
            "sketch_length"
        } else {
            "pipe_length"
        };
        return Err(invalid_input(field, tr!("배관 전체 길이는 0보다 커야 합니다.", "Pipe total length must be greater than 0.")));
    }

    let add_flange = p.add_end_flange.unwrap_or(false);
    let (side_start, side_end) = match p.end_flange_sides.as_deref() {
        Some("start") => (true, false),
        Some("end") => (false, true),
        Some("both") => (true, true),
        _ => (
            p.start_flange_enabled.unwrap_or(true),
            p.end_flange_enabled.unwrap_or(true),
        ),
    };
    let use_start = add_flange && side_start;
    let use_end = add_flange && side_end;
    let start_offset = if use_start {
        p.start_flange_offset.unwrap_or(0.0)
    } else {
        0.0
    };
    let end_offset = if use_end {
        p.end_flange_offset.unwrap_or(0.0)
    } else {
        0.0
    };

    let mut start_span = 0.0;
    let mut start_ftype = String::new();
    let mut start_facing = String::new();
    let mut start_tf = 0.0;
    if use_start {
        let (fspec, ft, fc, sp) = resolve_end_flange_spec(std, dn, p, true)?;
        start_ftype = ft;
        start_facing = fc;
        start_span = sp;
        start_tf = fspec.tf;
    }

    let mut end_span = 0.0;
    let mut end_ftype = String::new();
    let mut end_facing = String::new();
    let mut end_tf = 0.0;
    if use_end {
        let (fspec, ft, fc, sp) = resolve_end_flange_spec(std, dn, p, false)?;
        end_ftype = ft;
        end_facing = fc;
        end_span = sp;
        end_tf = fspec.tf;
    }

    let z_s_anchor = 0.0 + start_offset;
    let z_e_anchor = total_length + end_offset;

    // 핵심 수정: 파이프 외경 몸체가 플랜지 판 안쪽으로 확실히 겹쳐지도록(overlap) 배치하여
    // 면 접촉(0-overlap)으로 인한 Boolean 분리 및 볼트홀 cut 실패를 방지!
    let z_pipe_start = if use_start {
        let overlap = (start_tf * 0.5).clamp(2.0, 6.0);
        (z_s_anchor + start_span - overlap).max(z_s_anchor + 2.0)
    } else {
        z_s_anchor
    };
    let z_pipe_end = if use_end {
        let overlap = (end_tf * 0.5).clamp(2.0, 6.0);
        (z_e_anchor - end_span + overlap).min(z_e_anchor - 2.0)
    } else {
        z_e_anchor
    };

    if z_pipe_end <= z_pipe_start + 1.0 {
        return Err(invalid_input(
            "pipe_length",
            tr!("배관 전체 길이가 양쪽 플랜지 두께 합보다 너무 짧습니다.", "Pipe total length is shorter than the combined thickness of the end flanges."),
        ));
    }
    let pipe_body_len = z_pipe_end - z_pipe_start;

    let label = format!("Pipe {std_str} DN{dn} SCH{} L{total_length}", spec.sch);
    let body = label.clone();

    log::log(
        Level::Info,
        &tr!(
            format!("파이프 생성: {label} (total_L={total_length}, z_pipe=[{z_pipe_start}..{z_pipe_end}], start={use_start}/{start_ftype}, end={use_end}/{end_ftype})"),
            format!("Created pipe: {label} (total_L={total_length}, z_pipe=[{z_pipe_start}..{z_pipe_end}], start={use_start}/{start_ftype}, end={use_end}/{end_ftype})")
        ),
    );

    let id = spec.id();
    if !use_start && !use_end {
        let cfg = format!("{std_str}_{}_DN{dn}", spec.sch);
        let params = json!({ "L": format!("{pipe_body_len:.2} mm") });
        if let Some(item) = lib_ctx.insert_or_copy_sc("pipes/pipe.sc", Some(&cfg), Some(&params), &label)? {
            return Ok(json!({
                "status": "ok",
                "source": "library",
                "body": item.name,
                "placement_mode": mode,
                "total_length_mm": total_length,
                "pipe_body_length_mm": pipe_body_len,
                "z_start_mm": z_pipe_start,
                "z_end_mm": z_pipe_end,
                "od_mm": spec.od,
                "wt_mm": spec.wt,
                "id_mm": id,
                "start_flange": false,
                "end_flange": false
            })
            .to_string());
        }
    }

    let comp_id = lib_ctx.begin_parametric_component(&label)?;

    run_cmd(
        "solid.cylinder",
        json!({
            "diameter": spec.od,
            "height": pipe_body_len,
            "base": [0.0, 0.0, z_pipe_start],
            "operation": "new",
            "name": format!("{label} Outer"),
            "body_name": body
        }),
    )?;

    // 파이프 내부 관통 절삭 (맹판 BL이 붙은 단부는 맹판 앞면을 뚫지 않도록 파이프 본체 구간만 절삭)
    if id > 0.1 {
        let bore_z0 = if use_start && start_ftype == "bl" {
            z_pipe_start
        } else {
            z_pipe_start - 1.0
        };
        let bore_z1 = if use_end && end_ftype == "bl" {
            z_pipe_end
        } else {
            z_pipe_end + 1.0
        };
        if bore_z1 > bore_z0 + 0.5 {
            run_cmd(
                "solid.cylinder",
                json!({
                    "diameter": id,
                    "height": bore_z1 - bore_z0,
                    "base": [0.0, 0.0, bore_z0],
                    "operation": "cut",
                    "targets": [body],
                    "name": format!("{label} Bore")
                }),
            )?;
        }
    }

    if use_start {
        attach_flange_at_z(
            std,
            dn,
            p,
            &start_ftype,
            &start_facing,
            z_s_anchor,
            1.0,
            id,
            &body,
            &format!("{label} FlangeStart"),
        )?;
    }

    if use_end {
        attach_flange_at_z(
            std,
            dn,
            p,
            &end_ftype,
            &end_facing,
            z_e_anchor,
            -1.0,
            id,
            &body,
            &format!("{label} FlangeEnd"),
        )?;
    }

    let ins_t = p.insulation_thickness.unwrap_or(0.0).max(0.0);
    let line_no = p
        .line_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let fluid = FluidService::from_opt(p.fluid_service.as_deref());

    if lib_ctx.material.is_some() {
        lib_ctx.apply_material_to_body(&body)?;
    } else if let Some(fl) = fluid {
        lib_ctx.apply_service_color_to_body(&body, fl)?;
    }
    if let Some(cid) = comp_id {
        library::attach_line_service_metadata(cid, line_no, fluid, ins_t);
    }
    lib_ctx.finish_parametric_component(comp_id);

    let mut insulation_body: Option<String> = None;
    if ins_t >= 1.0 && pipe_body_len > 2.0 {
        let ins_od = spec.od + 2.0 * ins_t;
        let ins_id = spec.od + 0.4;
        let ins_label = format!("Insulation {std_str} DN{dn} t{ins_t:.0}mm L{pipe_body_len:.0}");
        let ins_pn = format!("INS-{std_str}-DN{dn}-T{ins_t:.0}");
        let ins_desc = format!(
            "Pipe Insulation {std_str} DN{dn} t={ins_t:.0}mm L={pipe_body_len:.0}mm (OD {ins_od:.1}mm, KS L 9102 / ASTM C547)"
        );
        let ins_comp = lib_ctx.begin_parametric_component_with_bom(
            &ins_label,
            &ins_pn,
            &ins_desc,
            "KS L 9102 / ASTM C547",
            tr!("보온재", "Insulation"),
            Some(MaterialPreset::Insulation.material_name()),
            None,
        )?;
        let io = run_cmd(
            "solid.cylinder",
            json!({
                "diameter": ins_od,
                "height": pipe_body_len,
                "base": [0.0, 0.0, z_pipe_start],
                "operation": "new",
                "name": format!("{ins_label} Outer"),
                "body_name": ins_label
            }),
        )?;
        let actual_ins = io
            .get("created_bodies")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .unwrap_or(&ins_label)
            .to_string();
        run_cmd(
            "solid.cylinder",
            json!({
                "diameter": ins_id,
                "height": pipe_body_len + 2.0,
                "base": [0.0, 0.0, z_pipe_start - 1.0],
                "operation": "cut",
                "targets": [actual_ins],
                "name": format!("{ins_label} Bore")
            }),
        )?;
        lib_ctx.apply_preset_material_to_body(&actual_ins, MaterialPreset::Insulation)?;
        if let Some(cid) = ins_comp {
            library::attach_line_service_metadata(cid, line_no, fluid, ins_t);
        }
        lib_ctx.finish_parametric_component(ins_comp);
        insulation_body = Some(actual_ins);
    }

    let mut reply = json!({
        "status": "ok",
        "body": body,
        "material": lib_ctx.material_name(),
        "placement_mode": mode,
        "total_length_mm": total_length,
        "pipe_body_length_mm": pipe_body_len,
        "z_start_mm": z_pipe_start,
        "z_end_mm": z_pipe_end,
        "od_mm": spec.od,
        "wt_mm": spec.wt,
        "id_mm": id,
        "start_flange": use_start,
        "end_flange": use_end
    });
    if let Some(obj) = reply.as_object_mut() {
        if ins_t >= 1.0 {
            obj.insert("insulation_mm".into(), json!(ins_t));
            if let Some(ib) = insulation_body {
                obj.insert("insulation_body".into(), json!(ib));
            }
        }
        if let Some(ln) = line_no {
            obj.insert("line_number".into(), json!(ln));
        }
        if let Some(fl) = fluid {
            obj.insert("fluid_service".into(), json!(fl.code()));
        }
    }
    Ok(reply.to_string())
}

// ============================================================================
// 2. 배관 피팅 (90°/45° 엘보 · 동경 티 · 동심 리듀서)
// ============================================================================
fn make_fitting(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    let std = parse_standard(&p.standard)?;
    let dn = parse_dn("dn", &p.dn, "50")?;
    let (sch_field, sch) = resolve_schedule(std, p);
    let ftype = p.fitting_type.as_deref().unwrap_or("elbow90");

    let pipe = find_pipe(std, dn, sch).ok_or_else(|| {
        invalid_input(
            sch_field,
            tr!(format!("선택한 배관 규격({std:?} DN{dn} SCH {sch})이 존재하지 않습니다."), format!("Selected pipe spec ({std:?} DN{dn} SCH {sch}) does not exist.")),
        )
    })?;

    let fit = find_fitting(dn).ok_or_else(|| {
        invalid_input(
            "dn",
            tr!(format!("DN{dn} 구경은 표준 피팅(15A~600A) 테이블에 없습니다."), format!("DN{dn} is not in the standard fitting table (DN15-DN600).")),
        )
    })?;

    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
    let od = pipe.od;
    let id = pipe.id();

    match ftype {
        "elbow90" | "elbow45" => {
            let is_90 = ftype == "elbow90";
            let angle_deg: f64 = if is_90 { 90.0 } else { 45.0 };
            let rad_mode = p.elbow_radius.as_deref().unwrap_or("lr");

            let r_bend = match rad_mode {
                "sr" => {
                    if is_90 {
                        fit.sr_radius.ok_or_else(|| {
                            invalid_input(
                                "elbow_radius",
                                tr!(format!("DN{dn} 구경은 숏 엘보(1.0D) 규격이 없습니다. 롱 엘보(1.5D)를 선택하세요."), format!("Short Radius (1.0D) elbow is not available for DN{dn}. Select Long Radius (1.5D).")),
                            )
                        })?
                    } else {
                        fit.sr_radius.unwrap_or(fit.lr_radius * (2.0 / 3.0))
                    }
                }
                "custom" => {
                    let req_r = p.custom_elbow_radius.unwrap_or(fit.lr_radius);
                    let min_r = (od * 0.55).ceil();
                    if req_r < min_r {
                        return Err(invalid_input(
                            "custom_elbow_radius",
                            tr!(
                                format!("사용자 지정 엘보 반경 R({req_r:.1}mm)은 배관 외경 반지름보다 커야 합니다(DN{dn} 최소 R ≥ {min_r:.0}mm)."),
                                format!("Custom elbow radius R ({req_r:.1}mm) must exceed pipe outer radius (DN{dn} minimum R ≥ {min_r:.0}mm).")
                            ),
                        ));
                    }
                    req_r
                }
                _ => fit.lr_radius,
            };

            let rad_tag = match rad_mode {
                "sr" => "SR".to_string(),
                "custom" => format!("R{r_bend:.0}"),
                _ => "LR".to_string(),
            };
            let label = format!("Elbow{} {rad_tag} {std_str} DN{dn} SCH{}", angle_deg as u16, pipe.sch);
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("엘보 생성: {label} (R={r_bend}mm, OD={od}mm)"), format!("Created elbow: {label} (R={r_bend}mm, OD={od}mm)")));

            if rad_mode != "custom" && (is_90 || rad_mode == "lr") {
                let sc_rel = match (is_90, rad_mode) {
                    (true, "sr") => "fittings/elbow90_sr.sc",
                    (true, _) => "fittings/elbow90_lr.sc",
                    (false, _) => "fittings/elbow45_lr.sc",
                };
                let cfg = format!("{std_str}_{}_DN{dn}", pipe.sch);
                if let Some(item) = lib_ctx.insert_or_copy_sc(sc_rel, Some(&cfg), None, &label)? {
                    return Ok(json!({
                        "status": "ok",
                        "source": "library",
                        "body": item.name,
                        "bend_radius_mm": r_bend,
                        "angle_deg": angle_deg,
                        "od_mm": od,
                        "id_mm": id
                    })
                    .to_string());
                }
            }

            let comp_id = lib_ctx.begin_parametric_component(&label)?;

            run_cmd("sketch.create", json!({ "plane": "XY", "name": format!("{label} OuterSk") }))?;
            run_cmd("sketch.circle.center", json!({ "center": [r_bend, 0.0], "radius": od / 2.0 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.revolve",
                json!({
                    "axis": "Y",
                    "angle": format!("{angle_deg} deg"),
                    "operation": "new",
                    "body_name": body,
                    "name": format!("{label} Outer")
                }),
            )?;

            if id > 0.1 {
                run_cmd("sketch.create", json!({ "plane": "XY", "name": format!("{label} BoreSk") }))?;
                run_cmd("sketch.circle.center", json!({ "center": [r_bend, 0.0], "radius": id / 2.0 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.revolve",
                    json!({
                        "axis": "Y",
                        "angle": format!("{} deg", angle_deg + 1.0),
                        "angle2": "1 deg",
                        "operation": "cut",
                        "targets": [body],
                        "name": format!("{label} Bore")
                    }),
                )?;
            }

            lib_ctx.apply_material_to_body(&body)?;
            lib_ctx.finish_parametric_component(comp_id);
            Ok(json!({
                "status": "ok",
                "body": body,
                "material": lib_ctx.material_name(),
                "bend_radius_mm": r_bend,
                "angle_deg": angle_deg,
                "od_mm": od,
                "id_mm": id
            })
            .to_string())
        }

        "tee" => {
            let branch_dn = match p.branch_dn.as_deref() {
                None | Some("") | Some("same") => dn,
                Some(_) => parse_dn("branch_dn", &p.branch_dn, &dn.to_string())?,
            };
            let branch_pipe = find_pipe(std, branch_dn, sch).ok_or_else(|| {
                invalid_input(
                    "branch_dn",
                    tr!(format!("분기측 규격({std:?} DN{branch_dn} SCH {sch})이 데이터베이스에 없습니다."), format!("Branch pipe spec ({std:?} DN{branch_dn} SCH {sch}) not found.")),
                )
            })?;
            if branch_pipe.od > od + 0.5 {
                return Err(invalid_input(
                    "branch_dn",
                    tr!(format!("분기측 구경(DN{branch_dn})은 본관 구경(DN{dn})보다 클 수 없습니다."), format!("Branch size (DN{branch_dn}) cannot exceed run size (DN{dn}).")),
                ));
            }
            let c = fit.tee_c;
            let m = specs::tee_branch_m(dn, branch_dn, od);
            let is_equal = branch_dn == dn;
            let label = if is_equal {
                format!("Tee {std_str} DN{dn} SCH{}", pipe.sch)
            } else {
                format!("Tee {std_str} DN{dn}xDN{branch_dn} SCH{}", pipe.sch)
            };
            log::log(
                Level::Info,
                &tr!(
                    format!("규격 티 생성: {label} (C={c}mm, M={m}mm, OD={od}mm, BrOD={}mm)", branch_pipe.od),
                    format!("Created standard tee: {label} (C={c}mm, M={m}mm, OD={od}mm, BrOD={}mm)", branch_pipe.od)
                ),
            );

            if is_equal {
                let cfg = format!("{std_str}_{}_DN{dn}", pipe.sch);
                if let Some(item) = lib_ctx.insert_or_copy_sc("fittings/tee.sc", Some(&cfg), None, &label)? {
                    return Ok(json!({
                        "status": "ok",
                        "source": "library",
                        "body": item.name,
                        "center_to_end_mm": c,
                        "branch_center_to_end_mm": m,
                        "branch_dn": branch_dn,
                        "od_mm": od,
                        "id_mm": id
                    })
                    .to_string());
                }
            }

            let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };
            let pn = if is_equal {
                format!("FIT-TEE-{std_str}-DN{dn}-SCH{}", pipe.sch)
            } else {
                format!("FIT-RTEE-{std_str}-DN{dn}xDN{branch_dn}-SCH{}", pipe.sch)
            };
            let desc = if is_equal {
                format!("Equal Tee {std_str} DN{dn} SCH{} (2C={:.0}mm, {std_code})", pipe.sch, 2.0 * c)
            } else {
                format!("Reducing Tee {std_str} DN{dn}xDN{branch_dn} SCH{} (2C={:.0}mm, M={m:.0}mm, {std_code})", pipe.sch, 2.0 * c)
            };
            let comp_id = lib_ctx.begin_parametric_component_with_bom(
                &label,
                &pn,
                &desc,
                std_code,
                tr!("피팅", "Fitting"),
                None,
                None,
            )?;

            let actual = routing::build_forged_tee_solid(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
                od,
                id,
                pipe.wt,
                branch_pipe.od,
                branch_pipe.id(),
                branch_pipe.wt,
                c,
                m,
                &label,
                None,
            )?;

            lib_ctx.apply_material_to_body(&actual)?;
            lib_ctx.finish_parametric_component(comp_id);
            Ok(json!({
                "status": "ok",
                "body": actual,
                "material": lib_ctx.material_name(),
                "center_to_end_mm": c,
                "branch_center_to_end_mm": m,
                "branch_dn": branch_dn,
                "od_mm": od,
                "id_mm": id
            })
            .to_string())
        }

        "reducer_con" => {
            let dn2 = parse_dn("reducer_dn2", &p.reducer_dn2, "40")?;
            if dn2 >= dn {
                return Err(invalid_input(
                    "reducer_dn2",
                    tr!(format!("축소측 호칭경(DN{dn2})은 주배관 호칭경(DN{dn})보다 작아야 합니다."), format!("Small end size (DN{dn2}) must be smaller than main size (DN{dn}).")),
                ));
            }
            let pipe2 = find_pipe(std, dn2, sch).ok_or_else(|| {
                invalid_input(
                    "reducer_dn2",
                    tr!(format!("축소측 배관 규격({std:?} DN{dn2} SCH {sch})이 데이터베이스에 없습니다."), format!("Small end pipe spec ({std:?} DN{dn2} SCH {sch}) not found in database.")),
                )
            })?;

            let h_total = fit.red_h;
            let t_end = (h_total * 0.15).clamp(5.0, 25.0);
            let h_cone = (h_total - 2.0 * t_end).max(5.0);
            let od2 = pipe2.od;
            let id2 = pipe2.id();
            let red_kind = p.reducer_kind.as_deref().unwrap_or("concentric");
            let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };

            if red_kind == "eccentric_bop" || red_kind == "eccentric_top" {
                let is_bop = red_kind == "eccentric_bop";
                let flat_tag = if is_bop { "BOP" } else { "TOP" };
                let flat_dir = if is_bop { [0.0, -1.0, 0.0] } else { [0.0, 1.0, 0.0] };
                let label = format!("EccReducer {flat_tag} {std_str} DN{dn}xDN{dn2} SCH{}", pipe.sch);
                let pn = format!("ERED-{std_str}-DN{dn}xDN{dn2}-{flat_tag}-SCH{}", pipe.sch);
                let desc = format!("Eccentric Reducer ({flat_tag}) {std_str} DN{dn}xDN{dn2} SCH{} ({std_code})", pipe.sch);
                log::log(Level::Info, &tr!(format!("편심 리듀서 생성: {label} (H={h_total}mm)"), format!("Created eccentric reducer: {label} (H={h_total}mm)")));
                let comp_id = lib_ctx.begin_parametric_component_with_bom(
                    &label,
                    &pn,
                    &desc,
                    std_code,
                    tr!("피팅", "Fitting"),
                    None,
                    None,
                )?;
                let (actual, _) = routing::build_eccentric_reducer_solid(
                    [0.0, 0.0, 0.0],
                    [0.0, 0.0, 1.0],
                    flat_dir,
                    od,
                    id,
                    od2,
                    id2,
                    h_total,
                    &label,
                )?;
                lib_ctx.apply_material_to_body(&actual)?;
                lib_ctx.finish_parametric_component(comp_id);
                return Ok(json!({
                    "status": "ok",
                    "body": actual,
                    "reducer_kind": red_kind,
                    "material": lib_ctx.material_name(),
                    "height_mm": h_total,
                    "od1_mm": od,
                    "od2_mm": od2
                })
                .to_string());
            }

            let label = format!("Reducer {std_str} DN{dn}xDN{dn2} SCH{}", pipe.sch);
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("동심 리듀서 생성: {label} (H={h_total}mm)"), format!("Created concentric reducer: {label} (H={h_total}mm)")));

            let red_params = json!({
                "od1": format!("{od:.2} mm"),
                "id1": format!("{id:.2} mm"),
                "od2": format!("{od2:.2} mm"),
                "id2": format!("{id2:.2} mm"),
                "h_tot": format!("{h_total:.2} mm"),
                "t_end": format!("{t_end:.2} mm"),
            });
            if let Some(item) = lib_ctx.insert_or_copy_sc("fittings/reducer_con.sc", Some("Default"), Some(&red_params), &label)? {
                return Ok(json!({
                    "status": "ok",
                    "source": "library",
                    "body": item.name,
                    "height_mm": h_total,
                    "od1_mm": od,
                    "od2_mm": od2
                })
                .to_string());
            }

            let comp_id = lib_ctx.begin_parametric_component(&label)?;

            run_cmd(
                "solid.cylinder",
                json!({
                    "diameter": od,
                    "height": t_end,
                    "base": [0.0, 0.0, 0.0],
                    "operation": "new",
                    "body_name": body,
                    "name": format!("{label} LargeEnd")
                }),
            )?;
            run_cmd(
                "solid.cone",
                json!({
                    "radius": od / 2.0,
                    "top_radius": od2 / 2.0,
                    "height": h_cone,
                    "base": [0.0, 0.0, t_end],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} Taper")
                }),
            )?;
            run_cmd(
                "solid.cylinder",
                json!({
                    "diameter": od2,
                    "height": t_end,
                    "base": [0.0, 0.0, t_end + h_cone],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} SmallEnd")
                }),
            )?;

            if id > 0.1 && id2 > 0.1 {
                run_cmd(
                    "solid.cylinder",
                    json!({
                        "diameter": id,
                        "height": t_end + 2.0,
                        "base": [0.0, 0.0, -2.0],
                        "operation": "cut",
                        "targets": [body],
                        "name": format!("{label} LargeBore")
                    }),
                )?;
                run_cmd(
                    "solid.cone",
                    json!({
                        "radius": id / 2.0,
                        "top_radius": id2 / 2.0,
                        "height": h_cone,
                        "base": [0.0, 0.0, t_end],
                        "operation": "cut",
                        "targets": [body],
                        "name": format!("{label} TaperBore")
                    }),
                )?;
                run_cmd(
                    "solid.cylinder",
                    json!({
                        "diameter": id2,
                        "height": t_end + 2.0,
                        "base": [0.0, 0.0, t_end + h_cone],
                        "operation": "cut",
                        "targets": [body],
                        "name": format!("{label} SmallBore")
                    }),
                )?;
            }

            lib_ctx.apply_material_to_body(&body)?;
            lib_ctx.finish_parametric_component(comp_id);
            Ok(json!({
                "status": "ok",
                "body": body,
                "material": lib_ctx.material_name(),
                "height_mm": h_total,
                "od1_mm": od,
                "od2_mm": od2
            })
            .to_string())
        }

        other => Err(invalid_input("fitting_type", tr!(format!("알 수 없는 피팅 종류: {other}"), format!("Unknown fitting type: {other}")))),
    }
}

// ============================================================================
// 3. 표준 플랜지 (KS 10K/20K 및 ASME CL150~2500 자동 분기)
// ============================================================================
fn make_flange(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    let std = parse_standard(&p.standard)?;
    let dn = parse_dn("dn", &p.dn, "50")?;
    let (rating_field, rating) = match std {
        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
    };
    let (ftype_field, ftype) = match std {
        Standard::Ks => ("flange_type_ks", p.flange_type_ks.as_deref().unwrap_or("so")),
        Standard::Asme => ("flange_type_asme", p.flange_type_asme.as_deref().unwrap_or("wn")),
    };
    let facing = p.facing.as_deref().unwrap_or("rf");

    let spec = find_flange(std, rating, dn).ok_or_else(|| {
        invalid_input(
            rating_field,
            tr!(format!("선택한 플랜지 규격({std:?} {rating} DN{dn})은 지원되지 않습니다."), format!("Unsupported flange spec ({std:?} {rating} DN{dn}).")),
        )
    })?;

    match ftype {
        "so" => {
            if spec.y_so.is_none() || spec.bore_so.is_none() {
                return Err(invalid_input(
                    ftype_field,
                    tr!(format!("{} DN{dn} 규격은 Slip-On(SO) 형식이 존재하지 않습니다.", spec.rating), format!("Slip-On (SO) flange is not available for {} DN{dn}.", spec.rating)),
                ));
            }
        }
        "wn" => {
            if spec.y_wn.is_none() || spec.bore_wn.is_none() {
                return Err(invalid_input(
                    ftype_field,
                    tr!(format!("{} DN{dn} 규격은 Weld Neck(WN) 데이터가 없습니다.", spec.rating), format!("Weld Neck (WN) data is not available for {} DN{dn}.", spec.rating)),
                ));
            }
        }
        "bl" => {}
        other => return Err(invalid_input(ftype_field, tr!(format!("알 수 없는 형식: {other}"), format!("Unknown flange type: {other}")))),
    }

    let is_rf = facing == "rf";
    let rf_h = if is_rf { spec.rf_h } else { 0.0 };
    let (z_rf, z_back) = match std {
        Standard::Ks => (rf_h, spec.tf),
        Standard::Asme => (rf_h, rf_h + spec.tf),
    };

    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
    let label = format!(
        "Flange {std_str} {} DN{dn} {}-{}",
        spec.rating,
        ftype.to_uppercase(),
        facing.to_uppercase()
    );
    let body = label.clone();

    log::log(Level::Info, &tr!(format!("플랜지 생성: {label}"), format!("Created flange: {label}")));

    let mass_kg = match ftype {
        "wn" => spec.mass_wn_kg,
        "so" => spec.mass_so_kg,
        "bl" => spec.mass_bl_kg,
        _ => None,
    };

    let std_code = if std == Standard::Ks { "KS B 1503" } else { "ASME B16.5" };
    let flg_pn = format!(
        "FLG-{std_str}-{}-DN{dn}-{}-{}",
        spec.rating,
        ftype.to_uppercase(),
        facing.to_uppercase()
    );
    let flg_desc = format!(
        "Flange {std_str} {} DN{dn} {}-{} ({std_code})",
        spec.rating,
        ftype.to_uppercase(),
        facing.to_uppercase()
    );
    let bolt_spec = spec.bolt_spec_label();

    let rel = flange_sc_rel_path(std, spec.rating, ftype, facing);
    let cfg = format!("DN{dn}");
    let bom = BomOverride {
        part_number: &flg_pn,
        description: &flg_desc,
        standard: std_code,
        category: tr!("플랜지", "Flange"),
        bolt_spec: Some(&bolt_spec),
    };
    if let Some(item) = lib_ctx.insert_or_copy_sc_with_bom(&rel, Some(&cfg), None, &label, Some(&bom))? {
        return Ok(json!({
            "status": "ok",
            "source": "library",
            "body": item.name,
            "od_mm": spec.od,
            "pcd_mm": spec.pcd,
            "bolt_qty": spec.bolt_qty,
            "mass_kg": mass_kg
        })
        .to_string());
    }

    let comp_id = lib_ctx.begin_parametric_component_with_bom(
        &label,
        &flg_pn,
        &flg_desc,
        std_code,
        tr!("플랜지", "Flange"),
        None,
        Some(&bolt_spec),
    )?;

    run_cmd(
        "solid.cylinder",
        json!({
            "diameter": spec.od,
            "height": z_back - z_rf,
            "base": [0.0, 0.0, z_rf],
            "operation": "new",
            "name": format!("{label} Plate"),
            "body_name": body
        }),
    )?;

    if is_rf && rf_h > 0.0 {
        run_cmd(
            "solid.cylinder",
            json!({
                "diameter": spec.rf_od,
                "height": rf_h,
                "base": [0.0, 0.0, 0.0],
                "operation": "join",
                "targets": [body],
                "name": format!("{label} RF")
            }),
        )?;
    }

    let mut z_end = z_back;
    match ftype {
        "so" => {
            let y_so = spec.y_so.unwrap();
            z_end = match std {
                Standard::Ks => y_so.max(z_back),
                Standard::Asme => {
                    if spec.rating == "CL150" || spec.rating == "CL300" {
                        if is_rf { y_so } else { (y_so - spec.rf_h).max(z_back) }
                    } else {
                        z_rf + y_so
                    }
                }
            };
            if let Some(hub_x) = spec.hub_x {
                if z_end > z_back + 0.1 {
                    run_cmd(
                        "solid.cylinder",
                        json!({
                            "diameter": hub_x,
                            "height": z_end - z_back,
                            "base": [0.0, 0.0, z_back],
                            "operation": "join",
                            "targets": [body],
                            "name": format!("{label} Hub")
                        }),
                    )?;
                }
            }
        }
        "wn" => {
            let y_wn = spec.y_wn.unwrap();
            let hub_x = spec.hub_x.unwrap();
            let neck_ah = spec.neck_ah.unwrap();
            let hub_h = spec.hub_h.unwrap_or((y_wn - spec.tf) * 0.65);

            z_end = if spec.rating == "CL150" || spec.rating == "CL300" {
                if is_rf { y_wn } else { (y_wn - spec.rf_h).max(z_back) }
            } else {
                z_rf + y_wn
            };

            let z_taper = (z_back + hub_h).min(z_end - 1.0);
            if z_taper > z_back + 0.1 {
                run_cmd(
                    "solid.cone",
                    json!({
                        "radius": hub_x / 2.0,
                        "top_radius": neck_ah / 2.0,
                        "height": z_taper - z_back,
                        "base": [0.0, 0.0, z_back],
                        "operation": "join",
                        "targets": [body],
                        "name": format!("{label} Taper")
                    }),
                )?;
            }
            if z_end > z_taper + 0.1 {
                run_cmd(
                    "solid.cylinder",
                    json!({
                        "diameter": neck_ah,
                        "height": z_end - z_taper,
                        "base": [0.0, 0.0, z_taper],
                        "operation": "join",
                        "targets": [body],
                        "name": format!("{label} Neck")
                    }),
                )?;
            }
        }
        _ => {}
    }

    let bore_opt = match ftype {
        "so" => spec.bore_so,
        "wn" => spec.bore_wn,
        _ => None,
    };
    if let Some(bore) = bore_opt {
        run_cmd(
            "solid.cylinder",
            json!({
                "diameter": bore,
                "height": z_end + 4.0,
                "base": [0.0, 0.0, -2.0],
                "operation": "cut",
                "targets": [body],
                "name": format!("{label} Bore")
            }),
        )?;
    }

    cut_flange_bolt_holes_z(spec, -2.0, z_back + 4.0, &body, &label)?;
    lib_ctx.apply_material_to_body(&body)?;
    lib_ctx.finish_parametric_component(comp_id);

    Ok(json!({
        "status": "ok",
        "body": body,
        "material": lib_ctx.material_name(),
        "od_mm": spec.od,
        "pcd_mm": spec.pcd,
        "bolt_qty": spec.bolt_qty,
        "mass_kg": mass_kg
    })
    .to_string())
}

// ============================================================================
// 4. 표준 형강 (KS H형강 / KS ㄷ형강 / ㄱ형강 / IPE / 정사각관)
// ============================================================================
fn make_steel(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    // 스케치 직선 또는 3D 바디 직선 모서리가 선택된 경우 해당 경로들을 따라 형강 일괄 생성
    if let Some(sel) = p.steel_path_selection.as_ref().filter(|s| !s.is_empty()) {
        return routing::make_steel_along_paths(p, sel, lib_ctx);
    }

    let stype = p.steel_type.as_deref().unwrap_or("hbeam");
    let len = p.steel_length.unwrap_or(1000.0);
    if len <= 0.0 {
        return Err(invalid_input("steel_length", tr!("형강 길이는 0보다 커야 합니다.", "Steel section length must be greater than 0.")));
    }

    let (cfg_name, weight_kg_m, sc_label) = match stype {
        "hbeam" => {
            let name = p.hbeam_size.as_deref().unwrap_or("200x200x8x12");
            let spec = find_hbeam(name)
                .ok_or_else(|| invalid_input("hbeam_size", tr!(format!("미등록 KS H형강: {name}"), format!("Unregistered KS H-Beam size: {name}"))))?;
            (name.to_string(), spec.weight_kg_m, format!("H-{name} L{len}"))
        }
        "channel" => {
            let name = p.channel_size.as_deref().unwrap_or("150x75x6.5x10");
            let spec = find_channel(name)
                .ok_or_else(|| invalid_input("channel_size", tr!(format!("미등록 KS ㄷ형강: {name}"), format!("Unregistered KS Channel size: {name}"))))?;
            (name.to_string(), spec.weight_kg_m, format!("C-{name} L{len}"))
        }
        "angle" => {
            let name = p.angle_size.as_deref().unwrap_or("75x75x6");
            let spec = find_angle(name)
                .ok_or_else(|| invalid_input("angle_size", tr!(format!("미등록 KS ㄱ형강: {name}"), format!("Unregistered KS Angle size: {name}"))))?;
            (name.to_string(), spec.weight_kg_m, format!("L-{name} L{len}"))
        }
        "ipe" => {
            let name = p.ipe_size.as_deref().unwrap_or("IPE200");
            let spec = find_ipe(name)
                .ok_or_else(|| invalid_input("ipe_size", tr!(format!("미등록 IPE 형강: {name}"), format!("Unregistered IPE beam size: {name}"))))?;
            (name.to_string(), spec.weight_kg_m, format!("{name} L{len}"))
        }
        "shs" => {
            let name = p.shs_size.as_deref().unwrap_or("100x100x3.2");
            let spec = find_sq_tube(name)
                .ok_or_else(|| invalid_input("shs_size", tr!(format!("미등록 정사각관: {name}"), format!("Unregistered SHS size: {name}"))))?;
            (name.to_string(), spec.weight_kg_m, format!("SHS-{name} L{len}"))
        }
        other => {
            return Err(invalid_input("steel_type", tr!(format!("알 수 없는 형강 종류: {other}"), format!("Unknown steel section type: {other}"))));
        }
    };

    let sc_rel = format!("steel/{stype}.sc");
    let sc_params = json!({ "L": format!("{len:.2} mm") });
    if let Some(item) = lib_ctx.insert_or_copy_sc(&sc_rel, Some(&cfg_name), Some(&sc_params), &sc_label)? {
        log::log(Level::Info, &tr!(format!("라이브러리 형강 배치: {sc_label}"), format!("Placed library steel: {sc_label}")));
        return Ok(json!({
            "status": "ok",
            "source": "library",
            "body": item.name,
            "weight_kg_m": weight_kg_m,
            "weight_kg": weight_kg_m * (len / 1000.0)
        })
        .to_string());
    }

    let comp_id = lib_ctx.begin_parametric_component(&sc_label)?;
    let res = match stype {
        "hbeam" => {
            let name = p.hbeam_size.as_deref().unwrap_or("200x200x8x12");
            let spec = find_hbeam(name)
                .ok_or_else(|| invalid_input("hbeam_size", tr!(format!("미등록 KS H형강: {name}"), format!("Unregistered KS H-Beam size: {name}"))))?;
            let (h, b, t1, t2) = (spec.h, spec.b, spec.t1, spec.t2);
            let label = format!("H-{name} L{len}");
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("KS H형강 생성: {label}"), format!("Created KS H-Beam: {label}")));

            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": t2,
                    "height": len,
                    "center": [0.0, -h / 2.0 + t2 / 2.0, len / 2.0],
                    "operation": "new",
                    "name": format!("{label} BottomFlange"),
                    "body_name": body
                }),
            )?;
            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": t2,
                    "height": len,
                    "center": [0.0, h / 2.0 - t2 / 2.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} TopFlange")
                }),
            )?;
            run_cmd(
                "solid.box",
                json!({
                    "length": t1,
                    "width": (h - t2).max(1.0),
                    "height": len,
                    "center": [0.0, 0.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} Web")
                }),
            )?;
            lib_ctx.apply_material_to_body(&body)?;
            Ok(json!({ "status": "ok", "body": body, "material": lib_ctx.material_name(), "weight_kg_m": spec.weight_kg_m, "weight_kg": spec.weight_kg_m * (len / 1000.0) }).to_string())
        }

        "channel" => {
            let name = p.channel_size.as_deref().unwrap_or("150x75x6.5x10");
            let spec = find_channel(name)
                .ok_or_else(|| invalid_input("channel_size", tr!(format!("미등록 KS ㄷ형강: {name}"), format!("Unregistered KS Channel size: {name}"))))?;
            let (h, b, t1, t2) = (spec.h, spec.b, spec.t1, spec.t2);
            let label = format!("C-{name} L{len}");
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("KS ㄷ형강 생성: {label}"), format!("Created KS Channel: {label}")));

            // 웨브 (X: 0..t1, Y: -h/2..+h/2)
            run_cmd(
                "solid.box",
                json!({
                    "length": t1,
                    "width": h,
                    "height": len,
                    "center": [t1 / 2.0, 0.0, len / 2.0],
                    "operation": "new",
                    "name": format!("{label} Web"),
                    "body_name": body
                }),
            )?;
            // 하부 플랜지 (X: 0..b, Y: -h/2..-h/2+t2)
            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": t2,
                    "height": len,
                    "center": [b / 2.0, -h / 2.0 + t2 / 2.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} BottomFlange")
                }),
            )?;
            // 상부 플랜지 (X: 0..b, Y: h/2-t2..h/2)
            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": t2,
                    "height": len,
                    "center": [b / 2.0, h / 2.0 - t2 / 2.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} TopFlange")
                }),
            )?;
            lib_ctx.apply_material_to_body(&body)?;
            Ok(json!({ "status": "ok", "body": body, "material": lib_ctx.material_name(), "weight_kg_m": spec.weight_kg_m, "weight_kg": spec.weight_kg_m * (len / 1000.0) }).to_string())
        }

        "angle" => {
            let name = p.angle_size.as_deref().unwrap_or("50x50x5");
            let spec = find_angle(name)
                .ok_or_else(|| invalid_input("angle_size", tr!(format!("미등록 ㄱ형강: {name}"), format!("Unregistered Equal Angle size: {name}"))))?;
            let (a, t) = (spec.a, spec.t);
            let label = format!("L {name} L{len}");
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("ㄱ형강 생성: {label}"), format!("Created Equal Angle: {label}")));

            run_cmd(
                "solid.box",
                json!({
                    "length": a,
                    "width": t,
                    "height": len,
                    "center": [a / 2.0, t / 2.0, len / 2.0],
                    "operation": "new",
                    "name": format!("{label} Leg1"),
                    "body_name": body
                }),
            )?;
            run_cmd(
                "solid.box",
                json!({
                    "length": t,
                    "width": a,
                    "height": len,
                    "center": [t / 2.0, a / 2.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} Leg2")
                }),
            )?;
            lib_ctx.apply_material_to_body(&body)?;
            Ok(json!({ "status": "ok", "body": body, "material": lib_ctx.material_name(), "weight_kg_m": spec.weight_kg_m, "weight_kg": spec.weight_kg_m * (len / 1000.0) }).to_string())
        }

        "ipe" => {
            let name = p.ipe_size.as_deref().unwrap_or("IPE 100");
            let spec = find_ipe(name)
                .ok_or_else(|| invalid_input("ipe_size", tr!(format!("미등록 IPE 형강: {name}"), format!("Unregistered IPE size: {name}"))))?;
            let (h, b, tw, tf) = (spec.h, spec.b, spec.tw, spec.tf);
            let label = format!("{name} L{len}");
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("I형강 생성: {label}"), format!("Created IPE Section: {label}")));

            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": tf,
                    "height": len,
                    "center": [0.0, -h / 2.0 + tf / 2.0, len / 2.0],
                    "operation": "new",
                    "name": format!("{label} BottomFlange"),
                    "body_name": body
                }),
            )?;
            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": tf,
                    "height": len,
                    "center": [0.0, h / 2.0 - tf / 2.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} TopFlange")
                }),
            )?;
            run_cmd(
                "solid.box",
                json!({
                    "length": tw,
                    "width": (h - tf).max(1.0),
                    "height": len,
                    "center": [0.0, 0.0, len / 2.0],
                    "operation": "join",
                    "targets": [body],
                    "name": format!("{label} Web")
                }),
            )?;
            lib_ctx.apply_material_to_body(&body)?;
            Ok(json!({ "status": "ok", "body": body, "material": lib_ctx.material_name(), "weight_kg_m": spec.weight_kg_m, "weight_kg": spec.weight_kg_m * (len / 1000.0) }).to_string())
        }

        "shs" => {
            let name = p.shs_size.as_deref().unwrap_or("50x50x3.0");
            let spec = find_sq_tube(name)
                .ok_or_else(|| invalid_input("shs_size", tr!(format!("미등록 정사각관: {name}"), format!("Unregistered SHS size: {name}"))))?;
            let b = spec.b;
            let inner = (b - 2.0 * spec.t).max(0.2);
            let label = format!("SHS {name} L{len}");
            let body = label.clone();
            log::log(Level::Info, &tr!(format!("정사각관 생성: {label}"), format!("Created Square Tube (SHS): {label}")));

            run_cmd(
                "solid.box",
                json!({
                    "length": b,
                    "width": b,
                    "height": len,
                    "center": [0.0, 0.0, len / 2.0],
                    "operation": "new",
                    "name": format!("{label} Outer"),
                    "body_name": body
                }),
            )?;
            run_cmd(
                "solid.box",
                json!({
                    "length": inner,
                    "width": inner,
                    "height": len + 2.0,
                    "center": [0.0, 0.0, len / 2.0],
                    "operation": "cut",
                    "targets": [body],
                    "name": format!("{label} Inner")
                }),
            )?;
            lib_ctx.apply_material_to_body(&body)?;
            Ok(json!({ "status": "ok", "body": body, "material": lib_ctx.material_name(), "weight_kg_m": spec.weight_kg_m, "weight_kg": spec.weight_kg_m * (len / 1000.0) }).to_string())
        }

        other => Err(invalid_input("steel_type", tr!(format!("알 수 없는 형강 종류: {other}"), format!("Unknown steel section type: {other}")))),
    };
    lib_ctx.finish_parametric_component(comp_id);
    res
}

// ============================================================================
// 5. 솔리드웍스 스타일 전용 엔트리 (route_pipe / attach_flange / insert_valve)
// ============================================================================
fn route_pipe_entry(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    if p.path_selection.as_ref().map(|v| v.is_empty()).unwrap_or(true) {
        return Err(invalid_input(
            "path_selection",
            tr!(
                "뷰포트에서 배관을 생성할 스케치 선분 또는 3D 바디 모서리를 하나 이상 선택해 주세요.",
                "Please select at least one sketch curve or 3D body edge in the viewport."
            ),
        ));
    }
    make_pipe(p, lib_ctx)
}

/// 기존 파이프 직선 구간(`[seg_start, seg_end]`, 단위축 `axis_dir`) 내부에 절단 범위
/// `[cut_rel_min, cut_rel_max]`(`raw_center` 기준 상대 좌표)이 안전 여유(양 끝 3mm)를 유지하며
/// 들어갈 수 있는지 검사하고, 끝단·인접 엘보에 너무 가까운 경우 안전 구간 내 보정 이동량(`delta`)을 반환합니다.
/// 직선 구간 자체가 절단 폭 + 6mm보다 짧으면 `None`을 반환합니다.
pub(crate) fn clamp_mid_pipe_cut_delta(
    seg_start: [f64; 3],
    seg_end: [f64; 3],
    axis_dir: [f64; 3],
    raw_center: [f64; 3],
    cut_rel_min: f64,
    cut_rel_max: f64,
) -> Option<f64> {
    let seg_len = dist3(seg_start, seg_end);
    let cut_span = cut_rel_max - cut_rel_min;
    if seg_len <= cut_span + 6.0 {
        return None;
    }
    let t_raw = dot3(sub3(raw_center, seg_start), axis_dir);
    let t_min_safe = 3.0 - cut_rel_min;
    let t_max_safe = seg_len - 3.0 - cut_rel_max;
    if t_min_safe > t_max_safe {
        return None;
    }
    let t_clamped = t_raw.clamp(t_min_safe, t_max_safe);
    Some(t_clamped - t_raw)
}

/// 동일 바디가 앞선 절단으로 분할(`Body` / `Body (1)`)된 경우, `pt`를 포함하는 실제 분할 바디 이름을 찾습니다.
pub(crate) fn find_split_pipe_body_containing(base_body: &str, pt: [f64; 3]) -> Option<String> {
    let meas = run_cmd("inspect.measure", json!({})).ok()?;
    let bodies = meas.get("bodies")?.as_array()?;
    let mut best: Option<(f64, String)> = None;
    for b in bodies {
        let Some(name) = b.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        if name != base_body && !name.starts_with(&format!("{base_body} (")) {
            continue;
        }
        let Some(bbox) = b.get("bbox") else {
            continue;
        };
        let (Some(mn), Some(mx)) = (
            bbox.get("min").and_then(|v| v.as_array()),
            bbox.get("max").and_then(|v| v.as_array()),
        ) else {
            continue;
        };
        if mn.len() < 3 || mx.len() < 3 {
            continue;
        }
        let mut out_dist2 = 0.0_f64;
        for i in 0..3 {
            let lo = mn[i].as_f64().unwrap_or(0.0);
            let hi = mx[i].as_f64().unwrap_or(0.0);
            if pt[i] < lo {
                let d = lo - pt[i];
                out_dist2 += d * d;
            } else if pt[i] > hi {
                let d = pt[i] - hi;
                out_dist2 += d * d;
            }
        }
        if out_dist2 <= 25.0
            && best.as_ref().map(|(d, _)| out_dist2 < *d).unwrap_or(true)
        {
            best = Some((out_dist2, name.to_string()));
        }
    }
    best.map(|(_, n)| n)
}

fn attach_flange_entry(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    let sel = p
        .path_selection
        .as_ref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            invalid_input(
                "path_selection",
                tr!(
                    "플랜지를 부착할 파이프 끝단 면, 파이프 원통면, 3D 모서리 또는 스케치 선분을 뷰포트에서 선택해 주세요.",
                    "Please select a pipe end face, pipe cylinder face, 3D edge, or sketch curve in the viewport."
                ),
            )
        })?;

    let raw_has_face = sel.iter().any(|item| {
        item.as_object()
            .and_then(|o| o.get("type").or_else(|| o.get("kind")).and_then(|v| v.as_str()))
            == Some("face")
            || item.as_object().map(|o| o.contains_key("face")).unwrap_or(false)
    });
    let picked = resolve_pipe_targets(sel, "path_selection")?;

    let std = parse_standard(&p.standard)?;
    let fallback_dn = parse_dn("dn", &p.dn, "50")?;
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let (ftype_field, ftype) = match std {
        Standard::Ks => ("flange_type_ks", p.flange_type_ks.as_deref().unwrap_or("so")),
        Standard::Asme => ("flange_type_asme", p.flange_type_asme.as_deref().unwrap_or("wn")),
    };
    let facing = p.facing.as_deref().unwrap_or("rf");
    let (rating_field, rating) = match std {
        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
    };

    let pos = p.attach_position.as_deref().unwrap_or("auto");
    let user_off = p.flange_offset.unwrap_or(0.0);
    let flip = if p.flip_direction.unwrap_or(false) { -1.0 } else { 1.0 };
    let pair = p.pair_mating_flange.unwrap_or(false);
    let auto_pair_mid = p.auto_pair_mid_pipe.unwrap_or(true);
    let cut_pipe_enabled = p.cut_existing_pipe.unwrap_or(true);
    let include_gasket = p.include_gasket.unwrap_or(false);
    let gap = p.gasket_gap.unwrap_or(3.0).max(0.0);
    let req_joint_mode = match p
        .joint_mode
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("cylindrical") | Some("drag") => "cylindrical",
        Some("rigid") | Some("fixed") => "rigid",
        Some("none") | Some("off") => "none",
        _ => "auto",
    };
    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };

    struct MidPipeCutInfo {
        body: String,
        seg_start: [f64; 3],
        seg_end: [f64; 3],
        origin: [f64; 3],
        axis_dir: [f64; 3],
    }

    struct FlangeAttachTarget {
        anchor: PathAnchor,
        dir_sign: f64,
        tag: String,
        det_diam: Option<f64>,
        cut_info: Option<MidPipeCutInfo>,
        host_body: Option<String>,
        host_face_pt: Option<[f64; 3]>,
        is_pipe_end: bool,
    }

    let mut targets: Vec<FlangeAttachTarget> = Vec::new();
    let mut mode_tag = "edge_path";
    let mut first_rim_diam: Option<f64> = None;

    for (idx, t) in picked.into_iter().enumerate() {
        match t {
            PipePickTarget::PipeEnd {
                body,
                origin,
                outward_normal,
                detected_diameter_mm,
                face_point,
            } => {
                if first_rim_diam.is_none() {
                    first_rim_diam = detected_diameter_mm;
                }
                mode_tag = if raw_has_face { "pipe_end" } else { "edge_path" };
                let tag = if idx == 0 {
                    "End".to_string()
                } else {
                    format!("End{}", idx + 1)
                };
                targets.push(FlangeAttachTarget {
                    anchor: PathAnchor::OriginNormal {
                        origin,
                        normal: outward_normal,
                    },
                    dir_sign: -flip,
                    tag,
                    det_diam: detected_diameter_mm,
                    cut_info: None,
                    host_body: Some(body),
                    host_face_pt: face_point,
                    is_pipe_end: true,
                });
            }
            PipePickTarget::PipeCylinder {
                body,
                axis_dir,
                detected_diameter_mm,
                click_on_axis,
                seg_start,
                seg_end,
            } => {
                if first_rim_diam.is_none() {
                    first_rim_diam = Some(detected_diameter_mm);
                }
                mode_tag = if raw_has_face { "pipe_cylinder" } else { "edge_path" };
                let neg_axis = [-axis_dir[0], -axis_dir[1], -axis_dir[2]];
                let seg_len = dist3(seg_start, seg_end);
                let d_start = dist3(click_on_axis, seg_start);
                let d_end = dist3(click_on_axis, seg_end);
                let end_snap_tol = 15.0_f64.min(seg_len * 0.15);

                match pos {
                    "start" => targets.push(FlangeAttachTarget {
                        anchor: PathAnchor::OriginNormal {
                            origin: seg_start,
                            normal: neg_axis,
                        },
                        dir_sign: -flip,
                        tag: "Start".to_string(),
                        det_diam: Some(detected_diameter_mm),
                        cut_info: None,
                        host_body: Some(body),
                        host_face_pt: None,
                        is_pipe_end: true,
                    }),
                    "both" => {
                        targets.push(FlangeAttachTarget {
                            anchor: PathAnchor::OriginNormal {
                                origin: seg_start,
                                normal: neg_axis,
                            },
                            dir_sign: -flip,
                            tag: "Start".to_string(),
                            det_diam: Some(detected_diameter_mm),
                            cut_info: None,
                            host_body: Some(body.clone()),
                            host_face_pt: None,
                            is_pipe_end: true,
                        });
                        targets.push(FlangeAttachTarget {
                            anchor: PathAnchor::OriginNormal {
                                origin: seg_end,
                                normal: axis_dir,
                            },
                            dir_sign: -flip,
                            tag: "End".to_string(),
                            det_diam: Some(detected_diameter_mm),
                            cut_info: None,
                            host_body: Some(body),
                            host_face_pt: None,
                            is_pipe_end: true,
                        });
                    }
                    "mid" | "quarter_25" | "quarter_75" => {
                        let ratio = match pos {
                            "quarter_25" => 0.25,
                            "quarter_75" => 0.75,
                            _ => 0.5,
                        };
                        let tag_s = match pos {
                            "quarter_25" => "Q25",
                            "quarter_75" => "Q75",
                            _ => "Mid",
                        };
                        let pt = add3(seg_start, scale3(sub3(seg_end, seg_start), ratio));
                        targets.push(FlangeAttachTarget {
                            anchor: PathAnchor::OriginNormal {
                                origin: pt,
                                normal: axis_dir,
                            },
                            dir_sign: flip,
                            tag: tag_s.to_string(),
                            det_diam: Some(detected_diameter_mm),
                            cut_info: Some(MidPipeCutInfo {
                                body: body.clone(),
                                seg_start,
                                seg_end,
                                origin: pt,
                                axis_dir,
                            }),
                            host_body: Some(body),
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    "click" => targets.push(FlangeAttachTarget {
                        anchor: PathAnchor::OriginNormal {
                            origin: click_on_axis,
                            normal: axis_dir,
                        },
                        dir_sign: flip,
                        tag: "Click".to_string(),
                        det_diam: Some(detected_diameter_mm),
                        cut_info: Some(MidPipeCutInfo {
                            body: body.clone(),
                            seg_start,
                            seg_end,
                            origin: click_on_axis,
                            axis_dir,
                        }),
                        host_body: Some(body),
                        host_face_pt: None,
                        is_pipe_end: false,
                    }),
                    "custom_t" => {
                        let tratio = p.custom_t_ratio.unwrap_or(0.5).clamp(0.0, 1.0);
                        let pt = add3(seg_start, scale3(sub3(seg_end, seg_start), tratio));
                        targets.push(FlangeAttachTarget {
                            anchor: PathAnchor::OriginNormal {
                                origin: pt,
                                normal: axis_dir,
                            },
                            dir_sign: flip,
                            tag: "Custom".to_string(),
                            det_diam: Some(detected_diameter_mm),
                            cut_info: Some(MidPipeCutInfo {
                                body: body.clone(),
                                seg_start,
                                seg_end,
                                origin: pt,
                                axis_dir,
                            }),
                            host_body: Some(body),
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    "end" => {
                        // 명시적 "end": 클릭한 위치에서 더 가까운 파이프 끝단에 스냅
                        if d_start < d_end {
                            targets.push(FlangeAttachTarget {
                                anchor: PathAnchor::OriginNormal {
                                    origin: seg_start,
                                    normal: neg_axis,
                                },
                                dir_sign: -flip,
                                tag: "NearEnd".to_string(),
                                det_diam: Some(detected_diameter_mm),
                                cut_info: None,
                                host_body: Some(body),
                                host_face_pt: None,
                                is_pipe_end: true,
                            });
                        } else {
                            targets.push(FlangeAttachTarget {
                                anchor: PathAnchor::OriginNormal {
                                    origin: seg_end,
                                    normal: axis_dir,
                                },
                                dir_sign: -flip,
                                tag: "NearEnd".to_string(),
                                det_diam: Some(detected_diameter_mm),
                                cut_info: None,
                                host_body: Some(body),
                                host_face_pt: None,
                                is_pipe_end: true,
                            });
                        }
                    }
                    _ => {
                        // 기본값("auto"): 끝단 15mm 이내 클릭 시 해당 끝단에 스냅, 중간 클릭 시 클릭 지점에 중간 삽입 + 자동 절단
                        if d_start <= end_snap_tol {
                            targets.push(FlangeAttachTarget {
                                anchor: PathAnchor::OriginNormal {
                                    origin: seg_start,
                                    normal: neg_axis,
                                },
                                dir_sign: -flip,
                                tag: "NearEnd".to_string(),
                                det_diam: Some(detected_diameter_mm),
                                cut_info: None,
                                host_body: Some(body),
                                host_face_pt: None,
                                is_pipe_end: true,
                            });
                        } else if d_end <= end_snap_tol {
                            targets.push(FlangeAttachTarget {
                                anchor: PathAnchor::OriginNormal {
                                    origin: seg_end,
                                    normal: axis_dir,
                                },
                                dir_sign: -flip,
                                tag: "NearEnd".to_string(),
                                det_diam: Some(detected_diameter_mm),
                                cut_info: None,
                                host_body: Some(body),
                                host_face_pt: None,
                                is_pipe_end: true,
                            });
                        } else {
                            targets.push(FlangeAttachTarget {
                                anchor: PathAnchor::OriginNormal {
                                    origin: click_on_axis,
                                    normal: axis_dir,
                                },
                                dir_sign: flip,
                                tag: "MidPipe".to_string(),
                                det_diam: Some(detected_diameter_mm),
                                cut_info: Some(MidPipeCutInfo {
                                    body: body.clone(),
                                    seg_start,
                                    seg_end,
                                    origin: click_on_axis,
                                    axis_dir,
                                }),
                                host_body: Some(body),
                                host_face_pt: None,
                                is_pipe_end: false,
                            });
                        }
                    }
                }
            }
            PipePickTarget::Path(raw_path) => {
                let resolved = match raw_path {
                    ResolvedPath::Sketch { sketch, curves } => ResolvedPath::Sketch {
                        sketch,
                        curves: reorder_connected_curves(&curves),
                    },
                    other => other,
                };
                mode_tag = resolved.mode_tag();
                match pos {
                    "start" => {
                        let (a, inward) = resolved.start_anchor();
                        targets.push(FlangeAttachTarget {
                            anchor: a,
                            dir_sign: inward * flip,
                            tag: "Start".to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    "both" => {
                        let (sa, s_inward) = resolved.start_anchor();
                        let (ea, e_inward) = resolved.end_anchor();
                        targets.push(FlangeAttachTarget {
                            anchor: sa,
                            dir_sign: s_inward * flip,
                            tag: "Start".to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                        targets.push(FlangeAttachTarget {
                            anchor: ea,
                            dir_sign: e_inward * flip,
                            tag: "End".to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    "mid" => {
                        let (a, dir) = resolved.mid_anchor();
                        targets.push(FlangeAttachTarget {
                            anchor: a,
                            dir_sign: dir * flip,
                            tag: "Mid".to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    "quarter_25" | "quarter_75" => {
                        let ratio = if pos == "quarter_25" { 0.25 } else { 0.75 };
                        let (a, dir) = resolved.custom_anchor(ratio);
                        targets.push(FlangeAttachTarget {
                            anchor: a,
                            dir_sign: dir * flip,
                            tag: if pos == "quarter_25" { "Q25" } else { "Q75" }.to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    "custom_t" => {
                        let t_ratio = p.custom_t_ratio.unwrap_or(0.5).clamp(0.0, 1.0);
                        let (a, dir) = resolved.custom_anchor(t_ratio);
                        targets.push(FlangeAttachTarget {
                            anchor: a,
                            dir_sign: dir * flip,
                            tag: "Custom".to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                    _ => {
                        let (a, inward) = resolved.end_anchor();
                        targets.push(FlangeAttachTarget {
                            anchor: a,
                            dir_sign: inward * flip,
                            tag: "End".to_string(),
                            det_diam: None,
                            cut_info: None,
                            host_body: None,
                            host_face_pt: None,
                            is_pipe_end: false,
                        });
                    }
                }
            }
        }
    }

    let mut created_bodies: Vec<String> = Vec::new();
    let mut resolved_dns: Vec<u16> = Vec::new();
    let mut pipe_cut_done = false;
    let mut any_pair_created = false;
    let mut joints_created = 0usize;
    let mut last_joint_mode: &'static str = "none";
    let mut cut_bodies: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut used_doc_names = collect_existing_document_names();

    for (t_idx, FlangeAttachTarget {
        anchor,
        dir_sign,
        tag,
        det_diam,
        cut_info,
        host_body,
        host_face_pt,
        is_pipe_end,
    }) in targets.into_iter().enumerate()
    {
        let dn = if auto_dn {
            if let Some(d_mm) = det_diam {
                if let Some((auto_d, kind)) = detect_dn_from_diameter(std, d_mm) {
                    log::log(
                        Level::Info,
                        &tr!(
                            format!("파이프 {kind} Ø{d_mm:.1}mm 감지 → DN{auto_d} 플랜지 자동 적용"),
                            format!("Detected pipe {kind} Ø{d_mm:.1}mm → auto-selected DN{auto_d} flange")
                        ),
                    );
                    auto_d
                } else {
                    fallback_dn
                }
            } else {
                fallback_dn
            }
        } else {
            fallback_dn
        };
        resolved_dns.push(dn);

        let fspec = find_flange(std, rating, dn).ok_or_else(|| {
            invalid_input(
                rating_field,
                tr!(format!("선택한 플랜지 규격({std:?} {rating} DN{dn})은 지원되지 않습니다."), format!("Unsupported flange spec ({std:?} {rating} DN{dn}).")),
            )
        })?;
        if ftype == "so" && (fspec.y_so.is_none() || fspec.bore_so.is_none()) {
            return Err(invalid_input(
                ftype_field,
                tr!(format!("{rating} DN{dn} 규격은 Slip-On(SO) 형식이 존재하지 않습니다."), format!("Slip-On (SO) flange is not available for {rating} DN{dn}.")),
            ));
        }
        if ftype == "wn" && (fspec.y_wn.is_none() || fspec.bore_wn.is_none()) {
            return Err(invalid_input(
                ftype_field,
                tr!(format!("{rating} DN{dn} 규격은 Weld Neck(WN) 데이터가 없습니다."), format!("Weld Neck (WN) data is not available for {rating} DN{dn}.")),
            ));
        }
        let pspec_opt = find_pipe_default(std, dn);
        let pipe_id = pspec_opt.map(|ps| ps.id()).unwrap_or(dn as f64);
        let pipe_od = pspec_opt
            .map(|ps| ps.od)
            .unwrap_or_else(|| det_diam.unwrap_or(dn as f64 + 10.0));

        let is_rf = facing == "rf";
        let rf_h = if is_rf { fspec.rf_h } else { 0.0 };
        let z_rf = rf_h;
        let z_back = match std {
            Standard::Ks => fspec.tf.max(z_rf + 0.5),
            Standard::Asme => rf_h + fspec.tf,
        };
        let z_end = match ftype {
            "so" => fspec
                .y_so
                .map(|y_so| match std {
                    Standard::Ks => y_so.max(z_back),
                    Standard::Asme => {
                        if fspec.rating == "CL150" || fspec.rating == "CL300" {
                            if is_rf { y_so.max(z_back) } else { (y_so - fspec.rf_h).max(z_back) }
                        } else {
                            (z_rf + y_so).max(z_back)
                        }
                    }
                })
                .unwrap_or(z_back),
            "wn" => fspec
                .y_wn
                .map(|y_wn| {
                    if fspec.rating == "CL150" || fspec.rating == "CL300" {
                        if is_rf { y_wn.max(z_back) } else { (y_wn - fspec.rf_h).max(z_back) }
                    } else {
                        (z_rf + y_wn).max(z_back)
                    }
                })
                .unwrap_or(z_back),
            _ => z_back,
        };

        let unique_tag = if t_idx == 0 || tag.ends_with(&format!("{}", t_idx + 1)) {
            tag.clone()
        } else {
            format!("{tag}{}", t_idx + 1)
        };
        let raw_base_label = format!(
            "Flange {std_str} {rating} DN{dn} {}-{} [{unique_tag}]",
            ftype.to_uppercase(),
            facing.to_uppercase()
        );
        let base_label = allocate_unique_prefix(
            &raw_base_label,
            &["PipeCutSk", "PipeSpoolCut", "_RefPl", "_RefSk", "A", "B"],
            &mut used_doc_names,
        );
        let effective_pair = pair || (cut_info.is_some() && auto_pair_mid);
        if effective_pair {
            any_pair_created = true;
        }

        // 기존 파이프 원통면 중간에 플랜지를 삽입하는 경우 스풀 분할(자동 절단 + 끝단/엘보 간섭 방지 안전 클램핑) 수행
        let mut effective_user_off = user_off;
        let (mid_cut_rel_min, mid_cut_rel_max) = if effective_pair {
            let half_cut = match ftype {
                "so" => gap * 0.5 + rf_h,
                "wn" => gap * 0.5 + z_end,
                _ => gap * 0.5 + z_back,
            }
            .max(1.0);
            (-half_cut, half_cut)
        } else {
            let sgn = if dir_sign >= 0.0 { 1.0 } else { -1.0 };
            let z_min = -gap.max(2.0);
            let z_max = match ftype {
                "so" => rf_h.max(0.5),
                "wn" => z_end,
                _ => z_back,
            };
            let a = sgn * z_min;
            let b = sgn * z_max;
            (a.min(b), a.max(b))
        };
        if cut_pipe_enabled {
            if let Some(ref ci) = cut_info {
                let raw_anchor_pt = add3(ci.origin, scale3(ci.axis_dir, user_off));
                let (cut_rel_min, cut_rel_max) = (mid_cut_rel_min, mid_cut_rel_max);
                let cut_span = (cut_rel_max - cut_rel_min).max(2.0);
                let seg_len = dist3(ci.seg_start, ci.seg_end);

                if let Some(delta) = clamp_mid_pipe_cut_delta(
                    ci.seg_start,
                    ci.seg_end,
                    ci.axis_dir,
                    raw_anchor_pt,
                    cut_rel_min,
                    cut_rel_max,
                ) {
                    if delta.abs() > 0.1 {
                        effective_user_off += delta;
                        log::log(
                            Level::Info,
                            &tr!(
                                format!("파이프 끝단·엘보 간섭 방지를 위해 플랜지 중간 삽입 위치를 안전 구간으로 {delta:+.1}mm 자동 보정했습니다."),
                                format!("Clamped mid-pipe flange insertion by {delta:+.1}mm to keep clear of pipe ends/elbows.")
                            ),
                        );
                    }
                    let clamped_pt = add3(ci.origin, scale3(ci.axis_dir, effective_user_off));
                    let cut_center =
                        add3(clamped_pt, scale3(ci.axis_dir, (cut_rel_min + cut_rel_max) * 0.5));
                    let target_body_name = if cut_bodies.contains(&ci.body) {
                        find_split_pipe_body_containing(&ci.body, cut_center)
                            .unwrap_or_else(|| ci.body.clone())
                    } else {
                        ci.body.clone()
                    };
                    routing::cut_existing_pipe_at_frame(
                        &target_body_name,
                        cut_center,
                        ci.axis_dir,
                        cut_span,
                        pipe_od + 6.0,
                        &base_label,
                    )?;
                    cut_bodies.insert(ci.body.clone());
                    pipe_cut_done = true;
                } else {
                    log::log(
                        Level::Warn,
                        &tr!(
                            format!("선택한 파이프 구간 길이({seg_len:.1}mm)가 플랜지 절단 폭({cut_span:.1}mm)보다 짧아 자동 절단을 건너뜁니다."),
                            format!("Skipping auto-cut: pipe segment length ({seg_len:.1}mm) is shorter than flange cut span ({cut_span:.1}mm).")
                        ),
                    );
                }
            }
        }

        // 스케치/3D 모서리 앵커인 경우 1회만 월드 프레임을 해석해 맞댐쌍/가스켓에서 재사용(임시 평면 최소화)
        let (a_orig, a_norm) = resolve_anchor_frame(&anchor, &base_label)?;
        let resolved_anchor = PathAnchor::OriginNormal {
            origin: a_orig,
            normal: a_norm,
        };

        let eff_joint_mode: &'static str = if lib_ctx.is_preview {
            "none"
        } else {
            match req_joint_mode {
                "none" => "none",
                "rigid" => "rigid",
                "cylindrical" => "cylindrical",
                _ => {
                    if is_pipe_end {
                        "rigid"
                    } else if cut_info.is_some() {
                        "cylindrical"
                    } else {
                        "none"
                    }
                }
            }
        };
        let use_joint = eff_joint_mode != "none";
        last_joint_mode = eff_joint_mode;
        let mut group_occs: Vec<u64> = Vec::new();

        if effective_pair {
            let (b1, o1) = attach_flange_on_path_end_placed(
                std,
                dn,
                p,
                ftype,
                facing,
                &resolved_anchor,
                -dir_sign,
                effective_user_off - dir_sign * (gap / 2.0),
                pipe_id,
                None,
                &format!("{base_label} A"),
                !use_joint,
                lib_ctx,
            )?;
            let (b2, o2) = attach_flange_on_path_end_placed(
                std,
                dn,
                p,
                ftype,
                facing,
                &resolved_anchor,
                dir_sign,
                effective_user_off + dir_sign * (gap / 2.0),
                pipe_id,
                None,
                &format!("{base_label} B"),
                !use_joint,
                lib_ctx,
            )?;
            created_bodies.push(b1);
            created_bodies.push(b2);
            if let Some(id1) = o1 {
                group_occs.push(id1);
            }
            if let Some(id2) = o2 {
                group_occs.push(id2);
            }
            if include_gasket && gap >= 0.3 {
                if let Some((gb, go)) = routing::create_ring_gasket_placed(
                    std,
                    rating,
                    dn,
                    fspec,
                    pipe_id,
                    &resolved_anchor,
                    effective_user_off,
                    gap,
                    &unique_tag,
                    !use_joint,
                    lib_ctx,
                )? {
                    created_bodies.push(gb);
                    if let Some(gid) = go {
                        group_occs.push(gid);
                    }
                }
            }
        } else {
            let (b, o1) = attach_flange_on_path_end_placed(
                std,
                dn,
                p,
                ftype,
                facing,
                &resolved_anchor,
                dir_sign,
                effective_user_off,
                pipe_id,
                None,
                &base_label,
                !use_joint,
                lib_ctx,
            )?;
            created_bodies.push(b);
            if let Some(id1) = o1 {
                group_occs.push(id1);
            }
            if include_gasket && gap >= 0.3 {
                // 단일 플랜지 가스켓 면 바깥쪽(-dir_sign 방향)에 링 가스켓 부착
                if let Some((gb, go)) = routing::create_ring_gasket_placed(
                    std,
                    rating,
                    dn,
                    fspec,
                    pipe_id,
                    &resolved_anchor,
                    effective_user_off - dir_sign * (gap * 0.5),
                    gap,
                    &unique_tag,
                    !use_joint,
                    lib_ctx,
                )? {
                    created_bodies.push(gb);
                    if let Some(gid) = go {
                        group_occs.push(gid);
                    }
                }
            }
        }

        // SolidCraft v0.62+ 조인트 연동 (끝단 강체 추적 또는 중간 뷰포트 드래그+360° 회전 원통 조인트)
        if use_joint {
            if let Some(&primary_occ) = group_occs.first() {
                let host_occ = host_body
                    .as_deref()
                    .map(find_occurrence_for_body)
                    .unwrap_or(0);
                let placed_pt = add3(a_orig, scale3(a_norm, effective_user_off));
                let joint_ok = if eff_joint_mode == "cylindrical" {
                    let slide_limits = cut_info.as_ref().map(|ci| {
                        let seg_len = dist3(ci.seg_start, ci.seg_end);
                        let t_cur = dot3(sub3(placed_pt, ci.seg_start), ci.axis_dir);
                        let half_w = (mid_cut_rel_max - mid_cut_rel_min).abs() * 0.5;
                        let lo = -((t_cur - half_w).max(0.0));
                        let hi = ((seg_len - t_cur) - half_w).max(0.0);
                        (lo, hi)
                    });
                    create_cylindrical_joint_along_axis(
                        host_occ,
                        primary_occ,
                        placed_pt,
                        a_norm,
                        slide_limits,
                        &format!("{base_label} SlideSpin"),
                    )
                } else {
                    let fp = host_face_pt.or_else(|| {
                        host_body.as_deref().and_then(|hb| {
                            find_pipe_end_face_point(hb, a_orig, Some(a_norm))
                        })
                    });
                    create_rigid_joint_on_face(
                        host_occ,
                        primary_occ,
                        fp,
                        placed_pt,
                        a_norm,
                        &format!("{base_label} Rigid"),
                    )
                };
                if joint_ok {
                    joints_created += 1;
                    if group_occs.len() >= 2 {
                        let _ = create_rigid_group(&group_occs);
                    }
                }
            }
        }
    }

    log::log(
        Level::Info,
        &tr!(
            format!("경로 플랜지 부착 완료: {:?} (mode={mode_tag}, joint={last_joint_mode}/{joints_created}, dns={resolved_dns:?}, pair={any_pair_created}, pipe_cut={pipe_cut_done}, gasket={include_gasket})", created_bodies),
            format!("Attached flange(s): {:?} (mode={mode_tag}, joint={last_joint_mode}/{joints_created}, dns={resolved_dns:?}, pair={any_pair_created}, pipe_cut={pipe_cut_done}, gasket={include_gasket})", created_bodies)
        ),
    );
    Ok(json!({
        "status": "ok",
        "entry": "attach-flange",
        "mode": mode_tag,
        "joint_mode": last_joint_mode,
        "joints_created": joints_created,
        "detected_dns": resolved_dns,
        "circular_rim_diameter_mm": first_rim_diam,
        "material": lib_ctx.material_name(),
        "bodies": created_bodies,
        "pair_mating": any_pair_created,
        "pipe_cut": pipe_cut_done,
        "include_gasket": include_gasket,
        "gasket_gap_mm": gap
    })
    .to_string())
}

fn insert_valve_entry(p: &UnifiedParams, lib_ctx: &mut PipingLibraryContext) -> Result<String, PluginError> {
    let sel = p
        .path_selection
        .as_ref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            invalid_input(
                "path_selection",
                tr!(
                    "밸브를 삽입할 기존 파이프 원통면, 파이프 끝단 면/원형 모서리, 3D 모서리 또는 스케치 선분을 뷰포트에서 선택해 주세요.",
                    "Please select an existing pipe cylinder face, pipe end face/rim, 3D edge, or sketch curve in the viewport."
                ),
            )
        })?;

    let raw_has_face = sel.iter().any(|item| {
        item.as_object()
            .and_then(|o| o.get("type").or_else(|| o.get("kind")).and_then(|v| v.as_str()))
            == Some("face")
            || item.as_object().map(|o| o.contains_key("face")).unwrap_or(false)
    });
    let picked = resolve_pipe_targets(sel, "path_selection")?;
    if picked.is_empty() {
        return Err(invalid_input(
            "path_selection",
            tr!("유효한 밸브 삽입 대상을 찾지 못했습니다.", "No valid target found for valve insertion."),
        ));
    }

    let std = parse_standard(&p.standard)?;
    let fallback_dn = parse_dn("dn", &p.dn, "50")?;
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let vtype = p.valve_type.as_deref().unwrap_or("gate");
    let (rating_field, rating) = match std {
        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
    };
    let pos = p.valve_position.as_deref().unwrap_or("auto");
    let gap = p.gasket_gap.unwrap_or(2.0).max(0.0);
    let stem_angle_deg = p.stem_angle_deg.unwrap_or(0.0);
    let include_gasket = p.include_gasket.unwrap_or(false);
    let req_joint_mode = match p
        .joint_mode
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("cylindrical") | Some("drag") => "cylindrical",
        Some("rigid") | Some("fixed") => "rigid",
        Some("none") | Some("off") => "none",
        _ => "auto",
    };
    let mating_mode: &'static str = match p
        .mating_flange_type
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("none") | Some("off") => "none",
        Some("so") => "so",
        Some("wn") => "wn",
        Some("auto") => "auto",
        _ => {
            if p.include_mating_flanges.unwrap_or(true) {
                "auto"
            } else {
                "none"
            }
        }
    };
    let should_cut: bool = match p
        .pipe_cut_mode
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("none") | Some("off") => false,
        Some("auto") | Some("cut") => true,
        _ => p.cut_existing_pipe.unwrap_or(true),
    };
    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
    let std_code = if std == Standard::Ks { "KS B 2350" } else { "ASME B16.10" };

    struct ValveCutInfo {
        body: String,
        seg_start: [f64; 3],
        seg_end: [f64; 3],
        axis_dir: [f64; 3],
    }

    struct ValveAnchorPick {
        anchor: PathAnchor,
        mode_tag: &'static str,
        is_rim: bool,
        detected_diam: Option<f64>,
        cut_pipe_info: Option<ValveCutInfo>,
        host_body: Option<String>,
        host_face_pt: Option<[f64; 3]>,
    }

    let total_picks = picked.len();
    let mut picks: Vec<ValveAnchorPick> = Vec::with_capacity(total_picks);
    for target in picked {
        let pick = match target {
            PipePickTarget::PipeEnd {
                body,
                origin,
                outward_normal,
                detected_diameter_mm,
                face_point,
            } => ValveAnchorPick {
                anchor: PathAnchor::OriginNormal {
                    origin,
                    normal: outward_normal,
                },
                mode_tag: if raw_has_face { "pipe_end" } else { "edge_path" },
                is_rim: true,
                detected_diam: detected_diameter_mm,
                cut_pipe_info: None,
                host_body: Some(body),
                host_face_pt: face_point,
            },
            PipePickTarget::PipeCylinder {
                body,
                axis_dir,
                detected_diameter_mm,
                click_on_axis,
                seg_start,
                seg_end,
            } => {
                let origin = match pos {
                    "start" => seg_start,
                    "end" => seg_end,
                    "mid" => scale3(add3(seg_start, seg_end), 0.5),
                    "quarter_25" => add3(seg_start, scale3(sub3(seg_end, seg_start), 0.25)),
                    "quarter_75" => add3(seg_start, scale3(sub3(seg_end, seg_start), 0.75)),
                    "custom_t" => {
                        let tratio = p.custom_t_ratio.unwrap_or(0.5).clamp(0.0, 1.0);
                        add3(seg_start, scale3(sub3(seg_end, seg_start), tratio))
                    }
                    // "auto" 또는 "click": 기존 파이프 원통면 클릭 지점에 바로 삽입!
                    _ => click_on_axis,
                };
                ValveAnchorPick {
                    anchor: PathAnchor::OriginNormal {
                        origin,
                        normal: axis_dir,
                    },
                    mode_tag: if raw_has_face { "pipe_cylinder" } else { "edge_path" },
                    is_rim: false,
                    detected_diam: Some(detected_diameter_mm),
                    cut_pipe_info: Some(ValveCutInfo {
                        body: body.clone(),
                        seg_start,
                        seg_end,
                        axis_dir,
                    }),
                    host_body: Some(body),
                    host_face_pt: None,
                }
            }
            PipePickTarget::Path(raw_path) => {
                let resolved = match raw_path {
                    ResolvedPath::Sketch { sketch, curves } => ResolvedPath::Sketch {
                        sketch,
                        curves: reorder_connected_curves(&curves),
                    },
                    other => other,
                };
                let mt = resolved.mode_tag();
                let a = match pos {
                    "start" => resolved.start_anchor().0,
                    "end" => resolved.end_anchor().0,
                    "quarter_25" => resolved.custom_anchor(0.25).0,
                    "quarter_75" => resolved.custom_anchor(0.75).0,
                    "custom_t" => resolved.custom_anchor(p.custom_t_ratio.unwrap_or(0.5)).0,
                    _ => resolved.mid_anchor().0,
                };
                ValveAnchorPick {
                    anchor: a,
                    mode_tag: mt,
                    is_rim: false,
                    detected_diam: None,
                    cut_pipe_info: None,
                    host_body: None,
                    host_face_pt: None,
                }
            }
        };
        picks.push(pick);
    }

    // 90° 배수 회전각일 때만 볼트홀 위상이 100% 유지되므로 v0.5.0 조작부 포함 .sc 밸브 사용 가능
    let is_90_mult = {
        let r = stem_angle_deg.rem_euclid(90.0);
        r < 0.05 || (90.0 - r) < 0.05
    };
    let allow_valve_sc = lib_ctx.library_has_valve_operators() && is_90_mult;

    let mut created: Vec<String> = Vec::new();
    let mut resolved_dns: Vec<u16> = Vec::new();
    let mut any_pipe_cut = false;
    let mut joints_created = 0usize;
    let mut last_joint_mode: &'static str = "none";
    let mut primary_mode_tag = "edge_path";
    let mut first_ftf = 0.0_f64;
    let mut first_mating_ft: &'static str = "none";
    let mut cut_bodies: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut used_doc_names = collect_existing_document_names();

    for (v_idx, ValveAnchorPick {
        anchor,
        mode_tag,
        is_rim,
        detected_diam,
        cut_pipe_info,
        host_body,
        host_face_pt,
    }) in picks.into_iter().enumerate()
    {
        if v_idx == 0 {
            primary_mode_tag = mode_tag;
        }
        let dn = if auto_dn {
            if let Some(d_mm) = detected_diam {
                if let Some((auto_d, kind)) = detect_dn_from_diameter(std, d_mm) {
                    log::log(
                        Level::Info,
                        &tr!(
                            format!("파이프 {kind} Ø{d_mm:.1}mm 감지 → DN{auto_d} 밸브 자동 적용"),
                            format!("Detected pipe {kind} Ø{d_mm:.1}mm → auto-selected DN{auto_d} valve")
                        ),
                    );
                    auto_d
                } else {
                    fallback_dn
                }
            } else {
                fallback_dn
            }
        } else {
            fallback_dn
        };
        resolved_dns.push(dn);

        let vspec = find_valve(dn).ok_or_else(|| {
            invalid_input("dn", tr!(format!("DN{dn} 규격의 밸브 면간거리 데이터가 없습니다."), format!("Valve face-to-face dimension not available for DN{dn}.")))
        })?;
        let fspec = find_flange(std, rating, dn).ok_or_else(|| {
            invalid_input(
                rating_field,
                tr!(format!("선택한 밸브 플랜지 규격({std:?} {rating} DN{dn})은 지원되지 않습니다."), format!("Unsupported valve flange spec ({std:?} {rating} DN{dn}).")),
            )
        })?;
        let pspec = find_pipe_default(std, dn).ok_or_else(|| {
            invalid_input("dn", tr!(format!("DN{dn} 배관 치수 데이터가 없습니다."), format!("Pipe dimension data not available for DN{dn}.")))
        })?;

        let ftf = match vtype {
            "ball" => vspec.l_ball,
            "globe" => vspec.l_globe,
            "check" => vspec.l_check,
            "butterfly" => vspec.l_butterfly,
            _ => vspec.l_gate,
        };
        if v_idx == 0 {
            first_ftf = ftf;
        }
        let half_l = ftf / 2.0;

        // 상대(파이프측) 플랜지 형식 확정: auto(SO 우선→WN→BL) / so / wn / none
        let effective_mating_ft: Option<&'static str> = match mating_mode {
            "none" => None,
            "so" => {
                if fspec.y_so.is_some() && fspec.bore_so.is_some() {
                    Some("so")
                } else {
                    return Err(invalid_input(
                        "mating_flange_type",
                        tr!(
                            format!("{rating} DN{dn} 규격은 Slip-On(SO) 상대 플랜지가 존재하지 않습니다. '자동' 또는 'Weld-Neck(WN)'을 선택해 주세요."),
                            format!("Slip-On (SO) mating flange is not available for {rating} DN{dn}. Select 'Auto' or 'Weld-Neck (WN)'.")
                        ),
                    ));
                }
            }
            "wn" => {
                if fspec.y_wn.is_some() && fspec.bore_wn.is_some() {
                    Some("wn")
                } else {
                    return Err(invalid_input(
                        "mating_flange_type",
                        tr!(
                            format!("{rating} DN{dn} 규격은 Weld-Neck(WN) 상대 플랜지 데이터가 없습니다. '자동' 또는 'Slip-On(SO)'을 선택해 주세요."),
                            format!("Weld-Neck (WN) mating flange is not available for {rating} DN{dn}. Select 'Auto' or 'Slip-On (SO)'.")
                        ),
                    ));
                }
            }
            _ => {
                if fspec.y_so.is_some() && fspec.bore_so.is_some() {
                    Some("so")
                } else if fspec.y_wn.is_some() && fspec.bore_wn.is_some() {
                    Some("wn")
                } else {
                    Some("bl")
                }
            }
        };
        if v_idx == 0 {
            first_mating_ft = effective_mating_ft.unwrap_or("none");
        }

        // WN 상대 플랜지 선택 시 가스켓 면(z=0)에서 맞대기 용접 베벨 끝단까지의 전체 길이 산출
        let wn_z_end = if effective_mating_ft == Some("wn") {
            let rf_h = fspec.rf_h;
            let z_back = match std {
                Standard::Ks => fspec.tf.max(rf_h + 0.5),
                Standard::Asme => rf_h + fspec.tf,
            };
            fspec
                .y_wn
                .map(|y_wn| {
                    if fspec.rating == "CL150" || fspec.rating == "CL300" {
                        y_wn.max(z_back)
                    } else {
                        (rf_h + y_wn).max(z_back)
                    }
                })
                .unwrap_or(z_back)
        } else {
            0.0
        };

        // 파이프 끝단 면/림을 선택한 경우:
        // - SO: 파이프가 SO 내부로 삽입되므로 입구 플랜지 가스켓면(z=0) 기준 half_l + gap
        // - WN: 파이프 끝단에 WN 베벨이 맞대기 용접되므로 wn_z_end + gap + half_l
        // - None: 밸브 입구 플랜지가 파이프 끝단에 맞닿도록 half_l
        let rim_auto_off = if is_rim {
            match effective_mating_ft {
                Some("wn") => wn_z_end + gap + half_l,
                Some(_) => half_l + gap,
                None => half_l,
            }
        } else {
            0.0
        };
        let mut v_off = p.valve_offset.unwrap_or(0.0) + rim_auto_off;
        let v_base_name = format!("Valve {} {std_str} {rating} DN{dn}", vtype.to_uppercase());
        let raw_v_label = if total_picks == 1 {
            v_base_name.clone()
        } else {
            format!("{v_base_name} #{}", v_idx + 1)
        };
        let v_label = allocate_unique_prefix(
            &raw_v_label,
            &[
                "PipeCutSk",
                "PipeSpoolCut",
                "_RefPl",
                "_RefSk",
                "MatingFlangeIn",
                "MatingFlangeOut",
            ],
            &mut used_doc_names,
        );

        // 밸브 기준 프레임 1회 해석 (OriginNormal은 기준 평면 미생성, 스케치/모서리 임시 평면은 즉시 숨김)
        let (a_orig, a_norm) = resolve_anchor_frame(&anchor, &v_label)?;
        let resolved_anchor = PathAnchor::OriginNormal {
            origin: a_orig,
            normal: a_norm,
        };
        let pipe_od = pspec.od;
        let pipe_id = pspec.id();

        // 기존 파이프 원통면을 클릭해 밸브를 삽입하는 경우 밸브(+가스켓/WN 목 길이) 폭만큼 안전 클램핑 후 자동 절단
        let valve_cut_span = match effective_mating_ft {
            Some("wn") => ftf + 2.0 * (gap + wn_z_end),
            Some(_) => ftf + 2.0 * gap,
            None => ftf,
        };
        let valve_half_cut = valve_cut_span * 0.5;
        if should_cut {
            if let Some(ref ci) = cut_pipe_info {
                let cut_span = valve_cut_span;
                let half_cut = valve_half_cut;
                let raw_center = add3(a_orig, scale3(a_norm, v_off));
                let seg_len = dist3(ci.seg_start, ci.seg_end);
                if let Some(delta) = clamp_mid_pipe_cut_delta(
                    ci.seg_start,
                    ci.seg_end,
                    ci.axis_dir,
                    raw_center,
                    -half_cut,
                    half_cut,
                ) {
                    if delta.abs() > 0.1 {
                        v_off += delta;
                        log::log(
                            Level::Info,
                            &tr!(
                                format!("파이프 끝단·엘보 간섭 방지를 위해 밸브 삽입 위치를 안전 구간으로 {delta:+.1}mm 자동 보정했습니다."),
                                format!("Clamped valve insertion by {delta:+.1}mm to keep clear of pipe ends/elbows.")
                            ),
                        );
                    }
                    let clamped_center = add3(a_orig, scale3(a_norm, v_off));
                    let target_pipe_body = if cut_bodies.contains(&ci.body) {
                        find_split_pipe_body_containing(&ci.body, clamped_center)
                            .unwrap_or_else(|| ci.body.clone())
                    } else {
                        ci.body.clone()
                    };
                    routing::cut_existing_pipe_at_frame(
                        &target_pipe_body,
                        clamped_center,
                        a_norm,
                        cut_span,
                        pipe_od + 6.0,
                        &v_label,
                    )?;
                    cut_bodies.insert(ci.body.clone());
                    any_pipe_cut = true;
                } else {
                    log::log(
                        Level::Warn,
                        &tr!(
                            format!("선택한 파이프 구간 길이({seg_len:.1}mm)가 밸브 폭({cut_span:.1}mm)보다 짧아 자동 절단을 건너뜁니다."),
                            format!("Skipping auto-cut: pipe segment length ({seg_len:.1}mm) is shorter than valve span ({cut_span:.1}mm).")
                        ),
                    );
                }
            }
        }

        let valve_center = add3(a_orig, scale3(a_norm, v_off));
        let vpt = |z: f64| add3(valve_center, scale3(a_norm, z));

        let v_pn = format!("VLV-{}-{std_str}-{rating}-DN{dn}", vtype.to_uppercase());
        let v_desc = format!("{v_base_name} L={ftf:.0}mm ({std_code})");
        let bolt_spec = fspec.bolt_spec_label();
        let v_bom = BomOverride {
            part_number: &v_pn,
            description: &v_desc,
            standard: std_code,
            category: tr!("밸브", "Valve"),
            bolt_spec: Some(&bolt_spec),
        };

        let eff_joint_mode: &'static str = if lib_ctx.is_preview {
            "none"
        } else {
            match req_joint_mode {
                "none" => "none",
                "rigid" => "rigid",
                "cylindrical" => "cylindrical",
                _ => {
                    if is_rim {
                        "rigid"
                    } else {
                        "cylindrical"
                    }
                }
            }
        };
        let use_joint = eff_joint_mode != "none";
        last_joint_mode = eff_joint_mode;
        let mut group_occs: Vec<u64> = Vec::new();

        let valve_sc_rel = format!("valves/{vtype}.sc");
        let valve_cfg = format!("{std_str}_{rating}_DN{dn}");
        let valve_sc_opt = if allow_valve_sc {
            lib_ctx.insert_or_copy_sc_with_bom(
                &valve_sc_rel,
                Some(&valve_cfg),
                None,
                &v_label,
                Some(&v_bom),
            )?
        } else {
            None
        };

        let (valve_body, valve_occ): (String, Option<u64>) = if let Some(item) = valve_sc_opt {
            lib_ctx.place_at_frame(&item, valve_center, a_norm, stem_angle_deg)?;
            let oid = item.occ_id();
            (item.name, oid)
        } else {
            let comp_occ = lib_ctx.begin_parametric_component_with_bom_opts(
                &v_label,
                &v_pn,
                &v_desc,
                std_code,
                tr!("밸브", "Valve"),
                None,
                Some(&bolt_spec),
                !use_joint,
            )?;
            let comp_id = comp_occ.map(|(cid, _)| cid);
            let occ_id = comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

            let valve_body: String;
            if vtype == "butterfly" {
                let wafer_od = fspec.rf_od.max(pipe_od + 24.0).min(fspec.pcd - fspec.bolt_hole_d - 2.0);
                create_sketch_on_normal(vpt(-half_l), a_norm, &format!("{v_label} WaferSk"))?;
                run_cmd(
                    "sketch.circle.center",
                    json!({ "center": [0.0, 0.0], "radius": wafer_od / 2.0 }),
                )?;
                run_cmd("sketch.finish", json!({}))?;
                let out = run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": ftf,
                        "operation": "new",
                        "body_name": v_label,
                        "name": format!("{v_label} Body")
                    }),
                )?;
                valve_body = out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&v_label)
                    .to_string();
            } else {
                let tf = fspec.tf.min(ftf * 0.25).max(8.0);
                let body_len = (ftf - 2.0 * tf).max(10.0);

                create_sketch_on_normal(vpt(-half_l), a_norm, &format!("{v_label} Flg1Sk"))?;
                run_cmd(
                    "sketch.circle.center",
                    json!({ "center": [0.0, 0.0], "radius": fspec.od / 2.0 }),
                )?;
                run_cmd("sketch.finish", json!({}))?;
                let out = run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": tf,
                        "operation": "new",
                        "body_name": v_label,
                        "name": format!("{v_label} FlangeIn")
                    }),
                )?;
                valve_body = out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&v_label)
                    .to_string();

                create_sketch_on_normal(vpt(half_l - tf), a_norm, &format!("{v_label} Flg2Sk"))?;
                run_cmd(
                    "sketch.circle.center",
                    json!({ "center": [0.0, 0.0], "radius": fspec.od / 2.0 }),
                )?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": tf,
                        "operation": "join",
                        "targets": [valve_body],
                        "name": format!("{v_label} FlangeOut")
                    }),
                )?;

                let neck_od = (pipe_od * 1.18).min(fspec.rf_od.max(pipe_od + 12.0));
                let bulge_od = (pipe_od * 1.48).min(fspec.pcd - fspec.bolt_hole_d - 4.0).max(neck_od + 4.0);

                if vtype == "globe" || vtype == "ball" {
                    let half_b = body_len / 2.0 + 0.5;
                    let deg_up = (((bulge_od - neck_od) / 2.0) / half_b).atan().to_degrees();
                    create_sketch_on_normal(vpt(-half_b), a_norm, &format!("{v_label} Body1Sk"))?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": neck_od / 2.0 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": half_b,
                            "taper": format!("{deg_up:.4} deg"),
                            "operation": "join",
                            "targets": [valve_body],
                            "name": format!("{v_label} BodyHalf1")
                        }),
                    )?;
                    let deg_dn = (((neck_od - bulge_od) / 2.0) / half_b).atan().to_degrees();
                    create_sketch_on_normal(vpt(0.0), a_norm, &format!("{v_label} Body2Sk"))?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": bulge_od / 2.0 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": half_b,
                            "taper": format!("{deg_dn:.4} deg"),
                            "operation": "join",
                            "targets": [valve_body],
                            "name": format!("{v_label} BodyHalf2")
                        }),
                    )?;
                } else {
                    create_sketch_on_normal(
                        vpt(-body_len / 2.0 - 0.5),
                        a_norm,
                        &format!("{v_label} BodyCylSk"),
                    )?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": neck_od / 2.0 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": body_len + 1.0,
                            "operation": "join",
                            "targets": [valve_body],
                            "name": format!("{v_label} BodyMain")
                        }),
                    )?;
                    let collar_l = (body_len * 0.45).clamp(12.0, 120.0);
                    create_sketch_on_normal(
                        vpt(-collar_l / 2.0),
                        a_norm,
                        &format!("{v_label} CollarSk"),
                    )?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": bulge_od / 2.0 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": collar_l,
                            "operation": "join",
                            "targets": [valve_body],
                            "name": format!("{v_label} BodyCollar")
                        }),
                    )?;
                }

                let r_pcd = fspec.pcd / 2.0;
                let n = fspec.bolt_qty as usize;
                create_sketch_on_normal(vpt(-half_l - 2.0), a_norm, &format!("{v_label} HolesSk"))?;
                for i in 0..n {
                    let angle = std::f64::consts::PI / (n as f64)
                        + (i as f64) * (2.0 * std::f64::consts::PI / (n as f64));
                    run_cmd(
                        "sketch.circle.center",
                        json!({
                            "center": [r_pcd * angle.cos(), r_pcd * angle.sin()],
                            "radius": fspec.bolt_hole_d / 2.0
                        }),
                    )?;
                }
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": ftf + 4.0,
                        "operation": "cut",
                        "targets": [valve_body],
                        "name": format!("{v_label} BoltHoles")
                    }),
                )?;
            }

            if pipe_id > 0.1 {
                create_sketch_on_normal(vpt(-half_l - 2.0), a_norm, &format!("{v_label} BoreSk"))?;
                run_cmd(
                    "sketch.circle.center",
                    json!({ "center": [0.0, 0.0], "radius": pipe_id / 2.0 }),
                )?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": ftf + 4.0,
                        "operation": "cut",
                        "targets": [valve_body],
                        "name": format!("{v_label} Bore")
                    }),
                )?;
            }

            routing::add_valve_operator(
                vtype,
                valve_center,
                a_norm,
                stem_angle_deg,
                pipe_od,
                fspec.od,
                ftf,
                &valve_body,
                &v_label,
            )?;

            lib_ctx.apply_material_to_body(&valve_body)?;
            lib_ctx.finish_parametric_component(comp_id);
            (valve_body, occ_id)
        };

        created.push(valve_body);
        if let Some(vid) = valve_occ {
            group_occs.push(vid);
        }

        if let Some(mating_ft) = effective_mating_ft {
            let (f_in, o_in) = attach_flange_on_path_end_placed(
                std,
                dn,
                p,
                mating_ft,
                "rf",
                &resolved_anchor,
                -1.0,
                v_off - half_l - gap,
                pipe_id,
                None,
                &format!("{v_label} MatingFlangeIn"),
                !use_joint,
                lib_ctx,
            )?;
            let (f_out, o_out) = attach_flange_on_path_end_placed(
                std,
                dn,
                p,
                mating_ft,
                "rf",
                &resolved_anchor,
                1.0,
                v_off + half_l + gap,
                pipe_id,
                None,
                &format!("{v_label} MatingFlangeOut"),
                !use_joint,
                lib_ctx,
            )?;
            created.push(f_in);
            created.push(f_out);
            if let Some(oid) = o_in {
                group_occs.push(oid);
            }
            if let Some(oid) = o_out {
                group_occs.push(oid);
            }

            if include_gasket && gap >= 0.3 {
                let g_in_tag = if total_picks == 1 { "In".to_string() } else { format!("In{}", v_idx + 1) };
                let g_out_tag = if total_picks == 1 { "Out".to_string() } else { format!("Out{}", v_idx + 1) };
                if let Some((g_in, go_in)) = routing::create_ring_gasket_placed(
                    std,
                    rating,
                    dn,
                    fspec,
                    pipe_id,
                    &resolved_anchor,
                    v_off - half_l - gap * 0.5,
                    gap,
                    &g_in_tag,
                    !use_joint,
                    lib_ctx,
                )? {
                    created.push(g_in);
                    if let Some(gid) = go_in {
                        group_occs.push(gid);
                    }
                }
                if let Some((g_out, go_out)) = routing::create_ring_gasket_placed(
                    std,
                    rating,
                    dn,
                    fspec,
                    pipe_id,
                    &resolved_anchor,
                    v_off + half_l + gap * 0.5,
                    gap,
                    &g_out_tag,
                    !use_joint,
                    lib_ctx,
                )? {
                    created.push(g_out);
                    if let Some(gid) = go_out {
                        group_occs.push(gid);
                    }
                }
            }
        }

        // SolidCraft v0.62+ 조인트 연동:
        // - cylindrical: 뷰포트에서 밸브를 직접 잡고 배관 축 이동 + 핸드휠/레버 360° 회전!
        //   (양쪽 상대 플랜지 + 가스켓도 joint.rigid_group으로 묶여 일체로 함께 이동/회전)
        // - rigid: 파이프 끝단/가이드 바디 크기 변경 시 밸브와 상대 플랜지가 함께 이동
        if use_joint {
            if let Some(v_occ) = valve_occ {
                let host_occ = host_body
                    .as_deref()
                    .map(find_occurrence_for_body)
                    .unwrap_or(0);
                let joint_ok = if eff_joint_mode == "cylindrical" {
                    let slide_limits = cut_pipe_info.as_ref().map(|ci| {
                        let seg_len = dist3(ci.seg_start, ci.seg_end);
                        let t_cur = dot3(sub3(valve_center, ci.seg_start), ci.axis_dir);
                        let lo = -((t_cur - valve_half_cut).max(0.0));
                        let hi = ((seg_len - t_cur) - valve_half_cut).max(0.0);
                        (lo, hi)
                    });
                    create_cylindrical_joint_along_axis(
                        host_occ,
                        v_occ,
                        valve_center,
                        a_norm,
                        slide_limits,
                        &format!("{v_label} SlideSpin"),
                    )
                } else {
                    let fp = host_face_pt.or_else(|| {
                        host_body.as_deref().and_then(|hb| {
                            find_pipe_end_face_point(hb, a_orig, Some(a_norm))
                        })
                    });
                    create_rigid_joint_on_face(
                        host_occ,
                        v_occ,
                        fp,
                        valve_center,
                        a_norm,
                        &format!("{v_label} Rigid"),
                    )
                };
                if joint_ok {
                    joints_created += 1;
                    if group_occs.len() >= 2 {
                        let _ = create_rigid_group(&group_occs);
                    }
                }
            }
        }
    }

    let primary_dn = resolved_dns.first().copied().unwrap_or(fallback_dn);
    log::log(
        Level::Info,
        &tr!(
            format!("밸브 일괄 삽입 완료: {total_picks}개 (mode={primary_mode_tag}, joint={last_joint_mode}/{joints_created}, dns={resolved_dns:?}, mating={first_mating_ft}, pipe_cut={any_pipe_cut}, bodies={created:?})"),
            format!("Inserted {total_picks} valve(s) (mode={primary_mode_tag}, joint={last_joint_mode}/{joints_created}, dns={resolved_dns:?}, mating={first_mating_ft}, pipe_cut={any_pipe_cut}, bodies={created:?})")
        ),
    );
    Ok(json!({
        "status": "ok",
        "entry": "insert-valve",
        "mode": primary_mode_tag,
        "joint_mode": last_joint_mode,
        "joints_created": joints_created,
        "dn": primary_dn,
        "detected_dns": resolved_dns,
        "valves_inserted": total_picks,
        "mating_flange_type": first_mating_ft,
        "pipe_cut": any_pipe_cut,
        "include_gasket": include_gasket,
        "material": lib_ctx.material_name(),
        "valve_type": vtype,
        "face_to_face_mm": first_ftf,
        "bodies": created
    })
    .to_string())
}

impl Guest for PipingPlugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        if entry == "refresh-bom" {
            return panel::collect_and_update_bom(false).map(|v| v.to_string());
        }
        if entry == "select-bom-row" {
            let v: Value = serde_json::from_str(&params).unwrap_or_else(|_| json!({}));
            let row = v.get("row").and_then(|r| r.as_str());
            return panel::select_bom_row(row).map(|res| res.to_string());
        }

        let p: UnifiedParams = serde_json::from_str(&params)
            .map_err(|e| invalid_input("params", tr!(format!("입력 파싱 오류: {e}"), format!("Parameter parse error: {e}"))))?;

        let is_preview = is_preview_mode();
        let mode = PartSourceMode::from_opt(p.part_source.as_deref());
        let material = MaterialPreset::from_opt(p.material.as_deref());
        let mut lib_ctx = PipingLibraryContext::new(mode, is_preview, material);

        let result = match entry.as_str() {
            "route-pipe" => route_pipe_entry(&p, &mut lib_ctx),
            "edit-pipe" => edit_pipe::edit_pipe_entry(&p, &mut lib_ctx),
            "attach-flange" => attach_flange_entry(&p, &mut lib_ctx),
            "insert-valve" => insert_valve_entry(&p, &mut lib_ctx),
            "extend-pipe" => routing::extend_pipe_entry(&p, &mut lib_ctx),
            "place-support" => support::place_support_entry(&p, &mut lib_ctx),
            "check-piping" => support::check_piping_entry(&p, is_preview),
            "make" => match p.category.as_deref().unwrap_or("pipe") {
                "pipe" => make_pipe(&p, &mut lib_ctx),
                "fitting" => make_fitting(&p, &mut lib_ctx),
                "flange" => make_flange(&p, &mut lib_ctx),
                "steel" => make_steel(&p, &mut lib_ctx),
                other => Err(invalid_input("category", tr!(format!("알 수 없는 대분류: {other}"), format!("Unknown category: {other}")))),
            },
            other => Err(invalid_input("entry", tr!(format!("알 수 없는 명령 엔트리: {other}"), format!("Unknown command entry: {other}")))),
        }?;

        if !is_preview {
            let lib_status = lib_ctx.status_summary_text();
            let _ = panel::collect_and_update_bom_with_status(false, lib_status.as_deref());
        }
        Ok(result)
    }
}

impl DialogGuest for PipingPlugin {
    fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
        dialog::handle_update_fields(&entry, &values)
    }
}

impl UiGuest for PipingPlugin {
    fn describe() -> UiDeclarations {
        panel::describe_declarations()
    }

    fn on_event(event: UiEvent) -> Result<(), PluginError> {
        panel::handle_ui_event(event)
    }

    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}
