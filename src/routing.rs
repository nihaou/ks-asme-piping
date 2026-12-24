//! SolidCraft KS·ASME 배관 고급 피처 모듈 (v0.4.0)
//!
//! - 가스켓 실물 링 생성 (`create_ring_gasket`)
//! - 밸브 상부 보닛 · 스템 · 핸드휠 / 레버 조작부 모델링 (`add_valve_operator`)
//! - 기존 파이프 자동 스풀 절단 (`cut_existing_pipe_for_valve`)
//! - 파이프 끝단 이어 붙이기 (`extend_pipe_entry`: 직관 · 90°/45° 엘보 · 리듀서 · 캡 + 끝단 플랜지)
//! - 형강 경로 배치 (`make_steel_along_paths`: 스케치 직선 · 3D 모서리 다중 선택 일괄 생성)

use std::collections::HashSet;
use serde_json::{json, Value};

use crate::craft::plugin::log::{self, Level};
use crate::craft::plugin::types::PluginError;
use crate::library::{
    create_cylindrical_joint_along_axis, create_rigid_group, create_rigid_joint_on_face,
    find_occurrence_for_body, MaterialPreset, PipingLibraryContext,
};
use crate::path::{
    add3, allocate_unique_prefix, collect_existing_document_names, create_sketch_on_frame,
    create_sketch_on_normal, cross3, dist3, dot3, hide_browser_items, norm3, orthonormal_frame,
    resolve_anchor_frame, resolve_pipe_targets, resolve_straight_segments, scale3, sub3,
    unique_root_prefix, PathAnchor, PipePickTarget,
};
use crate::specs::{
    detect_dn_from_diameter, find_angle, find_channel, find_fitting, find_flange, find_hbeam,
    find_ipe, find_pipe, find_sq_tube, tee_branch_m, FlangeSpec, Standard,
};
use crate::{
    attach_flange_on_path_end, attach_flange_on_path_end_placed, clamp_mid_pipe_cut_delta,
    find_split_pipe_body_containing, invalid_input, parse_dn, parse_standard, resolve_schedule,
    run_cmd, UnifiedParams,
};

macro_rules! tr_r {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

/// 플랜지 사이에 실물 PTFE/EPDM 링 가스켓 컴포넌트를 생성하고 `(body_name, occ_id)`를 반환합니다.
/// `grounded == false`이면 밸브·상대 플랜지와 함께 `joint.rigid_group`으로 묶여 일체로 이동합니다.
#[allow(clippy::too_many_arguments)]
pub fn create_ring_gasket_placed(
    std: Standard,
    rating: &str,
    dn: u16,
    fspec: &FlangeSpec,
    pipe_id: f64,
    anchor: &PathAnchor,
    center_axial_offset: f64,
    thickness: f64,
    label_prefix: &str,
    grounded: bool,
    lib_ctx: &mut PipingLibraryContext,
) -> Result<Option<(String, Option<u64>)>, PluginError> {
    if thickness < 0.3 {
        return Ok(None);
    }
    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
    let std_code = if std == Standard::Ks {
        "KS B 1503 Gasket"
    } else {
        "ASME B16.21 Gasket"
    };
    let cat_name = tr_r!("가스켓", "Gasket");
    let g_od = fspec.rf_od.max(pipe_id + 12.0);
    let g_id = pipe_id.max(4.0).min(g_od - 4.0);
    let pn = format!("GSK-{std_str}-{rating}-DN{dn}-T{thickness:.1}");
    let desc = format!("Gasket {std_str} {rating} DN{dn} t{thickness:.1}mm ({std_code})");
    let raw_body_name = format!("Gasket {std_str} {rating} DN{dn} [{label_prefix}]");
    let body_name = unique_root_prefix(&raw_body_name, &[]);

    let (a_orig, a_norm) = resolve_anchor_frame(anchor, &body_name)?;
    let start_orig = add3(a_orig, scale3(a_norm, center_axial_offset - thickness * 0.5));
    let cut_orig = add3(a_orig, scale3(a_norm, center_axial_offset - thickness * 0.5 - 1.0));

    let comp_occ = lib_ctx.begin_parametric_component_with_bom_opts(
        &body_name,
        &pn,
        &desc,
        std_code,
        cat_name,
        Some(MaterialPreset::GasketPtfe.material_name()),
        None,
        grounded,
    )?;
    let comp_id = comp_occ.map(|(cid, _)| cid);
    let occ_id = comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

    create_sketch_on_normal(start_orig, a_norm, &format!("{body_name} OutSk"))?;
    run_cmd(
        "sketch.circle.center",
        json!({ "center": [0.0, 0.0], "radius": g_od * 0.5 }),
    )?;
    run_cmd("sketch.finish", json!({}))?;
    let out = run_cmd(
        "solid.extrude",
        json!({
            "distance": thickness,
            "operation": "new",
            "body_name": body_name,
            "name": format!("{body_name} Outer")
        }),
    )?;
    let actual_body = out
        .get("created_bodies")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .unwrap_or(&body_name)
        .to_string();

    if g_id > 1.0 {
        create_sketch_on_normal(cut_orig, a_norm, &format!("{body_name} InSk"))?;
        run_cmd(
            "sketch.circle.center",
            json!({ "center": [0.0, 0.0], "radius": g_id * 0.5 }),
        )?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": thickness + 2.0,
                "operation": "cut",
                "targets": [actual_body],
                "name": format!("{body_name} Bore")
            }),
        )?;
    }

    lib_ctx.apply_preset_material_to_body(&actual_body, MaterialPreset::GasketPtfe)?;
    lib_ctx.finish_parametric_component(comp_id);
    Ok(Some((actual_body, occ_id)))
}

/// 기존 파이프(`target_pipe_body`)의 지정 중심(`cut_center`)과 축(`cut_axis`)을 따라
/// `cut_span_mm` 폭만큼 인라인 평면 스케치로 동축 절단(스풀 분할)을 수행합니다.
/// (기준 평면을 전혀 남기지 않아 뷰포트가 깔끔하게 유지됩니다.)
pub fn cut_existing_pipe_at_frame(
    target_pipe_body: &str,
    cut_center: [f64; 3],
    cut_axis: [f64; 3],
    cut_span_mm: f64,
    cut_diameter_mm: f64,
    prefix: &str,
) -> Result<(), PluginError> {
    if cut_span_mm < 0.5 || cut_diameter_mm < 2.0 {
        return Ok(());
    }
    let start_pt = add3(cut_center, scale3(cut_axis, -cut_span_mm * 0.5));
    let safe_prefix = unique_root_prefix(prefix, &["PipeCutSk", "PipeSpoolCut"]);
    let sk_name = format!("{safe_prefix} PipeCutSk");
    create_sketch_on_normal(start_pt, cut_axis, &sk_name)?;
    run_cmd(
        "sketch.circle.center",
        json!({ "center": [0.0, 0.0], "radius": cut_diameter_mm * 0.5 }),
    )?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": cut_span_mm,
            "operation": "cut",
            "targets": [target_pipe_body],
            "name": format!("{safe_prefix} PipeSpoolCut")
        }),
    )?;
    crate::path::hide_browser_items(&[&sk_name]);
    log::log(
        Level::Info,
        &tr_r!(
            format!("기존 파이프 `{target_pipe_body}` 구간 자동 절단 완료 (폭={cut_span_mm:.1}mm)"),
            format!("Auto-cut existing pipe `{target_pipe_body}` spool gap (width={cut_span_mm:.1}mm)")
        ),
    );
    Ok(())
}

/// 밸브 중심점과 배관 축 벡터를 기준으로 보닛·스템·핸드휠(Gate/Globe) 또는 레버 핸들(Ball/Butterfly),
/// 상부 커버(Check)를 `stem_angle_deg` 회전 방향으로 인라인 스케치로 정밀 모델링해 밸브 바디에 결합합니다.
#[allow(clippy::too_many_arguments)]
pub fn add_valve_operator(
    vtype: &str,
    center_origin: [f64; 3],
    pipe_axis: [f64; 3],
    stem_angle_deg: f64,
    pipe_od: f64,
    flange_od: f64,
    ftf: f64,
    valve_body: &str,
    v_label: &str,
) -> Result<(), PluginError> {
    // (stem_dir, side_dir, flow_dir): cross(side_dir, flow_dir) == +stem_dir!
    let (stem_dir, side_dir, flow_dir) = orthonormal_frame(pipe_axis, stem_angle_deg);
    let stem_pt = |dist: f64| add3(center_origin, scale3(stem_dir, dist));

    let body_r = (pipe_od * 0.65).max(18.0);
    match vtype {
        "gate" | "globe" => {
            // 1) 보닛 (Bonnet)
            let bonnet_r = (pipe_od * 0.42).clamp(14.0, (ftf * 0.24).max(16.0));
            let bonnet_start = body_r * 0.55;
            let bonnet_h = (flange_od * 0.45).clamp(28.0, 140.0);
            let bonnet_top = bonnet_start + bonnet_h;

            create_sketch_on_frame(stem_pt(bonnet_start), side_dir, flow_dir, &format!("{v_label} BonnetSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": bonnet_r }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": bonnet_h,
                    "operation": "join",
                    "targets": [valve_body],
                    "name": format!("{v_label} Bonnet")
                }),
            )?;

            // 2) 스템 (Stem)
            let stem_r = (bonnet_r * 0.28).clamp(5.0, 16.0);
            let stem_h = (flange_od * 0.40).clamp(26.0, 120.0);
            let wheel_z = bonnet_top + stem_h;

            create_sketch_on_frame(stem_pt(bonnet_top - 2.0), side_dir, flow_dir, &format!("{v_label} StemSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": stem_r }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": stem_h + 6.0,
                    "operation": "join",
                    "targets": [valve_body],
                    "name": format!("{v_label} Stem")
                }),
            )?;

            // 3) 핸드휠 (Handwheel): 외측 림 + 십자 스포크 2개
            let wheel_r = (flange_od * 0.56).clamp(55.0, 220.0);
            let rim_w = (wheel_r * 0.16).clamp(8.0, 22.0);
            let wheel_t = (rim_w * 0.95).clamp(8.0, 20.0);
            let wheel_orig = stem_pt(wheel_z - wheel_t * 0.5);

            let rim_body = format!("{v_label} WheelRim");
            create_sketch_on_frame(wheel_orig, side_dir, flow_dir, &format!("{v_label} WheelOutSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": wheel_r }))?;
            run_cmd("sketch.finish", json!({}))?;
            let rim_out = run_cmd(
                "solid.extrude",
                json!({
                    "distance": wheel_t,
                    "operation": "new",
                    "body_name": rim_body,
                    "name": format!("{v_label} WheelOut")
                }),
            )?;
            let actual_rim = rim_out
                .get("created_bodies")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or(&rim_body)
                .to_string();

            let inner_r = (wheel_r - rim_w).max(stem_r + 6.0);
            create_sketch_on_frame(stem_pt(wheel_z - wheel_t * 0.5 - 1.0), side_dir, flow_dir, &format!("{v_label} WheelInSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": inner_r }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": wheel_t + 2.0,
                    "operation": "cut",
                    "targets": [actual_rim],
                    "name": format!("{v_label} WheelHollow")
                }),
            )?;

            let spk_hw = (rim_w * 0.42).clamp(3.5, 9.0);
            let spk_l = wheel_r - rim_w * 0.35;
            for (tag, pts) in [
                (
                    "SpokeA",
                    vec![
                        [-spk_l, -spk_hw],
                        [spk_l, -spk_hw],
                        [spk_l, spk_hw],
                        [-spk_l, spk_hw],
                        [-spk_l, -spk_hw],
                    ],
                ),
                (
                    "SpokeB",
                    vec![
                        [-spk_hw, -spk_l],
                        [spk_hw, -spk_l],
                        [spk_hw, spk_l],
                        [-spk_hw, spk_l],
                        [-spk_hw, -spk_l],
                    ],
                ),
            ] {
                create_sketch_on_frame(wheel_orig, side_dir, flow_dir, &format!("{v_label} {tag}Sk"))?;
                run_cmd("sketch.line", json!({ "points": pts }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": wheel_t * 0.85,
                        "operation": "join",
                        "targets": [valve_body],
                        "name": format!("{v_label} {tag}")
                    }),
                )?;
            }

            run_cmd(
                "solid.combine",
                json!({
                    "target": valve_body,
                    "tools": [actual_rim],
                    "operation": "join",
                    "name": format!("{v_label} HandwheelJoin")
                }),
            )?;
        }

        "ball" | "butterfly" => {
            let neck_r = (pipe_od * 0.24).clamp(10.0, 28.0);
            let neck_start = if vtype == "butterfly" {
                (pipe_od * 0.52).max(16.0)
            } else {
                body_r * 0.65
            };
            let neck_h = (flange_od * 0.42).clamp(26.0, 110.0);
            let lever_z = neck_start + neck_h;

            create_sketch_on_frame(stem_pt(neck_start), side_dir, flow_dir, &format!("{v_label} NeckSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": neck_r }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": neck_h,
                    "operation": "join",
                    "targets": [valve_body],
                    "name": format!("{v_label} StemNeck")
                }),
            )?;

            let lever_len = (flange_od * 1.05).clamp(110.0, 320.0);
            let lever_hw = (neck_r * 0.55).clamp(6.0, 16.0);
            let lever_t = (neck_r * 0.50).clamp(6.0, 14.0);
            create_sketch_on_frame(stem_pt(lever_z - 2.0), side_dir, flow_dir, &format!("{v_label} LeverSk"))?;
            run_cmd(
                "sketch.line",
                json!({
                    "points": [
                        [-lever_hw, -neck_r],
                        [lever_hw, -neck_r],
                        [lever_hw * 0.85, lever_len],
                        [-lever_hw * 0.85, lever_len],
                        [-lever_hw, -neck_r]
                    ]
                }),
            )?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": lever_t,
                    "operation": "join",
                    "targets": [valve_body],
                    "name": format!("{v_label} LeverHandle")
                }),
            )?;
        }

        _ => {
            let cap_r = (pipe_od * 0.52).clamp(18.0, (ftf * 0.28).max(20.0));
            let cap_start = body_r * 0.65;
            let cap_h = (flange_od * 0.22).clamp(16.0, 55.0);
            create_sketch_on_frame(stem_pt(cap_start), side_dir, flow_dir, &format!("{v_label} CheckCapSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": cap_r }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": cap_h,
                    "operation": "join",
                    "targets": [valve_body],
                    "name": format!("{v_label} CheckCover")
                }),
            )?;
        }
    }

    Ok(())
}

/// KS B 1522 / ASME B16.9 규격 단조 맞대기용접 티(Equal / Reducing Tee) 솔리드를
/// 기준 평면 없이 인라인 스케치만으로 정밀 모델링합니다.
///
/// - `target_body == None`: 독립 티 피팅 바디를 신규 생성하고 본관(`2*c_run`)·분기구(`m_branch`) 양측
///   단조 보강 바디 + 테이퍼 용접 어깨 + 내경 관통 유로까지 완성해 실제 바디명을 반환합니다.
/// - `target_body == Some(existing)`: `route-pipe`의 T 분기 교차부에 단조 보강 칼라와 테이퍼 용접 어깨만
///   기존 배관 바디에 결합합니다(내경 절삭 전에 호출해 유로를 막지 않음).
#[allow(clippy::too_many_arguments)]
pub fn build_forged_tee_solid(
    center: [f64; 3],
    run_dir_raw: [f64; 3],
    branch_dir_raw: [f64; 3],
    main_od: f64,
    main_id: f64,
    main_wt: f64,
    branch_od: f64,
    branch_id: f64,
    branch_wt: f64,
    c_run: f64,
    m_branch: f64,
    body_name: &str,
    target_body: Option<&str>,
) -> Result<String, PluginError> {
    let run_dir = norm3(run_dir_raw).unwrap_or([0.0, 0.0, 1.0]);
    let b_ortho = sub3(branch_dir_raw, scale3(run_dir, dot3(branch_dir_raw, run_dir)));
    let branch_dir = norm3(b_ortho).unwrap_or_else(|| orthonormal_frame(run_dir, 0.0).0);
    let neg_run = scale3(run_dir, -1.0);
    let is_equal = (main_od - branch_od).abs() < 0.5;

    let actual = if let Some(existing) = target_body {
        existing.to_string()
    } else {
        let run_start = add3(center, scale3(run_dir, -c_run));
        create_sketch_on_normal(run_start, run_dir, &format!("{body_name} RunSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_od * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        let out = run_cmd(
            "solid.extrude",
            json!({
                "distance": 2.0 * c_run,
                "operation": "new",
                "body_name": body_name,
                "name": format!("{body_name} Run")
            }),
        )?;
        let actual_name = out
            .get("created_bodies")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .unwrap_or(body_name)
            .to_string();

        create_sketch_on_normal(center, branch_dir, &format!("{body_name} BrSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": branch_od * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": m_branch,
                "operation": "join",
                "targets": [actual_name],
                "name": format!("{body_name} Branch")
            }),
        )?;
        actual_name
    };

    // KS B 1522 / ASME B16.9 단조 보강 몸체 칼라 + 양단 테이퍼 용접 어깨
    if c_run >= 16.0 && m_branch >= 16.0 {
        let run_reinf = (main_wt * 0.70).clamp(2.4, 7.0).min(main_od * 0.10);
        let run_body_od = main_od + run_reinf;
        let br_reinf = (branch_wt * 0.70).clamp(2.2, 6.5).min(branch_od * 0.10);
        let br_body_od = if is_equal {
            run_body_od
        } else {
            (branch_od + br_reinf).min(run_body_od - 0.2).max(branch_od + 1.0)
        };

        let run_stub = (c_run * 0.16).clamp(3.0, 18.0);
        let run_taper = (c_run * 0.14).clamp(3.0, 14.0);
        let run_half = (c_run - run_stub - run_taper)
            .max(br_body_od * 0.52)
            .min(c_run - 4.0);
        let run_t_len = c_run - run_half - run_stub;

        if run_half > 2.0 && run_t_len >= 1.5 {
            let col_start = add3(center, scale3(run_dir, -run_half));
            create_sketch_on_normal(col_start, run_dir, &format!("{body_name} RunColSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": 2.0 * run_half,
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} RunCollar")
                }),
            )?;

            let run_taper_deg = (((main_od - run_body_od) * 0.5) / run_t_len).atan().to_degrees();
            let pos_sh = add3(center, scale3(run_dir, run_half));
            create_sketch_on_normal(pos_sh, run_dir, &format!("{body_name} RunShPSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": run_t_len,
                    "taper": format!("{run_taper_deg:.4} deg"),
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} RunShoulderPos")
                }),
            )?;

            let neg_sh = add3(center, scale3(run_dir, -run_half));
            create_sketch_on_normal(neg_sh, neg_run, &format!("{body_name} RunShNSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": run_t_len,
                    "taper": format!("{run_taper_deg:.4} deg"),
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} RunShoulderNeg")
                }),
            )?;
        }

        let br_stub = (m_branch * 0.16).clamp(3.0, 18.0);
        let br_taper = (m_branch * 0.14).clamp(3.0, 14.0);
        let br_col_len = (m_branch - br_stub - br_taper)
            .max(main_od * 0.5 + 3.0)
            .min(m_branch - 4.0);
        let br_t_len = m_branch - br_col_len - br_stub;

        if br_col_len > main_od * 0.5 + 0.5 && br_t_len >= 1.5 {
            create_sketch_on_normal(center, branch_dir, &format!("{body_name} BrColSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": br_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": br_col_len,
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} BranchCollar")
                }),
            )?;

            let br_taper_deg = (((branch_od - br_body_od) * 0.5) / br_t_len).atan().to_degrees();
            let br_sh = add3(center, scale3(branch_dir, br_col_len));
            create_sketch_on_normal(br_sh, branch_dir, &format!("{body_name} BrShSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": br_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": br_t_len,
                    "taper": format!("{br_taper_deg:.4} deg"),
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} BranchShoulder")
                }),
            )?;
        }
    }

    if target_body.is_none() {
        if main_id > 0.5 {
            let bore_start = add3(center, scale3(run_dir, -(c_run + 2.0)));
            create_sketch_on_normal(bore_start, run_dir, &format!("{body_name} RunBoreSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_id * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": 2.0 * c_run + 4.0,
                    "operation": "cut",
                    "targets": [actual],
                    "name": format!("{body_name} RunBore")
                }),
            )?;
        }
        if branch_id > 0.5 {
            let br_bore_start = add3(center, scale3(branch_dir, -1.0));
            create_sketch_on_normal(br_bore_start, branch_dir, &format!("{body_name} BrBoreSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": branch_id * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": m_branch + 3.0,
                    "operation": "cut",
                    "targets": [actual],
                    "name": format!("{body_name} BranchBore")
                }),
            )?;
        }
    }

    Ok(actual)
}

/// KS B 1522 / ASME B16.9 규격 편심 레듀서(Eccentric Reducer: BOP 바닥평탄 / TOP 상단평탄)를
/// SolidCraft v0.71.0 중공 `solid.loft` + 입출구 직관 용접 스터브로 정밀 모델링하고
/// `(body_name, outlet_center)`를 반환합니다 (기준 평면 0개).
#[allow(clippy::too_many_arguments)]
pub fn build_eccentric_reducer_solid(
    origin: [f64; 3],
    axis_raw: [f64; 3],
    flat_dir_raw: [f64; 3],
    od1: f64,
    id1: f64,
    od2: f64,
    id2: f64,
    h_total: f64,
    body_name: &str,
) -> Result<(String, [f64; 3]), PluginError> {
    let axis = norm3(axis_raw).unwrap_or([0.0, 0.0, 1.0]);
    let f_ortho = sub3(flat_dir_raw, scale3(axis, dot3(flat_dir_raw, axis)));
    let u_dir = norm3(f_ortho).unwrap_or_else(|| orthonormal_frame(axis, 0.0).0);
    // cross(u_dir, v_dir) == +axis (오른손 스케치 프레임)
    let v_dir = norm3(cross3(axis, u_dir)).unwrap_or([0.0, 1.0, 0.0]);

    let h_tot = h_total.max(20.0);
    let t_end = (h_tot * 0.15).clamp(5.0, 25.0);
    let h_cone = (h_tot - 2.0 * t_end).max(5.0);
    // flat_dir 쪽 외벽이 입구(od1)와 출구(od2)에서 동일 평면에 정렬되는 편심량
    let ecc = (od1 - od2) * 0.5;
    let hollow = id1 > 0.5 && id2 > 0.5 && id1 < od1 - 0.4 && id2 < od2 - 0.4;

    // 1) 중앙 편심 테이퍼 외경 로프트 (SolidCraft v0.71.0 solid.loft — 기준 평면 0개)
    let in_loft_orig = add3(origin, scale3(axis, t_end));
    let out_loft_orig = add3(origin, scale3(axis, t_end + h_cone));
    let in_sk = format!("{body_name} EccInSk");
    let out_sk = format!("{body_name} EccOutSk");

    create_sketch_on_frame(in_loft_orig, u_dir, v_dir, &in_sk)?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od1 * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;

    create_sketch_on_frame(out_loft_orig, u_dir, v_dir, &out_sk)?;
    run_cmd("sketch.circle.center", json!({ "center": [ecc, 0.0], "radius": od2 * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;

    let loft_out = run_cmd(
        "solid.loft",
        json!({
            "sections": [
                { "sketch": in_sk },
                { "sketch": out_sk }
            ],
            "operation": "new",
            "body_name": body_name,
            "name": format!("{body_name} EccLoft")
        }),
    )?;
    let actual = loft_out
        .get("created_bodies")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or(body_name)
        .to_string();

    // 2) 입구 직관 용접 스터브 ([0 .. t_end] 로프트 단면에 정확히 평면 밀착 결합)
    let in_stub_sk = format!("{body_name} InStubSk");
    create_sketch_on_frame(origin, u_dir, v_dir, &in_stub_sk)?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od1 * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": t_end,
            "operation": "join",
            "targets": [actual],
            "name": format!("{body_name} Inlet")
        }),
    )?;

    // 3) 출구 직관 용접 스터브 ([t_end + h_cone .. h_tot], 중심 ecc 이동)
    let out_stub_sk = format!("{body_name} OutStubSk");
    create_sketch_on_frame(out_loft_orig, u_dir, v_dir, &out_stub_sk)?;
    run_cmd("sketch.circle.center", json!({ "center": [ecc, 0.0], "radius": od2 * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": t_end,
            "operation": "join",
            "targets": [actual],
            "name": format!("{body_name} Outlet")
        }),
    )?;

    let mut hide_sketches = vec![in_sk, out_sk, in_stub_sk, out_stub_sk];

    // 4) 내경 편심 유로 완전 관통 (로프트 테이퍼 내경 + 입출구 직관 내경 절삭)
    if hollow {
        let bi_sk = format!("{body_name} BoreInSk");
        let bo_sk = format!("{body_name} BoreOutSk");
        create_sketch_on_frame(in_loft_orig, u_dir, v_dir, &bi_sk)?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id1 * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;

        create_sketch_on_frame(out_loft_orig, u_dir, v_dir, &bo_sk)?;
        run_cmd("sketch.circle.center", json!({ "center": [ecc, 0.0], "radius": id2 * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;

        run_cmd(
            "solid.loft",
            json!({
                "sections": [
                    { "sketch": bi_sk },
                    { "sketch": bo_sk }
                ],
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} BoreLoft")
            }),
        )?;

        let in_b_sk = format!("{body_name} InBoreSk");
        create_sketch_on_frame(add3(origin, scale3(axis, -1.0)), u_dir, v_dir, &in_b_sk)?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id1 * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": t_end + 1.0,
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} InletBore")
            }),
        )?;

        let out_b_sk = format!("{body_name} OutBoreSk");
        create_sketch_on_frame(out_loft_orig, u_dir, v_dir, &out_b_sk)?;
        run_cmd("sketch.circle.center", json!({ "center": [ecc, 0.0], "radius": id2 * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": t_end + 1.0,
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} OutletBore")
            }),
        )?;

        hide_sketches.push(bi_sk);
        hide_sketches.push(bo_sk);
        hide_sketches.push(in_b_sk);
        hide_sketches.push(out_b_sk);
    }

    let sk_refs: Vec<&str> = hide_sketches.iter().map(|s| s.as_str()).collect();
    hide_browser_items(&sk_refs);

    let outlet_center = add3(add3(origin, scale3(axis, h_tot)), scale3(u_dir, ecc));
    Ok((actual, outlet_center))
}

/// KS B 1522 / ASME B16.9 규격 4방 크로스(4-Way Cross) 단조 피팅 솔리드를
/// 기준 평면 없이 인라인 스케치로 모델링합니다.
#[allow(clippy::too_many_arguments)]
pub fn build_forged_cross_solid(
    center: [f64; 3],
    run_dir_raw: [f64; 3],
    branch_dir_raw: [f64; 3],
    main_od: f64,
    main_id: f64,
    main_wt: f64,
    branch_od: f64,
    branch_id: f64,
    branch_wt: f64,
    c_run: f64,
    m_branch: f64,
    body_name: &str,
) -> Result<String, PluginError> {
    let run_dir = norm3(run_dir_raw).unwrap_or([0.0, 0.0, 1.0]);
    let b_ortho = sub3(branch_dir_raw, scale3(run_dir, dot3(branch_dir_raw, run_dir)));
    let branch_dir = norm3(b_ortho).unwrap_or_else(|| orthonormal_frame(run_dir, 0.0).0);
    let neg_run = scale3(run_dir, -1.0);
    let neg_branch = scale3(branch_dir, -1.0);
    let is_equal = (main_od - branch_od).abs() < 0.5;

    // 1) 본관 직선(-c_run .. +c_run) + 양측 교차 지관(-m_branch .. +m_branch)
    let run_start = add3(center, scale3(run_dir, -c_run));
    create_sketch_on_normal(run_start, run_dir, &format!("{body_name} RunSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_od * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;
    let out = run_cmd(
        "solid.extrude",
        json!({
            "distance": 2.0 * c_run,
            "operation": "new",
            "body_name": body_name,
            "name": format!("{body_name} Run")
        }),
    )?;
    let actual = out
        .get("created_bodies")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or(body_name)
        .to_string();

    let br_start = add3(center, scale3(branch_dir, -m_branch));
    create_sketch_on_normal(br_start, branch_dir, &format!("{body_name} CrossBrSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": branch_od * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": 2.0 * m_branch,
            "operation": "join",
            "targets": [actual],
            "name": format!("{body_name} CrossBranch")
        }),
    )?;

    // 2) 단조 보강 칼라 + 4방향 테이퍼 용접 어깨
    if c_run >= 16.0 && m_branch >= 16.0 {
        let run_reinf = (main_wt * 0.70).clamp(2.4, 7.0).min(main_od * 0.10);
        let run_body_od = main_od + run_reinf;
        let br_reinf = (branch_wt * 0.70).clamp(2.2, 6.5).min(branch_od * 0.10);
        let br_body_od = if is_equal {
            run_body_od
        } else {
            (branch_od + br_reinf).min(run_body_od - 0.2).max(branch_od + 1.0)
        };

        let run_stub = (c_run * 0.16).clamp(3.0, 18.0);
        let run_taper = (c_run * 0.14).clamp(3.0, 14.0);
        let run_half = (c_run - run_stub - run_taper)
            .max(br_body_od * 0.52)
            .min(c_run - 4.0);
        let run_t_len = c_run - run_half - run_stub;
        if run_half > 2.0 && run_t_len >= 1.5 {
            create_sketch_on_normal(add3(center, scale3(run_dir, -run_half)), run_dir, &format!("{body_name} RunColSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": 2.0 * run_half,
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} RunCollar")
                }),
            )?;
            let deg = (((main_od - run_body_od) * 0.5) / run_t_len).atan().to_degrees();
            for (tag, orig, dir) in [
                ("RunShP", add3(center, scale3(run_dir, run_half)), run_dir),
                ("RunShN", add3(center, scale3(run_dir, -run_half)), neg_run),
            ] {
                create_sketch_on_normal(orig, dir, &format!("{body_name} {tag}Sk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": run_t_len,
                        "taper": format!("{deg:.4} deg"),
                        "operation": "join",
                        "targets": [actual],
                        "name": format!("{body_name} {tag}")
                    }),
                )?;
            }
        }

        let br_stub = (m_branch * 0.16).clamp(3.0, 18.0);
        let br_taper = (m_branch * 0.14).clamp(3.0, 14.0);
        let br_half = (m_branch - br_stub - br_taper)
            .max(main_od * 0.52)
            .min(m_branch - 4.0);
        let br_t_len = m_branch - br_half - br_stub;
        if br_half > 2.0 && br_t_len >= 1.5 {
            create_sketch_on_normal(add3(center, scale3(branch_dir, -br_half)), branch_dir, &format!("{body_name} BrColSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": br_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": 2.0 * br_half,
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} BrCollar")
                }),
            )?;
            let deg = (((branch_od - br_body_od) * 0.5) / br_t_len).atan().to_degrees();
            for (tag, orig, dir) in [
                ("BrShP", add3(center, scale3(branch_dir, br_half)), branch_dir),
                ("BrShN", add3(center, scale3(branch_dir, -br_half)), neg_branch),
            ] {
                create_sketch_on_normal(orig, dir, &format!("{body_name} {tag}Sk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": br_body_od * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": br_t_len,
                        "taper": format!("{deg:.4} deg"),
                        "operation": "join",
                        "targets": [actual],
                        "name": format!("{body_name} {tag}")
                    }),
                )?;
            }
        }
    }

    // 3) 본관 & 양방향 지관 내경 완전 관통
    if main_id > 0.5 {
        create_sketch_on_normal(add3(center, scale3(run_dir, -(c_run + 2.0))), run_dir, &format!("{body_name} RunBoreSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_id * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": 2.0 * c_run + 4.0,
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} RunBore")
            }),
        )?;
    }
    if branch_id > 0.5 {
        create_sketch_on_normal(add3(center, scale3(branch_dir, -(m_branch + 2.0))), branch_dir, &format!("{body_name} BrBoreSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": branch_id * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": 2.0 * m_branch + 4.0,
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} BranchBore")
            }),
        )?;
    }
    Ok(actual)
}

/// 45° Y형 라테럴 티(45° Lateral Wye, MSS SP-97 / ASME B16.9 비율) 단조 솔리드를
/// 기준 평면 없이 인라인 스케치로 생성하고 `(body_name, wye_dir, wye_exit)`를 반환합니다.
#[allow(clippy::too_many_arguments)]
pub fn build_forged_wye45_solid(
    center: [f64; 3],
    run_dir_raw: [f64; 3],
    branch_dir_raw: [f64; 3],
    main_od: f64,
    main_id: f64,
    main_wt: f64,
    branch_od: f64,
    branch_id: f64,
    branch_wt: f64,
    c_lat: f64,
    m_wye: f64,
    body_name: &str,
) -> Result<(String, [f64; 3], [f64; 3]), PluginError> {
    let run_dir = norm3(run_dir_raw).unwrap_or([0.0, 0.0, 1.0]);
    let b_ortho = sub3(branch_dir_raw, scale3(run_dir, dot3(branch_dir_raw, run_dir)));
    let branch_dir = norm3(b_ortho).unwrap_or_else(|| orthonormal_frame(run_dir, 0.0).0);
    let s45 = std::f64::consts::FRAC_1_SQRT_2;
    let wye_dir = norm3(add3(scale3(run_dir, s45), scale3(branch_dir, s45))).unwrap_or(branch_dir);
    let neg_run = scale3(run_dir, -1.0);
    let is_equal = (main_od - branch_od).abs() < 0.5;

    // 1) 본관 직선(-c_lat .. +c_lat) + 45° 경사 분기관(center .. m_wye)
    create_sketch_on_normal(add3(center, scale3(run_dir, -c_lat)), run_dir, &format!("{body_name} RunSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_od * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;
    let out = run_cmd(
        "solid.extrude",
        json!({
            "distance": 2.0 * c_lat,
            "operation": "new",
            "body_name": body_name,
            "name": format!("{body_name} Run")
        }),
    )?;
    let actual = out
        .get("created_bodies")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_str())
        .unwrap_or(body_name)
        .to_string();

    create_sketch_on_normal(center, wye_dir, &format!("{body_name} WyeBrSk"))?;
    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": branch_od * 0.5 }))?;
    run_cmd("sketch.finish", json!({}))?;
    run_cmd(
        "solid.extrude",
        json!({
            "distance": m_wye,
            "operation": "join",
            "targets": [actual],
            "name": format!("{body_name} WyeBranch")
        }),
    )?;

    // 2) 단조 보강 칼라 + 테이퍼 용접 어깨
    if c_lat >= 20.0 && m_wye >= 25.0 {
        let run_reinf = (main_wt * 0.68).clamp(2.2, 6.5).min(main_od * 0.10);
        let run_body_od = main_od + run_reinf;
        let br_reinf = (branch_wt * 0.68).clamp(2.0, 6.0).min(branch_od * 0.10);
        let br_body_od = if is_equal {
            run_body_od
        } else {
            (branch_od + br_reinf).min(run_body_od - 0.2).max(branch_od + 1.0)
        };

        let run_stub = (c_lat * 0.16).clamp(4.0, 20.0);
        let run_taper = (c_lat * 0.12).clamp(3.0, 14.0);
        let run_half = (c_lat - run_stub - run_taper)
            .max(br_body_od * 0.65)
            .min(c_lat - 5.0);
        let run_t_len = c_lat - run_half - run_stub;
        if run_half > 2.0 && run_t_len >= 1.5 {
            create_sketch_on_normal(add3(center, scale3(run_dir, -run_half)), run_dir, &format!("{body_name} RunColSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": 2.0 * run_half,
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} RunCollar")
                }),
            )?;
            let deg = (((main_od - run_body_od) * 0.5) / run_t_len).atan().to_degrees();
            for (tag, orig, dir) in [
                ("RunShP", add3(center, scale3(run_dir, run_half)), run_dir),
                ("RunShN", add3(center, scale3(run_dir, -run_half)), neg_run),
            ] {
                create_sketch_on_normal(orig, dir, &format!("{body_name} {tag}Sk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": run_body_od * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": run_t_len,
                        "taper": format!("{deg:.4} deg"),
                        "operation": "join",
                        "targets": [actual],
                        "name": format!("{body_name} {tag}")
                    }),
                )?;
            }
        }

        let br_stub = (m_wye * 0.16).clamp(4.0, 20.0);
        let br_taper = (m_wye * 0.12).clamp(3.0, 14.0);
        let br_col_len = (m_wye - br_stub - br_taper)
            .max(main_od * 0.72)
            .min(m_wye - 5.0);
        let br_t_len = m_wye - br_col_len - br_stub;
        if br_col_len > main_od * 0.55 && br_t_len >= 1.5 {
            create_sketch_on_normal(center, wye_dir, &format!("{body_name} WyeColSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": br_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": br_col_len,
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} WyeCollar")
                }),
            )?;
            let deg = (((branch_od - br_body_od) * 0.5) / br_t_len).atan().to_degrees();
            create_sketch_on_normal(add3(center, scale3(wye_dir, br_col_len)), wye_dir, &format!("{body_name} WyeShSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": br_body_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": br_t_len,
                    "taper": format!("{deg:.4} deg"),
                    "operation": "join",
                    "targets": [actual],
                    "name": format!("{body_name} WyeShoulder")
                }),
            )?;
        }
    }

    // 3) 본관 관통 내경 + 45° 지관 내경 (center에서 출발하므로 원형 단면 전체가 본관 내경 안에 안전 수렴)
    if main_id > 0.5 {
        create_sketch_on_normal(add3(center, scale3(run_dir, -(c_lat + 2.0))), run_dir, &format!("{body_name} RunBoreSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_id * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": 2.0 * c_lat + 4.0,
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} RunBore")
            }),
        )?;
    }
    if branch_id > 0.5 {
        create_sketch_on_normal(center, wye_dir, &format!("{body_name} WyeBoreSk"))?;
        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": branch_id * 0.5 }))?;
        run_cmd("sketch.finish", json!({}))?;
        run_cmd(
            "solid.extrude",
            json!({
                "distance": m_wye + 2.0,
                "operation": "cut",
                "targets": [actual],
                "name": format!("{body_name} WyeBore")
            }),
        )?;
    }

    let wye_exit = add3(center, scale3(wye_dir, m_wye));
    Ok((actual, wye_dir, wye_exit))
}

// ============================================================================
// 파이프 끝단 이어 붙이기 · 규격 티(T) 분기 (`extend-pipe`: 직관 · 엘보 · 티 · 리듀서 · 캡 · 외벽 분기)
// ============================================================================
pub fn extend_pipe_entry(
    p: &UnifiedParams,
    lib_ctx: &mut PipingLibraryContext,
) -> Result<String, PluginError> {
    let sel = p
        .path_selection
        .as_ref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            invalid_input(
                "path_selection",
                tr_r!(
                    "이어 붙일 기존 파이프 끝단 면, 원형 모서리 또는 외벽 원통면을 뷰포트에서 선택해 주세요.",
                    "Please select an existing pipe end face, circular rim edge, or cylinder wall in the viewport."
                ),
            )
        })?;

    enum ExtendPick {
        PipeEnd {
            body: String,
            origin: [f64; 3],
            normal: [f64; 3],
            det_diam: Option<f64>,
            face_point: Option<[f64; 3]>,
        },
        PipeWall {
            body: String,
            axis_dir: [f64; 3],
            click_on_axis: [f64; 3],
            seg_start: [f64; 3],
            seg_end: [f64; 3],
            det_diam: f64,
        },
    }
    let picked_targets = resolve_pipe_targets(sel, "path_selection")?;
    let mut picks: Vec<ExtendPick> = Vec::new();
    for t in picked_targets {
        match t {
            PipePickTarget::PipeEnd {
                body,
                origin,
                outward_normal,
                detected_diameter_mm,
                face_point,
            } => picks.push(ExtendPick::PipeEnd {
                body,
                origin,
                normal: outward_normal,
                det_diam: detected_diameter_mm,
                face_point,
            }),
            PipePickTarget::PipeCylinder {
                body,
                axis_dir,
                detected_diameter_mm,
                click_on_axis,
                seg_start,
                seg_end,
            } => picks.push(ExtendPick::PipeWall {
                body,
                axis_dir,
                click_on_axis,
                seg_start,
                seg_end,
                det_diam: detected_diameter_mm,
            }),
            _ => {}
        }
    }
    if picks.is_empty() {
        return Err(invalid_input(
            "path_selection",
            tr_r!(
                "선택한 항목에서 파이프 끝단 면, 원형 끝단 모서리 또는 파이프 원통면을 찾을 수 없습니다.",
                "No pipe end face, circular rim edge, or pipe cylinder wall found in selection."
            ),
        ));
    }

    let std = parse_standard(&p.standard)?;
    let std_str = if std == Standard::Ks { "KS" } else { "ASME" };
    let (sch_field, sch) = resolve_schedule(std, p);
    let ext_type = p.extend_type.as_deref().unwrap_or("straight");
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let fallback_dn = parse_dn("dn", &p.dn, "50")?;
    let straight_len = p.straight_length.unwrap_or(500.0);
    let tee_branch_len = p.tee_branch_length.unwrap_or(0.0).max(0.0);
    let bend_angle_deg = p.bend_angle_deg.unwrap_or(0.0);
    let add_flange = p.add_end_flange.unwrap_or(false);
    let cut_main_tap = p.cut_existing_pipe.unwrap_or(true);
    let req_joint_mode = match p
        .joint_mode
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("none") | Some("off") => "none",
        Some("rigid") | Some("fixed") => "rigid",
        Some("cylindrical") | Some("drag") => "cylindrical",
        _ => "auto",
    };

    if (ext_type == "straight" || ext_type == "branch_tap") && straight_len <= 1.0 {
        return Err(invalid_input(
            "straight_length",
            tr_r!("연장/분기 직관 길이는 1mm보다 커야 합니다.", "Extension/branch pipe length must be greater than 1 mm."),
        ));
    }

    let mut created_bodies: Vec<String> = Vec::new();
    let mut resolved_dns: Vec<u16> = Vec::new();
    let mut main_pipe_tapped = false;
    let mut joints_created = 0usize;
    let mut last_tee_c: Option<f64> = None;
    let mut last_tee_m: Option<f64> = None;
    let mut resolved_ext_type = ext_type;
    let mut used_names = collect_existing_document_names();
    let mut cut_bodies: HashSet<String> = HashSet::new();

    for (idx, pick) in picks.into_iter().enumerate() {
        let tag = format!("Ext{}", idx + 1);
        let mut exit_info: Option<([f64; 3], [f64; 3], u16, f64)> = None;

        // 파이프 원통 외벽 클릭 시:
        // - `branch_tap` 명시 선택 → 기존 새들형 외벽 분기 지관(Branch Tap)
        // - `tee` 또는 기본값 → 표준 KS B 1522 / ASME B16.9 규격 티(T) 피팅 자동 삽입!
        if let ExtendPick::PipeWall {
            body: main_body,
            axis_dir,
            click_on_axis,
            seg_start,
            seg_end,
            det_diam,
        } = pick
        {
            let main_dn = if auto_dn {
                detect_dn_from_diameter(std, det_diam)
                    .map(|(auto_d, _)| auto_d)
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            let branch_dn = match p.branch_dn.as_deref() {
                None | Some("") | Some("same") => main_dn,
                Some(_) => parse_dn("branch_dn", &p.branch_dn, &main_dn.to_string())?,
            };
            let main_spec = find_pipe(std, main_dn, sch).ok_or_else(|| {
                invalid_input(
                    sch_field,
                    tr_r!(
                        format!("본관 규격({std:?} DN{main_dn} SCH {sch})이 데이터베이스에 없습니다."),
                        format!("Main pipe spec ({std:?} DN{main_dn} SCH {sch}) not found.")
                    ),
                )
            })?;
            let branch_spec = find_pipe(std, branch_dn, sch).ok_or_else(|| {
                invalid_input(
                    "branch_dn",
                    tr_r!(
                        format!("분기 지관 규격({std:?} DN{branch_dn} SCH {sch})이 데이터베이스에 없습니다."),
                        format!("Branch pipe spec ({std:?} DN{branch_dn} SCH {sch}) not found.")
                    ),
                )
            })?;
            if branch_spec.od > main_spec.od + 0.5 {
                return Err(invalid_input(
                    "branch_dn",
                    tr_r!(
                        format!("분기 지관(DN{branch_dn}, OD {:.1}mm)은 본관(DN{main_dn}, OD {:.1}mm)보다 클 수 없습니다.", branch_spec.od, main_spec.od),
                        format!("Branch pipe (DN{branch_dn}, OD {:.1}mm) cannot be larger than main pipe (DN{main_dn}, OD {:.1}mm).", branch_spec.od, main_spec.od)
                    ),
                ));
            }

            if ext_type != "branch_tap" {
                let kind_tag = match ext_type {
                    "cross" => "cross",
                    "wye45" => "wye45",
                    _ => "tee",
                };
                resolved_ext_type = kind_tag;
                resolved_dns.push(branch_dn);

                let main_od = main_spec.od;
                let main_id = main_spec.id();
                let b_od = branch_spec.od;
                let b_id = branch_spec.id();
                let base_c = find_fitting(main_dn)
                    .map(|f| f.tee_c)
                    .unwrap_or((main_od * 1.05).max(25.0));
                let base_m = tee_branch_m(main_dn, branch_dn, main_od);
                let c_run = if kind_tag == "wye45" {
                    (base_c * 1.35).max(main_od * 1.35)
                } else {
                    base_c
                };
                let m_branch = if kind_tag == "wye45" {
                    (base_m * 2.25).max(main_od * 2.35)
                } else {
                    base_m
                };
                last_tee_c = Some(c_run);
                last_tee_m = Some(m_branch);

                let is_equal = branch_dn == main_dn;
                let size_tag = if is_equal {
                    format!("DN{main_dn}")
                } else {
                    format!("DN{main_dn}xDN{branch_dn}")
                };
                let prefix_word = match kind_tag {
                    "cross" => "Cross",
                    "wye45" => "Wye45",
                    _ => "Tee",
                };
                let base_comp_label = format!("{prefix_word} {std_str} {size_tag} SCH{} [{tag}]", main_spec.sch);
                let comp_label = allocate_unique_prefix(
                    &base_comp_label,
                    &["PipeCutSk", "PipeSpoolCut"],
                    &mut used_names,
                );

                let seg_len = dist3(seg_start, seg_end);
                let mut tee_center = click_on_axis;
                if let Some(delta) = clamp_mid_pipe_cut_delta(
                    seg_start,
                    seg_end,
                    axis_dir,
                    click_on_axis,
                    -c_run,
                    c_run,
                ) {
                    if delta.abs() > 0.1 {
                        tee_center = add3(click_on_axis, scale3(axis_dir, delta));
                        log::log(
                            Level::Info,
                            &tr_r!(
                                format!("끝단·엘보 간섭 방지를 위해 {prefix_word} 삽입 위치를 {delta:+.1}mm 자동 보정했습니다."),
                                format!("Clamped {prefix_word} insertion position by {delta:+.1}mm to keep clear of pipe ends/elbows.")
                            ),
                        );
                    }
                    if cut_main_tap {
                        let target_pipe_body = if cut_bodies.contains(&main_body) {
                            find_split_pipe_body_containing(&main_body, tee_center)
                                .unwrap_or_else(|| main_body.clone())
                        } else {
                            main_body.clone()
                        };
                        cut_existing_pipe_at_frame(
                            &target_pipe_body,
                            tee_center,
                            axis_dir,
                            2.0 * c_run,
                            main_od + 6.0,
                            &comp_label,
                        )?;
                        cut_bodies.insert(main_body.clone());
                        main_pipe_tapped = true;
                    }
                } else if cut_main_tap {
                    log::log(
                        Level::Warn,
                        &tr_r!(
                            format!("선택한 파이프 구간 길이({seg_len:.1}mm)가 {prefix_word} 피팅 전장({:.1}mm)보다 짧아 자동 절단을 건너뜁니다.", 2.0 * c_run),
                            format!("Skipping auto-cut: pipe segment length ({seg_len:.1}mm) is shorter than {prefix_word} length ({:.1}mm).", 2.0 * c_run)
                        ),
                    );
                }

                let (branch_dir, _, _) = orthonormal_frame(axis_dir, bend_angle_deg);
                let eff_joint = if lib_ctx.is_preview {
                    "none"
                } else if req_joint_mode == "auto" {
                    "cylindrical"
                } else {
                    req_joint_mode
                };
                let use_joint = eff_joint != "none";
                let mut group_occs: Vec<u64> = Vec::new();

                let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };
                let (pn, desc) = match kind_tag {
                    "cross" => (
                        format!("FIT-CRS-{std_str}-{size_tag}-SCH{}", main_spec.sch),
                        format!("4-Way Cross {std_str} {size_tag} SCH{} (2C={:.0}mm, 2M={:.0}mm, {std_code})", main_spec.sch, 2.0 * c_run, 2.0 * m_branch),
                    ),
                    "wye45" => (
                        format!("FIT-WYE45-{std_str}-{size_tag}-SCH{}", main_spec.sch),
                        format!("45deg Lateral Wye {std_str} {size_tag} SCH{} (2C={:.0}mm, M={m_branch:.0}mm, {std_code})", main_spec.sch, 2.0 * c_run),
                    ),
                    _ => (
                        if is_equal {
                            format!("FIT-TEE-{std_str}-DN{main_dn}-SCH{}", main_spec.sch)
                        } else {
                            format!("FIT-RTEE-{std_str}-DN{main_dn}xDN{branch_dn}-SCH{}", main_spec.sch)
                        },
                        if is_equal {
                            format!("Equal Tee {std_str} DN{main_dn} SCH{} (2C={:.0}mm, {std_code})", main_spec.sch, 2.0 * c_run)
                        } else {
                            format!("Reducing Tee {std_str} DN{main_dn}xDN{branch_dn} SCH{} (2C={:.0}mm, M={m_branch:.0}mm, {std_code})", main_spec.sch, 2.0 * c_run)
                        },
                    ),
                };

                let comp_occ = lib_ctx.begin_parametric_component_with_bom_opts(
                    &comp_label,
                    &pn,
                    &desc,
                    std_code,
                    tr_r!("피팅", "Fitting"),
                    None,
                    None,
                    !use_joint,
                )?;
                let comp_id = comp_occ.map(|(cid, _)| cid);
                let tee_occ = comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

                let (actual_tee, out_branch_dir, mut branch_exit) = match kind_tag {
                    "cross" => {
                        let b = build_forged_cross_solid(
                            tee_center,
                            axis_dir,
                            branch_dir,
                            main_od,
                            main_id,
                            main_spec.wt,
                            b_od,
                            b_id,
                            branch_spec.wt,
                            c_run,
                            m_branch,
                            &comp_label,
                        )?;
                        (b, branch_dir, add3(tee_center, scale3(branch_dir, m_branch)))
                    }
                    "wye45" => build_forged_wye45_solid(
                        tee_center,
                        axis_dir,
                        branch_dir,
                        main_od,
                        main_id,
                        main_spec.wt,
                        b_od,
                        b_id,
                        branch_spec.wt,
                        c_run,
                        m_branch,
                        &comp_label,
                    )?,
                    _ => {
                        let b = build_forged_tee_solid(
                            tee_center,
                            axis_dir,
                            branch_dir,
                            main_od,
                            main_id,
                            main_spec.wt,
                            b_od,
                            b_id,
                            branch_spec.wt,
                            c_run,
                            m_branch,
                            &comp_label,
                            None,
                        )?;
                        (b, branch_dir, add3(tee_center, scale3(branch_dir, m_branch)))
                    }
                };
                lib_ctx.apply_material_to_body(&actual_tee)?;
                lib_ctx.finish_parametric_component(comp_id);
                created_bodies.push(actual_tee);
                if let Some(oid) = tee_occ {
                    group_occs.push(oid);
                }

                if tee_branch_len > 1.0 {
                    let br_base = format!("Pipe {std_str} DN{branch_dn} SCH{} L{tee_branch_len:.0} [{tag}Br]", branch_spec.sch);
                    let br_label = allocate_unique_prefix(&br_base, &[], &mut used_names);
                    let br_pn = format!("PIPE-{std_str}-DN{branch_dn}-SCH{}-L{tee_branch_len:.0}", branch_spec.sch);
                    let pipe_std_code = if std == Standard::Asme { "ASME B36.10" } else { "KS D 3507 (SPP)" };
                    let br_desc = format!("Pipe {std_str} DN{branch_dn} SCH{} L{tee_branch_len:.0}mm ({pipe_std_code})", branch_spec.sch);
                    let br_co = lib_ctx.begin_parametric_component_with_bom_opts(
                        &br_label,
                        &br_pn,
                        &br_desc,
                        pipe_std_code,
                        tr_r!("배관", "Pipe"),
                        None,
                        None,
                        !use_joint,
                    )?;
                    let br_cid = br_co.map(|(cid, _)| cid);
                    let br_occ = br_co.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

                    create_sketch_on_normal(branch_exit, out_branch_dir, &format!("{br_label} OutSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_od * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    let br_out = run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": tee_branch_len,
                            "operation": "new",
                            "body_name": br_label,
                            "name": format!("{br_label} Outer")
                        }),
                    )?;
                    let actual_br = br_out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&br_label)
                        .to_string();
                    if b_id > 0.5 {
                        let cut_orig = add3(branch_exit, scale3(out_branch_dir, -1.0));
                        create_sketch_on_normal(cut_orig, out_branch_dir, &format!("{br_label} BoreSk"))?;
                        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_id * 0.5 }))?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": tee_branch_len + 2.0,
                                "operation": "cut",
                                "targets": [actual_br],
                                "name": format!("{br_label} Bore")
                            }),
                        )?;
                    }
                    lib_ctx.apply_material_to_body(&actual_br)?;
                    lib_ctx.finish_parametric_component(br_cid);
                    created_bodies.push(actual_br);
                    if let Some(oid) = br_occ {
                        group_occs.push(oid);
                    }
                    branch_exit = add3(branch_exit, scale3(out_branch_dir, tee_branch_len));
                }

                if add_flange {
                    let (ftype, facing) = match std {
                        Standard::Ks => (
                            p.flange_type_ks.as_deref().unwrap_or("so"),
                            p.facing.as_deref().unwrap_or("rf"),
                        ),
                        Standard::Asme => (
                            p.flange_type_asme.as_deref().unwrap_or("wn"),
                            p.facing.as_deref().unwrap_or("rf"),
                        ),
                    };
                    let (rating_field, rating) = match std {
                        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
                        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
                    };
                    if find_flange(std, rating, branch_dn).is_none() {
                        return Err(invalid_input(
                            rating_field,
                            tr_r!(format!("끝단 플랜지 규격({std:?} {rating} DN{branch_dn})이 없습니다."), format!("End flange spec ({std:?} {rating} DN{branch_dn}) not found.")),
                        ));
                    }
                    let flg_anchor = PathAnchor::OriginNormal {
                        origin: branch_exit,
                        normal: out_branch_dir,
                    };
                    let (fb, fl_occ) = attach_flange_on_path_end_placed(
                        std,
                        branch_dn,
                        p,
                        ftype,
                        facing,
                        &flg_anchor,
                        -1.0,
                        0.0,
                        b_id,
                        None,
                        &format!("Flange {std_str} {rating} DN{branch_dn} {}-{} [{tag}]", ftype.to_uppercase(), facing.to_uppercase()),
                        !use_joint,
                        lib_ctx,
                    )?;
                    created_bodies.push(fb);
                    if let Some(oid) = fl_occ {
                        group_occs.push(oid);
                    }
                }

                if use_joint {
                    if let Some(t_occ) = tee_occ {
                        let host_occ = find_occurrence_for_body(&main_body);
                        let joint_ok = if eff_joint == "cylindrical" {
                            let t_cur = dot3(sub3(tee_center, seg_start), axis_dir);
                            let lo = -((t_cur - c_run).max(0.0));
                            let hi = ((seg_len - t_cur) - c_run).max(0.0);
                            create_cylindrical_joint_along_axis(
                                host_occ,
                                t_occ,
                                tee_center,
                                axis_dir,
                                Some((lo, hi)),
                                &format!("{comp_label} SlideSpin"),
                            )
                        } else {
                            create_rigid_joint_on_face(
                                host_occ,
                                t_occ,
                                None,
                                tee_center,
                                axis_dir,
                                &format!("{comp_label} Rigid"),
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
                continue;
            }

            resolved_ext_type = "branch_tap";
            resolved_dns.push(branch_dn);

            let main_od = main_spec.od;
            let main_id = main_spec.id();
            let b_od = branch_spec.od;
            let b_id = branch_spec.id();
            let branch_len = straight_len.max(main_od * 0.5 + 25.0);

            // 본관 직선 끝단/엘보 간섭 방지를 위한 안전 위치 클램핑
            let seg_len = crate::path::dist3(seg_start, seg_end);
            let min_margin = b_od * 0.5 + 3.0;
            let tap_origin = if seg_len > min_margin * 2.0 + 2.0 {
                let t_raw = crate::path::dot3(crate::path::sub3(click_on_axis, seg_start), axis_dir);
                let t_safe = t_raw.clamp(min_margin, seg_len - min_margin);
                add3(seg_start, scale3(axis_dir, t_safe))
            } else {
                click_on_axis
            };

            let (branch_dir, _, _) = orthonormal_frame(axis_dir, bend_angle_deg);

            let base_comp_label = format!(
                "BranchTap {std_str} DN{main_dn}xDN{branch_dn} SCH{} L{branch_len:.0} [{tag}]",
                branch_spec.sch
            );
            let comp_label = allocate_unique_prefix(
                &base_comp_label,
                &["MainTapSk", "MainTapHole"],
                &mut used_names,
            );
            let pn = format!(
                "TAP-{std_str}-DN{main_dn}xDN{branch_dn}-SCH{}-L{branch_len:.0}",
                branch_spec.sch
            );
            let std_code = if std == Standard::Asme { "ASME B36.10" } else { "KS D 3507 (SPP)" };
            let desc = format!(
                "Branch Tap {std_str} DN{main_dn}xDN{branch_dn} SCH{} L={branch_len:.0}mm ({std_code})",
                branch_spec.sch
            );
            let comp_id = lib_ctx.begin_parametric_component_with_bom(
                &comp_label,
                &pn,
                &desc,
                std_code,
                tr_r!("피팅", "Fitting"),
                None,
                None,
            )?;

            // 1) 분기 지관 외경 원통 생성 (본관 중심선에서 branch_dir 방향)
            create_sketch_on_normal(tap_origin, branch_dir, &format!("{comp_label} OutSk"))?;
            run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_od * 0.5 }))?;
            run_cmd("sketch.finish", json!({}))?;
            let out = run_cmd(
                "solid.extrude",
                json!({
                    "distance": branch_len,
                    "operation": "new",
                    "body_name": comp_label,
                    "name": format!("{comp_label} Outer")
                }),
            )?;
            let actual = out
                .get("created_bodies")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or(&comp_label)
                .to_string();

            // 2) 본관 내경(main_id) 기준 새들(saddle) 절삭으로 지관이 본관 유로를 막지 않도록 정리
            if main_id > 1.0 {
                let saddle_start = add3(tap_origin, scale3(axis_dir, -(b_od * 0.5 + 5.0)));
                create_sketch_on_normal(saddle_start, axis_dir, &format!("{comp_label} SaddleSk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": main_id * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": b_od + 10.0,
                        "operation": "cut",
                        "targets": [actual],
                        "name": format!("{comp_label} SaddleCut")
                    }),
                )?;
            }

            // 3) 분기 지관 내경 관통
            if b_id > 0.5 {
                let bore_start = add3(tap_origin, scale3(branch_dir, -1.0));
                create_sketch_on_normal(bore_start, branch_dir, &format!("{comp_label} BoreSk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_id * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": branch_len + 2.0,
                        "operation": "cut",
                        "targets": [actual],
                        "name": format!("{comp_label} Bore")
                    }),
                )?;
            }

            lib_ctx.apply_material_to_body(&actual)?;
            lib_ctx.finish_parametric_component(comp_id);
            created_bodies.push(actual);

            // 4) 기존 본관 외벽에 분기 유로 홀 관통 (선택 시)
            if cut_main_tap && b_id > 0.5 {
                let safe_tap = unique_root_prefix(&comp_label, &["MainTapSk", "MainTapHole"]);
                let tap_sk = format!("{safe_tap} MainTapSk");
                create_sketch_on_normal(tap_origin, branch_dir, &tap_sk)?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_id * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": main_od * 0.65,
                        "operation": "cut",
                        "targets": [main_body],
                        "name": format!("{safe_tap} MainTapHole")
                    }),
                )?;
                crate::path::hide_browser_items(&[&tap_sk]);
                main_pipe_tapped = true;
            }

            exit_info = Some((
                add3(tap_origin, scale3(branch_dir, branch_len)),
                branch_dir,
                branch_dn,
                b_id,
            ));

            if add_flange {
                if let Some((exit_origin, exit_normal, exit_dn, exit_id)) = exit_info {
                    let (ftype, facing) = match std {
                        Standard::Ks => (
                            p.flange_type_ks.as_deref().unwrap_or("so"),
                            p.facing.as_deref().unwrap_or("rf"),
                        ),
                        Standard::Asme => (
                            p.flange_type_asme.as_deref().unwrap_or("wn"),
                            p.facing.as_deref().unwrap_or("rf"),
                        ),
                    };
                    let (rating_field, rating) = match std {
                        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
                        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
                    };
                    if find_flange(std, rating, exit_dn).is_none() {
                        return Err(invalid_input(
                            rating_field,
                            tr_r!(format!("끝단 플랜지 규격({std:?} {rating} DN{exit_dn})이 없습니다."), format!("End flange spec ({std:?} {rating} DN{exit_dn}) not found.")),
                        ));
                    }
                    let flg_anchor = PathAnchor::OriginNormal {
                        origin: exit_origin,
                        normal: exit_normal,
                    };
                    let fb = attach_flange_on_path_end(
                        std,
                        exit_dn,
                        p,
                        ftype,
                        facing,
                        &flg_anchor,
                        -1.0,
                        0.0,
                        exit_id,
                        None,
                        &format!("Flange {std_str} {rating} DN{exit_dn} {}-{} [{tag}]", ftype.to_uppercase(), facing.to_uppercase()),
                        lib_ctx,
                    )?;
                    created_bodies.push(fb);
                }
            }
            continue;
        }

        let ExtendPick::PipeEnd {
            body: end_body,
            origin,
            normal,
            det_diam,
            face_point,
        } = pick
        else {
            continue;
        };
        if ext_type == "branch_tap" {
            return Err(invalid_input(
                "path_selection",
                tr_r!(
                    "외벽 분기(Branch Tap)는 파이프 끝단이 아닌 기존 파이프 원통 외벽을 선택해 주세요.",
                    "Branch Tap requires picking an existing pipe cylinder wall, not a pipe end face."
                ),
            ));
        }
        let dn = if auto_dn {
            if let Some(d_mm) = det_diam {
                if let Some((auto_d, kind)) = detect_dn_from_diameter(std, d_mm) {
                    log::log(
                        Level::Info,
                        &tr_r!(
                            format!("파이프 끝단 {kind} Ø{d_mm:.1}mm 감지 → DN{auto_d} 자동 적용"),
                            format!("Detected pipe end {kind} Ø{d_mm:.1}mm → auto-selected DN{auto_d}")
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

        let pspec = find_pipe(std, dn, sch).ok_or_else(|| {
            invalid_input(
                sch_field,
                tr_r!(
                    format!("배관 규격({std:?} DN{dn} SCH {sch})이 데이터베이스에 없습니다."),
                    format!("Pipe spec ({std:?} DN{dn} SCH {sch}) not found in database.")
                ),
            )
        })?;
        let od = pspec.od;
        let id = pspec.id();
        let wt = pspec.wt;

        match ext_type {
            "straight" => {
                let base_label = format!("Pipe {std_str} DN{dn} SCH{} L{straight_len:.0} [{tag}]", pspec.sch);
                let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);
                let pn = format!("PIPE-{std_str}-DN{dn}-SCH{}-L{straight_len:.0}", pspec.sch);
                let std_code = if std == Standard::Asme { "ASME B36.10" } else { "KS D 3507 (SPP)" };
                let desc = format!("Pipe {std_str} DN{dn} SCH{} L{straight_len:.0}mm ({std_code})", pspec.sch);
                let comp_id = lib_ctx.begin_parametric_component_with_bom(
                    &comp_label,
                    &pn,
                    &desc,
                    std_code,
                    tr_r!("배관", "Pipe"),
                    None,
                    None,
                )?;

                create_sketch_on_normal(origin, normal, &format!("{comp_label} OutSk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                let out = run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": straight_len,
                        "operation": "new",
                        "body_name": comp_label,
                        "name": format!("{comp_label} Outer")
                    }),
                )?;
                let actual = out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&comp_label)
                    .to_string();

                if id > 0.5 {
                    let cut_orig = add3(origin, scale3(normal, -1.0));
                    create_sketch_on_normal(cut_orig, normal, &format!("{comp_label} BoreSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": straight_len + 2.0,
                            "operation": "cut",
                            "targets": [actual],
                            "name": format!("{comp_label} Bore")
                        }),
                    )?;
                }

                lib_ctx.apply_material_to_body(&actual)?;
                lib_ctx.finish_parametric_component(comp_id);
                created_bodies.push(actual);
                exit_info = Some((add3(origin, scale3(normal, straight_len)), normal, dn, id));
            }

            "elbow90" | "elbow45" => {
                let is_90 = ext_type == "elbow90";
                let fit = find_fitting(dn).ok_or_else(|| {
                    invalid_input("dn", tr_r!(format!("DN{dn} 표준 엘보 규격이 없습니다."), format!("No standard elbow data for DN{dn}.")))
                })?;
                let rad_mode = p.elbow_radius.as_deref().unwrap_or("lr");
                let r_bend = match rad_mode {
                    "sr" => {
                        if is_90 {
                            fit.sr_radius.ok_or_else(|| {
                                invalid_input(
                                    "elbow_radius",
                                    tr_r!(format!("DN{dn} 숏 엘보(1.0D) 규격이 없습니다. 롱 엘보(1.5D)를 선택하세요."), format!("No SR (1.0D) elbow for DN{dn}. Use LR (1.5D).")),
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
                                tr_r!(
                                    format!("사용자 지정 엘보 반경 R({req_r:.1}mm)은 배관 외경 반지름보다 커야 합니다(DN{dn} 최소 R ≥ {min_r:.0}mm)."),
                                    format!("Custom elbow radius R ({req_r:.1}mm) must exceed pipe outer radius (DN{dn} minimum R ≥ {min_r:.0}mm).")
                                ),
                            ));
                        }
                        req_r
                    }
                    _ => fit.lr_radius,
                };
                let angle_deg = if is_90 { 90.0_f64 } else { 45.0_f64 };
                let rad_tag = match rad_mode {
                    "sr" => "SR".to_string(),
                    "custom" => format!("R{r_bend:.0}"),
                    _ => "LR".to_string(),
                };
                let base_label = format!("Elbow{} {rad_tag} {std_str} DN{dn} SCH{} [{tag}]", angle_deg as u16, pspec.sch);
                let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);
                let pn = format!("ELB{}-{rad_tag}-{std_str}-DN{dn}-SCH{}", angle_deg as u16, pspec.sch);
                let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };
                let desc = format!("Elbow {}deg {rad_tag} {std_str} DN{dn} SCH{} ({std_code})", angle_deg as u16, pspec.sch);

                let comp_id = lib_ctx.begin_parametric_component_with_bom(
                    &comp_label,
                    &pn,
                    &desc,
                    std_code,
                    tr_r!("피팅", "Fitting"),
                    None,
                    None,
                )?;

                // (bend_dir, _, pipe_n): bend_angle_deg == 0°이면 수평 파이프 기준 위쪽(+Z)으로 꺾임
                let (bend_dir, _, pipe_n) = orthonormal_frame(normal, bend_angle_deg);
                let path_sk = format!("{comp_label} PathSk");
                create_sketch_on_frame(origin, bend_dir, pipe_n, &path_sk)?;
                let arc_res = run_cmd(
                    "sketch.arc.center_point",
                    json!({
                        "sketch": path_sk,
                        "center": [r_bend, 0.0],
                        "start": [0.0, 0.0],
                        "sweep": -angle_deg
                    }),
                )?;
                run_cmd("sketch.finish", json!({}))?;
                let arc_id = arc_res
                    .get("curves")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or("a1");

                let pipe_args = if wt > 0.2 && id > 0.5 {
                    json!({
                        "path_sketch": path_sk,
                        "path": [arc_id],
                        "diameter": od,
                        "wall": wt,
                        "operation": "new",
                        "body_name": comp_label,
                        "name": format!("{comp_label} Sweep")
                    })
                } else {
                    json!({
                        "path_sketch": path_sk,
                        "path": [arc_id],
                        "diameter": od,
                        "operation": "new",
                        "body_name": comp_label,
                        "name": format!("{comp_label} Sweep")
                    })
                };
                let out = run_cmd("solid.pipe", pipe_args)?;
                crate::path::hide_browser_items(&[&path_sk]);
                let actual = out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&comp_label)
                    .to_string();

                lib_ctx.apply_material_to_body(&actual)?;
                lib_ctx.finish_parametric_component(comp_id);
                created_bodies.push(actual);

                let rad = angle_deg.to_radians();
                let (s, c) = rad.sin_cos();
                let exit_origin = add3(
                    origin,
                    add3(scale3(pipe_n, r_bend * s), scale3(bend_dir, r_bend * (1.0 - c))),
                );
                let exit_normal = add3(scale3(pipe_n, c), scale3(bend_dir, s));
                exit_info = Some((exit_origin, exit_normal, dn, id));
            }

            "tee" | "cross" | "wye45" => {
                let kind_tag = ext_type;
                let branch_dn = match p.branch_dn.as_deref() {
                    None | Some("") | Some("same") => dn,
                    Some(_) => parse_dn("branch_dn", &p.branch_dn, &dn.to_string())?,
                };
                let branch_spec = find_pipe(std, branch_dn, sch).ok_or_else(|| {
                    invalid_input(
                        "branch_dn",
                        tr_r!(
                            format!("분기 지관 규격({std:?} DN{branch_dn} SCH {sch})이 데이터베이스에 없습니다."),
                            format!("Branch pipe spec ({std:?} DN{branch_dn} SCH {sch}) not found.")
                        ),
                    )
                })?;
                if branch_spec.od > od + 0.5 {
                    return Err(invalid_input(
                        "branch_dn",
                        tr_r!(
                            format!("분기 지관(DN{branch_dn}, OD {:.1}mm)은 본관(DN{dn}, OD {od:.1}mm)보다 클 수 없습니다.", branch_spec.od),
                            format!("Branch pipe (DN{branch_dn}, OD {:.1}mm) cannot be larger than main pipe (DN{dn}, OD {od:.1}mm).", branch_spec.od)
                        ),
                    ));
                }
                let b_od = branch_spec.od;
                let b_id = branch_spec.id();
                let base_c = find_fitting(dn)
                    .map(|f| f.tee_c)
                    .unwrap_or((od * 1.05).max(25.0));
                let base_m = tee_branch_m(dn, branch_dn, od);
                let c_run = if kind_tag == "wye45" {
                    (base_c * 1.35).max(od * 1.35)
                } else {
                    base_c
                };
                let m_branch = if kind_tag == "wye45" {
                    (base_m * 2.25).max(od * 2.35)
                } else {
                    base_m
                };
                last_tee_c = Some(c_run);
                last_tee_m = Some(m_branch);

                let tee_center = add3(origin, scale3(normal, c_run));
                let (branch_dir, _, _) = orthonormal_frame(normal, bend_angle_deg);
                let eff_joint = if lib_ctx.is_preview {
                    "none"
                } else if req_joint_mode == "auto" {
                    "rigid"
                } else {
                    req_joint_mode
                };
                let use_joint = eff_joint != "none";
                let mut group_occs: Vec<u64> = Vec::new();

                let is_equal = branch_dn == dn;
                let size_tag = if is_equal {
                    format!("DN{dn}")
                } else {
                    format!("DN{dn}xDN{branch_dn}")
                };
                let prefix_word = match kind_tag {
                    "cross" => "Cross",
                    "wye45" => "Wye45",
                    _ => "Tee",
                };
                let base_label = format!("{prefix_word} {std_str} {size_tag} SCH{} [{tag}]", pspec.sch);
                let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);
                let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };
                let (pn, desc) = match kind_tag {
                    "cross" => (
                        format!("FIT-CRS-{std_str}-{size_tag}-SCH{}", pspec.sch),
                        format!("4-Way Cross {std_str} {size_tag} SCH{} (2C={:.0}mm, 2M={:.0}mm, {std_code})", pspec.sch, 2.0 * c_run, 2.0 * m_branch),
                    ),
                    "wye45" => (
                        format!("FIT-WYE45-{std_str}-{size_tag}-SCH{}", pspec.sch),
                        format!("45deg Lateral Wye {std_str} {size_tag} SCH{} (2C={:.0}mm, M={m_branch:.0}mm, {std_code})", pspec.sch, 2.0 * c_run),
                    ),
                    _ => (
                        if is_equal {
                            format!("FIT-TEE-{std_str}-DN{dn}-SCH{}", pspec.sch)
                        } else {
                            format!("FIT-RTEE-{std_str}-DN{dn}xDN{branch_dn}-SCH{}", pspec.sch)
                        },
                        if is_equal {
                            format!("Equal Tee {std_str} DN{dn} SCH{} (2C={:.0}mm, {std_code})", pspec.sch, 2.0 * c_run)
                        } else {
                            format!("Reducing Tee {std_str} DN{dn}xDN{branch_dn} SCH{} (2C={:.0}mm, M={m_branch:.0}mm, {std_code})", pspec.sch, 2.0 * c_run)
                        },
                    ),
                };

                let comp_occ = lib_ctx.begin_parametric_component_with_bom_opts(
                    &comp_label,
                    &pn,
                    &desc,
                    std_code,
                    tr_r!("피팅", "Fitting"),
                    None,
                    None,
                    !use_joint,
                )?;
                let comp_id = comp_occ.map(|(cid, _)| cid);
                let tee_occ = comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

                let (actual_tee, out_branch_dir, mut branch_exit) = match kind_tag {
                    "cross" => {
                        let b = build_forged_cross_solid(
                            tee_center,
                            normal,
                            branch_dir,
                            od,
                            id,
                            wt,
                            b_od,
                            b_id,
                            branch_spec.wt,
                            c_run,
                            m_branch,
                            &comp_label,
                        )?;
                        (b, branch_dir, add3(tee_center, scale3(branch_dir, m_branch)))
                    }
                    "wye45" => build_forged_wye45_solid(
                        tee_center,
                        normal,
                        branch_dir,
                        od,
                        id,
                        wt,
                        b_od,
                        b_id,
                        branch_spec.wt,
                        c_run,
                        m_branch,
                        &comp_label,
                    )?,
                    _ => {
                        let b = build_forged_tee_solid(
                            tee_center,
                            normal,
                            branch_dir,
                            od,
                            id,
                            wt,
                            b_od,
                            b_id,
                            branch_spec.wt,
                            c_run,
                            m_branch,
                            &comp_label,
                            None,
                        )?;
                        (b, branch_dir, add3(tee_center, scale3(branch_dir, m_branch)))
                    }
                };
                lib_ctx.apply_material_to_body(&actual_tee)?;
                lib_ctx.finish_parametric_component(comp_id);
                created_bodies.push(actual_tee);
                if let Some(oid) = tee_occ {
                    group_occs.push(oid);
                }

                if tee_branch_len > 1.0 {
                    let br_base = format!("Pipe {std_str} DN{branch_dn} SCH{} L{tee_branch_len:.0} [{tag}Br]", branch_spec.sch);
                    let br_label = allocate_unique_prefix(&br_base, &[], &mut used_names);
                    let br_pn = format!("PIPE-{std_str}-DN{branch_dn}-SCH{}-L{tee_branch_len:.0}", branch_spec.sch);
                    let pipe_std_code = if std == Standard::Asme { "ASME B36.10" } else { "KS D 3507 (SPP)" };
                    let br_desc = format!("Pipe {std_str} DN{branch_dn} SCH{} L{tee_branch_len:.0}mm ({pipe_std_code})", branch_spec.sch);
                    let br_co = lib_ctx.begin_parametric_component_with_bom_opts(
                        &br_label,
                        &br_pn,
                        &br_desc,
                        pipe_std_code,
                        tr_r!("배관", "Pipe"),
                        None,
                        None,
                        !use_joint,
                    )?;
                    let br_cid = br_co.map(|(cid, _)| cid);
                    let br_occ = br_co.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

                    create_sketch_on_normal(branch_exit, out_branch_dir, &format!("{br_label} OutSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_od * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    let br_out = run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": tee_branch_len,
                            "operation": "new",
                            "body_name": br_label,
                            "name": format!("{br_label} Outer")
                        }),
                    )?;
                    let actual_br = br_out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&br_label)
                        .to_string();
                    if b_id > 0.5 {
                        let cut_orig = add3(branch_exit, scale3(out_branch_dir, -1.0));
                        create_sketch_on_normal(cut_orig, out_branch_dir, &format!("{br_label} BoreSk"))?;
                        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": b_id * 0.5 }))?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": tee_branch_len + 2.0,
                                "operation": "cut",
                                "targets": [actual_br],
                                "name": format!("{br_label} Bore")
                            }),
                        )?;
                    }
                    lib_ctx.apply_material_to_body(&actual_br)?;
                    lib_ctx.finish_parametric_component(br_cid);
                    created_bodies.push(actual_br);
                    if let Some(oid) = br_occ {
                        group_occs.push(oid);
                    }
                    branch_exit = add3(branch_exit, scale3(out_branch_dir, tee_branch_len));
                }

                if add_flange {
                    let (ftype, facing) = match std {
                        Standard::Ks => (
                            p.flange_type_ks.as_deref().unwrap_or("so"),
                            p.facing.as_deref().unwrap_or("rf"),
                        ),
                        Standard::Asme => (
                            p.flange_type_asme.as_deref().unwrap_or("wn"),
                            p.facing.as_deref().unwrap_or("rf"),
                        ),
                    };
                    let (rating_field, rating) = match std {
                        Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
                        Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
                    };
                    if find_flange(std, rating, branch_dn).is_none() {
                        return Err(invalid_input(
                            rating_field,
                            tr_r!(format!("끝단 플랜지 규격({std:?} {rating} DN{branch_dn})이 없습니다."), format!("End flange spec ({std:?} {rating} DN{branch_dn}) not found.")),
                        ));
                    }
                    let flg_anchor = PathAnchor::OriginNormal {
                        origin: branch_exit,
                        normal: out_branch_dir,
                    };
                    let (fb, fl_occ) = attach_flange_on_path_end_placed(
                        std,
                        branch_dn,
                        p,
                        ftype,
                        facing,
                        &flg_anchor,
                        -1.0,
                        0.0,
                        b_id,
                        None,
                        &format!("Flange {std_str} {rating} DN{branch_dn} {}-{} [{tag}]", ftype.to_uppercase(), facing.to_uppercase()),
                        !use_joint,
                        lib_ctx,
                    )?;
                    created_bodies.push(fb);
                    if let Some(oid) = fl_occ {
                        group_occs.push(oid);
                    }
                }

                if use_joint {
                    if let Some(t_occ) = tee_occ {
                        let host_occ = find_occurrence_for_body(&end_body);
                        let joint_ok = if eff_joint == "cylindrical" {
                            create_cylindrical_joint_along_axis(
                                host_occ,
                                t_occ,
                                tee_center,
                                normal,
                                None,
                                &format!("{comp_label} SlideSpin"),
                            )
                        } else {
                            create_rigid_joint_on_face(
                                host_occ,
                                t_occ,
                                face_point,
                                origin,
                                normal,
                                &format!("{comp_label} Rigid"),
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

            "reducer" => {
                let dn2 = parse_dn("reducer_dn2", &p.reducer_dn2, "40")?;
                if dn2 == dn {
                    return Err(invalid_input(
                        "reducer_dn2",
                        tr_r!(format!("리듀서 출구 관경(DN{dn2})은 입구 관경(DN{dn})과 달라야 합니다."), format!("Reducer outlet size (DN{dn2}) must differ from inlet size (DN{dn}).")),
                    ));
                }
                let pspec2 = find_pipe(std, dn2, sch).ok_or_else(|| {
                    invalid_input(
                        "reducer_dn2",
                        tr_r!(format!("리듀서 출구 규격({std:?} DN{dn2} SCH {sch})이 데이터베이스에 없습니다."), format!("Reducer outlet spec ({std:?} DN{dn2} SCH {sch}) not found.")),
                    )
                })?;
                let max_dn = dn.max(dn2);
                let h_total = find_fitting(max_dn).map(|f| f.red_h).unwrap_or(76.0).max(20.0);
                let od2 = pspec2.od;
                let id2 = pspec2.id();
                let red_kind = p.reducer_kind.as_deref().unwrap_or("concentric");
                let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };

                if red_kind == "eccentric_bop" || red_kind == "eccentric_top" {
                    let is_bop = red_kind == "eccentric_bop";
                    let flat_tag = if is_bop { "BOP" } else { "TOP" };
                    let (up_dir, _, _) = orthonormal_frame(normal, bend_angle_deg);
                    let flat_dir = if is_bop { scale3(up_dir, -1.0) } else { up_dir };
                    let base_label = format!("EccReducer {flat_tag} {std_str} DN{dn}xDN{dn2} SCH{} [{tag}]", pspec.sch);
                    let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);
                    let pn = format!("ERED-{std_str}-DN{dn}xDN{dn2}-{flat_tag}-SCH{}", pspec.sch);
                    let desc = format!("Eccentric Reducer ({flat_tag}) {std_str} DN{dn}xDN{dn2} SCH{} ({std_code})", pspec.sch);
                    let comp_id = lib_ctx.begin_parametric_component_with_bom(
                        &comp_label,
                        &pn,
                        &desc,
                        std_code,
                        tr_r!("피팅", "Fitting"),
                        None,
                        None,
                    )?;
                    let (actual, outlet_center) = build_eccentric_reducer_solid(
                        origin,
                        normal,
                        flat_dir,
                        od,
                        id,
                        od2,
                        id2,
                        h_total,
                        &comp_label,
                    )?;
                    lib_ctx.apply_material_to_body(&actual)?;
                    lib_ctx.finish_parametric_component(comp_id);
                    created_bodies.push(actual);
                    exit_info = Some((outlet_center, normal, dn2, id2));
                } else {
                    let t_end = (h_total * 0.15).clamp(5.0, 25.0);
                    let h_cone = (h_total - 2.0 * t_end).max(5.0);

                    let base_label = format!("Reducer {std_str} DN{dn}xDN{dn2} SCH{} [{tag}]", pspec.sch);
                    let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);
                    let pn = format!("RED-{std_str}-DN{dn}xDN{dn2}-SCH{}", pspec.sch);
                    let desc = format!("Concentric Reducer {std_str} DN{dn}xDN{dn2} SCH{} ({std_code})", pspec.sch);
                    let comp_id = lib_ctx.begin_parametric_component_with_bom(
                        &comp_label,
                        &pn,
                        &desc,
                        std_code,
                        tr_r!("피팅", "Fitting"),
                        None,
                        None,
                    )?;

                    let cone_orig = add3(origin, scale3(normal, t_end));
                    let out_orig = add3(origin, scale3(normal, t_end + h_cone));

                    // 1) 입구 직관부
                    create_sketch_on_normal(origin, normal, &format!("{comp_label} InSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    let out = run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": t_end,
                            "operation": "new",
                            "body_name": comp_label,
                            "name": format!("{comp_label} Inlet")
                        }),
                    )?;
                    let actual = out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&comp_label)
                        .to_string();

                    // 2) 원뿔 테이퍼부
                    let outer_taper_deg = (((od2 - od) * 0.5) / h_cone).atan().to_degrees();
                    create_sketch_on_normal(cone_orig, normal, &format!("{comp_label} ConeSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": h_cone,
                            "taper": format!("{outer_taper_deg:.4} deg"),
                            "operation": "join",
                            "targets": [actual],
                            "name": format!("{comp_label} Cone")
                        }),
                    )?;

                    // 3) 출구 직관부
                    create_sketch_on_normal(out_orig, normal, &format!("{comp_label} OutSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od2 * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": t_end,
                            "operation": "join",
                            "targets": [actual],
                            "name": format!("{comp_label} Outlet")
                        }),
                    )?;

                    // 4) 내경 관통 (입구 + 테이퍼 + 출구)
                    if id > 0.5 && id2 > 0.5 {
                        let cut_in_orig = add3(origin, scale3(normal, -1.0));
                        create_sketch_on_normal(cut_in_orig, normal, &format!("{comp_label} BoreInSk"))?;
                        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id * 0.5 }))?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": t_end + 1.5,
                                "operation": "cut",
                                "targets": [actual],
                                "name": format!("{comp_label} BoreIn")
                            }),
                        )?;

                        let inner_taper_deg = (((id2 - id) * 0.5) / h_cone).atan().to_degrees();
                        create_sketch_on_normal(cone_orig, normal, &format!("{comp_label} BoreConeSk"))?;
                        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id * 0.5 }))?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": h_cone + 0.5,
                                "taper": format!("{inner_taper_deg:.4} deg"),
                                "operation": "cut",
                                "targets": [actual],
                                "name": format!("{comp_label} BoreCone")
                            }),
                        )?;

                        create_sketch_on_normal(out_orig, normal, &format!("{comp_label} BoreOutSk"))?;
                        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id2 * 0.5 }))?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": t_end + 1.5,
                                "operation": "cut",
                                "targets": [actual],
                                "name": format!("{comp_label} BoreOut")
                            }),
                        )?;
                    }

                    lib_ctx.apply_material_to_body(&actual)?;
                    lib_ctx.finish_parametric_component(comp_id);
                    created_bodies.push(actual);
                    exit_info = Some((add3(origin, scale3(normal, h_total)), normal, dn2, id2));
                }
            }

            "cap" => {
                // 표준 용접식 파이프 엔드 캡 (ASME B16.9 / KS B 1522 비율: 직관 스커트 + 테이퍼 돔)
                let cap_e = (od * 0.62).clamp(25.0, 260.0);
                let skirt_h = (cap_e * 0.45).max(8.0);
                let dome_h = (cap_e - skirt_h).max(8.0);
                let top_r = (od * 0.34).max(4.0);

                let base_label = format!("Cap {std_str} DN{dn} SCH{} [{tag}]", pspec.sch);
                let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);
                let pn = format!("CAP-{std_str}-DN{dn}-SCH{}", pspec.sch);
                let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };
                let desc = format!("Pipe End Cap {std_str} DN{dn} SCH{} ({std_code})", pspec.sch);
                let comp_id = lib_ctx.begin_parametric_component_with_bom(
                    &comp_label,
                    &pn,
                    &desc,
                    std_code,
                    tr_r!("피팅", "Fitting"),
                    None,
                    None,
                )?;

                create_sketch_on_normal(origin, normal, &format!("{comp_label} SkirtSk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                let out = run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": skirt_h,
                        "operation": "new",
                        "body_name": comp_label,
                        "name": format!("{comp_label} Skirt")
                    }),
                )?;
                let actual = out
                    .get("created_bodies")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_str())
                    .unwrap_or(&comp_label)
                    .to_string();

                let dome_orig = add3(origin, scale3(normal, skirt_h));
                let dome_taper_deg = ((top_r - od * 0.5) / dome_h).atan().to_degrees();
                create_sketch_on_normal(dome_orig, normal, &format!("{comp_label} DomeSk"))?;
                run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": od * 0.5 }))?;
                run_cmd("sketch.finish", json!({}))?;
                run_cmd(
                    "solid.extrude",
                    json!({
                        "distance": dome_h,
                        "taper": format!("{dome_taper_deg:.4} deg"),
                        "operation": "join",
                        "targets": [actual],
                        "name": format!("{comp_label} Dome")
                    }),
                )?;

                // 내측 공동 절삭 (바닥 두께 wt 이상 유지)
                let bore_depth = (cap_e - wt.max(3.0)).max(4.0);
                if id > 1.0 && bore_depth > 2.0 {
                    let cut_orig = add3(origin, scale3(normal, -1.0));
                    create_sketch_on_normal(cut_orig, normal, &format!("{comp_label} BoreSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": id * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": (skirt_h + 1.0).min(bore_depth + 1.0),
                            "operation": "cut",
                            "targets": [actual],
                            "name": format!("{comp_label} Bore")
                        }),
                    )?;
                }

                lib_ctx.apply_material_to_body(&actual)?;
                lib_ctx.finish_parametric_component(comp_id);
                created_bodies.push(actual);
            }

            other => {
                return Err(invalid_input(
                    "extend_type",
                    tr_r!(format!("알 수 없는 연장 유형: {other}"), format!("Unknown extension type: {other}")),
                ));
            }
        }

        // 선택 시 새 끝단에 표준 플랜지 자동 부착
        if add_flange {
            if let Some((exit_origin, exit_normal, exit_dn, exit_id)) = exit_info {
                let (ftype, facing) = match std {
                    Standard::Ks => (
                        p.flange_type_ks.as_deref().unwrap_or("so"),
                        p.facing.as_deref().unwrap_or("rf"),
                    ),
                    Standard::Asme => (
                        p.flange_type_asme.as_deref().unwrap_or("wn"),
                        p.facing.as_deref().unwrap_or("rf"),
                    ),
                };
                let (rating_field, rating) = match std {
                    Standard::Ks => ("rating_ks", p.rating_ks.as_deref().unwrap_or("10K")),
                    Standard::Asme => ("rating_asme", p.rating_asme.as_deref().unwrap_or("CL150")),
                };
                if find_flange(std, rating, exit_dn).is_none() {
                    return Err(invalid_input(
                        rating_field,
                        tr_r!(format!("끝단 플랜지 규격({std:?} {rating} DN{exit_dn})이 없습니다."), format!("End flange spec ({std:?} {rating} DN{exit_dn}) not found.")),
                    ));
                }
                let flg_anchor = PathAnchor::OriginNormal {
                    origin: exit_origin,
                    normal: exit_normal,
                };
                let fb = attach_flange_on_path_end(
                    std,
                    exit_dn,
                    p,
                    ftype,
                    facing,
                    &flg_anchor,
                    -1.0,
                    0.0,
                    exit_id,
                    None,
                    &format!("Flange {std_str} {rating} DN{exit_dn} {}-{} [{tag}]", ftype.to_uppercase(), facing.to_uppercase()),
                    lib_ctx,
                )?;
                created_bodies.push(fb);
            }
        }
    }

    log::log(
        Level::Info,
        &tr_r!(
            format!("파이프 연장/분기 완료: type={resolved_ext_type}, dn={resolved_dns:?}, main_tapped={main_pipe_tapped}, joints={joints_created}, bodies={created_bodies:?}"),
            format!("Pipe extension/branch completed: type={resolved_ext_type}, dn={resolved_dns:?}, main_tapped={main_pipe_tapped}, joints={joints_created}, bodies={created_bodies:?}")
        ),
    );
    let mut reply = json!({
        "status": "ok",
        "entry": "extend-pipe",
        "extend_type": resolved_ext_type,
        "detected_dns": resolved_dns,
        "main_pipe_tapped": main_pipe_tapped,
        "joints_created": joints_created,
        "material": lib_ctx.material_name(),
        "bodies": created_bodies
    });
    if let (Some(tc), Some(tm), Some(obj)) = (last_tee_c, last_tee_m, reply.as_object_mut()) {
        obj.insert("tee_c_mm".into(), json!(tc));
        obj.insert("tee_m_mm".into(), json!(tm));
    }
    Ok(reply.to_string())
}

// ============================================================================
// 형강 스케치 직선 / 3D 모서리 경로 일괄 배치 (`make` → `steel` + `steel_path_selection`)
// ============================================================================
pub fn make_steel_along_paths(
    p: &UnifiedParams,
    sel: &[Value],
    lib_ctx: &mut PipingLibraryContext,
) -> Result<String, PluginError> {
    let stype = p.steel_type.as_deref().unwrap_or("hbeam");
    let roll_deg = p.steel_roll_angle.unwrap_or(0.0);
    let segments = resolve_straight_segments(sel, "steel_path_selection")?;

    struct SteelProfile2D {
        size_label: String,
        std_code: &'static str,
        weight_kg_m: f64,
        outer_pts: Vec<[f64; 2]>,
        inner_pts: Option<Vec<[f64; 2]>>,
    }
    let SteelProfile2D {
        size_label,
        std_code,
        weight_kg_m,
        outer_pts,
        inner_pts,
    } = match stype {
        "hbeam" => {
            let name = p.hbeam_size.as_deref().unwrap_or("200x200x8x12");
            let spec = find_hbeam(name).ok_or_else(|| {
                invalid_input("hbeam_size", tr_r!(format!("미등록 KS H형강: {name}"), format!("Unregistered KS H-Beam: {name}")))
            })?;
            let (hb, hh, ht1, t2) = (spec.b * 0.5, spec.h * 0.5, spec.t1 * 0.5, spec.t2);
            let pts = vec![
                [-hb, -hh],
                [hb, -hh],
                [hb, -hh + t2],
                [ht1, -hh + t2],
                [ht1, hh - t2],
                [hb, hh - t2],
                [hb, hh],
                [-hb, hh],
                [-hb, hh - t2],
                [-ht1, hh - t2],
                [-ht1, -hh + t2],
                [-hb, -hh + t2],
                [-hb, -hh],
            ];
            SteelProfile2D {
                size_label: format!("H-{name}"),
                std_code: "KS D 3502",
                weight_kg_m: spec.weight_kg_m,
                outer_pts: pts,
                inner_pts: None,
            }
        }
        "channel" => {
            let name = p.channel_size.as_deref().unwrap_or("150x75x6.5x10");
            let spec = find_channel(name).ok_or_else(|| {
                invalid_input("channel_size", tr_r!(format!("미등록 KS ㄷ형강: {name}"), format!("Unregistered KS Channel: {name}")))
            })?;
            let (b, hh, t1, t2) = (spec.b, spec.h * 0.5, spec.t1, spec.t2);
            let pts = vec![
                [0.0, -hh],
                [b, -hh],
                [b, -hh + t2],
                [t1, -hh + t2],
                [t1, hh - t2],
                [b, hh - t2],
                [b, hh],
                [0.0, hh],
                [0.0, -hh],
            ];
            SteelProfile2D {
                size_label: format!("C-{name}"),
                std_code: "KS D 3502",
                weight_kg_m: spec.weight_kg_m,
                outer_pts: pts,
                inner_pts: None,
            }
        }
        "angle" => {
            let name = p.angle_size.as_deref().unwrap_or("75x75x6");
            let spec = find_angle(name).ok_or_else(|| {
                invalid_input("angle_size", tr_r!(format!("미등록 KS ㄱ형강: {name}"), format!("Unregistered Equal Angle: {name}")))
            })?;
            let (a, t) = (spec.a, spec.t);
            let pts = vec![
                [0.0, 0.0],
                [a, 0.0],
                [a, t],
                [t, t],
                [t, a],
                [0.0, a],
                [0.0, 0.0],
            ];
            SteelProfile2D {
                size_label: format!("L-{name}"),
                std_code: "KS D 3502",
                weight_kg_m: spec.weight_kg_m,
                outer_pts: pts,
                inner_pts: None,
            }
        }
        "ipe" => {
            let name = p.ipe_size.as_deref().unwrap_or("IPE200");
            let spec = find_ipe(name).ok_or_else(|| {
                invalid_input("ipe_size", tr_r!(format!("미등록 IPE 형강: {name}"), format!("Unregistered IPE: {name}")))
            })?;
            let (hb, hh, htw, tf) = (spec.b * 0.5, spec.h * 0.5, spec.tw * 0.5, spec.tf);
            let pts = vec![
                [-hb, -hh],
                [hb, -hh],
                [hb, -hh + tf],
                [htw, -hh + tf],
                [htw, hh - tf],
                [hb, hh - tf],
                [hb, hh],
                [-hb, hh],
                [-hb, hh - tf],
                [-htw, hh - tf],
                [-htw, -hh + tf],
                [-hb, -hh + tf],
                [-hb, -hh],
            ];
            SteelProfile2D {
                size_label: name.to_string(),
                std_code: "EN 10034 (IPE)",
                weight_kg_m: spec.weight_kg_m,
                outer_pts: pts,
                inner_pts: None,
            }
        }
        "shs" => {
            let name = p.shs_size.as_deref().unwrap_or("100x100x3.2");
            let spec = find_sq_tube(name).ok_or_else(|| {
                invalid_input("shs_size", tr_r!(format!("미등록 정사각관: {name}"), format!("Unregistered SHS: {name}")))
            })?;
            let hb = spec.b * 0.5;
            let hi = (hb - spec.t).max(0.5);
            let outer = vec![[-hb, -hb], [hb, -hb], [hb, hb], [-hb, hb], [-hb, -hb]];
            let inner = vec![[-hi, -hi], [hi, -hi], [hi, hi], [-hi, hi], [-hi, -hi]];
            SteelProfile2D {
                size_label: format!("SHS-{name}"),
                std_code: "KS D 3568",
                weight_kg_m: spec.weight_kg_m,
                outer_pts: outer,
                inner_pts: Some(inner),
            }
        }
        other => {
            return Err(invalid_input(
                "steel_type",
                tr_r!(format!("알 수 없는 형강 종류: {other}"), format!("Unknown steel section type: {other}")),
            ));
        }
    };

    let cat_name = tr_r!("구조용 형강", "Structural Steel");
    let mut created_bodies: Vec<String> = Vec::new();
    let mut total_length_mm = 0.0_f64;

    for seg in &segments {
        total_length_mm += seg.length;
        let label = format!("{size_label} L{:.0} [{}]", seg.length, seg.tag);
        let pn = format!("{}-L{:.0}", size_label.replace(' ', "-"), seg.length);
        let desc = format!("{size_label} L{:.0}mm ({std_code})", seg.length);
        let comp_id = lib_ctx.begin_parametric_component_with_bom(
            &label,
            &pn,
            &desc,
            std_code,
            cat_name,
            None,
            None,
        )?;

        // (up_dir, side_dir, axis): cross(-side_dir, up_dir) == +axis 이므로
        // x_dir = -side_dir (형강 폭), y_dir = +up_dir (형강 높이 위쪽) → +Z 돌출이 정확히 seg.axis(+진행) 방향!
        let (up_dir, side_dir, _) = orthonormal_frame(seg.axis, roll_deg);
        let neg_side = [-side_dir[0], -side_dir[1], -side_dir[2]];
        create_sketch_on_frame(seg.start, neg_side, up_dir, &format!("{label} SecSk"))?;
        run_cmd("sketch.line", json!({ "points": outer_pts }))?;
        run_cmd("sketch.finish", json!({}))?;
        let out = run_cmd(
            "solid.extrude",
            json!({
                "distance": seg.length,
                "operation": "new",
                "body_name": label,
                "name": format!("{label} Extrude")
            }),
        )?;
        let actual = out
            .get("created_bodies")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .unwrap_or(&label)
            .to_string();

        if let Some(ref in_pts) = inner_pts {
            let cut_orig = add3(seg.start, scale3(seg.axis, -1.0));
            create_sketch_on_frame(cut_orig, neg_side, up_dir, &format!("{label} InnerSk"))?;
            run_cmd("sketch.line", json!({ "points": in_pts }))?;
            run_cmd("sketch.finish", json!({}))?;
            run_cmd(
                "solid.extrude",
                json!({
                    "distance": seg.length + 2.0,
                    "operation": "cut",
                    "targets": [actual],
                    "name": format!("{label} Hollow")
                }),
            )?;
        }

        lib_ctx.apply_material_to_body(&actual)?;
        lib_ctx.finish_parametric_component(comp_id);
        created_bodies.push(actual);
    }

    log::log(
        Level::Info,
        &tr_r!(
            format!("경로 형강 생성 완료: {size_label} ({}개 구간, 총 길이={total_length_mm:.1}mm)", created_bodies.len()),
            format!("Created path steel sections: {size_label} ({} segments, total length={total_length_mm:.1}mm)", created_bodies.len())
        ),
    );
    Ok(json!({
        "status": "ok",
        "mode": "steel_path",
        "section": size_label,
        "segment_count": created_bodies.len(),
        "total_length_mm": total_length_mm,
        "weight_kg_m": weight_kg_m,
        "weight_kg": weight_kg_m * (total_length_mm / 1000.0),
        "material": lib_ctx.material_name(),
        "bodies": created_bodies
    })
    .to_string())
}

