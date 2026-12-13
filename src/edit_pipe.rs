//! SolidCraft 기존 배관 경로 인플레이스(In-Place) 수정 모듈 (`edit-pipe`, v0.7.0)
//!
//! - 뷰포트에서 기존 배관 면/모서리/바디를 선택하면 `document.inspect` + `timeline.inspect` +
//!   `sketch.inspect`로 해당 배관의 원본 피처(`PipeOuter`, `PipeBore`, 다중 평면 `AssocPathF*`,
//!   3D 스케치 `wires`, 직접 모서리 `path_edges`)와 모든 코너·엘보우 상태를 자동 탐지합니다.
//! - 지원 기능:
//!   1) 모서리 엘보우 사후 추가 / 반경 변경(1.5D LR · 1D SR · 사용자 R) / 직각(마이터) 복원
//!      — 전체 일괄 · 클릭 지점 최근접 코너 1개 · 코너별(1~6) 지원
//!      — 일반 2D 스케치 배관 및 v0.6.0 3축 연동 가이드 바디 배관 모두 인플레이스 연동 유지!
//!   2) 비평면 3D 전환 코너 포함 전 구간 3D 원호 엘보우 변환 (`sketch.create3d` + `line3d` + `arc3d`)
//!   3) 기존 배관 관경(DN) · 스케줄(SCH) · 재질(PBR) 인플레이스 변경 + BOM 메타데이터 갱신
//!   4) 스케치 연장 선분 자동 합류(`absorb_connected`) 및 새 경로 재지정(`replace_path`)
//!   5) 수정된 배관 끝단에 강체 조인트 연동 플랜지 사후 부착(`add_end_flange`)

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use crate::craft::plugin::log::{self, Level};
use crate::craft::plugin::types::PluginError;
use crate::library::{
    create_rigid_joint_on_face, find_occurrence_for_body, find_pipe_end_face_point,
    PipingLibraryContext,
};
use crate::path::{
    add3, dist3, dot3, find_linked_3d_vertex_ref, hide_browser_items, norm3,
    resolve_path_selection, scale3, sub3, unique_root_prefix, PathAnchor, ResolvedPath,
};
use crate::specs::{
    detect_dn_from_diameter, find_fitting, find_pipe, find_pipe_default, Standard,
};
use crate::{
    attach_flange_on_path_end_placed, invalid_input, parse_dn, parse_standard,
    reorder_connected_curves, resolve_end_flange_spec, resolve_schedule, run_cmd, UnifiedParams,
};

macro_rules! tr_ep {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

fn parse_vec3_opt(v: &Value) -> Option<[f64; 3]> {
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

fn parse_vec2_opt(v: &Value) -> Option<[f64; 2]> {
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

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    (dx * dx + dy * dy).sqrt()
}

fn intersect_2d_lines(
    a0: [f64; 2],
    a1: [f64; 2],
    b0: [f64; 2],
    b1: [f64; 2],
) -> Option<[f64; 2]> {
    let dax = a1[0] - a0[0];
    let day = a1[1] - a0[1];
    let dbx = b1[0] - b0[0];
    let dby = b1[1] - b0[1];
    let det = dax * dby - day * dbx;
    if det.abs() < 1e-7 {
        return None;
    }
    let rx = b0[0] - a0[0];
    let ry = b0[1] - a0[1];
    let t = (rx * dby - ry * dbx) / det;
    Some([a0[0] + t * dax, a0[1] + t * day])
}

/// 두 3D 직선 `(a0->a1)`과 `(b0->b1)`의 최근접 교점을 구합니다(3D 엘보우 원호로부터 원래 꺾임 꼭짓점 복원용).
fn intersect_3d_lines(
    a0: [f64; 3],
    a1: [f64; 3],
    b0: [f64; 3],
    b1: [f64; 3],
) -> Option<[f64; 3]> {
    let u = norm3(sub3(a1, a0))?;
    let v = norm3(sub3(b1, b0))?;
    let w0 = sub3(a0, b0);
    let b = dot3(u, v);
    let denom = 1.0 - b * b;
    if denom.abs() < 1e-5 {
        return None;
    }
    let d = dot3(u, w0);
    let e = dot3(v, w0);
    let s = (b * e - d) / denom;
    let t = (e - b * d) / denom;
    let pa = add3(a0, scale3(u, s));
    let pb = add3(b0, scale3(v, t));
    Some(scale3(add3(pa, pb), 0.5))
}

fn parse_diameter_value(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        let tok = s.split_whitespace().next()?;
        return tok.parse::<f64>().ok();
    }
    None
}

#[derive(Debug, Clone)]
pub struct PipeRunInfo {
    pub outer_feat_id: u64,
    pub bore_feat_id: Option<u64>,
    pub bore_body_name: Option<String>,
    pub path_sketch_id: Option<u64>,
    pub path_curves: Vec<String>,
    pub is_3d_sketch: bool,
    pub is_exact_face_assoc: bool,
    pub uses_linked_curves: bool,
    pub direct_path_body: Option<String>,
    pub direct_path_edges: Vec<[f64; 3]>,
}

#[derive(Debug, Clone)]
pub struct CornerSummary {
    pub global_idx: usize,
    pub run_idx: usize,
    pub is_3d_transition: bool,
    pub vertex_3d: [f64; 3],
    pub existing_radius_mm: Option<f64>,
    pub line_a: String,
    pub line_b: String,
    pub max_safe_radius_mm: f64,
}

#[derive(Debug, Clone)]
pub struct DiscoveredPipe {
    pub body_name: String,
    pub owner_comp_id: u64,
    pub owner_occ_id: u64,
    pub od_mm: f64,
    pub id_mm: Option<f64>,
    pub detected_std: Standard,
    pub detected_dn: u16,
    pub runs: Vec<PipeRunInfo>,
    pub join_combine_ids: Vec<u64>,
    pub bore_combine_id: Option<u64>,
    pub corners: Vec<CornerSummary>,
    pub polyline_3d: Vec<[f64; 3]>,
    pub is_associative: bool,
    pub is_3d_sketch_pipe: bool,
}

#[derive(Debug, Clone)]
struct Parsed2dCurve {
    id: String,
    ctype: String,
    start_uv: [f64; 2],
    end_uv: [f64; 2],
    radius: Option<f64>,
    link: Option<String>,
    construction: bool,
}

#[derive(Debug, Clone)]
struct Sketch2dGeometry {
    origin: [f64; 3],
    x_dir: [f64; 3],
    y_dir: [f64; 3],
    curves: Vec<Parsed2dCurve>,
}

impl Sketch2dGeometry {
    fn to3d(&self, uv: [f64; 2]) -> [f64; 3] {
        add3(
            self.origin,
            add3(scale3(self.x_dir, uv[0]), scale3(self.y_dir, uv[1])),
        )
    }

    fn from_inspect(insp: &Value) -> Option<Self> {
        let pl = insp.get("plane")?;
        let origin = parse_vec3_opt(pl.get("origin")?)?;
        let x_dir = parse_vec3_opt(pl.get("x_dir").or_else(|| pl.get("u_axis"))?)?;
        let y_dir = parse_vec3_opt(pl.get("y_dir").or_else(|| pl.get("v_axis"))?)?;
        let arr = insp.get("curves")?.as_array()?;
        let mut curves = Vec::with_capacity(arr.len());
        for c in arr {
            let Some(id) = c.get("id").and_then(|v| v.as_str()) else {
                continue;
            };
            let ctype = c.get("type").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let Some(start_uv) = c.get("start_at").and_then(parse_vec2_opt) else {
                continue;
            };
            let Some(end_uv) = c.get("end_at").and_then(parse_vec2_opt) else {
                continue;
            };
            let radius = c.get("radius").and_then(|v| v.as_f64());
            let link = c.get("link").and_then(|v| v.as_str()).map(|s| s.to_string());
            let construction = c.get("construction").and_then(|v| v.as_bool()).unwrap_or(false);
            curves.push(Parsed2dCurve {
                id: id.to_string(),
                ctype,
                start_uv,
                end_uv,
                radius,
                link,
                construction,
            });
        }
        Some(Self {
            origin,
            x_dir,
            y_dir,
            curves,
        })
    }
}

/// 2D 스케치 경로(`path_curves`)를 끝점 연결 순서대로 정렬하고 각 곡선의 방향(`(uv_start, uv_end)`)을 맞춥니다.
fn orient_2d_chain<'a>(
    geom: &'a Sketch2dGeometry,
    path_curves: &[String],
) -> Vec<(&'a Parsed2dCurve, [f64; 2], [f64; 2])> {
    let by_id: HashMap<&str, &Parsed2dCurve> =
        geom.curves.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut raw: Vec<&Parsed2dCurve> = path_curves
        .iter()
        .filter_map(|id| by_id.get(id.as_str()).copied())
        .collect();
    if raw.is_empty() {
        return Vec::new();
    }
    if raw.len() == 1 {
        let c = raw[0];
        return vec![(c, c.start_uv, c.end_uv)];
    }

    // 주어진 순서가 이미 끝점 연결되어 있는지 확인하고, 필요하면 끝점 기준 재정렬
    let mut out: Vec<(&Parsed2dCurve, [f64; 2], [f64; 2])> = Vec::with_capacity(raw.len());
    // 첫 곡선의 방향 결정: 두 번째 곡선과 만나는 끝점을 end로 둠
    let c0 = raw[0];
    let c1 = raw[1];
    let d_end_c1 = dist2(c0.end_uv, c1.start_uv).min(dist2(c0.end_uv, c1.end_uv));
    let d_start_c1 = dist2(c0.start_uv, c1.start_uv).min(dist2(c0.start_uv, c1.end_uv));
    if d_end_c1 <= d_start_c1 {
        out.push((c0, c0.start_uv, c0.end_uv));
    } else {
        out.push((c0, c0.end_uv, c0.start_uv));
    }

    let mut remaining: Vec<&Parsed2dCurve> = raw.drain(1..).collect();
    while !remaining.is_empty() {
        let cur_end = out.last().unwrap().2;
        let mut best: Option<(usize, f64, bool)> = None;
        for (idx, c) in remaining.iter().enumerate() {
            let ds = dist2(cur_end, c.start_uv);
            let de = dist2(cur_end, c.end_uv);
            let (d, rev) = if ds <= de { (ds, false) } else { (de, true) };
            if best.map(|(_, bd, _)| d < bd).unwrap_or(true) {
                best = Some((idx, d, rev));
            }
        }
        if let Some((idx, _, rev)) = best {
            let c = remaining.remove(idx);
            if rev {
                out.push((c, c.end_uv, c.start_uv));
            } else {
                out.push((c, c.start_uv, c.end_uv));
            }
        } else {
            break;
        }
    }
    out
}

/// 2D 정렬된 곡선 체인에서 원래의 직각 폴리라인(2D 꼭짓점)과 코너별 기존 엘보우 정보를 추출합니다.
#[allow(clippy::type_complexity)]
fn analyze_2d_chain(
    geom: &Sketch2dGeometry,
    path_curves: &[String],
    run_idx: usize,
    global_start_idx: usize,
) -> (Vec<[f64; 2]>, Vec<CornerSummary>, Vec<String>) {
    let chain = orient_2d_chain(geom, path_curves);
    if chain.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let ordered_ids: Vec<String> = chain.iter().map(|(c, _, _)| c.id.clone()).collect();
    let mut poly_uv: Vec<[f64; 2]> = Vec::new();
    let mut corners: Vec<CornerSummary> = Vec::new();

    poly_uv.push(chain[0].1);
    let mut i = 0usize;
    let mut g_idx = global_start_idx;

    while i < chain.len() {
        let (c_cur, s_cur, e_cur) = chain[i];
        if i + 2 < chain.len()
            && c_cur.ctype == "line"
            && chain[i + 1].0.ctype == "arc"
            && chain[i + 2].0.ctype == "line"
        {
            let (c_arc, _, _) = chain[i + 1];
            let (c_next, s_next, e_next) = chain[i + 2];
            let corner_uv =
                intersect_2d_lines(s_cur, e_cur, s_next, e_next).unwrap_or(e_cur);
            let len_a = dist2(s_cur, corner_uv);
            let len_b = dist2(corner_uv, e_next);
            let max_r = (len_a.min(len_b) * 0.45).max(1.0);
            poly_uv.push(corner_uv);
            corners.push(CornerSummary {
                global_idx: g_idx,
                run_idx,
                is_3d_transition: false,
                vertex_3d: geom.to3d(corner_uv),
                existing_radius_mm: c_arc.radius,
                line_a: c_cur.id.clone(),
                line_b: c_next.id.clone(),
                max_safe_radius_mm: max_r,
            });
            g_idx += 1;
            i += 2; // arc 건너뛰고 c_next부터 계속 검사
        } else if i + 1 < chain.len()
            && c_cur.ctype == "line"
            && chain[i + 1].0.ctype == "line"
        {
            let (c_next, _, e_next) = chain[i + 1];
            let corner_uv = e_cur;
            let len_a = dist2(s_cur, corner_uv);
            let len_b = dist2(corner_uv, e_next);
            let max_r = (len_a.min(len_b) * 0.45).max(1.0);
            poly_uv.push(corner_uv);
            corners.push(CornerSummary {
                global_idx: g_idx,
                run_idx,
                is_3d_transition: false,
                vertex_3d: geom.to3d(corner_uv),
                existing_radius_mm: None,
                line_a: c_cur.id.clone(),
                line_b: c_next.id.clone(),
                max_safe_radius_mm: max_r,
            });
            g_idx += 1;
            i += 1;
        } else {
            if i == chain.len() - 1 {
                poly_uv.push(e_cur);
            }
            i += 1;
        }
    }
    if let Some((_, _, last_e)) = chain.last() {
        if poly_uv.last().map(|p| dist2(*p, *last_e) > 0.5).unwrap_or(true) {
            poly_uv.push(*last_e);
        }
    }
    (poly_uv, corners, ordered_ids)
}

#[derive(Debug, Clone)]
struct Parsed3dWire {
    id: String,
    start: [f64; 3],
    end: [f64; 3],
    arc_radius: Option<f64>,
}

fn analyze_3d_wires(
    insp: &Value,
    path_curves: &[String],
    run_idx: usize,
    global_start_idx: usize,
) -> (Vec<[f64; 3]>, Vec<CornerSummary>) {
    let Some(wires_arr) = insp.get("wires").and_then(|v| v.as_array()) else {
        return (Vec::new(), Vec::new());
    };
    let mut by_id: HashMap<String, Parsed3dWire> = HashMap::new();
    for w in wires_arr {
        let Some(id) = w.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(start) = w.get("start").and_then(parse_vec3_opt) else {
            continue;
        };
        let Some(end) = w.get("end").and_then(parse_vec3_opt) else {
            continue;
        };
        let arc_radius = w
            .get("arc")
            .and_then(|a| a.get("radius"))
            .and_then(|r| r.as_f64());
        by_id.insert(
            id.to_string(),
            Parsed3dWire {
                id: id.to_string(),
                start,
                end,
                arc_radius,
            },
        );
    }

    let ordered: Vec<Parsed3dWire> = path_curves
        .iter()
        .filter_map(|id| by_id.get(id).cloned())
        .collect();
    if ordered.is_empty() {
        return (Vec::new(), Vec::new());
    }

    // 끝점 방향 정렬
    let mut chain: Vec<(Parsed3dWire, [f64; 3], [f64; 3])> = Vec::with_capacity(ordered.len());
    if ordered.len() == 1 {
        let w = ordered[0].clone();
        chain.push((w.clone(), w.start, w.end));
    } else {
        let w0 = &ordered[0];
        let w1 = &ordered[1];
        let de = dist3(w0.end, w1.start).min(dist3(w0.end, w1.end));
        let ds = dist3(w0.start, w1.start).min(dist3(w0.start, w1.end));
        if de <= ds {
            chain.push((w0.clone(), w0.start, w0.end));
        } else {
            chain.push((w0.clone(), w0.end, w0.start));
        }
        for w in ordered.iter().skip(1) {
            let cur_end = chain.last().unwrap().2;
            if dist3(cur_end, w.start) <= dist3(cur_end, w.end) {
                chain.push((w.clone(), w.start, w.end));
            } else {
                chain.push((w.clone(), w.end, w.start));
            }
        }
    }

    let mut poly: Vec<[f64; 3]> = Vec::new();
    let mut corners: Vec<CornerSummary> = Vec::new();
    poly.push(chain[0].1);
    let mut i = 0usize;
    let mut g_idx = global_start_idx;

    while i < chain.len() {
        let (ref w_cur, s_cur, e_cur) = chain[i];
        if i + 2 < chain.len()
            && w_cur.arc_radius.is_none()
            && chain[i + 1].0.arc_radius.is_some()
            && chain[i + 2].0.arc_radius.is_none()
        {
            let (ref w_arc, _, _) = chain[i + 1];
            let (ref w_next, s_next, e_next) = chain[i + 2];
            let vtx = intersect_3d_lines(s_cur, e_cur, s_next, e_next).unwrap_or(e_cur);
            let len_a = dist3(s_cur, vtx);
            let len_b = dist3(vtx, e_next);
            poly.push(vtx);
            corners.push(CornerSummary {
                global_idx: g_idx,
                run_idx,
                is_3d_transition: false,
                vertex_3d: vtx,
                existing_radius_mm: w_arc.arc_radius,
                line_a: w_cur.id.clone(),
                line_b: w_next.id.clone(),
                max_safe_radius_mm: (len_a.min(len_b) * 0.45).max(1.0),
            });
            g_idx += 1;
            i += 2;
        } else if i + 1 < chain.len()
            && w_cur.arc_radius.is_none()
            && chain[i + 1].0.arc_radius.is_none()
        {
            let (ref w_next, _, e_next) = chain[i + 1];
            let vtx = e_cur;
            let len_a = dist3(s_cur, vtx);
            let len_b = dist3(vtx, e_next);
            poly.push(vtx);
            corners.push(CornerSummary {
                global_idx: g_idx,
                run_idx,
                is_3d_transition: false,
                vertex_3d: vtx,
                existing_radius_mm: None,
                line_a: w_cur.id.clone(),
                line_b: w_next.id.clone(),
                max_safe_radius_mm: (len_a.min(len_b) * 0.45).max(1.0),
            });
            g_idx += 1;
            i += 1;
        } else {
            if i == chain.len() - 1 {
                poly.push(e_cur);
            }
            i += 1;
        }
    }
    if let Some((_, _, last_e)) = chain.last() {
        if poly.last().map(|p| dist3(*p, *last_e) > 0.5).unwrap_or(true) {
            poly.push(*last_e);
        }
    }
    (poly, corners)
}

fn find_owner_comp_id(body_name: &str) -> u64 {
    let Ok(list) = run_cmd("component.list", json!({})) else {
        return 0;
    };
    let Some(comps) = list.get("components").and_then(|v| v.as_array()) else {
        return 0;
    };
    for comp in comps {
        if let Some(bodies) = comp.get("bodies").and_then(|v| v.as_array()) {
            if bodies.iter().any(|b| b.as_str() == Some(body_name)) {
                return comp.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
            }
        }
    }
    0
}

fn extract_body_and_click(sel: &[Value]) -> Option<(String, Option<[f64; 3]>)> {
    for item in sel {
        let Some(obj) = item.as_object() else {
            continue;
        };
        if let Some(body) = obj.get("body").and_then(|v| v.as_str()) {
            let click = obj
                .get("point")
                .or_else(|| obj.get("face"))
                .or_else(|| obj.get("edge"))
                .or_else(|| obj.get("at"))
                .and_then(parse_vec3_opt);
            return Some((body.to_string(), click));
        }
        if obj.get("type").and_then(|v| v.as_str()) == Some("body") {
            if let Some(name) = obj.get("name").and_then(|v| v.as_str()) {
                return Some((name.to_string(), None));
            }
        }
    }
    None
}

/// 뷰포트 선택(`sel`)에서 기존 배관 바디의 전체 타임라인 레시피(Outer/Bore/스케치/코너/3D 폴리라인)를 읽기 전용으로 분석합니다.
pub fn discover_pipe_from_selection(
    sel: &[Value],
) -> Result<(DiscoveredPipe, Option<[f64; 3]>), PluginError> {
    let (body_name, click_pt) = extract_body_and_click(sel).ok_or_else(|| {
        invalid_input(
            "path_selection",
            tr_ep!(
                "수정할 기존 배관의 면, 모서리 또는 바디를 뷰포트에서 선택해 주세요.",
                "Please select a face, edge, or body of an existing pipe in the viewport."
            ),
        )
    })?;

    let pipe = discover_pipe_by_body(&body_name)?;
    Ok((pipe, click_pt))
}

pub fn discover_pipe_by_body(body_name: &str) -> Result<DiscoveredPipe, PluginError> {
    let doc = run_cmd("document.inspect", json!({}))?;
    let owner_comp_id = find_owner_comp_id(body_name);
    let owner_occ_id = find_occurrence_for_body(body_name);

    let mut sketch_id_to_name: HashMap<u64, String> = HashMap::new();
    if let Some(sks) = doc.get("sketches").and_then(|v| v.as_array()) {
        for s in sks {
            if let (Some(id), Some(name)) = (
                s.get("id").and_then(|v| v.as_u64()),
                s.get("name").and_then(|v| v.as_str()),
            ) {
                sketch_id_to_name.insert(id, name.to_string());
            }
        }
    }

    let timeline = doc
        .get("timeline")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    struct RawPipeFeat {
        id: u64,
        name: String,
        comp: u64,
        op: String,
        diam: f64,
        bodies: Vec<String>,
        targets: Vec<String>,
        path_sketch: Option<u64>,
        path: Vec<String>,
        path_body: Option<String>,
        path_edges: Vec<[f64; 3]>,
    }

    struct RawCombineFeat {
        id: u64,
        op: String,
        tools: Vec<String>,
    }

    let mut pipe_feats: Vec<RawPipeFeat> = Vec::new();
    let mut combine_feats: Vec<RawCombineFeat> = Vec::new();

    for item in &timeline {
        let ftype = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if ftype != "PipeFeature" && ftype != "CombineFeature" {
            continue;
        }
        let Some(fid) = item.get("id").and_then(|v| v.as_u64()) else {
            continue;
        };
        let fname = item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let Ok(insp) = run_cmd("timeline.inspect", json!({ "feature": fid })) else {
            continue;
        };
        let Some(def) = insp.get("definition") else {
            continue;
        };
        let fcomp = def.get("component").and_then(|v| v.as_u64()).unwrap_or(0);
        if owner_comp_id > 0 && fcomp != owner_comp_id {
            continue;
        }

        if ftype == "PipeFeature" {
            let op = def.get("operation").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let diam = def
                .get("diameter")
                .and_then(parse_diameter_value)
                .unwrap_or(0.0);
            let bodies: Vec<String> = def
                .get("body_names")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let targets: Vec<String> = def
                .get("targets")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let path_sketch = def.get("path_sketch").and_then(|v| v.as_u64());
            let path: Vec<String> = def
                .get("path")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let path_body = def
                .get("path_body")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let path_edges: Vec<[f64; 3]> = def
                .get("path_edges")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(parse_vec3_opt).collect())
                .unwrap_or_default();

            pipe_feats.push(RawPipeFeat {
                id: fid,
                name: fname,
                comp: fcomp,
                op,
                diam,
                bodies,
                targets,
                path_sketch,
                path,
                path_body,
                path_edges,
            });
        } else if ftype == "CombineFeature" {
            let op = def.get("operation").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let target = def.get("target").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let tools: Vec<String> = def
                .get("tools")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            if target == body_name {
                combine_feats.push(RawCombineFeat {
                    id: fid,
                    op,
                    tools,
                });
            }
        }
    }

    // 1) 주 본관 Outer PipeFeature 찾기
    let primary_outer_idx = pipe_feats
        .iter()
        .position(|f| {
            f.op == "new_body"
                && (f.bodies.iter().any(|b| b == body_name)
                    || f.name == format!("{body_name} Outer"))
        })
        .or_else(|| {
            if owner_comp_id > 0 {
                pipe_feats
                    .iter()
                    .position(|f| f.op == "new_body" && f.comp == owner_comp_id)
            } else {
                None
            }
        })
        .ok_or_else(|| {
            invalid_input(
                "path_selection",
                tr_ep!(
                    format!("선택한 바디 `{body_name}`에서 경로 기반 배관 피처(`solid.pipe`)를 찾지 못했습니다. `배관 라우팅`으로 만든 배관을 선택해 주세요."),
                    format!("No routed `solid.pipe` feature found for body `{body_name}`. Please select a pipe created by Route Pipe.")
                ),
            )
        })?;

    let primary_od = pipe_feats[primary_outer_idx].diam;

    // 2) 결합된 다중 평면 Outer Leg 바디명 및 Bore Cut Tool 바디명 수집
    let mut join_tool_names: Vec<String> = Vec::new();
    let mut join_combine_ids: Vec<u64> = Vec::new();
    let mut bore_tool_names: Vec<String> = Vec::new();
    let mut bore_combine_id: Option<u64> = None;

    for cf in &combine_feats {
        if cf.op == "join" {
            join_combine_ids.push(cf.id);
            join_tool_names.extend(cf.tools.iter().cloned());
        } else if cf.op == "cut" {
            bore_combine_id = Some(cf.id);
            bore_tool_names.extend(cf.tools.iter().cloned());
        }
    }

    // Outer runs 순서대로 수집: [primary_outer, ...join_tool_outer_legs]
    let mut outer_indices: Vec<usize> = vec![primary_outer_idx];
    for tname in &join_tool_names {
        if let Some(idx) = pipe_feats.iter().position(|f| {
            f.op == "new_body"
                && (f.bodies.iter().any(|b| b == tname)
                    || f.name.contains(tname)
                    || (f.diam - primary_od).abs() < 0.2)
                && !outer_indices.contains(
                    &pipe_feats
                        .iter()
                        .position(|x| x.id == f.id)
                        .unwrap_or(usize::MAX),
                )
        }) {
            outer_indices.push(idx);
        }
    }

    // Bore features 수집 (직접 cut 또는 combine cut tool용 new_body)
    let mut bore_candidates: Vec<usize> = Vec::new();
    for (idx, f) in pipe_feats.iter().enumerate() {
        if outer_indices.contains(&idx) {
            continue;
        }
        let is_direct_cut = f.op == "cut"
            && (f.targets.is_empty()
                || f.targets.iter().any(|t| t == body_name)
                || f.name.starts_with(body_name)
                || (owner_comp_id > 0 && f.comp == owner_comp_id));
        let is_tool_bore = f.op == "new_body"
            && (f.bodies.iter().any(|b| bore_tool_names.contains(b))
                || (f.diam < primary_od - 0.5 && f.name.contains("Bore")));
        if is_direct_cut || is_tool_bore {
            bore_candidates.push(idx);
        }
    }

    let mut runs: Vec<PipeRunInfo> = Vec::new();
    let mut used_bores: HashSet<usize> = HashSet::new();
    let mut detected_id_mm: Option<f64> = None;

    for (run_ord, &o_idx) in outer_indices.iter().enumerate() {
        let of = &pipe_feats[o_idx];
        // 동일 path_sketch + path를 쓰는 Bore 피처 매칭
        let matched_bore = bore_candidates
            .iter()
            .copied()
            .find(|&bi| {
                !used_bores.contains(&bi)
                    && pipe_feats[bi].path_sketch == of.path_sketch
                    && pipe_feats[bi].path == of.path
            })
            .or_else(|| {
                bore_candidates
                    .get(run_ord)
                    .copied()
                    .filter(|bi| !used_bores.contains(bi))
            });

        let (bore_feat_id, bore_body_name) = if let Some(bi) = matched_bore {
            used_bores.insert(bi);
            let bf = &pipe_feats[bi];
            if detected_id_mm.is_none() && bf.diam > 0.1 {
                detected_id_mm = Some(bf.diam);
            }
            let bbody = bf
                .bodies
                .first()
                .cloned()
                .or_else(|| bore_tool_names.get(run_ord).cloned());
            (Some(bf.id), bbody)
        } else {
            (None, None)
        };

        runs.push(PipeRunInfo {
            outer_feat_id: of.id,
            bore_feat_id,
            bore_body_name,
            path_sketch_id: of.path_sketch,
            path_curves: of.path.clone(),
            is_3d_sketch: false,
            is_exact_face_assoc: false,
            uses_linked_curves: false,
            direct_path_body: of.path_body.clone(),
            direct_path_edges: of.path_edges.clone(),
        });
    }

    // 3) 각 Run의 스케치/3D 모서리를 분석해 코너 목록과 전체 3D 폴리라인 복원
    let mut corners: Vec<CornerSummary> = Vec::new();
    let mut polyline_3d: Vec<[f64; 3]> = Vec::new();
    let mut any_assoc = false;
    let mut any_3d_sk = false;

    for (run_idx, run) in runs.iter_mut().enumerate() {
        let mut run_poly_3d: Vec<[f64; 3]> = Vec::new();
        let sk_id_opt = run.path_sketch_id;

        if let Some(sk_id) = sk_id_opt {
            if let Ok(insp) = run_cmd("sketch.inspect", json!({ "sketch": sk_id })) {
                let wires_non_empty = insp
                    .get("wires")
                    .and_then(|v| v.as_array())
                    .map(|a| !a.is_empty())
                    .unwrap_or(false);
                let curves_empty = insp
                    .get("curves")
                    .and_then(|v| v.as_array())
                    .map(|a| a.is_empty())
                    .unwrap_or(true);

                let path_uses_wires = run.path_curves.iter().any(|id| id.starts_with('w'));
                if wires_non_empty && (curves_empty || path_uses_wires) {
                    run.is_3d_sketch = true;
                    any_3d_sk = true;
                    let has_3d_links = insp
                        .get("wires")
                        .and_then(|v| v.as_array())
                        .map(|arr| {
                            arr.iter()
                                .any(|w| w.get("link").and_then(|l| l.as_str()).is_some())
                        })
                        .unwrap_or(false)
                        || insp
                            .get("points")
                            .and_then(|v| v.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .any(|pt| pt.get("link").and_then(|l| l.as_str()).is_some())
                            })
                            .unwrap_or(false);
                    if has_3d_links {
                        run.is_exact_face_assoc = true;
                        any_assoc = true;
                    }
                    let (p3d, c3d) =
                        analyze_3d_wires(&insp, &run.path_curves, run_idx, corners.len());
                    run_poly_3d = p3d;
                    corners.extend(c3d);
                } else if let Some(geom) = Sketch2dGeometry::from_inspect(&insp) {
                    let has_links = geom.curves.iter().any(|c| c.link.is_some());
                    let uses_links = run.path_curves.iter().any(|cid| {
                        geom.curves
                            .iter()
                            .any(|c| c.id == *cid && c.link.is_some())
                    });
                    run.is_exact_face_assoc = has_links;
                    run.uses_linked_curves = uses_links;
                    if has_links {
                        any_assoc = true;
                    }
                    let (p2d, c2d, ordered_ids) = analyze_2d_chain(
                        &geom,
                        &run.path_curves,
                        run_idx,
                        corners.len(),
                    );
                    if !ordered_ids.is_empty() {
                        run.path_curves = ordered_ids;
                    }
                    run_poly_3d = p2d.iter().map(|uv| geom.to3d(*uv)).collect();
                    corners.extend(c2d);
                }
            }
        } else if let Some(ref pbody) = run.direct_path_body {
            // 기존 직접 3D 모서리 배관(v0.5.x 이하 또는 곡면 폴백)
            if let Ok(me_res) = run_cmd("model.edges", json!({ "body": pbody })) {
                if let Some(arr) = me_res.get("edges").and_then(|v| v.as_array()) {
                    let mut segs: Vec<([f64; 3], [f64; 3])> = Vec::new();
                    for ep in &run.direct_path_edges {
                        let mut best: Option<(f64, [f64; 3], [f64; 3])> = None;
                        for e in arr {
                            let (Some(s), Some(m), Some(t)) = (
                                e.get("start").and_then(parse_vec3_opt),
                                e.get("mid").and_then(parse_vec3_opt),
                                e.get("end").and_then(parse_vec3_opt),
                            ) else {
                                continue;
                            };
                            let d = dist3(*ep, m).min(dist3(*ep, s)).min(dist3(*ep, t));
                            if best.map(|(bd, _, _)| d < bd).unwrap_or(true) {
                                best = Some((d, s, t));
                            }
                        }
                        if let Some((_, s, t)) = best {
                            segs.push((s, t));
                        }
                    }
                    // 방향 연결해 3D 폴리라인 구성
                    for (si, (s, t)) in segs.into_iter().enumerate() {
                        if si == 0 {
                            run_poly_3d.push(s);
                            run_poly_3d.push(t);
                        } else {
                            let prev = *run_poly_3d.last().unwrap();
                            if dist3(prev, s) <= dist3(prev, t) {
                                run_poly_3d.push(t);
                            } else {
                                run_poly_3d.push(s);
                            }
                        }
                    }
                    for ci in 1..run_poly_3d.len().saturating_sub(1) {
                        let len_a = dist3(run_poly_3d[ci - 1], run_poly_3d[ci]);
                        let len_b = dist3(run_poly_3d[ci], run_poly_3d[ci + 1]);
                        corners.push(CornerSummary {
                            global_idx: corners.len(),
                            run_idx,
                            is_3d_transition: true,
                            vertex_3d: run_poly_3d[ci],
                            existing_radius_mm: None,
                            line_a: String::new(),
                            line_b: String::new(),
                            max_safe_radius_mm: (len_a.min(len_b) * 0.45).max(1.0),
                        });
                    }
                }
            }
        }

        // 다중 평면 Run 이어 붙이기 + 평면 전환 3D 코너 등록
        if !run_poly_3d.is_empty() {
            if polyline_3d.is_empty() {
                polyline_3d.extend(run_poly_3d);
            } else {
                let prev_end = *polyline_3d.last().unwrap();
                let d_fwd = dist3(prev_end, *run_poly_3d.first().unwrap());
                let d_rev = dist3(prev_end, *run_poly_3d.last().unwrap());
                if d_rev < d_fwd {
                    run_poly_3d.reverse();
                }
                let prev_before = if polyline_3d.len() >= 2 {
                    polyline_3d[polyline_3d.len() - 2]
                } else {
                    prev_end
                };
                if dist3(prev_end, run_poly_3d[0]) <= 3.0 && run_poly_3d.len() >= 2 {
                    let vtx = prev_end;
                    let len_a = dist3(prev_before, vtx);
                    let len_b = dist3(vtx, run_poly_3d[1]);
                    corners.push(CornerSummary {
                        global_idx: corners.len(),
                        run_idx,
                        is_3d_transition: true,
                        vertex_3d: vtx,
                        existing_radius_mm: None,
                        line_a: String::new(),
                        line_b: String::new(),
                        max_safe_radius_mm: (len_a.min(len_b) * 0.45).max(1.0),
                    });
                    polyline_3d.extend(run_poly_3d.into_iter().skip(1));
                } else {
                    polyline_3d.extend(run_poly_3d);
                }
            }
        }
    }

    // 코너 목록을 3D 폴리라인 꼭짓점 진행 순서(P1, P2, ..., P_{n-1})에 정확히 맞춰 정렬!
    if polyline_3d.len() >= 3 && corners.len() >= 2 {
        let interior = &polyline_3d[1..(polyline_3d.len() - 1)];
        let poly_order = |v: [f64; 3]| -> usize {
            interior
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    dist3(**a, v)
                        .partial_cmp(&dist3(**b, v))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(idx, _)| idx)
                .unwrap_or(usize::MAX)
        };
        corners.sort_by_key(|c| poly_order(c.vertex_3d));
    }
    for (i, c) in corners.iter_mut().enumerate() {
        c.global_idx = i;
    }

    // 규격(KS/ASME) 및 호칭경(DN) 자동 추론
    let detected_std = if body_name.to_ascii_uppercase().contains("ASME") {
        Standard::Asme
    } else {
        Standard::Ks
    };
    let detected_dn = detect_dn_from_diameter(detected_std, primary_od)
        .map(|(d, _)| d)
        .unwrap_or(50);

    Ok(DiscoveredPipe {
        body_name: body_name.to_string(),
        owner_comp_id,
        owner_occ_id,
        od_mm: primary_od,
        id_mm: detected_id_mm,
        detected_std,
        detected_dn,
        runs,
        join_combine_ids,
        bore_combine_id,
        corners,
        polyline_3d,
        is_associative: any_assoc,
        is_3d_sketch_pipe: any_3d_sk,
    })
}

fn resolve_single_elbow_radius(
    mode: &str,
    dn: u16,
    custom_r: Option<f64>,
) -> Option<f64> {
    let f = find_fitting(dn);
    let lr = f.map(|x| x.lr_radius).unwrap_or((dn as f64) * 1.5);
    let sr = f.and_then(|x| x.sr_radius).unwrap_or(lr * (2.0 / 3.0));
    match mode {
        "miter" | "none" | "sharp" => None,
        "sr" => Some(sr),
        "custom" => Some(custom_r.unwrap_or(lr).max(1.0)),
        _ => Some(lr),
    }
}

fn resolve_per_corner_mode(p: &UnifiedParams, corner_1based: usize) -> (&str, Option<f64>) {
    match corner_1based {
        1 => (p.corner_1_elbow.as_deref().unwrap_or("keep"), p.corner_1_radius),
        2 => (p.corner_2_elbow.as_deref().unwrap_or("keep"), p.corner_2_radius),
        3 => (p.corner_3_elbow.as_deref().unwrap_or("keep"), p.corner_3_radius),
        4 => (p.corner_4_elbow.as_deref().unwrap_or("keep"), p.corner_4_radius),
        5 => (p.corner_5_elbow.as_deref().unwrap_or("keep"), p.corner_5_radius),
        6 => (p.corner_6_elbow.as_deref().unwrap_or("keep"), p.corner_6_radius),
        _ => ("keep", None),
    }
}

/// 3D 폴리라인(`pts`)과 각 코너 반경(`radii`, 길이 = `pts.len() - 2`)으로
/// 인접 두 엘보우의 트림 길이가 절대 겹치지 않도록 안전 보정한 뒤 `sketch.line3d` + `sketch.arc3d`를 그립니다.
fn draw_3d_elbow_wires(
    pts: &[[f64; 3]],
    desired_radii: &[Option<f64>],
) -> Result<(Vec<String>, usize), PluginError> {
    if pts.len() < 2 {
        return Err(invalid_input(
            "path_selection",
            tr_ep!("3D 경로 꼭짓점이 2개 미만입니다.", "3D route requires at least 2 vertices."),
        ));
    }
    let n_segs = pts.len() - 1;
    let n_corners = pts.len().saturating_sub(2);
    let seg_lens: Vec<f64> = (0..n_segs).map(|i| dist3(pts[i], pts[i + 1])).collect();

    // 각 코너별 각도 및 안전 반경 산출 (인접 코너와 세그먼트 공유 시 각 46% 이내로 자동 클램핑!)
    let mut safe_radii: Vec<Option<f64>> = vec![None; n_corners];
    let mut trim_dists: Vec<f64> = vec![0.0; n_corners];
    let mut half_angles: Vec<f64> = vec![std::f64::consts::FRAC_PI_4; n_corners];

    for ci in 0..n_corners {
        let Some(req_r) = desired_radii.get(ci).and_then(|r| *r) else {
            continue;
        };
        let (Some(u_in), Some(u_out)) = (
            norm3(sub3(pts[ci], pts[ci + 1])),
            norm3(sub3(pts[ci + 2], pts[ci + 1])),
        ) else {
            continue;
        };
        let cos_t = dot3(u_in, u_out).clamp(-0.999, 0.999);
        let theta = cos_t.acos();
        // 거의 일직선(175° 이상)이거나 되꺾임(5° 이하)이면 엘보우 생략
        if !(0.09..=3.05).contains(&theta) {
            continue;
        }
        let ha = theta * 0.5;
        let tan_ha = ha.tan();
        if tan_ha < 1e-4 {
            continue;
        }
        let max_trim_in = seg_lens[ci] * 0.46;
        let max_trim_out = seg_lens[ci + 1] * 0.46;
        let max_r = max_trim_in.min(max_trim_out) * tan_ha;
        if max_r < 1.0 {
            continue;
        }
        let eff_r = req_r.min(max_r);
        if eff_r < req_r - 0.5 {
            log::log(
                Level::Warn,
                &tr_ep!(
                    format!("3D 코너 #{} 인접 직선 길이 제약으로 엘보우 반경을 {:.1}mm → {:.1}mm로 안전 보정했습니다.", ci + 1, req_r, eff_r),
                    format!("Clamped 3D corner #{} elbow radius {:.1}mm → {:.1}mm to fit adjacent leg lengths.", ci + 1, req_r, eff_r)
                ),
            );
        }
        safe_radii[ci] = Some(eff_r);
        trim_dists[ci] = eff_r / tan_ha;
        half_angles[ci] = ha;
    }

    let mut wire_ids: Vec<String> = Vec::new();
    let mut elbows_drawn = 0usize;
    let mut cur_pt = pts[0];

    let push_created_wire = |res: &Value, dst: &mut Vec<String>| {
        if let Some(arr) = res
            .get("created")
            .and_then(|c| c.get("wires"))
            .and_then(|v| v.as_array())
        {
            for item in arr {
                if let Some(id) = item.as_str() {
                    dst.push(id.to_string());
                }
            }
        }
    };

    for ci in 0..n_corners {
        let p_cor = pts[ci + 1];
        if let Some(r) = safe_radii[ci] {
            let u_in = norm3(sub3(pts[ci], p_cor)).unwrap();
            let u_out = norm3(sub3(pts[ci + 2], p_cor)).unwrap();
            let td = trim_dists[ci];
            let t_in = add3(p_cor, scale3(u_in, td));
            let t_out = add3(p_cor, scale3(u_out, td));
            let bis = norm3(add3(u_in, u_out)).unwrap_or([0.0, 0.0, 1.0]);
            let center = add3(p_cor, scale3(bis, r / half_angles[ci].sin()));
            let through = add3(center, scale3(bis, -r));

            if dist3(cur_pt, t_in) > 0.2 {
                let r_line = run_cmd(
                    "sketch.line3d",
                    json!({ "points": [[cur_pt[0], cur_pt[1], cur_pt[2]], [t_in[0], t_in[1], t_in[2]]] }),
                )?;
                push_created_wire(&r_line, &mut wire_ids);
            }
            let r_arc = run_cmd(
                "sketch.arc3d",
                json!({
                    "start": [t_in[0], t_in[1], t_in[2]],
                    "through": [through[0], through[1], through[2]],
                    "end": [t_out[0], t_out[1], t_out[2]]
                }),
            )?;
            push_created_wire(&r_arc, &mut wire_ids);
            elbows_drawn += 1;
            cur_pt = t_out;
        } else {
            if dist3(cur_pt, p_cor) > 0.2 {
                let r_line = run_cmd(
                    "sketch.line3d",
                    json!({ "points": [[cur_pt[0], cur_pt[1], cur_pt[2]], [p_cor[0], p_cor[1], p_cor[2]]] }),
                )?;
                push_created_wire(&r_line, &mut wire_ids);
            }
            cur_pt = p_cor;
        }
    }

    let last_pt = *pts.last().unwrap();
    if dist3(cur_pt, last_pt) > 0.2 {
        let r_line = run_cmd(
            "sketch.line3d",
            json!({ "points": [[cur_pt[0], cur_pt[1], cur_pt[2]], [last_pt[0], last_pt[1], last_pt[2]]] }),
        )?;
        push_created_wire(&r_line, &mut wire_ids);
    }

    Ok((wire_ids, elbows_drawn))
}

fn find_timeline_position(feat_id: u64) -> Option<usize> {
    let doc = run_cmd("document.inspect", json!({})).ok()?;
    let tl = doc.get("timeline")?.as_array()?;
    tl.iter()
        .position(|t| t.get("id").and_then(|v| v.as_u64()) == Some(feat_id))
}

/// 스케치에 새로 추가되어 기존 끝점에 연결된 선분(비구성 선분)들을 끝점 연결 순서로 자동 흡수합니다.
fn absorb_connected_2d_curves(geom: &Sketch2dGeometry, current_ids: &[String]) -> Vec<String> {
    let mut chain = orient_2d_chain(geom, current_ids);
    if chain.is_empty() {
        return current_ids.to_vec();
    }
    let mut used: HashSet<&str> = chain.iter().map(|(c, _, _)| c.id.as_str()).collect();
    let pool: Vec<&Parsed2dCurve> = geom
        .curves
        .iter()
        .filter(|c| !c.construction && !used.contains(c.id.as_str()) && c.link.is_none())
        .collect();
    if pool.is_empty() {
        return chain.iter().map(|(c, _, _)| c.id.clone()).collect();
    }

    loop {
        let mut grew = false;
        let head = chain.first().unwrap().1;
        let tail = chain.last().unwrap().2;

        // tail 뒤에 붙는 선분 탐색
        for c in &pool {
            if used.contains(c.id.as_str()) {
                continue;
            }
            if dist2(tail, c.start_uv) <= 1.5 {
                chain.push((c, c.start_uv, c.end_uv));
                used.insert(c.id.as_str());
                grew = true;
                break;
            } else if dist2(tail, c.end_uv) <= 1.5 {
                chain.push((c, c.end_uv, c.start_uv));
                used.insert(c.id.as_str());
                grew = true;
                break;
            }
        }
        if grew {
            continue;
        }
        // head 앞에 붙는 선분 탐색
        for c in &pool {
            if used.contains(c.id.as_str()) {
                continue;
            }
            if dist2(head, c.end_uv) <= 1.5 {
                chain.insert(0, (c, c.start_uv, c.end_uv));
                used.insert(c.id.as_str());
                grew = true;
                break;
            } else if dist2(head, c.start_uv) <= 1.5 {
                chain.insert(0, (c, c.end_uv, c.start_uv));
                used.insert(c.id.as_str());
                grew = true;
                break;
            }
        }
        if !grew {
            break;
        }
    }

    chain.iter().map(|(c, _, _)| c.id.clone()).collect()
}

fn find_fillet_radius_param(target_r: f64, used_params: &mut HashSet<String>) -> Option<String> {
    let plist = run_cmd("parameters.list", json!({})).ok()?;
    let arr = plist.get("parameters")?.as_array()?;
    let mut best: Option<(f64, String)> = None;
    for p in arr {
        let Some(name) = p.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        if used_params.contains(name) {
            continue;
        }
        let val = p
            .get("value")
            .and_then(|v| v.as_f64())
            .or_else(|| p.get("expression").and_then(parse_diameter_value));
        if let Some(v) = val {
            let err = (v - target_r).abs();
            if err <= 0.15 && best.as_ref().map(|(be, _)| err < *be).unwrap_or(true) {
                best = Some((err, name.to_string()));
            }
        }
    }
    if let Some((_, name)) = best {
        used_params.insert(name.clone());
        Some(name)
    } else {
        None
    }
}

fn extract_fillet_arc_id_edit(res: &Value) -> Option<String> {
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
    res.get("created")
        .and_then(|c| c.get("curves"))
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str())
                .find(|s| s.starts_with('a') || s.starts_with('A'))
                .or_else(|| arr.first().and_then(|x| x.as_str()))
                .map(|s| s.to_string())
        })
}

/// 문서 내 다른 솔리드 바디들 중에서 `pts` 폴리라인의 모든 세그먼트와 일치하는 가이드 바디·모서리 중점 목록을 탐색합니다.
/// (구버전 v0.6.0/v0.7.0 다중 평면 배관을 단일 3D 스케치로 자동 통합할 때도 3축 연동을 보존하기 위함!)
fn find_matching_guide_body_edges(
    pipe_body: &str,
    pts: &[[f64; 3]],
) -> Option<(String, Vec<[f64; 3]>)> {
    if pts.len() < 2 {
        return None;
    }
    let doc = run_cmd("document.inspect", json!({})).ok()?;
    let bodies = doc.get("bodies")?.as_array()?;

    // `[Edge GuideBox]` 태그가 있으면 최우선 후보로 검사
    let mut candidates: Vec<String> = Vec::new();
    if let Some(start) = pipe_body.find("[Edge ") {
        let rest = &pipe_body[start + 6..];
        if let Some(end) = rest.find(']') {
            let hinted = rest[..end].trim();
            if !hinted.is_empty() {
                candidates.push(hinted.to_string());
            }
        }
    }
    for b in bodies {
        if let Some(name) = b.get("name").and_then(|v| v.as_str()) {
            if name != pipe_body
                && !name.starts_with("Pipe ")
                && !name.starts_with("Flange")
                && !name.starts_with("Valve")
                && !name.starts_with("Gasket")
                && !candidates.iter().any(|c| c == name)
            {
                candidates.push(name.to_string());
            }
        }
    }

    for cname in candidates {
        let Ok(me_res) = run_cmd("model.edges", json!({ "body": cname })) else {
            continue;
        };
        let Some(edges) = me_res.get("edges").and_then(|v| v.as_array()) else {
            continue;
        };
        let mut matched_mids: Vec<[f64; 3]> = Vec::with_capacity(pts.len() - 1);
        let mut all_ok = true;
        for si in 0..(pts.len() - 1) {
            let pa = pts[si];
            let pb = pts[si + 1];
            let mut found_mid: Option<[f64; 3]> = None;
            for e in edges {
                let (Some(es), Some(em), Some(ee)) = (
                    e.get("start").and_then(parse_vec3_opt),
                    e.get("mid").and_then(parse_vec3_opt),
                    e.get("end").and_then(parse_vec3_opt),
                ) else {
                    continue;
                };
                let err = (dist3(es, pa) + dist3(ee, pb)).min(dist3(es, pb) + dist3(ee, pa));
                if err <= 2.0 {
                    found_mid = Some(em);
                    break;
                }
            }
            if let Some(mid) = found_mid {
                matched_mids.push(mid);
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok && matched_mids.len() == pts.len() - 1 {
            return Some((cname, matched_mids));
        }
    }
    None
}

/// 열려 있는 3D 스케치(`sketch.edit` 상태) 안에서 `pts`에 `sketch.line3d` + 선택적 `coincident` 구속 +
/// 네이티브 3D `sketch.fillet`을 적용해 모든 코너(평면 전환 코너 포함)가 연결된 3D 경로와 엘보우 수를 반환합니다.
fn draw_3d_filleted_lines_in_open_sketch(
    pts: &[[f64; 3]],
    desired_radii: &[Option<f64>],
    linked_refs: Option<&[String]>,
) -> Result<(Vec<String>, usize), PluginError> {
    if pts.len() < 2 {
        return Err(invalid_input(
            "path_selection",
            tr_ep!("3D 경로 꼭짓점이 2개 미만입니다.", "3D route requires at least 2 vertices."),
        ));
    }
    let line_res = run_cmd("sketch.line3d", json!({ "points": pts }))?;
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

    let n_seg = pts.len() - 1;
    if drawn_wires.len() != n_seg {
        return draw_3d_elbow_wires(pts, desired_radii);
    }

    let is_closed = n_seg >= 3 && dist3(*pts.first().unwrap(), *pts.last().unwrap()) <= 1.5;

    if let Some(lrefs) = linked_refs {
        if lrefs.len() == pts.len() {
            let _ = run_cmd(
                "sketch.constraint.coincident",
                json!({ "a": format!("{}.start", drawn_wires[0]), "b": lrefs[0] }),
            );
            let end_count = if is_closed { n_seg - 1 } else { n_seg };
            for k in 0..end_count {
                let _ = run_cmd(
                    "sketch.constraint.coincident",
                    json!({ "a": format!("{}.end", drawn_wires[k]), "b": lrefs[k + 1] }),
                );
            }
        }
    }

    let seg_lens: Vec<f64> = (0..n_seg).map(|k| dist3(pts[k], pts[k + 1])).collect();
    let n_cor = if is_closed { n_seg } else { n_seg.saturating_sub(1) };
    let mut fillet_arcs: Vec<Option<String>> = vec![None; n_cor];
    let mut elbows_drawn = 0usize;

    for (ci, slot) in fillet_arcs.iter_mut().enumerate() {
        if let Some(req_r) = desired_radii.get(ci).copied().flatten() {
            let max_r = (seg_lens[ci].min(seg_lens[(ci + 1) % n_seg]) * 0.45).max(1.0);
            let eff_r = req_r.min(max_r);
            if eff_r < req_r - 0.5 {
                log::log(
                    Level::Warn,
                    &tr_ep!(
                        format!("3D 코너 #{} 인접 직선 길이 제약으로 엘보우 반경을 {:.1}mm → {:.1}mm로 안전 보정했습니다.", ci + 1, req_r, eff_r),
                        format!("Clamped 3D corner #{} elbow radius {:.1}mm → {:.1}mm to fit adjacent leg lengths.", ci + 1, req_r, eff_r)
                    ),
                );
            }
            if let Ok(fres) = run_cmd(
                "sketch.fillet",
                json!({
                    "a": drawn_wires[ci],
                    "b": drawn_wires[(ci + 1) % n_seg],
                    "radius": eff_r
                }),
            ) {
                if let Some(aid) = extract_fillet_arc_id_edit(&fres) {
                    *slot = Some(aid);
                    elbows_drawn += 1;
                }
            }
        }
    }

    let mut ordered: Vec<String> = Vec::with_capacity(n_seg + elbows_drawn);
    for (k, wid) in drawn_wires.iter().enumerate() {
        ordered.push(wid.clone());
        if k < n_cor {
            if let Some(ref aid) = fillet_arcs[k] {
                ordered.push(aid.clone());
            }
        }
    }
    Ok((ordered, elbows_drawn))
}

/// 단일 2D 스케치(일반 스케치 또는 `exact_face` 연동 스케치)의 코너 엘보우를 인플레이스로
/// 추가·반경 변경·직각(마이터) 복원하고 갱신된 곡선 ID 목록과 적용된 엘보우 수를 반환합니다.
fn apply_2d_run_elbow_edits(
    sk_id: u64,
    run: &PipeRunInfo,
    desired_corner_radii: &[Option<f64>],
    has_any_revert: bool,
    force_redraw: bool,
) -> Result<(Vec<String>, usize, bool), PluginError> {
    let insp = run_cmd("sketch.inspect", json!({ "sketch": sk_id }))?;
    let geom = Sketch2dGeometry::from_inspect(&insp).ok_or_else(|| {
        PluginError::Trap("Failed to inspect 2D sketch geometry for edit-pipe".into())
    })?;
    let (poly_uv, run_corners, ordered_ids) = analyze_2d_chain(&geom, &run.path_curves, 0, 0);
    if run_corners.is_empty() {
        return Ok((ordered_ids, 0, false));
    }

    // 1) 완전 구속(fully_constrained)된 스케치에서 "기존 엘보우의 반경만 변경"하는 초고속 인플레이스 경로!
    //    (비구속 자유 스케치는 파라미터만 바꾸면 끝점이 이동할 수 있으므로 아래 정밀 재구축으로 끝점 0.00mm 유지)
    let is_fully_constrained = insp
        .get("fully_constrained")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let only_radius_tweaks = is_fully_constrained
        && !has_any_revert
        && !force_redraw
        && !run.uses_linked_curves
        && run_corners.iter().enumerate().all(|(k, c)| {
            matches!(
                (c.existing_radius_mm, desired_corner_radii.get(k).copied().flatten()),
                (Some(_), Some(_)) | (None, None)
            )
        });

    if only_radius_tweaks {
        let mut used_params = HashSet::new();
        let mut all_ok = true;
        let mut changed_count = 0usize;
        for (k, c) in run_corners.iter().enumerate() {
            if let (Some(old_r), Some(req_r)) =
                (c.existing_radius_mm, desired_corner_radii.get(k).copied().flatten())
            {
                let eff_r = req_r.min(c.max_safe_radius_mm);
                if (eff_r - old_r).abs() > 0.05 {
                    if let Some(pname) = find_fillet_radius_param(old_r, &mut used_params) {
                        if run_cmd(
                            "parameters.change",
                            json!({ "name": pname, "expression": format!("{eff_r:.3} mm") }),
                        )
                        .is_ok()
                        {
                            changed_count += 1;
                            continue;
                        }
                    }
                    all_ok = false;
                    break;
                }
            }
        }
        if all_ok {
            let final_elbows = desired_corner_radii.iter().filter(|r| r.is_some()).count();
            return Ok((ordered_ids, final_elbows, changed_count > 0));
        }
    }

    // 2) 기존 직각 코너에만 새 필렛을 추가하는 초간단 인플레이스 경로 (비연동 일반 2D 스케치 / 이미 트레이스된 스케치)
    let only_add_new_fillets = !has_any_revert
        && !force_redraw
        && !run.uses_linked_curves
        && run_corners.iter().enumerate().all(|(k, c)| {
            match (c.existing_radius_mm, desired_corner_radii.get(k).copied().flatten()) {
                (None, Some(_)) => true,
                (None, None) => true,
                (Some(old_r), Some(new_r)) => (old_r - new_r.min(c.max_safe_radius_mm)).abs() <= 0.1,
                _ => false,
            }
        });

    if only_add_new_fillets {
        run_cmd("sketch.edit", json!({ "sketch": sk_id }))?;
        let mut new_arcs: HashMap<usize, String> = HashMap::new();
        for (k, c) in run_corners.iter().enumerate() {
            if c.existing_radius_mm.is_none() {
                if let Some(req_r) = desired_corner_radii.get(k).copied().flatten() {
                    let eff_r = req_r.min(c.max_safe_radius_mm);
                    if eff_r < req_r - 0.5 {
                        log::log(
                            Level::Warn,
                            &tr_ep!(
                                format!("코너 #{} 직선 길이 제약으로 엘보우 반경을 {:.1}mm → {:.1}mm로 안전 보정했습니다.", k + 1, req_r, eff_r),
                                format!("Clamped corner #{} elbow radius {:.1}mm → {:.1}mm to fit leg lengths.", k + 1, req_r, eff_r)
                            ),
                        );
                    }
                    if let Ok(fres) = run_cmd(
                        "sketch.fillet",
                        json!({ "a": c.line_a, "b": c.line_b, "radius": eff_r }),
                    ) {
                        if let Some(aid) = extract_fillet_arc_id_edit(&fres) {
                            new_arcs.insert(k, aid);
                        }
                    }
                }
            }
        }
        let _ = run_cmd("sketch.finish", json!({}));

        if !new_arcs.is_empty() {
            // 기존 ordered_ids의 각 (line_a, line_b) 사이에 새 arc_id 삽입
            let mut rebuilt: Vec<String> = Vec::with_capacity(ordered_ids.len() + new_arcs.len());
            for idx in 0..ordered_ids.len() {
                rebuilt.push(ordered_ids[idx].clone());
                if idx + 1 < ordered_ids.len() {
                    for (k, c) in run_corners.iter().enumerate() {
                        if ordered_ids[idx] == c.line_a && ordered_ids[idx + 1] == c.line_b {
                            if let Some(aid) = new_arcs.get(&k) {
                                rebuilt.push(aid.clone());
                            }
                        }
                    }
                }
            }
            let total_elbows = run_corners
                .iter()
                .enumerate()
                .filter(|(k, c)| c.existing_radius_mm.is_some() || new_arcs.contains_key(k))
                .count();
            return Ok((rebuilt, total_elbows, true));
        }
        let existing_elbows = run_corners
            .iter()
            .filter(|c| c.existing_radius_mm.is_some())
            .count();
        return Ok((ordered_ids, existing_elbows, false));
    }

    // 3) 범용 깨끗한 재구축 경로:
    //    - 마이터 복원(revert_miter), 기존 필렛 반경 변경+추가 혼합, 또는 exact_face 링크 곡선(j1)에 최초 엘보우 추가!
    //    - exact_face 스케치인 경우 원본 j1 링크 곡선은 그대로 보존하고, 새 선분에 sketch.constraint.collinear를
    //      자동 구속해 3축 가이드 바디 리사이즈 연동을 100% 유지합니다!
    if poly_uv.len() < 2 {
        return Ok((ordered_ids, 0, false));
    }

    // exact_face 스케치라면 폴리라인 각 세그먼트에 대응하는 원본 링크(j1) 선분 ID 찾기
    let linked_match: Vec<Option<String>> = if run.is_exact_face_assoc {
        (0..(poly_uv.len() - 1))
            .map(|si| {
                let ps = poly_uv[si];
                let pe = poly_uv[si + 1];
                geom.curves
                    .iter()
                    .find(|c| {
                        c.link.is_some()
                            && c.ctype == "line"
                            && ((dist2(c.start_uv, ps) + dist2(c.end_uv, pe) < 2.0)
                                || (dist2(c.start_uv, pe) + dist2(c.end_uv, ps) < 2.0))
                    })
                    .map(|c| c.id.clone())
            })
            .collect()
    } else {
        vec![None; poly_uv.len() - 1]
    };

    // 기존 비링크 곡선만 삭제(exact_face 링크 곡선 j1은 절대 삭제하지 않음!)
    let to_delete: Vec<String> = ordered_ids
        .iter()
        .filter(|cid| {
            geom.curves
                .iter()
                .any(|c| c.id == **cid && c.link.is_none())
        })
        .cloned()
        .collect();

    run_cmd("sketch.edit", json!({ "sketch": sk_id }))?;
    if !to_delete.is_empty() {
        let _ = run_cmd("sketch.delete", json!({ "entities": to_delete }));
    }

    // 만약 exact_face 스케치에서 "모든 코너를 마이터로 복원"하고 모든 세그먼트에 원본 링크(j1)가 존재하면
    // 새 선분을 그릴 필요 없이 원본 링크 곡선(j1)으로 바로 복귀!
    let all_miter = desired_corner_radii.iter().all(|r| r.is_none());
    if all_miter && run.is_exact_face_assoc && linked_match.iter().all(|m| m.is_some()) {
        let _ = run_cmd("sketch.finish", json!({}));
        let linked_ids: Vec<String> = linked_match.into_iter().flatten().collect();
        return Ok((linked_ids, 0, true));
    }

    let line_res = run_cmd("sketch.line", json!({ "points": poly_uv }))?;
    let new_lines: Vec<String> = line_res
        .get("created")
        .and_then(|c| c.get("curves"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    if new_lines.len() != poly_uv.len() - 1 {
        let _ = run_cmd("sketch.finish", json!({}));
        return Ok((ordered_ids, 0, false));
    }

    // exact_face 스케치: 새 선분들을 원본 링크(j1)에 Collinear 구속해 3축 가이드 바디 연동 100% 유지!
    for (nl, orig_opt) in new_lines.iter().zip(linked_match.iter()) {
        if let Some(orig_id) = orig_opt {
            let _ = run_cmd(
                "sketch.constraint.collinear",
                json!({ "a": nl, "b": orig_id }),
            );
        }
    }

    let mut fillet_arcs: Vec<Option<String>> = vec![None; new_lines.len().saturating_sub(1)];
    let mut elbows_applied = 0usize;
    for (k, slot) in fillet_arcs.iter_mut().enumerate() {
        if let Some(req_r) = desired_corner_radii.get(k).copied().flatten() {
            let max_r = run_corners
                .get(k)
                .map(|c| c.max_safe_radius_mm)
                .unwrap_or(req_r);
            let eff_r = req_r.min(max_r);
            if let Ok(fres) = run_cmd(
                "sketch.fillet",
                json!({ "a": new_lines[k], "b": new_lines[k + 1], "radius": eff_r }),
            ) {
                if let Some(aid) = extract_fillet_arc_id_edit(&fres) {
                    *slot = Some(aid);
                    elbows_applied += 1;
                }
            }
        }
    }
    let _ = run_cmd("sketch.finish", json!({}));

    let mut final_curves: Vec<String> = Vec::with_capacity(new_lines.len() + elbows_applied);
    for (k, lid) in new_lines.iter().enumerate() {
        final_curves.push(lid.clone());
        if let Some(Some(aid)) = fillet_arcs.get(k) {
            final_curves.push(aid.clone());
        }
    }
    Ok((final_curves, elbows_applied, true))
}

/// `edit-pipe` 메인 실행 엔트리 (v0.7.0)
pub fn edit_pipe_entry(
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
                tr_ep!(
                    "수정할 기존 배관의 면, 모서리 또는 바디를 뷰포트에서 선택해 주세요.",
                    "Please select a face, edge, or body of an existing pipe in the viewport."
                ),
            )
        })?;

    let (mut pipe, click_pt) = discover_pipe_from_selection(sel)?;

    // 1) 규격(DN / SCH) 변경 여부 산출
    let spec_action = p.spec_action.as_deref().unwrap_or("keep");
    let (target_std, target_dn, target_sch, target_od, target_id, spec_changed) =
        if spec_action == "update" {
            let std = parse_standard(&p.standard)?;
            let dn = parse_dn("dn", &p.dn, "50")?;
            let (sch_field, sch) = resolve_schedule(std, p);
            let ps = find_pipe(std, dn, sch).ok_or_else(|| {
                invalid_input(
                    sch_field,
                    tr_ep!(
                        format!("선택한 규격({std:?} DN{dn} SCH {sch})이 데이터베이스에 없습니다."),
                        format!("Selected pipe spec ({std:?} DN{dn} SCH {sch}) not found.")
                    ),
                )
            })?;
            (std, dn, ps.sch.to_string(), ps.od, ps.id(), true)
        } else {
            let fallback_id = pipe.id_mm.unwrap_or_else(|| {
                find_pipe_default(pipe.detected_std, pipe.detected_dn)
                    .map(|ps| ps.id())
                    .unwrap_or((pipe.od_mm - 7.0).max(4.0))
            });
            (
                pipe.detected_std,
                pipe.detected_dn,
                find_pipe_default(pipe.detected_std, pipe.detected_dn)
                    .map(|ps| ps.sch.to_string())
                    .unwrap_or_else(|| "SPP".to_string()),
                pipe.od_mm,
                fallback_id,
                false,
            )
        };

    // 2) 경로 수정 모드 (`keep` | `absorb_connected` | `replace_path`)
    let path_edit_mode = p.path_edit_mode.as_deref().unwrap_or("keep");
    let mut path_replaced = false;
    let mut absorbed_curves = 0usize;

    if path_edit_mode == "replace_path" {
        if let Some(new_sel) = p.new_path_selection.as_ref().filter(|v| !v.is_empty()) {
            let new_path = resolve_path_selection(new_sel, "new_path_selection")?;
            match new_path {
                ResolvedPath::Sketch { sketch, curves } => {
                    let ordered = reorder_connected_curves(&curves);
                    // sketch ID 조회
                    let doc = run_cmd("document.inspect", json!({}))?;
                    let target_sk_id = sketch.as_u64().or_else(|| {
                        let sname = sketch.as_str()?;
                        doc.get("sketches")?.as_array()?.iter().find_map(|s| {
                            if s.get("name").and_then(|v| v.as_str()) == Some(sname) {
                                s.get("id").and_then(|v| v.as_u64())
                            } else {
                                None
                            }
                        })
                    });
                    if let Some(sk_id) = target_sk_id {
                        // 다중 평면 잔여 피처가 있으면 정리 후 run[0]을 새 스케치로 재연결
                        cleanup_extra_multiface_runs(&pipe)?;
                        let mut outer_set = json!({ "path_sketch": sk_id, "path": ordered });
                        if spec_changed {
                            outer_set["diameter"] = json!(target_od);
                        }
                        run_cmd(
                            "timeline.edit",
                            json!({ "feature": pipe.runs[0].outer_feat_id, "set": outer_set }),
                        )?;
                        if let Some(bf_id) = pipe.runs[0].bore_feat_id {
                            let mut bore_set = json!({ "path_sketch": sk_id, "path": ordered });
                            if spec_changed {
                                bore_set["diameter"] = json!(target_id);
                            }
                            run_cmd(
                                "timeline.edit",
                                json!({ "feature": bf_id, "set": bore_set }),
                            )?;
                        }
                        path_replaced = true;
                        pipe = discover_pipe_by_body(&pipe.body_name)?;
                    }
                }
                ResolvedPath::Edges { body: _, edges } => {
                    // 새 3D 모서리 체인의 꼭짓점 추출 → 아래 3D 경로 변환으로 깔끔히 재구축
                    let mut new_poly: Vec<[f64; 3]> = Vec::new();
                    for (ei, e) in edges.iter().enumerate() {
                        if let (Some(s), Some(t)) = (e.start, e.end) {
                            let (a, b) = if e.reversed_in_chain { (t, s) } else { (s, t) };
                            if ei == 0 {
                                new_poly.push(a);
                            }
                            new_poly.push(b);
                        }
                    }
                    if new_poly.len() >= 2 {
                        pipe.polyline_3d = new_poly;
                        path_replaced = true;
                    }
                }
            }
        }
    } else if path_edit_mode == "absorb_connected" && pipe.runs.len() == 1 {
        if let Some(sk_id) = pipe.runs[0].path_sketch_id {
            if !pipe.runs[0].is_3d_sketch {
                if let Ok(insp) = run_cmd("sketch.inspect", json!({ "sketch": sk_id })) {
                    if let Some(geom) = Sketch2dGeometry::from_inspect(&insp) {
                        let extended =
                            absorb_connected_2d_curves(&geom, &pipe.runs[0].path_curves);
                        if extended.len() > pipe.runs[0].path_curves.len() {
                            absorbed_curves = extended.len() - pipe.runs[0].path_curves.len();
                            let mut oset = json!({ "path": extended });
                            if spec_changed {
                                oset["diameter"] = json!(target_od);
                            }
                            run_cmd(
                                "timeline.edit",
                                json!({ "feature": pipe.runs[0].outer_feat_id, "set": oset }),
                            )?;
                            if let Some(bf_id) = pipe.runs[0].bore_feat_id {
                                let mut bset = json!({ "path": extended });
                                if spec_changed {
                                    bset["diameter"] = json!(target_id);
                                }
                                run_cmd(
                                    "timeline.edit",
                                    json!({ "feature": bf_id, "set": bset }),
                                )?;
                            }
                            pipe = discover_pipe_by_body(&pipe.body_name)?;
                        }
                    }
                }
            }
        }
    }

    // 3) 엘보우 수정 모드 결정 및 적용
    let elbow_action = p.elbow_action.as_deref().unwrap_or("apply_all");
    let rad_mode = p.pipe_elbow_radius.as_deref().unwrap_or("lr");
    let custom_r = p.custom_elbow_radius;

    // 최근접 코너 인덱스 산출 (`nearest_corner`용)
    let nearest_corner_idx: Option<usize> = if let Some(cp) = click_pt {
        pipe.corners
            .iter()
            .min_by(|a, b| {
                dist3(a.vertex_3d, cp)
                    .partial_cmp(&dist3(b.vertex_3d, cp))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|c| c.global_idx)
    } else {
        pipe.corners.first().map(|c| c.global_idx)
    };

    let mut elbows_total = 0usize;
    let mut converted_to_3d = false;
    let mut still_associative_3d = pipe.is_associative;
    let mut edited_features = 0usize;

    // 다중 평면 배관(구버전 v0.6.0/v0.7.0 등 평면 전환 끊김이 있는 배관)에서 엘보우를 적용/수정하면
    // 자동으로 단일 연속 3D 스케치(가능하면 가이드 바디 3축 연동 유지!)로 통합 치유합니다.
    let has_disconnected_3d_corners =
        pipe.runs.len() >= 2 || pipe.corners.iter().any(|c| c.is_3d_transition);
    let force_3d_rebuild = elbow_action == "convert_3d_all_elbows"
        || (path_replaced && pipe.runs[0].path_sketch_id.is_none())
        || (pipe.is_3d_sketch_pipe && elbow_action != "keep")
        || (has_disconnected_3d_corners && elbow_action != "keep");

    if force_3d_rebuild {
        // === 단일 연속 3D 스케치 기반 전 코너 엘보우 편집/치유 (가이드 바디 3축 연동 자동 보존!) ===
        let n_cor = pipe.polyline_3d.len().saturating_sub(2);
        let mut desired_3d: Vec<Option<f64>> = vec![None; n_cor];
        for (ci, slot) in desired_3d.iter_mut().enumerate() {
            let cur_r = pipe.corners.get(ci).and_then(|c| c.existing_radius_mm);
            *slot = match elbow_action {
                "revert_miter" => None,
                "nearest_corner" => {
                    if Some(ci) == nearest_corner_idx {
                        resolve_single_elbow_radius(rad_mode, target_dn, custom_r)
                    } else {
                        cur_r
                    }
                }
                "per_corner" => {
                    let (cm, cr) = resolve_per_corner_mode(p, ci + 1);
                    if cm == "keep" {
                        cur_r
                    } else {
                        resolve_single_elbow_radius(cm, target_dn, cr.or(custom_r))
                    }
                }
                "keep" => cur_r,
                _ => resolve_single_elbow_radius(rad_mode, target_dn, custom_r),
            };
        }

        if pipe.owner_comp_id > 0 {
            let _ = run_cmd("component.activate", json!({ "component": pipe.owner_comp_id }));
        }
        cleanup_extra_multiface_runs(&pipe)?;

        let primary_outer_id = pipe.runs[0].outer_feat_id;
        let primary_bore_id = pipe.runs[0].bore_feat_id;

        let (sk3d_id, wire_ids, drawn_elbows, assoc_kept) = if pipe.is_3d_sketch_pipe
            && pipe.runs[0].path_sketch_id.is_some()
        {
            // 이미 단일 3D 스케치 배관이면 해당 3D 스케치를 그 자리에서 수정 (링크 construction 참조 보존!)
            let sid = pipe.runs[0].path_sketch_id.unwrap();
            let insp = run_cmd("sketch.inspect", json!({ "sketch": sid }))?;
            let linked_refs_opt: Option<Vec<String>> = pipe
                .polyline_3d
                .iter()
                .map(|&pt| find_linked_3d_vertex_ref(&insp, pt))
                .collect();

            // 비링크(drawn) 와이어(w*)만 삭제 (원본 construction 링크 j*는 그대로 보존, 가상 코너 q*는 자동 정리됨)
            let non_linked_wires: Vec<String> = insp
                .get("wires")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter(|w| w.get("link").and_then(|l| l.as_str()).is_none())
                        .filter_map(|w| w.get("id").and_then(|v| v.as_str()))
                        .filter(|id| id.starts_with('w'))
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default();

            run_cmd("sketch.edit", json!({ "sketch": sid }))?;
            if !non_linked_wires.is_empty() {
                let _ = run_cmd("sketch.delete", json!({ "entities": non_linked_wires }));
            }
            let (wids, cnt) = draw_3d_filleted_lines_in_open_sketch(
                &pipe.polyline_3d,
                &desired_3d,
                linked_refs_opt.as_deref(),
            )?;
            let _ = run_cmd("sketch.finish", json!({}));
            (sid, wids, cnt, linked_refs_opt.is_some())
        } else {
            // 기존 다중 평면 배관 또는 2D 배관을 단일 3D 스케치로 통합 업그레이드!
            // 가이드 바디 모서리와 일치하면 sketch.include_3d(construction=true) + coincident로 3축 연동까지 보존!
            let guide_match = if elbow_action != "convert_3d_all_elbows" || pipe.is_associative {
                find_matching_guide_body_edges(&pipe.body_name, &pipe.polyline_3d)
            } else {
                None
            };

            let roll_pos = find_timeline_position(primary_outer_id).unwrap_or(0);
            run_cmd("timeline.roll_to", json!({ "position": roll_pos }))?;
            let sk_name = unique_root_prefix(&format!("{} Path3D", pipe.body_name), &[]);
            let created_sk = run_cmd("sketch.create3d", json!({ "name": sk_name }))?;
            let sid = created_sk
                .get("sketch")
                .and_then(|v| v.as_u64())
                .ok_or_else(|| PluginError::Trap("sketch.create3d returned no sketch id".into()))?;

            let mut linked_refs_opt: Option<Vec<String>> = None;
            if let Some((ref gbody, ref mids)) = guide_match {
                let refs: Vec<Value> = mids
                    .iter()
                    .map(|m| json!({ "edge": [m[0], m[1], m[2]], "body": gbody }))
                    .collect();
                if run_cmd(
                    "sketch.include_3d",
                    json!({ "refs": refs, "construction": true }),
                )
                .is_ok()
                {
                    let _ = run_cmd("sketch.finish", json!({}));
                    if let Ok(insp) = run_cmd("sketch.inspect", json!({ "sketch": sid })) {
                        linked_refs_opt = pipe
                            .polyline_3d
                            .iter()
                            .map(|&pt| find_linked_3d_vertex_ref(&insp, pt))
                            .collect();
                    }
                    let _ = run_cmd("sketch.edit", json!({ "sketch": sid }));
                }
            }

            let (wids, cnt) = draw_3d_filleted_lines_in_open_sketch(
                &pipe.polyline_3d,
                &desired_3d,
                linked_refs_opt.as_deref(),
            )?;
            let _ = run_cmd("sketch.finish", json!({}));
            run_cmd("timeline.roll_to", json!({}))?;
            hide_browser_items(&[&sk_name]);
            (sid, wids, cnt, linked_refs_opt.is_some())
        };

        // Primary Outer & Bore 피처를 새 3D 스케치로 인플레이스 연결!
        let mut oset = json!({ "path_sketch": sk3d_id, "path": wire_ids });
        if spec_changed {
            oset["diameter"] = json!(target_od);
        }
        run_cmd(
            "timeline.edit",
            json!({ "feature": primary_outer_id, "set": oset }),
        )?;
        edited_features += 1;

        if let Some(bf_id) = primary_bore_id {
            let mut bset = json!({ "path_sketch": sk3d_id, "path": wire_ids });
            if spec_changed {
                bset["diameter"] = json!(target_id);
            }
            run_cmd("timeline.edit", json!({ "feature": bf_id, "set": bset }))?;
            edited_features += 1;
        }
        if pipe.owner_comp_id > 0 {
            let _ = run_cmd(
                "component.hide_history",
                json!({ "component": pipe.owner_comp_id }),
            );
            let _ = run_cmd("component.activate", json!({ "component": 0 }));
        }

        elbows_total = drawn_elbows;
        converted_to_3d = !pipe.is_3d_sketch_pipe;
        still_associative_3d = assoc_kept;
    } else {
        // === 일반 2D 스케치 & v0.6.0 3축 연동 가이드 바디 배관 인플레이스 수정 ===
        if pipe.owner_comp_id > 0 {
            let _ = run_cmd("component.activate", json!({ "component": pipe.owner_comp_id }));
        }

        for (r_idx, run) in pipe.runs.iter().enumerate() {
            let run_corners: Vec<&CornerSummary> = pipe
                .corners
                .iter()
                .filter(|c| !c.is_3d_transition && c.run_idx == r_idx)
                .collect();

            let mut new_path_opt: Option<Vec<String>> = None;

            if elbow_action != "keep" && !run_corners.is_empty() {
                if let Some(sk_id) = run.path_sketch_id {
                    let mut desired: Vec<Option<f64>> = Vec::with_capacity(run_corners.len());
                    let mut has_revert = false;
                    let mut any_delta = false;

                    for c in &run_corners {
                        let target_r = match elbow_action {
                            "revert_miter" => None,
                            "nearest_corner" => {
                                if Some(c.global_idx) == nearest_corner_idx {
                                    resolve_single_elbow_radius(rad_mode, target_dn, custom_r)
                                } else {
                                    c.existing_radius_mm
                                }
                            }
                            "per_corner" => {
                                let (cm, cr) = resolve_per_corner_mode(p, c.global_idx + 1);
                                if cm == "keep" {
                                    c.existing_radius_mm
                                } else {
                                    resolve_single_elbow_radius(cm, target_dn, cr.or(custom_r))
                                }
                            }
                            _ => resolve_single_elbow_radius(rad_mode, target_dn, custom_r),
                        };

                        if c.existing_radius_mm.is_some() && target_r.is_none() {
                            has_revert = true;
                        }
                        if match (c.existing_radius_mm, target_r) {
                            (None, None) => false,
                            (Some(a), Some(b)) => (a - b.min(c.max_safe_radius_mm)).abs() > 0.1,
                            _ => true,
                        } {
                            any_delta = true;
                        }
                        desired.push(target_r);
                    }

                    if any_delta {
                        let (updated_curves, run_elbows, changed) = apply_2d_run_elbow_edits(
                            sk_id, run, &desired, has_revert, false,
                        )?;
                        elbows_total += run_elbows;
                        if changed {
                            new_path_opt = Some(updated_curves);
                        }
                    } else {
                        elbows_total += run_corners
                            .iter()
                            .filter(|c| c.existing_radius_mm.is_some())
                            .count();
                    }
                }
            } else {
                elbows_total += run_corners
                    .iter()
                    .filter(|c| c.existing_radius_mm.is_some())
                    .count();
            }

            // Outer & Bore `timeline.edit` 적용 (경로 갱신 + 직경 변경 동시 처리!)
            if new_path_opt.is_some() || spec_changed {
                let mut oset = serde_json::Map::new();
                if let Some(ref np) = new_path_opt {
                    oset.insert("path".into(), json!(np));
                }
                if spec_changed {
                    oset.insert("diameter".into(), json!(target_od));
                }
                run_cmd(
                    "timeline.edit",
                    json!({ "feature": run.outer_feat_id, "set": Value::Object(oset) }),
                )?;
                edited_features += 1;

                if let Some(bf_id) = run.bore_feat_id {
                    let mut bset = serde_json::Map::new();
                    if let Some(ref np) = new_path_opt {
                        bset.insert("path".into(), json!(np));
                    }
                    if spec_changed {
                        bset.insert("diameter".into(), json!(target_id));
                    }
                    run_cmd(
                        "timeline.edit",
                        json!({ "feature": bf_id, "set": Value::Object(bset) }),
                    )?;
                    edited_features += 1;
                }
            }
        }

        if pipe.owner_comp_id > 0 {
            let _ = run_cmd(
                "component.hide_history",
                json!({ "component": pipe.owner_comp_id }),
            );
            let _ = run_cmd("component.activate", json!({ "component": 0 }));
        }
    }

    // 4) 재질(PBR) & BOM 메타데이터 갱신
    lib_ctx.apply_material_to_body(&pipe.body_name)?;
    if pipe.owner_comp_id > 0 && (spec_changed || lib_ctx.material_name().is_some()) {
        let std_str = if target_std == Standard::Ks { "KS" } else { "ASME" };
        let std_code = if target_std == Standard::Ks {
            "KS D 3507 (SPP)"
        } else {
            "ASME B36.10"
        };
        let pn = format!("Pipe-{std_str}-DN{target_dn}-SCH{target_sch}");
        let desc = format!("Pipe {std_str} DN{target_dn} SCH{target_sch} ({std_code})");
        let mut props = json!({
            "standard": std_code,
            "category": tr_ep!("배관", "Pipe")
        });
        if let (Some(mat), Some(map)) = (lib_ctx.material_name(), props.as_object_mut()) {
            map.insert("material".into(), json!(mat));
        }
        let _ = run_cmd(
            "component.metadata.set",
            json!({
                "component": pipe.owner_comp_id,
                "part_number": pn,
                "description": desc,
                "properties": props
            }),
        );
    }

    // 5) B안: 수정된 배관 끝단에 강체 조인트 연동 플랜지 사후 추가 (`add_end_flange`)
    let mut start_flange_ok = false;
    let mut end_flange_ok = false;
    let mut joints_created = 0usize;
    let mut created_flanges: Vec<String> = Vec::new();

    if p.add_end_flange.unwrap_or(false) && pipe.polyline_3d.len() >= 2 {
        let (side_start, side_end) = match p.end_flange_sides.as_deref() {
            Some("start") => (true, false),
            Some("end") => (false, true),
            _ => (true, true),
        };
        let gap = p.gasket_gap.unwrap_or(0.0).max(0.0);
        let p_start = pipe.polyline_3d[0];
        let p_start_next = pipe.polyline_3d[1];
        let p_end = *pipe.polyline_3d.last().unwrap();
        let p_end_prev = pipe.polyline_3d[pipe.polyline_3d.len() - 2];

        let mut flg_params = p.clone();
        flg_params.standard = Some(if target_std == Standard::Ks { "ks" } else { "asme" }.to_string());
        flg_params.dn = Some(target_dn.to_string());

        if side_start {
            if let Some(inward) = norm3(sub3(p_start_next, p_start)) {
                let (_, s_ftype, s_facing, _) =
                    resolve_end_flange_spec(target_std, target_dn, &flg_params, true)?;
                let s_anchor = PathAnchor::OriginNormal {
                    origin: p_start,
                    normal: inward,
                };
                let prefix =
                    unique_root_prefix(&format!("{} FlangeStart", pipe.body_name), &[]);
                let (bname, f_occ) = attach_flange_on_path_end_placed(
                    target_std,
                    target_dn,
                    &flg_params,
                    &s_ftype,
                    &s_facing,
                    &s_anchor,
                    1.0,
                    gap,
                    target_id,
                    None,
                    &prefix,
                    lib_ctx.is_preview,
                    lib_ctx,
                )?;
                created_flanges.push(bname);
                if !lib_ctx.is_preview {
                    if let Some(fo) = f_occ {
                        let fp = find_pipe_end_face_point(&pipe.body_name, p_start, Some(inward));
                        if create_rigid_joint_on_face(
                            pipe.owner_occ_id,
                            fo,
                            fp,
                            p_start,
                            inward,
                            &format!("{prefix} Rigid"),
                        ) {
                            joints_created += 1;
                        }
                    }
                }
                start_flange_ok = true;
            }
        }

        if side_end {
            if let Some(inward) = norm3(sub3(p_end_prev, p_end)) {
                let (_, e_ftype, e_facing, _) =
                    resolve_end_flange_spec(target_std, target_dn, &flg_params, false)?;
                let e_anchor = PathAnchor::OriginNormal {
                    origin: p_end,
                    normal: inward,
                };
                let prefix = unique_root_prefix(&format!("{} FlangeEnd", pipe.body_name), &[]);
                let (bname, f_occ) = attach_flange_on_path_end_placed(
                    target_std,
                    target_dn,
                    &flg_params,
                    &e_ftype,
                    &e_facing,
                    &e_anchor,
                    1.0,
                    gap,
                    target_id,
                    None,
                    &prefix,
                    lib_ctx.is_preview,
                    lib_ctx,
                )?;
                created_flanges.push(bname);
                if !lib_ctx.is_preview {
                    if let Some(fo) = f_occ {
                        let fp = find_pipe_end_face_point(&pipe.body_name, p_end, Some(inward));
                        if create_rigid_joint_on_face(
                            pipe.owner_occ_id,
                            fo,
                            fp,
                            p_end,
                            inward,
                            &format!("{prefix} Rigid"),
                        ) {
                            joints_created += 1;
                        }
                    }
                }
                end_flange_ok = true;
            }
        }
    }

    let still_associative = still_associative_3d;
    log::log(
        Level::Info,
        &tr_ep!(
            format!(
                "기존 배관 경로 수정 완료: {} (action={elbow_action}, elbows={elbows_total}, 3d_converted={converted_to_3d}, associative={still_associative}, DN{target_dn} OD={target_od:.1}mm, edited_features={edited_features}, absorbed={absorbed_curves}, flanges={start_flange_ok}/{end_flange_ok})",
                pipe.body_name
            ),
            format!(
                "Edited existing pipe route: {} (action={elbow_action}, elbows={elbows_total}, 3d_converted={converted_to_3d}, associative={still_associative}, DN{target_dn} OD={target_od:.1}mm, edited_features={edited_features}, absorbed={absorbed_curves}, flanges={start_flange_ok}/{end_flange_ok})",
                pipe.body_name
            )
        ),
    );

    Ok(json!({
        "status": "ok",
        "entry": "edit-pipe",
        "body": pipe.body_name,
        "elbow_action": elbow_action,
        "elbow_corners": elbows_total,
        "total_corners": pipe.corners.len(),
        "converted_to_3d": converted_to_3d,
        "associative": still_associative,
        "spec_changed": spec_changed,
        "dn": target_dn,
        "od_mm": target_od,
        "id_mm": target_id,
        "edited_features": edited_features,
        "path_replaced": path_replaced,
        "absorbed_curves": absorbed_curves,
        "start_flange": start_flange_ok,
        "end_flange": end_flange_ok,
        "joints_created": joints_created,
        "created_flanges": created_flanges,
        "material": lib_ctx.material_name()
    })
    .to_string())
}

/// 다중 평면 배관(`runs.len() >= 2`)을 단일 스케치/3D 스케치로 전환할 때
/// `runs[1..]`의 보조 Leg/Bore 피처와 Join Combine만 깔끔히 제거하고
/// `Bore` Combine 피처가 존재하면 `tools: [runs[0].bore_body_name]`으로 유지합니다.
fn cleanup_extra_multiface_runs(pipe: &DiscoveredPipe) -> Result<(), PluginError> {
    if pipe.runs.len() <= 1 && pipe.join_combine_ids.is_empty() {
        return Ok(());
    }
    // Bore Combine이 여러 BoreTool을 참조하고 있다면 먼저 BoreTool1만 남도록 수정!
    if let (Some(bc_id), Some(ref b0_name)) = (pipe.bore_combine_id, &pipe.runs[0].bore_body_name) {
        let _ = run_cmd(
            "timeline.edit",
            json!({ "feature": bc_id, "set": { "tools": [b0_name] } }),
        );
    }
    let mut del_ids: Vec<u64> = Vec::new();
    del_ids.extend(pipe.join_combine_ids.iter().copied());
    for run in pipe.runs.iter().skip(1) {
        del_ids.push(run.outer_feat_id);
        if let Some(bf_id) = run.bore_feat_id {
            del_ids.push(bf_id);
        }
    }
    if !del_ids.is_empty() {
        run_cmd("timeline.delete", json!({ "features": del_ids }))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_intersections_recover_sharp_corners_2d_and_3d() {
        // 2D L-corner trimmed by 76.2mm fillet
        let p = intersect_2d_lines([0.0, 0.0], [223.8, 0.0], [300.0, 76.2], [300.0, 250.0]).unwrap();
        assert!(dist2(p, [300.0, 0.0]) < 1e-6);

        // 3D non-planar corner at (300, 0, 0): incoming along -Z, outgoing along +Y
        let p3 = intersect_3d_lines(
            [300.0, 0.0, 200.0],
            [300.0, 0.0, 76.2],
            [300.0, 76.2, 0.0],
            [300.0, 200.0, 0.0],
        )
        .unwrap();
        assert!(dist3(p3, [300.0, 0.0, 0.0]) < 1e-6);
    }

    #[test]
    fn resolve_single_elbow_radius_covers_modes() {
        assert_eq!(resolve_single_elbow_radius("miter", 50, None), None);
        let lr = resolve_single_elbow_radius("lr", 50, None).unwrap();
        let sr = resolve_single_elbow_radius("sr", 50, None).unwrap();
        assert!((lr - 76.2).abs() <= 1.0);
        assert!((sr - 50.8).abs() <= 1.0);
        assert!((resolve_single_elbow_radius("custom", 50, Some(120.0)).unwrap() - 120.0).abs() < 1e-6);
    }
}
