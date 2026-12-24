//! SolidCraft KS·ASME 배관·형강 라이브러리 & 서브어셈블리·재질 관리 모듈 (v0.3.0)
//!
//! 1차 경로 (`LibraryFirst`): `piping-lib/library_index.json`을 `files.read_file`로 사전 확인한 뒤
//! `grant:piping-lib/...` 패밀리 테이블 `.sc` 파일을 `Piping_Library` 서브어셈블리 아래
//! `component.insert_design` (`reuse: true`) 및 `occurrence.copy`로 배치합니다.
//!
//! 2차 폴백 (`Parametric` 또는 권한 미허용/프리뷰/파일 누락):
//! `Piping_Library` 서브어셈블리 안에 개별 컴포넌트를 생성하고 `component.hide_history`로
//! 내부 스케치·돌출 피처를 숨겨 트리 점유를 최소화합니다.
//!
//! 모든 생성 컴포넌트에는 SolidCraft v0.61.0 도면 Parts List(`assembly.bom`) 및 표제란용
//! `part_number`, `description`, `properties`를 `component.metadata.set`으로 자동 기록하며,
//! 사용자가 선택한 배관·형강 재질(`MaterialPreset`)의 물리 밀도와 PBR 외관을 자동 적용합니다.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

use crate::craft::plugin::log::{self, Level};
use crate::{run_cmd, PluginError};

pub const PIPING_SUBASM_NAME: &str = "Piping_Library";
pub const MIN_LIBRARY_SCHEMA_VERSION: u64 = 2;
pub const LIBRARY_DOWNLOAD_URL: &str = "https://github.com/nihaou/ks-asme-piping-lib/releases/latest";

macro_rules! tr_lib {
    ($ko:expr, $en:expr) => {{
        if cfg!(feature = "en") {
            $en
        } else {
            $ko
        }
    }};
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LibraryStatus {
    Unknown,
    UpToDate(String),
    Outdated(String),
    MissingIndex,
    ParametricOnly,
}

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

impl PlacedItem {
    pub fn occ_id(&self) -> Option<u64> {
        self.path.last().copied().filter(|&id| id > 0)
    }
}

#[derive(Debug, Default, Clone)]
pub struct LibraryStats {
    pub family_hits: usize,
    pub instance_copies: usize,
    pub parametric_subcomps: usize,
    pub hidden_histories: usize,
    pub permission_fallbacks: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialPreset {
    CarbonSteel,
    Sus304,
    Sus316,
    Galvanized,
    Copper,
    Pvc,
    CastIron,
    StructuralSteel,
    GasketPtfe,
    Insulation,
}

impl MaterialPreset {
    pub fn from_opt(s: Option<&str>) -> Option<Self> {
        match s.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("carbon_steel") | Some("spp") | Some("a106") => Some(Self::CarbonSteel),
            Some("sus304") | Some("ss304") => Some(Self::Sus304),
            Some("sus316") | Some("ss316") => Some(Self::Sus316),
            Some("galvanized") | Some("spp_g") => Some(Self::Galvanized),
            Some("copper") => Some(Self::Copper),
            Some("pvc") | Some("upvc") => Some(Self::Pvc),
            Some("cast_iron") | Some("ductile_iron") => Some(Self::CastIron),
            Some("ss400") | Some("ss275") | Some("structural_steel") => Some(Self::StructuralSteel),
            Some("gasket_ptfe") | Some("ptfe") | Some("epdm") => Some(Self::GasketPtfe),
            Some("insulation") | Some("rockwool") => Some(Self::Insulation),
            _ => None,
        }
    }

    pub fn material_name(self) -> &'static str {
        match self {
            Self::CarbonSteel => "Carbon Steel (SPP/A106)",
            Self::Sus304 => "SUS304",
            Self::Sus316 => "SUS316",
            Self::Galvanized => "Galvanized Steel (SPP-G)",
            Self::Copper => "Copper Pipe",
            Self::Pvc => "PVC / UPVC",
            Self::CastIron => "Ductile Cast Iron",
            Self::StructuralSteel => "Structural Steel (SS275/SS400)",
            Self::GasketPtfe => "PTFE / EPDM Gasket",
            Self::Insulation => "Insulation (Rockwool/Al Cladding)",
        }
    }

    pub fn density_g_cm3(self) -> f64 {
        match self {
            Self::CarbonSteel => 7.85,
            Self::Sus304 => 7.93,
            Self::Sus316 => 8.00,
            Self::Galvanized => 7.85,
            Self::Copper => 8.96,
            Self::Pvc => 1.40,
            Self::CastIron => 7.20,
            Self::StructuralSteel => 7.85,
            Self::GasketPtfe => 2.15,
            Self::Insulation => 0.16,
        }
    }

    pub fn appearance_spec(self) -> (&'static str, f64, f64, f64) {
        // (color_hex, metallic, roughness, dielectric_ior)
        match self {
            Self::CarbonSteel => ("#535A63", 0.85, 0.42, 1.50),
            Self::Sus304 => ("#CFD6DE", 0.94, 0.24, 1.50),
            Self::Sus316 => ("#C2CBD5", 0.94, 0.28, 1.50),
            Self::Galvanized => ("#B7BFC7", 0.78, 0.48, 1.50),
            Self::Copper => ("#CE7A50", 0.96, 0.22, 1.50),
            Self::Pvc => ("#6B7580", 0.00, 0.38, 1.54),
            Self::CastIron => ("#3E4248", 0.72, 0.56, 1.50),
            Self::StructuralSteel => ("#5D656E", 0.82, 0.48, 1.50),
            Self::GasketPtfe => ("#2B3036", 0.00, 0.65, 1.48),
            Self::Insulation => ("#D4DCE3", 0.00, 0.45, 1.45),
        }
    }

    pub fn opacity(self) -> Option<f64> {
        match self {
            Self::Insulation => Some(0.42),
            _ => None,
        }
    }

    /// SolidCraft v0.70+ `physical_card` (SI 공학 물성 카드: 밀도 + 등방 탄성계수/푸아송비)
    pub fn physical_card_json(self) -> Value {
        let (family, designation, young_pa, nu) = match self {
            Self::CarbonSteel => ("metal", "KS D 3507 SPP / ASTM A106 Gr.B", 205e9, 0.29),
            Self::Sus304 => ("metal", "KS D 3576 STS304 / ASTM A312 TP304", 193e9, 0.29),
            Self::Sus316 => ("metal", "KS D 3576 STS316 / ASTM A312 TP316", 193e9, 0.29),
            Self::Galvanized => ("metal", "KS D 3507 SPP-G Galvanized Steel", 205e9, 0.29),
            Self::Copper => ("metal", "KS D 5301 / ASTM B88 Copper", 117e9, 0.34),
            Self::Pvc => ("other", "KS M 3401 / ASTM D1785 Rigid PVC", 2.9e9, 0.38),
            Self::CastIron => ("metal", "KS D 4311 / ASTM A536 Ductile Iron", 168e9, 0.275),
            Self::StructuralSteel => ("metal", "KS D 3503 SS275 / SS400", 205e9, 0.29),
            Self::GasketPtfe => ("other", "KS B 1503 / ASME B16.21 PTFE Gasket", 0.5e9, 0.42),
            Self::Insulation => ("other", "KS L 9102 Rockwool + Al Cladding", 0.05e9, 0.20),
        };
        json!({
            "schema_version": 1,
            "family": family,
            "designation": designation,
            "sources": [{
                "id": "ks_asme_ref",
                "kind": "public_reference",
                "title": "KS / ASME Piping Engineering Reference"
            }],
            "properties": [
                {
                    "source_id": "ks_asme_ref",
                    "data": { "kind": "density", "kg_m3": self.density_g_cm3() * 1000.0 }
                },
                {
                    "source_id": "ks_asme_ref",
                    "data": {
                        "kind": "elasticity",
                        "model": {
                            "symmetry": "isotropic",
                            "young_modulus_pa": young_pa,
                            "poisson_ratio": nu
                        }
                    }
                }
            ]
        })
    }
}

pub struct BomOverride<'a> {
    pub part_number: &'a str,
    pub description: &'a str,
    pub standard: &'a str,
    pub category: &'a str,
    pub bolt_spec: Option<&'a str>,
}

pub struct PipingLibraryContext {
    pub mode: PartSourceMode,
    pub is_preview: bool,
    pub material: Option<MaterialPreset>,
    pub family_perm_denied: bool,
    pub library_status: LibraryStatus,
    family_index_loaded: bool,
    family_index: Option<HashMap<String, HashSet<String>>>,
    family_valve_operators: bool,
    known_materials: Option<HashSet<String>>,
    failed_keys: HashSet<String>,
    subasm: Option<SubAsmRef>,
    placed_cache: HashMap<String, PlacedItem>,
    pub stats: LibraryStats,
}

impl PipingLibraryContext {
    pub fn new(mode: PartSourceMode, is_preview: bool, material: Option<MaterialPreset>) -> Self {
        let initial_status = if mode == PartSourceMode::Parametric {
            LibraryStatus::ParametricOnly
        } else {
            LibraryStatus::Unknown
        };
        Self {
            mode,
            is_preview,
            material,
            family_perm_denied: false,
            library_status: initial_status,
            family_index_loaded: false,
            family_index: None,
            family_valve_operators: false,
            known_materials: None,
            failed_keys: HashSet::new(),
            subasm: None,
            placed_cache: HashMap::new(),
            stats: LibraryStats::default(),
        }
    }

    pub fn status_summary_text(&self) -> Option<String> {
        match &self.library_status {
            LibraryStatus::UpToDate(ver) => Some(tr_lib!(
                format!("✓ 최신 .sc 라이브러리 (v{ver})"),
                format!("✓ Up-to-date .sc library (v{ver})")
            )),
            LibraryStatus::Outdated(ver) => Some(tr_lib!(
                format!("⚠ 구버전 라이브러리(v{ver}) — 최신 piping-lib 업데이트 필요 (파라메트릭 자동 폴백 중)"),
                format!("⚠ Outdated library (v{ver}) — please update piping-lib (parametric fallback active)")
            )),
            LibraryStatus::MissingIndex => Some(tr_lib!(
                "ℹ piping-lib 미생성 — 파라메트릭 모드로 동작 중 (최신 ZIP 다운로드 또는 generate_library.bat 실행)".to_string(),
                "ℹ piping-lib not initialized — parametric mode active (download ZIP or run generate_library.bat)".to_string()
            )),
            LibraryStatus::ParametricOnly => Some(tr_lib!(
                "파라메트릭 직접 생성 모드".to_string(),
                "Parametric direct generation mode".to_string()
            )),
            LibraryStatus::Unknown => None,
        }
    }

    pub fn material_name(&self) -> Option<&'static str> {
        self.material.map(|m| m.material_name())
    }

    fn ensure_material_created(&mut self, mat: MaterialPreset) -> Result<&'static str, PluginError> {
        let name = mat.material_name();
        if self.known_materials.is_none() {
            let mut set = HashSet::new();
            if let Ok(list_res) = run_cmd("material.list", json!({})) {
                if let Some(arr) = list_res.get("materials").and_then(|v| v.as_array()) {
                    for m in arr {
                        if let Some(n) = m.get("name").and_then(|v| v.as_str()) {
                            set.insert(n.to_string());
                        }
                    }
                }
            }
            self.known_materials = Some(set);
        }

        if let Some(ref mut known) = self.known_materials {
            if !known.contains(name) {
                let (color, metallic, roughness, ior) = mat.appearance_spec();
                let mut args = if let Some(alpha) = mat.opacity() {
                    // SolidCraft 규칙: 반투명(opacity < 1.0) 재질은 pbr 없이 스칼라 외관 사용
                    json!({
                        "name": name,
                        "density_g_cm3": mat.density_g_cm3(),
                        "color": color,
                        "opacity": alpha,
                        "physical_card": mat.physical_card_json()
                    })
                } else {
                    json!({
                        "name": name,
                        "density_g_cm3": mat.density_g_cm3(),
                        "color": color,
                        "pbr": {
                            "metallic": metallic,
                            "roughness": roughness,
                            "dielectric_ior": ior
                        },
                        "physical_card": mat.physical_card_json()
                    })
                };
                if run_cmd("material.create", args.clone()).is_err() {
                    // 구버전 호스트 폴백: physical_card 제외 재시도
                    if let Some(obj) = args.as_object_mut() {
                        obj.remove("physical_card");
                    }
                    run_cmd("material.create", args)?;
                }
                known.insert(name.to_string());
            }
        }
        Ok(name)
    }

    /// KS A 0503 / ASME A13.1 유체 서비스 식별 색상 재질을 바디에 적용합니다 (`material == default`일 때 사용).
    pub fn apply_service_color_to_body(
        &mut self,
        body_name: &str,
        fluid: crate::specs::FluidService,
    ) -> Result<(), PluginError> {
        if self.is_preview || body_name.trim().is_empty() {
            return Ok(());
        }
        let mat_name = format!("Service {} ({})", fluid.code(), fluid.color_hex());
        if self.known_materials.is_none() {
            let mut set = HashSet::new();
            if let Ok(list_res) = run_cmd("material.list", json!({})) {
                if let Some(arr) = list_res.get("materials").and_then(|v| v.as_array()) {
                    for m in arr {
                        if let Some(n) = m.get("name").and_then(|v| v.as_str()) {
                            set.insert(n.to_string());
                        }
                    }
                }
            }
            self.known_materials = Some(set);
        }
        if let Some(ref mut known) = self.known_materials {
            if !known.contains(&mat_name) {
                let mut args = json!({
                    "name": mat_name,
                    "density_g_cm3": 7.85,
                    "color": fluid.color_hex(),
                    "pbr": { "metallic": 0.45, "roughness": 0.42, "dielectric_ior": 1.50 },
                    "physical_card": MaterialPreset::CarbonSteel.physical_card_json()
                });
                if run_cmd("material.create", args.clone()).is_err() {
                    if let Some(obj) = args.as_object_mut() {
                        obj.remove("physical_card");
                    }
                    let _ = run_cmd("material.create", args);
                }
                known.insert(mat_name.clone());
            }
        }
        let _ = run_cmd(
            "material.assign",
            json!({ "bodies": [body_name], "material": mat_name }),
        );
        Ok(())
    }

    /// 생성된 바디에 사용자가 선택한 물리 재질(밀도 + PBR 외관)을 적용합니다.
    /// 프리뷰 모드이거나 재질이 기본값(`None`)이면 즉시 건너뜁니다.
    pub fn apply_material_to_body(&mut self, body_name: &str) -> Result<(), PluginError> {
        let Some(mat) = self.material else {
            return Ok(());
        };
        self.apply_preset_material_to_body(body_name, mat)
    }

    /// 지정된 물리 재질 프리셋(예: 가스켓용 `MaterialPreset::GasketPtfe`)을 바디에 적용합니다.
    pub fn apply_preset_material_to_body(
        &mut self,
        body_name: &str,
        mat: MaterialPreset,
    ) -> Result<(), PluginError> {
        if self.is_preview || body_name.trim().is_empty() {
            return Ok(());
        }
        let mat_name = self.ensure_material_created(mat)?;
        run_cmd(
            "material.assign",
            json!({
                "bodies": [body_name],
                "material": mat_name
            }),
        )?;
        Ok(())
    }

    /// 사용자가 명시적으로 재질(`SUS304`, `Copper`, `PVC` 등)을 지정한 경우에는
    /// 공유 `.sc` 외관이 재질을 덮어쓰는 것을 방지하고 `Piping_Library` 내 히스토리 숨김
    /// 파라메트릭 컴포넌트로 생성해 PBR 외관과 BOM 물리 밀도를 100% 반영합니다.
    pub fn can_use_family(&self) -> bool {
        self.mode == PartSourceMode::LibraryFirst
            && !self.is_preview
            && !self.family_perm_denied
            && self.material.is_none()
    }

    /// `piping-lib/library_index.json`이 v0.5.0 이상(밸브 조작부 핸드휠/레버 포함 `.sc`)인지 반환합니다.
    pub fn library_has_valve_operators(&mut self) -> bool {
        if !self.can_use_family() {
            return false;
        }
        self.ensure_family_index();
        self.family_valve_operators
    }

    /// `piping-lib/library_index.json`을 `files.read_file`로 사전 확인해(파일 부재 시 트랜잭션 오염 없음)
    /// 빈 `piping-lib` 폴더나 구버전 `.sc` 라이브러리에 대해 자동으로 경고하고 안전하게 파라메트릭으로 폴백합니다.
    fn ensure_family_index(&mut self) {
        if self.family_index_loaded || self.family_perm_denied || self.is_preview {
            return;
        }
        self.family_index_loaded = true;
        match crate::craft::plugin::files::read_file("piping-lib", "library_index.json") {
            Ok(bytes) => {
                if let Ok(val) = serde_json::from_slice::<Value>(&bytes) {
                    let schema_ver = val
                        .get("schema_version")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1);
                    let gen_ver = val
                        .get("generator_version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("0.4.x")
                        .to_string();
                    let has_ops = val
                        .get("valve_operators")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);

                    // v0.5.0 이상(schema_version >= 2 또는 valve_operators: true)만 최신 호환 라이브러리로 인정
                    if schema_ver < MIN_LIBRARY_SCHEMA_VERSION && !has_ops {
                        self.library_status = LibraryStatus::Outdated(gen_ver.clone());
                        self.family_perm_denied = true;
                        self.stats.permission_fallbacks += 1;
                        log::log(
                            Level::Warn,
                            &tr_lib!(
                                format!(
                                    "⚠ piping-lib 라이브러리가 구버전(v{gen_ver})이어서 이번 실행은 안전한 파라메트릭 모드로 자동 폴백했습니다. 최신 .sc 라이브러리는 {LIBRARY_DOWNLOAD_URL} 에서 ZIP을 내려받아 덮어쓰거나 generate_library.bat을 다시 실행해 주세요."
                                ),
                                format!(
                                    "⚠ Outdated piping-lib (v{gen_ver}) detected — safely falling back to parametric mode. Download the latest .sc library ZIP at {LIBRARY_DOWNLOAD_URL} or re-run generate_library.bat."
                                )
                            ),
                        );
                        return;
                    }

                    self.family_valve_operators = has_ops;
                    self.library_status = LibraryStatus::UpToDate(gen_ver);
                    let mut map: HashMap<String, HashSet<String>> = HashMap::new();
                    if let Some(files_obj) = val.get("files").and_then(|v| v.as_object()) {
                        for (rel, rows_v) in files_obj {
                            let mut row_set: HashSet<String> = HashSet::new();
                            if let Some(arr) = rows_v.as_array() {
                                for item in arr {
                                    if let Some(s) = item.as_str() {
                                        row_set.insert(s.to_string());
                                    }
                                }
                            }
                            map.insert(rel.clone(), row_set);
                        }
                    }
                    self.family_index = Some(map);
                } else {
                    self.library_status = LibraryStatus::Outdated("invalid".to_string());
                    self.family_perm_denied = true;
                }
            }
            Err(PluginError::InvalidInput(_)) => {
                // `piping-lib`가 부여되었으나 아직 라이브러리 파일을 넣지 않아 비어 있음 (비오염 폴백)
                self.library_status = LibraryStatus::MissingIndex;
                self.family_perm_denied = true;
                self.stats.permission_fallbacks += 1;
                log::log(
                    Level::Info,
                    &tr_lib!(
                        format!("piping-lib/library_index.json이 없어 파라메트릭 모드로 생성합니다. 최신 .sc 라이브러리 ZIP: {LIBRARY_DOWNLOAD_URL}"),
                        format!("piping-lib/library_index.json not found; using parametric mode. Latest .sc library ZIP: {LIBRARY_DOWNLOAD_URL}")
                    ),
                );
            }
            Err(_) => {
                self.library_status = LibraryStatus::MissingIndex;
                self.family_perm_denied = true;
                self.stats.permission_fallbacks += 1;
            }
        }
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
        self.insert_or_copy_sc_with_bom(rel_path, config, params, inst_name, None)
    }

    pub fn insert_or_copy_sc_with_bom(
        &mut self,
        rel_path: &str,
        config: Option<&str>,
        params: Option<&Value>,
        inst_name: &str,
        bom: Option<&BomOverride<'_>>,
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

        self.ensure_family_index();
        if !self.can_use_family() {
            return Ok(None);
        }
        if let Some(ref idx) = self.family_index {
            let ok_file = match idx.get(rel_path) {
                Some(rows) => match config {
                    Some(cfg) if cfg != "Default" => rows.contains(cfg),
                    _ => true,
                },
                None => false,
            };
            if !ok_file {
                self.failed_keys.insert(cache_key);
                return Ok(None);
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
                if let Some(b) = bom {
                    apply_canonical_bom_metadata(comp_id, b, self.material_name());
                } else {
                    apply_piping_bom_metadata(comp_id, inst_name, Some(rel_path), config, self.material_name());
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

    /// 라이브러리 `.sc` 인스턴스(`item`)를 월드 좌표계 절대 변환 행렬(`occurrence.move` `to_matrix`)로
    /// 정확한 `(origin, z_dir, roll_deg)` 프레임에 배치합니다.
    /// (`occurrence.align`은 평면 내 X/Y 원점 이동을 수행하지 않고 복사 인스턴스를 이중 회전시키는 문제가 있어
    /// 절대 월드 3×4 변환 행렬로 완벽히 대체합니다.)
    pub fn place_at_frame(
        &self,
        item: &PlacedItem,
        origin: [f64; 3],
        z_dir: [f64; 3],
        roll_deg: f64,
    ) -> Result<(), PluginError> {
        let occ_id = *item.path.last().ok_or_else(|| {
            PluginError::Trap("PlacedItem.path is empty for occurrence.move".into())
        })?;
        let (u, v, n) = crate::path::orthonormal_frame(z_dir, roll_deg);
        let to_matrix = [
            u[0], v[0], n[0], origin[0],
            u[1], v[1], n[1], origin[1],
            u[2], v[2], n[2], origin[2],
        ];
        run_cmd(
            "occurrence.move",
            json!({
                "occurrence": occ_id,
                "path": item.path,
                "to_matrix": to_matrix,
                "move_grounded": true,
            }),
        )?;
        Ok(())
    }

    pub fn begin_parametric_component(&mut self, name: &str) -> Result<Option<u64>, PluginError> {
        Ok(self.begin_parametric_component_opts(name, true)?.map(|(cid, _)| cid))
    }

    /// `Piping_Library` 서브어셈블리 아래 파라메트릭 컴포넌트를 생성하고 `(comp_id, occ_id)`를 반환합니다.
    /// `grounded == false`로 생성하면 `joint.as_built` / `joint.rigid_group`으로 배관과 연동·뷰포트 드래그할 수 있습니다.
    pub fn begin_parametric_component_opts(
        &mut self,
        name: &str,
        grounded: bool,
    ) -> Result<Option<(u64, u64)>, PluginError> {
        if self.is_preview {
            return Ok(None);
        }
        let subasm = self.ensure_subasm()?;
        let created = run_cmd(
            "component.create",
            json!({
                "name": name,
                "parent": subasm.comp_id,
                "grounded": grounded,
                "activate": true,
            }),
        )?;
        let comp_id = created
            .get("component")
            .and_then(|v| v.as_u64())
            .or_else(|| created.get("id").and_then(|v| v.as_u64()));
        let occ_id = created
            .get("occurrence")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if let Some(cid) = comp_id {
            apply_piping_bom_metadata(cid, name, None, None, self.material_name());
        }
        self.stats.parametric_subcomps += 1;
        Ok(comp_id.map(|cid| (cid, occ_id)))
    }

    /// 표준 규격 품번(`part_number`)을 명시 지정해 동일 규격 부품(예: 양단 플랜지, 가스켓, 동일 밸브)이
    /// SolidCraft 도면 Parts List(`assembly.bom`)에서 자동으로 수량 합산되도록 컴포넌트를 생성합니다.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_parametric_component_with_bom(
        &mut self,
        comp_name: &str,
        part_number: &str,
        description: &str,
        standard: &str,
        category: &str,
        material_override: Option<&str>,
        bolt_spec: Option<&str>,
    ) -> Result<Option<u64>, PluginError> {
        Ok(self
            .begin_parametric_component_with_bom_opts(
                comp_name,
                part_number,
                description,
                standard,
                category,
                material_override,
                bolt_spec,
                true,
            )?
            .map(|(cid, _)| cid))
    }

    /// `begin_parametric_component_with_bom`의 확장판: `grounded` 여부를 지정하고 `(comp_id, occ_id)`를 반환합니다.
    #[allow(clippy::too_many_arguments)]
    pub fn begin_parametric_component_with_bom_opts(
        &mut self,
        comp_name: &str,
        part_number: &str,
        description: &str,
        standard: &str,
        category: &str,
        material_override: Option<&str>,
        bolt_spec: Option<&str>,
        grounded: bool,
    ) -> Result<Option<(u64, u64)>, PluginError> {
        if self.is_preview {
            return Ok(None);
        }
        let subasm = self.ensure_subasm()?;
        let created = run_cmd(
            "component.create",
            json!({
                "name": comp_name,
                "parent": subasm.comp_id,
                "grounded": grounded,
                "activate": true,
            }),
        )?;
        let comp_id = created
            .get("component")
            .and_then(|v| v.as_u64())
            .or_else(|| created.get("id").and_then(|v| v.as_u64()));
        let occ_id = created
            .get("occurrence")
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if let Some(cid) = comp_id {
            let mut props = json!({
                "standard": standard,
                "category": category
            });
            if let Some(map) = props.as_object_mut() {
                if let Some(mat) = material_override.or_else(|| self.material_name()) {
                    map.insert("material".into(), json!(mat));
                }
                if let Some(bs) = bolt_spec {
                    map.insert("bolt_spec".into(), json!(bs));
                }
            }
            let _ = run_cmd(
                "component.metadata.set",
                json!({
                    "component": cid,
                    "part_number": part_number,
                    "description": description,
                    "properties": props
                }),
            );
        }
        self.stats.parametric_subcomps += 1;
        Ok(comp_id.map(|cid| (cid, occ_id)))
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

/// 지정 바디(`body_name`)가 소속된 컴포넌트의 인스턴스(occurrence) ID를 조회합니다.
/// 루트 컴포넌트(`id == 0`) 직속 바디이면 `0`을 반환합니다 (`joint.as_built`에서 루트 기준점 역할).
pub fn find_occurrence_for_body(body_name: &str) -> u64 {
    let Ok(list) = run_cmd("component.list", json!({})) else {
        return 0;
    };
    let Some(comps) = list.get("components").and_then(|v| v.as_array()) else {
        return 0;
    };
    let mut owner_comp_id: Option<u64> = None;
    for comp in comps {
        if let Some(bodies) = comp.get("bodies").and_then(|v| v.as_array()) {
            if bodies.iter().any(|b| b.as_str() == Some(body_name)) {
                owner_comp_id = comp.get("id").and_then(|v| v.as_u64());
                break;
            }
        }
    }
    let Some(cid) = owner_comp_id else {
        return 0;
    };
    if cid == 0 {
        return 0;
    }
    for comp in comps {
        if let Some(children) = comp.get("children").and_then(|v| v.as_array()) {
            for ch in children {
                if ch.get("component").and_then(|v| v.as_u64()) == Some(cid) {
                    if let Some(oid) = ch.get("id").and_then(|v| v.as_u64()) {
                        return oid;
                    }
                }
            }
        }
    }
    0
}

/// 파이프 바디(`body_name`)에서 지정 끝단 중심(`expected_center`)에 가장 가까운 평면 끝단 면의
/// 대표 점(`face.point`)을 찾아 `joint.as_built`의 `face` 앵커로 반환합니다.
pub fn find_pipe_end_face_point(
    body_name: &str,
    expected_center: [f64; 3],
    expected_normal_hint: Option<[f64; 3]>,
) -> Option<[f64; 3]> {
    let res = run_cmd("model.faces", json!({ "body": body_name })).ok()?;
    let faces = res.get("faces")?.as_array()?;
    let mut best: Option<(f64, [f64; 3])> = None;
    for f in faces {
        if f.get("surface_type").and_then(|v| v.as_str()) != Some("plane") {
            continue;
        }
        let Some(c_arr) = f.get("centroid").and_then(|v| v.as_array()) else {
            continue;
        };
        let Some(p_arr) = f.get("point").and_then(|v| v.as_array()) else {
            continue;
        };
        if c_arr.len() < 3 || p_arr.len() < 3 {
            continue;
        }
        let centroid = [
            c_arr[0].as_f64().unwrap_or(0.0),
            c_arr[1].as_f64().unwrap_or(0.0),
            c_arr[2].as_f64().unwrap_or(0.0),
        ];
        let point = [
            p_arr[0].as_f64().unwrap_or(0.0),
            p_arr[1].as_f64().unwrap_or(0.0),
            p_arr[2].as_f64().unwrap_or(0.0),
        ];
        if let Some(hint) = expected_normal_hint {
            if let Some(n_arr) = f.get("plane_normal").and_then(|v| v.as_array()) {
                if n_arr.len() >= 3 {
                    let n = [
                        n_arr[0].as_f64().unwrap_or(0.0),
                        n_arr[1].as_f64().unwrap_or(0.0),
                        n_arr[2].as_f64().unwrap_or(0.0),
                    ];
                    if crate::path::dot3(n, hint).abs() < 0.85 {
                        continue;
                    }
                }
            }
        }
        let d = crate::path::dist3(centroid, expected_center);
        if d <= 25.0 && best.map(|(bd, _)| d < bd).unwrap_or(true) {
            best = Some((d, point));
        }
    }
    best.map(|(_, pt)| pt)
}

/// 파이프 끝단 평면(`face_point`)을 추적하는 강체 조인트(`joint.as_built` rigid)를 생성합니다.
/// 가이드 바디나 파이프 크기가 변하면 연결된 플랜지/밸브도 끝단 면을 따라 자동으로 이동합니다.
pub fn create_rigid_joint_on_face(
    a_occ: u64,
    b_occ: u64,
    face_point: Option<[f64; 3]>,
    fallback_origin: [f64; 3],
    fallback_axis: [f64; 3],
    name: &str,
) -> bool {
    if b_occ == 0 || a_occ == b_occ {
        return false;
    }
    let at = if let Some(fp) = face_point {
        if a_occ > 0 {
            json!({ "occurrence": a_occ, "face": [fp[0], fp[1], fp[2]] })
        } else {
            json!({ "face": [fp[0], fp[1], fp[2]] })
        }
    } else {
        json!({
            "occurrence": b_occ,
            "point": [fallback_origin[0], fallback_origin[1], fallback_origin[2]],
            "z": [fallback_axis[0], fallback_axis[1], fallback_axis[2]]
        })
    };
    match run_cmd(
        "joint.as_built",
        json!({
            "type": "rigid",
            "name": name,
            "quiet": true,
            "a": a_occ,
            "b": b_occ,
            "at": at
        }),
    ) {
        Ok(_) => true,
        Err(e) => {
            log::log(
                Level::Warn,
                &tr_lib!(
                    format!("강체 조인트({name}) 생성 생략: {e:?}"),
                    format!("Skipped rigid joint ({name}): {e:?}")
                ),
            );
            false
        }
    }
}

/// 배관 축(`axis_z`)을 따라 뷰포트에서 직접 드래그 이동 및 360° 회전이 가능한
/// 원통 조인트(`joint.as_built` cylindrical)를 생성합니다.
pub fn create_cylindrical_joint_along_axis(
    a_occ: u64,
    b_occ: u64,
    origin: [f64; 3],
    axis_z: [f64; 3],
    slide_limits: Option<(f64, f64)>,
    name: &str,
) -> bool {
    if b_occ == 0 || a_occ == b_occ {
        return false;
    }
    let at_occ = if a_occ > 0 { a_occ } else { b_occ };
    let mut params = json!({
        "type": "cylindrical",
        "name": name,
        "quiet": true,
        "a": a_occ,
        "b": b_occ,
        "at": {
            "occurrence": at_occ,
            "point": [origin[0], origin[1], origin[2]],
            "z": [axis_z[0], axis_z[1], axis_z[2]]
        }
    });
    if let Some((min_s, max_s)) = slide_limits {
        let lo = min_s.min(0.0);
        let hi = max_s.max(0.0);
        if (hi - lo) >= 1.0 {
            if let Some(obj) = params.as_object_mut() {
                obj.insert("limits".into(), json!([Value::Null, [lo, hi]]));
            }
        }
    }
    match run_cmd("joint.as_built", params) {
        Ok(_) => true,
        Err(e) => {
            log::log(
                Level::Warn,
                &tr_lib!(
                    format!("원통 조인트({name}) 생성 생략: {e:?}"),
                    format!("Skipped cylindrical joint ({name}): {e:?}")
                ),
            );
            false
        }
    }
}

/// 밸브 본체 + 양쪽 상대 플랜지 + 가스켓을 하나의 강체 그룹(`joint.rigid_group`)으로 묶어
/// 뷰포트에서 밸브를 드래그/회전할 때 연결 부품이 한 덩어리로 함께 움직이도록 합니다.
pub fn create_rigid_group(occurrences: &[u64]) -> bool {
    let mut unique: Vec<u64> = Vec::new();
    for &occ in occurrences {
        if occ > 0 && !unique.contains(&occ) {
            unique.push(occ);
        }
    }
    if unique.len() < 2 {
        return false;
    }
    match run_cmd("joint.rigid_group", json!({ "occurrences": unique })) {
        Ok(_) => true,
        Err(e) => {
            log::log(
                Level::Warn,
                &tr_lib!(
                    format!("강체 그룹(joint.rigid_group) 묶기 생략: {e:?}"),
                    format!("Skipped joint.rigid_group: {e:?}")
                ),
            );
            false
        }
    }
}

/// 컴포넌트 이름·라이브러리 경로·구성을 바탕으로 SolidCraft v0.61.0 도면 Parts List(`assembly.bom`)용
/// 표준 품번(`part_number`), 품명(`description`), 규격(`standard`), 분류(`category`)를 산출합니다.
pub fn piping_bom_metadata(
    name: &str,
    rel_path: Option<&str>,
    config: Option<&str>,
) -> (String, String, &'static str, &'static str) {
    // `[Sketch "..."]` 같은 내부 경로 태그는 품번·품명에서 깔끔하게 제거
    let clean_base = if let Some(idx) = name.find('[') {
        let before = name[..idx].trim();
        let after = name[idx..]
            .find(']')
            .map(|e| name[idx + e + 1..].trim())
            .unwrap_or("");
        if after.is_empty() {
            before.to_string()
        } else {
            format!("{before} {after}")
        }
    } else {
        name.trim().to_string()
    };
    let low = format!(
        "{} {} {}",
        clean_base.to_ascii_lowercase(),
        rel_path.unwrap_or("").to_ascii_lowercase(),
        config.unwrap_or("").to_ascii_lowercase()
    );
    let tokens: Vec<&str> = low
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let has_tok = |t: &str| tokens.contains(&t);

    let is_asme = has_tok("asme")
        || low.contains("cl150")
        || low.contains("cl300")
        || low.contains("150#")
        || low.contains("300#");

    let is_ipe = low.contains("steel/ipe")
        || has_tok("ipe")
        || tokens.iter().any(|w| w.starts_with("ipe") && w.len() > 3 && w[3..].chars().all(|c| c.is_ascii_digit()));

    let is_steel_prefix = clean_base.starts_with("H-")
        || clean_base.starts_with("C-")
        || clean_base.starts_with("[-")
        || clean_base.starts_with("L-")
        || clean_base.starts_with("SHS")
        || clean_base.starts_with("RHS");
    let (std_name, cat_name) = if low.contains("insulation") || low.contains("cladding") {
        (
            "KS L 9102 / ASTM C547",
            if cfg!(feature = "en") { "Insulation" } else { "보온재" },
        )
    } else if low.contains("support")
        || low.contains("ubolt")
        || low.contains("u-bolt")
        || low.contains("shoe")
        || low.contains("hanger")
        || low.contains("trunnion")
    {
        (
            "MSS SP-58 / ASME B31.1",
            if cfg!(feature = "en") { "Support" } else { "서포트" },
        )
    } else if low.contains("flange") || low.contains("flanges/") {
        (
            if is_asme { "ASME B16.5" } else { "KS B 1503" },
            if cfg!(feature = "en") { "Flange" } else { "플랜지" },
        )
    } else if low.contains("valve")
        || low.contains("valves/")
        || has_tok("gate")
        || has_tok("ball")
        || has_tok("globe")
        || has_tok("check")
        || has_tok("butterfly")
    {
        (
            if is_asme { "ASME B16.10" } else { "KS B 2350" },
            if cfg!(feature = "en") { "Valve" } else { "밸브" },
        )
    } else if is_steel_prefix
        || low.contains("hbeam")
        || low.contains("channel")
        || has_tok("angle")
        || has_tok("shs")
        || is_ipe
        || low.contains("steel/")
    {
        (
            if is_ipe { "EN 10034 (IPE)" } else { "KS D 3502 / D 3568" },
            if cfg!(feature = "en") { "Structural Steel" } else { "구조용 형강" },
        )
    } else if low.contains("elbow")
        || low.contains("fittings/")
        || low.contains("reducer")
        || low.contains("wye")
        || low.contains("cross")
        || has_tok("tee")
    {
        (
            if is_asme { "ASME B16.9" } else { "KS B 1522" },
            if cfg!(feature = "en") { "Fitting" } else { "피팅" },
        )
    } else {
        (
            if is_asme { "ASME B36.10" } else { "KS D 3507 (SPP)" },
            if cfg!(feature = "en") { "Pipe" } else { "배관" },
        )
    };

    let pn: String = clean_base
        .split_whitespace()
        .map(|part| {
            part.chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let pn = if pn.is_empty() {
        config.unwrap_or("KS-ASME-PART").to_string()
    } else {
        pn
    };
    let desc = format!("{clean_base} ({std_name})");
    (pn, desc, std_name, cat_name)
}

fn apply_canonical_bom_metadata(
    comp_id: u64,
    bom: &BomOverride<'_>,
    material_name: Option<&str>,
) {
    if comp_id == 0 {
        return;
    }
    let mut props = json!({
        "standard": bom.standard,
        "category": bom.category
    });
    if let Some(map) = props.as_object_mut() {
        if let Some(mat) = material_name {
            map.insert("material".into(), json!(mat));
        }
        if let Some(bs) = bom.bolt_spec {
            map.insert("bolt_spec".into(), json!(bs));
        }
    }
    let _ = run_cmd(
        "component.metadata.set",
        json!({
            "component": comp_id,
            "part_number": bom.part_number,
            "description": bom.description,
            "properties": props
        }),
    );
}

fn apply_piping_bom_metadata(
    comp_id: u64,
    name: &str,
    rel_path: Option<&str>,
    config: Option<&str>,
    material_name: Option<&str>,
) {
    if comp_id == 0 {
        return;
    }
    let (pn, desc, std_name, cat_name) = piping_bom_metadata(name, rel_path, config);
    let mut props = json!({
        "standard": std_name,
        "category": cat_name
    });
    if let (Some(mat), Some(map)) = (material_name, props.as_object_mut()) {
        map.insert("material".into(), json!(mat));
    }
    let _ = run_cmd(
        "component.metadata.set",
        json!({
            "component": comp_id,
            "part_number": pn,
            "description": desc,
            "properties": props
        }),
    );
}

pub fn is_preview_mode() -> bool {
    run_cmd("plugin.preview", json!({}))
        .ok()
        .and_then(|v| v.get("preview").and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

/// SolidCraft v0.70+ `storage@0.1` 도면 내 플러그인 JSON 저장소 읽기.
/// 미지원 호스트나 저장 데이터 미존재 시 `None`을 반환합니다.
pub fn load_design_storage() -> Option<Value> {
    let res = run_cmd("storage.get", json!({})).ok()?;
    let doc = res.get("document")?;
    if doc.is_null() {
        None
    } else {
        Some(doc.clone())
    }
}

/// SolidCraft v0.70+ `storage@0.1` 도면 내 플러그인 JSON 저장소에 RFC 7396 병합 패치를 기록합니다.
/// 기존 문서가 없으면 `storage.set`으로 최초 생성하며, 구버전 호스트/프리뷰에서는 안전하게 무시됩니다.
pub fn save_design_storage_patch(patch: Value, is_preview: bool) {
    if is_preview {
        return;
    }
    if run_cmd("storage.patch", json!({ "patch": patch })).is_err() {
        let _ = run_cmd("storage.set", json!({ "document": patch }));
    }
}

/// 컴포넌트에 라인 번호·유체 서비스·보온 두께 메타데이터를 추가 기록합니다.
pub fn attach_line_service_metadata(
    comp_id: u64,
    line_number: Option<&str>,
    fluid: Option<crate::specs::FluidService>,
    insulation_mm: f64,
) {
    if comp_id == 0 {
        return;
    }
    let has_line = line_number.map(|s| !s.trim().is_empty()).unwrap_or(false);
    if !has_line && fluid.is_none() && insulation_mm < 0.5 {
        return;
    }
    let mut props = serde_json::Map::new();
    if let Some(ln) = line_number.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        props.insert("line_number".into(), json!(ln));
    }
    if let Some(fl) = fluid {
        props.insert("fluid_service".into(), json!(fl.code()));
    }
    if insulation_mm >= 0.5 {
        props.insert("insulation_mm".into(), json!(format!("{insulation_mm:.0}mm")));
    }
    let _ = run_cmd(
        "component.metadata.set",
        json!({
            "component": comp_id,
            "properties": Value::Object(props)
        }),
    );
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

    #[test]
    fn piping_bom_metadata_classification() {
        let (pn, desc, std_s, _) = piping_bom_metadata("KS_10K_SO_RF_DN50", Some("flanges/ks_10k_so_rf.sc"), Some("DN50"));
        assert_eq!(pn, "KS_10K_SO_RF_DN50");
        assert!(desc.contains("KS B 1503"));
        assert_eq!(std_s, "KS B 1503");

        let (pn_f, desc_f, std_f, _) = piping_bom_metadata("Pipe KS DN50 SCHSPP [Sketch \"PipePathSk\"] FlangeEnd", None, None);
        assert_eq!(pn_f, "Pipe-KS-DN50-SCHSPP-FlangeEnd");
        assert_eq!(std_f, "KS B 1503");
        assert!(desc_f.contains("KS B 1503"));

        let (_, _, std_p, _) = piping_bom_metadata("Pipe KS DN50 SCHSPP", Some("pipes/pipe.sc"), Some("KS_DN50_SPP"));
        assert_eq!(std_p, "KS D 3507 (SPP)");

        let (_, desc2, std2, _) = piping_bom_metadata("ASME_Elbow90_LR_DN100", Some("fittings/elbow90_lr.sc"), Some("DN100"));
        assert!(desc2.contains("ASME B16.9"));
        assert_eq!(std2, "ASME B16.9");

        let (_, _, std3, _) = piping_bom_metadata("H-200x200x8x12 L1000", None, None);
        assert_eq!(std3, "KS D 3502 / D 3568");

        let (_, _, std4, _) = piping_bom_metadata("IPE_200", Some("steel/ipe.sc"), Some("IPE200"));
        assert_eq!(std4, "EN 10034 (IPE)");

        let (pn_e, desc_e, std_e, _) = piping_bom_metadata("Pipe KS DN50 SCHSPP [Edge GuideBox]", None, None);
        assert_eq!(pn_e, "Pipe-KS-DN50-SCHSPP");
        assert_eq!(std_e, "KS D 3507 (SPP)");
        assert!(desc_e.contains("KS D 3507 (SPP)"));
    }

    #[test]
    fn material_preset_parsing() {
        assert_eq!(MaterialPreset::from_opt(None), None);
        assert_eq!(MaterialPreset::from_opt(Some("default")), None);
        assert_eq!(MaterialPreset::from_opt(Some("sus304")), Some(MaterialPreset::Sus304));
        assert_eq!(MaterialPreset::from_opt(Some("carbon_steel")), Some(MaterialPreset::CarbonSteel));
        assert_eq!(MaterialPreset::from_opt(Some("pvc")), Some(MaterialPreset::Pvc));
        assert!((MaterialPreset::Sus304.density_g_cm3() - 7.93).abs() < 1e-9);
    }
}
