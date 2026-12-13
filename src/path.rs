//! 스케치 선분(`sketch_curve`), 3D 바디 모서리(`edge`), 파이프 끝단/원통면(`face`) 통합 경로 해석 모듈 (v0.4.0)
//!
//! - `resolve_path_selection`: 배관 라우팅(`route-pipe`)용 스케치 선분 / 3D 모서리 체인 해석 및 자동 정렬.
//! - `resolve_pipe_targets`: `attach-flange` / `insert-valve` / `extend-pipe`용 통합 피커 해석:
//!   1) 파이프 끝단 평면(도넛 단면 `face`) 다중 선택 → 중심·외향 법선·파이프 외경(OD) 자동 추출
//!   2) 파이프 원통 외벽/내벽(`cylinder face`) 선택 → 실제 파이프 중심선·구간 양끝점·클릭 투영점 추출
//!   3) 파이프 끝단 원형 모서리(`circular edge`) 다중 선택 → 각 림의 중심·외향 법선·직경 추출
//!   4) 파이프 외벽 심(seam) 직선 모서리 선택 → 외벽 편심 방지를 위해 실제 원통 중심선으로 자동 스냅
//!   5) 일반 스케치 선분 및 3D 비원형 모서리 → 기존 `ResolvedPath` 그대로 처리
//! - `resolve_straight_segments`: 형강 경로 배치용 직선 세그먼트(스케치 직선 `sketch.inspect` + 3D 모서리 `model.edges`) 추출.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use crate::craft::plugin::log::{self, Level};
use crate::craft::plugin::types::{FieldFailure, PluginError};
use crate::run_cmd;

macro_rules! tr_path {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

fn invalid_path_input(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure {
        field: field.to_string(),
        reason: reason.into(),
    })
}

/// 3D 바디 모서리 하나에 대한 해석 정보
#[derive(Debug, Clone)]
pub struct ResolvedBodyEdge {
    pub index: Option<usize>,
    /// `solid.pipe` (`path_edges`) 및 `construct.plane.along_path` (`edge`)에 전달할 모서리 위의 점
    pub point: [f64; 3],
    pub start: Option<[f64; 3]>,
    pub end: Option<[f64; 3]>,
    /// 다중 모서리 체인에서 이 모서리의 고유 매개변수 방향(`t: 0 -> 1`)이 체인 진행 방향과 반대인지 여부
    pub reversed_in_chain: bool,
}

/// 스케치 경로 또는 3D 바디 모서리 체인 경로
#[derive(Debug, Clone)]
pub enum ResolvedPath {
    Sketch {
        sketch: Value,
        curves: Vec<String>,
    },
    Edges {
        body: String,
        edges: Vec<ResolvedBodyEdge>,
    },
}

/// `construct.plane.along_path` 또는 `construct.plane.offset`에 전달할 경로 기준점
#[derive(Debug, Clone)]
pub enum PathAnchor {
    SketchCurve {
        sketch: Value,
        curve: String,
        t: f64,
    },
    BodyEdge {
        body: String,
        edge_point: [f64; 3],
        t: f64,
    },
    /// 파이프 끝단 면/원형 림/원통 중심선 등 중심점과 법선 벡터로 직접 정의되는 평면 기준
    OriginNormal {
        origin: [f64; 3],
        normal: [f64; 3],
    },
}

/// `attach-flange`, `insert-valve`, `extend-pipe`에서 인식되는 통합 대상
#[derive(Debug, Clone)]
pub enum PipePickTarget {
    /// 기존 파이프의 끝단 (평면 도넛 단면 `face` 또는 원형 림 `edge`)
    PipeEnd {
        body: String,
        origin: [f64; 3],
        outward_normal: [f64; 3],
        detected_diameter_mm: Option<f64>,
        face_point: Option<[f64; 3]>,
    },
    /// 기존 파이프의 원통 구간 (`cylinder face` 또는 파이프 외벽 심 모서리)
    PipeCylinder {
        body: String,
        axis_dir: [f64; 3],
        detected_diameter_mm: f64,
        click_on_axis: [f64; 3],
        seg_start: [f64; 3],
        seg_end: [f64; 3],
    },
    /// 일반 스케치 선분 또는 비원형 3D 바디 모서리 경로
    Path(ResolvedPath),
}

/// 형강 경로 배치용 직선 3D 세그먼트
#[derive(Debug, Clone)]
pub struct StraightSegment {
    pub start: [f64; 3],
    pub length: f64,
    pub axis: [f64; 3],
    pub tag: String,
}

#[derive(Debug, Clone)]
struct ModelEdgeInfo {
    index: usize,
    start: [f64; 3],
    mid: [f64; 3],
    end: [f64; 3],
    length: f64,
}

#[derive(Debug, Clone)]
struct ModelFaceInfo {
    index: usize,
    surface_type: String,
    centroid: Option<[f64; 3]>,
    point: Option<[f64; 3]>,
    plane_normal: Option<[f64; 3]>,
    cyl_origin: Option<[f64; 3]>,
    cyl_axis: Option<[f64; 3]>,
    cyl_radius: Option<f64>,
}

fn parse_vec3(v: &Value) -> Option<[f64; 3]> {
    let arr = v.as_array()?;
    if arr.len() < 3 {
        return None;
    }
    let x = arr[0].as_f64()?;
    let y = arr[1].as_f64()?;
    let z = arr[2].as_f64()?;
    if x.is_finite() && y.is_finite() && z.is_finite() {
        Some([x, y, z])
    } else {
        None
    }
}

pub fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale3(v: [f64; 3], s: f64) -> [f64; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

pub fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn norm3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-9 {
        Some([v[0] / len, v[1] / len, v[2] / len])
    } else {
        None
    }
}

fn point_to_line_dist(p: [f64; 3], line_origin: [f64; 3], line_dir: [f64; 3]) -> f64 {
    let d = sub3(p, line_origin);
    let proj = scale3(line_dir, dot3(d, line_dir));
    let perp = sub3(d, proj);
    (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt()
}

/// 임의의 단위 법선 벡터 `axis`에 대해 오른손 정규직교 좌표계 `(u, v, n)`을 구성하고,
/// `axis`를 중심으로 `angle_deg`만큼 회전된 `(u, v, n)`을 반환합니다.
/// - `angle_deg == 0`일 때: 수평 배관이면 `u`는 월드 `+Z`(위쪽)에 정렬, 수직 배관이면 `+X`에 정렬됩니다.
pub fn orthonormal_frame(axis: [f64; 3], angle_deg: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let n = norm3(axis).unwrap_or([0.0, 0.0, 1.0]);
    let world_up = if n[2].abs() < 0.92 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    // u0 = normalize(world_up - (world_up . n) * n)  --> 0°일 때 위쪽(+Z) 방향
    let u0_raw = sub3(world_up, scale3(n, dot3(world_up, n)));
    let u0 = norm3(u0_raw).unwrap_or([1.0, 0.0, 0.0]);
    let v0 = norm3(cross3(n, u0)).unwrap_or([0.0, 1.0, 0.0]);

    let rad = angle_deg.to_radians();
    let (s, c) = rad.sin_cos();
    let u = add3(scale3(u0, c), scale3(v0, s));
    let v = add3(scale3(u0, -s), scale3(v0, c));
    (u, v, n)
}

/// `origin`과 정규직교 축 `x_dir`, `y_dir`로 구성 평면을 만들지 않고 직접 인라인 평면 스케치를 생성합니다.
/// (뷰포트에 불필요한 주황색 기준 평면이 남지 않도록 합니다.)
pub fn create_sketch_on_frame(
    origin: [f64; 3],
    x_dir: [f64; 3],
    y_dir: [f64; 3],
    name: &str,
) -> Result<(), PluginError> {
    run_cmd(
        "sketch.create",
        json!({
            "plane": {
                "origin": [origin[0], origin[1], origin[2]],
                "x_dir": [x_dir[0], x_dir[1], x_dir[2]],
                "y_dir": [y_dir[0], y_dir[1], y_dir[2]]
            },
            "name": name
        }),
    )?;
    Ok(())
}

/// `origin`과 법선 벡터 `normal`(+Z 돌출 방향)으로 인라인 평면 스케치를 직접 생성합니다.
pub fn create_sketch_on_normal(
    origin: [f64; 3],
    normal: [f64; 3],
    name: &str,
) -> Result<(), PluginError> {
    let (u, v, _) = orthonormal_frame(normal, 0.0);
    create_sketch_on_frame(origin, u, v, name)
}

/// 임시 생성된 기준 평면이나 프로브 스케치를 뷰포트에서 즉시 숨깁니다.
pub fn hide_browser_items(items: &[&str]) {
    if items.is_empty() {
        return;
    }
    let _ = run_cmd(
        "browser.visibility",
        json!({
            "visible": false,
            "items": items
        }),
    );
}

/// 현재 문서(`document.inspect`)에 이미 등록된 타임라인 피처·스케치·바디 이름을 모두 수집합니다.
pub fn collect_existing_document_names() -> HashSet<String> {
    let mut used = HashSet::new();
    let Ok(doc) = run_cmd("document.inspect", json!({})) else {
        return used;
    };
    for key in ["timeline", "sketches", "bodies"] {
        if let Some(arr) = doc.get(key).and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                    used.insert(name.to_string());
                }
            }
        }
    }
    used
}

/// `used` 집합에 이미 존재하는 이름과 충돌하지 않는 고유 접두사(`{base}`, `{base} #2`, `{base} #3`, ...)를 산출하고
/// 예약된 모든 파생 이름(`{candidate}` 및 `{candidate} {suf}`)을 `used`에 등록합니다.
pub fn allocate_unique_prefix(
    base: &str,
    suffixes: &[&str],
    used: &mut HashSet<String>,
) -> String {
    let mut n = 1_usize;
    loop {
        let candidate = if n == 1 {
            base.to_string()
        } else {
            format!("{base} #{n}")
        };
        let conflict = used.contains(&candidate)
            || suffixes
                .iter()
                .any(|s| used.contains(&format!("{candidate} {s}")));
        if !conflict {
            used.insert(candidate.clone());
            for s in suffixes {
                used.insert(format!("{candidate} {s}"));
            }
            return candidate;
        }
        n += 1;
    }
}

/// 현재 문서 루트 타임라인과 충돌하지 않는 고유 접두사(`{base}` 또는 `{base} #N`)를 단발성으로 반환합니다.
pub fn unique_root_prefix(base: &str, suffixes: &[&str]) -> String {
    let mut used = collect_existing_document_names();
    allocate_unique_prefix(base, suffixes, &mut used)
}

fn parse_vec2(v: &Value) -> Option<[f64; 2]> {
    let arr = v.as_array()?;
    if arr.len() < 2 {
        return None;
    }
    let x = arr[0].as_f64()?;
    let y = arr[1].as_f64()?;
    if x.is_finite() && y.is_finite() {
        Some([x, y])
    } else {
        None
    }
}

/// 3D 모서리의 `(start, mid, end)` 세 점만으로 기준 평면을 전혀 만들지 않고
/// 파라미터 `t ∈ [0, 1]`에서의 `(origin, unit_tangent)`를 순수 기하로 산출합니다.
/// - 직선 모서리: `origin = lerp(start, end, t)`, `tangent = normalize(end - start)`
/// - 원호 모서리: 세 점을 지나는 3D 원의 외심·법선·스윕각으로 정확한 접선 산출
/// - 닫힌 원/퇴화 모서리는 `None`을 반환해 호출부 폴백으로 넘깁니다.
fn eval_3d_edge_frame(
    start: [f64; 3],
    mid: [f64; 3],
    end: [f64; 3],
    t: f64,
) -> Option<([f64; 3], [f64; 3])> {
    let tc = t.clamp(0.0, 1.0);
    let chord = sub3(end, start);
    let chord_len = dist3(start, end);
    if chord_len <= 0.05 {
        return None;
    }
    let chord_dir = norm3(chord)?;
    let mid_dev = point_to_line_dist(mid, start, chord_dir);

    // 1) 직선 모서리
    if mid_dev <= 0.05 {
        let origin = add3(start, scale3(chord, tc));
        return Some((origin, chord_dir));
    }

    // 2) 3D 원호 모서리 (세 점 start, mid, end를 지나는 원)
    let a = sub3(mid, start);
    let b = sub3(end, start);
    let n_raw = cross3(a, b);
    let n_len2 = dot3(n_raw, n_raw);
    if n_len2 < 1e-12 {
        return None;
    }
    let plane_n = norm3(n_raw)?;
    let a_len2 = dot3(a, a);
    let b_len2 = dot3(b, b);
    // 3D 외심 오프셋: ((|a|^2 * (b x n_raw) + |b|^2 * (n_raw x a)) / (2 * |n_raw|^2))
    let term1 = scale3(cross3(b, n_raw), a_len2);
    let term2 = scale3(cross3(n_raw, a), b_len2);
    let center = add3(start, scale3(add3(term1, term2), 1.0 / (2.0 * n_len2)));
    let r = dist3(start, center);
    if !r.is_finite() || r < 0.1 {
        return None;
    }

    let u = norm3(sub3(start, center))?;
    let v = norm3(cross3(plane_n, u))?;
    let m_vec = sub3(mid, center);
    let e_vec = sub3(end, center);
    let two_pi = 2.0 * std::f64::consts::PI;
    let a_m = dot3(m_vec, v).atan2(dot3(m_vec, u)).rem_euclid(two_pi);
    let a_e = dot3(e_vec, v).atan2(dot3(e_vec, u)).rem_euclid(two_pi);

    let (sweep, sign) = if a_m <= a_e {
        (a_e, 1.0)
    } else {
        (-(two_pi - a_e), -1.0)
    };
    let ang = sweep * tc;
    let (s, c) = ang.sin_cos();
    let radial = add3(scale3(u, c), scale3(v, s));
    let origin = add3(center, scale3(radial, r));
    let tangent = norm3(scale3(add3(scale3(u, -s), scale3(v, c)), sign))?;
    Some((origin, tangent))
}

fn dist_point_to_segment(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = sub3(b, a);
    let ab2 = dot3(ab, ab);
    if ab2 < 1e-12 {
        return dist3(p, a);
    }
    let u = (dot3(sub3(p, a), ab) / ab2).clamp(0.0, 1.0);
    dist3(p, add3(a, scale3(ab, u)))
}

/// `BodyEdge` 앵커를 `model.edges` 읽기 전용 조회만으로 해석합니다(데이텀 평면 미생성).
fn resolve_body_edge_frame(
    body: &str,
    edge_point: [f64; 3],
    t: f64,
) -> Option<([f64; 3], [f64; 3])> {
    let edges = query_model_edges(body);
    let mut best: Option<(f64, &ModelEdgeInfo)> = None;
    for e in &edges {
        let d_mid = dist3(edge_point, e.mid);
        let d_seg = dist_point_to_segment(edge_point, e.start, e.end);
        let d = d_mid.min(d_seg);
        if best.map(|(bd, _)| d < bd).unwrap_or(true) {
            best = Some((d, e));
        }
    }
    let (best_d, edge) = best?;
    if best_d > 5.0 {
        return None;
    }
    eval_3d_edge_frame(edge.start, edge.mid, edge.end, t)
}

/// `SketchCurve` 앵커를 `sketch.inspect` 읽기 전용 조회만으로 해석합니다(데이텀 평면 미생성).
/// 지원 곡선: `line`, `arc`(SolidCraft 표준 CCW `start_at -> end_at`), `circle`.
fn resolve_sketch_curve_frame(
    sketch: &Value,
    curve_id: &str,
    t: f64,
) -> Option<([f64; 3], [f64; 3])> {
    let info = run_cmd("sketch.inspect", json!({ "sketch": sketch })).ok()?;
    let wp = info.get("world_plane").or_else(|| info.get("plane"))?;
    let wo = wp.get("origin").and_then(parse_vec3)?;
    let wx = wp.get("x_dir").and_then(parse_vec3)?;
    let wy = wp.get("y_dir").and_then(parse_vec3)?;
    let to_world_pt = |p2: [f64; 2]| add3(wo, add3(scale3(wx, p2[0]), scale3(wy, p2[1])));
    let to_world_dir = |d2: [f64; 2]| norm3(add3(scale3(wx, d2[0]), scale3(wy, d2[1])));

    let curves = info.get("curves")?.as_array()?;
    let curve = curves
        .iter()
        .find(|c| c.get("id").and_then(|v| v.as_str()) == Some(curve_id))?;
    let ctype = curve.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let tc = t.clamp(0.0, 1.0);

    match ctype {
        "line" => {
            let p0 = curve.get("start_at").and_then(parse_vec2)?;
            let p1 = curve.get("end_at").and_then(parse_vec2)?;
            let d2 = [p1[0] - p0[0], p1[1] - p0[1]];
            let pt2 = [p0[0] + d2[0] * tc, p0[1] + d2[1] * tc];
            let normal = to_world_dir(d2)?;
            Some((to_world_pt(pt2), normal))
        }
        "arc" => {
            let c2 = curve.get("center_at").and_then(parse_vec2)?;
            let s2 = curve.get("start_at").and_then(parse_vec2)?;
            let e2 = curve.get("end_at").and_then(parse_vec2)?;
            let r = curve
                .get("radius")
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| (s2[0] - c2[0]).hypot(s2[1] - c2[1]));
            if !r.is_finite() || r < 1e-6 {
                return None;
            }
            let two_pi = 2.0 * std::f64::consts::PI;
            let a0 = (s2[1] - c2[1]).atan2(s2[0] - c2[0]);
            let a1 = (e2[1] - c2[1]).atan2(e2[0] - c2[0]);
            let mut sweep = (a1 - a0).rem_euclid(two_pi);
            if sweep < 1e-9 {
                sweep = two_pi;
            }
            let ang = a0 + sweep * tc;
            let (sin_a, cos_a) = ang.sin_cos();
            let pt2 = [c2[0] + r * cos_a, c2[1] + r * sin_a];
            let dir2 = [-sin_a, cos_a];
            let normal = to_world_dir(dir2)?;
            Some((to_world_pt(pt2), normal))
        }
        "circle" => {
            let c2 = curve.get("center_at").and_then(parse_vec2)?;
            let r = curve.get("radius").and_then(|v| v.as_f64())?;
            if !r.is_finite() || r < 1e-6 {
                return None;
            }
            let ang = 2.0 * std::f64::consts::PI * tc;
            let (sin_a, cos_a) = ang.sin_cos();
            let pt2 = [c2[0] + r * cos_a, c2[1] + r * sin_a];
            let dir2 = [-sin_a, cos_a];
            let normal = to_world_dir(dir2)?;
            Some((to_world_pt(pt2), normal))
        }
        _ => None,
    }
}

/// `PathAnchor`의 정확한 월드 `(origin, unit_normal)`을 반환합니다.
/// - `OriginNormal`: 즉시 반환 (데이텀 평면 0개).
/// - `BodyEdge` / `SketchCurve`(직선·원호·원): `model.edges` / `sketch.inspect` 읽기 전용 순수 기하로
///   즉시 해석하므로 뷰포트·타임라인에 불필요한 데이텀 평면과 프로브 스케치를 전혀 생성하지 않습니다.
/// - 스플라인 등 특수 곡선만 `construct.plane.along_path`로 좌표 추출 후 `timeline.delete`로 즉시 완전 삭제합니다.
pub fn resolve_anchor_frame(
    anchor: &PathAnchor,
    tag: &str,
) -> Result<([f64; 3], [f64; 3]), PluginError> {
    match anchor {
        PathAnchor::OriginNormal { origin, normal } => {
            return Ok((*origin, norm3(*normal).unwrap_or([0.0, 0.0, 1.0])));
        }
        PathAnchor::BodyEdge {
            body,
            edge_point,
            t,
        } => {
            if let Some(frame) = resolve_body_edge_frame(body, *edge_point, *t) {
                return Ok(frame);
            }
        }
        PathAnchor::SketchCurve { sketch, curve, t } => {
            if let Some(frame) = resolve_sketch_curve_frame(sketch, curve, *t) {
                return Ok(frame);
            }
        }
    }

    // 스플라인 등 비정형 곡선 폴백: 임시 기준 평면·프로브 스케치로 좌표 추출 직후 타임라인에서 즉시 삭제
    let safe_tag = unique_root_prefix(tag, &["_RefPl", "_RefSk"]);
    let temp_pl = format!("{safe_tag} _RefPl");
    create_anchor_plane(anchor, &temp_pl)?;
    let probe_sk = format!("{safe_tag} _RefSk");
    run_cmd("sketch.create", json!({ "plane": temp_pl, "name": probe_sk }))?;
    run_cmd("sketch.finish", json!({}))?;
    let info = run_cmd("sketch.inspect", json!({ "sketch": probe_sk }))?;
    let deleted = run_cmd(
        "timeline.delete",
        json!({ "features": [&probe_sk, &temp_pl] }),
    )
    .is_ok();
    if !deleted {
        hide_browser_items(&[&temp_pl, &probe_sk]);
    }
    let wp = info.get("world_plane").or_else(|| info.get("plane"));
    if let Some(p) = wp {
        let origin = p.get("origin").and_then(parse_vec3);
        let x = p.get("x_dir").and_then(parse_vec3);
        let y = p.get("y_dir").and_then(parse_vec3);
        if let (Some(o), Some(xd), Some(yd)) = (origin, x, y) {
            if let Some(n) = norm3(cross3(xd, yd)) {
                return Ok((o, n));
            }
        }
    }
    Err(PluginError::Trap(tr_path!(
        format!("경로 기준 프레임({tag})의 월드 좌표를 해석하지 못했습니다."),
        format!("Failed to resolve world frame for path anchor ({tag}).")
    )))
}

fn is_circular_edge_geom(start: [f64; 3], mid: [f64; 3], end: [f64; 3], length: f64) -> bool {
    if length < 1.0 {
        return false;
    }
    if dist3(start, end) > 0.05 {
        return false;
    }
    let d_mid = dist3(start, mid);
    let d_len = length / std::f64::consts::PI;
    d_mid > 0.5 && (d_mid - d_len).abs() <= (d_len * 0.05).max(0.2)
}

fn query_model_edges(body: &str) -> Vec<ModelEdgeInfo> {
    let Ok(res) = run_cmd("model.edges", json!({ "body": body })) else {
        return Vec::new();
    };
    let Some(arr) = res.get("edges").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for (fallback_idx, item) in arr.iter().enumerate() {
        let index = item
            .get("index")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or(fallback_idx);
        let Some(start) = item.get("start").and_then(parse_vec3) else {
            continue;
        };
        let Some(mid) = item.get("mid").and_then(parse_vec3) else {
            continue;
        };
        let Some(end) = item.get("end").and_then(parse_vec3) else {
            continue;
        };
        let length = item
            .get("length")
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| dist3(start, end));
        out.push(ModelEdgeInfo {
            index,
            start,
            mid,
            end,
            length,
        });
    }
    out
}

fn query_model_faces(body: &str) -> Vec<ModelFaceInfo> {
    let Ok(res) = run_cmd("model.faces", json!({ "body": body })) else {
        return Vec::new();
    };
    let Some(arr) = res.get("faces").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for (fallback_idx, f) in arr.iter().enumerate() {
        let index = f
            .get("index")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or(fallback_idx);
        let surface_type = f
            .get("surface_type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let centroid = f.get("centroid").and_then(parse_vec3);
        let point = f.get("point").and_then(parse_vec3);
        let plane_normal = f
            .get("plane_normal")
            .and_then(parse_vec3)
            .and_then(norm3);
        let cyl = f.get("cylinder");
        let cyl_origin = cyl.and_then(|c| c.get("origin")).and_then(parse_vec3);
        let cyl_axis = cyl
            .and_then(|c| c.get("axis"))
            .and_then(parse_vec3)
            .and_then(norm3);
        let cyl_radius = cyl.and_then(|c| c.get("radius")).and_then(|v| v.as_f64());

        out.push(ModelFaceInfo {
            index,
            surface_type,
            centroid,
            point,
            plane_normal,
            cyl_origin,
            cyl_axis,
            cyl_radius,
        });
    }
    out
}

fn point_to_segment_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = sub3(b, a);
    let len2 = dot3(ab, ab);
    if len2 < 1e-12 {
        return dist3(p, a);
    }
    let t = (dot3(sub3(p, a), ab) / len2).clamp(0.0, 1.0);
    let proj = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    dist3(p, proj)
}

fn match_model_edge(
    picked_index: Option<usize>,
    picked_point: Option<[f64; 3]>,
    model_edges: &[ModelEdgeInfo],
) -> Option<&ModelEdgeInfo> {
    if let Some(idx) = picked_index {
        if let Some(found) = model_edges.iter().find(|e| e.index == idx) {
            return Some(found);
        }
    }
    let pt = picked_point?;
    model_edges.iter().min_by(|a, b| {
        let da = dist3(pt, a.mid)
            .min(point_to_segment_dist(pt, a.start, a.mid))
            .min(point_to_segment_dist(pt, a.mid, a.end));
        let db = dist3(pt, b.mid)
            .min(point_to_segment_dist(pt, b.start, b.mid))
            .min(point_to_segment_dist(pt, b.mid, b.end));
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    })
}

fn match_model_face(
    picked_index: Option<usize>,
    picked_point: Option<[f64; 3]>,
    model_faces: &[ModelFaceInfo],
) -> Option<&ModelFaceInfo> {
    if let Some(idx) = picked_index {
        if let Some(found) = model_faces.iter().find(|f| f.index == idx) {
            return Some(found);
        }
    }
    let pt = picked_point?;
    model_faces.iter().min_by(|a, b| {
        let score = |f: &ModelFaceInfo| -> f64 {
            if f.surface_type == "plane" {
                if let (Some(c), Some(n)) = (f.centroid, f.plane_normal) {
                    let plane_d = dot3(sub3(pt, c), n).abs();
                    return plane_d * 100.0 + dist3(pt, c);
                }
            } else if f.surface_type == "cylinder" {
                if let (Some(o), Some(ax), Some(r)) = (f.cyl_origin, f.cyl_axis, f.cyl_radius) {
                    let radial_err = (point_to_line_dist(pt, o, ax) - r).abs();
                    let cd = f.centroid.map(|c| dist3(pt, c)).unwrap_or(0.0);
                    return radial_err * 100.0 + cd * 0.1;
                }
            }
            f.point
                .or(f.centroid)
                .map(|p| dist3(pt, p))
                .unwrap_or(f64::INFINITY)
        };
        score(a)
            .partial_cmp(&score(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

/// 동축 원통 면(`cylinder face`)의 직선 구간 시작점·끝점과 외경(OD)을 계산합니다.
fn resolve_cylinder_segment(
    body: &str,
    cyl_origin: [f64; 3],
    cyl_axis: [f64; 3],
    cyl_radius: f64,
    click_pt: Option<[f64; 3]>,
    faces: &[ModelFaceInfo],
    edges: &[ModelEdgeInfo],
) -> PipePickTarget {
    // 동일 축을 공유하는 원통 면 중 가장 큰 반지름을 외경(OD)으로 사용 (내벽을 클릭한 경우 자동 보정)
    let mut outer_radius = cyl_radius;
    for f in faces {
        if f.surface_type != "cylinder" {
            continue;
        }
        if let (Some(fo), Some(fax), Some(fr)) = (f.cyl_origin, f.cyl_axis, f.cyl_radius) {
            if dot3(fax, cyl_axis).abs() > 0.995
                && point_to_line_dist(fo, cyl_origin, cyl_axis) < 0.5
                && fr > outer_radius
                && fr <= cyl_radius * 1.6 + 15.0
            {
                outer_radius = fr;
            }
        }
    }

    // 축 방향 투영 범위 [t_min, t_max] 산출:
    // 1) 이 원통 축에 수직이고 중심이 축 위에 있는 평면 끝단 면 + 원통 표면에 접하는 모서리 끝점 수집
    let mut t_min = f64::INFINITY;
    let mut t_max = f64::NEG_INFINITY;
    let r_tol = (outer_radius * 0.15).max(1.5);

    for e in edges {
        for pt in [e.start, e.mid, e.end] {
            let rd = point_to_line_dist(pt, cyl_origin, cyl_axis);
            if (rd - cyl_radius).abs() <= r_tol || (rd - outer_radius).abs() <= r_tol {
                let t = dot3(sub3(pt, cyl_origin), cyl_axis);
                if t < t_min {
                    t_min = t;
                }
                if t > t_max {
                    t_max = t;
                }
            }
        }
    }

    if !t_min.is_finite() || !t_max.is_finite() || (t_max - t_min) < 1.0 {
        for f in faces {
            if f.surface_type == "plane" {
                if let (Some(c), Some(n)) = (f.centroid, f.plane_normal) {
                    if dot3(n, cyl_axis).abs() > 0.98
                        && point_to_line_dist(c, cyl_origin, cyl_axis) <= outer_radius + 2.0
                    {
                        let t = dot3(sub3(c, cyl_origin), cyl_axis);
                        if t < t_min {
                            t_min = t;
                        }
                        if t > t_max {
                            t_max = t;
                        }
                    }
                }
            }
        }
    }

    if !t_min.is_finite() || !t_max.is_finite() || (t_max - t_min) < 1.0 {
        let fallback_c = click_pt.unwrap_or(cyl_origin);
        let tc = dot3(sub3(fallback_c, cyl_origin), cyl_axis);
        t_min = tc - 50.0;
        t_max = tc + 50.0;
    }

    let seg_start = add3(cyl_origin, scale3(cyl_axis, t_min));
    let seg_end = add3(cyl_origin, scale3(cyl_axis, t_max));

    let t_click = click_pt
        .map(|p| dot3(sub3(p, cyl_origin), cyl_axis).clamp(t_min, t_max))
        .unwrap_or((t_min + t_max) * 0.5);
    let click_on_axis = add3(cyl_origin, scale3(cyl_axis, t_click));

    PipePickTarget::PipeCylinder {
        body: body.to_string(),
        axis_dir: cyl_axis,
        detected_diameter_mm: outer_radius * 2.0,
        click_on_axis,
        seg_start,
        seg_end,
    }
}

/// 평면 파이프 끝단(`face`)의 중심과 외향 법선에서 동축 인접 원통 외경(OD)을 감지합니다.
fn detect_diameter_for_planar_end(
    origin: [f64; 3],
    normal: [f64; 3],
    faces: &[ModelFaceInfo],
    edges: &[ModelEdgeInfo],
) -> Option<f64> {
    // 1) 법선과 평행하고 중심축이 origin을 지나는 원통 면 중 최대 외경 탐색
    let mut best_od: Option<f64> = None;
    for f in faces {
        if f.surface_type != "cylinder" {
            continue;
        }
        if let (Some(fo), Some(fax), Some(fr)) = (f.cyl_origin, f.cyl_axis, f.cyl_radius) {
            if dot3(fax, normal).abs() > 0.99 && point_to_line_dist(origin, fo, fax) < 1.0 {
                let d = fr * 2.0;
                if best_od.map(|b| d > b).unwrap_or(true) {
                    best_od = Some(d);
                }
            }
        }
    }
    if best_od.is_some() {
        return best_od;
    }

    // 2) 이 평면 위에 놓인 원형 모서리 중 최대 직경 탐색
    let mut best_circ: Option<f64> = None;
    for e in edges {
        if !is_circular_edge_geom(e.start, e.mid, e.end, e.length) {
            continue;
        }
        let d_start = dot3(sub3(e.start, origin), normal).abs();
        let d_mid = dot3(sub3(e.mid, origin), normal).abs();
        if d_start <= 0.2 && d_mid <= 0.2 {
            let diam = e.length / std::f64::consts::PI;
            if best_circ.map(|b| diam > b).unwrap_or(true) {
                best_circ = Some(diam);
            }
        }
    }
    best_circ
}

/// 연결된 3D 바디 모서리 집합을 꼭짓점 연속성(`tol = 0.15mm`) 기준으로 자동 정렬하고,
/// 각 모서리의 진행 방향 반전 여부(`reversed_in_chain`)를 계산합니다.
pub fn order_and_orient_body_edges(edges: Vec<ResolvedBodyEdge>) -> Vec<ResolvedBodyEdge> {
    if edges.len() <= 1 {
        return edges;
    }
    if edges.iter().any(|e| e.start.is_none() || e.end.is_none()) {
        return edges;
    }
    const TOL: f64 = 0.15;

    let n = edges.len();
    let mut start_candidates: Vec<usize> = Vec::new();
    for i in 0..n {
        let (si, ei) = (edges[i].start.unwrap(), edges[i].end.unwrap());
        let mut s_conn = false;
        let mut e_conn = false;
        for (j, ej_edge) in edges.iter().enumerate() {
            if i == j {
                continue;
            }
            let (sj, ej) = (ej_edge.start.unwrap(), ej_edge.end.unwrap());
            if dist3(si, sj) <= TOL || dist3(si, ej) <= TOL {
                s_conn = true;
            }
            if dist3(ei, sj) <= TOL || dist3(ei, ej) <= TOL {
                e_conn = true;
            }
        }
        if s_conn ^ e_conn {
            start_candidates.push(i);
        }
    }

    let first_idx = if start_candidates.contains(&0) {
        0
    } else if let Some(&cand) = start_candidates.first() {
        cand
    } else {
        0
    };

    let mut used = vec![false; n];
    let mut chain: Vec<ResolvedBodyEdge> = Vec::with_capacity(n);

    let mut first = edges[first_idx].clone();
    let (fs, fe) = (first.start.unwrap(), first.end.unwrap());
    let mut fs_touches = false;
    let mut fe_touches = false;
    for (j, ej_edge) in edges.iter().enumerate() {
        if j == first_idx {
            continue;
        }
        let (sj, ej) = (ej_edge.start.unwrap(), ej_edge.end.unwrap());
        if dist3(fs, sj) <= TOL || dist3(fs, ej) <= TOL {
            fs_touches = true;
        }
        if dist3(fe, sj) <= TOL || dist3(fe, ej) <= TOL {
            fe_touches = true;
        }
    }
    first.reversed_in_chain = fs_touches && !fe_touches;
    let mut tail_pt = if first.reversed_in_chain { fs } else { fe };
    used[first_idx] = true;
    chain.push(first);

    while chain.len() < n {
        let mut found: Option<(usize, bool, [f64; 3])> = None;
        for (j, cand) in edges.iter().enumerate() {
            if used[j] {
                continue;
            }
            let (sj, ej) = (cand.start.unwrap(), cand.end.unwrap());
            if dist3(tail_pt, sj) <= TOL {
                found = Some((j, false, ej));
                break;
            } else if dist3(tail_pt, ej) <= TOL {
                found = Some((j, true, sj));
                break;
            }
        }
        if let Some((idx, rev, next_tail)) = found {
            let mut e = edges[idx].clone();
            e.reversed_in_chain = rev;
            used[idx] = true;
            tail_pt = next_tail;
            chain.push(e);
        } else {
            for (j, cand) in edges.iter().enumerate() {
                if !used[j] {
                    used[j] = true;
                    chain.push(cand.clone());
                }
            }
            break;
        }
    }

    chain
}

/// 스케치 선분 선택 및 3D 바디 모서리 선택을 모두 지원하는 배관 경로 파서 (`route-pipe`)
pub fn resolve_path_selection(
    sel: &[Value],
    field: &str,
) -> Result<ResolvedPath, PluginError> {
    let mut sketch_val: Option<Value> = None;
    let mut curves: Vec<String> = Vec::new();
    let mut edge_body: Option<String> = None;
    let mut raw_edges: Vec<(Option<usize>, Option<[f64; 3]>)> = Vec::new();

    for item in sel {
        let Some(obj) = item.as_object() else {
            continue;
        };

        let kind = obj
            .get("type")
            .or_else(|| obj.get("kind"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let has_sketch = obj.contains_key("sketch");
        if has_sketch || kind == "external_sketch_curve" || kind == "sketch_curve" {
            let sk = obj.get("sketch").cloned();
            let cv = obj
                .get("curve")
                .or_else(|| obj.get("id"))
                .or_else(|| obj.get("entity"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            if let (Some(s), Some(c)) = (sk, cv) {
                if sketch_val.is_none() {
                    sketch_val = Some(s);
                }
                curves.push(c);
                continue;
            }
        }

        let body_opt = obj
            .get("body")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let edge_pt = obj
            .get("point")
            .or_else(|| obj.get("edge"))
            .or_else(|| obj.get("at"))
            .and_then(parse_vec3);
        let edge_idx = obj
            .get("index")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize);

        if kind == "edge"
            || (kind != "face" && body_opt.is_some() && (edge_pt.is_some() || edge_idx.is_some()))
        {
            let b = body_opt.ok_or_else(|| {
                invalid_path_input(
                    field,
                    tr_path!(
                        "선택한 3D 모서리에서 소속 바디 이름을 찾을 수 없습니다.",
                        "Could not find body name for the selected 3D edge."
                    ),
                )
            })?;
            if let Some(ref existing) = edge_body {
                if existing != &b {
                    return Err(invalid_path_input(
                        field,
                        tr_path!(
                            format!("서로 다른 바디({existing}, {b})의 모서리를 함께 선택할 수 없습니다. 동일 바디의 모서리만 선택해 주세요."),
                            format!("Cannot mix edges from different bodies ({existing}, {b}). Please select edges from a single body.")
                        ),
                    ));
                }
            } else {
                edge_body = Some(b);
            }
            raw_edges.push((edge_idx, edge_pt));
        }
    }

    if !curves.is_empty() && !raw_edges.is_empty() {
        return Err(invalid_path_input(
            field,
            tr_path!(
                "스케치 선분과 3D 바디 모서리를 섞어서 선택할 수 없습니다. 한 종류의 경로만 선택해 주세요.",
                "Cannot mix sketch curves and 3D body edges in one path. Please pick either sketch curves or body edges."
            ),
        ));
    }

    if let (Some(sketch), false) = (sketch_val, curves.is_empty()) {
        return Ok(ResolvedPath::Sketch { sketch, curves });
    }

    if let (Some(body), false) = (edge_body, raw_edges.is_empty()) {
        let model_edges = query_model_edges(&body);
        let mut resolved: Vec<ResolvedBodyEdge> = Vec::with_capacity(raw_edges.len());

        for (idx_opt, pt_opt) in raw_edges {
            if let Some(me) = match_model_edge(idx_opt, pt_opt, &model_edges) {
                resolved.push(ResolvedBodyEdge {
                    index: Some(me.index),
                    point: me.mid,
                    start: Some(me.start),
                    end: Some(me.end),
                    reversed_in_chain: false,
                });
            } else if let Some(pt) = pt_opt {
                resolved.push(ResolvedBodyEdge {
                    index: idx_opt,
                    point: pt,
                    start: None,
                    end: None,
                    reversed_in_chain: false,
                });
            }
        }

        if resolved.is_empty() {
            return Err(invalid_path_input(
                field,
                tr_path!(
                    format!("바디 `{body}`에서 선택한 모서리 좌표를 확인할 수 없습니다."),
                    format!("Could not resolve selected edge coordinates on body `{body}`.")
                ),
            ));
        }

        let ordered = order_and_orient_body_edges(resolved);
        return Ok(ResolvedPath::Edges {
            body,
            edges: ordered,
        });
    }

    Err(invalid_path_input(
        field,
        tr_path!(
            "선택한 항목에서 스케치 선분 또는 3D 바디 모서리를 찾을 수 없습니다. 스케치 선분(Line/Arc)이나 3D 바디 모서리를 선택해 주세요.",
            "Could not find a sketch curve or 3D body edge in selection. Please select sketch curves or 3D body edges."
        ),
    ))
}

/// 원형 닫힌 모서리(기존 배관 끝단 림)의 중심점·외향 법선·직경을 `model.faces`와 교차 검증해 반환합니다.
fn resolve_circular_edge_from_cache(
    body: &str,
    edge: &ModelEdgeInfo,
    faces: &[ModelFaceInfo],
) -> Option<([f64; 3], [f64; 3], f64)> {
    if !is_circular_edge_geom(edge.start, edge.mid, edge.end, edge.length) {
        return None;
    }
    let center = [
        (edge.start[0] + edge.mid[0]) * 0.5,
        (edge.start[1] + edge.mid[1]) * 0.5,
        (edge.start[2] + edge.mid[2]) * 0.5,
    ];
    let diam = edge.length / std::f64::consts::PI;
    let radius = diam * 0.5;

    // 1순위: 원형 모서리(start, mid)를 포함하는 평면 끝단 면(plane_normal) 탐색
    let mut best_plane: Option<(f64, [f64; 3])> = None;
    for f in faces {
        if f.surface_type != "plane" {
            continue;
        }
        let (Some(n), Some(centroid)) = (f.plane_normal, f.centroid) else {
            continue;
        };
        let d_start = dot3(sub3(edge.start, centroid), n).abs();
        let d_mid = dot3(sub3(edge.mid, centroid), n).abs();
        let c_dist = dist3(center, centroid);
        if d_start <= 0.15 && d_mid <= 0.15 && c_dist <= radius * 1.5 + 3.0 {
            let score = d_start + d_mid + c_dist * 0.01;
            if best_plane.map(|(s, _)| score < s).unwrap_or(true) {
                best_plane = Some((score, n));
            }
        }
    }

    if let Some((_, normal)) = best_plane {
        // 만약 사용자가 파이프 내경(ID) 원형 모서리를 눌렀다면 동일 끝단의 외경(OD)도 함께 확인
        let mut best_diam = diam;
        for f in faces {
            if f.surface_type == "cylinder" {
                if let (Some(fo), Some(fax), Some(fr)) = (f.cyl_origin, f.cyl_axis, f.cyl_radius) {
                    if dot3(fax, normal).abs() > 0.99
                        && point_to_line_dist(center, fo, fax) < 1.0
                        && fr * 2.0 > best_diam
                        && fr * 2.0 <= diam * 1.5 + 15.0
                    {
                        best_diam = fr * 2.0;
                    }
                }
            }
        }
        log::log(
            Level::Info,
            &tr_path!(
                format!("원형 배관 끝단 모서리 감지: {body} (Ø{best_diam:.1}mm, 중심=({:.1},{:.1},{:.1}), 외향법선=({:.2},{:.2},{:.2}))", center[0], center[1], center[2], normal[0], normal[1], normal[2]),
                format!("Detected circular pipe rim edge: {body} (Ø{best_diam:.1}mm, center=({:.1},{:.1},{:.1}), normal=({:.2},{:.2},{:.2}))", center[0], center[1], center[2], normal[0], normal[1], normal[2])
            ),
        );
        return Some((center, normal, best_diam));
    }

    // 2순위: 인접 원통 면(cylinder)의 축 방향을 중심→끝단 외향으로 정렬
    for f in faces {
        if f.surface_type != "cylinder" {
            continue;
        }
        let (Some(axis), Some(cyl_r), Some(centroid)) = (f.cyl_axis, f.cyl_radius, f.centroid)
        else {
            continue;
        };
        if (cyl_r - radius).abs() > 0.35 {
            continue;
        }
        let out_vec = sub3(center, centroid);
        let normal = if dot3(out_vec, axis) < 0.0 {
            [-axis[0], -axis[1], -axis[2]]
        } else {
            axis
        };
        return Some((center, normal, diam));
    }

    None
}

/// 파이프 끝단 평면(`face`), 원통 외벽(`face`), 원형 모서리(`edge`), 파이프 심 모서리(`edge`),
/// 일반 스케치 선분 및 3D 모서리를 모두 통합 해석합니다 (`attach-flange` / `insert-valve` / `extend-pipe`).
pub fn resolve_pipe_targets(
    sel: &[Value],
    field: &str,
) -> Result<Vec<PipePickTarget>, PluginError> {
    let mut face_cache: HashMap<String, Vec<ModelFaceInfo>> = HashMap::new();
    let mut edge_cache: HashMap<String, Vec<ModelEdgeInfo>> = HashMap::new();

    let mut targets: Vec<PipePickTarget> = Vec::new();
    let mut fallback_items: Vec<Value> = Vec::new();

    for item in sel {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let kind = obj
            .get("type")
            .or_else(|| obj.get("kind"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // 1) 면 선택 (`face`): 파이프 끝단 도넛 평면 또는 파이프 원통 외벽/내벽
        if kind == "face" || obj.contains_key("face") {
            let Some(body) = obj.get("body").and_then(|v| v.as_str()) else {
                continue;
            };
            let f_idx = obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize);
            let f_pt = obj
                .get("point")
                .or_else(|| obj.get("face"))
                .or_else(|| obj.get("at"))
                .and_then(parse_vec3);

            let faces = face_cache
                .entry(body.to_string())
                .or_insert_with(|| query_model_faces(body))
                .clone();
            let edges = edge_cache
                .entry(body.to_string())
                .or_insert_with(|| query_model_edges(body))
                .clone();

            if let Some(matched) = match_model_face(f_idx, f_pt, &faces) {
                if matched.surface_type == "plane" {
                    if let (Some(origin), Some(normal)) = (matched.centroid, matched.plane_normal) {
                        let od = detect_diameter_for_planar_end(origin, normal, &faces, &edges);
                        log::log(
                            Level::Info,
                            &tr_path!(
                                format!("파이프 끝단 평면 감지: {body} (중심=({:.1},{:.1},{:.1}), 외향법선=({:.2},{:.2},{:.2}), 감지OD={:?})", origin[0], origin[1], origin[2], normal[0], normal[1], normal[2], od),
                                format!("Detected planar pipe end face: {body} (center=({:.1},{:.1},{:.1}), normal=({:.2},{:.2},{:.2}), detected_od={:?})", origin[0], origin[1], origin[2], normal[0], normal[1], normal[2], od)
                            ),
                        );
                        targets.push(PipePickTarget::PipeEnd {
                            body: body.to_string(),
                            origin,
                            outward_normal: normal,
                            detected_diameter_mm: od,
                            face_point: matched.point,
                        });
                        continue;
                    }
                } else if matched.surface_type == "cylinder" {
                    if let (Some(co), Some(cax), Some(cr)) =
                        (matched.cyl_origin, matched.cyl_axis, matched.cyl_radius)
                    {
                        let cyl_target =
                            resolve_cylinder_segment(body, co, cax, cr, f_pt, &faces, &edges);
                        if let PipePickTarget::PipeCylinder {
                            detected_diameter_mm,
                            click_on_axis,
                            ..
                        } = &cyl_target
                        {
                            log::log(
                                Level::Info,
                                &tr_path!(
                                    format!("기존 파이프 원통면 감지: {body} (OD={detected_diameter_mm:.1}mm, 중심축=({:.2},{:.2},{:.2}), 클릭축점=({:.1},{:.1},{:.1}))", cax[0], cax[1], cax[2], click_on_axis[0], click_on_axis[1], click_on_axis[2]),
                                    format!("Detected existing pipe cylinder face: {body} (OD={detected_diameter_mm:.1}mm, axis=({:.2},{:.2},{:.2}), click_axis=({:.1},{:.1},{:.1}))", cax[0], cax[1], cax[2], click_on_axis[0], click_on_axis[1], click_on_axis[2])
                                ),
                            );
                        }
                        targets.push(cyl_target);
                        continue;
                    }
                }
            }
            continue;
        }

        // 2) 모서리 선택 (`edge`): 원형 림 다중 선택 또는 파이프 원통 심(seam) 모서리 자동 중심선 스냅
        let body_opt = obj.get("body").and_then(|v| v.as_str());
        let has_sketch = obj.contains_key("sketch")
            || kind == "external_sketch_curve"
            || kind == "sketch_curve";
        if !has_sketch && (kind == "edge" || body_opt.is_some()) {
            if let Some(body) = body_opt {
                let e_idx = obj
                    .get("index")
                    .and_then(|v| v.as_u64())
                    .map(|n| n as usize);
                let e_pt = obj
                    .get("point")
                    .or_else(|| obj.get("edge"))
                    .or_else(|| obj.get("at"))
                    .and_then(parse_vec3);

                let edges = edge_cache
                    .entry(body.to_string())
                    .or_insert_with(|| query_model_edges(body))
                    .clone();
                let faces = face_cache
                    .entry(body.to_string())
                    .or_insert_with(|| query_model_faces(body))
                    .clone();

                if let Some(me) = match_model_edge(e_idx, e_pt, &edges) {
                    // 2-A) 원형 끝단 모서리 (다중 선택 가능!)
                    if let Some((origin, normal, diam)) =
                        resolve_circular_edge_from_cache(body, me, &faces)
                    {
                        let end_fp = faces
                            .iter()
                            .filter(|f| f.surface_type == "plane")
                            .filter_map(|f| {
                                let c = f.centroid?;
                                let pt = f.point?;
                                let n = f.plane_normal?;
                                if dist3(c, origin) <= 5.0 && dot3(n, normal).abs() > 0.9 {
                                    Some(pt)
                                } else {
                                    None
                                }
                            })
                            .next();
                        targets.push(PipePickTarget::PipeEnd {
                            body: body.to_string(),
                            origin,
                            outward_normal: normal,
                            detected_diameter_mm: Some(diam),
                            face_point: end_fp,
                        });
                        continue;
                    }

                    // 2-B) 기존 파이프 외벽의 직선 심(seam) 모서리인지 확인 → 중심선으로 자동 스냅!
                    if let Some(edge_dir) = norm3(sub3(me.end, me.start)) {
                        let mut matched_cyl: Option<( [f64; 3], [f64; 3], f64 )> = None;
                        for f in &faces {
                            if f.surface_type != "cylinder" {
                                continue;
                            }
                            if let (Some(co), Some(cax), Some(cr)) =
                                (f.cyl_origin, f.cyl_axis, f.cyl_radius)
                            {
                                let parallel = dot3(cax, edge_dir).abs() > 0.995;
                                let on_wall = (point_to_line_dist(me.mid, co, cax) - cr).abs()
                                    <= 0.35
                                    && (point_to_line_dist(me.start, co, cax) - cr).abs() <= 0.35;
                                if parallel && on_wall {
                                    matched_cyl = Some((co, cax, cr));
                                    break;
                                }
                            }
                        }
                        if let Some((co, cax, cr)) = matched_cyl {
                            log::log(
                                Level::Info,
                                &tr_path!(
                                    format!("파이프 외벽 심 모서리 감지 → 중심축으로 자동 정렬: {body} (OD={:.1}mm)", cr * 2.0),
                                    format!("Detected pipe seam edge → snapped to pipe centerline: {body} (OD={:.1}mm)", cr * 2.0)
                                ),
                            );
                            targets.push(resolve_cylinder_segment(
                                body,
                                co,
                                cax,
                                cr,
                                e_pt.or(Some(me.mid)),
                                &faces,
                                &edges,
                            ));
                            continue;
                        }
                    }
                }
            }
        }

        // 3) 그 외 일반 스케치 선분 / 비원형 3D 바디 모서리(박스 모서리 등)
        fallback_items.push(item.clone());
    }

    if !fallback_items.is_empty() {
        let resolved_path = resolve_path_selection(&fallback_items, field)?;
        targets.push(PipePickTarget::Path(resolved_path));
    }

    if targets.is_empty() {
        return Err(invalid_path_input(
            field,
            tr_path!(
                "선택한 항목에서 파이프 끝단 면, 파이프 원통면, 3D 모서리 또는 스케치 선분을 인식할 수 없습니다.",
                "Could not recognize a pipe end face, pipe cylinder face, 3D edge, or sketch curve in selection."
            ),
        ));
    }

    Ok(targets)
}

/// 형강 경로 배치용 직선 세그먼트 추출 (`sketch.inspect` + `model.edges`, 다중 바디/선분 일괄 지원)
pub fn resolve_straight_segments(
    sel: &[Value],
    field: &str,
) -> Result<Vec<StraightSegment>, PluginError> {
    let mut edge_cache: HashMap<String, Vec<ModelEdgeInfo>> = HashMap::new();
    let mut sketch_cache: HashMap<String, Value> = HashMap::new();
    let mut segments: Vec<StraightSegment> = Vec::new();

    for (idx, item) in sel.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let kind = obj
            .get("type")
            .or_else(|| obj.get("kind"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // 1) 스케치 직선: `sketch.inspect`로 양 끝점의 실제 3D 월드 좌표(`world`) 추출
        if obj.contains_key("sketch")
            || kind == "external_sketch_curve"
            || kind == "sketch_curve"
        {
            let Some(sk_val) = obj.get("sketch") else {
                continue;
            };
            let Some(curve_id) = obj
                .get("curve")
                .or_else(|| obj.get("id"))
                .or_else(|| obj.get("entity"))
                .and_then(|v| v.as_str())
            else {
                continue;
            };
            let sk_key = sk_val.to_string();
            let sk_info = sketch_cache
                .entry(sk_key)
                .or_insert_with(|| {
                    run_cmd("sketch.inspect", json!({ "sketch": sk_val })).unwrap_or(Value::Null)
                })
                .clone();

            let Some(curves) = sk_info.get("curves").and_then(|v| v.as_array()) else {
                continue;
            };
            let Some(points) = sk_info.get("points").and_then(|v| v.as_array()) else {
                continue;
            };
            let find_world = |pid: &str| -> Option<[f64; 3]> {
                points.iter().find_map(|p| {
                    if p.get("id").and_then(|v| v.as_str()) == Some(pid) {
                        p.get("world").and_then(parse_vec3)
                    } else {
                        None
                    }
                })
            };

            if let Some(c) = curves
                .iter()
                .find(|c| c.get("id").and_then(|v| v.as_str()) == Some(curve_id))
            {
                let ctype = c.get("type").and_then(|v| v.as_str()).unwrap_or("line");
                if ctype != "line" {
                    return Err(invalid_path_input(
                        field,
                        tr_path!(
                            format!("형강은 직선 경로만 지원합니다(선택한 스케치 선분 `{curve_id}` 유형: {ctype})."),
                            format!("Steel sections require straight paths (selected curve `{curve_id}` is `{ctype}`).")
                        ),
                    ));
                }
                let start_pid = c.get("start").and_then(|v| v.as_str());
                let end_pid = c.get("end").and_then(|v| v.as_str());
                if let (Some(sp), Some(ep)) = (
                    start_pid.and_then(find_world),
                    end_pid.and_then(find_world),
                ) {
                    let len = dist3(sp, ep);
                    if let Some(axis) = norm3(sub3(ep, sp)) {
                        if len > 0.5 {
                            segments.push(StraightSegment {
                                start: sp,
                                length: len,
                                axis,
                                tag: format!("Seg{}", idx + 1),
                            });
                        }
                    }
                }
            }
            continue;
        }

        // 2) 3D 바디 직선 모서리 (`model.edges`)
        if let Some(body) = obj.get("body").and_then(|v| v.as_str()) {
            let e_idx = obj
                .get("index")
                .and_then(|v| v.as_u64())
                .map(|n| n as usize);
            let e_pt = obj
                .get("point")
                .or_else(|| obj.get("edge"))
                .or_else(|| obj.get("at"))
                .and_then(parse_vec3);

            let edges = edge_cache
                .entry(body.to_string())
                .or_insert_with(|| query_model_edges(body))
                .clone();

            if let Some(me) = match_model_edge(e_idx, e_pt, &edges) {
                let chord = dist3(me.start, me.end);
                if chord < 0.5 || (me.length - chord).abs() > (me.length * 0.02).max(0.5) {
                    return Err(invalid_path_input(
                        field,
                        tr_path!(
                            "형강 경로 배치는 직선 모서리만 지원합니다. 곡선·원형 모서리 대신 직선 모서리를 선택해 주세요.",
                            "Steel path placement requires straight edges. Please select straight edges rather than curved/circular edges."
                        ),
                    ));
                }
                if let Some(axis) = norm3(sub3(me.end, me.start)) {
                    segments.push(StraightSegment {
                        start: me.start,
                        length: chord,
                        axis,
                        tag: format!("{body}#{}", idx + 1),
                    });
                }
            }
        }
    }

    if segments.is_empty() {
        return Err(invalid_path_input(
            field,
            tr_path!(
                "선택한 항목에서 직선 스케치 선분 또는 3D 직선 모서리를 찾을 수 없습니다.",
                "Could not find any straight sketch lines or 3D edges in selection."
            ),
        ));
    }

    Ok(segments)
}

impl ResolvedPath {
    pub fn mode_tag(&self) -> &'static str {
        match self {
            Self::Sketch { .. } => "sketch_path",
            Self::Edges { .. } => "edge_path",
        }
    }

    pub fn short_ref_tag(&self) -> String {
        match self {
            Self::Sketch { sketch, .. } => format!("[Sketch {sketch}]"),
            Self::Edges { body, .. } => format!("[Edge {body}]"),
        }
    }

    /// 경로 시작점 앵커와 경로 내부(+방향) 부호(`inward_sign`) 반환
    pub fn start_anchor(&self) -> (PathAnchor, f64) {
        match self {
            Self::Sketch { sketch, curves } => (
                PathAnchor::SketchCurve {
                    sketch: sketch.clone(),
                    curve: curves[0].clone(),
                    t: 0.0,
                },
                1.0,
            ),
            Self::Edges { body, edges } => {
                let first = &edges[0];
                if first.reversed_in_chain {
                    (
                        PathAnchor::BodyEdge {
                            body: body.clone(),
                            edge_point: first.point,
                            t: 1.0,
                        },
                        -1.0,
                    )
                } else {
                    (
                        PathAnchor::BodyEdge {
                            body: body.clone(),
                            edge_point: first.point,
                            t: 0.0,
                        },
                        1.0,
                    )
                }
            }
        }
    }

    /// 경로 끝점 앵커와 경로 내부(안쪽) 부호(`inward_sign`) 반환
    pub fn end_anchor(&self) -> (PathAnchor, f64) {
        match self {
            Self::Sketch { sketch, curves } => (
                PathAnchor::SketchCurve {
                    sketch: sketch.clone(),
                    curve: curves[curves.len() - 1].clone(),
                    t: 1.0,
                },
                -1.0,
            ),
            Self::Edges { body, edges } => {
                let last = &edges[edges.len() - 1];
                if last.reversed_in_chain {
                    (
                        PathAnchor::BodyEdge {
                            body: body.clone(),
                            edge_point: last.point,
                            t: 0.0,
                        },
                        1.0,
                    )
                } else {
                    (
                        PathAnchor::BodyEdge {
                            body: body.clone(),
                            edge_point: last.point,
                            t: 1.0,
                        },
                        -1.0,
                    )
                }
            }
        }
    }

    /// 경로 중간점 앵커와 경로 정방향 부호 반환
    pub fn mid_anchor(&self) -> (PathAnchor, f64) {
        match self {
            Self::Sketch { sketch, curves } => (
                PathAnchor::SketchCurve {
                    sketch: sketch.clone(),
                    curve: curves[curves.len() / 2].clone(),
                    t: 0.5,
                },
                1.0,
            ),
            Self::Edges { body, edges } => {
                let mid = &edges[edges.len() / 2];
                let dir = if mid.reversed_in_chain { -1.0 } else { 1.0 };
                (
                    PathAnchor::BodyEdge {
                        body: body.clone(),
                        edge_point: mid.point,
                        t: 0.5,
                    },
                    dir,
                )
            }
        }
    }

    /// 첫 세그먼트 기준 사용자 비율 `t` (`0.0..=1.0`) 앵커와 정방향 부호 반환
    pub fn custom_anchor(&self, t_ratio: f64) -> (PathAnchor, f64) {
        let t = t_ratio.clamp(0.0, 1.0);
        match self {
            Self::Sketch { sketch, curves } => (
                PathAnchor::SketchCurve {
                    sketch: sketch.clone(),
                    curve: curves[0].clone(),
                    t,
                },
                1.0,
            ),
            Self::Edges { body, edges } => {
                let first = &edges[0];
                let (actual_t, dir) = if first.reversed_in_chain {
                    (1.0 - t, -1.0)
                } else {
                    (t, 1.0)
                };
                (
                    PathAnchor::BodyEdge {
                        body: body.clone(),
                        edge_point: first.point,
                        t: actual_t,
                    },
                    dir,
                )
            }
        }
    }

    /// `solid.pipe` 호출용 JSON 파라미터 생성 (`Sketch` → `path_sketch`+`path`, `Edges` → `path_body`+`path_edges`)
    pub fn solid_pipe_args(
        &self,
        diameter: f64,
        operation: &str,
        targets: Option<&[&str]>,
        name: &str,
        body_name: Option<&str>,
    ) -> Value {
        let mut obj = match self {
            Self::Sketch { sketch, curves } => json!({
                "path_sketch": sketch,
                "path": curves,
                "diameter": diameter,
                "operation": operation,
                "name": name
            }),
            Self::Edges { body, edges } => {
                let pts: Vec<Value> = edges
                    .iter()
                    .map(|e| json!([e.point[0], e.point[1], e.point[2]]))
                    .collect();
                json!({
                    "path_body": body,
                    "path_edges": pts,
                    "diameter": diameter,
                    "operation": operation,
                    "name": name
                })
            }
        };
        if let Some(map) = obj.as_object_mut() {
            if let Some(tgts) = targets {
                map.insert("targets".into(), json!(tgts));
            }
            if let Some(bn) = body_name {
                map.insert("body_name".into(), json!(bn));
            }
        }
        obj
    }

    pub fn summary_json(&self) -> Value {
        match self {
            Self::Sketch { sketch, curves } => json!({
                "kind": "sketch",
                "sketch": sketch,
                "curves": curves
            }),
            Self::Edges { body, edges } => json!({
                "kind": "edge",
                "body": body,
                "edge_count": edges.len(),
                "edge_indices": edges.iter().filter_map(|e| e.index).collect::<Vec<_>>(),
                "edge_points": edges.iter().map(|e| e.point).collect::<Vec<_>>()
            }),
        }
    }
}

/// 3D 가이드 바디 모서리 체인을 평면 면(`exact_face`)별로 묶어 생성한 연동 스케치 구간 정보
#[derive(Debug, Clone)]
pub struct AssociativeFaceRun {
    pub sketch_name: String,
    pub curves: Vec<String>,
}

/// 3D 가이드 바디 모서리 체인의 3축 연동(Associative) 스케치 경로 묶음
#[derive(Debug, Clone)]
pub struct AssociativeEdgePlan {
    pub runs: Vec<AssociativeFaceRun>,
    pub all_sketches: Vec<String>,
    pub total_elbows: usize,
}

fn edge_lies_on_planar_face(edge: &ResolvedBodyEdge, face: &ModelFaceInfo) -> bool {
    let (Some(fp), Some(fnorm), Some(es), Some(ee)) =
        (face.point, face.plane_normal, edge.start, edge.end)
    else {
        return false;
    };
    let tol = 0.5_f64;
    dot3(sub3(es, fp), fnorm).abs() <= tol
        && dot3(sub3(ee, fp), fnorm).abs() <= tol
        && dot3(sub3(edge.point, fp), fnorm).abs() <= tol
}

fn oriented_edge_endpoints(edge: &ResolvedBodyEdge) -> Option<([f64; 3], [f64; 3])> {
    let (s, e) = (edge.start?, edge.end?);
    if edge.reversed_in_chain {
        Some((e, s))
    } else {
        Some((s, e))
    }
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

struct MatchedLinkedCurve {
    id: String,
    is_line: bool,
    uv_start: [f64; 2],
    uv_end: [f64; 2],
}

fn match_edges_to_projected_sketch(
    sk_info: &Value,
    run_edges: &[ResolvedBodyEdge],
) -> Option<Vec<MatchedLinkedCurve>> {
    let pl = sk_info.get("plane")?;
    let origin = parse_vec3(pl.get("origin")?)?;
    let x_dir = parse_vec3(pl.get("x_dir").or_else(|| pl.get("u_axis"))?)?;
    let y_dir = parse_vec3(pl.get("y_dir").or_else(|| pl.get("v_axis"))?)?;
    let curves = sk_info.get("curves")?.as_array()?;

    let to3d = |uv: [f64; 2]| -> [f64; 3] {
        add3(origin, add3(scale3(x_dir, uv[0]), scale3(y_dir, uv[1])))
    };

    let mut matched: Vec<MatchedLinkedCurve> = Vec::with_capacity(run_edges.len());
    let mut used_ids: HashSet<String> = HashSet::new();

    for edge in run_edges {
        let (es, ee) = oriented_edge_endpoints(edge)?;
        let mut best: Option<(f64, MatchedLinkedCurve)> = None;
        for c in curves {
            let Some(cid) = c.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            if used_ids.contains(cid) {
                continue;
            }
            let ctype = c.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let Some(s_uv) = c.get("start_at").and_then(parse_vec2) else {
                continue;
            };
            let Some(e_uv) = c.get("end_at").and_then(parse_vec2) else {
                continue;
            };
            let cs = to3d(s_uv);
            let ce = to3d(e_uv);
            let d_fwd = dist3(cs, es) + dist3(ce, ee);
            let d_rev = dist3(cs, ee) + dist3(ce, es);
            let (err, uv_start, uv_end) = if d_fwd <= d_rev {
                (d_fwd, s_uv, e_uv)
            } else {
                (d_rev, e_uv, s_uv)
            };
            if err <= 1.5 && best.as_ref().map(|(be, _)| err < *be).unwrap_or(true) {
                best = Some((
                    err,
                    MatchedLinkedCurve {
                        id: cid.to_string(),
                        is_line: ctype == "line",
                        uv_start,
                        uv_end,
                    },
                ));
            }
        }
        let (_, m) = best?;
        used_ids.insert(m.id.clone());
        matched.push(m);
    }
    Some(matched)
}

fn extract_fillet_arc_id_local(res: &Value) -> Option<String> {
    if let Some(id) = res
        .get("arc")
        .or_else(|| res.get("curve"))
        .or_else(|| res.get("id"))
        .and_then(|v| v.as_str())
    {
        return Some(id.to_string());
    }
    if let Some(arr) = res
        .get("created")
        .and_then(|c| c.get("wires"))
        .and_then(|v| v.as_array())
    {
        if let Some(id) = arr.first().and_then(|v| v.as_str()) {
            return Some(id.to_string());
        }
    }
    if let Some(arr) = res
        .get("created")
        .and_then(|c| c.get("curves"))
        .and_then(|v| v.as_array())
    {
        for item in arr {
            if let Some(id) = item.as_str() {
                if id.starts_with('a') || id.starts_with('A') {
                    return Some(id.to_string());
                }
            }
        }
        if let Some(id) = arr.first().and_then(|v| v.as_str()) {
            return Some(id.to_string());
        }
    }
    None
}

/// `sketch.inspect` 결과(`wires` + `points`)에서 3D 좌표 `pt`에 해당하는 링크된 3D 꼭짓점 참조(`w1.start`/`w1.end`/`p2`)를 찾습니다.
pub(crate) fn find_linked_3d_vertex_ref(sk_info: &Value, pt: [f64; 3]) -> Option<String> {
    let mut best: Option<(f64, String)> = None;
    if let Some(wires) = sk_info.get("wires").and_then(|v| v.as_array()) {
        for w in wires {
            if w.get("link").and_then(|v| v.as_str()).is_none() {
                continue;
            }
            let Some(wid) = w.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            if let Some(s) = w.get("start").and_then(parse_vec3) {
                let d = dist3(s, pt);
                if d <= 1.5 && best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                    best = Some((d, format!("{wid}.start")));
                }
            }
            if let Some(e) = w.get("end").and_then(parse_vec3) {
                let d = dist3(e, pt);
                if d <= 1.5 && best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                    best = Some((d, format!("{wid}.end")));
                }
            }
        }
    }
    if let Some(points) = sk_info.get("points").and_then(|v| v.as_array()) {
        for p in points {
            if p.get("link").and_then(|v| v.as_str()).is_none() {
                continue;
            }
            let Some(pid) = p.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            if let Some(w) = p.get("world").and_then(parse_vec3) {
                let d = dist3(w, pt);
                if d <= 1.5 && best.as_ref().map(|(bd, _)| d < *bd).unwrap_or(true) {
                    best = Some((d, pid.to_string()));
                }
            }
        }
    }
    best.map(|(_, r)| r)
}

/// 단일 3D 스케치(`sketch.create3d` + `sketch.include_3d` + `sketch.line3d` + `coincident` + 3D `sketch.fillet`)로
/// 비평면 3D 모서리 체인 전체를 **끊김·노치 0개, 전 코너 3D 엘보우 지원, 3축(X·Y·Z) 완전 연동** 단일 경로로 구성합니다.
fn build_associative_3d_edge_sketch(
    guide_body: &str,
    edges: &[ResolvedBodyEdge],
    prefix: &str,
    corner_radii: &[Option<f64>],
    close_loop: bool,
) -> Option<AssociativeEdgePlan> {
    if edges.is_empty() {
        return None;
    }

    // 1) 모든 모서리가 끝점끼리 연결된 직선 체인인지 검사하고 3D 꼭짓점 폴리라인(pts) 구성
    let mut is_straight_connected = true;
    let mut pts: Vec<[f64; 3]> = Vec::with_capacity(edges.len() + 1);
    for (idx, e) in edges.iter().enumerate() {
        let Some((es, ee)) = oriented_edge_endpoints(e) else {
            is_straight_connected = false;
            break;
        };
        let mid_chord = scale3(add3(es, ee), 0.5);
        if dist3(e.point, mid_chord) > 1.0 {
            is_straight_connected = false;
            break;
        }
        if idx == 0 {
            pts.push(es);
            pts.push(ee);
        } else {
            if dist3(*pts.last().unwrap(), es) > 1.5 {
                is_straight_connected = false;
                break;
            }
            pts.push(ee);
        }
    }
    let is_closed = is_straight_connected
        && close_loop
        && edges.len() >= 3
        && dist3(*pts.first().unwrap(), *pts.last().unwrap()) <= 1.5;
    if is_closed {
        let p0 = pts[0];
        if let Some(last) = pts.last_mut() {
            *last = p0;
        }
    }

    let refs: Vec<Value> = edges
        .iter()
        .map(|e| {
            json!({
                "edge": [e.point[0], e.point[1], e.point[2]],
                "body": guide_body
            })
        })
        .collect();

    let sk_name = unique_root_prefix(&format!("{prefix} Assoc3D"), &[]);
    if run_cmd("sketch.create3d", json!({ "name": sk_name })).is_err() {
        return None;
    }
    let cleanup = |name: &str| {
        let _ = run_cmd("sketch.finish", json!({}));
        let _ = run_cmd("timeline.delete", json!({ "feature": name }));
    };

    if is_straight_connected && pts.len() == edges.len() + 1 {
        // 2-A) 직선 체인: 참조 모서리를 construction 링크로 포함 → 3D line3d 트레이스 + coincident 구속 + 3D sketch.fillet!
        if run_cmd(
            "sketch.include_3d",
            json!({ "refs": refs, "construction": true }),
        )
        .is_err()
        {
            cleanup(&sk_name);
            return None;
        }
        let _ = run_cmd("sketch.finish", json!({}));
        let Ok(sk_info) = run_cmd("sketch.inspect", json!({ "sketch": sk_name })) else {
            let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
            return None;
        };

        let mut linked_refs: Vec<String> = Vec::with_capacity(pts.len());
        for &pt in &pts {
            let Some(lref) = find_linked_3d_vertex_ref(&sk_info, pt) else {
                let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
                return None;
            };
            linked_refs.push(lref);
        }

        if run_cmd("sketch.edit", json!({ "sketch": sk_name })).is_err() {
            let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
            return None;
        }
        let Ok(line_res) = run_cmd("sketch.line3d", json!({ "points": pts })) else {
            cleanup(&sk_name);
            return None;
        };
        let drawn_wires: Vec<String> = line_res
            .get("created")
            .and_then(|c| c.get("wires"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        if drawn_wires.len() != edges.len() {
            cleanup(&sk_name);
            return None;
        }

        // 모든 꼭짓점을 원본 가이드 바디 링크 3D 꼭짓점에 Coincident 구속 → 3축 리사이즈 100% 연동!
        let _ = run_cmd(
            "sketch.constraint.coincident",
            json!({ "a": format!("{}.start", drawn_wires[0]), "b": linked_refs[0] }),
        );
        let end_count = if is_closed {
            drawn_wires.len().saturating_sub(1)
        } else {
            drawn_wires.len()
        };
        for k in 0..end_count {
            let _ = run_cmd(
                "sketch.constraint.coincident",
                json!({ "a": format!("{}.end", drawn_wires[k]), "b": linked_refs[k + 1] }),
            );
        }

        // 모든 코너(비평면 3D 전환 코너 포함!)에 네이티브 3D sketch.fillet 적용!
        let n_seg = drawn_wires.len();
        let n_cor = if is_closed {
            n_seg
        } else {
            n_seg.saturating_sub(1)
        };
        let seg_lens: Vec<f64> = (0..n_seg).map(|k| dist3(pts[k], pts[k + 1])).collect();
        let mut fillet_arcs: Vec<Option<String>> = vec![None; n_cor];
        let mut total_elbows = 0usize;

        for (ci, slot) in fillet_arcs.iter_mut().enumerate() {
            if let Some(req_r) = corner_radii.get(ci).copied().flatten() {
                let max_r = (seg_lens[ci].min(seg_lens[(ci + 1) % n_seg]) * 0.45).max(1.0);
                let eff_r = req_r.min(max_r);
                if eff_r < req_r - 0.5 {
                    log::log(
                        Level::Warn,
                        &tr_path!(
                            format!("3D 코너 #{} 인접 모서리 길이 제약으로 엘보우 반경을 {:.1}mm → {:.1}mm로 안전 보정했습니다.", ci + 1, req_r, eff_r),
                            format!("Clamped 3D corner #{} elbow radius {:.1}mm → {:.1}mm to fit adjacent edge lengths.", ci + 1, req_r, eff_r)
                        ),
                    );
                }
                let a = &drawn_wires[ci];
                let b = &drawn_wires[(ci + 1) % n_seg];
                if let Ok(fres) = run_cmd(
                    "sketch.fillet",
                    json!({ "a": a, "b": b, "radius": eff_r }),
                ) {
                    if let Some(aid) = extract_fillet_arc_id_local(&fres) {
                        *slot = Some(aid);
                        total_elbows += 1;
                    }
                }
            }
        }
        let _ = run_cmd("sketch.finish", json!({}));

        let mut final_curves: Vec<String> = Vec::with_capacity(n_seg + total_elbows);
        for (k, wid) in drawn_wires.iter().enumerate() {
            final_curves.push(wid.clone());
            if k < n_cor {
                if let Some(ref aid) = fillet_arcs[k] {
                    final_curves.push(aid.clone());
                }
            }
        }

        return Some(AssociativeEdgePlan {
            runs: vec![AssociativeFaceRun {
                sketch_name: sk_name.clone(),
                curves: final_curves,
            }],
            all_sketches: vec![sk_name],
            total_elbows,
        });
    }

    // 2-B) 곡선 모서리가 포함된 경우: include_3d로 포함된 링크 3D wires + 2D curves를 그대로 연결해 단일 3D 경로로 스윕!
    if run_cmd(
        "sketch.include_3d",
        json!({ "refs": refs, "construction": false }),
    )
    .is_err()
    {
        cleanup(&sk_name);
        return None;
    }
    let _ = run_cmd("sketch.finish", json!({}));
    let Ok(sk_info) = run_cmd("sketch.inspect", json!({ "sketch": sk_name })) else {
        let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
        return None;
    };

    let mut matched_ids: Vec<String> = Vec::with_capacity(edges.len());
    let mut used: HashSet<String> = HashSet::new();
    for e in edges {
        let Some((es, ee)) = oriented_edge_endpoints(e) else {
            let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
            return None;
        };
        let mut best: Option<(f64, String)> = None;
        if let Some(wires) = sk_info.get("wires").and_then(|v| v.as_array()) {
            for w in wires {
                let Some(wid) = w.get("id").and_then(|v| v.as_str()) else {
                    continue;
                };
                if used.contains(wid) {
                    continue;
                }
                if let (Some(ws), Some(we)) = (
                    w.get("start").and_then(parse_vec3),
                    w.get("end").and_then(parse_vec3),
                ) {
                    let err = (dist3(ws, es) + dist3(we, ee)).min(dist3(ws, ee) + dist3(we, es));
                    if err <= 2.0 && best.as_ref().map(|(be, _)| err < *be).unwrap_or(true) {
                        best = Some((err, wid.to_string()));
                    }
                }
            }
        }
        if let Some(curves) = sk_info.get("curves").and_then(|v| v.as_array()) {
            let pl = sk_info.get("plane");
            let origin = pl.and_then(|p| p.get("origin")).and_then(parse_vec3).unwrap_or([0.0, 0.0, 0.0]);
            let x_dir = pl.and_then(|p| p.get("x_dir").or_else(|| p.get("u_axis"))).and_then(parse_vec3).unwrap_or([1.0, 0.0, 0.0]);
            let y_dir = pl.and_then(|p| p.get("y_dir").or_else(|| p.get("v_axis"))).and_then(parse_vec3).unwrap_or([0.0, 1.0, 0.0]);
            let to3d = |uv: [f64; 2]| add3(origin, add3(scale3(x_dir, uv[0]), scale3(y_dir, uv[1])));
            for c in curves {
                let Some(cid) = c.get("id").and_then(|v| v.as_str()) else {
                    continue;
                };
                if used.contains(cid) {
                    continue;
                }
                if let (Some(s_uv), Some(e_uv)) = (
                    c.get("start_at").and_then(parse_vec2),
                    c.get("end_at").and_then(parse_vec2),
                ) {
                    let cs = to3d(s_uv);
                    let ce = to3d(e_uv);
                    let err = (dist3(cs, es) + dist3(ce, ee)).min(dist3(cs, ee) + dist3(ce, es));
                    if err <= 2.0 && best.as_ref().map(|(be, _)| err < *be).unwrap_or(true) {
                        best = Some((err, cid.to_string()));
                    }
                }
            }
        }
        let Some((_, id)) = best else {
            let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
            return None;
        };
        used.insert(id.clone());
        matched_ids.push(id);
    }

    Some(AssociativeEdgePlan {
        runs: vec![AssociativeFaceRun {
            sketch_name: sk_name.clone(),
            curves: matched_ids,
        }],
        all_sketches: vec![sk_name],
        total_elbows: 0,
    })
}

/// 3D 가이드 바디의 선택 모서리 체인(`edges`)을 **1차: 단일 3D 연동 스케치(`sketch.create3d` + `sketch.include_3d` +
/// `coincident` + 네이티브 3D `sketch.fillet`)**로 구성해 평면 전환 코너 끊김 없이 모든 3D 코너에 엘보우와
/// 3축(X·Y·Z) 가이드 바디 리사이즈 연동을 동시에 제공합니다.
/// 실패 시에만 2차 평면별 `exact_face` 폴백을 시도합니다.
pub fn build_associative_edge_sketches(
    guide_body: &str,
    edges: &[ResolvedBodyEdge],
    prefix: &str,
    corner_radii: &[Option<f64>],
    close_loop: bool,
) -> Option<AssociativeEdgePlan> {
    if edges.is_empty() {
        return None;
    }
    if let Some(plan_3d) =
        build_associative_3d_edge_sketch(guide_body, edges, prefix, corner_radii, close_loop)
    {
        return Some(plan_3d);
    }
    let all_faces = query_model_faces(guide_body);
    let planar_faces: Vec<&ModelFaceInfo> = all_faces
        .iter()
        .filter(|f| f.surface_type == "plane" && f.point.is_some() && f.plane_normal.is_some())
        .collect();
    if planar_faces.is_empty() {
        return None;
    }

    let cleanup_sketches = |sks: &[String]| {
        for sk in sks {
            let _ = run_cmd("timeline.delete", json!({ "feature": sk }));
        }
    };

    let mut runs: Vec<AssociativeFaceRun> = Vec::new();
    let mut created_sketches: Vec<String> = Vec::new();
    let mut total_elbows = 0usize;
    let mut i = 0usize;
    let mut sketch_counter = 0usize;

    while i < edges.len() {
        // edges[i..]에서 가장 많은 연속 모서리를 덮는 평면 후보 목록을 정렬
        let mut candidates: Vec<(&ModelFaceInfo, usize, f64)> = Vec::new();
        for f in &planar_faces {
            let mut len = 0usize;
            while i + len < edges.len() && edge_lies_on_planar_face(&edges[i + len], f) {
                len += 1;
            }
            if len > 0 {
                let d_cent = f
                    .centroid
                    .map(|c| dist3(edges[i].point, c))
                    .unwrap_or(1e6);
                candidates.push((f, len, d_cent));
            }
        }
        if candidates.is_empty() {
            cleanup_sketches(&created_sketches);
            return None;
        }
        candidates.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        });

        let mut matched_run: Option<(String, Vec<MatchedLinkedCurve>, usize)> = None;
        'cand: for (face, max_len, _) in candidates {
            let fp = face.point?;
            // 길이가 큰 후보부터 1개까지 줄여가며 실제로 해당 면의 투영 경계에 존재하는지 검증
            // (단차 블록처럼 동일 평면 위에 떨어진 두 면이 있을 때 다른 면을 잘못 잡는 문제 방지)
            let mut try_len = max_len;
            while try_len >= 1 {
                sketch_counter += 1;
                let sk_name = format!("{prefix} AssocPathF{sketch_counter}");
                if run_cmd(
                    "sketch.create",
                    json!({
                        "plane": {
                            "face": [fp[0], fp[1], fp[2]],
                            "body": guide_body,
                            "index": face.index
                        },
                        "name": sk_name
                    }),
                )
                .is_err()
                {
                    break;
                }
                let _ = run_cmd("sketch.finish", json!({}));
                let insp = run_cmd("sketch.inspect", json!({ "sketch": sk_name })).ok();
                if let Some(ref sk_info) = insp {
                    if let Some(matched) =
                        match_edges_to_projected_sketch(sk_info, &edges[i..i + try_len])
                    {
                        created_sketches.push(sk_name.clone());
                        matched_run = Some((sk_name, matched, try_len));
                        break 'cand;
                    }
                }
                // 이 후보 면 경계에 포함되지 않은 모서리 → 임시 스케치 즉시 삭제 후 재시도
                let _ = run_cmd("timeline.delete", json!({ "feature": sk_name }));
                if try_len == 1 {
                    break;
                }
                try_len -= 1;
            }
        }

        let Some((sk_name, matched, run_len)) = matched_run else {
            cleanup_sketches(&created_sketches);
            return None;
        };

        // 동일 평면 위 연속 직선(run_len >= 2)이고 자동 엘보우 반경이 지정된 경우:
        // 투영 꼭짓점에 일치(Coincident) + 동일직선(Collinear) 구속한 선분을 그린 뒤 sketch.fillet 적용!
        let mut final_curves: Vec<String> = matched.iter().map(|m| m.id.clone()).collect();
        let mut run_elbows = 0usize;
        let run_is_single_closed = close_loop && i == 0 && run_len == edges.len() && run_len >= 3;
        let internal_corners = if run_is_single_closed {
            run_len
        } else {
            run_len.saturating_sub(1)
        };
        let has_any_elbow = !corner_radii.is_empty()
            && matched.iter().all(|m| m.is_line)
            && run_len >= 2
            && (0..internal_corners).any(|k| corner_radii.get(i + k).and_then(|r| *r).is_some());

        if has_any_elbow {
            let mut connected = true;
            for k in 0..(run_len - 1) {
                if dist2(matched[k].uv_end, matched[k + 1].uv_start) > 1.5 {
                    connected = false;
                    break;
                }
            }
            if run_is_single_closed
                && dist2(matched[run_len - 1].uv_end, matched[0].uv_start) > 1.5
            {
                connected = false;
            }
            if connected {
                let mut poly_pts: Vec<[f64; 2]> = Vec::with_capacity(run_len + 1);
                poly_pts.push(matched[0].uv_start);
                for m in &matched {
                    poly_pts.push(m.uv_end);
                }
                if run_is_single_closed {
                    // 닫힌 루프는 마지막 점을 시작점과 정확히 일치시킴
                    if let Some(last) = poly_pts.last_mut() {
                        *last = matched[0].uv_start;
                    }
                }
                if run_cmd("sketch.edit", json!({ "sketch": sk_name })).is_ok() {
                    let line_res = run_cmd("sketch.line", json!({ "points": poly_pts }));
                    let new_lines: Vec<String> = line_res
                        .ok()
                        .and_then(|v| {
                            v.get("created")
                                .and_then(|c| c.get("curves"))
                                .and_then(|arr| arr.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                        .collect()
                                })
                        })
                        .unwrap_or_default();

                    if new_lines.len() == run_len {
                        // 각 선분을 원본 투영 모서리에 Collinear 구속해 회전된 면에서도 100% 연동 유지
                        for (nl, orig) in new_lines.iter().zip(matched.iter()) {
                            let _ = run_cmd(
                                "sketch.constraint.collinear",
                                json!({ "a": nl, "b": orig.id }),
                            );
                        }
                        let mut fillet_arcs: Vec<Option<String>> = vec![None; internal_corners];
                        for (k, slot) in fillet_arcs.iter_mut().enumerate() {
                            if let Some(radius) = corner_radii.get(i + k).and_then(|r| *r) {
                                let a = &new_lines[k];
                                let b = &new_lines[(k + 1) % run_len];
                                if let Ok(fres) = run_cmd(
                                    "sketch.fillet",
                                    json!({ "a": a, "b": b, "radius": radius }),
                                ) {
                                    if let Some(arc_id) = extract_fillet_arc_id_local(&fres) {
                                        *slot = Some(arc_id);
                                        run_elbows += 1;
                                    }
                                }
                            }
                        }
                        let _ = run_cmd("sketch.finish", json!({}));

                        if run_elbows > 0 {
                            let mut assembled = Vec::with_capacity(run_len + run_elbows);
                            for k in 0..run_len {
                                assembled.push(new_lines[k].clone());
                                if k < internal_corners {
                                    if let Some(ref arc_id) = fillet_arcs[k] {
                                        assembled.push(arc_id.clone());
                                    }
                                }
                            }
                            final_curves = assembled;
                        }
                    } else {
                        let _ = run_cmd("sketch.finish", json!({}));
                    }
                }
            }
        }

        total_elbows += run_elbows;
        runs.push(AssociativeFaceRun {
            sketch_name: sk_name,
            curves: final_curves,
        });
        i += run_len;
    }

    Some(AssociativeEdgePlan {
        runs,
        all_sketches: created_sketches,
        total_elbows,
    })
}

/// `PathAnchor` 위치에 직교 기준 평면(`name`)을 생성합니다 (`resolve_anchor_frame` 내부용).
fn create_anchor_plane(anchor: &PathAnchor, name: &str) -> Result<(), PluginError> {
    match anchor {
        PathAnchor::SketchCurve { sketch, curve, t } => {
            run_cmd(
                "construct.plane.along_path",
                json!({
                    "path": { "sketch": sketch, "curve": curve },
                    "t": t,
                    "name": name
                }),
            )?;
        }
        PathAnchor::BodyEdge {
            body,
            edge_point,
            t,
        } => {
            run_cmd(
                "construct.plane.along_path",
                json!({
                    "path": { "body": body, "edge": [edge_point[0], edge_point[1], edge_point[2]] },
                    "t": t,
                    "name": name
                }),
            )?;
        }
        PathAnchor::OriginNormal { origin, normal } => {
            run_cmd(
                "construct.plane.offset",
                json!({
                    "base": {
                        "origin": [origin[0], origin[1], origin[2]],
                        "normal": [normal[0], normal[1], normal[2]]
                    },
                    "offset": 0.0,
                    "name": name
                }),
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_edge(idx: usize, s: [f64; 3], m: [f64; 3], e: [f64; 3]) -> ResolvedBodyEdge {
        ResolvedBodyEdge {
            index: Some(idx),
            point: m,
            start: Some(s),
            end: Some(e),
            reversed_in_chain: false,
        }
    }

    #[test]
    fn orders_out_of_order_3d_nonplanar_edges_and_marks_reversal() {
        let e1 = mk_edge(1, [0.0, 0.0, 100.0], [100.0, 0.0, 100.0], [200.0, 0.0, 100.0]);
        let e2 = mk_edge(2, [200.0, 0.0, 100.0], [200.0, 75.0, 100.0], [200.0, 150.0, 100.0]);
        let e4 = mk_edge(4, [200.0, 150.0, 0.0], [200.0, 150.0, 50.0], [200.0, 150.0, 100.0]);

        let ordered = order_and_orient_body_edges(vec![e1, e4, e2]);
        assert_eq!(ordered[0].index, Some(1));
        assert_eq!(ordered[1].index, Some(2));
        assert_eq!(ordered[2].index, Some(4));
        assert!(!ordered[0].reversed_in_chain);
        assert!(!ordered[1].reversed_in_chain);
        assert!(ordered[2].reversed_in_chain);

        let path = ResolvedPath::Edges {
            body: "GuideBox".into(),
            edges: ordered,
        };
        let (sa, s_inward) = path.start_anchor();
        let (ea, e_inward) = path.end_anchor();

        match sa {
            PathAnchor::BodyEdge { t, .. } => assert!((t - 0.0).abs() < 1e-9),
            _ => panic!("expected BodyEdge start"),
        }
        assert!((s_inward - 1.0).abs() < 1e-9);

        match ea {
            PathAnchor::BodyEdge { t, .. } => assert!((t - 0.0).abs() < 1e-9),
            _ => panic!("expected BodyEdge end"),
        }
        assert!((e_inward - 1.0).abs() < 1e-9);
    }

    #[test]
    fn detects_circular_pipe_rim_edge() {
        let r = 30.25_f64;
        let circ_len = 2.0 * std::f64::consts::PI * r;
        assert!(is_circular_edge_geom(
            [200.0, r, 0.0],
            [200.0, -r, 0.0],
            [200.0, r, 0.0],
            circ_len
        ));
        assert!(!is_circular_edge_geom(
            [0.0, 0.0, 100.0],
            [100.0, 0.0, 100.0],
            [200.0, 0.0, 100.0],
            200.0
        ));
    }

    #[test]
    fn orthonormal_frame_is_right_handed_and_rotates() {
        let (u0, v0, n) = orthonormal_frame([1.0, 0.0, 0.0], 0.0);
        assert!((u0[2] - 1.0).abs() < 1e-9); // +Z up for horizontal X pipe
        assert!(dot3(u0, n).abs() < 1e-9);
        assert!(dot3(v0, n).abs() < 1e-9);
        assert!(dot3(u0, v0).abs() < 1e-9);

        let (u90, _, _) = orthonormal_frame([1.0, 0.0, 0.0], 90.0);
        assert!(dot3(u0, u90).abs() < 1e-9);
        assert!(dot3(u90, n).abs() < 1e-9);
    }

    #[test]
    fn allocate_unique_prefix_avoids_suffix_collisions() {
        let mut used = HashSet::new();
        used.insert("Valve GATE KS 10K DN50 PipeCutSk".to_string());
        let first = allocate_unique_prefix("Valve GATE KS 10K DN50", &["PipeCutSk", "_RefPl"], &mut used);
        assert_eq!(first, "Valve GATE KS 10K DN50 #2");
        let second = allocate_unique_prefix("Valve GATE KS 10K DN50", &["PipeCutSk", "_RefPl"], &mut used);
        assert_eq!(second, "Valve GATE KS 10K DN50 #3");
        assert!(used.contains("Valve GATE KS 10K DN50 #2 PipeCutSk"));
        assert!(used.contains("Valve GATE KS 10K DN50 #3 _RefPl"));
    }

    #[test]
    fn eval_3d_edge_frame_straight_and_arc() {
        // Straight 3D edge along +X
        let (o0, n0) = eval_3d_edge_frame([0.0, 10.0, 20.0], [150.0, 10.0, 20.0], [300.0, 10.0, 20.0], 0.0).unwrap();
        assert!(dist3(o0, [0.0, 10.0, 20.0]) < 1e-9);
        assert!(dist3(n0, [1.0, 0.0, 0.0]) < 1e-9);

        let (o1, n1) = eval_3d_edge_frame([0.0, 10.0, 20.0], [150.0, 10.0, 20.0], [300.0, 10.0, 20.0], 1.0).unwrap();
        assert!(dist3(o1, [300.0, 10.0, 20.0]) < 1e-9);
        assert!(dist3(n1, [1.0, 0.0, 0.0]) < 1e-9);

        // 90-deg circular arc in XY plane, center=(0,0,0), r=50, start=(50,0,0), mid=(50*cos45,50*sin45,0), end=(0,50,0)
        let s45 = 50.0 * std::f64::consts::FRAC_1_SQRT_2;
        let (am, nm) = eval_3d_edge_frame([50.0, 0.0, 0.0], [s45, s45, 0.0], [0.0, 50.0, 0.0], 0.5).unwrap();
        assert!(dist3(am, [s45, s45, 0.0]) < 1e-6);
        assert!(dist3(nm, [-std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2, 0.0]) < 1e-6);
    }
}
