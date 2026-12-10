//! SolidCraft KS·ASME 배관·형강 라이브러리 & 서브어셈블리 관리 모듈 (v0.6.0)
//!
//! 1차 경로 (`LibraryFirst`): `grant:piping-lib/...` 패밀리 테이블 `.sc` 파일을
//! `Piping_Library` 서브어셈블리 아래 `component.insert_design` (`reuse: true`) 및
//! `occurrence.copy`로 배치해 타임라인/트리를 1개의 서브어셈블리 노드로 정리한다.
//!
//! 2차 폴백 (`Parametric` 또는 권한 미허용/프리뷰/파일 누락):
//! `Piping_Library` 서브어셈블리 안에 개별 컴포넌트를 생성하고 `component.hide_history`로
//! 내부 스케치·돌출 피처를 숨겨 트리 점유를 최소화한다.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use crate::{run_cmd, PluginError};

pub const PIPING_SUBASM_NAME: &str = "Piping_Library";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartSourceMode {
    LibraryFirst,
    Parametric,
}

impl PartSourceMode {
    pub fn from_opt(s: Option<&str>) -> Self {
        match s.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("parametric") | Some("param") | Some("fallback") => Self::Parametric,
            _ => Self::LibraryFirst,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SubAsmRef {
    pub comp_id: u64,
    pub occ_id: u64,
}

#[derive(Debug, Clone)]
pub struct PlacedItem {
    pub comp_id: u64,
    pub path: Vec<u64>,
    pub name: String,
}

#[derive(Debug, Default, Clone)]
pub struct LibraryStats {
    pub family_hits: usize,
    pub instance_copies: usize,
    pub parametric_subcomps: usize,
    pub hidden_histories: usize,
    pub permission_fallbacks: usize,
}

pub struct PipingLibraryContext {
    pub mode: PartSourceMode,
    pub is_preview: bool,
    pub family_perm_denied: bool,
    failed_keys: HashSet<String>,
    subasm: Option<SubAsmRef>,
    placed_cache: HashMap<String, PlacedItem>,
    pub stats: LibraryStats,
}

impl PipingLibraryContext {
    pub fn new(mode: PartSourceMode, is_preview: bool) -> Self {
        Self {
            mode,
            is_preview,
            family_perm_denied: false,
            failed_keys: HashSet::new(),
            subasm: None,
            placed_cache: HashMap::new(),
            stats: LibraryStats::default(),
        }
    }

    pub fn can_use_family(&self) -> bool {
        self.mode == PartSourceMode::LibraryFirst && !self.is_preview && !self.family_perm_denied
    }

    pub fn ensure_subasm(&mut self) -> Result<SubAsmRef, PluginError> {
        if let Some(s) = self.subasm {
            return Ok(s);
        }

        if let Ok(list_res) = run_cmd("component.list", json!({})) {
            if let Some(comps) = list_res.get("components").and_then(|v| v.as_array()) {
                for c in comps {
                    let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("");
                    if name == PIPING_SUBASM_NAME {
                        if let Some(comp_id) = c.get("id").and_then(|v| v.as_u64()) {
                            let occ_id = c
                                .get("occurrences")
                                .and_then(|v| v.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|o| o.get("id").and_then(|v| v.as_u64()))
                                .or_else(|| {
                                    c.get("occurrence_ids")
                                        .and_then(|v| v.as_array())
                                        .and_then(|arr| arr.first())
                                        .and_then(|v| v.as_u64())
                                })
                                .or_else(|| c.get("occurrence").and_then(|v| v.as_u64()));
                            if let Some(occ_id) = occ_id {
                                let s = SubAsmRef { comp_id, occ_id };
                                self.subasm = Some(s);
                                return Ok(s);
                            }
                        }
                    }
                }
            }
        }

        let created = run_cmd(
            "component.create",
            json!({
                "name": PIPING_SUBASM_NAME,
                "grounded": true,
                "activate": false,
            }),
        )?;
        let comp_id = created
            .get("component")
            .and_then(|v| v.as_u64())
            .or_else(|| created.get("id").and_then(|v| v.as_u64()))
            .ok_or_else(|| PluginError::Trap("component.create did not return component id".into()))?;
        let occ_id = created
            .get("occurrence")
            .and_then(|v| v.as_u64())
            .unwrap_or(comp_id);
        let s = SubAsmRef { comp_id, occ_id };
        self.subasm = Some(s);
        Ok(s)
    }

    pub fn insert_or_copy_sc(
        &mut self,
        rel_path: &str,
        config: Option<&str>,
        params: Option<&Value>,
        inst_name: &str,
    ) -> Result<Option<PlacedItem>, PluginError> {
        if !self.can_use_family() {
            return Ok(None);
        }

        let cache_key = format!(
            "{}|{}|{}",
            rel_path,
            config.unwrap_or(""),
            params.map(|v| v.to_string()).unwrap_or_default()
        );
        if self.failed_keys.contains(&cache_key) {
            return Ok(None);
        }

        let subasm = match self.ensure_subasm() {
            Ok(s) => s,
            Err(_) => {
                self.failed_keys.insert(cache_key);
                return Ok(None);
            }
        };

        if let Some(prev) = self.placed_cache.get(&cache_key).cloned() {
            if let Ok(copy_res) = run_cmd(
                "occurrence.copy",
                json!({
                    "component": prev.comp_id,
                    "parent": subasm.comp_id,
                }),
            ) {
                if let Some(occ_id) = copy_res.get("occurrence").and_then(|v| v.as_u64()) {
                    let item = PlacedItem {
                        comp_id: prev.comp_id,
                        path: vec![subasm.occ_id, occ_id],
                        name: inst_name.to_string(),
                    };
                    self.stats.instance_copies += 1;
                    return Ok(Some(item));
                }
            }
        }

        let grant_path = format!("grant:piping-lib/{}", rel_path);
        let mut args = json!({
            "path": grant_path,
            "parent": subasm.comp_id,
            "reuse": true,
        });
        if let Some(obj) = args.as_object_mut() {
            if let Some(cfg) = config {
                obj.insert("configuration".into(), json!(cfg));
            }
            if let Some(p) = params {
                obj.insert("parameters".into(), p.clone());
            }
        }

        match run_cmd("component.insert_design", args) {
            Ok(res) => {
                let comp_id = res.get("component").and_then(|v| v.as_u64()).unwrap_or(0);
                let occ_id = res.get("occurrence").and_then(|v| v.as_u64()).unwrap_or(0);
                if comp_id == 0 || occ_id == 0 {
                    self.failed_keys.insert(cache_key);
                    return Ok(None);
                }
                let item = PlacedItem {
                    comp_id,
                    path: vec![subasm.occ_id, occ_id],
                    name: inst_name.to_string(),
                };
                self.placed_cache.insert(cache_key, item.clone());
                self.stats.family_hits += 1;
                Ok(Some(item))
            }
            Err(e) => {
                let msg = format!("{:?}", e).to_ascii_lowercase();
                if msg.contains("permission")
                    || msg.contains("권한")
                    || msg.contains("denied")
                    || msg.contains("not granted")
                    || msg.contains("command group")
                {
                    self.family_perm_denied = true;
                    self.stats.permission_fallbacks += 1;
                } else {
                    self.failed_keys.insert(cache_key);
                }
                Ok(None)
            }
        }
    }

    pub fn align_to_plane(
        &self,
        item: &PlacedItem,
        from_plane: &str,
        to_plane: &str,
        flip: bool,
    ) -> Result<(), PluginError> {
        run_cmd(
            "occurrence.align",
            json!({
                "path": item.path,
                "from_plane": from_plane,
                "to_plane": to_plane,
                "flip": flip,
                "move_grounded": true,
            }),
        )?;
        Ok(())
    }

    pub fn begin_parametric_component(&mut self, name: &str) -> Result<Option<u64>, PluginError> {
        if self.is_preview {
            return Ok(None);
        }
        let subasm = self.ensure_subasm()?;
        let created = run_cmd(
            "component.create",
            json!({
                "name": name,
                "parent": subasm.comp_id,
                "grounded": true,
                "activate": true,
            }),
        )?;
        let comp_id = created
            .get("component")
            .and_then(|v| v.as_u64())
            .or_else(|| created.get("id").and_then(|v| v.as_u64()));
        self.stats.parametric_subcomps += 1;
        Ok(comp_id)
    }

    pub fn finish_parametric_component(&mut self, comp_id: Option<u64>) {
        if let Some(cid) = comp_id {
            if run_cmd("component.hide_history", json!({ "component": cid })).is_ok() {
                self.stats.hidden_histories += 1;
            }
            let _ = run_cmd("component.activate", json!({ "component": 0 }));
        }
    }
}

pub fn is_preview_mode() -> bool {
    run_cmd("plugin.preview", json!({}))
        .ok()
        .and_then(|v| v.get("preview").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_source_mode_parsing() {
        assert_eq!(PartSourceMode::from_opt(None), PartSourceMode::LibraryFirst);
        assert_eq!(PartSourceMode::from_opt(Some("library_first")), PartSourceMode::LibraryFirst);
        assert_eq!(PartSourceMode::from_opt(Some("parametric")), PartSourceMode::Parametric);
        assert_eq!(PartSourceMode::from_opt(Some("PARAM")), PartSourceMode::Parametric);
    }
}
