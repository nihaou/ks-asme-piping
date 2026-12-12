//! SolidCraft KS·ASME 배관 고급 피처 모듈 (v0.4.0)
//!
//! - 가스켓 실물 링 생성 (`create_ring_gasket`)
//! - 밸브 상부 보닛 · 스템 · 핸드휠 / 레버 조작부 모델링 (`add_valve_operator`)
//! - 기존 파이프 자동 스풀 절단 (`cut_existing_pipe_for_valve`)
//! - 파이프 끝단 이어 붙이기 (`extend_pipe_entry`: 직관 · 90°/45° 엘보 · 리듀서 · 캡 + 끝단 플랜지)
//! - 형강 경로 배치 (`make_steel_along_paths`: 스케치 직선 · 3D 모서리 다중 선택 일괄 생성)

use serde_json::{json, Value};

use crate::craft::plugin::log::{self, Level};
use crate::craft::plugin::types::PluginError;
use crate::library::{MaterialPreset, PipingLibraryContext};
use crate::path::{
    add3, create_anchor_plane, create_frame_plane, orthonormal_frame, resolve_pipe_targets,
    resolve_straight_segments, scale3, PathAnchor, PipePickTarget,
};
use crate::specs::{
    detect_dn_from_diameter, find_angle, find_channel, find_fitting, find_flange, find_hbeam,
    find_ipe, find_pipe, find_sq_tube, FlangeSpec, Standard,
};
use crate::{
    attach_flange_on_path_end, invalid_input, parse_dn, parse_standard, resolve_schedule, run_cmd,
    UnifiedParams,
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

/// 플랜지 사이(`gasket_gap`)에 실물 PTFE/EPDM 링 가스켓 컴포넌트를 생성합니다.
#[allow(clippy::too_many_arguments)]
pub fn create_ring_gasket(
    std: Standard,
    rating: &str,
    dn: u16,
    fspec: &FlangeSpec,
    pipe_id: f64,
    anchor: &PathAnchor,
    center_axial_offset: f64,
    thickness: f64,
    label_prefix: &str,
    lib_ctx: &mut PipingLibraryContext,
) -> Result<Option<String>, PluginError> {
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
    let body_name = format!("Gasket {std_str} {rating} DN{dn} [{label_prefix}]");

    let comp_id = lib_ctx.begin_parametric_component_with_bom(
        &body_name,
        &pn,
        &desc,
        std_code,
        cat_name,
        Some(MaterialPreset::GasketPtfe.material_name()),
        None,
    )?;

    let base_pl = format!("{body_name} BasePl");
    create_anchor_plane(anchor, &base_pl)?;
    let start_pl = format!("{body_name} StartPl");
    run_cmd(
        "construct.plane.offset",
        json!({
            "base": base_pl,
            "offset": center_axial_offset - thickness * 0.5,
            "name": start_pl
        }),
    )?;

    run_cmd(
        "sketch.create",
        json!({ "plane": start_pl, "name": format!("{body_name} OutSk") }),
    )?;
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
        let cut_pl = format!("{body_name} CutPl");
        run_cmd(
            "construct.plane.offset",
            json!({
                "base": base_pl,
                "offset": center_axial_offset - thickness * 0.5 - 1.0,
                "name": cut_pl
            }),
        )?;
        run_cmd(
            "sketch.create",
            json!({ "plane": cut_pl, "name": format!("{body_name} InSk") }),
        )?;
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
    Ok(Some(actual_body))
}

/// 기존 파이프(`target_pipe_body`)에 밸브 면간거리 + 양쪽 가스켓 간격(`ftf + 2*gap`)만큼
/// 동축 절단(스풀 분할)을 수행하여 밸브·상대 플랜지와의 간섭을 제거합니다.
pub fn cut_existing_pipe_for_valve(
    target_pipe_body: &str,
    center_plane: &str,
    cut_span_mm: f64,
    cut_diameter_mm: f64,
    prefix: &str,
) -> Result<(), PluginError> {
    if cut_span_mm < 1.0 || cut_diameter_mm < 2.0 {
        return Ok(());
    }
    let cut_start_pl = format!("{prefix} PipeCutPl");
    run_cmd(
        "construct.plane.offset",
        json!({
            "base": center_plane,
            "offset": -cut_span_mm * 0.5,
            "name": cut_start_pl
        }),
    )?;
    run_cmd(
        "sketch.create",
        json!({ "plane": cut_start_pl, "name": format!("{prefix} PipeCutSk") }),
    )?;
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
            "name": format!("{prefix} PipeSpoolCut")
        }),
    )?;
    log::log(
        Level::Info,
        &tr_r!(
            format!("기존 파이프 `{target_pipe_body}` 밸브 구간 자동 절단 완료 (폭={cut_span_mm:.1}mm)"),
            format!("Auto-cut existing pipe `{target_pipe_body}` for valve spool (width={cut_span_mm:.1}mm)")
        ),
    );
    Ok(())
}

/// 밸브 중심점과 배관 축 벡터를 기준으로 보닛·스템·핸드휠(Gate/Globe) 또는 레버 핸들(Ball/Butterfly),
/// 상부 커버(Check)를 `stem_angle_deg` 회전 방향으로 정밀 모델링해 밸브 바디에 결합합니다.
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
    // (stem_dir, side_dir, flow_dir): stem_dir = 0°일 때 위쪽(+Z), flow_dir = 배관 축
    let (_stem_dir, side_dir, flow_dir) = orthonormal_frame(pipe_axis, stem_angle_deg);

    // 스템 평면: 원점 = center_origin, +Z 법선 = stem_dir (x_dir = flow_dir, y_dir = side_dir)
    // 주의: cross(flow_dir, side_dir) == -stem_dir, cross(side_dir, flow_dir) == +stem_dir!
    let stem_base_pl = format!("{v_label} StemBasePl");
    create_frame_plane(center_origin, side_dir, flow_dir, &stem_base_pl)?;

    let body_r = (pipe_od * 0.65).max(18.0);
    match vtype {
        "gate" | "globe" => {
            // 1) 보닛 (Bonnet): 몸체 내부(body_r * 0.6)에서 바깥쪽(flange_od * 0.65)까지
            let bonnet_r = (pipe_od * 0.42).clamp(14.0, (ftf * 0.24).max(16.0));
            let bonnet_start = body_r * 0.55;
            let bonnet_h = (flange_od * 0.45).clamp(28.0, 140.0);
            let bonnet_top = bonnet_start + bonnet_h;

            let bonnet_pl = format!("{v_label} BonnetPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": stem_base_pl, "offset": bonnet_start, "name": bonnet_pl }),
            )?;
            run_cmd(
                "sketch.create",
                json!({ "plane": bonnet_pl, "name": format!("{v_label} BonnetSk") }),
            )?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": bonnet_r }),
            )?;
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

            let stem_pl = format!("{v_label} StemPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": stem_base_pl, "offset": bonnet_top - 2.0, "name": stem_pl }),
            )?;
            run_cmd(
                "sketch.create",
                json!({ "plane": stem_pl, "name": format!("{v_label} StemSk") }),
            )?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": stem_r }),
            )?;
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
            let wheel_pl = format!("{v_label} WheelPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": stem_base_pl, "offset": wheel_z - wheel_t * 0.5, "name": wheel_pl }),
            )?;

            // 핸드휠 원판 생성 후 내측 림 링만 남기기 위해 십자 스포크 먼저 결합 → 원판 + 컷 대신
            // 1) 외측 원판 생성, 2) 4개 부채꼴 대신 동심 원 + 십자 스포크(단순·고속·실패율 0%):
            //    외측 링: 2개 동심원 대신 (외원 new -> 내원 cut -> 십자 바 2개 join -> 중앙 허브 join)!
            let rim_body = format!("{v_label} WheelRim");
            run_cmd(
                "sketch.create",
                json!({ "plane": wheel_pl, "name": format!("{v_label} WheelOutSk") }),
            )?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": wheel_r }),
            )?;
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
            let rim_cut_pl = format!("{v_label} WheelCutPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": wheel_pl, "offset": -1.0, "name": rim_cut_pl }),
            )?;
            run_cmd(
                "sketch.create",
                json!({ "plane": rim_cut_pl, "name": format!("{v_label} WheelInSk") }),
            )?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": inner_r }),
            )?;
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

            // 십자 스포크 2개 (wheel_pl 위에서 직사각형 2개로 스템과 림을 연결)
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
                run_cmd(
                    "sketch.create",
                    json!({ "plane": wheel_pl, "name": format!("{v_label} {tag}Sk") }),
                )?;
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

            // 림 바디를 밸브 본체에 최종 결합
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
            // 1) 마운팅 넥 + 스템
            let neck_r = (pipe_od * 0.24).clamp(10.0, 28.0);
            let neck_start = if vtype == "butterfly" {
                (pipe_od * 0.52).max(16.0)
            } else {
                body_r * 0.65
            };
            let neck_h = (flange_od * 0.42).clamp(26.0, 110.0);
            let lever_z = neck_start + neck_h;

            let neck_pl = format!("{v_label} NeckPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": stem_base_pl, "offset": neck_start, "name": neck_pl }),
            )?;
            run_cmd(
                "sketch.create",
                json!({ "plane": neck_pl, "name": format!("{v_label} NeckSk") }),
            )?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": neck_r }),
            )?;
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

            // 2) 조작 레버 핸들 (배관 유동 방향 y_dir = flow_dir 쪽으로 길게 뻗는 레버)
            let lever_len = (flange_od * 1.05).clamp(110.0, 320.0);
            let lever_hw = (neck_r * 0.55).clamp(6.0, 16.0);
            let lever_t = (neck_r * 0.50).clamp(6.0, 14.0);
            let lever_pl = format!("{v_label} LeverPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": stem_base_pl, "offset": lever_z - 2.0, "name": lever_pl }),
            )?;
            run_cmd(
                "sketch.create",
                json!({ "plane": lever_pl, "name": format!("{v_label} LeverSk") }),
            )?;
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
            // Check valve: 상부 볼트식 점검 커버 보스
            let cap_r = (pipe_od * 0.52).clamp(18.0, (ftf * 0.28).max(20.0));
            let cap_start = body_r * 0.65;
            let cap_h = (flange_od * 0.22).clamp(16.0, 55.0);
            let cap_pl = format!("{v_label} CheckCapPl");
            run_cmd(
                "construct.plane.offset",
                json!({ "base": stem_base_pl, "offset": cap_start, "name": cap_pl }),
            )?;
            run_cmd(
                "sketch.create",
                json!({ "plane": cap_pl, "name": format!("{v_label} CheckCapSk") }),
            )?;
            run_cmd(
                "sketch.circle.center",
                json!({ "center": [0.0, 0.0], "radius": cap_r }),
            )?;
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

// ============================================================================
// 파이프 끝단 이어 붙이기 (`extend-pipe`: 직관 · 90°/45° 엘보 · 동심 리듀서 · 캡)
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
                    "이어 붙일 기존 파이프 끝단 면 또는 원형 모서리를 뷰포트에서 선택해 주세요.",
                    "Please select an existing pipe end face or circular rim edge in the viewport."
                ),
            )
        })?;

    struct EndPick {
        origin: [f64; 3],
        normal: [f64; 3],
        det_diam: Option<f64>,
    }
    let picked_targets = resolve_pipe_targets(sel, "path_selection")?;
    let mut ends: Vec<EndPick> = Vec::new();
    for t in picked_targets {
        if let PipePickTarget::PipeEnd {
            origin,
            outward_normal,
            detected_diameter_mm,
            ..
        } = t
        {
            ends.push(EndPick {
                origin,
                normal: outward_normal,
                det_diam: detected_diameter_mm,
            });
        }
    }
    if ends.is_empty() {
        return Err(invalid_input(
            "path_selection",
            tr_r!(
                "선택한 항목에서 파이프 끝단 면 또는 원형 끝단 모서리를 찾을 수 없습니다. 기존 파이프의 끝단 평면이나 원형 모서리를 선택해 주세요.",
                "No pipe end face or circular rim edge found in selection. Please select a planar end face or circular end edge of an existing pipe."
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
    let bend_angle_deg = p.bend_angle_deg.unwrap_or(0.0);
    let add_flange = p.add_end_flange.unwrap_or(false);

    if ext_type == "straight" && straight_len <= 1.0 {
        return Err(invalid_input(
            "straight_length",
            tr_r!("연장 직관 길이는 1mm보다 커야 합니다.", "Extension pipe length must be greater than 1 mm."),
        ));
    }

    let mut created_bodies: Vec<String> = Vec::new();
    let mut resolved_dns: Vec<u16> = Vec::new();

    for (idx, EndPick { origin, normal, det_diam }) in ends.into_iter().enumerate() {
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

        let tag = format!("Ext{}", idx + 1);
        let mut exit_info: Option<([f64; 3], [f64; 3], u16, f64)> = None;

        match ext_type {
            "straight" => {
                let comp_label = format!("Pipe {std_str} DN{dn} SCH{} L{straight_len:.0} [{tag}]", pspec.sch);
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

                let start_pl = format!("{comp_label} StartPl");
                create_anchor_plane(&PathAnchor::OriginNormal { origin, normal }, &start_pl)?;
                run_cmd("sketch.create", json!({ "plane": start_pl, "name": format!("{comp_label} OutSk") }))?;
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
                    let cut_pl = format!("{comp_label} CutPl");
                    run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": -1.0, "name": cut_pl }))?;
                    run_cmd("sketch.create", json!({ "plane": cut_pl, "name": format!("{comp_label} BoreSk") }))?;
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
                let rad_mode = if is_90 {
                    p.elbow_radius.as_deref().unwrap_or("lr")
                } else {
                    "lr"
                };
                let r_bend = if rad_mode == "sr" {
                    fit.sr_radius.ok_or_else(|| {
                        invalid_input(
                            "elbow_radius",
                            tr_r!(format!("DN{dn} 숏 엘보(1.0D) 규격이 없습니다. 롱 엘보(1.5D)를 선택하세요."), format!("No SR (1.0D) elbow for DN{dn}. Use LR (1.5D).")),
                        )
                    })?
                } else {
                    fit.lr_radius
                };
                let angle_deg = if is_90 { 90.0_f64 } else { 45.0_f64 };
                let rad_tag = if rad_mode == "sr" { "SR" } else { "LR" };
                let comp_label = format!("Elbow{} {rad_tag} {std_str} DN{dn} SCH{} [{tag}]", angle_deg as u16, pspec.sch);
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
                let elbow_pl = format!("{comp_label} PathPl");
                create_frame_plane(origin, bend_dir, pipe_n, &elbow_pl)?;

                let path_sk = format!("{comp_label} PathSk");
                run_cmd("sketch.create", json!({ "plane": elbow_pl, "name": path_sk }))?;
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
                let t_end = (h_total * 0.15).clamp(5.0, 25.0);
                let h_cone = (h_total - 2.0 * t_end).max(5.0);
                let od2 = pspec2.od;
                let id2 = pspec2.id();

                let comp_label = format!("Reducer {std_str} DN{dn}xDN{dn2} SCH{} [{tag}]", pspec.sch);
                let pn = format!("RED-{std_str}-DN{dn}xDN{dn2}-SCH{}", pspec.sch);
                let std_code = if std == Standard::Asme { "ASME B16.9" } else { "KS B 1522" };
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

                let start_pl = format!("{comp_label} StartPl");
                create_anchor_plane(&PathAnchor::OriginNormal { origin, normal }, &start_pl)?;

                // 1) 입구 직관부
                run_cmd("sketch.create", json!({ "plane": start_pl, "name": format!("{comp_label} InSk") }))?;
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
                let cone_pl = format!("{comp_label} ConePl");
                run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": t_end, "name": cone_pl }))?;
                let outer_taper_deg = (((od2 - od) * 0.5) / h_cone).atan().to_degrees();
                run_cmd("sketch.create", json!({ "plane": cone_pl, "name": format!("{comp_label} ConeSk") }))?;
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
                let out_pl = format!("{comp_label} OutPl");
                run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": t_end + h_cone, "name": out_pl }))?;
                run_cmd("sketch.create", json!({ "plane": out_pl, "name": format!("{comp_label} OutSk") }))?;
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
                    let cut_in_pl = format!("{comp_label} BoreInPl");
                    run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": -1.0, "name": cut_in_pl }))?;
                    run_cmd("sketch.create", json!({ "plane": cut_in_pl, "name": format!("{comp_label} BoreInSk") }))?;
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
                    run_cmd("sketch.create", json!({ "plane": cone_pl, "name": format!("{comp_label} BoreConeSk") }))?;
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

                    run_cmd("sketch.create", json!({ "plane": out_pl, "name": format!("{comp_label} BoreOutSk") }))?;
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

            "cap" => {
                // 표준 용접식 파이프 엔드 캡 (ASME B16.9 / KS B 1522 비율: 직관 스커트 + 테이퍼 돔)
                let cap_e = (od * 0.62).clamp(25.0, 260.0);
                let skirt_h = (cap_e * 0.45).max(8.0);
                let dome_h = (cap_e - skirt_h).max(8.0);
                let top_r = (od * 0.34).max(4.0);

                let comp_label = format!("Cap {std_str} DN{dn} SCH{} [{tag}]", pspec.sch);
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

                let start_pl = format!("{comp_label} StartPl");
                create_anchor_plane(&PathAnchor::OriginNormal { origin, normal }, &start_pl)?;
                run_cmd("sketch.create", json!({ "plane": start_pl, "name": format!("{comp_label} SkirtSk") }))?;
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

                let dome_pl = format!("{comp_label} DomePl");
                run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": skirt_h, "name": dome_pl }))?;
                let dome_taper_deg = ((top_r - od * 0.5) / dome_h).atan().to_degrees();
                run_cmd("sketch.create", json!({ "plane": dome_pl, "name": format!("{comp_label} DomeSk") }))?;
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
                    let cut_pl = format!("{comp_label} CutPl");
                    run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": -1.0, "name": cut_pl }))?;
                    run_cmd("sketch.create", json!({ "plane": cut_pl, "name": format!("{comp_label} BoreSk") }))?;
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
            format!("파이프 끝단 이어 붙이기 완료: type={ext_type}, dn={resolved_dns:?}, bodies={created_bodies:?}"),
            format!("Extended from pipe end(s): type={ext_type}, dn={resolved_dns:?}, bodies={created_bodies:?}")
        ),
    );
    Ok(json!({
        "status": "ok",
        "entry": "extend-pipe",
        "extend_type": ext_type,
        "detected_dns": resolved_dns,
        "material": lib_ctx.material_name(),
        "bodies": created_bodies
    })
    .to_string())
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
        let start_pl = format!("{label} StartPl");
        create_frame_plane(seg.start, neg_side, up_dir, &start_pl)?;

        run_cmd("sketch.create", json!({ "plane": start_pl, "name": format!("{label} SecSk") }))?;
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
            let cut_pl = format!("{label} CutPl");
            run_cmd("construct.plane.offset", json!({ "base": start_pl, "offset": -1.0, "name": cut_pl }))?;
            run_cmd("sketch.create", json!({ "plane": cut_pl, "name": format!("{label} InnerSk") }))?;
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
