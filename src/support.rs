//! SolidCraft KS·ASME 배관 서포트·행거 배치 (`place-support`) 및
//! 배관 간섭·클리어런스·수력 유속·볼트 집계 검증 (`check-piping`) 모듈 (v0.9.0 / SolidCraft v0.71.0)

use serde_json::{json, Value};
use std::collections::BTreeMap;

use crate::craft::plugin::log::{self, Level};
use crate::craft::plugin::types::PluginError;
use crate::library::{
    create_cylindrical_joint_along_axis, create_rigid_joint_on_face, find_occurrence_for_body,
    save_design_storage_patch, MaterialPreset, PipingLibraryContext,
};
use crate::panel::classify_body_name;
use crate::path::{
    add3, allocate_unique_prefix, collect_existing_document_names, create_sketch_on_frame,
    create_sketch_on_normal, dist3, dot3, hide_browser_items, orthonormal_frame,
    resolve_pipe_targets, scale3, sub3, PipePickTarget,
};
use crate::specs::{
    asme_b31_1_support_span_m, calc_pipe_hydraulics, detect_dn_from_diameter, find_pipe,
    find_pipe_default, FluidService, Standard,
};
use crate::{invalid_input, parse_dn, parse_standard, resolve_schedule, run_cmd, UnifiedParams};

macro_rules! tr_s {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

/// 직선 구간 `[0, seg_len]`에서 단일 클릭(`repeat_spacing_mm <= 0`) 또는
/// 등간격 배열(`repeat_spacing_mm > 0`)의 서포트 중심 파라미터 `t` 목록을 산출합니다.
pub fn compute_support_positions(
    seg_len: f64,
    t_click: f64,
    repeat_spacing_mm: f64,
    margin_mm: f64,
) -> Vec<f64> {
    let seg_len = seg_len.max(0.0);
    let safe_m = margin_mm.max(0.0).min(seg_len * 0.45);
    if repeat_spacing_mm <= 10.0 || seg_len <= safe_m * 2.0 + 10.0 {
        return vec![t_click.clamp(safe_m, (seg_len - safe_m).max(safe_m))];
    }
    let usable = (seg_len - 2.0 * safe_m).max(0.0);
    let count = ((usable / repeat_spacing_mm).floor() as usize + 1).clamp(1, 32);
    if count == 1 {
        return vec![seg_len * 0.5];
    }
    let actual_step = usable / ((count - 1) as f64);
    (0..count)
        .map(|i| safe_m + (i as f64) * actual_step)
        .collect()
}

/// 배관 서포트·행거 자동 배치 (`place-support`: U-Bolt / Pipe Shoe / Clamp Hanger / Trunnion)
pub fn place_support_entry(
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
                tr_s!(
                    "서포트를 배치할 기존 파이프 원통 외벽을 뷰포트에서 선택해 주세요.",
                    "Please select an existing pipe cylindrical face in the viewport."
                ),
            )
        })?;

    struct SupportPipePick {
        body: String,
        axis_dir: [f64; 3],
        det_diam: f64,
        click_on_axis: [f64; 3],
        seg_start: [f64; 3],
        seg_end: [f64; 3],
    }
    let targets = resolve_pipe_targets(sel, "path_selection")?;
    let mut pipes: Vec<SupportPipePick> = Vec::new();
    for t in targets {
        if let PipePickTarget::PipeCylinder {
            body,
            axis_dir,
            detected_diameter_mm,
            click_on_axis,
            seg_start,
            seg_end,
        } = t
        {
            pipes.push(SupportPipePick {
                body,
                axis_dir,
                det_diam: detected_diameter_mm,
                click_on_axis,
                seg_start,
                seg_end,
            });
        }
    }
    if pipes.is_empty() {
        return Err(invalid_input(
            "path_selection",
            tr_s!(
                "선택한 항목에서 파이프 원통 외벽을 찾을 수 없습니다. 직관 파이프의 원통면을 선택해 주세요.",
                "No pipe cylindrical wall found in selection. Please pick a straight pipe cylindrical face."
            ),
        ));
    }

    let std = parse_standard(&p.standard)?;
    let (_, sch) = resolve_schedule(std, p);
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let fallback_dn = parse_dn("dn", &p.dn, "50")?;
    let sup_type = p.support_type.as_deref().unwrap_or("u_bolt");
    let ins_t = p.insulation_thickness.unwrap_or(0.0).clamp(0.0, 300.0);
    let shoe_h = p.shoe_height.unwrap_or(100.0).clamp(40.0, 2000.0);
    let rod_l = p.rod_length.unwrap_or(300.0).clamp(50.0, 3000.0);
    let bend_angle_deg = p.bend_angle_deg.unwrap_or(0.0);
    let repeat_spacing = p.repeat_spacing_mm.unwrap_or(0.0).max(0.0);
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

    let mut created_bodies: Vec<String> = Vec::new();
    let mut detected_dns: Vec<u16> = Vec::new();
    let mut joints_created = 0usize;
    let mut used_names = collect_existing_document_names();
    let mut first_span_m = 3.0_f64;

    for (
        p_idx,
        SupportPipePick {
            body: host_body,
            axis_dir,
            det_diam,
            click_on_axis,
            seg_start,
            seg_end,
        },
    ) in pipes.into_iter().enumerate()
    {
        // 보온재 외경을 클릭한 경우에도 보온 두께를 역산해 실제 파이프 DN 감지 시도
        let raw_pipe_diam = if ins_t >= 1.0 && det_diam > 2.0 * ins_t + 12.0 {
            det_diam - 2.0 * ins_t
        } else {
            det_diam
        };
        let dn = if auto_dn {
            detect_dn_from_diameter(std, raw_pipe_diam)
                .or_else(|| detect_dn_from_diameter(std, det_diam))
                .map(|(d, _)| d)
                .unwrap_or(fallback_dn)
        } else {
            fallback_dn
        };
        detected_dns.push(dn);
        if p_idx == 0 {
            first_span_m = asme_b31_1_support_span_m(dn);
        }

        let pspec = find_pipe(std, dn, sch)
            .or_else(|| find_pipe_default(std, dn))
            .ok_or_else(|| {
                invalid_input(
                    "dn",
                    tr_s!(
                        format!("DN{dn} 배관 치수를 찾을 수 없습니다."),
                        format!("Pipe dimensions not found for DN{dn}.")
                    ),
                )
            })?;
        let main_od = pspec.od;
        let eff_od = main_od + 2.0 * ins_t;

        let seg_len = dist3(seg_start, seg_end);
        let t_click = dot3(sub3(click_on_axis, seg_start), axis_dir).clamp(0.0, seg_len);
        let half_foot = match sup_type {
            "pipe_shoe" => (eff_od * 1.2).clamp(75.0, 200.0),
            "trunnion" => (main_od * 0.8).clamp(50.0, 175.0),
            "clamp_hanger" => (eff_od * 0.25).clamp(15.0, 35.0),
            _ => 30.0,
        };
        let t_list = compute_support_positions(seg_len, t_click, repeat_spacing, half_foot + 10.0);

        let (up_dir, side_dir, axis_n) = orthonormal_frame(axis_dir, bend_angle_deg);
        let neg_side = scale3(side_dir, -1.0);
        let down_dir = scale3(up_dir, -1.0);

        let eff_joint = if lib_ctx.is_preview {
            "none"
        } else if req_joint_mode == "auto" {
            "cylindrical"
        } else {
            req_joint_mode
        };
        let use_joint = eff_joint != "none";
        let host_occ = find_occurrence_for_body(&host_body);

        for (s_idx, t_pos) in t_list.into_iter().enumerate() {
            let center = add3(seg_start, scale3(axis_n, t_pos));
            let tag = format!("S{}_{}", p_idx + 1, s_idx + 1);
            let (base_label, pn, desc) = match sup_type {
                "pipe_shoe" => (
                    format!("Support PipeShoe DN{dn} H{shoe_h:.0} [{tag}]"),
                    format!("SUP-SHOE-DN{dn}-H{shoe_h:.0}"),
                    format!("Pipe Shoe Support DN{dn} H={shoe_h:.0}mm (MSS SP-58 / ASME B31.1)"),
                ),
                "clamp_hanger" => (
                    format!("Support Hanger DN{dn} L{rod_l:.0} [{tag}]"),
                    format!("SUP-HANGER-DN{dn}-L{rod_l:.0}"),
                    format!("Pipe Clamp Hanger DN{dn} Rod={rod_l:.0}mm (MSS SP-58)"),
                ),
                "trunnion" => (
                    format!("Support Trunnion DN{dn} H{shoe_h:.0} [{tag}]"),
                    format!("SUP-TRUN-DN{dn}-H{shoe_h:.0}"),
                    format!("Pipe Trunnion Support DN{dn} H={shoe_h:.0}mm (ASME B31.1)"),
                ),
                _ => (
                    format!("Support UBolt DN{dn} [{tag}]"),
                    format!("SUP-UBOLT-DN{dn}"),
                    format!("U-Bolt Pipe Clamp Support DN{dn} (MSS SP-58)"),
                ),
            };
            let comp_label = allocate_unique_prefix(&base_label, &[], &mut used_names);

            let comp_occ = lib_ctx.begin_parametric_component_with_bom_opts(
                &comp_label,
                &pn,
                &desc,
                "MSS SP-58 / ASME B31.1",
                tr_s!("서포트", "Support"),
                None,
                None,
                !use_joint,
            )?;
            let comp_id = comp_occ.map(|(cid, _)| cid);
            let sup_occ = comp_occ.and_then(|(_, oid)| if oid > 0 { Some(oid) } else { None });

            // cross(neg_side, up_dir) == +axis_n 이므로 (x = neg_side, y = up_dir) 평면 돌출은 정확히 +axis_n 방향!
            let actual = match sup_type {
                "pipe_shoe" => {
                    let shoe_l = (eff_od * 2.4).clamp(150.0, 400.0);
                    let web_t = (main_od * 0.14).clamp(8.0, 18.0);
                    let base_w = (main_od * 1.4).clamp(90.0, 320.0);
                    let base_t = (web_t * 1.1).clamp(9.0, 20.0);
                    let bottom_y = -(main_od * 0.5 + shoe_h);
                    let top_y = -(main_od * 0.35);

                    let start_pt = add3(center, scale3(axis_n, -shoe_l * 0.5));
                    create_sketch_on_frame(start_pt, neg_side, up_dir, &format!("{comp_label} ProfSk"))?;
                    run_cmd(
                        "sketch.line",
                        json!({
                            "points": [
                                [-base_w * 0.5, bottom_y],
                                [base_w * 0.5, bottom_y],
                                [base_w * 0.5, bottom_y + base_t],
                                [web_t * 0.5, bottom_y + base_t],
                                [web_t * 0.5, top_y],
                                [-web_t * 0.5, top_y],
                                [-web_t * 0.5, bottom_y + base_t],
                                [-base_w * 0.5, bottom_y + base_t],
                                [-base_w * 0.5, bottom_y]
                            ]
                        }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    let out = run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": shoe_l,
                            "operation": "new",
                            "body_name": comp_label,
                            "name": format!("{comp_label} ShoeBody")
                        }),
                    )?;
                    let body = out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&comp_label)
                        .to_string();

                    // 파이프 외경(main_od + 0.4mm 여유) 곡면 새들 절삭 → 파이프에 완벽 밀착 & 간섭 0!
                    let cut_start = add3(center, scale3(axis_n, -shoe_l * 0.5 - 2.0));
                    create_sketch_on_frame(cut_start, neg_side, up_dir, &format!("{comp_label} SaddleSk"))?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": main_od * 0.5 + 0.2 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": shoe_l + 4.0,
                            "operation": "cut",
                            "targets": [body],
                            "name": format!("{comp_label} SaddleCut")
                        }),
                    )?;
                    body
                }

                "clamp_hanger" => {
                    let band_t = (eff_od * 0.08).clamp(4.0, 10.0);
                    let band_w = (eff_od * 0.45).clamp(25.0, 60.0);
                    let r_in = eff_od * 0.5 + 0.5;
                    let r_out = r_in + band_t;
                    let ear_w = r_out + (band_t * 3.5).clamp(18.0, 38.0);
                    let ear_h = band_t * 2.2;
                    let rod_d = if dn <= 40 {
                        10.0
                    } else if dn <= 100 {
                        12.0
                    } else if dn <= 200 {
                        16.0
                    } else {
                        20.0
                    };

                    let start_pt = add3(center, scale3(axis_n, -band_w * 0.5));
                    create_sketch_on_frame(start_pt, neg_side, up_dir, &format!("{comp_label} RingSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": r_out }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    let out = run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": band_w,
                            "operation": "new",
                            "body_name": comp_label,
                            "name": format!("{comp_label} Ring")
                        }),
                    )?;
                    let body = out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&comp_label)
                        .to_string();

                    // 좌우 체결 볼트 러그
                    create_sketch_on_frame(start_pt, neg_side, up_dir, &format!("{comp_label} EarSk"))?;
                    run_cmd(
                        "sketch.line",
                        json!({
                            "points": [
                                [-ear_w, -ear_h * 0.5],
                                [ear_w, -ear_h * 0.5],
                                [ear_w, ear_h * 0.5],
                                [-ear_w, ear_h * 0.5],
                                [-ear_w, -ear_h * 0.5]
                            ]
                        }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": band_w,
                            "operation": "join",
                            "targets": [body],
                            "name": format!("{comp_label} BoltEars")
                        }),
                    )?;

                    // 내경 관통 절삭 (파이프/보온재 외경 + 0.5mm 여유)
                    let cut_start = add3(center, scale3(axis_n, -band_w * 0.5 - 1.0));
                    create_sketch_on_frame(cut_start, neg_side, up_dir, &format!("{comp_label} BoreSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": r_in }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": band_w + 2.0,
                            "operation": "cut",
                            "targets": [body],
                            "name": format!("{comp_label} ClampBore")
                        }),
                    )?;

                    // 상부 전산볼트 행거 로드 (+up_dir)
                    let rod_orig = add3(center, scale3(up_dir, r_out - 1.5));
                    create_sketch_on_normal(rod_orig, up_dir, &format!("{comp_label} RodSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": rod_d * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": rod_l + 1.5,
                            "operation": "join",
                            "targets": [body],
                            "name": format!("{comp_label} HangerRod")
                        }),
                    )?;
                    body
                }

                "trunnion" => {
                    let trun_od = (main_od * 0.72).clamp(27.2, main_od * 0.85);
                    let trun_wt = (pspec.wt * 0.9).clamp(2.5, 8.0);
                    let trun_id = (trun_od - 2.0 * trun_wt).max(8.0);
                    let base_sz = (trun_od * 2.0).clamp(100.0, 350.0);
                    let base_t = (trun_od * 0.14).clamp(10.0, 20.0);

                    let stub_start = add3(center, scale3(down_dir, main_od * 0.32));
                    let stub_len = shoe_h + main_od * 0.18;
                    create_sketch_on_normal(stub_start, down_dir, &format!("{comp_label} LegSk"))?;
                    run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": trun_od * 0.5 }))?;
                    run_cmd("sketch.finish", json!({}))?;
                    let out = run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": stub_len,
                            "operation": "new",
                            "body_name": comp_label,
                            "name": format!("{comp_label} Leg")
                        }),
                    )?;
                    let body = out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&comp_label)
                        .to_string();

                    // 하부 앵커 베이스 플레이트
                    let plate_start = add3(center, scale3(down_dir, main_od * 0.5 + shoe_h - base_t));
                    create_sketch_on_frame(plate_start, axis_n, side_dir, &format!("{comp_label} BaseSk"))?;
                    run_cmd(
                        "sketch.line",
                        json!({
                            "points": [
                                [-base_sz * 0.5, -base_sz * 0.5],
                                [base_sz * 0.5, -base_sz * 0.5],
                                [base_sz * 0.5, base_sz * 0.5],
                                [-base_sz * 0.5, base_sz * 0.5],
                                [-base_sz * 0.5, -base_sz * 0.5]
                            ]
                        }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": base_t,
                            "operation": "join",
                            "targets": [body],
                            "name": format!("{comp_label} BasePlate")
                        }),
                    )?;

                    // 중공 내경 절삭 (베이스 플레이트 위쪽까지만)
                    if trun_id > 4.0 && stub_len > base_t + 4.0 {
                        create_sketch_on_normal(stub_start, down_dir, &format!("{comp_label} BoreSk"))?;
                        run_cmd("sketch.circle.center", json!({ "center": [0.0, 0.0], "radius": trun_id * 0.5 }))?;
                        run_cmd("sketch.finish", json!({}))?;
                        run_cmd(
                            "solid.extrude",
                            json!({
                                "distance": stub_len - base_t,
                                "operation": "cut",
                                "targets": [body],
                                "name": format!("{comp_label} Bore")
                            }),
                        )?;
                    }

                    // 파이프 외경 새들 절삭
                    let cut_span = trun_od + 20.0;
                    let cut_start = add3(center, scale3(axis_n, -cut_span * 0.5));
                    create_sketch_on_frame(cut_start, neg_side, up_dir, &format!("{comp_label} SaddleSk"))?;
                    run_cmd(
                        "sketch.circle.center",
                        json!({ "center": [0.0, 0.0], "radius": main_od * 0.5 + 0.2 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": cut_span,
                            "operation": "cut",
                            "targets": [body],
                            "name": format!("{comp_label} SaddleCut")
                        }),
                    )?;
                    body
                }

                // 기본값: U-Bolt 파이프 클램프 + 하부 베이스 플레이트 + 양쪽 체결 너트
                _ => {
                    let bar_d = if dn <= 25 {
                        8.0
                    } else if dn <= 65 {
                        10.0
                    } else if dn <= 125 {
                        12.0
                    } else if dn <= 250 {
                        16.0
                    } else {
                        20.0
                    };
                    let u_r = eff_od * 0.5 + bar_d * 0.5 + 1.0;
                    let plate_t = (bar_d * 0.9).clamp(8.0, 18.0);
                    let plate_w = 2.0 * u_r + bar_d * 3.2;
                    let plate_l = (bar_d * 4.0).clamp(40.0, 90.0);
                    let plate_top_y = -(eff_od * 0.5 + 1.0);
                    let leg_bot_y = plate_top_y - plate_t - bar_d * 1.8;

                    let u_sk = format!("{comp_label} UBoltPathSk");
                    create_sketch_on_frame(center, neg_side, up_dir, &u_sk)?;
                    let r1 = run_cmd(
                        "sketch.line",
                        json!({ "points": [[u_r, leg_bot_y], [u_r, 0.0]] }),
                    )?;
                    let a1 = run_cmd(
                        "sketch.arc.center_point",
                        json!({ "center": [0.0, 0.0], "start": [u_r, 0.0], "sweep": 180.0 }),
                    )?;
                    let r2 = run_cmd(
                        "sketch.line",
                        json!({ "points": [[-u_r, 0.0], [-u_r, leg_bot_y]] }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;

                    let mut path_ids: Vec<String> = Vec::new();
                    for res in [&r1, &a1, &r2] {
                        if let Some(id) = res
                            .get("created")
                            .and_then(|c| c.get("curves"))
                            .and_then(|v| v.as_array())
                            .and_then(|a| a.first())
                            .and_then(|v| v.as_str())
                            .or_else(|| {
                                res.get("curves")
                                    .and_then(|v| v.as_array())
                                    .and_then(|a| a.first())
                                    .and_then(|v| v.as_str())
                            })
                        {
                            path_ids.push(id.to_string());
                        }
                    }
                    if path_ids.len() < 3 {
                        path_ids = vec!["l1".into(), "a1".into(), "l2".into()];
                    }
                    let out = run_cmd(
                        "solid.pipe",
                        json!({
                            "path_sketch": u_sk,
                            "path": path_ids,
                            "diameter": bar_d,
                            "operation": "new",
                            "body_name": comp_label,
                            "name": format!("{comp_label} UBolt")
                        }),
                    )?;
                    hide_browser_items(&[&u_sk]);
                    let body = out
                        .get("created_bodies")
                        .and_then(|v| v.as_array())
                        .and_then(|a| a.first())
                        .and_then(|v| v.as_str())
                        .unwrap_or(&comp_label)
                        .to_string();

                    // 하부 강판 베이스 플레이트
                    let p_start = add3(center, scale3(axis_n, -plate_l * 0.5));
                    create_sketch_on_frame(p_start, neg_side, up_dir, &format!("{comp_label} PlateSk"))?;
                    run_cmd(
                        "sketch.line",
                        json!({
                            "points": [
                                [-plate_w * 0.5, plate_top_y - plate_t],
                                [plate_w * 0.5, plate_top_y - plate_t],
                                [plate_w * 0.5, plate_top_y],
                                [-plate_w * 0.5, plate_top_y],
                                [-plate_w * 0.5, plate_top_y - plate_t]
                            ]
                        }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": plate_l,
                            "operation": "join",
                            "targets": [body],
                            "name": format!("{comp_label} BasePlate")
                        }),
                    )?;

                    // 양쪽 체결 너트 2개 (cross(side_dir, axis_n) == +up_dir → 플레이트 바닥면으로 돌출 결합)
                    let nut_h = bar_d * 0.85;
                    let nut_r = bar_d * 0.92;
                    let nut_plane_orig = add3(center, scale3(up_dir, plate_top_y - plate_t - nut_h));
                    create_sketch_on_frame(nut_plane_orig, side_dir, axis_n, &format!("{comp_label} NutsSk"))?;
                    run_cmd(
                        "sketch.polygon.circumscribed",
                        json!({ "center": [-u_r, 0.0], "radius": nut_r, "sides": 6 }),
                    )?;
                    run_cmd(
                        "sketch.polygon.circumscribed",
                        json!({ "center": [u_r, 0.0], "radius": nut_r, "sides": 6 }),
                    )?;
                    run_cmd("sketch.finish", json!({}))?;
                    run_cmd(
                        "solid.extrude",
                        json!({
                            "distance": nut_h + 0.5,
                            "operation": "join",
                            "targets": [body],
                            "name": format!("{comp_label} HexNuts")
                        }),
                    )?;
                    body
                }
            };

            // 재질 미지정 시 구조용 강재(SS400) 자동 적용
            if lib_ctx.material.is_some() {
                lib_ctx.apply_material_to_body(&actual)?;
            } else {
                lib_ctx.apply_preset_material_to_body(&actual, MaterialPreset::StructuralSteel)?;
            }
            lib_ctx.finish_parametric_component(comp_id);
            created_bodies.push(actual);

            if use_joint {
                if let Some(s_occ) = sup_occ {
                    let joint_ok = if eff_joint == "cylindrical" {
                        let lo = -((t_pos - half_foot).max(0.0));
                        let hi = ((seg_len - t_pos) - half_foot).max(0.0);
                        create_cylindrical_joint_along_axis(
                            host_occ,
                            s_occ,
                            center,
                            axis_n,
                            Some((lo, hi)),
                            &format!("{comp_label} SlideSpin"),
                        )
                    } else {
                        create_rigid_joint_on_face(
                            host_occ,
                            s_occ,
                            None,
                            center,
                            axis_n,
                            &format!("{comp_label} Rigid"),
                        )
                    };
                    if joint_ok {
                        joints_created += 1;
                    }
                }
            }
        }
    }

    log::log(
        Level::Info,
        &tr_s!(
            format!(
                "배관 서포트 배치 완료: type={sup_type}, {}개 생성 (DN={detected_dns:?}, 조인트={joints_created}, ASME B31.1 권장 최대 지지간격={first_span_m:.1}m)",
                created_bodies.len()
            ),
            format!(
                "Placed {} pipe support(s): type={sup_type} (DN={detected_dns:?}, joints={joints_created}, ASME B31.1 max span={first_span_m:.1}m)",
                created_bodies.len()
            )
        ),
    );
    Ok(json!({
        "status": "ok",
        "entry": "place-support",
        "support_type": sup_type,
        "supports_created": created_bodies.len(),
        "detected_dns": detected_dns,
        "joints_created": joints_created,
        "recommended_max_span_m": first_span_m,
        "bodies": created_bodies
    })
    .to_string())
}

/// SolidCraft v0.71.0 네이티브 배관 간섭·클리어런스·수력 유속·만수 중량·볼트 집계 검증 (`check-piping`)
pub fn check_piping_entry(
    p: &UnifiedParams,
    is_preview: bool,
) -> Result<String, PluginError> {
    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let (_, sch) = resolve_schedule(std, p);
    let fluid = FluidService::from_opt(p.fluid_service.as_deref()).unwrap_or(FluidService::Cw);
    let flow_m3h = p.flow_rate_m3h.unwrap_or(15.0).max(0.0);
    let min_clearance = p.min_clearance_mm.unwrap_or(25.0).max(0.0);
    let highlight = p.highlight_clashes.unwrap_or(true) && !is_preview;

    // 1) 모델 바디 전체 측정 → 공관 중량 & 배관 체적 기반 만수 중량 추정
    let meas = run_cmd("inspect.measure", json!({})).unwrap_or_else(|_| json!({}));
    let bodies_arr = meas
        .get("bodies")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut all_names: Vec<String> = Vec::new();
    let mut dry_mass_kg = 0.0_f64;
    let mut pipe_vol_mm3 = 0.0_f64;
    let mut pipe_count = 0usize;
    let mut support_count = 0usize;
    let mut insulation_count = 0usize;

    for b in &bodies_arr {
        let Some(name) = b.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        all_names.push(name.to_string());
        let vol = b.get("volume_mm3").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let mass_g = b
            .get("mass_g")
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| (vol / 1000.0) * 7.85);
        dry_mass_kg += mass_g / 1000.0;

        match classify_body_name(name) {
            crate::panel::PartKind::Pipe => {
                pipe_count += 1;
                pipe_vol_mm3 += vol;
            }
            crate::panel::PartKind::Support => support_count += 1,
            crate::panel::PartKind::Insulation => insulation_count += 1,
            _ => {}
        }
    }

    // 내경 유체 중량 추정: 일반 배관 단면적비(ID²/(OD²-ID²) ≈ 3.4)를 적용한 보수적 만수 중량 산출
    let pspec = find_pipe(std, dn, sch).or_else(|| find_pipe_default(std, dn));
    let id_mm = pspec.map(|s| s.id()).unwrap_or((dn as f64).max(10.0));
    let od_mm = pspec.map(|s| s.od).unwrap_or(id_mm + 6.0);
    let bore_to_wall_ratio = if od_mm > id_mm + 0.5 {
        (id_mm * id_mm) / (od_mm * od_mm - id_mm * id_mm)
    } else {
        3.4
    };
    let est_fluid_vol_m3 = (pipe_vol_mm3 * bore_to_wall_ratio) * 1e-9;
    let est_fluid_mass_kg = est_fluid_vol_m3 * fluid.density_kg_m3();
    let operating_mass_kg = dry_mass_kg + est_fluid_mass_kg;

    // 2) SolidCraft v0.71.0 네이티브 간섭 검사 (`inspect.interference`)
    let mut clash_pairs: Vec<Value> = Vec::new();
    let mut clash_body_names: Vec<String> = Vec::new();
    if all_names.len() >= 2 {
        if let Ok(int_res) = run_cmd(
            "inspect.interference",
            json!({
                "skip_within": "component",
                "limit": 50
            }),
        ) {
            if let Some(arr) = int_res.get("interferences").and_then(|v| v.as_array()) {
                for item in arr {
                    let vol = item
                        .get("volume_mm3")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    let intent = item
                        .get("intent")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unintended");
                    if intent.starts_with("intended") || vol < 1.0 {
                        continue;
                    }
                    let a = item.get("a").and_then(|v| v.as_str()).unwrap_or("");
                    let b = item.get("b").and_then(|v| v.as_str()).unwrap_or("");
                    if !a.is_empty() && !clash_body_names.contains(&a.to_string()) {
                        clash_body_names.push(a.to_string());
                    }
                    if !b.is_empty() && !clash_body_names.contains(&b.to_string()) {
                        clash_body_names.push(b.to_string());
                    }
                    clash_pairs.push(json!({
                        "a": a,
                        "b": b,
                        "volume_mm3": (vol * 10.0).round() / 10.0
                    }));
                }
            }
        }
    }

    // 3) SolidCraft v0.71.0 최소 클리어런스 검사 (`inspect.clearance`)
    let mut near_pairs: Vec<Value> = Vec::new();
    if min_clearance > 0.5 && all_names.len() >= 2 {
        if let Ok(clr_res) = run_cmd(
            "inspect.clearance",
            json!({
                "clearance": min_clearance,
                "skip_within": "component"
            }),
        ) {
            if let Some(arr) = clr_res.get("near").and_then(|v| v.as_array()) {
                for item in arr {
                    let dist = item
                        .get("distance_mm")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);
                    // 의도된 밀착 접촉(<= 0.5mm: 플랜지-가스켓, 서포트-파이프 등)은 제외하고 실제 근접 이격 위반만 보고
                    if dist <= 0.5 || dist >= min_clearance {
                        continue;
                    }
                    let a = item.get("a").and_then(|v| v.as_str()).unwrap_or("");
                    let b = item.get("b").and_then(|v| v.as_str()).unwrap_or("");
                    near_pairs.push(json!({
                        "a": a,
                        "b": b,
                        "distance_mm": (dist * 10.0).round() / 10.0
                    }));
                    if near_pairs.len() >= 30 {
                        break;
                    }
                }
            }
        }
    }

    // 충돌 바디 3D 뷰포트 즉시 강조 선택
    if highlight && !clash_body_names.is_empty() {
        let items: Vec<Value> = clash_body_names
            .iter()
            .map(|n| json!({ "type": "body", "body": n }))
            .collect();
        let _ = run_cmd("select.set", json!({ "items": items }));
    }

    // 4) 플랜지 볼트 & 가스켓 소요량 집계 (`component.list` 메타데이터 기반)
    let mut bolt_totals: BTreeMap<String, usize> = BTreeMap::new();
    let mut gasket_total = 0usize;
    if let Ok(clist) = run_cmd("component.list", json!({})) {
        if let Some(comps) = clist.get("components").and_then(|v| v.as_array()) {
            for c in comps {
                let cname = c.get("name").and_then(|v| v.as_str()).unwrap_or("");
                if cname.to_ascii_lowercase().contains("gasket") {
                    gasket_total += 1;
                }
                if let Some(bs) = c
                    .get("properties")
                    .and_then(|pr| pr.get("bolt_spec"))
                    .and_then(|v| v.as_str())
                {
                    if let Some((sz, qty_s)) = bs.split_once('x') {
                        if let Ok(q) = qty_s.trim().parse::<usize>() {
                            *bolt_totals.entry(sz.trim().to_string()).or_insert(0) += q;
                        }
                    }
                }
            }
        }
    }

    // 5) 수력 유속·압력손실 & ASME B31.1 권장 최대 서포트 간격
    let hyd = calc_pipe_hydraulics(id_mm, flow_m3h, fluid);
    let span_m = asme_b31_1_support_span_m(dn);

    let audit_summary = if !clash_pairs.is_empty() {
        tr_s!(
            format!(
                "⚠ 충돌 {}건 / 근접 {}건 | 유속 {:.2}m/s | 만수 {:.1}kg",
                clash_pairs.len(),
                near_pairs.len(),
                hyd.velocity_m_s,
                operating_mass_kg
            ),
            format!(
                "⚠ {} clash(es) / {} near | v={:.2}m/s | OpWt={:.1}kg",
                clash_pairs.len(),
                near_pairs.len(),
                hyd.velocity_m_s,
                operating_mass_kg
            )
        )
    } else if hyd.over_velocity {
        tr_s!(
            format!(
                "✓ 간섭 0건 | ⚠ 과유속 {:.2}m/s (>{:.1}) | 만수 {:.1}kg",
                hyd.velocity_m_s, hyd.max_rec_velocity_m_s, operating_mass_kg
            ),
            format!(
                "✓ 0 clashes | ⚠ High vel {:.2}m/s (>{:.1}) | OpWt={:.1}kg",
                hyd.velocity_m_s, hyd.max_rec_velocity_m_s, operating_mass_kg
            )
        )
    } else {
        tr_s!(
            format!(
                "✓ 간섭 0건 · 근접 {}건 | 유속 {:.2}m/s | 만수 {:.1}kg",
                near_pairs.len(),
                hyd.velocity_m_s,
                operating_mass_kg
            ),
            format!(
                "✓ 0 clashes · {} near | v={:.2}m/s | OpWt={:.1}kg",
                near_pairs.len(),
                hyd.velocity_m_s,
                operating_mass_kg
            )
        )
    };

    // SolidCraft v0.71.0 storage@0.1에 최근 검증 결과 저장 (BOM 패널과 공유)
    save_design_storage_patch(
        json!({
            "last_audit": {
                "summary": audit_summary,
                "clash_count": clash_pairs.len(),
                "clearance_violations": near_pairs.len(),
                "dry_mass_kg": (dry_mass_kg * 100.0).round() / 100.0,
                "operating_mass_kg": (operating_mass_kg * 100.0).round() / 100.0,
                "velocity_m_s": (hyd.velocity_m_s * 100.0).round() / 100.0,
                "fluid": fluid.code()
            }
        }),
        is_preview,
    );

    log::log(
        Level::Info,
        &tr_s!(
            format!(
                "배관 공학 검증 완료: {audit_summary} | 공관={dry_mass_kg:.1}kg, 유체={est_fluid_mass_kg:.1}kg, ΔP={:.1}kPa/100m, 권장 지지간격={span_m:.1}m",
                hyd.pressure_drop_kpa_per_100m
            ),
            format!(
                "Piping audit complete: {audit_summary} | Dry={dry_mass_kg:.1}kg, Fluid={est_fluid_mass_kg:.1}kg, dP={:.1}kPa/100m, MaxSpan={span_m:.1}m",
                hyd.pressure_drop_kpa_per_100m
            )
        ),
    );

    Ok(json!({
        "status": "ok",
        "entry": "check-piping",
        "summary": audit_summary,
        "clash_count": clash_pairs.len(),
        "clashes": clash_pairs,
        "clearance_threshold_mm": min_clearance,
        "clearance_violations": near_pairs.len(),
        "near_pairs": near_pairs,
        "pipe_count": pipe_count,
        "support_count": support_count,
        "insulation_count": insulation_count,
        "dry_mass_kg": (dry_mass_kg * 100.0).round() / 100.0,
        "fluid_mass_kg": (est_fluid_mass_kg * 100.0).round() / 100.0,
        "operating_mass_kg": (operating_mass_kg * 100.0).round() / 100.0,
        "hydraulics": {
            "dn": dn,
            "id_mm": id_mm,
            "fluid_service": fluid.code(),
            "fluid_label": fluid.label(),
            "flow_rate_m3h": flow_m3h,
            "velocity_m_s": (hyd.velocity_m_s * 1000.0).round() / 1000.0,
            "max_recommended_velocity_m_s": hyd.max_rec_velocity_m_s,
            "over_velocity": hyd.over_velocity,
            "pressure_drop_kpa_per_100m": (hyd.pressure_drop_kpa_per_100m * 100.0).round() / 100.0,
            "fluid_mass_kg_per_m": (hyd.fluid_mass_kg_per_m * 1000.0).round() / 1000.0
        },
        "recommended_max_span_m": span_m,
        "flange_bolts": bolt_totals,
        "gasket_count": gasket_total
    })
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn support_positions_handle_single_and_repeated_spans() {
        // Single mode (repeat = 0)
        let single = compute_support_positions(2000.0, 450.0, 0.0, 50.0);
        assert_eq!(single, vec![450.0]);

        // Repeat spacing 900mm on 2000mm pipe with 100mm margins -> usable 1800mm -> 3 supports at 100, 1000, 1900
        let rep = compute_support_positions(2000.0, 450.0, 900.0, 100.0);
        assert_eq!(rep.len(), 3);
        assert!((rep[0] - 100.0).abs() < 1e-6);
        assert!((rep[1] - 1000.0).abs() < 1e-6);
        assert!((rep[2] - 1900.0).abs() < 1e-6);
    }
}
