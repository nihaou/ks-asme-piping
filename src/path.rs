//! 스케치 선분(`sketch_curve`)과 3D 바디 모서리(`edge`, 원형 끝단 림 포함) 통합 경로 해석 모듈 (v0.3.0)
//!
//! - `resolve_path_selection`: 뷰포트 선택 배열을 `ResolvedPath::Sketch` 또는 `ResolvedPath::Edges`로 정규화합니다.
//! - `model.edges`를 조회해 선택한 3D 모서리의 정확한 중점·양끝점을 매칭하고,
//!   다중 모서리 선택 시 클릭 순서와 무관하게 연결 체인 순서 및 방향(`reversed_in_chain`)을 자동 정렬합니다.
//! - 원형 닫힌 모서리(기존 배관 끝단 림)는 `model.faces`와 교차 검증해 중심점·외향 법선(`OriginNormal`)을 추출합니다.

use serde_json::{json, Value};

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
    pub mid: Option<[f64; 3]>,
    pub end: Option<[f64; 3]>,
    pub length: Option<f64>,
    /// 시작점 == 끝점이며 `dist(start, mid) ~= length / PI`인 닫힌 원형 모서리(예: 기존 파이프 끝단 림)
    pub is_circular: bool,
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
    /// 원형 끝단 모서리(파이프 림) 등 중심점과 외향 법선으로 직접 정의되는 평면 기준
    OriginNormal {
        origin: [f64; 3],
        normal: [f64; 3],
    },
}

#[derive(Debug, Clone)]
struct ModelEdgeInfo {
    index: usize,
    start: [f64; 3],
    mid: [f64; 3],
    end: [f64; 3],
    length: f64,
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

fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn norm3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-9 {
        Some([v[0] / len, v[1] / len, v[2] / len])
    } else {
        None
    }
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
    // 각 모서리 끝점의 인접 차수(degree) 계산 → 자유 끝단(degree == 1)이 있으면 거기서 체인을 시작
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

    // 사용자가 첫 번째로 선택한 모서리가 자유 끝단이면 그 모서리를 우선 시작점으로 선택
    let first_idx = if start_candidates.contains(&0) {
        0
    } else if let Some(&cand) = start_candidates.first() {
        cand
    } else {
        0
    };

    let mut used = vec![false; n];
    let mut chain: Vec<ResolvedBodyEdge> = Vec::with_capacity(n);

    // 첫 모서리의 진행 방향 결정: 다른 모서리와 만나는 끝점이 체인의 뒤(exit)가 되도록 배치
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

    // 연결된 다음 모서리를 순차 탐색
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
            // 연결되지 않은 잔여 모서리는 기존 선택 순서대로 이어 붙임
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

/// 스케치 선분 선택 및 3D 바디 모서리 선택을 모두 지원하는 통합 파서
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

        // 1) 스케치 선분 판별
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

        // 2) 3D 바디 모서리 판별: {"type": "edge", "body": "Box", "index": 1, "point": [x,y,z]}
        //    또는 테스트/CLI용 {"body": "Box", "edge": [x,y,z]} / {"body": "Box", "index": 1}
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

        if kind == "edge" || (body_opt.is_some() && (edge_pt.is_some() || edge_idx.is_some())) {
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
                let is_circ = is_circular_edge_geom(me.start, me.mid, me.end, me.length);
                resolved.push(ResolvedBodyEdge {
                    index: Some(me.index),
                    // 모서리 중점을 사용하면 꼭짓점 근처 클릭 모호성을 완전히 제거할 수 있음
                    point: me.mid,
                    start: Some(me.start),
                    mid: Some(me.mid),
                    end: Some(me.end),
                    length: Some(me.length),
                    is_circular: is_circ,
                    reversed_in_chain: false,
                });
            } else if let Some(pt) = pt_opt {
                resolved.push(ResolvedBodyEdge {
                    index: idx_opt,
                    point: pt,
                    start: None,
                    mid: None,
                    end: None,
                    length: None,
                    is_circular: false,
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
pub fn resolve_circular_edge_rim(
    body: &str,
    edge: &ResolvedBodyEdge,
) -> Option<(PathAnchor, f64)> {
    if !edge.is_circular {
        return None;
    }
    let start = edge.start?;
    let mid = edge.mid?;
    let length = edge.length?;
    let center = [
        (start[0] + mid[0]) * 0.5,
        (start[1] + mid[1]) * 0.5,
        (start[2] + mid[2]) * 0.5,
    ];
    let diam = length / std::f64::consts::PI;
    let radius = diam * 0.5;

    let res = run_cmd("model.faces", json!({ "body": body })).ok()?;
    let faces = res.get("faces").and_then(|v| v.as_array())?;

    // 1순위: 원형 모서리(start, mid)를 포함하는 평면 끝단 면(plane_normal) 탐색
    let mut best_plane: Option<(f64, [f64; 3])> = None;
    for f in faces {
        if f.get("surface_type").and_then(|v| v.as_str()) != Some("plane") {
            continue;
        }
        let Some(n) = f.get("plane_normal").and_then(parse_vec3).and_then(norm3) else {
            continue;
        };
        let Some(centroid) = f.get("centroid").and_then(parse_vec3) else {
            continue;
        };
        let d_start = dot3(sub3(start, centroid), n).abs();
        let d_mid = dot3(sub3(mid, centroid), n).abs();
        let c_dist = dist3(center, centroid);
        if d_start <= 0.15 && d_mid <= 0.15 && c_dist <= radius * 1.5 + 3.0 {
            let score = d_start + d_mid + c_dist * 0.01;
            if best_plane.map(|(s, _)| score < s).unwrap_or(true) {
                best_plane = Some((score, n));
            }
        }
    }

    if let Some((_, normal)) = best_plane {
        log::log(
            Level::Info,
            &tr_path!(
                format!("원형 배관 끝단 모서리 감지: {body} (Ø{diam:.1}mm, 중심=({:.1},{:.1},{:.1}), 외향법선=({:.2},{:.2},{:.2}))", center[0], center[1], center[2], normal[0], normal[1], normal[2]),
                format!("Detected circular pipe rim edge: {body} (Ø{diam:.1}mm, center=({:.1},{:.1},{:.1}), normal=({:.2},{:.2},{:.2}))", center[0], center[1], center[2], normal[0], normal[1], normal[2])
            ),
        );
        return Some((PathAnchor::OriginNormal { origin: center, normal }, diam));
    }

    // 2순위: 인접 원통 면(cylinder)의 축 방향을 중심→끝단 외향으로 정렬
    for f in faces {
        if f.get("surface_type").and_then(|v| v.as_str()) != Some("cylinder") {
            continue;
        }
        let Some(cyl) = f.get("cylinder") else {
            continue;
        };
        let Some(axis) = cyl.get("axis").and_then(parse_vec3).and_then(norm3) else {
            continue;
        };
        let Some(cyl_r) = cyl.get("radius").and_then(|v| v.as_f64()) else {
            continue;
        };
        if (cyl_r - radius).abs() > 0.3 {
            continue;
        }
        let Some(centroid) = f.get("centroid").and_then(parse_vec3) else {
            continue;
        };
        let out_vec = sub3(center, centroid);
        let normal = if dot3(out_vec, axis) < 0.0 {
            [-axis[0], -axis[1], -axis[2]]
        } else {
            axis
        };
        return Some((PathAnchor::OriginNormal { origin: center, normal }, diam));
    }

    None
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

    pub fn single_circular_edge(&self) -> Option<(&str, &ResolvedBodyEdge)> {
        if let Self::Edges { body, edges } = self {
            if edges.len() == 1 && edges[0].is_circular {
                return Some((body.as_str(), &edges[0]));
            }
        }
        None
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

/// `PathAnchor` 위치에 직교 기준 평면(`name`)을 생성합니다.
pub fn create_anchor_plane(anchor: &PathAnchor, name: &str) -> Result<(), PluginError> {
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
            mid: Some(m),
            end: Some(e),
            length: Some(dist3(s, e)),
            is_circular: false,
            reversed_in_chain: false,
        }
    }

    #[test]
    fn orders_out_of_order_3d_nonplanar_edges_and_marks_reversal() {
        // GuideBox 3D 체인:
        // e1: (0,0,100) -> (200,0,100)
        // e2: (200,0,100) -> (200,150,100)
        // e4: (200,150,0) -> (200,150,100)  <-- 체인 진행방향(z=100 -> z=0)과 반대!
        let e1 = mk_edge(1, [0.0, 0.0, 100.0], [100.0, 0.0, 100.0], [200.0, 0.0, 100.0]);
        let e2 = mk_edge(2, [200.0, 0.0, 100.0], [200.0, 75.0, 100.0], [200.0, 150.0, 100.0]);
        let e4 = mk_edge(4, [200.0, 150.0, 0.0], [200.0, 150.0, 50.0], [200.0, 150.0, 100.0]);

        // 뒤섞인 클릭 순서: [e1, e4, e2]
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

        // 시작점: e1의 t=0.0, 안쪽=+1.0
        match sa {
            PathAnchor::BodyEdge { t, .. } => assert!((t - 0.0).abs() < 1e-9),
            _ => panic!("expected BodyEdge start"),
        }
        assert!((s_inward - 1.0).abs() < 1e-9);

        // 끝점: 반전된 e4의 t=0.0 (자유단 z=0!), 안쪽=+1.0 (e4의 +Z가 배관 안쪽 z=100을 향함)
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
}
