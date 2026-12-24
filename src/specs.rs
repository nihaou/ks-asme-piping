//! SolidCraft 배관·플랜지·형강 표준 규격 통합 데이터 테이블 (단위: mm / kg)
//!
//! - ASME B36.10 (2022) 배관 파이프: 295종 (DN6 ~ DN1200)
//! - ASME B16.5 (2025) 플랜지: 136종 (CL150 ~ CL2500, DN15 ~ DN600)
//! - 국제 표준 형강: 등변 ㄱ형강 17종, IPE 12종, 정사각관 13종 (총 42종)
//! - KS D 3507 (SPP) / KS D 3562 (SPPS Sch 40, Sch 80) 배관 파이프: 57종 (15A ~ 500A)
//! - KS B 1503 10K / 20K 플랜지: 42종 (15A ~ 600A)
//! - 전체 총합: 572종

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standard {
    Asme,
    Ks,
}

/// 배관 파이프 규격 (ASME B36.10 / KS D 3507 SPP / KS D 3562 SPPS)
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct PipeSpec {
    pub std: Standard,
    pub nps: &'static str,
    pub dn: u16,
    pub sch: &'static str,
    pub od: f64,
    pub wt: f64,
    pub weight_kg_m: f64,
}

impl PipeSpec {
    /// 내경 ID (mm)
    #[inline]
    pub fn id(&self) -> f64 {
        (self.od - 2.0 * self.wt).max(0.0)
    }
}

/// 플랜지 규격 (ASME B16.5 / KS B 1503)
/// 규격상 미지원 항목(예: ASME CL1500+ Slip-On, KS 10K 판형 허브 등)은 `None`으로 표현
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct FlangeSpec {
    pub std: Standard,
    pub rating: &'static str,
    pub nps: &'static str,
    pub dn: u16,
    pub od: f64,
    pub tf: f64,
    pub hub_x: Option<f64>,
    pub neck_ah: Option<f64>,
    pub y_so: Option<f64>,
    pub y_wn: Option<f64>,
    pub bore_so: Option<f64>,
    pub bore_wn: Option<f64>,
    pub hub_h: Option<f64>,
    pub pcd: f64,
    pub bolt_hole_d: f64,
    pub bolt_qty: u8,
    pub rf_od: f64,
    pub rf_h: f64,
    pub mass_wn_kg: Option<f64>,
    pub mass_so_kg: Option<f64>,
    pub mass_bl_kg: Option<f64>,
}

/// 등변 ㄱ형강 (Angle Equal)
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct AngleSpec {
    pub name: &'static str,
    pub a: f64,
    pub t: f64,
    pub r1: f64,
    pub r2: f64,
    pub weight_kg_m: f64,
}

/// I형강 (I-Section IPE)
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct IpeSpec {
    pub name: &'static str,
    pub h: f64,
    pub b: f64,
    pub tw: f64,
    pub tf: f64,
    pub r: f64,
    pub weight_kg_m: f64,
}

/// 정사각관 (Square Tube)
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct SqTubeSpec {
    pub name: &'static str,
    pub b: f64,
    pub t: f64,
    pub weight_kg_m: f64,
}

// ============================================================================
// 1. 배관 파이프 테이블 (ASME B36.10: 295종 + KS SPP/Sch40/Sch80: 57종)
// ============================================================================
pub const PIPES: &[PipeSpec] = &[
    // --- ASME B36.10 (2022) 전체 295종 ---
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "10", od: 10.29, wt: 1.24, weight_kg_m: 0.28 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "30", od: 10.29, wt: 1.45, weight_kg_m: 0.32 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "40", od: 10.29, wt: 1.73, weight_kg_m: 0.37 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "STD", od: 10.29, wt: 1.73, weight_kg_m: 0.37 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "80", od: 10.29, wt: 2.41, weight_kg_m: 0.47 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "XS", od: 10.29, wt: 2.41, weight_kg_m: 0.47 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "160", od: 10.29, wt: 3.15, weight_kg_m: 0.55 },
    PipeSpec { std: Standard::Asme, nps: "1/8", dn: 6, sch: "XXS", od: 10.29, wt: 4.83, weight_kg_m: 0.65 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "10", od: 13.72, wt: 1.65, weight_kg_m: 0.49 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "30", od: 13.72, wt: 1.85, weight_kg_m: 0.54 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "40", od: 13.72, wt: 2.24, weight_kg_m: 0.63 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "STD", od: 13.72, wt: 2.24, weight_kg_m: 0.63 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "80", od: 13.72, wt: 3.02, weight_kg_m: 0.8 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "XS", od: 13.72, wt: 3.02, weight_kg_m: 0.8 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "160", od: 13.72, wt: 3.68, weight_kg_m: 0.91 },
    PipeSpec { std: Standard::Asme, nps: "1/4", dn: 8, sch: "XXS", od: 13.72, wt: 6.05, weight_kg_m: 1.14 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "10", od: 17.14, wt: 1.65, weight_kg_m: 0.63 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "30", od: 17.14, wt: 1.85, weight_kg_m: 0.7 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "40", od: 17.14, wt: 2.31, weight_kg_m: 0.84 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "STD", od: 17.14, wt: 2.31, weight_kg_m: 0.84 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "80", od: 17.14, wt: 3.2, weight_kg_m: 1.1 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "XS", od: 17.14, wt: 3.2, weight_kg_m: 1.1 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "160", od: 17.14, wt: 4.01, weight_kg_m: 1.3 },
    PipeSpec { std: Standard::Asme, nps: "3/8", dn: 10, sch: "XXS", od: 17.14, wt: 6.4, weight_kg_m: 1.7 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "5", od: 21.34, wt: 1.65, weight_kg_m: 0.8 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "10", od: 21.34, wt: 2.11, weight_kg_m: 1.0 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "30", od: 21.34, wt: 2.41, weight_kg_m: 1.13 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "40", od: 21.34, wt: 2.77, weight_kg_m: 1.27 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "STD", od: 21.34, wt: 2.77, weight_kg_m: 1.27 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "80", od: 21.34, wt: 3.73, weight_kg_m: 1.62 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "XS", od: 21.34, wt: 3.73, weight_kg_m: 1.62 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "160", od: 21.34, wt: 4.78, weight_kg_m: 1.95 },
    PipeSpec { std: Standard::Asme, nps: "1/2", dn: 15, sch: "XXS", od: 21.34, wt: 7.47, weight_kg_m: 2.56 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "5", od: 26.67, wt: 1.65, weight_kg_m: 1.02 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "10", od: 26.67, wt: 2.11, weight_kg_m: 1.28 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "30", od: 26.67, wt: 2.41, weight_kg_m: 1.44 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "40", od: 26.67, wt: 2.87, weight_kg_m: 1.68 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "STD", od: 26.67, wt: 2.87, weight_kg_m: 1.68 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "80", od: 26.67, wt: 3.91, weight_kg_m: 2.19 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "XS", od: 26.67, wt: 3.91, weight_kg_m: 2.19 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "160", od: 26.67, wt: 5.56, weight_kg_m: 2.89 },
    PipeSpec { std: Standard::Asme, nps: "3/4", dn: 20, sch: "XXS", od: 26.67, wt: 7.82, weight_kg_m: 3.64 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "5", od: 33.4, wt: 1.65, weight_kg_m: 1.29 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "10", od: 33.4, wt: 2.77, weight_kg_m: 2.09 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "30", od: 33.4, wt: 2.9, weight_kg_m: 2.18 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "40", od: 33.4, wt: 3.38, weight_kg_m: 2.5 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "STD", od: 33.4, wt: 3.38, weight_kg_m: 2.5 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "80", od: 33.4, wt: 4.55, weight_kg_m: 3.24 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "XS", od: 33.4, wt: 4.55, weight_kg_m: 3.24 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "160", od: 33.4, wt: 6.35, weight_kg_m: 4.24 },
    PipeSpec { std: Standard::Asme, nps: "1", dn: 25, sch: "XXS", od: 33.4, wt: 9.09, weight_kg_m: 5.45 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "5", od: 42.16, wt: 1.65, weight_kg_m: 1.65 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "10", od: 42.16, wt: 2.77, weight_kg_m: 2.69 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "30", od: 42.16, wt: 2.97, weight_kg_m: 2.87 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "40", od: 42.16, wt: 3.56, weight_kg_m: 3.39 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "STD", od: 42.16, wt: 3.56, weight_kg_m: 3.39 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "80", od: 42.16, wt: 4.85, weight_kg_m: 4.46 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "XS", od: 42.16, wt: 4.85, weight_kg_m: 4.46 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "160", od: 42.16, wt: 6.35, weight_kg_m: 5.61 },
    PipeSpec { std: Standard::Asme, nps: "1 1/4", dn: 32, sch: "XXS", od: 42.16, wt: 9.7, weight_kg_m: 7.76 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "5", od: 48.26, wt: 1.65, weight_kg_m: 1.9 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "10", od: 48.26, wt: 2.77, weight_kg_m: 3.11 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "30", od: 48.26, wt: 3.18, weight_kg_m: 3.54 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "40", od: 48.26, wt: 3.68, weight_kg_m: 4.05 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "STD", od: 48.26, wt: 3.68, weight_kg_m: 4.05 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "80", od: 48.26, wt: 5.08, weight_kg_m: 5.41 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "XS", od: 48.26, wt: 5.08, weight_kg_m: 5.41 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "160", od: 48.26, wt: 7.14, weight_kg_m: 7.24 },
    PipeSpec { std: Standard::Asme, nps: "1 1/2", dn: 40, sch: "XXS", od: 48.26, wt: 10.16, weight_kg_m: 9.55 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "5", od: 60.32, wt: 1.65, weight_kg_m: 2.39 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "10", od: 60.32, wt: 2.77, weight_kg_m: 3.93 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "30", od: 60.32, wt: 3.18, weight_kg_m: 4.48 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "40", od: 60.32, wt: 3.91, weight_kg_m: 5.44 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "STD", od: 60.32, wt: 3.91, weight_kg_m: 5.44 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "80", od: 60.32, wt: 5.54, weight_kg_m: 7.48 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "XS", od: 60.32, wt: 5.54, weight_kg_m: 7.48 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "160", od: 60.32, wt: 8.74, weight_kg_m: 11.12 },
    PipeSpec { std: Standard::Asme, nps: "2", dn: 50, sch: "XXS", od: 60.32, wt: 11.07, weight_kg_m: 13.45 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "5", od: 73.02, wt: 2.11, weight_kg_m: 3.69 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "10", od: 73.02, wt: 3.05, weight_kg_m: 5.26 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "30", od: 73.02, wt: 4.78, weight_kg_m: 8.04 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "40", od: 73.02, wt: 5.16, weight_kg_m: 8.64 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "STD", od: 73.02, wt: 5.16, weight_kg_m: 8.64 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "80", od: 73.02, wt: 7.01, weight_kg_m: 11.41 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "XS", od: 73.02, wt: 7.01, weight_kg_m: 11.41 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "160", od: 73.02, wt: 9.52, weight_kg_m: 14.91 },
    PipeSpec { std: Standard::Asme, nps: "2 1/2", dn: 65, sch: "XXS", od: 73.02, wt: 14.02, weight_kg_m: 20.4 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "5", od: 88.9, wt: 2.11, weight_kg_m: 4.52 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "10", od: 88.9, wt: 3.05, weight_kg_m: 6.46 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "30", od: 88.9, wt: 4.78, weight_kg_m: 9.92 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "40", od: 88.9, wt: 5.49, weight_kg_m: 11.29 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "STD", od: 88.9, wt: 5.49, weight_kg_m: 11.29 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "80", od: 88.9, wt: 7.62, weight_kg_m: 15.27 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "XS", od: 88.9, wt: 7.62, weight_kg_m: 15.27 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "160", od: 88.9, wt: 11.13, weight_kg_m: 21.35 },
    PipeSpec { std: Standard::Asme, nps: "3", dn: 80, sch: "XXS", od: 88.9, wt: 15.24, weight_kg_m: 27.68 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "5", od: 101.6, wt: 2.11, weight_kg_m: 5.18 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "10", od: 101.6, wt: 3.05, weight_kg_m: 7.41 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "30", od: 101.6, wt: 4.78, weight_kg_m: 11.41 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "40", od: 101.6, wt: 5.74, weight_kg_m: 13.57 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "STD", od: 101.6, wt: 5.74, weight_kg_m: 13.57 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "80", od: 101.6, wt: 8.08, weight_kg_m: 18.64 },
    PipeSpec { std: Standard::Asme, nps: "3 1/2", dn: 90, sch: "XS", od: 101.6, wt: 8.08, weight_kg_m: 18.64 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "5", od: 114.3, wt: 2.11, weight_kg_m: 5.84 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "10", od: 114.3, wt: 3.05, weight_kg_m: 8.37 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "30", od: 114.3, wt: 4.78, weight_kg_m: 12.91 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "40", od: 114.3, wt: 6.02, weight_kg_m: 16.08 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "STD", od: 114.3, wt: 6.02, weight_kg_m: 16.08 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "80", od: 114.3, wt: 8.56, weight_kg_m: 22.32 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "XS", od: 114.3, wt: 8.56, weight_kg_m: 22.32 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "120", od: 114.3, wt: 11.13, weight_kg_m: 28.32 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "160", od: 114.3, wt: 13.49, weight_kg_m: 33.54 },
    PipeSpec { std: Standard::Asme, nps: "4", dn: 100, sch: "XXS", od: 114.3, wt: 17.12, weight_kg_m: 41.03 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "5", od: 141.3, wt: 2.77, weight_kg_m: 9.46 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "10", od: 141.3, wt: 3.4, weight_kg_m: 11.56 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "40", od: 141.3, wt: 6.55, weight_kg_m: 21.77 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "STD", od: 141.3, wt: 6.55, weight_kg_m: 21.77 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "80", od: 141.3, wt: 9.52, weight_kg_m: 30.94 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "XS", od: 141.3, wt: 9.52, weight_kg_m: 30.94 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "120", od: 141.3, wt: 12.7, weight_kg_m: 40.28 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "160", od: 141.3, wt: 15.88, weight_kg_m: 49.12 },
    PipeSpec { std: Standard::Asme, nps: "5", dn: 125, sch: "XXS", od: 141.3, wt: 19.05, weight_kg_m: 57.43 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "5", od: 168.28, wt: 2.77, weight_kg_m: 11.31 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "10", od: 168.28, wt: 3.4, weight_kg_m: 13.83 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "40", od: 168.28, wt: 7.11, weight_kg_m: 28.26 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "STD", od: 168.28, wt: 7.11, weight_kg_m: 28.26 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "80", od: 168.28, wt: 10.97, weight_kg_m: 42.56 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "XS", od: 168.28, wt: 10.97, weight_kg_m: 42.56 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "120", od: 168.28, wt: 14.27, weight_kg_m: 54.2 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "160", od: 168.28, wt: 18.26, weight_kg_m: 67.56 },
    PipeSpec { std: Standard::Asme, nps: "6", dn: 150, sch: "XXS", od: 168.28, wt: 21.95, weight_kg_m: 79.21 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "5", od: 219.08, wt: 2.77, weight_kg_m: 14.78 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "10", od: 219.08, wt: 3.76, weight_kg_m: 19.97 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "20", od: 219.08, wt: 6.35, weight_kg_m: 33.31 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "30", od: 219.08, wt: 7.04, weight_kg_m: 36.81 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "40", od: 219.08, wt: 8.18, weight_kg_m: 42.55 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "STD", od: 219.08, wt: 8.18, weight_kg_m: 42.55 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "60", od: 219.08, wt: 10.31, weight_kg_m: 53.08 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "80", od: 219.08, wt: 12.7, weight_kg_m: 64.64 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "XS", od: 219.08, wt: 12.7, weight_kg_m: 64.64 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "100", od: 219.08, wt: 15.09, weight_kg_m: 75.91 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "120", od: 219.08, wt: 18.26, weight_kg_m: 90.43 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "140", od: 219.08, wt: 20.62, weight_kg_m: 100.92 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "XXS", od: 219.08, wt: 22.22, weight_kg_m: 107.88 },
    PipeSpec { std: Standard::Asme, nps: "8", dn: 200, sch: "160", od: 219.08, wt: 23.01, weight_kg_m: 111.26 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "5", od: 273.0, wt: 3.4, weight_kg_m: 22.61 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "10", od: 273.0, wt: 4.19, weight_kg_m: 27.78 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "20", od: 273.0, wt: 6.35, weight_kg_m: 41.76 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "30", od: 273.0, wt: 7.8, weight_kg_m: 51.01 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "40", od: 273.0, wt: 9.27, weight_kg_m: 60.29 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "STD", od: 273.0, wt: 9.27, weight_kg_m: 60.29 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "60", od: 273.0, wt: 12.7, weight_kg_m: 81.53 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "XS", od: 273.0, wt: 12.7, weight_kg_m: 81.53 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "80", od: 273.0, wt: 15.09, weight_kg_m: 95.98 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "100", od: 273.0, wt: 18.26, weight_kg_m: 114.71 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "120", od: 273.0, wt: 21.44, weight_kg_m: 133.01 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "140", od: 273.0, wt: 25.4, weight_kg_m: 155.1 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "XXS", od: 273.0, wt: 25.4, weight_kg_m: 155.1 },
    PipeSpec { std: Standard::Asme, nps: "10", dn: 250, sch: "160", od: 273.0, wt: 28.58, weight_kg_m: 172.27 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "5", od: 323.8, wt: 3.96, weight_kg_m: 31.24 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "10", od: 323.8, wt: 4.57, weight_kg_m: 35.98 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "20", od: 323.8, wt: 6.35, weight_kg_m: 49.71 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "30", od: 323.8, wt: 8.38, weight_kg_m: 65.19 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "STD", od: 323.8, wt: 9.52, weight_kg_m: 73.79 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "40", od: 323.8, wt: 10.31, weight_kg_m: 79.71 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "XS", od: 323.8, wt: 12.7, weight_kg_m: 97.44 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "60", od: 323.8, wt: 14.27, weight_kg_m: 108.93 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "80", od: 323.8, wt: 17.48, weight_kg_m: 132.05 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "100", od: 323.8, wt: 21.44, weight_kg_m: 159.87 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "120", od: 323.8, wt: 25.4, weight_kg_m: 186.92 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "XXS", od: 323.8, wt: 25.4, weight_kg_m: 186.92 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "140", od: 323.8, wt: 28.58, weight_kg_m: 208.08 },
    PipeSpec { std: Standard::Asme, nps: "12", dn: 300, sch: "160", od: 323.8, wt: 33.32, weight_kg_m: 238.69 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "5", od: 355.6, wt: 3.96, weight_kg_m: 34.34 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "10", od: 355.6, wt: 6.35, weight_kg_m: 54.69 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "20", od: 355.6, wt: 7.92, weight_kg_m: 67.91 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "30", od: 355.6, wt: 9.52, weight_kg_m: 81.25 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "STD", od: 355.6, wt: 9.52, weight_kg_m: 81.25 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "40", od: 355.6, wt: 11.13, weight_kg_m: 94.55 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "XS", od: 355.6, wt: 12.7, weight_kg_m: 107.4 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "60", od: 355.6, wt: 15.09, weight_kg_m: 126.72 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "80", od: 355.6, wt: 19.05, weight_kg_m: 158.11 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "100", od: 355.6, wt: 23.83, weight_kg_m: 194.98 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "120", od: 355.6, wt: 27.79, weight_kg_m: 224.66 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "140", od: 355.6, wt: 31.75, weight_kg_m: 253.58 },
    PipeSpec { std: Standard::Asme, nps: "14", dn: 350, sch: "160", od: 355.6, wt: 35.71, weight_kg_m: 281.72 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "5", od: 406.4, wt: 4.19, weight_kg_m: 41.56 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "10", od: 406.4, wt: 6.35, weight_kg_m: 62.65 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "20", od: 406.4, wt: 7.92, weight_kg_m: 77.83 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "30", od: 406.4, wt: 9.52, weight_kg_m: 93.18 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "STD", od: 406.4, wt: 9.52, weight_kg_m: 93.18 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "40", od: 406.4, wt: 12.7, weight_kg_m: 123.31 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "XS", od: 406.4, wt: 12.7, weight_kg_m: 123.31 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "60", od: 406.4, wt: 16.66, weight_kg_m: 160.13 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "80", od: 406.4, wt: 21.44, weight_kg_m: 203.54 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "100", od: 406.4, wt: 26.19, weight_kg_m: 245.57 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "120", od: 406.4, wt: 30.96, weight_kg_m: 286.66 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "140", od: 406.4, wt: 36.53, weight_kg_m: 333.21 },
    PipeSpec { std: Standard::Asme, nps: "16", dn: 400, sch: "160", od: 406.4, wt: 40.49, weight_kg_m: 365.38 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "5", od: 457.2, wt: 4.19, weight_kg_m: 46.81 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "10", od: 457.2, wt: 6.35, weight_kg_m: 70.6 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "20", od: 457.2, wt: 7.92, weight_kg_m: 87.75 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "STD", od: 457.2, wt: 9.52, weight_kg_m: 105.11 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "30", od: 457.2, wt: 11.13, weight_kg_m: 122.44 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "XS", od: 457.2, wt: 12.7, weight_kg_m: 139.22 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "40", od: 457.2, wt: 14.27, weight_kg_m: 155.88 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "60", od: 457.2, wt: 19.05, weight_kg_m: 205.84 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "80", od: 457.2, wt: 23.83, weight_kg_m: 254.68 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "100", od: 457.2, wt: 29.36, weight_kg_m: 309.78 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "120", od: 457.2, wt: 34.92, weight_kg_m: 363.66 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "140", od: 457.2, wt: 39.67, weight_kg_m: 408.48 },
    PipeSpec { std: Standard::Asme, nps: "18", dn: 450, sch: "160", od: 457.2, wt: 45.24, weight_kg_m: 459.62 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "5", od: 508.0, wt: 4.78, weight_kg_m: 59.32 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "10", od: 508.0, wt: 6.35, weight_kg_m: 78.56 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "20", od: 508.0, wt: 9.52, weight_kg_m: 117.03 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "STD", od: 508.0, wt: 9.52, weight_kg_m: 117.03 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "30", od: 508.0, wt: 12.7, weight_kg_m: 155.13 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "XS", od: 508.0, wt: 12.7, weight_kg_m: 155.13 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "40", od: 508.0, wt: 15.09, weight_kg_m: 183.43 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "60", od: 508.0, wt: 20.62, weight_kg_m: 247.84 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "80", od: 508.0, wt: 26.19, weight_kg_m: 311.19 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "100", od: 508.0, wt: 32.54, weight_kg_m: 381.55 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "120", od: 508.0, wt: 38.1, weight_kg_m: 441.52 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "140", od: 508.0, wt: 44.45, weight_kg_m: 508.15 },
    PipeSpec { std: Standard::Asme, nps: "20", dn: 500, sch: "160", od: 508.0, wt: 50.01, weight_kg_m: 564.85 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "5", od: 558.8, wt: 4.78, weight_kg_m: 65.31 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "10", od: 558.8, wt: 6.35, weight_kg_m: 86.51 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "20", od: 558.8, wt: 9.52, weight_kg_m: 128.96 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "STD", od: 558.8, wt: 9.52, weight_kg_m: 128.96 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "30", od: 558.8, wt: 12.7, weight_kg_m: 171.04 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "XS", od: 558.8, wt: 12.7, weight_kg_m: 171.04 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "60", od: 558.8, wt: 22.22, weight_kg_m: 294.03 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "80", od: 558.8, wt: 28.58, weight_kg_m: 373.71 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "100", od: 558.8, wt: 34.92, weight_kg_m: 451.15 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "120", od: 558.8, wt: 41.28, weight_kg_m: 526.85 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "140", od: 558.8, wt: 47.62, weight_kg_m: 600.32 },
    PipeSpec { std: Standard::Asme, nps: "22", dn: 550, sch: "160", od: 558.8, wt: 53.98, weight_kg_m: 672.03 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "5", od: 609.6, wt: 5.54, weight_kg_m: 82.53 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "10", od: 609.6, wt: 6.35, weight_kg_m: 94.47 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "20", od: 609.6, wt: 9.52, weight_kg_m: 140.89 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "STD", od: 609.6, wt: 9.52, weight_kg_m: 140.89 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "XS", od: 609.6, wt: 12.7, weight_kg_m: 186.95 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "30", od: 609.6, wt: 14.27, weight_kg_m: 209.51 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "40", od: 609.6, wt: 17.48, weight_kg_m: 255.25 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "60", od: 609.6, wt: 24.61, weight_kg_m: 355.04 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "80", od: 609.6, wt: 30.96, weight_kg_m: 441.8 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "100", od: 609.6, wt: 38.89, weight_kg_m: 547.36 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "120", od: 609.6, wt: 46.02, weight_kg_m: 639.62 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "140", od: 609.6, wt: 52.37, weight_kg_m: 719.68 },
    PipeSpec { std: Standard::Asme, nps: "24", dn: 600, sch: "160", od: 609.6, wt: 59.54, weight_kg_m: 807.68 },
    PipeSpec { std: Standard::Asme, nps: "26", dn: 650, sch: "10", od: 660.4, wt: 7.92, weight_kg_m: 127.44 },
    PipeSpec { std: Standard::Asme, nps: "26", dn: 650, sch: "STD", od: 660.4, wt: 9.52, weight_kg_m: 152.81 },
    PipeSpec { std: Standard::Asme, nps: "26", dn: 650, sch: "20", od: 660.4, wt: 12.7, weight_kg_m: 202.86 },
    PipeSpec { std: Standard::Asme, nps: "26", dn: 650, sch: "XS", od: 660.4, wt: 12.7, weight_kg_m: 202.86 },
    PipeSpec { std: Standard::Asme, nps: "28", dn: 700, sch: "10", od: 711.2, wt: 7.92, weight_kg_m: 137.36 },
    PipeSpec { std: Standard::Asme, nps: "28", dn: 700, sch: "STD", od: 711.2, wt: 9.52, weight_kg_m: 164.74 },
    PipeSpec { std: Standard::Asme, nps: "28", dn: 700, sch: "20", od: 711.2, wt: 12.7, weight_kg_m: 218.77 },
    PipeSpec { std: Standard::Asme, nps: "28", dn: 700, sch: "XS", od: 711.2, wt: 12.7, weight_kg_m: 218.77 },
    PipeSpec { std: Standard::Asme, nps: "28", dn: 700, sch: "30", od: 711.2, wt: 15.88, weight_kg_m: 272.3 },
    PipeSpec { std: Standard::Asme, nps: "30", dn: 750, sch: "5", od: 762.0, wt: 6.35, weight_kg_m: 118.34 },
    PipeSpec { std: Standard::Asme, nps: "30", dn: 750, sch: "10", od: 762.0, wt: 7.92, weight_kg_m: 147.29 },
    PipeSpec { std: Standard::Asme, nps: "30", dn: 750, sch: "STD", od: 762.0, wt: 9.52, weight_kg_m: 176.67 },
    PipeSpec { std: Standard::Asme, nps: "30", dn: 750, sch: "20", od: 762.0, wt: 12.7, weight_kg_m: 234.68 },
    PipeSpec { std: Standard::Asme, nps: "30", dn: 750, sch: "XS", od: 762.0, wt: 12.7, weight_kg_m: 234.68 },
    PipeSpec { std: Standard::Asme, nps: "30", dn: 750, sch: "30", od: 762.0, wt: 15.88, weight_kg_m: 292.2 },
    PipeSpec { std: Standard::Asme, nps: "32", dn: 800, sch: "10", od: 813.0, wt: 7.92, weight_kg_m: 157.25 },
    PipeSpec { std: Standard::Asme, nps: "32", dn: 800, sch: "STD", od: 813.0, wt: 9.52, weight_kg_m: 188.64 },
    PipeSpec { std: Standard::Asme, nps: "32", dn: 800, sch: "20", od: 813.0, wt: 12.7, weight_kg_m: 250.65 },
    PipeSpec { std: Standard::Asme, nps: "32", dn: 800, sch: "XS", od: 813.0, wt: 12.7, weight_kg_m: 250.65 },
    PipeSpec { std: Standard::Asme, nps: "32", dn: 800, sch: "30", od: 813.0, wt: 15.88, weight_kg_m: 312.17 },
    PipeSpec { std: Standard::Asme, nps: "32", dn: 800, sch: "40", od: 813.0, wt: 17.48, weight_kg_m: 342.94 },
    PipeSpec { std: Standard::Asme, nps: "34", dn: 850, sch: "10", od: 864.0, wt: 7.92, weight_kg_m: 167.21 },
    PipeSpec { std: Standard::Asme, nps: "34", dn: 850, sch: "STD", od: 864.0, wt: 9.52, weight_kg_m: 200.61 },
    PipeSpec { std: Standard::Asme, nps: "34", dn: 850, sch: "20", od: 864.0, wt: 12.7, weight_kg_m: 266.63 },
    PipeSpec { std: Standard::Asme, nps: "34", dn: 850, sch: "XS", od: 864.0, wt: 12.7, weight_kg_m: 266.63 },
    PipeSpec { std: Standard::Asme, nps: "34", dn: 850, sch: "30", od: 864.0, wt: 15.88, weight_kg_m: 332.14 },
    PipeSpec { std: Standard::Asme, nps: "34", dn: 850, sch: "40", od: 864.0, wt: 17.48, weight_kg_m: 364.92 },
    PipeSpec { std: Standard::Asme, nps: "36", dn: 900, sch: "10", od: 914.0, wt: 7.92, weight_kg_m: 176.97 },
    PipeSpec { std: Standard::Asme, nps: "36", dn: 900, sch: "STD", od: 914.0, wt: 9.52, weight_kg_m: 212.35 },
    PipeSpec { std: Standard::Asme, nps: "36", dn: 900, sch: "20", od: 914.0, wt: 12.7, weight_kg_m: 282.29 },
    PipeSpec { std: Standard::Asme, nps: "36", dn: 900, sch: "XS", od: 914.0, wt: 12.7, weight_kg_m: 282.29 },
    PipeSpec { std: Standard::Asme, nps: "36", dn: 900, sch: "30", od: 914.0, wt: 15.88, weight_kg_m: 351.73 },
    PipeSpec { std: Standard::Asme, nps: "36", dn: 900, sch: "40", od: 914.0, wt: 19.05, weight_kg_m: 420.45 },
    PipeSpec { std: Standard::Asme, nps: "38", dn: 950, sch: "STD", od: 965.0, wt: 9.52, weight_kg_m: 224.33 },
    PipeSpec { std: Standard::Asme, nps: "38", dn: 950, sch: "XS", od: 965.0, wt: 12.7, weight_kg_m: 298.26 },
    PipeSpec { std: Standard::Asme, nps: "40", dn: 1000, sch: "STD", od: 1016.0, wt: 9.52, weight_kg_m: 236.3 },
    PipeSpec { std: Standard::Asme, nps: "40", dn: 1000, sch: "XS", od: 1016.0, wt: 12.7, weight_kg_m: 314.23 },
    PipeSpec { std: Standard::Asme, nps: "42", dn: 1050, sch: "STD", od: 1067.0, wt: 9.52, weight_kg_m: 248.27 },
    PipeSpec { std: Standard::Asme, nps: "42", dn: 1050, sch: "XS", od: 1067.0, wt: 12.7, weight_kg_m: 330.21 },
    PipeSpec { std: Standard::Asme, nps: "44", dn: 1100, sch: "STD", od: 1118.0, wt: 9.52, weight_kg_m: 260.25 },
    PipeSpec { std: Standard::Asme, nps: "44", dn: 1100, sch: "XS", od: 1118.0, wt: 12.7, weight_kg_m: 346.18 },
    PipeSpec { std: Standard::Asme, nps: "46", dn: 1150, sch: "STD", od: 1168.0, wt: 9.52, weight_kg_m: 271.99 },
    PipeSpec { std: Standard::Asme, nps: "46", dn: 1150, sch: "XS", od: 1168.0, wt: 12.7, weight_kg_m: 361.84 },
    PipeSpec { std: Standard::Asme, nps: "48", dn: 1200, sch: "STD", od: 1219.0, wt: 9.52, weight_kg_m: 283.96 },
    PipeSpec { std: Standard::Asme, nps: "48", dn: 1200, sch: "XS", od: 1219.0, wt: 12.7, weight_kg_m: 377.81 },
    // --- KS D 3507 (SPP) / KS D 3562 (SPPS Sch 40, Sch 80) 57종 ---
    PipeSpec { std: Standard::Ks, nps: "1/2", dn: 15, sch: "SPP", od: 21.7, wt: 2.8, weight_kg_m: 1.31 },
    PipeSpec { std: Standard::Ks, nps: "3/4", dn: 20, sch: "SPP", od: 27.2, wt: 2.8, weight_kg_m: 1.68 },
    PipeSpec { std: Standard::Ks, nps: "1", dn: 25, sch: "SPP", od: 34.0, wt: 3.2, weight_kg_m: 2.43 },
    PipeSpec { std: Standard::Ks, nps: "1 1/4", dn: 32, sch: "SPP", od: 42.7, wt: 3.5, weight_kg_m: 3.38 },
    PipeSpec { std: Standard::Ks, nps: "1 1/2", dn: 40, sch: "SPP", od: 48.6, wt: 3.5, weight_kg_m: 3.89 },
    PipeSpec { std: Standard::Ks, nps: "2", dn: 50, sch: "SPP", od: 60.5, wt: 3.8, weight_kg_m: 5.31 },
    PipeSpec { std: Standard::Ks, nps: "2 1/2", dn: 65, sch: "SPP", od: 76.3, wt: 4.2, weight_kg_m: 7.47 },
    PipeSpec { std: Standard::Ks, nps: "3", dn: 80, sch: "SPP", od: 89.1, wt: 4.2, weight_kg_m: 8.79 },
    PipeSpec { std: Standard::Ks, nps: "3 1/2", dn: 90, sch: "SPP", od: 101.6, wt: 4.2, weight_kg_m: 10.09 },
    PipeSpec { std: Standard::Ks, nps: "4", dn: 100, sch: "SPP", od: 114.3, wt: 4.5, weight_kg_m: 12.18 },
    PipeSpec { std: Standard::Ks, nps: "5", dn: 125, sch: "SPP", od: 139.8, wt: 4.5, weight_kg_m: 15.01 },
    PipeSpec { std: Standard::Ks, nps: "6", dn: 150, sch: "SPP", od: 165.2, wt: 5.0, weight_kg_m: 19.75 },
    PipeSpec { std: Standard::Ks, nps: "8", dn: 200, sch: "SPP", od: 216.3, wt: 5.8, weight_kg_m: 30.11 },
    PipeSpec { std: Standard::Ks, nps: "10", dn: 250, sch: "SPP", od: 267.4, wt: 6.6, weight_kg_m: 42.45 },
    PipeSpec { std: Standard::Ks, nps: "12", dn: 300, sch: "SPP", od: 318.5, wt: 6.9, weight_kg_m: 53.02 },
    PipeSpec { std: Standard::Ks, nps: "14", dn: 350, sch: "SPP", od: 355.6, wt: 7.9, weight_kg_m: 67.74 },
    PipeSpec { std: Standard::Ks, nps: "16", dn: 400, sch: "SPP", od: 406.4, wt: 7.9, weight_kg_m: 77.63 },
    PipeSpec { std: Standard::Ks, nps: "18", dn: 450, sch: "SPP", od: 457.2, wt: 7.9, weight_kg_m: 87.53 },
    PipeSpec { std: Standard::Ks, nps: "20", dn: 500, sch: "SPP", od: 508.0, wt: 7.9, weight_kg_m: 97.43 },
    PipeSpec { std: Standard::Ks, nps: "1/2", dn: 15, sch: "40", od: 21.7, wt: 2.8, weight_kg_m: 1.31 },
    PipeSpec { std: Standard::Ks, nps: "3/4", dn: 20, sch: "40", od: 27.2, wt: 2.9, weight_kg_m: 1.74 },
    PipeSpec { std: Standard::Ks, nps: "1", dn: 25, sch: "40", od: 34.0, wt: 3.4, weight_kg_m: 2.57 },
    PipeSpec { std: Standard::Ks, nps: "1 1/4", dn: 32, sch: "40", od: 42.7, wt: 3.6, weight_kg_m: 3.47 },
    PipeSpec { std: Standard::Ks, nps: "1 1/2", dn: 40, sch: "40", od: 48.6, wt: 3.7, weight_kg_m: 4.1 },
    PipeSpec { std: Standard::Ks, nps: "2", dn: 50, sch: "40", od: 60.5, wt: 3.9, weight_kg_m: 5.44 },
    PipeSpec { std: Standard::Ks, nps: "2 1/2", dn: 65, sch: "40", od: 76.3, wt: 5.2, weight_kg_m: 9.12 },
    PipeSpec { std: Standard::Ks, nps: "3", dn: 80, sch: "40", od: 89.1, wt: 5.5, weight_kg_m: 11.34 },
    PipeSpec { std: Standard::Ks, nps: "3 1/2", dn: 90, sch: "40", od: 101.6, wt: 5.7, weight_kg_m: 13.48 },
    PipeSpec { std: Standard::Ks, nps: "4", dn: 100, sch: "40", od: 114.3, wt: 6.0, weight_kg_m: 16.02 },
    PipeSpec { std: Standard::Ks, nps: "5", dn: 125, sch: "40", od: 139.8, wt: 6.6, weight_kg_m: 21.68 },
    PipeSpec { std: Standard::Ks, nps: "6", dn: 150, sch: "40", od: 165.2, wt: 7.1, weight_kg_m: 27.68 },
    PipeSpec { std: Standard::Ks, nps: "8", dn: 200, sch: "40", od: 216.3, wt: 8.2, weight_kg_m: 42.08 },
    PipeSpec { std: Standard::Ks, nps: "10", dn: 250, sch: "40", od: 267.4, wt: 9.3, weight_kg_m: 59.19 },
    PipeSpec { std: Standard::Ks, nps: "12", dn: 300, sch: "40", od: 318.5, wt: 10.3, weight_kg_m: 78.28 },
    PipeSpec { std: Standard::Ks, nps: "14", dn: 350, sch: "40", od: 355.6, wt: 11.1, weight_kg_m: 94.3 },
    PipeSpec { std: Standard::Ks, nps: "16", dn: 400, sch: "40", od: 406.4, wt: 12.7, weight_kg_m: 123.3 },
    PipeSpec { std: Standard::Ks, nps: "18", dn: 450, sch: "40", od: 457.2, wt: 14.3, weight_kg_m: 156.18 },
    PipeSpec { std: Standard::Ks, nps: "20", dn: 500, sch: "40", od: 508.0, wt: 15.1, weight_kg_m: 183.54 },
    PipeSpec { std: Standard::Ks, nps: "1/2", dn: 15, sch: "80", od: 21.7, wt: 3.7, weight_kg_m: 1.64 },
    PipeSpec { std: Standard::Ks, nps: "3/4", dn: 20, sch: "80", od: 27.2, wt: 3.9, weight_kg_m: 2.24 },
    PipeSpec { std: Standard::Ks, nps: "1", dn: 25, sch: "80", od: 34.0, wt: 4.5, weight_kg_m: 3.27 },
    PipeSpec { std: Standard::Ks, nps: "1 1/4", dn: 32, sch: "80", od: 42.7, wt: 4.9, weight_kg_m: 4.57 },
    PipeSpec { std: Standard::Ks, nps: "1 1/2", dn: 40, sch: "80", od: 48.6, wt: 5.1, weight_kg_m: 5.47 },
    PipeSpec { std: Standard::Ks, nps: "2", dn: 50, sch: "80", od: 60.5, wt: 5.5, weight_kg_m: 7.46 },
    PipeSpec { std: Standard::Ks, nps: "2 1/2", dn: 65, sch: "80", od: 76.3, wt: 7.0, weight_kg_m: 11.96 },
    PipeSpec { std: Standard::Ks, nps: "3", dn: 80, sch: "80", od: 89.1, wt: 7.6, weight_kg_m: 15.27 },
    PipeSpec { std: Standard::Ks, nps: "3 1/2", dn: 90, sch: "80", od: 101.6, wt: 8.1, weight_kg_m: 18.68 },
    PipeSpec { std: Standard::Ks, nps: "4", dn: 100, sch: "80", od: 114.3, wt: 8.6, weight_kg_m: 22.42 },
    PipeSpec { std: Standard::Ks, nps: "5", dn: 125, sch: "80", od: 139.8, wt: 9.5, weight_kg_m: 30.53 },
    PipeSpec { std: Standard::Ks, nps: "6", dn: 150, sch: "80", od: 165.2, wt: 11.0, weight_kg_m: 41.83 },
    PipeSpec { std: Standard::Ks, nps: "8", dn: 200, sch: "80", od: 216.3, wt: 12.7, weight_kg_m: 63.76 },
    PipeSpec { std: Standard::Ks, nps: "10", dn: 250, sch: "80", od: 267.4, wt: 15.1, weight_kg_m: 93.95 },
    PipeSpec { std: Standard::Ks, nps: "12", dn: 300, sch: "80", od: 318.5, wt: 17.4, weight_kg_m: 129.2 },
    PipeSpec { std: Standard::Ks, nps: "14", dn: 350, sch: "80", od: 355.6, wt: 19.0, weight_kg_m: 157.71 },
    PipeSpec { std: Standard::Ks, nps: "16", dn: 400, sch: "80", od: 406.4, wt: 21.4, weight_kg_m: 203.17 },
    PipeSpec { std: Standard::Ks, nps: "18", dn: 450, sch: "80", od: 457.2, wt: 23.8, weight_kg_m: 254.37 },
    PipeSpec { std: Standard::Ks, nps: "20", dn: 500, sch: "80", od: 508.0, wt: 26.2, weight_kg_m: 311.29 },
];

// ============================================================================
// 2. 플랜지 테이블 (ASME B16.5: 136종 + KS B 1503 10K/20K: 42종)
// ============================================================================
pub const FLANGES: &[FlangeSpec] = &[
    // --- ASME B16.5 (2025) 전체 136종 (CL150 ~ CL2500) ---
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "1/2", dn: 15, od: 89.0, tf: 9.7, hub_x: Some(30.0), neck_ah: Some(21.3), y_so: Some(14.0), y_wn: Some(46.0), bore_so: Some(22.4), bore_wn: Some(15.8), hub_h: Some(24.2), pcd: 60.5, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 35.1, rf_h: 1.5, mass_wn_kg: Some(0.476), mass_so_kg: Some(0.394), mass_bl_kg: Some(0.413) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "3/4", dn: 20, od: 99.0, tf: 11.2, hub_x: Some(38.0), neck_ah: Some(26.7), y_so: Some(14.0), y_wn: Some(51.0), bore_so: Some(27.7), bore_wn: Some(20.93), hub_h: Some(26.53), pcd: 69.8, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 42.9, rf_h: 1.5, mass_wn_kg: Some(0.701), mass_so_kg: Some(0.566), mass_bl_kg: Some(0.607) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "1", dn: 25, od: 108.0, tf: 12.7, hub_x: Some(49.0), neck_ah: Some(33.5), y_so: Some(16.0), y_wn: Some(54.0), bore_so: Some(34.5), bore_wn: Some(26.64), hub_h: Some(27.53), pcd: 79.2, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 50.8, rf_h: 1.5, mass_wn_kg: Some(0.986), mass_so_kg: Some(0.766), mass_bl_kg: Some(0.834) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "1 1/4", dn: 32, od: 117.0, tf: 14.2, hub_x: Some(59.0), neck_ah: Some(42.2), y_so: Some(19.0), y_wn: Some(56.0), bore_so: Some(43.2), bore_wn: Some(35.04), hub_h: Some(27.87), pcd: 88.9, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 63.5, rf_h: 1.5, mass_wn_kg: Some(1.283), mass_so_kg: Some(0.995), mass_bl_kg: Some(1.11) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "1 1/2", dn: 40, od: 127.0, tf: 15.9, hub_x: Some(65.0), neck_ah: Some(48.3), y_so: Some(21.0), y_wn: Some(60.0), bore_so: Some(49.5), bore_wn: Some(40.9), hub_h: Some(29.4), pcd: 98.6, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 73.0, rf_h: 1.5, mass_wn_kg: Some(1.661), mass_so_kg: Some(1.298), mass_bl_kg: Some(1.482) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "2", dn: 50, od: 152.0, tf: 17.5, hub_x: Some(78.0), neck_ah: Some(60.5), y_so: Some(24.0), y_wn: Some(62.0), bore_so: Some(61.9), bore_wn: Some(52.5), hub_h: Some(29.67), pcd: 120.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 91.9, rf_h: 1.5, mass_wn_kg: Some(2.499), mass_so_kg: Some(2.013), mass_bl_kg: Some(2.336) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "2 1/2", dn: 65, od: 178.0, tf: 20.6, hub_x: Some(90.0), neck_ah: Some(73.2), y_so: Some(27.0), y_wn: Some(68.0), bore_so: Some(74.7), bore_wn: Some(62.7), hub_h: Some(31.6), pcd: 139.7, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 104.6, rf_h: 1.5, mass_wn_kg: Some(4.015), mass_so_kg: Some(3.23), mass_bl_kg: Some(3.84) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "3", dn: 80, od: 190.0, tf: 22.4, hub_x: Some(108.0), neck_ah: Some(88.9), y_so: Some(28.0), y_wn: Some(68.0), bore_so: Some(90.7), bore_wn: Some(77.92), hub_h: Some(30.4), pcd: 152.4, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 127.0, rf_h: 1.5, mass_wn_kg: Some(4.803), mass_so_kg: Some(3.768), mass_bl_kg: Some(4.785) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "3 1/2", dn: 90, od: 216.0, tf: 22.4, hub_x: Some(122.0), neck_ah: Some(101.6), y_so: Some(30.0), y_wn: Some(70.0), bore_so: Some(103.4), bore_wn: Some(90.12), hub_h: Some(31.73), pcd: 177.8, bolt_hole_d: 19.05, bolt_qty: 8, rf_od: 139.7, rf_h: 1.5, mass_wn_kg: Some(5.999), mass_so_kg: Some(4.762), mass_bl_kg: Some(6.042) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "4", dn: 100, od: 229.0, tf: 22.4, hub_x: Some(135.0), neck_ah: Some(114.3), y_so: Some(32.0), y_wn: Some(75.0), bore_so: Some(116.1), bore_wn: Some(102.26), hub_h: Some(35.07), pcd: 190.5, bolt_hole_d: 19.05, bolt_qty: 8, rf_od: 157.2, rf_h: 1.5, mass_wn_kg: Some(6.785), mass_so_kg: Some(5.261), mass_bl_kg: Some(6.841) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "5", dn: 125, od: 254.0, tf: 22.4, hub_x: Some(164.0), neck_ah: Some(141.2), y_so: Some(35.0), y_wn: Some(87.0), bore_so: Some(143.8), bore_wn: Some(128.2), hub_h: Some(43.07), pcd: 215.9, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 185.7, rf_h: 1.5, mass_wn_kg: Some(8.39), mass_so_kg: Some(5.991), mass_bl_kg: Some(8.364) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "6", dn: 150, od: 279.0, tf: 23.9, hub_x: Some(192.0), neck_ah: Some(168.4), y_so: Some(38.0), y_wn: Some(87.0), bore_so: Some(170.7), bore_wn: Some(154.06), hub_h: Some(42.07), pcd: 241.3, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 215.9, rf_h: 1.5, mass_wn_kg: Some(10.268), mass_so_kg: Some(7.266), mass_bl_kg: Some(10.888) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "8", dn: 200, od: 343.0, tf: 26.9, hub_x: Some(246.0), neck_ah: Some(219.2), y_so: Some(43.0), y_wn: Some(100.0), bore_so: Some(221.5), bore_wn: Some(202.72), hub_h: Some(48.73), pcd: 298.4, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 269.7, rf_h: 1.5, mass_wn_kg: Some(17.012), mass_so_kg: Some(11.857), mass_bl_kg: Some(18.857) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "10", dn: 250, od: 406.0, tf: 28.4, hub_x: Some(305.0), neck_ah: Some(273.0), y_so: Some(48.0), y_wn: Some(100.0), bore_so: Some(276.4), bore_wn: Some(254.46), hub_h: Some(47.73), pcd: 362.0, bolt_hole_d: 25.4, bolt_qty: 12, rf_od: 323.8, rf_h: 1.5, mass_wn_kg: Some(23.157), mass_so_kg: Some(16.139), mass_bl_kg: Some(27.507) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "12", dn: 300, od: 483.0, tf: 30.2, hub_x: Some(365.0), neck_ah: Some(323.8), y_so: Some(54.0), y_wn: Some(113.0), bore_so: Some(327.2), bore_wn: Some(304.76), hub_h: Some(55.2), pcd: 431.8, bolt_hole_d: 25.4, bolt_qty: 12, rf_od: 381.0, rf_h: 1.5, mass_wn_kg: Some(35.544), mass_so_kg: Some(25.901), mass_bl_kg: Some(41.996) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "14", dn: 350, od: 533.0, tf: 33.3, hub_x: Some(400.0), neck_ah: Some(355.6), y_so: Some(56.0), y_wn: Some(125.0), bore_so: Some(359.2), bore_wn: Some(336.56), hub_h: Some(61.13), pcd: 476.2, bolt_hole_d: 28.575, bolt_qty: 12, rf_od: 412.8, rf_h: 1.5, mass_wn_kg: Some(46.707), mass_so_kg: Some(34.159), mass_bl_kg: Some(56.314) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "16", dn: 400, od: 597.0, tf: 35.1, hub_x: Some(457.0), neck_ah: Some(406.4), y_so: Some(62.0), y_wn: Some(125.0), bore_so: Some(410.5), bore_wn: Some(387.36), hub_h: Some(59.93), pcd: 539.8, bolt_hole_d: 28.575, bolt_qty: 16, rf_od: 469.9, rf_h: 1.5, mass_wn_kg: Some(58.121), mass_so_kg: Some(44.525), mass_bl_kg: Some(74.301) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "18", dn: 450, od: 635.0, tf: 38.1, hub_x: Some(505.0), neck_ah: Some(457.2), y_so: Some(67.0), y_wn: Some(138.0), bore_so: Some(461.8), bore_wn: Some(438.16), hub_h: Some(66.6), pcd: 577.8, bolt_hole_d: 31.75, bolt_qty: 16, rf_od: 533.4, rf_h: 1.5, mass_wn_kg: Some(65.618), mass_so_kg: Some(48.276), mass_bl_kg: Some(90.929) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "20", dn: 500, od: 698.0, tf: 41.1, hub_x: Some(559.0), neck_ah: Some(508.0), y_so: Some(71.0), y_wn: Some(143.0), bore_so: Some(513.1), bore_wn: Some(488.96), hub_h: Some(67.93), pcd: 635.0, bolt_hole_d: 31.75, bolt_qty: 20, rf_od: 584.2, rf_h: 1.5, mass_wn_kg: Some(80.904), mass_so_kg: Some(60.706), mass_bl_kg: Some(118.347) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "22", dn: 550, od: 749.0, tf: 44.4, hub_x: Some(610.0), neck_ah: Some(558.8), y_so: Some(78.0), y_wn: Some(148.0), bore_so: Some(564.4), bore_wn: Some(539.76), hub_h: Some(69.07), pcd: 692.2, bolt_hole_d: 34.925, bolt_qty: 20, rf_od: 641.4, rf_h: 1.5, mass_wn_kg: Some(93.055), mass_so_kg: Some(70.786), mass_bl_kg: Some(146.892) },
    FlangeSpec { std: Standard::Asme, rating: "CL150", nps: "24", dn: 600, od: 813.0, tf: 46.0, hub_x: Some(663.0), neck_ah: Some(609.6), y_so: Some(81.0), y_wn: Some(151.0), bore_so: Some(616.0), bore_wn: Some(590.56), hub_h: Some(70.0), pcd: 749.3, bolt_hole_d: 34.925, bolt_qty: 20, rf_od: 692.2, rf_h: 1.5, mass_wn_kg: Some(110.878), mass_so_kg: Some(85.892), mass_bl_kg: Some(180.537) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "1/2", dn: 15, od: 95.0, tf: 12.7, hub_x: Some(38.0), neck_ah: Some(21.3), y_so: Some(21.0), y_wn: Some(51.0), bore_so: Some(22.4), bore_wn: Some(15.8), hub_h: Some(25.53), pcd: 66.5, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 35.1, rf_h: 1.5, mass_wn_kg: Some(0.727), mass_so_kg: Some(0.637), mass_bl_kg: Some(0.628) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "3/4", dn: 20, od: 117.0, tf: 14.2, hub_x: Some(48.0), neck_ah: Some(26.7), y_so: Some(24.0), y_wn: Some(56.0), bore_so: Some(27.7), bore_wn: Some(20.93), hub_h: Some(27.87), pcd: 82.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 42.9, rf_h: 1.5, mass_wn_kg: Some(1.228), mass_so_kg: Some(1.097), mass_bl_kg: Some(1.071) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "1", dn: 25, od: 124.0, tf: 15.7, hub_x: Some(54.0), neck_ah: Some(33.5), y_so: Some(25.0), y_wn: Some(60.0), bore_so: Some(34.5), bore_wn: Some(26.64), hub_h: Some(29.53), pcd: 88.9, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 50.8, rf_h: 1.5, mass_wn_kg: Some(1.542), mass_so_kg: Some(1.332), mass_bl_kg: Some(1.348) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "1 1/4", dn: 32, od: 133.0, tf: 17.5, hub_x: Some(64.0), neck_ah: Some(42.2), y_so: Some(25.0), y_wn: Some(64.0), bore_so: Some(43.2), bore_wn: Some(35.04), hub_h: Some(31.0), pcd: 98.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 63.5, rf_h: 1.5, mass_wn_kg: Some(1.984), mass_so_kg: Some(1.654), mass_bl_kg: Some(1.752) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "1 1/2", dn: 40, od: 155.0, tf: 19.0, hub_x: Some(70.0), neck_ah: Some(48.3), y_so: Some(29.0), y_wn: Some(67.0), bore_so: Some(49.5), bore_wn: Some(40.9), hub_h: Some(32.0), pcd: 114.3, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 73.0, rf_h: 1.5, mass_wn_kg: Some(2.82), mass_so_kg: Some(2.447), mass_bl_kg: Some(2.583) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "2", dn: 50, od: 165.0, tf: 20.6, hub_x: Some(84.0), neck_ah: Some(60.5), y_so: Some(32.0), y_wn: Some(68.0), bore_so: Some(62.0), bore_wn: Some(52.5), hub_h: Some(31.6), pcd: 127.0, bolt_hole_d: 19.05, bolt_qty: 8, rf_od: 91.9, rf_h: 1.5, mass_wn_kg: Some(3.316), mass_so_kg: Some(2.827), mass_bl_kg: Some(3.089) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "2 1/2", dn: 65, od: 190.0, tf: 23.9, hub_x: Some(100.0), neck_ah: Some(73.2), y_so: Some(37.0), y_wn: Some(75.0), bore_so: Some(74.7), bore_wn: Some(62.7), hub_h: Some(34.07), pcd: 149.4, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 104.6, rf_h: 1.5, mass_wn_kg: Some(5.07), mass_so_kg: Some(4.272), mass_bl_kg: Some(4.737) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "3", dn: 80, od: 210.0, tf: 26.9, hub_x: Some(117.0), neck_ah: Some(88.9), y_so: Some(41.0), y_wn: Some(78.0), bore_so: Some(90.7), bore_wn: Some(77.92), hub_h: Some(34.07), pcd: 168.1, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 127.0, rf_h: 1.5, mass_wn_kg: Some(6.809), mass_so_kg: Some(5.769), mass_bl_kg: Some(6.659) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "3 1/2", dn: 90, od: 229.0, tf: 28.4, hub_x: Some(133.0), neck_ah: Some(101.6), y_so: Some(43.0), y_wn: Some(80.0), bore_so: Some(103.4), bore_wn: Some(90.12), hub_h: Some(34.4), pcd: 184.2, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 139.7, rf_h: 1.5, mass_wn_kg: Some(8.515), mass_so_kg: Some(7.248), mass_bl_kg: Some(8.49) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "4", dn: 100, od: 254.0, tf: 30.2, hub_x: Some(146.0), neck_ah: Some(114.3), y_so: Some(46.0), y_wn: Some(84.0), bore_so: Some(116.1), bore_wn: Some(102.26), hub_h: Some(35.87), pcd: 200.2, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 157.2, rf_h: 1.5, mass_wn_kg: Some(11.07), mass_so_kg: Some(9.53), mass_bl_kg: Some(11.277) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "5", dn: 125, od: 279.0, tf: 33.3, hub_x: Some(178.0), neck_ah: Some(141.2), y_so: Some(49.0), y_wn: Some(97.0), bore_so: Some(143.8), bore_wn: Some(128.2), hub_h: Some(42.47), pcd: 235.0, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 185.7, rf_h: 1.5, mass_wn_kg: Some(14.65), mass_so_kg: Some(11.99), mass_bl_kg: Some(15.17) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "6", dn: 150, od: 318.0, tf: 35.1, hub_x: Some(206.0), neck_ah: Some(168.4), y_so: Some(51.0), y_wn: Some(97.0), bore_so: Some(170.7), bore_wn: Some(154.06), hub_h: Some(41.27), pcd: 269.7, bolt_hole_d: 22.225, bolt_qty: 12, rf_od: 215.9, rf_h: 1.5, mass_wn_kg: Some(18.96), mass_so_kg: Some(15.599), mass_bl_kg: Some(20.601) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "8", dn: 200, od: 381.0, tf: 39.6, hub_x: Some(260.0), neck_ah: Some(219.2), y_so: Some(60.0), y_wn: Some(110.0), bore_so: Some(221.5), bore_wn: Some(202.72), hub_h: Some(46.93), pcd: 330.2, bolt_hole_d: 25.4, bolt_qty: 12, rf_od: 269.7, rf_h: 1.5, mass_wn_kg: Some(29.284), mass_so_kg: Some(23.904), mass_bl_kg: Some(33.551) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "10", dn: 250, od: 444.0, tf: 46.0, hub_x: Some(321.0), neck_ah: Some(273.0), y_so: Some(65.0), y_wn: Some(116.0), bore_so: Some(276.4), bore_wn: Some(254.46), hub_h: Some(46.67), pcd: 387.4, bolt_hole_d: 28.575, bolt_qty: 16, rf_od: 323.8, rf_h: 1.5, mass_wn_kg: Some(42.052), mass_so_kg: Some(33.658), mass_bl_kg: Some(52.204) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "12", dn: 300, od: 521.0, tf: 49.3, hub_x: Some(375.0), neck_ah: Some(323.8), y_so: Some(72.0), y_wn: Some(129.0), bore_so: Some(327.2), bore_wn: Some(304.76), hub_h: Some(53.13), pcd: 450.8, bolt_hole_d: 31.75, bolt_qty: 16, rf_od: 381.0, rf_h: 1.5, mass_wn_kg: Some(60.97), mass_so_kg: Some(49.759), mass_bl_kg: Some(77.603) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "14", dn: 350, od: 584.0, tf: 52.3, hub_x: Some(425.0), neck_ah: Some(355.6), y_so: Some(75.0), y_wn: Some(141.0), bore_so: Some(359.2), bore_wn: Some(336.56), hub_h: Some(59.13), pcd: 514.4, bolt_hole_d: 31.75, bolt_qty: 20, rf_od: 412.8, rf_h: 1.5, mass_wn_kg: Some(83.737), mass_so_kg: Some(69.09), mass_bl_kg: Some(103.472) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "16", dn: 400, od: 648.0, tf: 55.6, hub_x: Some(483.0), neck_ah: Some(406.4), y_so: Some(81.0), y_wn: Some(145.0), bore_so: Some(410.5), bore_wn: Some(387.36), hub_h: Some(59.6), pcd: 571.5, bolt_hole_d: 34.925, bolt_qty: 20, rf_od: 469.9, rf_h: 1.5, mass_wn_kg: Some(104.631), mass_so_kg: Some(87.958), mass_bl_kg: Some(135.578) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "18", dn: 450, od: 711.0, tf: 58.7, hub_x: Some(533.0), neck_ah: Some(457.2), y_so: Some(87.0), y_wn: Some(157.0), bore_so: Some(461.8), bore_wn: Some(438.16), hub_h: Some(65.53), pcd: 628.6, bolt_hole_d: 34.925, bolt_qty: 24, rf_od: 533.4, rf_h: 1.5, mass_wn_kg: Some(127.984), mass_so_kg: Some(107.536), mass_bl_kg: Some(172.357) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "20", dn: 500, od: 775.0, tf: 62.0, hub_x: Some(587.0), neck_ah: Some(508.0), y_so: Some(94.0), y_wn: Some(161.0), bore_so: Some(513.1), bore_wn: Some(488.96), hub_h: Some(66.0), pcd: 685.8, bolt_hole_d: 34.925, bolt_qty: 24, rf_od: 584.2, rf_h: 1.5, mass_wn_kg: Some(155.774), mass_so_kg: Some(133.804), mass_bl_kg: Some(218.401) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "22", dn: 550, od: 838.0, tf: 65.0, hub_x: Some(641.0), neck_ah: Some(558.8), y_so: Some(100.0), y_wn: Some(164.0), bore_so: Some(564.4), bore_wn: Some(539.76), hub_h: Some(66.0), pcd: 743.0, bolt_hole_d: 41.275, bolt_qty: 24, rf_od: 641.4, rf_h: 1.5, mass_wn_kg: Some(180.658), mass_so_kg: Some(157.305), mass_bl_kg: Some(265.038) },
    FlangeSpec { std: Standard::Asme, rating: "CL300", nps: "24", dn: 600, od: 914.0, tf: 68.3, hub_x: Some(702.0), neck_ah: Some(609.6), y_so: Some(105.0), y_wn: Some(167.0), bore_so: Some(616.0), bore_wn: Some(590.56), hub_h: Some(65.8), pcd: 812.8, bolt_hole_d: 41.275, bolt_qty: 24, rf_od: 692.2, rf_h: 1.5, mass_wn_kg: Some(225.613), mass_so_kg: Some(200.424), mass_bl_kg: Some(334.564) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "1/2", dn: 15, od: 95.0, tf: 14.2, hub_x: Some(38.0), neck_ah: Some(21.3), y_so: Some(22.0), y_wn: Some(52.0), bore_so: Some(22.4), bore_wn: Some(15.8), hub_h: Some(25.2), pcd: 66.5, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 35.1, rf_h: 6.4, mass_wn_kg: Some(0.797), mass_so_kg: Some(0.703), mass_bl_kg: Some(0.702) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "3/4", dn: 20, od: 117.0, tf: 15.7, hub_x: Some(48.0), neck_ah: Some(26.7), y_so: Some(25.0), y_wn: Some(57.0), bore_so: Some(27.7), bore_wn: Some(20.93), hub_h: Some(27.53), pcd: 82.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 42.9, rf_h: 6.4, mass_wn_kg: Some(1.334), mass_so_kg: Some(1.198), mass_bl_kg: Some(1.185) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "1", dn: 25, od: 124.0, tf: 17.5, hub_x: Some(54.0), neck_ah: Some(33.5), y_so: Some(27.0), y_wn: Some(62.0), bore_so: Some(34.5), bore_wn: Some(26.64), hub_h: Some(29.67), pcd: 88.9, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 50.8, rf_h: 6.4, mass_wn_kg: Some(1.69), mass_so_kg: Some(1.475), mass_bl_kg: Some(1.502) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "1 1/4", dn: 32, od: 133.0, tf: 20.6, hub_x: Some(64.0), neck_ah: Some(42.2), y_so: Some(28.0), y_wn: Some(67.0), bore_so: Some(43.2), bore_wn: Some(35.04), hub_h: Some(30.93), pcd: 98.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 63.5, rf_h: 6.4, mass_wn_kg: Some(2.27), mass_so_kg: Some(1.927), mass_bl_kg: Some(2.062) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "1 1/2", dn: 40, od: 155.0, tf: 22.4, hub_x: Some(70.0), neck_ah: Some(48.3), y_so: Some(32.0), y_wn: Some(70.0), bore_so: Some(49.5), bore_wn: Some(40.9), hub_h: Some(31.73), pcd: 114.3, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 73.0, rf_h: 6.4, mass_wn_kg: Some(3.244), mass_so_kg: Some(2.852), mass_bl_kg: Some(3.045) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "2", dn: 50, od: 165.0, tf: 25.4, hub_x: Some(84.0), neck_ah: Some(60.5), y_so: Some(37.0), y_wn: Some(73.0), bore_so: Some(62.0), bore_wn: Some(52.5), hub_h: Some(31.73), pcd: 127.0, bolt_hole_d: 19.05, bolt_qty: 8, rf_od: 91.9, rf_h: 6.4, mass_wn_kg: Some(3.957), mass_so_kg: Some(3.437), mass_bl_kg: Some(3.809) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "2 1/2", dn: 65, od: 190.0, tf: 28.4, hub_x: Some(100.0), neck_ah: Some(73.2), y_so: Some(41.0), y_wn: Some(79.0), bore_so: Some(74.7), bore_wn: Some(62.7), hub_h: Some(33.73), pcd: 149.4, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 104.6, rf_h: 6.4, mass_wn_kg: Some(5.844), mass_so_kg: Some(4.995), mass_bl_kg: Some(5.629) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "3", dn: 80, od: 210.0, tf: 31.8, hub_x: Some(117.0), neck_ah: Some(88.9), y_so: Some(46.0), y_wn: Some(83.0), bore_so: Some(90.7), bore_wn: Some(77.92), hub_h: Some(34.13), pcd: 168.1, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 127.0, rf_h: 6.4, mass_wn_kg: Some(7.84), mass_so_kg: Some(6.737), mass_bl_kg: Some(7.871) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "3 1/2", dn: 90, od: 229.0, tf: 35.1, hub_x: Some(133.0), neck_ah: Some(101.6), y_so: Some(49.0), y_wn: Some(86.0), bore_so: Some(103.4), bore_wn: Some(90.12), hub_h: Some(33.93), pcd: 184.2, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 139.7, rf_h: 6.4, mass_wn_kg: Some(9.901), mass_so_kg: Some(8.518), mass_bl_kg: Some(10.232) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "4", dn: 100, od: 254.0, tf: 35.1, hub_x: Some(146.0), neck_ah: Some(114.3), y_so: Some(51.0), y_wn: Some(89.0), bore_so: Some(116.1), bore_wn: Some(102.26), hub_h: Some(35.93), pcd: 200.2, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 157.2, rf_h: 6.4, mass_wn_kg: Some(12.325), mass_so_kg: Some(10.696), mass_bl_kg: Some(12.845) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "5", dn: 125, od: 279.0, tf: 38.1, hub_x: Some(178.0), neck_ah: Some(141.2), y_so: Some(54.0), y_wn: Some(102.0), bore_so: Some(143.8), bore_wn: Some(128.2), hub_h: Some(42.6), pcd: 235.0, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 185.7, rf_h: 6.4, mass_wn_kg: Some(16.075), mass_so_kg: Some(13.294), mass_bl_kg: Some(17.073) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "6", dn: 150, od: 318.0, tf: 41.1, hub_x: Some(206.0), neck_ah: Some(168.4), y_so: Some(57.0), y_wn: Some(103.0), bore_so: Some(170.7), bore_wn: Some(154.06), hub_h: Some(41.27), pcd: 269.7, bolt_hole_d: 25.4, bolt_qty: 12, rf_od: 215.9, rf_h: 6.4, mass_wn_kg: Some(21.144), mass_so_kg: Some(17.583), mass_bl_kg: Some(23.663) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "8", dn: 200, od: 381.0, tf: 47.8, hub_x: Some(260.0), neck_ah: Some(219.2), y_so: Some(68.0), y_wn: Some(117.0), bore_so: Some(221.5), bore_wn: Some(202.72), hub_h: Some(46.13), pcd: 330.2, bolt_hole_d: 28.575, bolt_qty: 12, rf_od: 269.7, rf_h: 6.4, mass_wn_kg: Some(33.449), mass_so_kg: Some(27.742), mass_bl_kg: Some(39.892) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "10", dn: 250, od: 444.0, tf: 53.8, hub_x: Some(321.0), neck_ah: Some(273.0), y_so: Some(73.0), y_wn: Some(124.0), bore_so: Some(276.4), bore_wn: Some(254.46), hub_h: Some(46.8), pcd: 387.4, bolt_hole_d: 31.75, bolt_qty: 16, rf_od: 323.8, rf_h: 6.4, mass_wn_kg: Some(46.797), mass_so_kg: Some(37.853), mass_bl_kg: Some(60.04) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "12", dn: 300, od: 521.0, tf: 57.2, hub_x: Some(375.0), neck_ah: Some(323.8), y_so: Some(79.0), y_wn: Some(137.0), bore_so: Some(327.2), bore_wn: Some(304.76), hub_h: Some(53.2), pcd: 450.8, bolt_hole_d: 34.925, bolt_qty: 16, rf_od: 381.0, rf_h: 6.4, mass_wn_kg: Some(67.702), mass_so_kg: Some(55.599), mass_bl_kg: Some(88.844) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "14", dn: 350, od: 584.0, tf: 60.5, hub_x: Some(425.0), neck_ah: Some(355.6), y_so: Some(84.0), y_wn: Some(149.0), bore_so: Some(359.2), bore_wn: Some(336.56), hub_h: Some(59.0), pcd: 514.4, bolt_hole_d: 34.925, bolt_qty: 20, rf_od: 412.8, rf_h: 6.4, mass_wn_kg: Some(92.617), mass_so_kg: Some(77.465), mass_bl_kg: Some(118.116) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "16", dn: 400, od: 648.0, tf: 63.5, hub_x: Some(483.0), neck_ah: Some(406.4), y_so: Some(94.0), y_wn: Some(152.0), bore_so: Some(410.5), bore_wn: Some(387.36), hub_h: Some(59.0), pcd: 571.5, bolt_hole_d: 38.1, bolt_qty: 20, rf_od: 469.9, rf_h: 6.4, mass_wn_kg: Some(114.565), mass_so_kg: Some(99.236), mass_bl_kg: Some(153.027) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "18", dn: 450, od: 711.0, tf: 66.5, hub_x: Some(533.0), neck_ah: Some(457.2), y_so: Some(99.0), y_wn: Some(165.0), bore_so: Some(461.8), bore_wn: Some(438.16), hub_h: Some(65.67), pcd: 628.6, bolt_hole_d: 38.1, bolt_qty: 24, rf_od: 533.4, rf_h: 6.4, mass_wn_kg: Some(139.425), mass_so_kg: Some(119.735), mass_bl_kg: Some(192.979) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "20", dn: 500, od: 775.0, tf: 69.8, hub_x: Some(587.0), neck_ah: Some(508.0), y_so: Some(102.0), y_wn: Some(168.0), bore_so: Some(513.1), bore_wn: Some(488.96), hub_h: Some(65.47), pcd: 685.8, bolt_hole_d: 41.275, bolt_qty: 24, rf_od: 584.2, rf_h: 6.4, mass_wn_kg: Some(166.524), mass_so_kg: Some(143.722), mass_bl_kg: Some(240.879) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "22", dn: 550, od: 838.0, tf: 73.2, hub_x: Some(641.0), neck_ah: Some(558.8), y_so: Some(108.0), y_wn: Some(171.0), bore_so: Some(564.4), bore_wn: Some(539.76), hub_h: Some(65.2), pcd: 743.0, bolt_hole_d: 44.45, bolt_qty: 24, rf_od: 641.4, rf_h: 6.4, mass_wn_kg: Some(196.024), mass_so_kg: Some(171.574), mass_bl_kg: Some(295.526) },
    FlangeSpec { std: Standard::Asme, rating: "CL400", nps: "24", dn: 600, od: 914.0, tf: 76.2, hub_x: Some(702.0), neck_ah: Some(609.6), y_so: Some(114.0), y_wn: Some(175.0), bore_so: Some(616.0), bore_wn: Some(590.56), hub_h: Some(65.87), pcd: 812.8, bolt_hole_d: 47.625, bolt_qty: 24, rf_od: 692.2, rf_h: 6.4, mass_wn_kg: Some(240.998), mass_so_kg: Some(215.043), mass_bl_kg: Some(366.897) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "1/2", dn: 15, od: 95.0, tf: 14.2, hub_x: Some(38.0), neck_ah: Some(21.3), y_so: Some(22.0), y_wn: Some(52.0), bore_so: Some(22.4), bore_wn: Some(15.8), hub_h: Some(25.2), pcd: 66.5, bolt_hole_d: 15.875, bolt_qty: 4, rf_od: 35.1, rf_h: 6.4, mass_wn_kg: Some(0.797), mass_so_kg: Some(0.703), mass_bl_kg: Some(0.702) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "3/4", dn: 20, od: 117.0, tf: 15.7, hub_x: Some(48.0), neck_ah: Some(26.7), y_so: Some(25.0), y_wn: Some(57.0), bore_so: Some(27.7), bore_wn: Some(20.93), hub_h: Some(27.53), pcd: 82.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 42.9, rf_h: 6.4, mass_wn_kg: Some(1.334), mass_so_kg: Some(1.198), mass_bl_kg: Some(1.185) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "1", dn: 25, od: 124.0, tf: 17.5, hub_x: Some(54.0), neck_ah: Some(33.5), y_so: Some(27.0), y_wn: Some(62.0), bore_so: Some(34.5), bore_wn: Some(26.64), hub_h: Some(29.67), pcd: 88.9, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 50.8, rf_h: 6.4, mass_wn_kg: Some(1.69), mass_so_kg: Some(1.475), mass_bl_kg: Some(1.502) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "1 1/4", dn: 32, od: 133.0, tf: 20.6, hub_x: Some(64.0), neck_ah: Some(42.2), y_so: Some(28.0), y_wn: Some(67.0), bore_so: Some(43.2), bore_wn: Some(35.04), hub_h: Some(30.93), pcd: 98.6, bolt_hole_d: 19.05, bolt_qty: 4, rf_od: 63.5, rf_h: 6.4, mass_wn_kg: Some(2.27), mass_so_kg: Some(1.927), mass_bl_kg: Some(2.062) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "1 1/2", dn: 40, od: 155.0, tf: 22.4, hub_x: Some(70.0), neck_ah: Some(48.3), y_so: Some(32.0), y_wn: Some(70.0), bore_so: Some(49.5), bore_wn: Some(40.9), hub_h: Some(31.73), pcd: 114.3, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 73.0, rf_h: 6.4, mass_wn_kg: Some(3.244), mass_so_kg: Some(2.852), mass_bl_kg: Some(3.045) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "2", dn: 50, od: 165.0, tf: 25.4, hub_x: Some(84.0), neck_ah: Some(60.5), y_so: Some(37.0), y_wn: Some(73.0), bore_so: Some(62.0), bore_wn: Some(52.5), hub_h: Some(31.73), pcd: 127.0, bolt_hole_d: 19.05, bolt_qty: 8, rf_od: 91.9, rf_h: 6.4, mass_wn_kg: Some(3.957), mass_so_kg: Some(3.437), mass_bl_kg: Some(3.809) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "2 1/2", dn: 65, od: 190.0, tf: 28.4, hub_x: Some(100.0), neck_ah: Some(73.2), y_so: Some(41.0), y_wn: Some(79.0), bore_so: Some(74.7), bore_wn: Some(62.7), hub_h: Some(33.73), pcd: 149.4, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 104.6, rf_h: 6.4, mass_wn_kg: Some(5.844), mass_so_kg: Some(4.995), mass_bl_kg: Some(5.629) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "3", dn: 80, od: 210.0, tf: 31.8, hub_x: Some(117.0), neck_ah: Some(88.9), y_so: Some(46.0), y_wn: Some(83.0), bore_so: Some(90.7), bore_wn: Some(77.92), hub_h: Some(34.13), pcd: 168.1, bolt_hole_d: 22.225, bolt_qty: 8, rf_od: 127.0, rf_h: 6.4, mass_wn_kg: Some(7.84), mass_so_kg: Some(6.737), mass_bl_kg: Some(7.871) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "3 1/2", dn: 90, od: 229.0, tf: 35.1, hub_x: Some(133.0), neck_ah: Some(101.6), y_so: Some(49.0), y_wn: Some(86.0), bore_so: Some(103.4), bore_wn: Some(90.12), hub_h: Some(33.93), pcd: 184.2, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 139.7, rf_h: 6.4, mass_wn_kg: Some(9.901), mass_so_kg: Some(8.518), mass_bl_kg: Some(10.232) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "4", dn: 100, od: 273.0, tf: 38.1, hub_x: Some(152.0), neck_ah: Some(114.3), y_so: Some(54.0), y_wn: Some(102.0), bore_so: Some(116.1), bore_wn: Some(102.26), hub_h: Some(42.6), pcd: 215.9, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 157.2, rf_h: 6.4, mass_wn_kg: Some(16.122), mass_so_kg: Some(14.072), mass_bl_kg: Some(16.295) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "5", dn: 125, od: 330.0, tf: 44.4, hub_x: Some(189.0), neck_ah: Some(141.2), y_so: Some(60.0), y_wn: Some(114.0), bore_so: Some(143.8), bore_wn: Some(128.2), hub_h: Some(46.4), pcd: 266.7, bolt_hole_d: 28.575, bolt_qty: 8, rf_od: 185.7, rf_h: 6.4, mass_wn_kg: Some(27.175), mass_so_kg: Some(23.809), mass_bl_kg: Some(28.022) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "6", dn: 150, od: 356.0, tf: 47.8, hub_x: Some(222.0), neck_ah: Some(168.4), y_so: Some(67.0), y_wn: Some(117.0), bore_so: Some(170.7), bore_wn: Some(154.06), hub_h: Some(46.13), pcd: 292.1, bolt_hole_d: 28.575, bolt_qty: 12, rf_od: 215.9, rf_h: 6.4, mass_wn_kg: Some(32.28), mass_so_kg: Some(28.26), mass_bl_kg: Some(34.462) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "8", dn: 200, od: 419.0, tf: 55.6, hub_x: Some(273.0), neck_ah: Some(219.2), y_so: Some(76.0), y_wn: Some(133.0), bore_so: Some(221.5), bore_wn: Some(202.72), hub_h: Some(51.6), pcd: 349.2, bolt_hole_d: 31.75, bolt_qty: 12, rf_od: 269.7, rf_h: 6.4, mass_wn_kg: Some(49.324), mass_so_kg: Some(42.419), mass_bl_kg: Some(56.035) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "10", dn: 250, od: 508.0, tf: 63.5, hub_x: Some(343.0), neck_ah: Some(273.0), y_so: Some(86.0), y_wn: Some(152.0), bore_so: Some(276.2), bore_wn: Some(254.46), hub_h: Some(59.0), pcd: 431.8, bolt_hole_d: 34.925, bolt_qty: 16, rf_od: 323.8, rf_h: 6.4, mass_wn_kg: Some(80.924), mass_so_kg: Some(69.263), mass_bl_kg: Some(93.392) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "12", dn: 300, od: 559.0, tf: 66.5, hub_x: Some(400.0), neck_ah: Some(323.8), y_so: Some(92.0), y_wn: Some(155.0), bore_so: Some(327.0), bore_wn: Some(304.76), hub_h: Some(59.0), pcd: 489.0, bolt_hole_d: 34.925, bolt_qty: 20, rf_od: 381.0, rf_h: 6.4, mass_wn_kg: Some(96.244), mass_so_kg: Some(82.618), mass_bl_kg: Some(118.114) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "14", dn: 350, od: 603.0, tf: 69.8, hub_x: Some(432.0), neck_ah: Some(355.6), y_so: Some(94.0), y_wn: Some(165.0), bore_so: Some(359.2), bore_wn: Some(317.5), hub_h: Some(63.47), pcd: 527.0, bolt_hole_d: 38.1, bolt_qty: 20, rf_od: 412.8, rf_h: 6.4, mass_wn_kg: Some(127.046), mass_so_kg: Some(97.052), mass_bl_kg: Some(143.983) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "16", dn: 400, od: 686.0, tf: 76.2, hub_x: Some(495.0), neck_ah: Some(406.4), y_so: Some(106.0), y_wn: Some(178.0), bore_so: Some(410.5), bore_wn: Some(363.52), hub_h: Some(67.87), pcd: 603.2, bolt_hole_d: 41.275, bolt_qty: 20, rf_od: 469.9, rf_h: 6.4, mass_wn_kg: Some(179.879), mass_so_kg: Some(139.971), mass_bl_kg: Some(205.079) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "18", dn: 450, od: 743.0, tf: 82.6, hub_x: Some(546.0), neck_ah: Some(457.2), y_so: Some(117.0), y_wn: Some(184.0), bore_so: Some(461.8), bore_wn: Some(409.54), hub_h: Some(67.6), pcd: 654.0, bolt_hole_d: 44.45, bolt_qty: 20, rf_od: 533.4, rf_h: 6.4, mass_wn_kg: Some(219.439), mass_so_kg: Some(170.405), mass_bl_kg: Some(261.013) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "20", dn: 500, od: 813.0, tf: 88.9, hub_x: Some(610.0), neck_ah: Some(508.0), y_so: Some(127.0), y_wn: Some(190.0), bore_so: Some(513.1), bore_wn: Some(455.62), hub_h: Some(67.4), pcd: 723.9, bolt_hole_d: 44.45, bolt_qty: 24, rf_od: 584.2, rf_h: 6.4, mass_wn_kg: Some(276.942), mass_so_kg: Some(217.552), mass_bl_kg: Some(336.288) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "22", dn: 550, od: 870.0, tf: 95.2, hub_x: Some(663.0), neck_ah: Some(558.8), y_so: Some(133.0), y_wn: Some(197.0), bore_so: Some(564.4), bore_wn: Some(501.64), hub_h: Some(67.87), pcd: 777.7, bolt_hole_d: 47.625, bolt_qty: 24, rf_od: 641.4, rf_h: 6.4, mass_wn_kg: Some(328.53), mass_so_kg: Some(253.542), mass_bl_kg: Some(412.307) },
    FlangeSpec { std: Standard::Asme, rating: "CL600", nps: "24", dn: 600, od: 940.0, tf: 101.6, hub_x: Some(718.0), neck_ah: Some(609.6), y_so: Some(140.0), y_wn: Some(203.0), bore_so: Some(616.0), bore_wn: Some(547.68), hub_h: Some(67.6), pcd: 838.2, bolt_hole_d: 50.8, bolt_qty: 24, rf_od: 692.2, rf_h: 6.4, mass_wn_kg: Some(400.773), mass_so_kg: Some(309.215), mass_bl_kg: Some(514.693) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "1/2", dn: 15, od: 121.0, tf: 22.4, hub_x: Some(38.0), neck_ah: Some(21.3), y_so: Some(32.0), y_wn: Some(60.0), bore_so: Some(22.4), bore_wn: Some(13.88), hub_h: Some(25.07), pcd: 82.6, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 35.1, rf_h: 6.4, mass_wn_kg: Some(1.852), mass_so_kg: Some(1.736), mass_bl_kg: Some(1.749) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "3/4", dn: 20, od: 130.0, tf: 25.4, hub_x: Some(44.0), neck_ah: Some(26.7), y_so: Some(35.0), y_wn: Some(70.0), bore_so: Some(27.7), bore_wn: Some(18.85), hub_h: Some(29.73), pcd: 88.9, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 42.9, rf_h: 6.4, mass_wn_kg: Some(2.483), mass_so_kg: Some(2.286), mass_bl_kg: Some(2.337) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "1", dn: 25, od: 149.0, tf: 28.4, hub_x: Some(52.0), neck_ah: Some(33.5), y_so: Some(41.0), y_wn: Some(73.0), bore_so: Some(34.5), bore_wn: Some(24.3), hub_h: Some(29.73), pcd: 101.6, bolt_hole_d: 25.4, bolt_qty: 4, rf_od: 50.8, rf_h: 6.4, mass_wn_kg: Some(3.613), mass_so_kg: Some(3.345), mass_bl_kg: Some(3.435) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "1 1/4", dn: 32, od: 159.0, tf: 28.4, hub_x: Some(64.0), neck_ah: Some(42.2), y_so: Some(41.0), y_wn: Some(73.0), bore_so: Some(43.2), bore_wn: Some(32.46), hub_h: Some(29.73), pcd: 111.1, bolt_hole_d: 25.4, bolt_qty: 4, rf_od: 63.5, rf_h: 6.4, mass_wn_kg: Some(4.188), mass_so_kg: Some(3.821), mass_bl_kg: Some(3.975) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "1 1/2", dn: 40, od: 178.0, tf: 31.8, hub_x: Some(70.0), neck_ah: Some(48.3), y_so: Some(44.0), y_wn: Some(83.0), bore_so: Some(49.5), bore_wn: Some(38.1), hub_h: Some(34.13), pcd: 124.0, bolt_hole_d: 28.575, bolt_qty: 4, rf_od: 73.0, rf_h: 6.4, mass_wn_kg: Some(5.819), mass_so_kg: Some(5.275), mass_bl_kg: Some(5.572) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "2", dn: 50, od: 216.0, tf: 38.1, hub_x: Some(105.0), neck_ah: Some(60.5), y_so: Some(57.0), y_wn: Some(102.0), bore_so: Some(62.0), bore_wn: Some(49.24), hub_h: Some(42.6), pcd: 165.1, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 91.9, rf_h: 6.4, mass_wn_kg: Some(10.545), mass_so_kg: Some(9.681), mass_bl_kg: Some(9.747) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "2 1/2", dn: 65, od: 244.0, tf: 41.1, hub_x: Some(124.0), neck_ah: Some(73.2), y_so: Some(64.0), y_wn: Some(105.0), bore_so: Some(74.7), bore_wn: Some(59.0), hub_h: Some(42.6), pcd: 190.5, bolt_hole_d: 28.575, bolt_qty: 8, rf_od: 104.6, rf_h: 6.4, mass_wn_kg: Some(14.491), mass_so_kg: Some(13.4), mass_bl_kg: Some(13.431) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "3", dn: 80, od: 241.0, tf: 38.1, hub_x: Some(127.0), neck_ah: Some(88.9), y_so: Some(54.0), y_wn: Some(102.0), bore_so: Some(90.7), bore_wn: Some(73.66), hub_h: Some(42.6), pcd: 190.5, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 127.0, rf_h: 6.4, mass_wn_kg: Some(13.149), mass_so_kg: Some(11.273), mass_bl_kg: Some(12.431) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "4", dn: 100, od: 292.0, tf: 44.5, hub_x: Some(159.0), neck_ah: Some(114.3), y_so: Some(70.0), y_wn: Some(114.0), bore_so: Some(116.1), bore_wn: Some(97.18), hub_h: Some(46.33), pcd: 235.0, bolt_hole_d: 31.75, bolt_qty: 8, rf_od: 157.2, rf_h: 6.4, mass_wn_kg: Some(21.79), mass_so_kg: Some(19.338), mass_bl_kg: Some(21.18) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "5", dn: 125, od: 349.0, tf: 50.8, hub_x: Some(190.0), neck_ah: Some(141.2), y_so: Some(79.0), y_wn: Some(127.0), bore_so: Some(143.8), bore_wn: Some(122.26), hub_h: Some(50.8), pcd: 279.4, bolt_hole_d: 34.925, bolt_qty: 8, rf_od: 185.7, rf_h: 6.4, mass_wn_kg: Some(35.161), mass_so_kg: Some(31.297), mass_bl_kg: Some(35.092) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "6", dn: 150, od: 381.0, tf: 55.6, hub_x: Some(235.0), neck_ah: Some(168.4), y_so: Some(86.0), y_wn: Some(140.0), bore_so: Some(170.7), bore_wn: Some(146.34), hub_h: Some(56.27), pcd: 317.5, bolt_hole_d: 31.75, bolt_qty: 12, rf_od: 215.9, rf_h: 6.4, mass_wn_kg: Some(46.289), mass_so_kg: Some(40.515), mass_bl_kg: Some(45.614) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "8", dn: 200, od: 470.0, tf: 63.5, hub_x: Some(298.0), neck_ah: Some(219.2), y_so: Some(102.0), y_wn: Some(162.0), bore_so: Some(221.5), bore_wn: Some(193.68), hub_h: Some(65.67), pcd: 393.7, bolt_hole_d: 38.1, bolt_qty: 12, rf_od: 269.7, rf_h: 6.4, mass_wn_kg: Some(79.207), mass_so_kg: Some(69.888), mass_bl_kg: Some(79.663) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "10", dn: 250, od: 546.0, tf: 69.8, hub_x: Some(368.0), neck_ah: Some(273.0), y_so: Some(108.0), y_wn: Some(184.0), bore_so: Some(276.4), bore_wn: Some(242.82), hub_h: Some(76.13), pcd: 469.9, bolt_hole_d: 38.1, bolt_qty: 16, rf_od: 323.8, rf_h: 6.4, mass_wn_kg: Some(117.469), mass_so_kg: Some(99.322), mass_bl_kg: Some(118.297) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "12", dn: 300, od: 610.0, tf: 79.2, hub_x: Some(419.0), neck_ah: Some(323.8), y_so: Some(117.0), y_wn: Some(200.0), bore_so: Some(327.2), bore_wn: Some(288.84), hub_h: Some(80.53), pcd: 533.4, bolt_hole_d: 38.1, bolt_qty: 20, rf_od: 381.0, rf_h: 6.4, mass_wn_kg: Some(159.538), mass_so_kg: Some(131.206), mass_bl_kg: Some(167.519) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "14", dn: 350, od: 641.0, tf: 85.9, hub_x: Some(451.0), neck_ah: Some(355.6), y_so: Some(130.0), y_wn: Some(213.0), bore_so: Some(359.2), bore_wn: Some(317.5), hub_h: Some(84.73), pcd: 558.8, bolt_hole_d: 41.275, bolt_qty: 20, rf_od: 412.8, rf_h: 6.4, mass_wn_kg: Some(185.575), mass_so_kg: Some(151.45), mass_bl_kg: Some(199.56) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "16", dn: 400, od: 705.0, tf: 88.9, hub_x: Some(508.0), neck_ah: Some(406.4), y_so: Some(133.0), y_wn: Some(216.0), bore_so: Some(410.5), bore_wn: Some(363.52), hub_h: Some(84.73), pcd: 616.0, bolt_hole_d: 44.45, bolt_qty: 20, rf_od: 469.9, rf_h: 6.4, mass_wn_kg: Some(227.569), mass_so_kg: Some(182.75), mass_bl_kg: Some(250.762) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "18", dn: 450, od: 787.0, tf: 101.6, hub_x: Some(565.0), neck_ah: Some(457.2), y_so: Some(152.0), y_wn: Some(229.0), bore_so: Some(461.8), bore_wn: Some(409.54), hub_h: Some(84.93), pcd: 685.8, bolt_hole_d: 50.8, bolt_qty: 20, rf_od: 533.4, rf_h: 6.4, mass_wn_kg: Some(310.864), mass_so_kg: Some(254.985), mass_bl_kg: Some(355.644) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "20", dn: 500, od: 857.0, tf: 108.0, hub_x: Some(622.0), neck_ah: Some(508.0), y_so: Some(159.0), y_wn: Some(248.0), bore_so: Some(513.1), bore_wn: Some(455.62), hub_h: Some(93.33), pcd: 749.3, bolt_hole_d: 53.975, bolt_qty: 20, rf_od: 584.2, rf_h: 6.4, mass_wn_kg: Some(391.401), mass_so_kg: Some(313.809), mass_bl_kg: Some(450.244) },
    FlangeSpec { std: Standard::Asme, rating: "CL900", nps: "24", dn: 600, od: 1041.0, tf: 139.7, hub_x: Some(749.0), neck_ah: Some(609.6), y_so: Some(203.0), y_wn: Some(292.0), bore_so: Some(616.0), bore_wn: Some(547.68), hub_h: Some(101.53), pcd: 901.7, bolt_hole_d: 66.675, bolt_qty: 20, rf_od: 692.2, rf_h: 6.4, mass_wn_kg: Some(722.983), mass_so_kg: Some(600.823), mass_bl_kg: Some(856.798) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "1/2", dn: 15, od: 121.0, tf: 22.4, hub_x: Some(38.0), neck_ah: Some(21.3), y_so: Some(32.0), y_wn: Some(60.0), bore_so: Some(22.4), bore_wn: Some(13.88), hub_h: Some(25.07), pcd: 82.6, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 35.1, rf_h: 6.4, mass_wn_kg: Some(1.852), mass_so_kg: Some(1.736), mass_bl_kg: Some(1.749) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "3/4", dn: 20, od: 130.0, tf: 25.4, hub_x: Some(44.0), neck_ah: Some(26.7), y_so: Some(35.0), y_wn: Some(70.0), bore_so: Some(27.7), bore_wn: Some(18.85), hub_h: Some(29.73), pcd: 88.9, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 42.9, rf_h: 6.4, mass_wn_kg: Some(2.483), mass_so_kg: Some(2.286), mass_bl_kg: Some(2.337) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "1", dn: 25, od: 149.0, tf: 28.4, hub_x: Some(52.0), neck_ah: Some(33.5), y_so: Some(41.0), y_wn: Some(73.0), bore_so: Some(34.5), bore_wn: Some(24.3), hub_h: Some(29.73), pcd: 101.6, bolt_hole_d: 25.4, bolt_qty: 4, rf_od: 50.8, rf_h: 6.4, mass_wn_kg: Some(3.613), mass_so_kg: Some(3.345), mass_bl_kg: Some(3.435) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "1 1/4", dn: 32, od: 159.0, tf: 28.4, hub_x: Some(64.0), neck_ah: Some(42.2), y_so: Some(41.0), y_wn: Some(73.0), bore_so: Some(43.2), bore_wn: Some(32.46), hub_h: Some(29.73), pcd: 111.1, bolt_hole_d: 25.4, bolt_qty: 4, rf_od: 63.5, rf_h: 6.4, mass_wn_kg: Some(4.188), mass_so_kg: Some(3.821), mass_bl_kg: Some(3.975) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "1 1/2", dn: 40, od: 178.0, tf: 31.8, hub_x: Some(70.0), neck_ah: Some(48.3), y_so: Some(44.0), y_wn: Some(83.0), bore_so: Some(49.5), bore_wn: Some(38.1), hub_h: Some(34.13), pcd: 124.0, bolt_hole_d: 28.575, bolt_qty: 4, rf_od: 73.0, rf_h: 6.4, mass_wn_kg: Some(5.819), mass_so_kg: Some(5.275), mass_bl_kg: Some(5.572) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "2", dn: 50, od: 216.0, tf: 38.1, hub_x: Some(105.0), neck_ah: Some(60.5), y_so: Some(57.0), y_wn: Some(102.0), bore_so: Some(62.0), bore_wn: Some(49.24), hub_h: Some(42.6), pcd: 165.1, bolt_hole_d: 25.4, bolt_qty: 8, rf_od: 91.9, rf_h: 6.4, mass_wn_kg: Some(10.545), mass_so_kg: Some(9.681), mass_bl_kg: Some(9.747) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "2 1/2", dn: 65, od: 244.0, tf: 41.1, hub_x: Some(124.0), neck_ah: Some(73.2), y_so: Some(64.0), y_wn: Some(105.0), bore_so: Some(74.7), bore_wn: Some(59.0), hub_h: Some(42.6), pcd: 190.5, bolt_hole_d: 28.575, bolt_qty: 8, rf_od: 104.6, rf_h: 6.4, mass_wn_kg: Some(14.491), mass_so_kg: Some(13.4), mass_bl_kg: Some(13.431) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "3", dn: 80, od: 267.0, tf: 47.8, hub_x: Some(133.0), neck_ah: Some(88.9), y_so: None, y_wn: Some(117.0), bore_so: None, bore_wn: Some(73.66), hub_h: Some(46.13), pcd: 203.2, bolt_hole_d: 31.75, bolt_qty: 8, rf_od: 127.0, rf_h: 6.4, mass_wn_kg: Some(19.39), mass_so_kg: None, mass_bl_kg: Some(18.633) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "4", dn: 100, od: 311.0, tf: 53.8, hub_x: Some(162.0), neck_ah: Some(114.3), y_so: None, y_wn: Some(124.0), bore_so: None, bore_wn: Some(97.18), hub_h: Some(46.8), pcd: 241.3, bolt_hole_d: 34.925, bolt_qty: 8, rf_od: 157.2, rf_h: 6.4, mass_wn_kg: Some(29.072), mass_so_kg: None, mass_bl_kg: Some(28.845) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "5", dn: 125, od: 375.0, tf: 73.2, hub_x: Some(197.0), neck_ah: Some(141.2), y_so: None, y_wn: Some(155.0), bore_so: None, bore_wn: Some(122.26), hub_h: Some(54.53), pcd: 292.1, bolt_hole_d: 41.275, bolt_qty: 8, rf_od: 185.7, rf_h: 6.4, mass_wn_kg: Some(56.082), mass_so_kg: None, mass_bl_kg: Some(57.314) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "6", dn: 150, od: 394.0, tf: 82.6, hub_x: Some(229.0), neck_ah: Some(168.4), y_so: None, y_wn: Some(171.0), bore_so: None, bore_wn: Some(146.34), hub_h: Some(58.93), pcd: 317.5, bolt_hole_d: 38.1, bolt_qty: 12, rf_od: 215.9, rf_h: 6.4, mass_wn_kg: Some(67.215), mass_so_kg: None, mass_bl_kg: Some(70.185) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "8", dn: 200, od: 483.0, tf: 91.9, hub_x: Some(292.0), neck_ah: Some(219.2), y_so: None, y_wn: Some(213.0), bore_so: None, bore_wn: Some(193.68), hub_h: Some(80.73), pcd: 393.7, bolt_hole_d: 44.45, bolt_qty: 12, rf_od: 269.7, rf_h: 6.4, mass_wn_kg: Some(114.182), mass_so_kg: None, mass_bl_kg: Some(118.747) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "10", dn: 250, od: 584.0, tf: 108.0, hub_x: Some(368.0), neck_ah: Some(273.0), y_so: None, y_wn: Some(254.0), bore_so: None, bore_wn: Some(242.82), hub_h: Some(97.33), pcd: 482.6, bolt_hole_d: 50.8, bolt_qty: 12, rf_od: 323.8, rf_h: 6.4, mass_wn_kg: Some(198.597), mass_so_kg: None, mass_bl_kg: Some(206.476) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "12", dn: 300, od: 673.0, tf: 124.0, hub_x: Some(451.0), neck_ah: Some(323.8), y_so: None, y_wn: Some(282.0), bore_so: None, bore_wn: Some(288.84), hub_h: Some(105.33), pcd: 571.5, bolt_hole_d: 53.975, bolt_qty: 16, rf_od: 381.0, rf_h: 6.4, mass_wn_kg: Some(297.963), mass_so_kg: None, mass_bl_kg: Some(310.631) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "14", dn: 350, od: 749.0, tf: 133.4, hub_x: Some(495.0), neck_ah: Some(355.6), y_so: None, y_wn: Some(298.0), bore_so: None, bore_wn: Some(317.5), hub_h: Some(109.73), pcd: 635.0, bolt_hole_d: 60.325, bolt_qty: 16, rf_od: 412.8, rf_h: 6.4, mass_wn_kg: Some(394.547), mass_so_kg: None, mass_bl_kg: Some(413.513) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "16", dn: 400, od: 826.0, tf: 146.0, hub_x: Some(552.0), neck_ah: Some(406.4), y_so: None, y_wn: Some(311.0), bore_so: None, bore_wn: Some(363.52), hub_h: Some(110.0), pcd: 704.8, bolt_hole_d: 66.675, bolt_qty: 16, rf_od: 469.9, rf_h: 6.4, mass_wn_kg: Some(509.677), mass_so_kg: None, mass_bl_kg: Some(550.121) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "18", dn: 450, od: 914.0, tf: 162.1, hub_x: Some(597.0), neck_ah: Some(457.2), y_so: None, y_wn: Some(327.0), bore_so: None, bore_wn: Some(409.54), hub_h: Some(109.93), pcd: 774.7, bolt_hole_d: 73.025, bolt_qty: 16, rf_od: 533.4, rf_h: 6.4, mass_wn_kg: Some(671.738), mass_so_kg: None, mass_bl_kg: Some(749.629) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "20", dn: 500, od: 984.0, tf: 177.8, hub_x: Some(641.0), neck_ah: Some(508.0), y_so: None, y_wn: Some(356.0), bore_so: None, bore_wn: Some(455.62), hub_h: Some(118.8), pcd: 831.8, bolt_hole_d: 79.375, bolt_qty: 16, rf_od: 584.2, rf_h: 6.4, mass_wn_kg: Some(832.602), mass_so_kg: None, mass_bl_kg: Some(950.902) },
    FlangeSpec { std: Standard::Asme, rating: "CL1500", nps: "24", dn: 600, od: 1168.0, tf: 203.2, hub_x: Some(762.0), neck_ah: Some(609.6), y_so: None, y_wn: Some(406.0), bore_so: None, bore_wn: Some(547.68), hub_h: Some(135.2), pcd: 990.6, bolt_hole_d: 92.075, bolt_qty: 16, rf_od: 692.2, rf_h: 6.4, mass_wn_kg: Some(1336.88), mass_so_kg: None, mass_bl_kg: Some(1539.17) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "1/2", dn: 15, od: 133.0, tf: 30.2, hub_x: Some(43.0), neck_ah: Some(21.3), y_so: Some(40.0), y_wn: Some(73.0), bore_so: None, bore_wn: Some(13.88), hub_h: Some(28.53), pcd: 88.9, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 35.1, rf_h: 6.4, mass_wn_kg: Some(3.068), mass_so_kg: None, mass_bl_kg: Some(2.926) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "3/4", dn: 20, od: 140.0, tf: 31.8, hub_x: Some(51.0), neck_ah: Some(26.7), y_so: Some(43.0), y_wn: Some(79.0), bore_so: None, bore_wn: Some(18.85), hub_h: Some(31.47), pcd: 95.2, bolt_hole_d: 22.225, bolt_qty: 4, rf_od: 42.9, rf_h: 6.4, mass_wn_kg: Some(3.654), mass_so_kg: None, mass_bl_kg: Some(3.455) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "1", dn: 25, od: 159.0, tf: 35.1, hub_x: Some(57.0), neck_ah: Some(33.5), y_so: Some(48.0), y_wn: Some(89.0), bore_so: None, bore_wn: Some(24.3), hub_h: Some(35.93), pcd: 108.0, bolt_hole_d: 25.4, bolt_qty: 4, rf_od: 50.8, rf_h: 6.4, mass_wn_kg: Some(5.177), mass_so_kg: None, mass_bl_kg: Some(4.912) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "1 1/4", dn: 32, od: 184.0, tf: 38.1, hub_x: Some(73.0), neck_ah: Some(42.2), y_so: Some(52.0), y_wn: Some(95.0), bore_so: None, bore_wn: Some(32.46), hub_h: Some(37.93), pcd: 130.0, bolt_hole_d: 28.575, bolt_qty: 4, rf_od: 63.5, rf_h: 6.4, mass_wn_kg: Some(7.571), mass_so_kg: None, mass_bl_kg: Some(7.186) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "1 1/2", dn: 40, od: 203.0, tf: 44.4, hub_x: Some(79.0), neck_ah: Some(48.3), y_so: Some(60.0), y_wn: Some(111.0), bore_so: None, bore_wn: Some(38.1), hub_h: Some(44.4), pcd: 146.0, bolt_hole_d: 31.75, bolt_qty: 4, rf_od: 73.0, rf_h: 6.4, mass_wn_kg: Some(10.633), mass_so_kg: None, mass_bl_kg: Some(10.177) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "2", dn: 50, od: 235.0, tf: 50.8, hub_x: Some(95.0), neck_ah: Some(60.5), y_so: Some(70.0), y_wn: Some(127.0), bore_so: None, bore_wn: Some(49.24), hub_h: Some(50.8), pcd: 171.4, bolt_hole_d: 28.575, bolt_qty: 8, rf_od: 91.9, rf_h: 6.4, mass_wn_kg: Some(15.85), mass_so_kg: None, mass_bl_kg: Some(15.251) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "2 1/2", dn: 65, od: 267.0, tf: 57.2, hub_x: Some(114.0), neck_ah: Some(73.2), y_so: Some(79.0), y_wn: Some(143.0), bore_so: None, bore_wn: Some(59.0), hub_h: Some(57.2), pcd: 196.8, bolt_hole_d: 31.75, bolt_qty: 8, rf_od: 104.6, rf_h: 6.4, mass_wn_kg: Some(23.311), mass_so_kg: None, mass_bl_kg: Some(22.297) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "3", dn: 80, od: 305.0, tf: 66.5, hub_x: Some(133.0), neck_ah: Some(88.9), y_so: None, y_wn: Some(168.0), bore_so: None, bore_wn: Some(73.66), hub_h: Some(67.67), pcd: 228.6, bolt_hole_d: 34.925, bolt_qty: 8, rf_od: 127.0, rf_h: 6.4, mass_wn_kg: Some(35.371), mass_so_kg: None, mass_bl_kg: Some(34.139) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "4", dn: 100, od: 356.0, tf: 76.2, hub_x: Some(165.0), neck_ah: Some(114.3), y_so: None, y_wn: Some(190.0), bore_so: None, bore_wn: Some(92.04), hub_h: Some(75.87), pcd: 273.0, bolt_hole_d: 41.275, bolt_qty: 8, rf_od: 157.2, rf_h: 6.4, mass_wn_kg: Some(55.492), mass_so_kg: None, mass_bl_kg: Some(53.138) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "5", dn: 125, od: 419.0, tf: 91.9, hub_x: Some(203.0), neck_ah: Some(141.2), y_so: None, y_wn: Some(229.0), bore_so: None, bore_wn: Some(115.9), hub_h: Some(91.4), pcd: 323.8, bolt_hole_d: 47.625, bolt_qty: 8, rf_od: 185.7, rf_h: 6.4, mass_wn_kg: Some(92.713), mass_so_kg: None, mass_bl_kg: Some(89.192) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "6", dn: 150, od: 483.0, tf: 108.0, hub_x: Some(235.0), neck_ah: Some(168.4), y_so: None, y_wn: Some(273.0), bore_so: None, bore_wn: Some(139.74), hub_h: Some(110.0), pcd: 368.3, bolt_hole_d: 53.975, bolt_qty: 8, rf_od: 215.9, rf_h: 6.4, mass_wn_kg: Some(144.41), mass_so_kg: None, mass_bl_kg: Some(139.819) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "8", dn: 200, od: 552.0, tf: 127.0, hub_x: Some(305.0), neck_ah: Some(219.2), y_so: None, y_wn: Some(318.0), bore_so: None, bore_wn: Some(182.56), hub_h: Some(127.33), pcd: 438.2, bolt_hole_d: 53.975, bolt_qty: 12, rf_od: 269.7, rf_h: 6.4, mass_wn_kg: Some(219.14), mass_so_kg: None, mass_bl_kg: Some(211.211) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "10", dn: 250, od: 673.0, tf: 165.1, hub_x: Some(375.0), neck_ah: Some(273.0), y_so: None, y_wn: Some(419.0), bore_so: None, bore_wn: Some(230.12), hub_h: Some(169.27), pcd: 539.8, bolt_hole_d: 66.675, bolt_qty: 12, rf_od: 323.8, rf_h: 6.4, mass_wn_kg: Some(419.284), mass_so_kg: None, mass_bl_kg: Some(406.736) },
    FlangeSpec { std: Standard::Asme, rating: "CL2500", nps: "12", dn: 300, od: 762.0, tf: 184.2, hub_x: Some(441.0), neck_ah: Some(323.8), y_so: None, y_wn: Some(464.0), bore_so: None, bore_wn: Some(273.0), hub_h: Some(186.53), pcd: 619.3, bolt_hole_d: 73.025, bolt_qty: 12, rf_od: 381.0, rf_h: 6.4, mass_wn_kg: Some(603.311), mass_so_kg: None, mass_bl_kg: Some(586.742) },
    // --- KS B 1503 10K (판형 삽입용접 SOP / 블라인드 BL, 15A ~ 600A) ---
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "1/2", dn: 15, od: 95.0, tf: 12.0, hub_x: None, neck_ah: None, y_so: Some(12.0), y_wn: None, bore_so: Some(22.2), bore_wn: None, hub_h: None, pcd: 70.0, bolt_hole_d: 15.0, bolt_qty: 4, rf_od: 51.0, rf_h: 1.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "3/4", dn: 20, od: 100.0, tf: 14.0, hub_x: None, neck_ah: None, y_so: Some(14.0), y_wn: None, bore_so: Some(27.7), bore_wn: None, hub_h: None, pcd: 75.0, bolt_hole_d: 15.0, bolt_qty: 4, rf_od: 56.0, rf_h: 1.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "1", dn: 25, od: 125.0, tf: 14.0, hub_x: None, neck_ah: None, y_so: Some(14.0), y_wn: None, bore_so: Some(34.5), bore_wn: None, hub_h: None, pcd: 90.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 67.0, rf_h: 1.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "1 1/4", dn: 32, od: 135.0, tf: 16.0, hub_x: None, neck_ah: None, y_so: Some(16.0), y_wn: None, bore_so: Some(43.2), bore_wn: None, hub_h: None, pcd: 100.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 76.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "1 1/2", dn: 40, od: 140.0, tf: 16.0, hub_x: None, neck_ah: None, y_so: Some(16.0), y_wn: None, bore_so: Some(49.1), bore_wn: None, hub_h: None, pcd: 105.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 81.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "2", dn: 50, od: 155.0, tf: 16.0, hub_x: None, neck_ah: None, y_so: Some(16.0), y_wn: None, bore_so: Some(61.1), bore_wn: None, hub_h: None, pcd: 120.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 96.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "2 1/2", dn: 65, od: 175.0, tf: 18.0, hub_x: None, neck_ah: None, y_so: Some(18.0), y_wn: None, bore_so: Some(77.1), bore_wn: None, hub_h: None, pcd: 140.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 116.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "3", dn: 80, od: 185.0, tf: 18.0, hub_x: None, neck_ah: None, y_so: Some(18.0), y_wn: None, bore_so: Some(90.0), bore_wn: None, hub_h: None, pcd: 150.0, bolt_hole_d: 19.0, bolt_qty: 8, rf_od: 126.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "3 1/2", dn: 90, od: 195.0, tf: 18.0, hub_x: None, neck_ah: None, y_so: Some(18.0), y_wn: None, bore_so: Some(102.6), bore_wn: None, hub_h: None, pcd: 160.0, bolt_hole_d: 19.0, bolt_qty: 8, rf_od: 136.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "4", dn: 100, od: 210.0, tf: 18.0, hub_x: None, neck_ah: None, y_so: Some(18.0), y_wn: None, bore_so: Some(115.4), bore_wn: None, hub_h: None, pcd: 175.0, bolt_hole_d: 19.0, bolt_qty: 8, rf_od: 151.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "5", dn: 125, od: 250.0, tf: 20.0, hub_x: None, neck_ah: None, y_so: Some(20.0), y_wn: None, bore_so: Some(141.2), bore_wn: None, hub_h: None, pcd: 210.0, bolt_hole_d: 23.0, bolt_qty: 8, rf_od: 182.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "6", dn: 150, od: 280.0, tf: 22.0, hub_x: None, neck_ah: None, y_so: Some(22.0), y_wn: None, bore_so: Some(166.6), bore_wn: None, hub_h: None, pcd: 240.0, bolt_hole_d: 23.0, bolt_qty: 8, rf_od: 212.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "8", dn: 200, od: 330.0, tf: 22.0, hub_x: None, neck_ah: None, y_so: Some(22.0), y_wn: None, bore_so: Some(218.0), bore_wn: None, hub_h: None, pcd: 290.0, bolt_hole_d: 23.0, bolt_qty: 12, rf_od: 262.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "10", dn: 250, od: 400.0, tf: 24.0, hub_x: None, neck_ah: None, y_so: Some(24.0), y_wn: None, bore_so: Some(269.5), bore_wn: None, hub_h: None, pcd: 355.0, bolt_hole_d: 25.0, bolt_qty: 12, rf_od: 324.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "12", dn: 300, od: 445.0, tf: 24.0, hub_x: None, neck_ah: None, y_so: Some(24.0), y_wn: None, bore_so: Some(321.0), bore_wn: None, hub_h: None, pcd: 400.0, bolt_hole_d: 25.0, bolt_qty: 16, rf_od: 368.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "14", dn: 350, od: 490.0, tf: 26.0, hub_x: None, neck_ah: None, y_so: Some(26.0), y_wn: None, bore_so: Some(358.1), bore_wn: None, hub_h: None, pcd: 445.0, bolt_hole_d: 25.0, bolt_qty: 16, rf_od: 413.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "16", dn: 400, od: 560.0, tf: 28.0, hub_x: None, neck_ah: None, y_so: Some(28.0), y_wn: None, bore_so: Some(409.0), bore_wn: None, hub_h: None, pcd: 510.0, bolt_hole_d: 27.0, bolt_qty: 16, rf_od: 475.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "18", dn: 450, od: 620.0, tf: 30.0, hub_x: None, neck_ah: None, y_so: Some(30.0), y_wn: None, bore_so: Some(460.0), bore_wn: None, hub_h: None, pcd: 565.0, bolt_hole_d: 27.0, bolt_qty: 20, rf_od: 530.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "20", dn: 500, od: 675.0, tf: 30.0, hub_x: None, neck_ah: None, y_so: Some(30.0), y_wn: None, bore_so: Some(511.0), bore_wn: None, hub_h: None, pcd: 620.0, bolt_hole_d: 27.0, bolt_qty: 20, rf_od: 585.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "22", dn: 550, od: 745.0, tf: 32.0, hub_x: None, neck_ah: None, y_so: Some(32.0), y_wn: None, bore_so: Some(562.0), bore_wn: None, hub_h: None, pcd: 680.0, bolt_hole_d: 33.0, bolt_qty: 20, rf_od: 640.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "10K", nps: "24", dn: 600, od: 795.0, tf: 32.0, hub_x: None, neck_ah: None, y_so: Some(32.0), y_wn: None, bore_so: Some(613.0), bore_wn: None, hub_h: None, pcd: 730.0, bolt_hole_d: 33.0, bolt_qty: 24, rf_od: 690.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    // --- KS B 1503 20K (허브형 삽입용접 SOH / 블라인드 BL, 15A ~ 600A) ---
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "1/2", dn: 15, od: 95.0, tf: 14.0, hub_x: Some(36.0), neck_ah: None, y_so: Some(20.0), y_wn: None, bore_so: Some(22.2), bore_wn: None, hub_h: None, pcd: 70.0, bolt_hole_d: 15.0, bolt_qty: 4, rf_od: 51.0, rf_h: 1.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "3/4", dn: 20, od: 100.0, tf: 16.0, hub_x: Some(42.0), neck_ah: None, y_so: Some(22.0), y_wn: None, bore_so: Some(27.7), bore_wn: None, hub_h: None, pcd: 75.0, bolt_hole_d: 15.0, bolt_qty: 4, rf_od: 56.0, rf_h: 1.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "1", dn: 25, od: 125.0, tf: 16.0, hub_x: Some(50.0), neck_ah: None, y_so: Some(24.0), y_wn: None, bore_so: Some(34.5), bore_wn: None, hub_h: None, pcd: 90.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 67.0, rf_h: 1.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "1 1/4", dn: 32, od: 135.0, tf: 18.0, hub_x: Some(60.0), neck_ah: None, y_so: Some(26.0), y_wn: None, bore_so: Some(43.2), bore_wn: None, hub_h: None, pcd: 100.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 76.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "1 1/2", dn: 40, od: 140.0, tf: 18.0, hub_x: Some(66.0), neck_ah: None, y_so: Some(26.0), y_wn: None, bore_so: Some(49.1), bore_wn: None, hub_h: None, pcd: 105.0, bolt_hole_d: 19.0, bolt_qty: 4, rf_od: 81.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "2", dn: 50, od: 155.0, tf: 18.0, hub_x: Some(82.0), neck_ah: None, y_so: Some(26.0), y_wn: None, bore_so: Some(61.1), bore_wn: None, hub_h: None, pcd: 120.0, bolt_hole_d: 19.0, bolt_qty: 8, rf_od: 96.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "2 1/2", dn: 65, od: 175.0, tf: 20.0, hub_x: Some(100.0), neck_ah: None, y_so: Some(30.0), y_wn: None, bore_so: Some(77.1), bore_wn: None, hub_h: None, pcd: 140.0, bolt_hole_d: 19.0, bolt_qty: 8, rf_od: 116.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "3", dn: 80, od: 200.0, tf: 22.0, hub_x: Some(114.0), neck_ah: None, y_so: Some(34.0), y_wn: None, bore_so: Some(90.0), bore_wn: None, hub_h: None, pcd: 160.0, bolt_hole_d: 23.0, bolt_qty: 8, rf_od: 132.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "3 1/2", dn: 90, od: 210.0, tf: 24.0, hub_x: Some(126.0), neck_ah: None, y_so: Some(36.0), y_wn: None, bore_so: Some(102.6), bore_wn: None, hub_h: None, pcd: 170.0, bolt_hole_d: 23.0, bolt_qty: 8, rf_od: 145.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "4", dn: 100, od: 225.0, tf: 24.0, hub_x: Some(140.0), neck_ah: None, y_so: Some(36.0), y_wn: None, bore_so: Some(115.4), bore_wn: None, hub_h: None, pcd: 185.0, bolt_hole_d: 23.0, bolt_qty: 8, rf_od: 160.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "5", dn: 125, od: 270.0, tf: 26.0, hub_x: Some(170.0), neck_ah: None, y_so: Some(40.0), y_wn: None, bore_so: Some(141.2), bore_wn: None, hub_h: None, pcd: 225.0, bolt_hole_d: 25.0, bolt_qty: 12, rf_od: 195.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "6", dn: 150, od: 305.0, tf: 28.0, hub_x: Some(198.0), neck_ah: None, y_so: Some(42.0), y_wn: None, bore_so: Some(166.6), bore_wn: None, hub_h: None, pcd: 260.0, bolt_hole_d: 25.0, bolt_qty: 12, rf_od: 230.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "8", dn: 200, od: 350.0, tf: 30.0, hub_x: Some(250.0), neck_ah: None, y_so: Some(46.0), y_wn: None, bore_so: Some(218.0), bore_wn: None, hub_h: None, pcd: 305.0, bolt_hole_d: 25.0, bolt_qty: 12, rf_od: 275.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "10", dn: 250, od: 430.0, tf: 34.0, hub_x: Some(310.0), neck_ah: None, y_so: Some(52.0), y_wn: None, bore_so: Some(269.5), bore_wn: None, hub_h: None, pcd: 380.0, bolt_hole_d: 27.0, bolt_qty: 12, rf_od: 345.0, rf_h: 2.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "12", dn: 300, od: 480.0, tf: 36.0, hub_x: Some(364.0), neck_ah: None, y_so: Some(56.0), y_wn: None, bore_so: Some(321.0), bore_wn: None, hub_h: None, pcd: 430.0, bolt_hole_d: 27.0, bolt_qty: 16, rf_od: 395.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "14", dn: 350, od: 540.0, tf: 40.0, hub_x: Some(406.0), neck_ah: None, y_so: Some(62.0), y_wn: None, bore_so: Some(358.1), bore_wn: None, hub_h: None, pcd: 480.0, bolt_hole_d: 33.0, bolt_qty: 16, rf_od: 440.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "16", dn: 400, od: 605.0, tf: 46.0, hub_x: Some(464.0), neck_ah: None, y_so: Some(70.0), y_wn: None, bore_so: Some(409.0), bore_wn: None, hub_h: None, pcd: 540.0, bolt_hole_d: 33.0, bolt_qty: 16, rf_od: 495.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "18", dn: 450, od: 675.0, tf: 48.0, hub_x: Some(518.0), neck_ah: None, y_so: Some(78.0), y_wn: None, bore_so: Some(460.0), bore_wn: None, hub_h: None, pcd: 605.0, bolt_hole_d: 33.0, bolt_qty: 20, rf_od: 560.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "20", dn: 500, od: 730.0, tf: 50.0, hub_x: Some(572.0), neck_ah: None, y_so: Some(84.0), y_wn: None, bore_so: Some(511.0), bore_wn: None, hub_h: None, pcd: 660.0, bolt_hole_d: 33.0, bolt_qty: 20, rf_od: 615.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "22", dn: 550, od: 795.0, tf: 52.0, hub_x: Some(624.0), neck_ah: None, y_so: Some(90.0), y_wn: None, bore_so: Some(562.0), bore_wn: None, hub_h: None, pcd: 720.0, bolt_hole_d: 39.0, bolt_qty: 20, rf_od: 670.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
    FlangeSpec { std: Standard::Ks, rating: "20K", nps: "24", dn: 600, od: 845.0, tf: 54.0, hub_x: Some(678.0), neck_ah: None, y_so: Some(96.0), y_wn: None, bore_so: Some(613.0), bore_wn: None, hub_h: None, pcd: 770.0, bolt_hole_d: 39.0, bolt_qty: 24, rf_od: 720.0, rf_h: 3.0, mass_wn_kg: None, mass_so_kg: None, mass_bl_kg: None },
];

// ============================================================================
// 3. 형강 테이블 (등변 ㄱ형강 17종 / IPE 12종 / 정사각관 13종)
// ============================================================================
pub const ANGLES: &[AngleSpec] = &[
    AngleSpec { name: "25x25x3", a: 25.0, t: 3.0, r1: 3.5, r2: 2.0, weight_kg_m: 1.11 },
    AngleSpec { name: "25x25x5", a: 25.0, t: 5.0, r1: 3.5, r2: 2.0, weight_kg_m: 1.77 },
    AngleSpec { name: "30x30x3", a: 30.0, t: 3.0, r1: 5.0, r2: 2.5, weight_kg_m: 1.36 },
    AngleSpec { name: "30x30x5", a: 30.0, t: 5.0, r1: 5.0, r2: 2.5, weight_kg_m: 2.18 },
    AngleSpec { name: "40x40x3", a: 40.0, t: 3.0, r1: 6.0, r2: 3.0, weight_kg_m: 1.85 },
    AngleSpec { name: "40x40x4", a: 40.0, t: 4.0, r1: 6.0, r2: 3.0, weight_kg_m: 2.42 },
    AngleSpec { name: "40x40x5", a: 40.0, t: 5.0, r1: 6.0, r2: 3.0, weight_kg_m: 2.97 },
    AngleSpec { name: "40x40x6", a: 40.0, t: 6.0, r1: 6.0, r2: 3.0, weight_kg_m: 3.52 },
    AngleSpec { name: "45x45x3", a: 45.0, t: 3.0, r1: 7.0, r2: 3.5, weight_kg_m: 2.1 },
    AngleSpec { name: "45x45x4", a: 45.0, t: 4.0, r1: 7.0, r2: 3.5, weight_kg_m: 2.74 },
    AngleSpec { name: "45x45x5", a: 45.0, t: 5.0, r1: 7.0, r2: 3.5, weight_kg_m: 3.38 },
    AngleSpec { name: "45x45x6", a: 45.0, t: 6.0, r1: 7.0, r2: 3.5, weight_kg_m: 4.0 },
    AngleSpec { name: "50x50x3", a: 50.0, t: 3.0, r1: 7.0, r2: 3.5, weight_kg_m: 2.34 },
    AngleSpec { name: "50x50x4", a: 50.0, t: 4.0, r1: 7.0, r2: 3.5, weight_kg_m: 3.06 },
    AngleSpec { name: "50x50x5", a: 50.0, t: 5.0, r1: 7.0, r2: 3.5, weight_kg_m: 3.77 },
    AngleSpec { name: "50x50x6", a: 50.0, t: 6.0, r1: 7.0, r2: 3.5, weight_kg_m: 4.47 },
    AngleSpec { name: "50x50x8", a: 50.0, t: 8.0, r1: 7.0, r2: 3.5, weight_kg_m: 5.82 },
];

pub const IPES: &[IpeSpec] = &[
    IpeSpec { name: "IPE-AA 100", h: 97.6, b: 55.0, tw: 3.6, tf: 4.5, r: 7.0, weight_kg_m: 6.72 },
    IpeSpec { name: "IPE 100", h: 100.0, b: 55.0, tw: 4.1, tf: 5.7, r: 7.0, weight_kg_m: 8.1 },
    IpeSpec { name: "IPE-AA 120", h: 117.0, b: 64.0, tw: 3.8, tf: 4.8, r: 7.0, weight_kg_m: 8.36 },
    IpeSpec { name: "IPE 120", h: 120.0, b: 64.0, tw: 4.4, tf: 6.3, r: 7.0, weight_kg_m: 10.4 },
    IpeSpec { name: "IPE-AA 140", h: 136.6, b: 73.0, tw: 3.8, tf: 5.2, r: 7.0, weight_kg_m: 10.1 },
    IpeSpec { name: "IPE 140", h: 140.0, b: 73.0, tw: 4.7, tf: 6.9, r: 7.0, weight_kg_m: 12.9 },
    IpeSpec { name: "IPE-AA 160", h: 156.4, b: 82.0, tw: 4.0, tf: 5.6, r: 9.0, weight_kg_m: 12.3 },
    IpeSpec { name: "IPE 160", h: 160.0, b: 82.0, tw: 5.0, tf: 7.4, r: 9.0, weight_kg_m: 15.8 },
    IpeSpec { name: "IPE-AA 180", h: 176.4, b: 91.0, tw: 4.3, tf: 6.2, r: 9.0, weight_kg_m: 14.9 },
    IpeSpec { name: "IPE 180", h: 180.0, b: 91.0, tw: 5.3, tf: 8.0, r: 9.0, weight_kg_m: 18.8 },
    IpeSpec { name: "IPE-AA 200", h: 196.4, b: 100.0, tw: 4.5, tf: 6.7, r: 12.0, weight_kg_m: 18.0 },
    IpeSpec { name: "IPE 200", h: 200.0, b: 100.0, tw: 5.6, tf: 8.5, r: 12.0, weight_kg_m: 22.4 },
];

pub const SQ_TUBES: &[SqTubeSpec] = &[
    SqTubeSpec { name: "25x25x2.0", b: 25.0, t: 2.0, weight_kg_m: 1.4797 },
    SqTubeSpec { name: "25x25x2.5", b: 25.0, t: 2.5, weight_kg_m: 1.8188 },
    SqTubeSpec { name: "25x25x3.0", b: 25.0, t: 3.0, weight_kg_m: 2.1456 },
    SqTubeSpec { name: "32x32x2.5", b: 32.0, t: 2.5, weight_kg_m: 2.312 },
    SqTubeSpec { name: "32x32x3.0", b: 32.0, t: 3.0, weight_kg_m: 2.7374 },
    SqTubeSpec { name: "38x38x2.0", b: 38.0, t: 2.0, weight_kg_m: 2.2886 },
    SqTubeSpec { name: "38x38x3.0", b: 38.0, t: 3.0, weight_kg_m: 3.3589 },
    SqTubeSpec { name: "38x38x3.5", b: 38.0, t: 3.5, weight_kg_m: 3.8756 },
    SqTubeSpec { name: "50x50x2.5", b: 50.0, t: 2.5, weight_kg_m: 3.7609 },
    SqTubeSpec { name: "50x50x3.0", b: 50.0, t: 3.0, weight_kg_m: 4.4761 },
    SqTubeSpec { name: "50x50x3.5", b: 50.0, t: 3.5, weight_kg_m: 5.1789 },
    SqTubeSpec { name: "50x50x4.0", b: 50.0, t: 4.0, weight_kg_m: 5.8694 },
    SqTubeSpec { name: "50x50x4.5", b: 50.0, t: 4.5, weight_kg_m: 6.5476 },
];

// ============================================================================
// 4. 플러그인 조회용 헬퍼 함수
// ============================================================================
pub fn find_pipe(std: Standard, dn: u16, sch: &str) -> Option<&'static PipeSpec> {
    PIPES.iter().find(|p| p.std == std && p.dn == dn && p.sch == sch)
}

pub fn find_flange(std: Standard, rating: &str, dn: u16) -> Option<&'static FlangeSpec> {
    FLANGES.iter().find(|f| f.std == std && f.rating == rating && f.dn == dn)
}

pub fn find_angle(name: &str) -> Option<&'static AngleSpec> {
    ANGLES.iter().find(|a| a.name == name)
}

pub fn find_ipe(name: &str) -> Option<&'static IpeSpec> {
    IPES.iter().find(|i| i.name == name)
}

pub fn find_sq_tube(name: &str) -> Option<&'static SqTubeSpec> {
    SQ_TUBES.iter().find(|s| s.name == name)
}


// ============================================================================
// 5. 배관 피팅 치수 테이블 (ASME B16.9 / KS B 1522 기준, 단위: mm)
//    - lr_radius: 90° 롱 엘보 곡률반경 (1.5D)
//    - sr_radius: 90° 숏 엘보 곡률반경 (1.0D, 미지원 소구경은 None)
//    - tee_c:     동경 티 중심~끝단 거리 (C)
//    - red_h:     동심 리듀서 전장 (H)
// ============================================================================
#[derive(Debug, Clone, Copy)]
pub struct FittingSpec {
    pub dn: u16,
    pub lr_radius: f64,
    pub sr_radius: Option<f64>,
    pub tee_c: f64,
    pub red_h: f64,
}

pub const FITTINGS: &[FittingSpec] = &[
    FittingSpec { dn: 15,  lr_radius: 38.0,  sr_radius: None,        tee_c: 25.0,  red_h: 38.0 },
    FittingSpec { dn: 20,  lr_radius: 38.0,  sr_radius: None,        tee_c: 29.0,  red_h: 38.0 },
    FittingSpec { dn: 25,  lr_radius: 38.0,  sr_radius: Some(25.4),  tee_c: 38.0,  red_h: 51.0 },
    FittingSpec { dn: 32,  lr_radius: 48.0,  sr_radius: Some(32.0),  tee_c: 48.0,  red_h: 51.0 },
    FittingSpec { dn: 40,  lr_radius: 57.0,  sr_radius: Some(38.0),  tee_c: 57.0,  red_h: 64.0 },
    FittingSpec { dn: 50,  lr_radius: 76.0,  sr_radius: Some(51.0),  tee_c: 64.0,  red_h: 76.0 },
    FittingSpec { dn: 65,  lr_radius: 95.0,  sr_radius: Some(64.0),  tee_c: 76.0,  red_h: 89.0 },
    FittingSpec { dn: 80,  lr_radius: 114.0, sr_radius: Some(76.0),  tee_c: 86.0,  red_h: 89.0 },
    FittingSpec { dn: 90,  lr_radius: 133.0, sr_radius: Some(89.0),  tee_c: 95.0,  red_h: 102.0 },
    FittingSpec { dn: 100, lr_radius: 152.0, sr_radius: Some(102.0), tee_c: 105.0, red_h: 102.0 },
    FittingSpec { dn: 125, lr_radius: 190.0, sr_radius: Some(127.0), tee_c: 124.0, red_h: 127.0 },
    FittingSpec { dn: 150, lr_radius: 229.0, sr_radius: Some(152.0), tee_c: 143.0, red_h: 140.0 },
    FittingSpec { dn: 200, lr_radius: 305.0, sr_radius: Some(203.0), tee_c: 178.0, red_h: 152.0 },
    FittingSpec { dn: 250, lr_radius: 381.0, sr_radius: Some(254.0), tee_c: 216.0, red_h: 178.0 },
    FittingSpec { dn: 300, lr_radius: 457.0, sr_radius: Some(305.0), tee_c: 254.0, red_h: 203.0 },
    FittingSpec { dn: 350, lr_radius: 533.0, sr_radius: Some(356.0), tee_c: 279.0, red_h: 330.0 },
    FittingSpec { dn: 400, lr_radius: 610.0, sr_radius: Some(406.0), tee_c: 305.0, red_h: 356.0 },
    FittingSpec { dn: 450, lr_radius: 686.0, sr_radius: Some(457.0), tee_c: 343.0, red_h: 381.0 },
    FittingSpec { dn: 500, lr_radius: 762.0, sr_radius: Some(508.0), tee_c: 381.0, red_h: 508.0 },
    FittingSpec { dn: 550, lr_radius: 838.0, sr_radius: Some(559.0), tee_c: 419.0, red_h: 508.0 },
    FittingSpec { dn: 600, lr_radius: 914.0, sr_radius: Some(610.0), tee_c: 432.0, red_h: 508.0 },
];

pub fn find_fitting(dn: u16) -> Option<&'static FittingSpec> {
    FITTINGS.iter().find(|f| f.dn == dn)
}

/// KS B 1522 / ASME B16.9 동경·이경 티(Tee) 분기구 중심~끝단 거리 `M` (mm) 산출.
/// - 동경 티 (`branch_dn == main_dn`): 본관 `C` (`tee_c`)와 동일.
/// - 이경 티 (`branch_dn < main_dn`): 표준 Reducing Outlet Tee 비율을 반영하며
///   본관 외벽에서 최소 16 mm 이상 용접 여유가 확보되도록 보정합니다.
pub fn tee_branch_m(main_dn: u16, branch_dn: u16, main_od: f64) -> f64 {
    let main_c = find_fitting(main_dn)
        .map(|f| f.tee_c)
        .unwrap_or((main_od * 1.05).max(25.0));
    if branch_dn >= main_dn {
        return main_c;
    }
    let branch_c = find_fitting(branch_dn)
        .map(|f| f.tee_c)
        .unwrap_or(main_c * 0.78);
    let raw = (main_c * 0.58 + branch_c * 0.42).round();
    raw.max((main_od * 0.5 + 16.0).ceil()).min(main_c)
}

/// ASME B31.1 / KS 표준 수배관 최대 지지 간격 (m)
pub fn asme_b31_1_support_span_m(dn: u16) -> f64 {
    match dn {
        0..=25 => 2.1,
        26..=32 => 2.4,
        33..=40 => 2.7,
        41..=50 => 3.0,
        51..=65 => 3.4,
        66..=80 => 3.7,
        81..=100 => 4.3,
        101..=125 => 4.9,
        126..=150 => 5.2,
        151..=200 => 5.8,
        201..=250 => 6.7,
        251..=300 => 7.0,
        _ => 7.6,
    }
}

/// KS A 0503 / ASME A13.1 산업 배관 유체 서비스 규격
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FluidService {
    Cw,
    Stm,
    Air,
    Oil,
    Gas,
    Chm,
}

impl FluidService {
    pub fn from_opt(s: Option<&str>) -> Option<Self> {
        match s.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("cw") | Some("water") => Some(Self::Cw),
            Some("stm") | Some("steam") => Some(Self::Stm),
            Some("air") => Some(Self::Air),
            Some("oil") => Some(Self::Oil),
            Some("gas") => Some(Self::Gas),
            Some("chm") | Some("chemical") => Some(Self::Chm),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Cw => "CW",
            Self::Stm => "STM",
            Self::Air => "AIR",
            Self::Oil => "OIL",
            Self::Gas => "GAS",
            Self::Chm => "CHM",
        }
    }

    pub fn label(self) -> &'static str {
        if cfg!(feature = "en") {
            match self {
                Self::Cw => "Cooling / Process Water (CW)",
                Self::Stm => "Steam (STM)",
                Self::Air => "Compressed Air (AIR)",
                Self::Oil => "Oil / Hydraulic (OIL)",
                Self::Gas => "Process / Fuel Gas (GAS)",
                Self::Chm => "Chemical Process (CHM)",
            }
        } else {
            match self {
                Self::Cw => "냉각수·용수 (CW)",
                Self::Stm => "증기·스팀 (STM)",
                Self::Air => "압축공기 (AIR)",
                Self::Oil => "오일·유압 (OIL)",
                Self::Gas => "연료·공정가스 (GAS)",
                Self::Chm => "화학·공정유체 (CHM)",
            }
        }
    }

    pub fn density_kg_m3(self) -> f64 {
        match self {
            Self::Cw => 1000.0,
            Self::Stm => 5.0,
            Self::Air => 8.0,
            Self::Oil => 880.0,
            Self::Gas => 1.2,
            Self::Chm => 1100.0,
        }
    }

    pub fn max_velocity_m_s(self) -> f64 {
        match self {
            Self::Cw => 2.5,
            Self::Stm => 30.0,
            Self::Air => 18.0,
            Self::Oil => 2.0,
            Self::Gas => 20.0,
            Self::Chm => 2.0,
        }
    }

    pub fn color_hex(self) -> &'static str {
        match self {
            Self::Cw => "#2E7D52",
            Self::Stm => "#B53838",
            Self::Air => "#3B7EB8",
            Self::Oil => "#8F6232",
            Self::Gas => "#C49B27",
            Self::Chm => "#7A4E9E",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PipeHydraulicResult {
    pub velocity_m_s: f64,
    pub pressure_drop_kpa_per_100m: f64,
    pub max_rec_velocity_m_s: f64,
    pub over_velocity: bool,
    pub fluid_mass_kg_per_m: f64,
}

/// 배관 내경(`id_mm`), 설계 유량(`flow_m3h`), 유체 서비스 기준 유속(m/s)·압력손실(kPa/100m)·단위길이당 유체 중량(kg/m) 산출
pub fn calc_pipe_hydraulics(id_mm: f64, flow_m3h: f64, fluid: FluidService) -> PipeHydraulicResult {
    let d_m = (id_mm / 1000.0).max(0.001);
    let area_m2 = std::f64::consts::FRAC_PI_4 * d_m * d_m;
    let q_m3s = flow_m3h.max(0.0) / 3600.0;
    let vel = q_m3s / area_m2;
    let rho = fluid.density_kg_m3();
    // 상용 강관 난류 영역 대표 마찰계수 f ≈ 0.020 기준 Darcy-Weisbach 압력손실 (kPa / 100m)
    let dp_pa_100m = 0.020 * (100.0 / d_m) * (rho * vel * vel * 0.5);
    let max_v = fluid.max_velocity_m_s();
    PipeHydraulicResult {
        velocity_m_s: vel,
        pressure_drop_kpa_per_100m: dp_pa_100m / 1000.0,
        max_rec_velocity_m_s: max_v,
        over_velocity: vel > max_v,
        fluid_mass_kg_per_m: area_m2 * rho,
    }
}


// ============================================================================
// 6. KS D 3502 형강 테이블 (H형강 18종 / ㄷ형강 13종, 단위: mm / kg)
// ============================================================================
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct HBeamSpec {
    pub name: &'static str,
    pub h: f64,
    pub b: f64,
    pub t1: f64, // 웨브 두께
    pub t2: f64, // 플랜지 두께
    pub r: f64,
    pub weight_kg_m: f64,
}

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct ChannelSpec {
    pub name: &'static str,
    pub h: f64,
    pub b: f64,
    pub t1: f64, // 웨브 두께
    pub t2: f64, // 플랜지 두께
    pub r1: f64,
    pub r2: f64,
    pub weight_kg_m: f64,
}

pub const H_BEAMS: &[HBeamSpec] = &[
    HBeamSpec { name: "100x100x6x8",    h: 100.0, b: 100.0, t1: 6.0,  t2: 8.0,  r: 8.0,  weight_kg_m: 17.2 },
    HBeamSpec { name: "125x125x6.5x9",  h: 125.0, b: 125.0, t1: 6.5,  t2: 9.0,  r: 8.0,  weight_kg_m: 23.8 },
    HBeamSpec { name: "150x75x5x7",     h: 150.0, b: 75.0,  t1: 5.0,  t2: 7.0,  r: 8.0,  weight_kg_m: 14.0 },
    HBeamSpec { name: "150x150x7x10",   h: 150.0, b: 150.0, t1: 7.0,  t2: 10.0, r: 8.0,  weight_kg_m: 31.5 },
    HBeamSpec { name: "175x175x7.5x11", h: 175.0, b: 175.0, t1: 7.5,  t2: 11.0, r: 10.0, weight_kg_m: 40.2 },
    HBeamSpec { name: "200x100x5.5x8",  h: 200.0, b: 100.0, t1: 5.5,  t2: 8.0,  r: 8.0,  weight_kg_m: 21.3 },
    HBeamSpec { name: "200x200x8x12",   h: 200.0, b: 200.0, t1: 8.0,  t2: 12.0, r: 13.0, weight_kg_m: 49.9 },
    HBeamSpec { name: "250x125x6x9",    h: 250.0, b: 125.0, t1: 6.0,  t2: 9.0,  r: 12.0, weight_kg_m: 29.6 },
    HBeamSpec { name: "250x250x9x14",   h: 250.0, b: 250.0, t1: 9.0,  t2: 14.0, r: 13.0, weight_kg_m: 72.4 },
    HBeamSpec { name: "300x150x6.5x9",  h: 300.0, b: 150.0, t1: 6.5,  t2: 9.0,  r: 13.0, weight_kg_m: 36.7 },
    HBeamSpec { name: "300x300x10x15",  h: 300.0, b: 300.0, t1: 10.0, t2: 15.0, r: 13.0, weight_kg_m: 94.0 },
    HBeamSpec { name: "350x175x7x11",   h: 350.0, b: 175.0, t1: 7.0,  t2: 11.0, r: 14.0, weight_kg_m: 49.6 },
    HBeamSpec { name: "350x350x12x19",  h: 350.0, b: 350.0, t1: 12.0, t2: 19.0, r: 13.0, weight_kg_m: 137.0 },
    HBeamSpec { name: "400x200x8x13",   h: 400.0, b: 200.0, t1: 8.0,  t2: 13.0, r: 16.0, weight_kg_m: 66.0 },
    HBeamSpec { name: "400x400x13x21",  h: 400.0, b: 400.0, t1: 13.0, t2: 21.0, r: 22.0, weight_kg_m: 172.0 },
    HBeamSpec { name: "450x200x9x14",   h: 450.0, b: 200.0, t1: 9.0,  t2: 14.0, r: 18.0, weight_kg_m: 76.0 },
    HBeamSpec { name: "500x200x10x16",  h: 500.0, b: 200.0, t1: 10.0, t2: 16.0, r: 20.0, weight_kg_m: 89.6 },
    HBeamSpec { name: "600x200x11x17",  h: 600.0, b: 200.0, t1: 11.0, t2: 17.0, r: 22.0, weight_kg_m: 106.0 },
];

pub const CHANNELS: &[ChannelSpec] = &[
    ChannelSpec { name: "75x40x5x7",      h: 75.0,  b: 40.0,  t1: 5.0,  t2: 7.0,  r1: 8.0,  r2: 4.0, weight_kg_m: 6.92 },
    ChannelSpec { name: "100x50x5x7.5",   h: 100.0, b: 50.0,  t1: 5.0,  t2: 7.5,  r1: 8.0,  r2: 4.0, weight_kg_m: 9.36 },
    ChannelSpec { name: "125x65x6x8",     h: 125.0, b: 65.0,  t1: 6.0,  t2: 8.0,  r1: 8.0,  r2: 4.0, weight_kg_m: 13.4 },
    ChannelSpec { name: "150x75x6.5x10",  h: 150.0, b: 75.0,  t1: 6.5,  t2: 10.0, r1: 10.0, r2: 5.0, weight_kg_m: 18.6 },
    ChannelSpec { name: "150x75x9x12.5",  h: 150.0, b: 75.0,  t1: 9.0,  t2: 12.5, r1: 15.0, r2: 7.5, weight_kg_m: 24.0 },
    ChannelSpec { name: "180x75x7x10.5",  h: 180.0, b: 75.0,  t1: 7.0,  t2: 10.5, r1: 11.0, r2: 5.5, weight_kg_m: 21.4 },
    ChannelSpec { name: "200x80x7.5x11",  h: 200.0, b: 80.0,  t1: 7.5,  t2: 11.0, r1: 12.0, r2: 6.0, weight_kg_m: 24.6 },
    ChannelSpec { name: "200x90x8x13.5",  h: 200.0, b: 90.0,  t1: 8.0,  t2: 13.5, r1: 14.0, r2: 7.0, weight_kg_m: 30.3 },
    ChannelSpec { name: "250x90x9x13",    h: 250.0, b: 90.0,  t1: 9.0,  t2: 13.0, r1: 14.0, r2: 7.0, weight_kg_m: 34.6 },
    ChannelSpec { name: "250x90x11x14.5", h: 250.0, b: 90.0,  t1: 11.0, t2: 14.5, r1: 17.0, r2: 8.5, weight_kg_m: 40.2 },
    ChannelSpec { name: "300x90x9x13",    h: 300.0, b: 90.0,  t1: 9.0,  t2: 13.0, r1: 14.0, r2: 7.0, weight_kg_m: 38.1 },
    ChannelSpec { name: "300x90x10x15.5", h: 300.0, b: 90.0,  t1: 10.0, t2: 15.5, r1: 19.0, r2: 9.5, weight_kg_m: 43.8 },
    ChannelSpec { name: "380x100x10.5x16",h: 380.0, b: 100.0, t1: 10.5, t2: 16.0, r1: 18.0, r2: 9.0, weight_kg_m: 54.5 },
];

pub fn find_hbeam(name: &str) -> Option<&'static HBeamSpec> {
    H_BEAMS.iter().find(|h| h.name == name)
}

pub fn find_channel(name: &str) -> Option<&'static ChannelSpec> {
    CHANNELS.iter().find(|c| c.name == name)
}


/// 표준 밸브 면간거리 (Face-to-Face, ASME B16.10 / KS B 2350 기준, mm)
#[derive(Debug, Clone, Copy)]
pub struct ValveSpec {
    pub dn: u16,
    pub l_gate: f64,
    pub l_ball: f64,
    pub l_globe: f64,
    pub l_check: f64,
    pub l_butterfly: f64,
}

pub const VALVES: &[ValveSpec] = &[
    ValveSpec { dn: 15,  l_gate: 108.0, l_ball: 108.0, l_globe: 108.0, l_check: 108.0, l_butterfly: 33.0 },
    ValveSpec { dn: 20,  l_gate: 117.0, l_ball: 117.0, l_globe: 117.0, l_check: 117.0, l_butterfly: 33.0 },
    ValveSpec { dn: 25,  l_gate: 127.0, l_ball: 127.0, l_globe: 127.0, l_check: 127.0, l_butterfly: 33.0 },
    ValveSpec { dn: 32,  l_gate: 140.0, l_ball: 140.0, l_globe: 140.0, l_check: 140.0, l_butterfly: 33.0 },
    ValveSpec { dn: 40,  l_gate: 165.0, l_ball: 165.0, l_globe: 165.0, l_check: 165.0, l_butterfly: 33.0 },
    ValveSpec { dn: 50,  l_gate: 178.0, l_ball: 178.0, l_globe: 203.0, l_check: 203.0, l_butterfly: 43.0 },
    ValveSpec { dn: 65,  l_gate: 190.0, l_ball: 190.0, l_globe: 216.0, l_check: 216.0, l_butterfly: 46.0 },
    ValveSpec { dn: 80,  l_gate: 203.0, l_ball: 203.0, l_globe: 241.0, l_check: 241.0, l_butterfly: 46.0 },
    ValveSpec { dn: 90,  l_gate: 216.0, l_ball: 216.0, l_globe: 267.0, l_check: 267.0, l_butterfly: 49.0 },
    ValveSpec { dn: 100, l_gate: 229.0, l_ball: 229.0, l_globe: 292.0, l_check: 292.0, l_butterfly: 52.0 },
    ValveSpec { dn: 125, l_gate: 254.0, l_ball: 254.0, l_globe: 330.0, l_check: 330.0, l_butterfly: 56.0 },
    ValveSpec { dn: 150, l_gate: 267.0, l_ball: 267.0, l_globe: 356.0, l_check: 356.0, l_butterfly: 56.0 },
    ValveSpec { dn: 200, l_gate: 292.0, l_ball: 292.0, l_globe: 495.0, l_check: 495.0, l_butterfly: 60.0 },
    ValveSpec { dn: 250, l_gate: 330.0, l_ball: 330.0, l_globe: 622.0, l_check: 622.0, l_butterfly: 68.0 },
    ValveSpec { dn: 300, l_gate: 356.0, l_ball: 356.0, l_globe: 698.0, l_check: 698.0, l_butterfly: 78.0 },
    ValveSpec { dn: 350, l_gate: 381.0, l_ball: 381.0, l_globe: 787.0, l_check: 787.0, l_butterfly: 78.0 },
    ValveSpec { dn: 400, l_gate: 406.0, l_ball: 406.0, l_globe: 914.0, l_check: 864.0, l_butterfly: 102.0 },
    ValveSpec { dn: 450, l_gate: 432.0, l_ball: 432.0, l_globe: 978.0, l_check: 978.0, l_butterfly: 114.0 },
    ValveSpec { dn: 500, l_gate: 457.0, l_ball: 457.0, l_globe: 978.0, l_check: 978.0, l_butterfly: 127.0 },
    ValveSpec { dn: 600, l_gate: 508.0, l_ball: 508.0, l_globe: 1295.0, l_check: 1295.0, l_butterfly: 154.0 },
];

pub fn find_valve(dn: u16) -> Option<&'static ValveSpec> {
    VALVES.iter().find(|v| v.dn == dn)
}

pub fn find_pipe_default(std: Standard, dn: u16) -> Option<&'static PipeSpec> {
    find_pipe(std, dn, if std == Standard::Ks { "SPP" } else { "40" })
        .or_else(|| PIPES.iter().find(|p| p.std == std && p.dn == dn))
}

/// 선택한 기존 파이프의 외경(OD) 또는 내경(ID)에서 가장 근접한 표준 호칭경(DN)을 자동 감지합니다.
/// 1순위: 현재 규격(`std`)의 외경(OD) 일치 → 2순위: 타 규격의 외경(OD) 일치 → 3순위: 내경(ID) 일치
pub fn detect_dn_from_diameter(std: Standard, diam_mm: f64) -> Option<(u16, &'static str)> {
    if !diam_mm.is_finite() || diam_mm < 6.0 || diam_mm > 1500.0 {
        return None;
    }
    let tol_od = (diam_mm * 0.025).max(1.2);
    let tol_id = (diam_mm * 0.030).max(1.5);

    // 1) 지정 규격의 OD 매칭
    let mut best_same_od: Option<(f64, u16)> = None;
    for p in PIPES.iter().filter(|p| p.std == std) {
        let diff = (p.od - diam_mm).abs();
        if diff <= tol_od && best_same_od.map(|(d, _)| diff < d).unwrap_or(true) {
            best_same_od = Some((diff, p.dn));
        }
    }
    if let Some((_, dn)) = best_same_od {
        return Some((dn, "OD"));
    }

    // 2) 전체 규격 OD 매칭 (KS↔ASME 외경 미세차 허용)
    let mut best_any_od: Option<(f64, u16)> = None;
    for p in PIPES {
        let diff = (p.od - diam_mm).abs();
        if diff <= tol_od && best_any_od.map(|(d, _)| diff < d).unwrap_or(true) {
            best_any_od = Some((diff, p.dn));
        }
    }
    if let Some((_, dn)) = best_any_od {
        return Some((dn, "OD"));
    }

    // 3) 파이프 내경(ID) 매칭 (내경 원형 모서리나 내벽 클릭 시)
    let mut best_id: Option<(f64, u16)> = None;
    for p in PIPES.iter().filter(|p| p.std == std) {
        let diff = (p.id() - diam_mm).abs();
        if diff <= tol_id && best_id.map(|(d, _)| diff < d).unwrap_or(true) {
            best_id = Some((diff, p.dn));
        }
    }
    best_id.map(|(_, dn)| (dn, "ID"))
}

impl FlangeSpec {
    /// 볼트홀 직경과 볼트 수량으로 도면 BOM용 표준 볼트 사양 문자열(예: `"M16 x 4"`)을 산출합니다.
    pub fn bolt_spec_label(&self) -> String {
        let d = self.bolt_hole_d;
        let bolt_size = if d <= 13.5 {
            "M10"
        } else if d <= 16.5 {
            "M12"
        } else if d <= 20.5 {
            "M16"
        } else if d <= 24.0 {
            "M20"
        } else if d <= 26.5 {
            "M22"
        } else if d <= 29.5 {
            "M24"
        } else if d <= 32.5 {
            "M27"
        } else if d <= 35.5 {
            "M30"
        } else if d <= 39.0 {
            "M33"
        } else if d <= 42.5 {
            "M36"
        } else {
            "M42+"
        };
        format!("{bolt_size} x {}", self.bolt_qty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_record_counts() {
        assert_eq!(PIPES.len(), 352);
        assert_eq!(FLANGES.len(), 178);
        assert_eq!(ANGLES.len(), 17);
        assert_eq!(IPES.len(), 12);
        assert_eq!(SQ_TUBES.len(), 13);
    }

    #[test]
    fn verify_lookups() {
        let ks_pipe = find_pipe(Standard::Ks, 50, "SPP").unwrap();
        assert_eq!(ks_pipe.od, 60.5);
        let asme_flange = find_flange(Standard::Asme, "CL1500", 80).unwrap();
        assert!(asme_flange.y_so.is_none());
        let ks_flange = find_flange(Standard::Ks, "20K", 100).unwrap();
        assert_eq!(ks_flange.od, 225.0);
        assert_eq!(ks_flange.bolt_spec_label(), "M20 x 8");
    }

    #[test]
    fn detect_dn_from_pipe_diameters() {
        assert_eq!(detect_dn_from_diameter(Standard::Ks, 60.5), Some((50, "OD")));
        assert_eq!(detect_dn_from_diameter(Standard::Ks, 114.3), Some((100, "OD")));
        assert_eq!(detect_dn_from_diameter(Standard::Ks, 52.9), Some((50, "ID")));
        assert_eq!(detect_dn_from_diameter(Standard::Asme, 88.9), Some((80, "OD")));
    }

    #[test]
    fn tee_branch_m_matches_ks_asme_equal_and_reducing() {
        // Equal Tee DN50: M == C == 64mm
        assert_eq!(tee_branch_m(50, 50, 60.5), 64.0);
        // Reducing Tee DN50xDN40: ~60-61mm, always <= C and > OD/2 + 16
        let m_50_40 = tee_branch_m(50, 40, 60.5);
        assert!((58.0..=64.0).contains(&m_50_40));
        // Reducing Tee DN100xDN50: ~88-89mm
        let m_100_50 = tee_branch_m(100, 50, 114.3);
        assert!((84.0..=92.0).contains(&m_100_50));
    }

    #[test]
    fn hydraulics_and_support_span_are_accurate() {
        assert_eq!(asme_b31_1_support_span_m(50), 3.0);
        assert_eq!(asme_b31_1_support_span_m(100), 4.3);
        // DN50 KS SPP (ID=52.9mm), Q=15 m3/h CW -> v ≈ 1.896 m/s (within 2.5 m/s)
        let h_ok = calc_pipe_hydraulics(52.9, 15.0, FluidService::Cw);
        assert!((h_ok.velocity_m_s - 1.896).abs() < 0.02);
        assert!(!h_ok.over_velocity);
        assert!((h_ok.fluid_mass_kg_per_m - 2.198).abs() < 0.05);
        // Q=25 m3/h CW -> v ≈ 3.16 m/s (exceeds 2.5 m/s)
        let h_hi = calc_pipe_hydraulics(52.9, 25.0, FluidService::Cw);
        assert!(h_hi.over_velocity);
    }
}
