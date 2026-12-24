//! SolidCraft `dialog@0.1` (`dialog_hook`) 실시간 위치·이동거리(mm)·스냅 상태 계산 모듈 (v0.5.2)
//!
//! - `insert-valve` 및 `attach-flange` 대화상자에서 파이프 원통면·끝단·3D 모서리·스케치 선분을 선택하거나
//!   `valve_position` / `valve_offset` / `custom_t_ratio` 등을 변경할 때마다(120ms 디바운스)
//!   읽기 전용 명령만으로 구간 길이, 시작/끝 거리(mm), 기준점 대비 이동량(±mm), 정중앙·끝단 스냅 상태 및
//!   끝단 간섭 안전 보정량을 계산해 필드 바로 아래에 동적 힌트(`hint`)로 실시간 표시합니다.
//! - 동일한 순수 기하 계산 함수(`evaluate_segment_placement`)를 미리보기 전용 3D 가이드 렌더링과 공유해
//!   대화상자 수치와 3D 뷰포트 강조 링·방향 화살표가 0.1 mm 오차 이내로 일치합니다.

use serde_json::{json, Map, Value};

use crate::craft::plugin::types::PluginError;
use crate::edit_pipe::discover_pipe_from_selection;
use crate::path::{
    dist3, dot3, orthonormal_frame, resolve_pipe_targets, sub3, PipePickTarget, ResolvedPath,
};
use crate::specs::{
    asme_b31_1_support_span_m, calc_pipe_hydraulics, detect_dn_from_diameter, find_fitting,
    find_flange, find_pipe, find_pipe_default, find_valve, tee_branch_m, FluidService, Standard,
};
use crate::support::compute_support_positions;
use crate::{parse_dn, parse_standard, resolve_schedule, run_cmd, UnifiedParams};

macro_rules! tr_dlg {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

/// 스냅 강조 판정 허용 오차 (mm)
pub const SNAP_TOL_MM: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapKind {
    Midpoint,
    StartLimit,
    EndLimit,
    Quarter25,
    Quarter75,
    Free,
}

impl SnapKind {
    pub fn is_snapped(self) -> bool {
        self != Self::Free
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Midpoint => tr_dlg!("★ 정중앙 스냅 (50%)", "★ Midpoint Snap (50%)"),
            Self::StartLimit => tr_dlg!("▶ 시작 안전끝단 스냅", "▶ Start Safe-End Snap"),
            Self::EndLimit => tr_dlg!("◀ 끝 안전끝단 스냅", "◀ Finish Safe-End Snap"),
            Self::Quarter25 => tr_dlg!("◆ 1/4 지점 (25%)", "◆ Quarter Point (25%)"),
            Self::Quarter75 => tr_dlg!("◆ 3/4 지점 (75%)", "◆ 3/4 Point (75%)"),
            Self::Free => "",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SegmentPlacement {
    pub seg_len: f64,
    pub t_base: f64,
    pub t_final: f64,
    pub clamp_delta: f64,
    pub fits_cut: bool,
    pub snap: SnapKind,
}

/// 직선 구간(`[0, seg_len]`) 상에서 배치 모드·오프셋·절단 폭에 따른 최종 위치,
/// 끝단 안전 보정량(`clamp_delta`), 스냅 상태(`SnapKind`)를 계산합니다.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_segment_placement(
    seg_len: f64,
    t_click: f64,
    pos_mode: &str,
    custom_t_ratio: f64,
    offset_mm: f64,
    should_cut: bool,
    cut_rel_min: f64,
    cut_rel_max: f64,
) -> SegmentPlacement {
    let seg_len = seg_len.max(0.0);
    let t_click = t_click.clamp(0.0, seg_len);
    let t_base = match pos_mode {
        "start" => 0.0,
        "end" => seg_len,
        "mid" => seg_len * 0.5,
        "quarter_25" => seg_len * 0.25,
        "quarter_75" => seg_len * 0.75,
        "custom_t" => seg_len * custom_t_ratio.clamp(0.0, 1.0),
        _ => t_click,
    };
    let t_raw = t_base + offset_mm;

    let cut_span = (cut_rel_max - cut_rel_min).max(0.0);
    let t_min_safe = (3.0 - cut_rel_min).clamp(0.0, seg_len);
    let t_max_safe = (seg_len - 3.0 - cut_rel_max).clamp(0.0, seg_len);
    let fits_cut = !should_cut || (seg_len > cut_span + 6.0 && t_min_safe <= t_max_safe);

    let (t_final, clamp_delta) = if should_cut && fits_cut {
        let clamped = t_raw.clamp(t_min_safe, t_max_safe);
        (clamped, clamped - t_raw)
    } else {
        (t_raw, 0.0)
    };

    let start_ref = if should_cut && fits_cut { t_min_safe } else { 0.0 };
    let end_ref = if should_cut && fits_cut { t_max_safe } else { seg_len };
    let mid_ref = seg_len * 0.5;

    let snap = if seg_len >= 10.0 && (t_final - mid_ref).abs() <= SNAP_TOL_MM {
        SnapKind::Midpoint
    } else if (t_final - start_ref).abs() <= SNAP_TOL_MM {
        SnapKind::StartLimit
    } else if (t_final - end_ref).abs() <= SNAP_TOL_MM {
        SnapKind::EndLimit
    } else if seg_len >= 40.0 && (t_final - seg_len * 0.25).abs() <= SNAP_TOL_MM {
        SnapKind::Quarter25
    } else if seg_len >= 40.0 && (t_final - seg_len * 0.75).abs() <= SNAP_TOL_MM {
        SnapKind::Quarter75
    } else {
        SnapKind::Free
    };

    SegmentPlacement {
        seg_len,
        t_base,
        t_final,
        clamp_delta,
        fits_cut,
        snap,
    }
}

fn format_offset_hint(pl: &SegmentPlacement, should_cut: bool, cut_span: f64) -> String {
    let from_start = pl.t_final;
    let from_end = pl.seg_len - pl.t_final;
    let moved = pl.t_final - pl.t_base;

    let mut s = tr_dlg!(
        format!(
            "구간 {:.1}mm | 시작 {:.1}mm · 끝 {:.1}mm (기준 대비 {:+.1}mm)",
            pl.seg_len, from_start, from_end, moved
        ),
        format!(
            "Span {:.1}mm | Start {:.1}mm · End {:.1}mm ({:+.1}mm from ref)",
            pl.seg_len, from_start, from_end, moved
        )
    );
    if pl.snap.is_snapped() {
        s.push_str("  ");
        s.push_str(pl.snap.badge());
    }
    if should_cut && !pl.fits_cut {
        s.push_str(&tr_dlg!(
            format!(" | ⚠ 구간({:.0}mm)<절단폭({:.0}mm) 절단 생략", pl.seg_len, cut_span),
            format!(" | ⚠ Span ({:.0}mm) < cut ({:.0}mm), cut skipped", pl.seg_len, cut_span)
        ));
    } else if pl.clamp_delta.abs() > 0.1 {
        s.push_str(&tr_dlg!(
            format!(" | ⚠ 끝단 간섭 방지 {:+.1}mm 자동 보정", pl.clamp_delta),
            format!(" | ⚠ Safe-end clamp {:+.1}mm", pl.clamp_delta)
        ));
    }
    s
}

fn describe_world_dir(v: [f64; 3]) -> String {
    let ax = v[0].abs();
    let ay = v[1].abs();
    let az = v[2].abs();
    if az >= 0.96 {
        if v[2] >= 0.0 {
            tr_dlg!("+Z (위쪽)", "+Z (Up)").to_string()
        } else {
            tr_dlg!("-Z (아래쪽)", "-Z (Down)").to_string()
        }
    } else if ax >= 0.96 {
        if v[0] >= 0.0 {
            tr_dlg!("+X (우측)", "+X (Right)").to_string()
        } else {
            tr_dlg!("-X (좌측)", "-X (Left)").to_string()
        }
    } else if ay >= 0.96 {
        if v[1] >= 0.0 {
            tr_dlg!("+Y (뒤쪽)", "+Y (Back)").to_string()
        } else {
            tr_dlg!("-Y (앞쪽)", "-Y (Front)").to_string()
        }
    } else {
        let mut parts: Vec<&str> = Vec::new();
        if ax >= 0.25 {
            parts.push(if v[0] >= 0.0 { "+X" } else { "-X" });
        }
        if ay >= 0.25 {
            parts.push(if v[1] >= 0.0 { "+Y" } else { "-Y" });
        }
        if az >= 0.25 {
            parts.push(if v[2] >= 0.0 { "+Z" } else { "-Z" });
        }
        let tag = if parts.is_empty() {
            "3D".to_string()
        } else {
            parts.join("/")
        };
        format!("{tag} ({:.2}, {:.2}, {:.2})", v[0], v[1], v[2])
    }
}

fn format_stem_direction_hint(axis_dir: [f64; 3], stem_angle_deg: f64) -> String {
    let (cur_dir, _, _) = orthonormal_frame(axis_dir, stem_angle_deg);
    let (dir_0, _, _) = orthonormal_frame(axis_dir, 0.0);
    let (dir_90, _, _) = orthonormal_frame(axis_dir, 90.0);
    let (dir_180, _, _) = orthonormal_frame(axis_dir, 180.0);
    let (dir_m90, _, _) = orthonormal_frame(axis_dir, -90.0);
    tr_dlg!(
        format!(
            "현재 핸드휠/레버 방향({stem_angle_deg:.0}°): {} | 기준 0°={} · 90°={} · 180°={} · -90°={}",
            describe_world_dir(cur_dir),
            describe_world_dir(dir_0),
            describe_world_dir(dir_90),
            describe_world_dir(dir_180),
            describe_world_dir(dir_m90),
        ),
        format!(
            "Handwheel/lever dir ({stem_angle_deg:.0}°): {} | Ref 0°={} · 90°={} · 180°={} · -90°={}",
            describe_world_dir(cur_dir),
            describe_world_dir(dir_0),
            describe_world_dir(dir_90),
            describe_world_dir(dir_180),
            describe_world_dir(dir_m90),
        )
    )
}

fn format_joint_mode_hint(req_mode: &str, is_valve: bool, is_pipe_end: bool, should_cut: bool) -> String {
    let eff = match req_mode {
        "cylindrical" | "drag" => "cylindrical",
        "rigid" | "fixed" => "rigid",
        "none" | "off" => "none",
        _ => {
            if is_pipe_end {
                "rigid"
            } else {
                "cylindrical"
            }
        }
    };
    match eff {
        "cylindrical" => {
            if is_valve && should_cut {
                tr_dlg!(
                    "★ 실행 후 3D 뷰포트에서 밸브(+상대 플랜지 일체)를 직접 드래그해 이동·360° 회전 가능! (위치 자유 탐색 시 '파이프 절단=절단 안 함' 권장)",
                    "★ Drag valve (+mating flanges together) directly in 3D viewport to slide & spin 360°! (Use 'No Cut' to explore positions freely)"
                ).to_string()
            } else if is_valve {
                tr_dlg!(
                    "★ 실행 후 3D 뷰포트에서 밸브(+상대 플랜지 일체)를 직접 드래그해 배관 축 이동 및 핸드휠 360° 회전 가능!",
                    "★ Drag valve (+mating flanges together) directly in 3D viewport to slide along pipe & spin handwheel 360°!"
                ).to_string()
            } else {
                tr_dlg!(
                    "★ 실행 후 3D 뷰포트에서 플랜지(+맞댐쌍·가스켓 일체)를 직접 드래그해 배관 축 이동·회전 가능!",
                    "★ Drag flange (+mating pair & gasket together) directly in 3D viewport to slide & rotate along pipe!"
                ).to_string()
            }
        }
        "rigid" => tr_dlg!(
            "✓ 배관 끝단면 강체 조인트 — 가이드 바디/배관 크기 수정 시 자동으로 함께 이동합니다.",
            "✓ Rigid joint to pipe end face — follows automatically when guide body or pipe resizes."
        ).to_string(),
        _ => tr_dlg!(
            "조인트 없이 정적 고정 부품으로 배치합니다.",
            "Places static grounded parts without assembly joints."
        ).to_string(),
    }
}

fn format_ratio_hint(seg_len: f64, ratio: f64) -> String {
    let r = ratio.clamp(0.0, 1.0);
    let pos_mm = seg_len * r;
    let to_mid = pos_mm - seg_len * 0.5;
    tr_dlg!(
        format!(
            "비율 {:.2} = 시작에서 {:.1}mm (정중앙 대비 {:+.1}mm)",
            r, pos_mm, to_mid
        ),
        format!(
            "Ratio {:.2} = {:.1}mm from start ({:+.1}mm from mid)",
            r, pos_mm, to_mid
        )
    )
}

/// 단일 `ResolvedPath`(스케치 선분 또는 3D 모서리 체인)의 전체 길이를 읽기 전용으로 계산합니다.
fn measure_resolved_path_length(path: &ResolvedPath) -> Option<f64> {
    match path {
        ResolvedPath::Edges { edges, .. } => {
            let mut total = 0.0;
            for e in edges {
                if let (Some(s), Some(t)) = (e.start, e.end) {
                    total += dist3(s, t);
                }
            }
            if total > 0.5 { Some(total) } else { None }
        }
        ResolvedPath::Sketch { sketch, curves } => {
            let insp = run_cmd("sketch.inspect", json!({ "sketch": sketch })).ok()?;
            let arr = insp.get("curves")?.as_array()?;
            let mut total = 0.0;
            for c in arr {
                let id = c.get("id").and_then(|v| v.as_str()).unwrap_or("");
                if !curves.iter().any(|k| k == id) {
                    continue;
                }
                if let Some(len) = c.get("length").and_then(|v| v.as_f64()) {
                    total += len;
                } else if let (Some(p0), Some(p1)) = (
                    c.get("start").and_then(|v| v.as_array()),
                    c.get("end").and_then(|v| v.as_array()),
                ) {
                    if p0.len() >= 2 && p1.len() >= 2 {
                        let dx = p1[0].as_f64().unwrap_or(0.0) - p0[0].as_f64().unwrap_or(0.0);
                        let dy = p1[1].as_f64().unwrap_or(0.0) - p0[1].as_f64().unwrap_or(0.0);
                        total += (dx * dx + dy * dy).sqrt();
                    }
                }
            }
            if total > 0.5 { Some(total) } else { None }
        }
    }
}

fn compute_wn_z_end(std: Standard, rating: &str, dn: u16, is_rf: bool) -> f64 {
    let Some(fspec) = find_flange(std, rating, dn) else {
        return 0.0;
    };
    let rf_h = if is_rf { fspec.rf_h } else { 0.0 };
    let z_back = match std {
        Standard::Ks => fspec.tf.max(rf_h + 0.5),
        Standard::Asme => rf_h + fspec.tf,
    };
    fspec
        .y_wn
        .map(|y_wn| {
            if fspec.rating == "CL150" || fspec.rating == "CL300" {
                if is_rf { y_wn.max(z_back) } else { (y_wn - fspec.rf_h).max(z_back) }
            } else {
                (rf_h + y_wn).max(z_back)
            }
        })
        .unwrap_or(z_back)
}

fn build_valve_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let Some(sel) = p.path_selection.as_ref().filter(|v| !v.is_empty()) else {
        patches.insert(
            "valve_offset".into(),
            json!({
                "hint": tr_dlg!(
                    "파이프 원통면·끝단·모서리를 선택하면 구간 길이, 이동 거리(mm), 정중앙/끝단 스냅 상태가 실시간 표시됩니다.",
                    "Pick a pipe cylinder, end face, or path to see live span, offset (mm), and midpoint/end snap status."
                )
            }),
        );
        return patches;
    };

    let Ok(targets) = resolve_pipe_targets(&sel[..1], "path_selection") else {
        return patches;
    };
    let Some(first) = targets.into_iter().next() else {
        return patches;
    };

    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let fallback_dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let vtype = p.valve_type.as_deref().unwrap_or("gate");
    let rating = match std {
        Standard::Ks => p.rating_ks.as_deref().unwrap_or("10K"),
        Standard::Asme => p.rating_asme.as_deref().unwrap_or("CL150"),
    };
    let pos = p.valve_position.as_deref().unwrap_or("auto");
    let custom_t = p.custom_t_ratio.unwrap_or(0.5);
    let offset_mm = p.valve_offset.unwrap_or(0.0);
    let stem_angle = p.stem_angle_deg.unwrap_or(0.0);
    let req_joint = p.joint_mode.as_deref().unwrap_or("auto");
    let gap = p.gasket_gap.unwrap_or(2.0).max(0.0);
    let mating_mode = match p
        .mating_flange_type
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("none") | Some("off") => "none",
        Some("so") => "so",
        Some("wn") => "wn",
        Some("auto") => "auto",
        _ => if p.include_mating_flanges.unwrap_or(true) { "auto" } else { "none" },
    };
    let should_cut = match p
        .pipe_cut_mode
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("none") | Some("off") => false,
        Some("auto") | Some("cut") => true,
        _ => p.cut_existing_pipe.unwrap_or(true),
    };

    match first {
        PipePickTarget::PipeCylinder {
            axis_dir,
            detected_diameter_mm,
            click_on_axis,
            seg_start,
            seg_end,
            ..
        } => {
            let dn = if auto_dn {
                detect_dn_from_diameter(std, detected_diameter_mm)
                    .map(|(d, _)| d)
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            let ftf = find_valve(dn)
                .map(|v| match vtype {
                    "ball" => v.l_ball,
                    "globe" => v.l_globe,
                    "check" => v.l_check,
                    "butterfly" => v.l_butterfly,
                    _ => v.l_gate,
                })
                .unwrap_or(178.0);
            let effective_mating = match mating_mode {
                "none" => None,
                "wn" => Some("wn"),
                "so" => Some("so"),
                _ => find_flange(std, rating, dn).map(|f| {
                    if f.y_so.is_some() && f.bore_so.is_some() {
                        "so"
                    } else if f.y_wn.is_some() && f.bore_wn.is_some() {
                        "wn"
                    } else {
                        "bl"
                    }
                }),
            };
            let cut_span = match effective_mating {
                Some("wn") => ftf + 2.0 * (gap + compute_wn_z_end(std, rating, dn, true)),
                Some(_) => ftf + 2.0 * gap,
                None => ftf,
            };
            let half_cut = cut_span * 0.5;
            let seg_len = dist3(seg_start, seg_end);
            let t_click = dot3(sub3(click_on_axis, seg_start), axis_dir);
            let pl = evaluate_segment_placement(
                seg_len,
                t_click,
                pos,
                custom_t,
                offset_mm,
                should_cut,
                -half_cut,
                half_cut,
            );

            patches.insert(
                "valve_position".into(),
                json!({
                    "hint": tr_dlg!(
                        format!("파이프 Ø{detected_diameter_mm:.1}mm 감지 → DN{dn} (면간거리 L={ftf:.0}mm)"),
                        format!("Detected pipe Ø{detected_diameter_mm:.1}mm → DN{dn} (FtF={ftf:.0}mm)")
                    )
                }),
            );
            patches.insert(
                "valve_offset".into(),
                json!({ "hint": format_offset_hint(&pl, should_cut, cut_span) }),
            );
            patches.insert(
                "stem_angle_deg".into(),
                json!({ "hint": format_stem_direction_hint(axis_dir, stem_angle) }),
            );
            patches.insert(
                "joint_mode".into(),
                json!({ "hint": format_joint_mode_hint(req_joint, true, false, should_cut) }),
            );
            if pos == "custom_t" {
                patches.insert(
                    "custom_t_ratio".into(),
                    json!({ "hint": format_ratio_hint(seg_len, custom_t) }),
                );
            }
        }
        PipePickTarget::PipeEnd {
            outward_normal,
            detected_diameter_mm,
            ..
        } => {
            let dn = if auto_dn {
                detected_diameter_mm
                    .and_then(|d| detect_dn_from_diameter(std, d).map(|(auto_d, _)| auto_d))
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            let ftf = find_valve(dn)
                .map(|v| match vtype {
                    "ball" => v.l_ball,
                    "globe" => v.l_globe,
                    "check" => v.l_check,
                    "butterfly" => v.l_butterfly,
                    _ => v.l_gate,
                })
                .unwrap_or(178.0);
            patches.insert(
                "valve_offset".into(),
                json!({
                    "hint": tr_dlg!(
                        format!("파이프 끝단 기준 DN{dn} (L={ftf:.0}mm) 외향 자동 정렬 | 추가 오프셋 {:+.1}mm", offset_mm),
                        format!("Pipe end DN{dn} (FtF={ftf:.0}mm) outward flush | Extra offset {:+.1}mm", offset_mm)
                    )
                }),
            );
            patches.insert(
                "stem_angle_deg".into(),
                json!({ "hint": format_stem_direction_hint(outward_normal, stem_angle) }),
            );
            patches.insert(
                "joint_mode".into(),
                json!({ "hint": format_joint_mode_hint(req_joint, true, true, false) }),
            );
        }
        PipePickTarget::Path(resolved) => {
            if let Some(seg_len) = measure_resolved_path_length(&resolved) {
                let effective_pos = if pos == "auto" || pos == "click" { "mid" } else { pos };
                let pl = evaluate_segment_placement(
                    seg_len,
                    seg_len * 0.5,
                    effective_pos,
                    custom_t,
                    offset_mm,
                    false,
                    0.0,
                    0.0,
                );
                patches.insert(
                    "valve_offset".into(),
                    json!({ "hint": format_offset_hint(&pl, false, 0.0) }),
                );
                patches.insert(
                    "joint_mode".into(),
                    json!({ "hint": format_joint_mode_hint(req_joint, true, false, false) }),
                );
                if pos == "custom_t" {
                    patches.insert(
                        "custom_t_ratio".into(),
                        json!({ "hint": format_ratio_hint(seg_len, custom_t) }),
                    );
                }
            }
        }
    }

    patches
}

fn build_flange_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let Some(sel) = p.path_selection.as_ref().filter(|v| !v.is_empty()) else {
        patches.insert(
            "flange_offset".into(),
            json!({
                "hint": tr_dlg!(
                    "파이프 원통면을 선택하면 구간 길이, 이동 거리(mm), 정중앙·끝단 스냅 상태가 실시간 표시됩니다.",
                    "Pick a pipe cylinder to see live span, offset (mm), and midpoint/end snap status."
                )
            }),
        );
        return patches;
    };

    let Ok(targets) = resolve_pipe_targets(&sel[..1], "path_selection") else {
        return patches;
    };
    let Some(first) = targets.into_iter().next() else {
        return patches;
    };

    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let fallback_dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let rating = match std {
        Standard::Ks => p.rating_ks.as_deref().unwrap_or("10K"),
        Standard::Asme => p.rating_asme.as_deref().unwrap_or("CL150"),
    };
    let ftype = match std {
        Standard::Ks => p.flange_type_ks.as_deref().unwrap_or("so"),
        Standard::Asme => p.flange_type_asme.as_deref().unwrap_or("wn"),
    };
    let facing = p.facing.as_deref().unwrap_or("rf");
    let pos = p.attach_position.as_deref().unwrap_or("auto");
    let custom_t = p.custom_t_ratio.unwrap_or(0.5);
    let offset_mm = p.flange_offset.unwrap_or(0.0);
    let req_joint = p.joint_mode.as_deref().unwrap_or("auto");
    let gap = p.gasket_gap.unwrap_or(3.0).max(0.0);
    let should_cut = p.cut_existing_pipe.unwrap_or(true);
    let pair_mid = p.pair_mating_flange.unwrap_or(false) || p.auto_pair_mid_pipe.unwrap_or(true);

    match first {
        PipePickTarget::PipeCylinder {
            axis_dir,
            detected_diameter_mm,
            click_on_axis,
            seg_start,
            seg_end,
            ..
        } => {
            let dn = if auto_dn {
                detect_dn_from_diameter(std, detected_diameter_mm)
                    .map(|(d, _)| d)
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            let is_rf = facing == "rf";
            let fspec = find_flange(std, rating, dn);
            let rf_h = if is_rf { fspec.map(|f| f.rf_h).unwrap_or(2.0) } else { 0.0 };
            let z_back = fspec
                .map(|f| match std {
                    Standard::Ks => f.tf.max(rf_h + 0.5),
                    Standard::Asme => rf_h + f.tf,
                })
                .unwrap_or(16.0);
            let z_end = if ftype == "wn" {
                compute_wn_z_end(std, rating, dn, is_rf)
            } else {
                z_back
            };
            let (cut_min, cut_max) = if pair_mid {
                let hc = match ftype {
                    "so" => gap * 0.5 + rf_h,
                    "wn" => gap * 0.5 + z_end,
                    _ => gap * 0.5 + z_back,
                }
                .max(1.0);
                (-hc, hc)
            } else {
                let sgn = if p.flip_direction.unwrap_or(false) { -1.0 } else { 1.0 };
                let a = sgn * (-gap.max(2.0));
                let b = sgn
                    * match ftype {
                        "so" => rf_h.max(0.5),
                        "wn" => z_end,
                        _ => z_back,
                    };
                (a.min(b), a.max(b))
            };
            let cut_span = (cut_max - cut_min).max(2.0);
            let seg_len = dist3(seg_start, seg_end);
            let t_click = dot3(sub3(click_on_axis, seg_start), axis_dir);
            let pl = evaluate_segment_placement(
                seg_len,
                t_click,
                pos,
                custom_t,
                offset_mm,
                should_cut,
                cut_min,
                cut_max,
            );

            patches.insert(
                "attach_position".into(),
                json!({
                    "hint": tr_dlg!(
                        format!("파이프 Ø{detected_diameter_mm:.1}mm 감지 → DN{dn} {}", ftype.to_uppercase()),
                        format!("Detected pipe Ø{detected_diameter_mm:.1}mm → DN{dn} {}", ftype.to_uppercase())
                    )
                }),
            );
            patches.insert(
                "flange_offset".into(),
                json!({ "hint": format_offset_hint(&pl, should_cut, cut_span) }),
            );
            patches.insert(
                "joint_mode".into(),
                json!({
                    "hint": format_joint_mode_hint(
                        req_joint,
                        false,
                        matches!(pos, "start" | "end" | "both"),
                        should_cut,
                    )
                }),
            );
            if pos == "custom_t" {
                patches.insert(
                    "custom_t_ratio".into(),
                    json!({ "hint": format_ratio_hint(seg_len, custom_t) }),
                );
            }
        }
        PipePickTarget::PipeEnd {
            detected_diameter_mm,
            ..
        } => {
            let dn = if auto_dn {
                detected_diameter_mm
                    .and_then(|d| detect_dn_from_diameter(std, d).map(|(auto_d, _)| auto_d))
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            patches.insert(
                "flange_offset".into(),
                json!({
                    "hint": tr_dlg!(
                        format!("파이프 끝단 DN{dn} 기준 오프셋 {:+.1}mm", offset_mm),
                        format!("Pipe end DN{dn} axial offset {:+.1}mm", offset_mm)
                    )
                }),
            );
            patches.insert(
                "joint_mode".into(),
                json!({ "hint": format_joint_mode_hint(req_joint, false, true, false) }),
            );
        }
        PipePickTarget::Path(resolved) => {
            if let Some(seg_len) = measure_resolved_path_length(&resolved) {
                let effective_pos = if pos == "auto" || pos == "both" { "end" } else { pos };
                let pl = evaluate_segment_placement(
                    seg_len,
                    seg_len,
                    effective_pos,
                    custom_t,
                    offset_mm,
                    false,
                    0.0,
                    0.0,
                );
                patches.insert(
                    "flange_offset".into(),
                    json!({ "hint": format_offset_hint(&pl, false, 0.0) }),
                );
                if pos == "custom_t" {
                    patches.insert(
                        "custom_t_ratio".into(),
                        json!({ "hint": format_ratio_hint(seg_len, custom_t) }),
                    );
                }
            }
        }
    }

    patches
}

fn build_edit_pipe_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let Some(sel) = p.path_selection.as_ref().filter(|v| !v.is_empty()) else {
        patches.insert(
            "path_selection".into(),
            json!({
                "hint": tr_dlg!(
                    "수정할 기존 배관의 면·모서리·바디를 선택하면 현재 관경(DN), 코너 수, 엘보우 상태가 실시간 표시됩니다.",
                    "Pick a face, edge, or body of an existing pipe to inspect its DN, corner count, and elbow status live."
                )
            }),
        );
        return patches;
    };

    let Ok((pipe, click_pt)) = discover_pipe_from_selection(sel) else {
        patches.insert(
            "path_selection".into(),
            json!({
                "hint": tr_dlg!(
                    "선택한 바디에서 `배관 라우팅` 피처를 찾지 못했습니다. 기존 배관 본체를 선택해 주세요.",
                    "No routed pipe feature found on selection. Please select an existing routed pipe body."
                )
            }),
        );
        return patches;
    };

    let total_c = pipe.corners.len();
    let elbow_c = pipe
        .corners
        .iter()
        .filter(|c| c.existing_radius_mm.is_some())
        .count();
    let trans_c = pipe.corners.iter().filter(|c| c.is_3d_transition).count();
    let sharp_planar_c = total_c.saturating_sub(elbow_c + trans_c);
    let mode_badge = if pipe.is_3d_sketch_pipe && pipe.is_associative {
        tr_dlg!("[3D 3축 연동]", "[3D 3-Axis Assoc]")
    } else if pipe.is_3d_sketch_pipe {
        tr_dlg!("[3D 스케치]", "[3D Sketch]")
    } else if pipe.is_associative {
        tr_dlg!("[3축 연동]", "[3-Axis Assoc]")
    } else {
        tr_dlg!("[2D 스케치]", "[2D Sketch]")
    };

    patches.insert(
        "path_selection".into(),
        json!({
            "hint": tr_dlg!(
                format!(
                    "감지: Ø{:.1}mm (DN{}) {} | 코너 {}개 (엘보우 {} · 직각 {} · 3D전환 {})",
                    pipe.od_mm, pipe.detected_dn, mode_badge, total_c, elbow_c, sharp_planar_c, trans_c
                ),
                format!(
                    "Detected: Ø{:.1}mm (DN{}) {} | {} corner(s) ({} elbow · {} sharp · {} 3D-trans)",
                    pipe.od_mm, pipe.detected_dn, mode_badge, total_c, elbow_c, sharp_planar_c, trans_c
                )
            )
        }),
    );

    let active_dn = if p.spec_action.as_deref() == Some("update") {
        parse_dn("dn", &p.dn, "50").unwrap_or(pipe.detected_dn)
    } else {
        pipe.detected_dn
    };
    if let Some(fit) = find_fitting(active_dn) {
        let sr = fit.sr_radius.unwrap_or(fit.lr_radius * (2.0 / 3.0));
        patches.insert(
            "pipe_elbow_radius".into(),
            json!({
                "hint": tr_dlg!(
                    format!("DN{} 기준: 1.5D LR = {:.1}mm · 1D SR = {:.1}mm", active_dn, fit.lr_radius, sr),
                    format!("DN{} radii: 1.5D LR = {:.1}mm · 1D SR = {:.1}mm", active_dn, fit.lr_radius, sr)
                )
            }),
        );
    }

    let action = p.elbow_action.as_deref().unwrap_or("apply_all");
    let action_hint = match action {
        "nearest_corner" => {
            if let Some(cp) = click_pt {
                if let Some(nc) = pipe.corners.iter().min_by(|a, b| {
                    dist3(a.vertex_3d, cp)
                        .partial_cmp(&dist3(b.vertex_3d, cp))
                        .unwrap_or(std::cmp::Ordering::Equal)
                }) {
                    let cur_s = match nc.existing_radius_mm {
                        Some(r) => tr_dlg!(format!("현재 R={r:.1}mm"), format!("current R={r:.1}mm")),
                        None => tr_dlg!("현재 직각(마이터)".to_string(), "current sharp miter".to_string()),
                    };
                    tr_dlg!(
                        format!(
                            "★ 클릭 최근접 코너 #{} 대상 ({cur_s}, 최대 안전 R={:.1}mm)",
                            nc.global_idx + 1,
                            nc.max_safe_radius_mm
                        ),
                        format!(
                            "★ Nearest corner #{} targeted ({cur_s}, max safe R={:.1}mm)",
                            nc.global_idx + 1,
                            nc.max_safe_radius_mm
                        )
                    )
                } else {
                    tr_dlg!(
                        "수정 가능한 코너가 없습니다.".to_string(),
                        "No editable corners found on this pipe.".to_string()
                    )
                }
            } else {
                tr_dlg!(
                    "코너 #1을 대상으로 수정합니다 (뷰포트에서 원하는 모서리 근처를 클릭하면 자동 선택).".to_string(),
                    "Targets corner #1 (click near a specific bend in the viewport to auto-target it).".to_string()
                )
            }
        }
        "convert_3d_all_elbows" => tr_dlg!(
            format!(
                "★ 3D 전환 코너({}개) 포함 전체 {}개 코너를 단일 3D 원호 엘보우로 변환합니다 (가이드 바디 연동은 해제되며 이후에도 재수정 가능).",
                trans_c, total_c
            ),
            format!(
                "★ Converts all {} corner(s) (including {} 3D transition(s)) into one smooth 3D arc route (detaches guide-body link; remains re-editable).",
                total_c, trans_c
            )
        ),
        "revert_miter" => tr_dlg!(
            "기존 엘보우 원호를 제거하고 깔끔한 직각(마이터) 코너로 복원합니다 (3축 연동 유지).".to_string(),
            "Removes existing elbow arcs and restores clean sharp miter corners (preserves 3-axis associativity).".to_string()
        ),
        "keep" => tr_dlg!(
            "기존 엘보우 형상은 그대로 유지하고 관경·재질·경로 합류·끝단 플랜지만 적용합니다.".to_string(),
            "Keeps existing elbows unchanged; applies only spec/material/path/end-flange changes.".to_string()
        ),
        _ => {
            if trans_c > 0 {
                tr_dlg!(
                    format!(
                        "✓ 끊어진 3D 평면 전환 코너({trans_c}개)를 포함한 전체 {total_c}개 코너를 단일 연속 3D 경로로 자동 치유하고 엘보우를 적용합니다(가이드 바디 3축 연동 보존)."
                    ),
                    format!(
                        "✓ Auto-heals {trans_c} disconnected 3D transition corner(s) and applies elbows to all {total_c} corners in one continuous 3D path (preserves 3-axis link)."
                    )
                )
            } else {
                tr_dlg!(
                    "✓ 기존 배관을 삭제하지 않고 인플레이스로 모든 코너 엘보우를 추가/변경합니다(3축 연동 유지).".to_string(),
                    "✓ Adds/updates all corner elbows in-place without deleting the pipe (preserves 3-axis link).".to_string()
                )
            }
        }
    };
    patches.insert("elbow_action".into(), json!({ "hint": action_hint }));

    patches
}

fn build_route_pipe_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let lr = find_fitting(dn)
        .map(|f| f.lr_radius)
        .unwrap_or((dn as f64 * 1.5).max(15.0));
    let sr = find_fitting(dn)
        .and_then(|f| f.sr_radius)
        .unwrap_or((dn as f64).max(12.0));
    let od = find_pipe_default(std, dn).map(|s| s.od).unwrap_or(dn as f64 + 10.0);

    patches.insert(
        "pipe_elbow_radius".into(),
        json!({
            "hint": tr_dlg!(
                format!("DN{dn} 기준: 1.5D LR = {lr:.1}mm · 1.0D SR = {sr:.1}mm · 사용자 지정 R(mm) 직접 입력 가능"),
                format!("DN{dn} radii: 1.5D LR = {lr:.1}mm · 1.0D SR = {sr:.1}mm · or enter custom R (mm)")
            )
        }),
    );

    if p.pipe_elbow_radius.as_deref() == Some("custom") {
        let req_r = p.custom_elbow_radius.unwrap_or(lr);
        let min_safe = (od * 0.55).ceil();
        let ratio_d = req_r / (dn as f64).max(1.0);
        let hint = if req_r < min_safe {
            tr_dlg!(
                format!("⚠ R={req_r:.1}mm가 배관 외경(Ø{od:.1}mm) 반지름보다 작습니다 (권장 R ≥ {min_safe:.0}mm)"),
                format!("⚠ R={req_r:.1}mm is smaller than pipe outer radius (Ø{od:.1}mm; recommended R ≥ {min_safe:.0}mm)")
            )
        } else {
            tr_dlg!(
                format!("✓ 지정 반경 R={req_r:.1}mm (≈{ratio_d:.2}D | 표준 LR={lr:.1}mm · SR={sr:.1}mm)"),
                format!("✓ Custom R={req_r:.1}mm (≈{ratio_d:.2}D | Std LR={lr:.1}mm · SR={sr:.1}mm)")
            )
        };
        patches.insert("custom_elbow_radius".into(), json!({ "hint": hint }));
    }

    let ins_t = p.insulation_thickness.unwrap_or(0.0).max(0.0);
    if ins_t >= 1.0 {
        let ins_od = od + 2.0 * ins_t;
        patches.insert(
            "insulation_thickness".into(),
            json!({
                "hint": tr_dlg!(
                    format!("★ 반투명 보온재 피복 외경: Ø{ins_od:.1}mm (배관 Ø{od:.1}mm + 2×{ins_t:.0}mm, 0.2mm 간극 적용)"),
                    format!("★ Translucent insulation OD: Ø{ins_od:.1}mm (Pipe Ø{od:.1}mm + 2×{ins_t:.0}mm, 0.2mm clearance)")
                )
            }),
        );
    }

    if let Some(fl) = FluidService::from_opt(p.fluid_service.as_deref()) {
        let span_m = asme_b31_1_support_span_m(dn);
        patches.insert(
            "fluid_service".into(),
            json!({
                "hint": tr_dlg!(
                    format!(
                        "KS A 0503 식별색 {} · 권장 최대유속 {:.1}m/s · DN{dn} ASME B31.1 권장 지지간격 {span_m:.1}m",
                        fl.color_hex(),
                        fl.max_velocity_m_s()
                    ),
                    format!(
                        "ASME A13.1 color {} · Max rec vel {:.1}m/s · DN{dn} ASME B31.1 max support span {span_m:.1}m",
                        fl.color_hex(),
                        fl.max_velocity_m_s()
                    )
                )
            }),
        );
    }

    patches
}

fn format_branch_direction_hint(axis_dir: [f64; 3], angle_deg: f64, is_tee: bool) -> String {
    let (cur_dir, _, _) = orthonormal_frame(axis_dir, angle_deg);
    let (dir_0, _, _) = orthonormal_frame(axis_dir, 0.0);
    let (dir_90, _, _) = orthonormal_frame(axis_dir, 90.0);
    let (dir_180, _, _) = orthonormal_frame(axis_dir, 180.0);
    let (dir_m90, _, _) = orthonormal_frame(axis_dir, -90.0);
    if is_tee {
        tr_dlg!(
            format!(
                "티(T) 분기구 방향({angle_deg:.0}°): {} | 기준 0°={} · 90°={} · 180°={} · -90°={}",
                describe_world_dir(cur_dir),
                describe_world_dir(dir_0),
                describe_world_dir(dir_90),
                describe_world_dir(dir_180),
                describe_world_dir(dir_m90),
            ),
            format!(
                "Tee branch dir ({angle_deg:.0}°): {} | Ref 0°={} · 90°={} · 180°={} · -90°={}",
                describe_world_dir(cur_dir),
                describe_world_dir(dir_0),
                describe_world_dir(dir_90),
                describe_world_dir(dir_180),
                describe_world_dir(dir_m90),
            )
        )
    } else {
        tr_dlg!(
            format!(
                "꺾임/분기 방향({angle_deg:.0}°): {} | 기준 0°={} · 90°={} · 180°={} · -90°={}",
                describe_world_dir(cur_dir),
                describe_world_dir(dir_0),
                describe_world_dir(dir_90),
                describe_world_dir(dir_180),
                describe_world_dir(dir_m90),
            ),
            format!(
                "Bend/branch dir ({angle_deg:.0}°): {} | Ref 0°={} · 90°={} · 180°={} · -90°={}",
                describe_world_dir(cur_dir),
                describe_world_dir(dir_0),
                describe_world_dir(dir_90),
                describe_world_dir(dir_180),
                describe_world_dir(dir_m90),
            )
        )
    }
}

fn build_extend_pipe_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let Some(sel) = p.path_selection.as_ref().filter(|v| !v.is_empty()) else {
        patches.insert(
            "path_selection".into(),
            json!({
                "hint": tr_dlg!(
                    "기존 파이프 원통 외벽을 선택하면 규격 티(T) 피팅을 자동 삽입하고, 끝단면/모서리를 선택하면 직관·엘보·티·리듀서·캡을 이어 붙입니다.",
                    "Pick a pipe cylinder wall to insert a standard Tee fitting, or a pipe end face/rim to attach pipe, elbow, Tee, reducer, or cap."
                )
            }),
        );
        return patches;
    };

    let Ok(targets) = resolve_pipe_targets(&sel[..1], "path_selection") else {
        return patches;
    };
    let Some(first) = targets.into_iter().next() else {
        return patches;
    };

    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let fallback_dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let ext_type = p.extend_type.as_deref().unwrap_or("straight");
    let angle_deg = p.bend_angle_deg.unwrap_or(0.0);
    let req_joint = p.joint_mode.as_deref().unwrap_or("auto");

    match first {
        PipePickTarget::PipeCylinder {
            axis_dir,
            detected_diameter_mm,
            seg_start,
            seg_end,
            ..
        } => {
            let main_dn = if auto_dn {
                detect_dn_from_diameter(std, detected_diameter_mm)
                    .map(|(d, _)| d)
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            let branch_dn = match p.branch_dn.as_deref() {
                None | Some("") | Some("same") => main_dn,
                Some(_) => parse_dn("branch_dn", &p.branch_dn, &main_dn.to_string()).unwrap_or(main_dn),
            };
            let main_od = find_pipe_default(std, main_dn)
                .map(|s| s.od)
                .unwrap_or(detected_diameter_mm);
            let seg_len = dist3(seg_start, seg_end);
            let base_c = find_fitting(main_dn)
                .map(|f| f.tee_c)
                .unwrap_or((main_od * 1.05).max(25.0));
            let base_m = tee_branch_m(main_dn, branch_dn, main_od);
            let is_wye = ext_type == "wye45";
            let is_cross = ext_type == "cross";
            let is_fitting = ext_type != "branch_tap";
            let c_run = if is_wye {
                (base_c * 1.35).max(main_od * 1.35)
            } else {
                base_c
            };
            let m_br = if is_wye {
                (base_m * 2.25).max(main_od * 2.35)
            } else {
                base_m
            };
            let mut sel_hint = if is_fitting {
                let tag = if branch_dn == main_dn {
                    format!("DN{main_dn}")
                } else {
                    format!("DN{main_dn}×DN{branch_dn}")
                };
                let kind_ko = if is_wye {
                    "45° Y형 티"
                } else if is_cross {
                    "4방 크로스"
                } else {
                    "규격 티"
                };
                let kind_en = if is_wye {
                    "45° Lateral Wye"
                } else if is_cross {
                    "4-Way Cross"
                } else {
                    "Std Tee"
                };
                tr_dlg!(
                    format!(
                        "감지: 본관 DN{main_dn} (Ø{detected_diameter_mm:.1}mm, 구간 {seg_len:.0}mm) → {kind_ko} {tag} (전장 2C={:.0}mm · 분기 M={m_br:.0}mm)",
                        2.0 * c_run
                    ),
                    format!(
                        "Detected: Main DN{main_dn} (Ø{detected_diameter_mm:.1}mm, span {seg_len:.0}mm) → {kind_en} {tag} (2C={:.0}mm · M={m_br:.0}mm)",
                        2.0 * c_run
                    )
                )
            } else {
                tr_dlg!(
                    format!("감지: 본관 DN{main_dn} (Ø{detected_diameter_mm:.1}mm, 구간 {seg_len:.0}mm) → 외벽 90° 분기 지관 DN{branch_dn}"),
                    format!("Detected: Main DN{main_dn} (Ø{detected_diameter_mm:.1}mm, span {seg_len:.0}mm) → 90° Branch Tap DN{branch_dn}")
                )
            };
            if is_fitting && p.cut_existing_pipe.unwrap_or(true) && seg_len <= 2.0 * c_run + 6.0 {
                sel_hint.push_str(&tr_dlg!(
                    format!(" | ⚠ 구간({seg_len:.0}mm) < 피팅 전장({:.0}mm) 절단 생략", 2.0 * c_run),
                    format!(" | ⚠ Span ({seg_len:.0}mm) < Fitting 2C ({:.0}mm), cut skipped", 2.0 * c_run)
                ));
            }
            patches.insert("path_selection".into(), json!({ "hint": sel_hint }));
            patches.insert(
                "bend_angle_deg".into(),
                json!({ "hint": format_branch_direction_hint(axis_dir, angle_deg, is_fitting) }),
            );
            if is_fitting {
                let eff_j = match req_joint {
                    "none" | "off" => "none",
                    "rigid" | "fixed" => "rigid",
                    _ => "cylindrical",
                };
                let j_hint = match eff_j {
                    "cylindrical" => tr_dlg!(
                        "★ 실행 후 3D 뷰포트에서 티(T)+분기 지관·플랜지 일체를 배관 축 드래그 이동 및 360° 회전 가능!",
                        "★ Drag Tee (+branch pipe & flange together) in 3D viewport to slide along main pipe & spin 360°!"
                    ),
                    "rigid" => tr_dlg!(
                        "✓ 본관과 강체 조인트로 고정 연결합니다.",
                        "✓ Locks Tee to main pipe with a rigid joint."
                    ),
                    _ => tr_dlg!(
                        "조인트 없이 정적 고정 부품으로 배치합니다.",
                        "Places static grounded Tee without assembly joints."
                    ),
                };
                patches.insert("joint_mode".into(), json!({ "hint": j_hint }));
            }
        }
        PipePickTarget::PipeEnd {
            outward_normal,
            detected_diameter_mm,
            ..
        } => {
            let dn = if auto_dn {
                detected_diameter_mm
                    .and_then(|d| detect_dn_from_diameter(std, d).map(|(dn, _)| dn))
                    .unwrap_or(fallback_dn)
            } else {
                fallback_dn
            };
            let fit = find_fitting(dn);
            let lr = fit.map(|f| f.lr_radius).unwrap_or((dn as f64 * 1.5).max(15.0));
            let sr = fit
                .and_then(|f| f.sr_radius)
                .unwrap_or((dn as f64).max(12.0));
            let c_run = fit.map(|f| f.tee_c).unwrap_or((dn as f64 * 1.2).max(25.0));
            let d_lbl = detected_diameter_mm
                .map(|d| format!("Ø{d:.1}mm"))
                .unwrap_or_else(|| format!("DN{dn}"));
            patches.insert(
                "path_selection".into(),
                json!({
                    "hint": tr_dlg!(
                        format!("감지: 파이프 끝단 DN{dn} ({d_lbl}) | 티 전장 2C={:.0}mm · 엘보 LR={lr:.1}mm / SR={sr:.1}mm", 2.0 * c_run),
                        format!("Detected: Pipe end DN{dn} ({d_lbl}) | Tee 2C={:.0}mm · Elbow LR={lr:.1}mm / SR={sr:.1}mm", 2.0 * c_run)
                    )
                }),
            );
            patches.insert(
                "elbow_radius".into(),
                json!({
                    "hint": tr_dlg!(
                        format!("DN{dn} 기준: 1.5D LR = {lr:.1}mm · 1.0D SR = {sr:.1}mm · 사용자 지정 R(mm) 입력 가능"),
                        format!("DN{dn} radii: 1.5D LR = {lr:.1}mm · 1.0D SR = {sr:.1}mm · or enter custom R (mm)")
                    )
                }),
            );
            patches.insert(
                "bend_angle_deg".into(),
                json!({ "hint": format_branch_direction_hint(outward_normal, angle_deg, matches!(ext_type, "tee" | "wye45" | "cross")) }),
            );
            if matches!(ext_type, "tee" | "wye45" | "cross") {
                patches.insert(
                    "joint_mode".into(),
                    json!({ "hint": format_joint_mode_hint(req_joint, false, true, false) }),
                );
            }
            if ext_type == "reducer" {
                let dn2 = parse_dn("reducer_dn2", &p.reducer_dn2, "40").unwrap_or(40);
                let od1 = find_pipe_default(std, dn).map(|s| s.od).unwrap_or(dn as f64 + 10.0);
                let od2 = find_pipe_default(std, dn2).map(|s| s.od).unwrap_or(dn2 as f64 + 10.0);
                let ecc = ((od1 - od2) * 0.5).abs();
                let rk = p.reducer_kind.as_deref().unwrap_or("concentric");
                let r_hint = match rk {
                    "eccentric_bop" => tr_dlg!(
                        format!("★ 바닥 평탄(BOP) 편심 레듀서 (편심량 e={ecc:.1}mm) — 파이프 랙 지지선 일치 & 드레인 정체 방지"),
                        format!("★ Flat-on-Bottom (BOP) eccentric reducer (offset e={ecc:.1}mm) — flush rack elevation & drainable")
                    ),
                    "eccentric_top" => tr_dlg!(
                        format!("★ 상단 평탄(TOP) 편심 레듀서 (편심량 e={ecc:.1}mm) — 펌프 흡입측 에어포켓/캐비테이션 방지"),
                        format!("★ Flat-on-Top (TOP) eccentric reducer (offset e={ecc:.1}mm) — prevents air pockets at pump suction")
                    ),
                    _ => tr_dlg!(
                        format!("동심 레듀서 (DN{dn} Ø{od1:.1}mm → DN{dn2} Ø{od2:.1}mm) | 편심 선택 시 편심량 e={ecc:.1}mm"),
                        format!("Concentric reducer (DN{dn} Ø{od1:.1}mm → DN{dn2} Ø{od2:.1}mm) | Eccentric offset e={ecc:.1}mm")
                    ),
                };
                patches.insert("reducer_kind".into(), json!({ "hint": r_hint }));
            }
        }
        PipePickTarget::Path(_) => {}
    }

    patches
}

fn build_support_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let Some(sel) = p.path_selection.as_ref().filter(|v| !v.is_empty()) else {
        patches.insert(
            "path_selection".into(),
            json!({
                "hint": tr_dlg!(
                    "서포트를 설치할 기존 파이프 원통 외벽을 선택하면 관경(DN), ASME B31.1 권장 최대 지지간격, 자동 배열 수량이 실시간 계산됩니다.",
                    "Pick an existing pipe cylinder to see detected DN, ASME B31.1 max support span, and auto-spaced count live."
                )
            }),
        );
        return patches;
    };

    let Ok(targets) = resolve_pipe_targets(&sel[..1], "path_selection") else {
        return patches;
    };
    let Some(PipePickTarget::PipeCylinder {
        axis_dir,
        detected_diameter_mm,
        click_on_axis,
        seg_start,
        seg_end,
        ..
    }) = targets.into_iter().next()
    else {
        return patches;
    };

    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let auto_dn = p.auto_detect_dn.unwrap_or(true);
    let fallback_dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let dn = if auto_dn {
        detect_dn_from_diameter(std, detected_diameter_mm)
            .map(|(d, _)| d)
            .unwrap_or(fallback_dn)
    } else {
        fallback_dn
    };
    let span_m = asme_b31_1_support_span_m(dn);
    let seg_len = dist3(seg_start, seg_end);
    let t_click = dot3(sub3(click_on_axis, seg_start), axis_dir);
    let rep_mm = p.repeat_spacing_mm.unwrap_or(0.0).max(0.0);
    let ins_t = p.insulation_thickness.unwrap_or(0.0).max(0.0);
    let main_od = find_pipe_default(std, dn)
        .map(|s| s.od)
        .unwrap_or(detected_diameter_mm);
    let eff_od = main_od + 2.0 * ins_t;
    let margin = (eff_od * 0.65).clamp(40.0, 180.0);
    let positions = compute_support_positions(seg_len, t_click, rep_mm, margin);
    let angle = p.bend_angle_deg.unwrap_or(0.0);
    let (up_dir, _, _) = orthonormal_frame(axis_dir, angle);

    patches.insert(
        "path_selection".into(),
        json!({
            "hint": tr_dlg!(
                format!(
                    "감지: DN{dn} (배관 Ø{main_od:.1}mm, 구간 {seg_len:.0}mm) | ASME B31.1 권장 최대 지지간격: {span_m:.1}m ({:.0}mm)",
                    span_m * 1000.0
                ),
                format!(
                    "Detected: DN{dn} (Pipe Ø{main_od:.1}mm, span {seg_len:.0}mm) | ASME B31.1 max span: {span_m:.1}m ({:.0}mm)",
                    span_m * 1000.0
                )
            )
        }),
    );

    let rep_hint = if rep_mm > 10.0 {
        let over_span = rep_mm > span_m * 1000.0 + 1.0;
        let warn = if over_span {
            tr_dlg!(
                format!(" | ⚠ ASME B31.1 권장({:.0}mm) 초과", span_m * 1000.0),
                format!(" | ⚠ Exceeds ASME B31.1 ({:.0}mm)", span_m * 1000.0)
            )
        } else {
            tr_dlg!(" | ✓ ASME B31.1 간격 충족".to_string(), " | ✓ Within ASME B31.1 span".to_string())
        };
        tr_dlg!(
            format!("★ 구간 {seg_len:.0}mm에 총 {}개 자동 등간격 배치{warn}", positions.len()),
            format!("★ Auto-spacing {} support(s) along {seg_len:.0}mm span{warn}", positions.len())
        )
    } else {
        tr_dlg!(
            format!("단일 배치 (클릭 위치 {t_click:.0}mm) | 반복 간격 입력 시 전 구간 자동 배열 (권장 ≤ {:.0}mm)", span_m * 1000.0),
            format!("Single placement (at {t_click:.0}mm) | Enter spacing for auto-array (rec ≤ {:.0}mm)", span_m * 1000.0)
        )
    };
    patches.insert("repeat_spacing_mm".into(), json!({ "hint": rep_hint }));
    patches.insert(
        "bend_angle_deg".into(),
        json!({
            "hint": tr_dlg!(
                format!("서포트 상부 기준 방향({angle:.0}°): {}", describe_world_dir(up_dir)),
                format!("Support top reference ({angle:.0}°): {}", describe_world_dir(up_dir))
            )
        }),
    );
    patches
}

fn build_check_piping_patches(p: &UnifiedParams) -> Map<String, Value> {
    let mut patches = Map::new();
    let std = parse_standard(&p.standard).unwrap_or(Standard::Ks);
    let dn = parse_dn("dn", &p.dn, "50").unwrap_or(50);
    let (_, sch) = resolve_schedule(std, p);
    let fluid = FluidService::from_opt(p.fluid_service.as_deref()).unwrap_or(FluidService::Cw);
    let flow = p.flow_rate_m3h.unwrap_or(15.0).max(0.0);
    let pspec = find_pipe(std, dn, sch).or_else(|| find_pipe_default(std, dn));
    let id_mm = pspec.map(|s| s.id()).unwrap_or((dn as f64).max(10.0));
    let hyd = calc_pipe_hydraulics(id_mm, flow, fluid);
    let span_m = asme_b31_1_support_span_m(dn);

    patches.insert(
        "dn".into(),
        json!({
            "hint": tr_dlg!(
                format!("DN{dn} SCH {sch} 내경 ID={id_mm:.1}mm | ASME B31.1 권장 최대 지지간격 {span_m:.1}m"),
                format!("DN{dn} SCH {sch} bore ID={id_mm:.1}mm | ASME B31.1 max support span {span_m:.1}m")
            )
        }),
    );
    let status = if hyd.over_velocity {
        tr_dlg!(
            format!("⚠ 권장 최대 유속({:.1}m/s) 초과 — 관경 확대 검토", hyd.max_rec_velocity_m_s),
            format!("⚠ Exceeds rec max velocity ({:.1}m/s) — consider upsizing DN", hyd.max_rec_velocity_m_s)
        )
    } else {
        tr_dlg!(
            format!("✓ 적정 유속 범위 (≤ {:.1}m/s)", hyd.max_rec_velocity_m_s),
            format!("✓ Within recommended velocity (≤ {:.1}m/s)", hyd.max_rec_velocity_m_s)
        )
    };
    patches.insert(
        "flow_rate_m3h".into(),
        json!({
            "hint": tr_dlg!(
                format!("예상 유속: {:.2} m/s | 압력손실: {:.1} kPa/100m | {status}", hyd.velocity_m_s, hyd.pressure_drop_kpa_per_100m),
                format!("Velocity: {:.2} m/s | Head loss: {:.1} kPa/100m | {status}", hyd.velocity_m_s, hyd.pressure_drop_kpa_per_100m)
            )
        }),
    );
    patches
}

/// `dialog-provider.update-fields` 진입점.
/// 읽기 전용으로 빠르게 힌트 패치만 반환하며 어떤 오류에서도 대화상자를 막지 않도록 `{}`로 안전 폴백합니다.
pub fn handle_update_fields(entry: &str, values_json: &str) -> Result<String, PluginError> {
    let Ok(p) = serde_json::from_str::<UnifiedParams>(values_json) else {
        return Ok("{}".to_string());
    };
    let patches = match entry {
        "route-pipe" => build_route_pipe_patches(&p),
        "insert-valve" => build_valve_patches(&p),
        "attach-flange" => build_flange_patches(&p),
        "edit-pipe" => build_edit_pipe_patches(&p),
        "extend-pipe" => build_extend_pipe_patches(&p),
        "place-support" => build_support_patches(&p),
        "check-piping" => build_check_piping_patches(&p),
        _ => Map::new(),
    };
    Ok(Value::Object(patches).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluate_segment_placement_detects_midpoint_and_end_snaps() {
        // 600mm pipe, click at 298mm (within 5mm of 300mm midpoint), valve cut ±91mm
        let mid = evaluate_segment_placement(600.0, 298.0, "auto", 0.5, 0.0, true, -91.0, 91.0);
        assert_eq!(mid.snap, SnapKind::Midpoint);
        assert!(mid.fits_cut);
        assert!(mid.clamp_delta.abs() < 1e-6);

        // Click near start end (20mm) -> clamped to safe min (3 + 91 = 94mm) -> StartLimit snap!
        let start = evaluate_segment_placement(600.0, 20.0, "auto", 0.5, 0.0, true, -91.0, 91.0);
        assert_eq!(start.snap, SnapKind::StartLimit);
        assert!((start.t_final - 94.0).abs() < 1e-6);
        assert!((start.clamp_delta - 74.0).abs() < 1e-6);

        // Quarter point (150mm on 600mm pipe)
        let q25 = evaluate_segment_placement(600.0, 152.0, "auto", 0.5, 0.0, true, -91.0, 91.0);
        assert_eq!(q25.snap, SnapKind::Quarter25);

        // Free offset +37mm from 200mm -> 237mm
        let free = evaluate_segment_placement(600.0, 200.0, "auto", 0.5, 37.0, true, -91.0, 91.0);
        assert_eq!(free.snap, SnapKind::Free);
        assert!((free.t_final - 237.0).abs() < 1e-6);
    }

    #[test]
    fn offset_hint_contains_span_and_snap_badge() {
        let mid = evaluate_segment_placement(600.0, 300.0, "mid", 0.5, 0.0, true, -91.0, 91.0);
        let hint = format_offset_hint(&mid, true, 182.0);
        assert!(hint.contains("600.0mm"));
        assert!(hint.contains("300.0mm"));
        assert!(hint.contains("50%"));

        let q25 = evaluate_segment_placement(600.0, 0.0, "quarter_25", 0.5, 0.0, true, -91.0, 91.0);
        assert_eq!(q25.snap, SnapKind::Quarter25);
        assert!((q25.t_final - 150.0).abs() < 1e-6);

        let q75 = evaluate_segment_placement(600.0, 0.0, "quarter_75", 0.5, 0.0, true, -91.0, 91.0);
        assert_eq!(q75.snap, SnapKind::Quarter75);
        assert!((q75.t_final - 450.0).abs() < 1e-6);
    }

    #[test]
    fn stem_direction_hint_maps_3d_world_axes() {
        let h0 = format_stem_direction_hint([1.0, 0.0, 0.0], 0.0);
        assert!(h0.contains("+Z"));
        let h90 = format_stem_direction_hint([1.0, 0.0, 0.0], 90.0);
        assert!(h90.contains("-Y") || h90.contains("+Y"));
        let hv = format_stem_direction_hint([0.0, 0.0, 1.0], 0.0);
        assert!(hv.contains("+X"));
    }
}
