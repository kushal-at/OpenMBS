//! Complete MBS-aligned PEB engineering, detailing, QA, costing, drafting, and IFC pipeline.
//! All physical quantities persist in canonical SI while supporting dual SI/US Imperial views.

use crate::{PEB_ENGINE, Project, Rates, Result, storage::atomic_write};
use openmbs_codes::{
    AiscDemand, AiscMemberResult, AiscSectionInput, ColdFormedCheckResult, GeneratedCombination,
    GeneratedLoadCase, SiteHazardProfile, aisc_cb_from_moments, aisc360_check_section,
    aisi_s100_check_secondary, generate_asce7_loads,
};
use openmbs_detailing::{DetailModel, PartCategory, build_detail_model};
use openmbs_drawings::{
    DrawingControl, anchor_plan_dxf, anchor_plan_svg, erection_plan_dxf, erection_plan_svg,
    export_dstv_nc1, export_gltf, export_ifc4, export_obj, export_pdf_report, export_stl,
    export_xlsx_workbook, piece_fabrication_dxf, shop_assembly_svg, shop_sheet_marks,
};
use openmbs_geometry::{BuildingSpec, EndwallType, WallOpening, WallSide};
use openmbs_inventory::{
    AnchorSupplyScope, BuiltUpSectionSpec, CompanyDatabase, DbCheckIssue, DbSeverity,
    resolve_cost_rates,
};
use openmbs_solver::{
    FrameElement, Node, SectionStiffness, Solution, element_station_forces, solve_with_options,
    solver_backend_info,
};
use openmbs_units::UnitSystem;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CustomerInfo {
    pub company_name: String,
    pub contact_person: String,
    pub email: String,
    pub phone: String,
    pub billing_address: String,
    pub delivery_address: String,
}

impl Default for CustomerInfo {
    fn default() -> Self {
        Self {
            company_name: "Apex Logistics Corp".into(),
            contact_person: "John Doe".into(),
            email: "jdoe@apexlogistics.com".into(),
            phone: "+1 (555) 234-5678".into(),
            billing_address: "100 Industrial Parkway, Chicago, IL 60601".into(),
            delivery_address: "Site Lot 4B, Interstate Logistics Park, Joliet, IL".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingEntry {
    pub id: String,
    pub name: String,
    pub position_m: [f64; 3],
    pub rotation_deg: f64,
    pub building: BuildingSpec,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ProjectLifecycleStage {
    Inquiry,
    #[default]
    BuildingConfiguration,
    EngineeringReview,
    Detailing,
    EstimationQuotation,
    OrderApproved,
    Manufacturing,
    ShippingDispatch,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QuotationVersion {
    pub version_id: String,
    pub description: String,
    pub total_cost_cents: u64,
    pub selling_price_cents: u64,
    pub margin_pct: f64,
    pub steel_weight_kg: f64,
    pub approved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ManufacturingStage {
    MaterialAllocation,
    CNCPlateBurning,
    FittingAssembly,
    #[default]
    SubmergedArcWelding,
    DrillingPunching,
    BlastAndPaint,
    FinalInspection,
    Packaged,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManufacturingWorkOrder {
    pub order_id: String,
    pub building_id: String,
    pub batch_id: String,
    pub current_stage: ManufacturingStage,
    pub total_pieces: usize,
    pub completed_pieces: usize,
    pub target_date: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DispatchStatus {
    StagedInYard,
    #[default]
    LoadedOnTrailer,
    DispatchedInTransit,
    DeliveredToSite,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShipmentPhase {
    pub shipment_id: String,
    pub trailer_number: usize,
    pub max_payload_kg: f64,
    pub assigned_weight_kg: f64,
    pub piece_count: usize,
    pub dispatch_status: DispatchStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UserRole {
    Administrator,
    ProjectManager,
    SalesEstimator,
    #[default]
    BuildingDesigner,
    StructuralPE,
    SteelDetailer,
    ShopSupervisor,
    QualityInspector,
    ExecutiveViewer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineeringProject {
    pub schema_version: u32,
    pub name: String,
    pub customer: String,
    pub site: String,
    pub input_source: String,
    pub unit_system: UnitSystem,
    pub building: BuildingSpec,
    pub hazard: SiteHazardProfile,
    pub database: CompanyDatabase,
    pub column_section_id: String,
    pub rafter_section_id: String,
    pub purlin_profile_id: String,
    pub finish_code: String,
    pub anchor_scope: AnchorSupplyScope,
    pub second_order_pdelta: bool,
    #[serde(default)]
    pub direct_analysis: bool,
    pub drawing_control: DrawingControl,
    pub base_rates: Rates,
    pub engineer_approved_by: Option<String>,
    #[serde(default)]
    pub customer_info: CustomerInfo,
    #[serde(default)]
    pub lifecycle_stage: ProjectLifecycleStage,
    #[serde(default)]
    pub buildings: Vec<BuildingEntry>,
    #[serde(default)]
    pub active_building_index: usize,
    #[serde(default)]
    pub quotations: Vec<QuotationVersion>,
    #[serde(default)]
    pub work_orders: Vec<ManufacturingWorkOrder>,
    #[serde(default)]
    pub shipments: Vec<ShipmentPhase>,
    #[serde(default)]
    pub user_role: UserRole,
}

impl Default for EngineeringProject {
    fn default() -> Self {
        let db = CompanyDatabase::default();
        Self {
            schema_version: 2,
            name: "OpenMBS Demonstration PEB Warehouse".into(),
            customer: "Example Client Corp".into(),
            site: "Standard Exposure C Site".into(),
            input_source: "ASCE 7-22 / AISC 360-16 illustrative project inputs".into(),
            unit_system: UnitSystem::ImperialUS,
            building: BuildingSpec::default(),
            hazard: SiteHazardProfile::default(),
            column_section_id: db.built_up_sections[2].id.clone(),
            rafter_section_id: db.built_up_sections[2].id.clone(),
            purlin_profile_id: db.cold_formed_profiles[1].id.clone(),
            finish_code: db.finishes[0].code.clone(),
            database: db,
            anchor_scope: AnchorSupplyScope::ByManufacturer,
            second_order_pdelta: true,
            direct_analysis: true,
            drawing_control: DrawingControl {
                unit_system: UnitSystem::ImperialUS,
                ..DrawingControl::default()
            },
            base_rates: Rates {
                currency: "USD".into(),
                source: "Illustrative manufacturer base rates (cents)".into(),
                steel_minor_per_kg: 165,
                panel_minor_per_m2: 1250,
                fabrication_minor_per_kg: 80,
                finish_minor_per_kg: 25,
                markup_basis_points: 1500,
            },
            engineer_approved_by: None,
            customer_info: CustomerInfo::default(),
            lifecycle_stage: ProjectLifecycleStage::BuildingConfiguration,
            buildings: vec![
                BuildingEntry {
                    id: "BLD-001".into(),
                    name: "Main Production Plant".into(),
                    position_m: [0.0, 0.0, 0.0],
                    rotation_deg: 0.0,
                    building: BuildingSpec::default(),
                },
                BuildingEntry {
                    id: "BLD-002".into(),
                    name: "Storage Warehouse".into(),
                    position_m: [40.0, 0.0, 0.0],
                    rotation_deg: 0.0,
                    building: BuildingSpec {
                        width_m: 18.0,
                        bay_lengths_m: vec![6.0; 4],
                        braced_bays: vec![0, 3],
                        left_eave_m: 5.0,
                        right_eave_m: 5.0,
                        ridge_x_m: 9.0,
                        ridge_height_m: 5.9,
                        ..BuildingSpec::default()
                    },
                },
            ],
            active_building_index: 0,
            quotations: vec![
                QuotationVersion {
                    version_id: "V1".into(),
                    description: "Standard Spec (26 Ga Roof, Primer Finish)".into(),
                    total_cost_cents: 18_500_000,
                    selling_price_cents: 22_200_000,
                    margin_pct: 20.0,
                    steel_weight_kg: 78_500.0,
                    approved: true,
                },
                QuotationVersion {
                    version_id: "V2".into(),
                    description: "Architectural (24 Ga Standing Seam Roof)".into(),
                    total_cost_cents: 20_400_000,
                    selling_price_cents: 24_880_000,
                    margin_pct: 22.0,
                    steel_weight_kg: 81_200.0,
                    approved: false,
                },
                QuotationVersion {
                    version_id: "V3".into(),
                    description: "High-R Thermal Cavity Insulation (R-30)".into(),
                    total_cost_cents: 22_600_000,
                    selling_price_cents: 27_572_000,
                    margin_pct: 22.0,
                    steel_weight_kg: 82_400.0,
                    approved: false,
                },
            ],
            work_orders: vec![
                ManufacturingWorkOrder {
                    order_id: "WO-2026-001".into(),
                    building_id: "BLD-001".into(),
                    batch_id: "BATCH-COL-01".into(),
                    current_stage: ManufacturingStage::SubmergedArcWelding,
                    total_pieces: 14,
                    completed_pieces: 8,
                    target_date: "2026-11-28".into(),
                },
                ManufacturingWorkOrder {
                    order_id: "WO-2026-002".into(),
                    building_id: "BLD-001".into(),
                    batch_id: "BATCH-RAF-01".into(),
                    current_stage: ManufacturingStage::CNCPlateBurning,
                    total_pieces: 28,
                    completed_pieces: 12,
                    target_date: "2026-12-05".into(),
                },
            ],
            shipments: vec![
                ShipmentPhase {
                    shipment_id: "TRUCK-01".into(),
                    trailer_number: 1,
                    max_payload_kg: 20_411.0,
                    assigned_weight_kg: 18_650.0,
                    piece_count: 24,
                    dispatch_status: DispatchStatus::LoadedOnTrailer,
                },
                ShipmentPhase {
                    shipment_id: "TRUCK-02".into(),
                    trailer_number: 2,
                    max_payload_kg: 20_411.0,
                    assigned_weight_kg: 19_200.0,
                    piece_count: 56,
                    dispatch_status: DispatchStatus::StagedInYard,
                },
            ],
            user_role: UserRole::BuildingDesigner,
        }
    }
}

impl EngineeringProject {
    /// Upgrades a v1 preliminary project into a full v2 `EngineeringProject`.
    pub fn from_v1(v1: &Project) -> Self {
        let mut p = Self {
            name: v1.name.clone(),
            customer: v1.customer.clone(),
            site: v1.site.clone(),
            input_source: v1.input_source.clone(),
            unit_system: UnitSystem::MetricSI,
            base_rates: v1.rates.clone(),
            ..Self::default()
        };
        let b = &v1.building;
        let bay_len = b.bay_m();
        p.building = BuildingSpec {
            width_m: b.width_m,
            bay_lengths_m: vec![bay_len; b.bays],
            left_eave_m: b.eave_m,
            right_eave_m: b.eave_m,
            ridge_x_m: b.width_m / 2.0,
            ridge_height_m: b.ridge_m(),
            fixed_bases: b.fixed_bases,
            endwall_type: EndwallType::ExpandableRigidFrame,
            endwall_post_bays: 3,
            purlin_spacing_m: b.purlin_spacing_m,
            girt_spacing_m: b.girt_spacing_m,
            flange_brace_spacing_m: 3.0,
            braced_bays: if b.bays > 1 {
                vec![0, b.bays - 1]
            } else {
                vec![0]
            },
            secondary_kg_per_m: b.secondary_kg_per_m,
            panel_kg_per_m2: b.panel_kg_per_m2,
            purlin_lap_m: 0.30,
            openings: b
                .openings
                .iter()
                .map(|o| WallOpening {
                    id: o.id.clone(),
                    wall: if o.wall == "right" {
                        WallSide::RightSidewall
                    } else {
                        WallSide::LeftSidewall
                    },
                    offset_m: o.offset_m,
                    sill_m: o.sill_m,
                    width_m: o.width_m,
                    height_m: o.height_m,
                    shop_framed: true,
                })
                .collect(),
            ..BuildingSpec::default()
        };
        p.drawing_control.unit_system = UnitSystem::MetricSI;
        p
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StationCheck {
    pub member: String,
    pub governing_xi: f64,
    pub axial_n: f64,
    pub shear_n: f64,
    pub moment_nm: f64,
    pub aisc: AiscMemberResult,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameAnalysisResult {
    pub combination: String,
    pub clause: String,
    pub is_serviceability: bool,
    pub tributary_m: f64,
    pub frame_label: String,
    pub solution: Solution,
    pub member_checks: Vec<StationCheck>,
    pub max_drift_x_m: f64,
    pub max_vertical_m: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TracedCostLine {
    pub description: String,
    pub quantity: f64,
    pub unit: String,
    pub rate_minor: u64,
    pub total_minor: u64,
    pub rule_trace: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BomSummaryLine {
    pub mark: String,
    pub category: String,
    pub description: String,
    pub finish_code: String,
    pub count: usize,
    pub length_each_m: f64,
    pub total_mass_kg: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngineeringRun {
    #[serde(default)]
    output_sha256: String,
    pub engine: String,
    pub revision: String,
    pub load_cases: Vec<GeneratedLoadCase>,
    pub combinations: Vec<GeneratedCombination>,
    pub frames: Vec<FrameAnalysisResult>,
    pub purlin_check: ColdFormedCheckResult,
    pub detail: DetailModel,
    pub db_issues: Vec<DbCheckIssue>,
    pub bom: Vec<BomSummaryLine>,
    pub costs: Vec<TracedCostLine>,
    pub subtotal_minor: u64,
    pub markup_minor: u64,
    pub total_minor: u64,
    pub max_aisc_ratio: f64,
    pub max_drift_ratio: f64,
    pub max_connection_ratio: f64,
    pub qa_findings: Vec<String>,
    pub release_gates_passed: bool,
}

pub fn fingerprint_peb(p: &EngineeringProject) -> Result<String> {
    p.building.validate()?;
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(p).map_err(|e| e.to_string())?)
    ))
}

impl EngineeringRun {
    fn output_digest(&self) -> Result<String> {
        let mut value = serde_json::to_value(self).map_err(|e| e.to_string())?;
        value
            .as_object_mut()
            .ok_or("Invalid run payload")?
            .remove("output_sha256");
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&value).map_err(|e| e.to_string())?)
        ))
    }

    /// Detect accidental edits to cached output. This is not an authenticated signature.
    pub fn validate_integrity(&self) -> Result<()> {
        if self.output_sha256.is_empty() || self.output_sha256 != self.output_digest()? {
            return Err("Engineering output integrity mismatch; regenerate analysis".into());
        }
        Ok(())
    }
    pub fn is_current(&self, p: &EngineeringProject) -> bool {
        self.engine == PEB_ENGINE && fingerprint_peb(p).is_ok_and(|h| h == self.revision)
    }

    pub fn steel_mass_kg(&self) -> f64 {
        self.detail.parts.iter().map(|p| p.mass_kg).sum()
    }
}

fn find_section<'a>(
    db: &'a CompanyDatabase,
    id: &str,
    role: &str,
) -> Result<&'a BuiltUpSectionSpec> {
    db.built_up_sections
        .iter()
        .find(|s| s.id == id)
        .ok_or_else(|| format!("Selected {role} section '{id}' not found in database"))
}

#[allow(clippy::too_many_arguments)]
fn make_frame_elements(
    b: &BuildingSpec,
    col_sec: &BuiltUpSectionSpec,
    raf_sec: &BuiltUpSectionSpec,
    db: &CompanyDatabase,
    left_roof_kpa: f64,
    right_roof_kpa: f64,
    left_wall_kpa: f64,
    right_wall_kpa: f64,
    tributary_m: f64,
    include_self_weight: bool,
    gravity_factor: f64,
    stiffness_scale: f64,
) -> (Vec<Node>, Vec<FrameElement>) {
    let mat_col = db
        .materials
        .iter()
        .find(|m| m.id == col_sec.material_id)
        .cloned()
        .unwrap_or_default();
    let mat_raf = db
        .materials
        .iter()
        .find(|m| m.id == raf_sec.material_id)
        .cloned()
        .unwrap_or_default();

    let pts = b.frame_points_xz();
    let mut nodes = Vec::with_capacity(33);
    let mut elements = Vec::with_capacity(32);

    // 4 macro members: 0=Left Column, 1=Left Rafter, 2=Right Rafter, 3=Right Column.
    // Right Column runs top->bottom in pts[3..=4], so depth tapers from eave(pts[3]) -> base(pts[4]).
    for member in 0..4 {
        let (sec, e_pa, density, flip_taper) = match member {
            0 => (
                col_sec,
                mat_col.e_pa * stiffness_scale,
                mat_col.density_kg_m3,
                false,
            ), // base -> eave
            1 => (
                raf_sec,
                mat_raf.e_pa * stiffness_scale,
                mat_raf.density_kg_m3,
                true,
            ), // eave(deep) -> ridge(shallow)
            2 => (
                raf_sec,
                mat_raf.e_pa * stiffness_scale,
                mat_raf.density_kg_m3,
                false,
            ), // ridge(shallow) -> eave(deep)
            _ => (
                col_sec,
                mat_col.e_pa * stiffness_scale,
                mat_col.density_kg_m3,
                true,
            ), // eave(deep) -> base(shallow)
        };
        let (d_start, d_end) = if flip_taper {
            (sec.depth_end_m, sec.depth_start_m)
        } else {
            (sec.depth_start_m, sec.depth_end_m)
        };

        let dx_tot = pts[member + 1][0] - pts[member][0];
        let dy_tot = pts[member + 1][1] - pts[member][1];
        let len_tot = dx_tot.hypot(dy_tot);

        for j in 0..8 {
            let t0 = j as f64 / 8.0;
            let t1 = (j + 1) as f64 / 8.0;
            nodes.push(Node {
                x: pts[member][0] * (1.0 - t0) + pts[member + 1][0] * t0,
                y: pts[member][1] * (1.0 - t0) + pts[member + 1][1] * t0,
                restrained: if member == 0 && j == 0 {
                    [true, true, b.fixed_bases]
                } else {
                    [false; 3]
                },
            });

            let da = d_start * (1.0 - t0) + d_end * t0;
            let db_m = d_start * (1.0 - t1) + d_end * t1;
            let mid_xi = 0.5 * (t0 + t1);
            let self_wt_npm = if include_self_weight {
                gravity_factor * sec.area_at(mid_xi) * density * 9.80665
            } else {
                0.0
            };

            let qx = match member {
                0 => left_wall_kpa * 1000.0 * tributary_m,
                3 => right_wall_kpa * 1000.0 * tributary_m,
                _ => 0.0,
            };
            let qy = match member {
                1 => -left_roof_kpa * 1000.0 * tributary_m * (dx_tot.abs() / len_tot) - self_wt_npm,
                2 => {
                    -right_roof_kpa * 1000.0 * tributary_m * (dx_tot.abs() / len_tot) - self_wt_npm
                }
                _ => -self_wt_npm,
            };

            elements.push(FrameElement {
                a: member * 8 + j,
                b: member * 8 + j + 1,
                section: SectionStiffness::TaperedI {
                    e: e_pa,
                    depth_a: da,
                    depth_b: db_m,
                    flange_width_a: sec.flange_width_m,
                    flange_width_b: sec.flange_width_m,
                    flange_t_a: sec.flange_thickness_m,
                    flange_t_b: sec.flange_thickness_m,
                    web_t_a: sec.web_thickness_m,
                    web_t_b: sec.web_thickness_m,
                },
                qx,
                qy,
                release_a_mz: false,
                release_b_mz: false,
            });
        }
    }
    nodes.push(Node {
        x: b.width_m,
        y: 0.0,
        restrained: [true, true, b.fixed_bases],
    });
    (nodes, elements)
}

/// Evaluates bending moment M(s) along one of the 4 macro members (each split into 8 sub-elements)
/// and computes AISC 360-16 Eq. F1-1 `Cb` over the flange-brace unbraced segment containing `s_station`.
fn discrete_segment_cb(
    nodes: &[Node],
    elements: &[FrameElement],
    end_forces: &[[f64; 6]],
    member: usize,
    member_len: f64,
    fb_spacing: f64,
    s_station: f64,
) -> f64 {
    if member_len <= 1e-6 {
        return 1.0;
    }
    let fb = fb_spacing.max(0.20).min(member_len);
    let seg_idx = (s_station / fb).floor().max(0.0);
    let s0 = (seg_idx * fb).min(member_len);
    let s1 = ((seg_idx + 1.0) * fb).min(member_len);
    let (seg_start, seg_end) = if s1 - s0 < 0.05 && s0 > 0.05 {
        ((s0 - fb).max(0.0), member_len)
    } else {
        (s0, s1)
    };
    if seg_end - seg_start <= 1e-6 {
        return 1.0;
    }

    let sub_len = member_len / 8.0;
    let moment_at = |s: f64| -> f64 {
        let s_clamped = s.clamp(0.0, member_len);
        let sub = ((s_clamped / sub_len).floor() as usize).min(7);
        let elem_idx = member * 8 + sub;
        let elem = &elements[elem_idx];
        let dx = nodes[elem.b].x - nodes[elem.a].x;
        let dy = nodes[elem.b].y - nodes[elem.a].y;
        let l = dx.hypot(dy).max(1e-9);
        let qy = -(dy / l) * elem.qx + (dx / l) * elem.qy;
        let x_local = (s_clamped - sub as f64 * sub_len).clamp(0.0, l);
        let ef = &end_forces[elem_idx];
        -ef[2] + ef[1] * x_local + 0.5 * qy * x_local * x_local
    };

    let span = seg_end - seg_start;
    let ma = moment_at(seg_start + 0.25 * span);
    let mb = moment_at(seg_start + 0.50 * span);
    let mc = moment_at(seg_start + 0.75 * span);
    let mut m_max = 0.0_f64;
    for k in 0..=8 {
        let s = seg_start + (k as f64 / 8.0) * span;
        m_max = m_max.max(moment_at(s).abs());
    }
    aisc_cb_from_moments(m_max, ma, mb, mc)
}

pub fn process_peb(p: &EngineeringProject) -> Result<EngineeringRun> {
    p.validate_document()?;
    if p.schema_version != 2 {
        return Err("Unsupported EngineeringProject schema version (expected 2)".into());
    }
    p.building.validate()?;
    let col_sec = find_section(&p.database, &p.column_section_id, "column")?;
    let raf_sec = find_section(&p.database, &p.rafter_section_id, "rafter")?;
    let purlin_prof = p
        .database
        .cold_formed_profiles
        .iter()
        .find(|cp| cp.id == p.purlin_profile_id)
        .ok_or_else(|| format!("Selected purlin profile '{}' missing", p.purlin_profile_id))?;

    let db_issues = openmbs_inventory::dbcheck(&p.database, p.unit_system, p.anchor_scope);
    if db_issues.iter().any(|i| i.severity == DbSeverity::Error) {
        let msgs: Vec<String> = db_issues
            .iter()
            .filter(|i| i.severity == DbSeverity::Error)
            .map(|i| format!("{}: {} ({})", i.rule_id, i.record_id, i.actual))
            .collect();
        return Err(format!("DBCHECK failed with errors: {}", msgs.join("; ")));
    }

    let (load_cases, combinations) = generate_asce7_loads(&p.building, &p.hazard);
    let case_map: HashMap<&str, &GeneratedLoadCase> =
        load_cases.iter().map(|c| (c.id.as_str(), c)).collect();

    // Preserve location-specific results, including unequal end tributaries.
    // A governing-width envelope cannot stand in for every frame's reactions.
    let n_frames = p.building.bay_lengths_m.len() + 1;
    let trib_targets: Vec<(String, f64)> = (0..n_frames)
        .map(|idx| (format!("FL-{}", idx + 1), p.building.tributary_width_m(idx)))
        .collect();

    let col_mat = p
        .database
        .materials
        .iter()
        .find(|m| m.id == col_sec.material_id)
        .cloned()
        .unwrap_or_default();
    let raf_mat = p
        .database
        .materials
        .iter()
        .find(|m| m.id == raf_sec.material_id)
        .cloned()
        .unwrap_or_default();

    let mut frame_results = Vec::new();
    let mut max_aisc_ratio: f64 = 0.0;
    let mut max_drift_ratio: f64 = 0.0;
    let mut max_knee_moment_nm: f64 = 0.0;
    let mut max_ridge_moment_nm: f64 = 0.0;
    let mut max_base_comp_n: f64 = 0.0;
    let mut max_base_uplift_n: f64 = 0.0;
    let mut max_shear_n: f64 = 0.0;
    let mut max_base_moment_nm: f64 = 0.0;

    for (frame_label, trib) in &trib_targets {
        for combo in &combinations {
            let mut l_roof = 0.0;
            let mut r_roof = 0.0;
            let mut l_wall = 0.0;
            let mut r_wall = 0.0;
            let mut dead_factor = 0.0;
            let mut seis_g = 0.0;

            for (cid, factor) in &combo.factors {
                if let Some(lc) = case_map.get(cid.as_str()) {
                    l_roof += lc.left_roof_down_kpa * factor;
                    r_roof += lc.right_roof_down_kpa * factor;
                    l_wall += lc.left_wall_right_kpa * factor;
                    r_wall += lc.right_wall_right_kpa * factor;
                    seis_g += lc.seismic_horizontal_g * factor;
                    if lc.family == "D" {
                        dead_factor += factor;
                    }
                }
            }

            let stiffness_scale = if p.direct_analysis && !combo.is_serviceability {
                0.80
            } else {
                1.0
            };

            let (nodes, elements) = make_frame_elements(
                &p.building,
                col_sec,
                raf_sec,
                &p.database,
                l_roof,
                r_roof,
                l_wall,
                r_wall,
                *trib,
                p.hazard.auto_frame_self_weight,
                dead_factor,
                stiffness_scale,
            );
            let mut nodal_loads = vec![[0.0; 3]; nodes.len()];
            if !p.building.cranes.is_empty() && dead_factor > 0.0 {
                for cr in &p.building.cranes {
                    let (p_vert_kn, p_lat_kn, m_knm) =
                        openmbs_codes::crane_wheel_and_bracket_loads(cr, 0.25);
                    let f_cr = dead_factor * 1000.0;
                    let left_idx = ((cr.runway_height_m / p.building.left_eave_m * 8.0).round()
                        as usize)
                        .clamp(1, 7);
                    nodal_loads[left_idx][0] += p_lat_kn * f_cr;
                    nodal_loads[left_idx][1] -= p_vert_kn * f_cr;
                    nodal_loads[left_idx][2] += m_knm * f_cr;

                    let right_idx = 24
                        + (((p.building.right_eave_m - cr.runway_height_m)
                            / p.building.right_eave_m
                            * 8.0)
                            .round() as usize)
                            .clamp(1, 7);
                    nodal_loads[right_idx][0] += p_lat_kn * f_cr;
                    nodal_loads[right_idx][1] -= p_vert_kn * f_cr;
                    nodal_loads[right_idx][2] -= m_knm * f_cr;
                }
            }

            // Active ASCE 7-22 seismic horizontal inertial forces (from roof/frame dead weight)
            if seis_g.abs() > 1e-9 {
                let d_case = case_map["D"];
                let left_span = p.building.ridge_x_m;
                let right_span = p.building.width_m - p.building.ridge_x_m;
                let w_col_l = if p.hazard.auto_frame_self_weight {
                    p.building.left_eave_m * col_sec.mass_per_m(col_mat.density_kg_m3) * 9.80665
                } else {
                    0.0
                };
                let w_col_r = if p.hazard.auto_frame_self_weight {
                    p.building.right_eave_m * col_sec.mass_per_m(col_mat.density_kg_m3) * 9.80665
                } else {
                    0.0
                };
                let w_raf_l = d_case.left_roof_down_kpa * 1000.0 * (*trib) * left_span
                    + if p.hazard.auto_frame_self_weight {
                        p.building.left_rafter_length_m()
                            * raf_sec.mass_per_m(raf_mat.density_kg_m3)
                            * 9.80665
                    } else {
                        0.0
                    };
                let w_raf_r = d_case.right_roof_down_kpa * 1000.0 * (*trib) * right_span
                    + if p.hazard.auto_frame_self_weight {
                        p.building.right_rafter_length_m()
                            * raf_sec.mass_per_m(raf_mat.density_kg_m3)
                            * 9.80665
                    } else {
                        0.0
                    };
                nodal_loads[8][0] += seis_g * (0.5 * w_raf_l + 0.5 * w_col_l);
                nodal_loads[16][0] += seis_g * 0.5 * (w_raf_l + w_raf_r);
                nodal_loads[24][0] += seis_g * (0.5 * w_raf_r + 0.5 * w_col_r);
            }

            // AISC 360-16 Ch. C2.2 Direct Analysis notional lateral loads (Ni = 0.002 * Yi)
            if p.direct_analysis && !combo.is_serviceability {
                let left_span = p.building.ridge_x_m;
                let right_span = p.building.width_m - p.building.ridge_x_m;
                let self_l = if p.hazard.auto_frame_self_weight {
                    dead_factor
                        * (p.building.left_eave_m * col_sec.mass_per_m(col_mat.density_kg_m3)
                            + p.building.left_rafter_length_m()
                                * raf_sec.mass_per_m(raf_mat.density_kg_m3))
                        * 9.80665
                } else {
                    0.0
                };
                let self_r = if p.hazard.auto_frame_self_weight {
                    dead_factor
                        * (p.building.right_eave_m * col_sec.mass_per_m(col_mat.density_kg_m3)
                            + p.building.right_rafter_length_m()
                                * raf_sec.mass_per_m(raf_mat.density_kg_m3))
                        * 9.80665
                } else {
                    0.0
                };
                let y_left_n = (l_roof.max(0.0) * 1000.0 * (*trib) * left_span + self_l).max(0.0);
                let y_right_n = (r_roof.max(0.0) * 1000.0 * (*trib) * right_span + self_r).max(0.0);
                let lat_dir =
                    if l_wall * p.building.left_eave_m + r_wall * p.building.right_eave_m + seis_g
                        < -1e-6
                    {
                        -1.0
                    } else {
                        1.0
                    };
                nodal_loads[8][0] += lat_dir * 0.002 * y_left_n;
                nodal_loads[24][0] += lat_dir * 0.002 * y_right_n;
            }

            let sol = solve_with_options(
                &nodes,
                &elements,
                &nodal_loads,
                (p.second_order_pdelta || p.direct_analysis) && !combo.is_serviceability,
            )?;

            let mut checks = Vec::with_capacity(4);
            let eave_limit = p.building.left_eave_m.max(p.building.right_eave_m) / 200.0;
            let max_drift_x = sol
                .displacement
                .iter()
                .map(|d| d[0].abs())
                .fold(0.0, f64::max);
            let max_vert = sol
                .displacement
                .iter()
                .map(|d| d[1].abs())
                .fold(0.0, f64::max);

            if combo.is_serviceability {
                max_drift_ratio = max_drift_ratio.max(max_drift_x / eave_limit);
            }

            for member in 0..4 {
                let (sec, mat, name, member_len, flip_taper) = match member {
                    0 => (
                        col_sec,
                        &col_mat,
                        "Left Column",
                        p.building.left_eave_m,
                        false,
                    ),
                    1 => (
                        raf_sec,
                        &raf_mat,
                        "Left Rafter",
                        p.building.left_rafter_length_m(),
                        true,
                    ),
                    2 => (
                        raf_sec,
                        &raf_mat,
                        "Right Rafter",
                        p.building.right_rafter_length_m(),
                        false,
                    ),
                    _ => (
                        col_sec,
                        &col_mat,
                        "Right Column",
                        p.building.right_eave_m,
                        true,
                    ),
                };
                let (d0, d1) = if flip_taper {
                    (sec.depth_end_m, sec.depth_start_m)
                } else {
                    (sec.depth_start_m, sec.depth_end_m)
                };

                let mut worst: Option<StationCheck> = None;
                for sub in 0..8 {
                    let elem_idx = member * 8 + sub;
                    let elem = &elements[elem_idx];
                    let stations =
                        element_station_forces(&nodes, elem, &sol.end_forces[elem_idx], 3);
                    for st in stations {
                        let global_xi = (sub as f64 + st.xi) / 8.0;
                        let depth_here = d0 * (1.0 - global_xi) + d1 * global_xi;
                        let taper_gamma = (d1 - d0).abs() / d0.min(d1).max(0.01);
                        let cb = discrete_segment_cb(
                            &nodes,
                            &elements,
                            &sol.end_forces,
                            member,
                            member_len,
                            p.building.flange_brace_spacing_m,
                            global_xi * member_len,
                        );
                        let aisc = aisc360_check_section(
                            &AiscSectionInput {
                                depth_m: depth_here,
                                flange_width_m: sec.flange_width_m,
                                flange_t_m: sec.flange_thickness_m,
                                web_t_m: sec.web_thickness_m,
                                e_pa: mat.e_pa,
                                fy_pa: mat.fy_pa,
                                unbraced_lb_m: p.building.flange_brace_spacing_m.min(member_len),
                                kx_lx_m: member_len,
                                ky_ly_m: p.building.flange_brace_spacing_m.min(member_len),
                                cb,
                                stiffener_spacing_m: None,
                                taper_gamma,
                            },
                            &AiscDemand {
                                axial_compression_n: -st.axial_n, // tension + in solver, compression + in AISC
                                moment_nm: st.moment_nm,
                                shear_n: st.shear_n,
                            },
                            p.hazard.design_method,
                        );
                        if !combo.is_serviceability {
                            max_aisc_ratio = max_aisc_ratio.max(aisc.interaction_ratio);
                            max_shear_n = max_shear_n.max(st.shear_n.abs());
                            if member == 0 && sub == 7 && st.xi > 0.99 {
                                max_knee_moment_nm = max_knee_moment_nm.max(st.moment_nm.abs());
                            }
                            if member == 1 && sub == 7 && st.xi > 0.99 {
                                max_ridge_moment_nm = max_ridge_moment_nm.max(st.moment_nm.abs());
                            }
                        }
                        if worst
                            .as_ref()
                            .is_none_or(|w| aisc.interaction_ratio > w.aisc.interaction_ratio)
                        {
                            worst = Some(StationCheck {
                                member: name.into(),
                                governing_xi: global_xi,
                                axial_n: -st.axial_n,
                                shear_n: st.shear_n,
                                moment_nm: st.moment_nm,
                                aisc,
                            });
                        }
                    }
                }
                if let Some(w) = worst {
                    checks.push(w);
                }
            }

            if !combo.is_serviceability {
                for base_idx in [0usize, nodes.len() - 1] {
                    let r_vec = sol.reaction[base_idx];
                    if r_vec[1] >= 0.0 {
                        max_base_comp_n = max_base_comp_n.max(r_vec[1]);
                    } else {
                        max_base_uplift_n = max_base_uplift_n.max(-r_vec[1]);
                    }
                    max_shear_n = max_shear_n.max(r_vec[0].abs());
                    max_base_moment_nm = max_base_moment_nm.max(r_vec[2].abs());
                }
            }

            frame_results.push(FrameAnalysisResult {
                combination: combo.id.clone(),
                clause: combo.clause.clone(),
                is_serviceability: combo.is_serviceability,
                tributary_m: *trib,
                frame_label: frame_label.clone(),
                solution: sol,
                member_checks: checks,
                max_drift_x_m: max_drift_x,
                max_vertical_m: max_vert,
            });
        }
    }

    // Cold-formed purlin check on governing bay span (LRFD 1.2D+1.6S or 1.2D+1.6Lr, serviceability D+Lr)
    let max_bay = p.building.bay_lengths_m.iter().copied().fold(0.0, f64::max);
    let d_kpa = case_map["D"]
        .left_roof_down_kpa
        .max(case_map["D"].right_roof_down_kpa);
    let lr_kpa = case_map["Lr"]
        .left_roof_down_kpa
        .max(case_map["Lr"].right_roof_down_kpa);
    let s_kpa = case_map["S"]
        .left_roof_down_kpa
        .max(case_map["S"].right_roof_down_kpa);
    let strength_roof_kpa = (1.2 * d_kpa + 1.6 * lr_kpa.max(s_kpa)).max(d_kpa + lr_kpa);
    let service_roof_kpa = d_kpa + lr_kpa;
    // Net wind uplift suction load check per ASCE 7-22 (0.9D + 1.0W uplift across both wind directions)
    let w_uplift_kpa = ["W+X(+GCpi)", "W-X(+GCpi)", "W+X(-GCpi)", "W-X(-GCpi)"]
        .iter()
        .filter_map(|id| case_map.get(*id))
        .map(|w| (-w.left_roof_down_kpa).max(-w.right_roof_down_kpa).max(0.0))
        .fold(0.0_f64, f64::max);
    let d_min_kpa = case_map["D"]
        .left_roof_down_kpa
        .min(case_map["D"].right_roof_down_kpa);
    let uplift_roof_kpa = (1.0 * w_uplift_kpa - 0.9 * d_min_kpa).max(0.0);
    let line_load_uplift_npm = uplift_roof_kpa * 1000.0 * p.building.purlin_spacing_m;

    let purlin_check = aisi_s100_check_secondary(
        purlin_prof,
        max_bay,
        strength_roof_kpa * 1000.0 * p.building.purlin_spacing_m,
        service_roof_kpa * 1000.0 * p.building.purlin_spacing_m,
        line_load_uplift_npm,
        p.hazard.design_method,
        180.0,
    );

    // Detailing: Connections, 3D parts, BOMCHECK, Clash detection
    let detail = build_detail_model(
        &p.building,
        col_sec,
        raf_sec,
        &p.database,
        &p.finish_code,
        p.anchor_scope,
        max_knee_moment_nm,
        max_ridge_moment_nm,
        max_base_comp_n,
        max_base_uplift_n,
        max_shear_n,
        max_base_moment_nm,
        p.hazard.design_method,
    );

    let max_conn_ratio = detail
        .end_plates
        .iter()
        .flat_map(|ep| [ep.bolt_utilization, ep.plate_utilization])
        .chain(
            detail
                .base_plates
                .iter()
                .flat_map(|bp| [bp.anchor_utilization, bp.plate_utilization]),
        )
        .fold(0.0, f64::max);

    // Group BOM
    let mut bom_map: BTreeMap<(String, String), BomSummaryLine> = BTreeMap::new();
    for part in &detail.parts {
        let cat = format!("{:?}", part.category);
        let key = (part.piece_mark.clone(), part.finish_code.clone());
        let entry = bom_map.entry(key).or_insert_with(|| BomSummaryLine {
            mark: part.piece_mark.clone(),
            category: cat,
            description: part.description.clone(),
            finish_code: part.finish_code.clone(),
            count: 0,
            length_each_m: part.length_m,
            total_mass_kg: 0.0,
        });
        entry.count += 1;
        entry.total_mass_kg += part.mass_kg;
    }
    let bom: Vec<BomSummaryLine> = bom_map.into_values().collect();

    // Finish-driven costing with DB_USER rule trace
    let primary_mass: f64 = detail
        .parts
        .iter()
        .filter(|pt| {
            matches!(
                pt.category,
                PartCategory::PrimaryColumn
                    | PartCategory::PrimaryRafter
                    | PartCategory::EndwallColumn
                    | PartCategory::ConnectionPlate
            )
        })
        .map(|pt| pt.mass_kg)
        .sum();
    let secondary_mass: f64 = detail
        .parts
        .iter()
        .filter(|pt| {
            !matches!(
                pt.category,
                PartCategory::PrimaryColumn
                    | PartCategory::PrimaryRafter
                    | PartCategory::EndwallColumn
                    | PartCategory::ConnectionPlate
            )
        })
        .map(|pt| pt.mass_kg)
        .sum();

    let (p_steel, p_fab, p_fin, trace_p) = resolve_cost_rates(
        &p.database,
        &p.finish_code,
        "RF",
        raf_sec.mass_per_m(raf_mat.density_kg_m3),
        p.base_rates.steel_minor_per_kg,
        p.base_rates.fabrication_minor_per_kg,
        p.base_rates.finish_minor_per_kg,
    );
    let panel_adder = p
        .database
        .finishes
        .iter()
        .find(|f| f.code == p.finish_code)
        .map(|f| f.panel_minor_per_m2_adder)
        .unwrap_or(0);

    let line =
        |desc: &str, qty: f64, unit: &str, rate: u64, trace: String| -> Result<TracedCostLine> {
            let milli = (qty * 1000.0).round() as u128;
            let tot = u64::try_from((milli * rate as u128 + 500) / 1000)
                .map_err(|_| "Cost line overflow")?;
            Ok(TracedCostLine {
                description: desc.into(),
                quantity: milli as f64 / 1000.0,
                unit: unit.into(),
                rate_minor: rate,
                total_minor: tot,
                rule_trace: trace,
            })
        };

    let env_area = p.building.gross_roof_area_m2() + p.building.net_wall_area_m2();
    let costs = vec![
        line(
            "Primary & Plate Steel Material",
            primary_mass,
            "kg",
            p_steel,
            trace_p.clone(),
        )?,
        line(
            "Primary Fabrication Allowance",
            primary_mass,
            "kg",
            p_fab,
            trace_p.clone(),
        )?,
        line("Primary Surface Finish", primary_mass, "kg", p_fin, trace_p)?,
        line(
            "Secondary, Bracing & Fasteners",
            secondary_mass,
            "kg",
            p.base_rates.steel_minor_per_kg,
            "base-secondary".into(),
        )?,
        line(
            "Envelope Roof & Wall Cladding",
            env_area,
            "m2",
            p.base_rates
                .panel_minor_per_m2
                .checked_add(panel_adder)
                .ok_or("Panel rate overflow")?,
            format!("finish:{}", p.finish_code),
        )?,
    ];
    let subtotal_minor = costs.iter().try_fold(0u64, |acc, c| {
        acc.checked_add(c.total_minor)
            .ok_or("Cost subtotal overflow")
    })?;
    let markup_minor = u64::try_from(
        (subtotal_minor as u128 * p.base_rates.markup_basis_points as u128 + 5000) / 10000,
    )
    .map_err(|_| "Markup overflow")?;
    let total_minor = subtotal_minor
        .checked_add(markup_minor)
        .ok_or("Total overflow")?;

    let mut qa_findings = Vec::new();
    if max_aisc_ratio > 1.0 {
        qa_findings.push(format!(
            "AISC 360-16 primary frame unity ratio {:.3} exceeds 1.000",
            max_aisc_ratio
        ));
    }
    if max_drift_ratio > 1.0 {
        qa_findings.push(format!(
            "Serviceability lateral drift ratio {:.3} exceeds H/200 limit",
            max_drift_ratio
        ));
    }
    if purlin_check.moment_ratio > 1.0 || purlin_check.deflection_ratio > 1.0 {
        qa_findings.push(format!(
            "Cold-formed purlin {} check exceeded: M={:.3}, delta={:.3}",
            purlin_check.profile_id, purlin_check.moment_ratio, purlin_check.deflection_ratio
        ));
    }
    if max_conn_ratio > 1.0 {
        qa_findings.push(format!(
            "Connection bolt/plate/anchor utilization {:.3} exceeds 1.000",
            max_conn_ratio
        ));
    }
    if !detail.clashes.is_empty() {
        qa_findings.push(format!(
            "{} geometric clash(es) detected across model parts/openings",
            detail.clashes.len()
        ));
    }
    if !db_issues.is_empty() {
        qa_findings.push(format!("{} DBCHECK warning(s) logged", db_issues.len()));
    }
    if p.engineer_approved_by.is_none() {
        qa_findings.push("Production release blocked pending independent EOR sign-off".into());
    }

    let release_gates_passed = qa_findings.is_empty();

    let mut run = EngineeringRun {
        output_sha256: String::new(),
        engine: PEB_ENGINE.into(),
        revision: fingerprint_peb(p)?,
        load_cases,
        combinations,
        frames: frame_results,
        purlin_check,
        detail,
        db_issues,
        bom,
        costs,
        subtotal_minor,
        markup_minor,
        total_minor,
        max_aisc_ratio,
        max_drift_ratio,
        max_connection_ratio: max_conn_ratio,
        qa_findings,
        release_gates_passed,
    };
    run.output_sha256 = run.output_digest()?;
    Ok(run)
}

/// Searches built-up frame section pairs in the company database to select the lightest
/// column/rafter configuration passing AISC 360-16 (<= 1.0) and H/200 drift (<= 1.0).
pub fn optimize_peb_frame(p: &EngineeringProject) -> Result<(String, String)> {
    let mut cands = p.database.built_up_sections.clone();
    cands.sort_by(|a, b| a.area_at(0.5).total_cmp(&b.area_at(0.5)));
    for s in &cands {
        let mut trial = p.clone();
        trial.column_section_id = s.id.clone();
        trial.rafter_section_id = s.id.clone();
        if let Ok(run) = process_peb(&trial)
            && run.max_aisc_ratio <= 1.0
            && run.max_drift_ratio <= 1.0
        {
            return Ok((s.id.clone(), s.id.clone()));
        }
    }
    Err("No built-up frame section in database satisfies AISC 360-16 and H/200 drift".into())
}

/// Formats an MBS Verify-style plain-text AISC 360-16 engineering verification report.
pub fn format_verify_report(p: &EngineeringProject, r: &EngineeringRun) -> String {
    let mut s = String::with_capacity(4096);
    let _ = writeln!(
        s,
        "OPENMBS DESIGN VERIFICATION REPORT (AISC 360-16 / ASCE 7-22)"
    );
    let _ = writeln!(s, "Project: {} | Revision: {}", p.name, r.revision);
    let _ = writeln!(
        s,
        "Method: {:?} | P-Delta: {} | Direct Analysis: {} | Backend: {} | Max AISC Unity: {:.3} | Max Drift Ratio: {:.3}",
        p.hazard.design_method,
        p.second_order_pdelta,
        p.direct_analysis,
        solver_backend_info(),
        r.max_aisc_ratio,
        r.max_drift_ratio
    );
    let _ = writeln!(s, "{}", "=".repeat(88));
    for f in &r.frames {
        if f.is_serviceability {
            continue;
        }
        let _ = writeln!(
            s,
            "\n[{}] {} (trib = {:.2} m, P-Delta iters = {}, residual = {:.2e})",
            f.frame_label,
            f.combination,
            f.tributary_m,
            f.solution.second_order_iterations,
            f.solution.residual_relative
        );
        for c in &f.member_checks {
            let _ = writeln!(
                s,
                "  {:<13} @xi={:.2}: P={:>7.1} kN, V={:>6.1} kN, M={:>7.1} kNm | Unity={:.3} [{}]",
                c.member,
                c.governing_xi,
                c.axial_n / 1000.0,
                c.shear_n / 1000.0,
                c.moment_nm / 1000.0,
                c.aisc.interaction_ratio,
                c.aisc.governing_clause
            );
        }
    }
    let _ = writeln!(
        s,
        "\nPurlin {} Check (AISI S100-16): M_ratio={:.3}, Defl_ratio={:.3}",
        r.purlin_check.profile_id, r.purlin_check.moment_ratio, r.purlin_check.deflection_ratio
    );
    for ep in &r.detail.end_plates {
        let _ = writeln!(
            s,
            "Connection [{}]: {}x {}, tp={:.0}mm, bolt_util={:.3}, plate_util={:.3}",
            ep.location,
            ep.bolt_count,
            ep.bolt_id,
            ep.plate_thickness_m * 1000.0,
            ep.bolt_utilization,
            ep.plate_utilization
        );
    }
    s
}

/// Support reactions on the frame in global axes; foundation actions have opposite signs.
pub fn frame_reactions_csv(r: &EngineeringRun) -> String {
    let mut csv =
        "frame,combination,serviceability,support,tributary_m,rx_n,ry_n,mz_nm\n".to_string();
    for frame in &r.frames {
        for (support, reaction) in [
            ("left", frame.solution.reaction.first()),
            ("right", frame.solution.reaction.last()),
        ] {
            if let Some(reaction) = reaction {
                let _ = writeln!(
                    csv,
                    "\"{}\",\"{}\",{},{},{:.6},{:.6},{:.6},{:.6}",
                    frame.frame_label.replace('"', "\"\""),
                    frame.combination.replace('"', "\"\""),
                    frame.is_serviceability,
                    support,
                    frame.tributary_m,
                    reaction[0],
                    reaction[1],
                    reaction[2]
                );
            }
        }
    }
    csv
}

/// Exports engineering, fabrication, drawing, QA, costing, and IFC4 results.
pub fn export_peb_bundle(p: &EngineeringProject, r: &EngineeringRun, path: &Path) -> Result<()> {
    r.validate_integrity()?;
    if !r.is_current(p) {
        return Err("Engineering run is stale for the current inputs".into());
    }
    if path.exists() {
        return Err("Export directory exists; choose a new directory".into());
    }
    let parent = path
        .parent()
        .filter(|x| !x.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = tempfile::tempdir_in(parent).map_err(|e| e.to_string())?;
    let dir = temp.path();

    let mut bom_csv =
        "mark,category,finish,count,length_each_m,total_mass_kg,description\n".to_string();
    for line in &r.bom {
        let _ = writeln!(
            bom_csv,
            "{},{},{},{},{:.4},{:.3},{}",
            crate::export::csv_text(&line.mark),
            crate::export::csv_text(&line.category),
            crate::export::csv_text(&line.finish_code),
            line.count,
            line.length_each_m,
            line.total_mass_kg,
            crate::export::csv_text(&line.description)
        );
    }

    let mut costs_csv =
        "description,quantity,unit,rate_minor,total_minor,currency,rule_trace\n".to_string();
    for c in &r.costs {
        let _ = writeln!(
            costs_csv,
            "{},{:.3},{},{},{},{},{}",
            crate::export::csv_text(&c.description),
            c.quantity,
            crate::export::csv_text(&c.unit),
            c.rate_minor,
            c.total_minor,
            crate::export::csv_text(&p.base_rates.currency),
            crate::export::csv_text(&c.rule_trace)
        );
    }

    let mut bomcheck_csv =
        "category,mark,location,inventory,count,total_length_m,total_mass_kg,status\n".to_string();
    for bc in &r.detail.bomcheck {
        let _ = writeln!(
            bomcheck_csv,
            "{},{},{},{},{},{:.3},{:.3},{}",
            crate::export::csv_text(&bc.category),
            crate::export::csv_text(&bc.mark),
            crate::export::csv_text(&bc.location_tag),
            crate::export::csv_text(&bc.inventory_id),
            bc.count,
            bc.total_length_m,
            bc.total_mass_kg,
            crate::export::csv_text(&bc.status)
        );
    }

    let mut clash_csv = "clash_id,group_key,severity,part_a,part_b,description\n".to_string();
    for cl in &r.detail.clashes {
        let _ = writeln!(
            clash_csv,
            "{},{},{},{},{},{}",
            crate::export::csv_text(&cl.clash_id),
            crate::export::csv_text(&cl.group_key),
            crate::export::csv_text(&cl.severity),
            crate::export::csv_text(&cl.part_a),
            crate::export::csv_text(&cl.part_b),
            crate::export::csv_text(&cl.description)
        );
    }

    let mut max_comp_kn: f64 = 0.0;
    let mut max_uplift_kn: f64 = 0.0;
    let mut max_shear_kn: f64 = 0.0;
    for f in r.frames.iter().filter(|fr| !fr.is_serviceability) {
        for base in [0, f.solution.reaction.len() - 1] {
            let rv = f.solution.reaction[base];
            max_comp_kn = max_comp_kn.max(rv[1] / 1000.0);
            max_uplift_kn = max_uplift_kn.max(-rv[1] / 1000.0);
            max_shear_kn = max_shear_kn.max(rv[0].abs() / 1000.0);
        }
    }

    let e1_svg = anchor_plan_svg(
        &p.name,
        &r.revision,
        &p.building,
        &r.detail,
        &p.drawing_control,
        max_comp_kn,
        max_uplift_kn,
        max_shear_kn,
    );
    let e1_dxf = anchor_plan_dxf(
        &p.name,
        &r.revision,
        &p.building,
        &r.detail,
        &p.drawing_control,
        max_comp_kn,
        max_uplift_kn,
        max_shear_kn,
    );
    let er1_svg = erection_plan_svg(
        &p.name,
        &r.revision,
        &p.building,
        &r.detail,
        &p.drawing_control,
    );
    let er1_dxf = erection_plan_dxf(
        &p.name,
        &r.revision,
        &p.building,
        &r.detail,
        &p.drawing_control,
    );
    let ifc = export_ifc4(&p.name, &r.detail);
    let verify_txt = format_verify_report(p, r);
    let (reviewer_label, license_label, cert_prefix) =
        match (&p.engineer_approved_by, r.release_gates_passed) {
            (Some(name), true) if !name.trim().is_empty() => {
                (name.as_str(), "RECORDED IN PROJECT", "")
            }
            (Some(name), false) if !name.trim().is_empty() => (
                name.as_str(),
                "NOT RELEASED (OPEN QA GATES)",
                "UNSIGNED DRAFT - RELEASE GATES OPEN\n\n",
            ),
            _ => (
                "UNSIGNED DRAFT - reviewer not assigned",
                "NOT PROVIDED",
                "UNSIGNED DRAFT - NOT A PROFESSIONAL CERTIFICATION\n\n",
            ),
        };
    let cert_letter = openmbs_codes::generate_pe_certification_letter(
        &p.name,
        &r.revision,
        &p.building,
        &p.hazard,
        r.max_aisc_ratio,
        r.max_drift_ratio,
        reviewer_label,
        license_label,
    );

    let reactions_csv = frame_reactions_csv(r);
    let obj_mesh = export_obj(&p.name, &r.detail);
    let stl_mesh = export_stl(&p.name, &r.detail);
    let gltf_mesh = export_gltf(&p.name, &r.detail);
    let full_cert = format!("{cert_prefix}{cert_letter}");
    let report_pdf = export_pdf_report(
        &format!("OpenMBS Engineering Report - {}", p.name),
        &[
            ("Verification Report", &verify_txt),
            ("Certification Letter", &full_cert),
            (
                "Scope & Fabrication Notes",
                "Draft engineering bundle. Verify DSTV NC1 thickness/profile metadata, CAD sheets, and structural calculations prior to fabrication.",
            ),
        ],
    );

    let summary_rows = vec![
        vec!["Field".into(), "Value".into()],
        vec!["Project".into(), p.name.clone()],
        vec!["Site".into(), p.site.clone()],
        vec!["Revision".into(), r.revision.clone()],
        vec!["Engine".into(), r.engine.clone()],
        vec![
            "Steel Mass (kg)".into(),
            format!("{:.2}", r.steel_mass_kg()),
        ],
        vec!["Max AISC Ratio".into(), format!("{:.4}", r.max_aisc_ratio)],
        vec![
            "Max Drift Ratio".into(),
            format!("{:.4}", r.max_drift_ratio),
        ],
        vec![
            "Max Connection Ratio".into(),
            format!("{:.4}", r.max_connection_ratio),
        ],
        vec![
            "Total Cost".into(),
            format!("{:.2}", r.total_minor as f64 / 100.0),
        ],
        vec!["Currency".into(), p.base_rates.currency.clone()],
        vec![
            "Release Gates Passed".into(),
            r.release_gates_passed.to_string(),
        ],
    ];
    let mut bom_rows = vec![vec![
        "Mark".into(),
        "Category".into(),
        "Count".into(),
        "Length_Each_m".into(),
        "Total_Mass_kg".into(),
        "Finish".into(),
        "Description".into(),
    ]];
    for l in &r.bom {
        bom_rows.push(vec![
            l.mark.clone(),
            l.category.clone(),
            l.count.to_string(),
            format!("{:.4}", l.length_each_m),
            format!("{:.2}", l.total_mass_kg),
            l.finish_code.clone(),
            l.description.clone(),
        ]);
    }
    let mut cost_rows = vec![vec![
        "Description".into(),
        "Quantity".into(),
        "Unit".into(),
        "Rate".into(),
        "Total".into(),
        "Rule".into(),
    ]];
    for c in &r.costs {
        cost_rows.push(vec![
            c.description.clone(),
            format!("{:.2}", c.quantity),
            c.unit.clone(),
            format!("{:.2}", c.rate_minor as f64 / 100.0),
            format!("{:.2}", c.total_minor as f64 / 100.0),
            c.rule_trace.clone(),
        ]);
    }
    let mut reaction_rows = vec![vec![
        "Frame".into(),
        "Combination".into(),
        "Type".into(),
        "Support".into(),
        "Rx_N".into(),
        "Ry_N".into(),
        "Mz_Nm".into(),
    ]];
    for f in &r.frames {
        let kind = if f.is_serviceability {
            "Service"
        } else {
            "Strength"
        };
        for (label, rxn) in [
            ("Left", f.solution.reaction.first()),
            ("Right", f.solution.reaction.last()),
        ] {
            if let Some(rxn) = rxn {
                reaction_rows.push(vec![
                    f.frame_label.clone(),
                    f.combination.clone(),
                    kind.into(),
                    label.into(),
                    format!("{:.2}", rxn[0]),
                    format!("{:.2}", rxn[1]),
                    format!("{:.2}", rxn[2]),
                ]);
            }
        }
    }
    let mut bomcheck_rows = vec![vec![
        "Category".into(),
        "Mark".into(),
        "Location".into(),
        "Inventory_ID".into(),
        "Count".into(),
        "Total_Length_m".into(),
        "Total_Mass_kg".into(),
        "Status".into(),
    ]];
    for b in &r.detail.bomcheck {
        bomcheck_rows.push(vec![
            b.category.clone(),
            b.mark.clone(),
            b.location_tag.clone(),
            b.inventory_id.clone(),
            b.count.to_string(),
            format!("{:.3}", b.total_length_m),
            format!("{:.2}", b.total_mass_kg),
            b.status.clone(),
        ]);
    }
    let mut clash_rows = vec![vec![
        "Clash_ID".into(),
        "Severity".into(),
        "Part_A".into(),
        "Part_B".into(),
        "Description".into(),
    ]];
    for cl in &r.detail.clashes {
        clash_rows.push(vec![
            cl.clash_id.clone(),
            cl.severity.clone(),
            cl.part_a.clone(),
            cl.part_b.clone(),
            cl.description.clone(),
        ]);
    }
    let workbook_xlsx = export_xlsx_workbook(&[
        ("Summary", summary_rows),
        ("BOM", bom_rows),
        ("Reactions", reaction_rows),
        ("Costs", cost_rows),
        ("BOMCheck", bomcheck_rows),
        ("Clashes", clash_rows),
    ]);

    let mut files: Vec<(String, Vec<u8>)> = vec![
        (
            "project.json".into(),
            serde_json::to_vec_pretty(p).map_err(|e| e.to_string())?,
        ),
        (
            "engineering_run.json".into(),
            serde_json::to_vec_pretty(r).map_err(|e| e.to_string())?,
        ),
        ("bom.csv".into(), bom_csv.into_bytes()),
        ("frame_reactions.csv".into(), reactions_csv.into_bytes()),
        ("costs.csv".into(), costs_csv.into_bytes()),
        ("bomcheck.csv".into(), bomcheck_csv.into_bytes()),
        ("clashes.csv".into(), clash_csv.into_bytes()),
        ("workbook.xlsx".into(), workbook_xlsx),
        ("verify_report.txt".into(), verify_txt.into_bytes()),
        ("certification_letter.txt".into(), full_cert.into_bytes()),
        ("report.pdf".into(), report_pdf),
        (
            "fabrication_notes.txt".into(),
            b"Draft DSTV NC1 files (shop_*.nc1) are included for review. Verify web/flange thickness and profile metadata before releasing to CNC equipment. CAD outputs require fabrication review.\n".to_vec(),
        ),
        ("sheet_E1_anchor_plan.svg".into(), e1_svg.into_bytes()),
        ("sheet_E1_anchor_plan.dxf".into(), e1_dxf.into_bytes()),
        ("sheet_ER1_erection_plan.svg".into(), er1_svg.into_bytes()),
        ("sheet_ER1_erection_plan.dxf".into(), er1_dxf.into_bytes()),
        ("model.ifc".into(), ifc.into_bytes()),
        ("model.obj".into(), obj_mesh.into_bytes()),
        ("model.stl".into(), stl_mesh.into_bytes()),
        ("model.gltf".into(), gltf_mesh.into_bytes()),
    ];

    for mark in shop_sheet_marks(&r.detail) {
        let svg = shop_assembly_svg(&p.name, &mark, &r.detail, &p.drawing_control);
        files.push((format!("shop_{mark}.svg"), svg.into_bytes()));
        if let Some(sample) = r.detail.parts.iter().find(|pt| pt.piece_mark == mark) {
            files.push((
                format!("shop_{mark}.dxf"),
                piece_fabrication_dxf(sample).into_bytes(),
            ));
            files.push((
                format!("shop_{mark}.nc1"),
                export_dstv_nc1(sample).into_bytes(),
            ));
        }
    }

    let mut hashes = BTreeMap::new();
    for (fname, bytes) in files {
        hashes.insert(fname.clone(), format!("{:x}", Sha256::digest(&bytes)));
        atomic_write(&dir.join(&fname), &bytes)?;
    }
    atomic_write(
        &dir.join("manifest.json"),
        &serde_json::to_vec_pretty(&serde_json::json!({
            "engine": r.engine,
            "revision": r.revision,
            "release_gates_passed": r.release_gates_passed,
            "max_aisc_ratio": r.max_aisc_ratio,
            "sha256": hashes,
        }))
        .map_err(|e| e.to_string())?,
    )?;
    std::fs::rename(dir, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Build 4 quotation tiers directly from the current solved `EngineeringRun` cost and weight.
pub fn generate_quotations_from_run(
    p: &EngineeringProject,
    r: &EngineeringRun,
) -> Vec<QuotationVersion> {
    let base_cost = r.subtotal_minor.max(1);
    let weight_kg = r.steel_mass_kg();
    let rev_short = &r.revision[..r.revision.len().min(8)];
    let tiers = [
        (
            "V1-STD",
            format!("Standard Spec · {rev_short} (Primer Finish, 26 Ga)"),
            1.00_f64,
            12.0_f64,
        ),
        (
            "V2-ECO",
            format!("Value Option · {rev_short} (Standard Framing, Direct Ship)"),
            0.94,
            10.0,
        ),
        (
            "V3-COM",
            format!("Commercial Plus · {rev_short} (24 Ga Standing Seam, Galvanized)"),
            1.12,
            16.0,
        ),
        (
            "V4-TRN",
            format!(
                "Turnkey Package · {rev_short} (Full Supply, Anchor Scope: {:?})",
                p.anchor_scope
            ),
            1.25,
            20.0,
        ),
    ];
    tiers
        .into_iter()
        .map(|(id, description, cost_mult, margin_pct)| {
            let total_cost_cents = ((base_cost as f64) * cost_mult).round() as u64;
            let selling_price_cents =
                ((total_cost_cents as f64) / (1.0 - margin_pct / 100.0)).round() as u64;
            QuotationVersion {
                version_id: id.into(),
                description,
                total_cost_cents,
                selling_price_cents,
                margin_pct,
                steel_weight_kg: weight_kg,
                approved: false,
            }
        })
        .collect()
}

/// Group live BOM piece marks by category into actionable shop work orders.
pub fn generate_work_orders_from_run(
    p: &EngineeringProject,
    r: &EngineeringRun,
) -> Vec<ManufacturingWorkOrder> {
    let bld_id = p
        .buildings
        .get(p.active_building_index)
        .map(|b| b.id.clone())
        .unwrap_or_else(|| "BLD-001".into());
    let mut by_category: BTreeMap<String, usize> = BTreeMap::new();
    for line in &r.bom {
        *by_category.entry(line.category.clone()).or_default() += line.count;
    }
    by_category
        .into_iter()
        .enumerate()
        .map(|(idx, (category, total_pieces))| {
            let short = category
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(4)
                .collect::<String>()
                .to_uppercase();
            ManufacturingWorkOrder {
                order_id: format!("WO-{:03}-{short}", idx + 1),
                building_id: bld_id.clone(),
                batch_id: category,
                current_stage: ManufacturingStage::MaterialAllocation,
                total_pieces,
                completed_pieces: 0,
                target_date: "TBD".into(),
            }
        })
        .collect()
}

/// Pack live BOM lines into flatbed trailers respecting `max_payload_kg`.
pub fn generate_shipments_from_run(r: &EngineeringRun, max_payload_kg: f64) -> Vec<ShipmentPhase> {
    let cap = max_payload_kg.max(1000.0);
    let mut shipments: Vec<ShipmentPhase> = Vec::new();
    let mut cur_weight = 0.0;
    let mut cur_pieces = 0usize;

    for line in &r.bom {
        if line.count == 0 {
            continue;
        }
        let unit_wt = (line.total_mass_kg / line.count as f64).max(0.0);
        for _ in 0..line.count {
            if cur_pieces > 0 && cur_weight + unit_wt > cap {
                let trailer_number = shipments.len() + 1;
                shipments.push(ShipmentPhase {
                    shipment_id: format!("TRUCK-{trailer_number:02}"),
                    trailer_number,
                    max_payload_kg: cap,
                    assigned_weight_kg: cur_weight,
                    piece_count: cur_pieces,
                    dispatch_status: DispatchStatus::StagedInYard,
                });
                cur_weight = 0.0;
                cur_pieces = 0;
            }
            cur_weight += unit_wt;
            cur_pieces += 1;
        }
    }
    if cur_pieces > 0 {
        let trailer_number = shipments.len() + 1;
        shipments.push(ShipmentPhase {
            shipment_id: format!("TRUCK-{trailer_number:02}"),
            trailer_number,
            max_payload_kg: cap,
            assigned_weight_kg: cur_weight,
            piece_count: cur_pieces,
            dispatch_status: DispatchStatus::StagedInYard,
        });
    }
    shipments
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_run_integrity_roundtrip_and_mutation_detection() {
        let p = EngineeringProject::default();
        let run = process_peb(&p).unwrap();
        let bytes = serde_json::to_vec(&run).unwrap();
        let mut decoded: EngineeringRun = serde_json::from_slice(&bytes).unwrap();
        decoded.validate_integrity().unwrap();
        decoded.total_minor += 1;
        assert!(decoded.validate_integrity().is_err());
        let dir = tempfile::tempdir().unwrap();
        assert!(export_peb_bundle(&p, &decoded, &dir.path().join("altered")).is_err());
    }
    #[test]
    fn csv_text_preserves_embedded_quotes_commas_and_newlines() {
        assert_eq!(crate::export::csv_text("A,\"B\"\nC"), "\"A,\"\"B\"\"\nC\"");
    }

    #[test]
    fn unequal_bays_produce_results_for_every_frame_and_combination() {
        let mut project = EngineeringProject::default();
        project.building.bay_lengths_m = vec![4.0, 6.0, 8.0];
        project.building.braced_bays = vec![0, 2];
        let run = process_peb(&project).unwrap();
        let (_, combinations) = generate_asce7_loads(&project.building, &project.hazard);
        assert_eq!(run.frames.len(), 4 * combinations.len());
        let reactions = frame_reactions_csv(&run);
        assert_eq!(reactions.lines().count(), 1 + 2 * run.frames.len());
        assert!(reactions.contains("\"FL-4\""));
        for combo in combinations {
            let frames: Vec<_> = run
                .frames
                .iter()
                .filter(|frame| frame.combination == combo.id)
                .collect();
            assert_eq!(frames.len(), 4);
            for (idx, expected) in [2.0, 5.0, 7.0, 4.0].iter().enumerate() {
                assert_eq!(frames[idx].frame_label, format!("FL-{}", idx + 1));
                assert_eq!(frames[idx].tributary_m, *expected);
            }
            assert_eq!(
                frames.iter().map(|frame| frame.tributary_m).sum::<f64>(),
                18.0
            );
        }
    }

    #[test]
    fn default_peb_pipeline_runs_and_optimizes_cleanly() {
        let mut proj = EngineeringProject::default();
        let (col, raf) = optimize_peb_frame(&proj).unwrap();
        proj.column_section_id = col;
        proj.rafter_section_id = raf;
        let run = process_peb(&proj).unwrap();
        assert!(run.max_aisc_ratio <= 1.0);
        assert!(run.max_drift_ratio <= 1.0);
        assert!(!run.bom.is_empty());
        assert!(!run.detail.parts.is_empty());
        assert!(run.costs.iter().all(|c| !c.rule_trace.is_empty()));
    }

    #[test]
    fn peb_bundle_writes_ifc_shop_dxf_and_verify() {
        let mut proj = EngineeringProject::default();
        let (col, raf) = optimize_peb_frame(&proj).unwrap();
        proj.column_section_id = col;
        proj.rafter_section_id = raf;
        let run = process_peb(&proj).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("peb-out");
        export_peb_bundle(&proj, &run, &out).unwrap();
        assert!(out.join("model.ifc").exists());
        assert!(out.join("model.obj").exists());
        assert!(out.join("model.stl").exists());
        assert!(out.join("model.gltf").exists());
        assert!(out.join("report.pdf").exists());
        assert!(out.join("workbook.xlsx").exists());
        assert!(out.join("sheet_E1_anchor_plan.svg").exists());
        assert!(out.join("verify_report.txt").exists());
        assert!(out.join("shop_RF1.svg").exists());
        assert!(out.join("shop_RF1.dxf").exists());
        assert!(out.join("shop_RF1.nc1").exists());
        assert!(out.join("fabrication_notes.txt").exists());
        let letter = std::fs::read_to_string(out.join("certification_letter.txt")).unwrap();
        assert!(letter.starts_with("UNSIGNED DRAFT"));
        assert!(!letter.contains("PE-54912-US"));
        assert!(out.join("bomcheck.csv").exists());
    }

    #[test]
    fn seismic_loads_and_direct_analysis_affect_frame_response() {
        let mut p_low = EngineeringProject::default();
        p_low.hazard.seismic_sds = 0.05;
        let r_low = process_peb(&p_low).unwrap();

        let mut p_high = p_low.clone();
        p_high.hazard.seismic_sds = 0.80;
        let r_high = process_peb(&p_high).unwrap();

        let f_low = r_low
            .frames
            .iter()
            .find(|f| f.combination.starts_with("LC5:") && f.frame_label == "FL-2")
            .unwrap();
        let f_high = r_high
            .frames
            .iter()
            .find(|f| f.combination.starts_with("LC5:") && f.frame_label == "FL-2")
            .unwrap();
        let base_shear = |f: &FrameAnalysisResult| -> f64 {
            -(f.solution.reaction[0][0] + f.solution.reaction.last().unwrap()[0])
        };
        assert!(
            base_shear(f_high) > base_shear(f_low) + 1000.0,
            "Total seismic base shear must increase with Sds: low={}, high={}",
            base_shear(f_low),
            base_shear(f_high)
        );

        let mut p_no_da = p_low.clone();
        p_no_da.direct_analysis = false;
        let r_no_da = process_peb(&p_no_da).unwrap();
        let g_da = r_low
            .frames
            .iter()
            .find(|f| f.combination.starts_with("LC1:") && f.frame_label == "FL-2")
            .unwrap();
        let g_no_da = r_no_da
            .frames
            .iter()
            .find(|f| f.combination.starts_with("LC1:") && f.frame_label == "FL-2")
            .unwrap();
        assert!(
            base_shear(g_no_da).abs() < 1e-6,
            "Symmetric gravity without Direct Analysis must have zero net base shear"
        );
        assert!(
            base_shear(g_da) > 100.0,
            "Direct Analysis notional loads must introduce net lateral base shear under gravity: got {}",
            base_shear(g_da)
        );
    }

    #[test]
    fn live_erp_generators_reconcile_with_bom_and_cost() {
        let p = EngineeringProject::default();
        let r = process_peb(&p).unwrap();

        let quotes = generate_quotations_from_run(&p, &r);
        assert_eq!(quotes.len(), 4);
        assert_eq!(quotes[0].total_cost_cents, r.subtotal_minor.max(1));
        assert!(
            quotes
                .iter()
                .all(|q| q.selling_price_cents > q.total_cost_cents)
        );

        let bom_pieces: usize = r.bom.iter().map(|l| l.count).sum();
        let bom_mass: f64 = r.bom.iter().map(|l| l.total_mass_kg).sum();

        let wos = generate_work_orders_from_run(&p, &r);
        assert!(!wos.is_empty());
        assert_eq!(
            wos.iter().map(|w| w.total_pieces).sum::<usize>(),
            bom_pieces
        );

        let ships = generate_shipments_from_run(&r, 5_000.0);
        assert!(!ships.is_empty());
        assert_eq!(
            ships.iter().map(|s| s.piece_count).sum::<usize>(),
            bom_pieces
        );
        let packed_mass: f64 = ships.iter().map(|s| s.assigned_weight_kg).sum();
        assert!((packed_mass - bom_mass).abs() < 1e-6);
    }
}
