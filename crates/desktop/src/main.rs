#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod dialogs;
mod editors;
mod home;
mod icons;
mod jobs;
mod overview;
mod results;
#[cfg(test)]
mod tests;
mod toolbar;
mod viewport;
mod workspace;

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};
use openmbs_core::{
    codes::{DesignMethod, RiskCategory, WindExposure},
    geometry::{
        BuildingSpec, CanopySpec, CraneSpec, EndwallType, LeanToSpec, MezzanineSpec,
        MiniStorageSpec, StorageDoorType, StorageUnitType, WallOpening, WallSide,
    },
    inventory::{AnchorSupplyScope, dbcheck},
    peb::{
        BuildingEntry, DispatchStatus, EngineeringProject, EngineeringRun, ManufacturingStage,
        ProjectLifecycleStage, UserRole, generate_quotations_from_run, generate_shipments_from_run,
        generate_work_orders_from_run,
    },
    storage::atomic_write,
    units::{Length, Pressure, Speed, UnitSystem, format_ft_in},
};
use std::path::PathBuf;

/// Quick climate hazard lookup for US ZIP codes (ASCE 7-22 Ground Snow, Basic Wind Speed, Exposure).
fn lookup_us_climate_zip(zip: &str) -> Option<(&'static str, f64, f64, WindExposure)> {
    match zip.trim() {
        "60601" | "60602" | "60603" | "60604" | "60605" => {
            Some(("Chicago, IL", 1.20, 47.0, WindExposure::C))
        }
        "77001" | "77002" | "77003" => Some(("Houston, TX", 0.0, 62.0, WindExposure::C)),
        "80202" | "80201" => Some(("Denver, CO", 1.68, 51.0, WindExposure::C)),
        "33101" | "33125" => Some(("Miami, FL", 0.0, 76.0, WindExposure::D)),
        "98101" | "98102" => Some(("Seattle, WA", 1.20, 44.0, WindExposure::B)),
        "10001" | "10002" => Some(("New York, NY", 1.44, 51.0, WindExposure::B)),
        "30301" => Some(("Atlanta, GA", 0.24, 49.0, WindExposure::B)),
        "75201" => Some(("Dallas, TX", 0.24, 49.0, WindExposure::C)),
        "90001" => Some(("Los Angeles, CA", 0.0, 40.0, WindExposure::C)),
        "63101" => Some(("St. Louis, MO", 0.96, 47.0, WindExposure::C)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MbsTab {
    Dashboard,
    Projects,
    Shape,
    BaySpacing,
    RigidFrames,
    SecondaryFraming,
    FeaturesCranes,
    MiniStorage,
    Openings,
    CodesLoads,
    EngineeringReview,
    Detailing,
    Costing,
    BillOfMaterials,
    Inventory,
    Manufacturing,
    Shipping,
    QualityControl,
    DrawingSheets,
    AdminRoles,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewportMode {
    Isometric3D,
    FrameOnly3D,
    RoofFraming3D,
    Elevation2D,
    RoofPlan2D,
    CADViewer2D,
}

#[derive(Clone, Copy)]
enum CloseChoice {
    Save,
    Discard,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PendingAction {
    Close,
    NewProject,
    OpenProject,
    ReturnHome,
}

struct App {
    job: Option<jobs::EngineeringJob>,
    export_job: Option<jobs::ExportJob>,
    navigation_filter: String,
    result_filter: String,
    bom_filter: String,
    show_home: bool,
    confirm_close: bool,
    pending_action: PendingAction,
    allow_close: bool,
    failed_only: bool,
    max_trailer_payload_kg: f64,
    project: EngineeringProject,
    saved_snapshot: EngineeringProject,
    edit_checkpoint: EngineeringProject,
    run: Option<EngineeringRun>,
    path: Option<PathBuf>,
    active_tab: MbsTab,
    view_mode: ViewportMode,
    message: String,
    undo: Vec<EngineeringProject>,
    redo: Vec<EngineeringProject>,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    show_frames: bool,
    show_purlins: bool,

    // Selection & Bay balance state
    selected_bay: Option<usize>,
    selected_opening: Option<String>,
    target_length_m: f64,

    // New Project Wizard modal state
    show_wizard: bool,
    wizard_preset_idx: usize,
    wizard_name: String,
    wizard_customer: String,
    wizard_zip: String,
    wizard_width_ft: f64,
    wizard_length_ft: f64,
    wizard_eave_ft: f64,

    // Results dialog state
    show_solve_summary: bool,

    // 2D CAD Viewer state
    cad_sheet_idx: usize,
    cad_zoom: f32,
    cad_pan: Vec2,
    cad_layer_grid: bool,
    cad_layer_steel: bool,
    cad_layer_dims: bool,
    cad_layer_text: bool,
    cad_layer_bolts: bool,
    cad_caliper_active: bool,
    cad_caliper_start: Option<Pos2>,
    cad_caliper_end: Option<Pos2>,
}

/// Load optional installer/user defaults from `%APPDATA%\OpenMBS\preferences.json`.
fn apply_user_preferences(project: &mut EngineeringProject) {
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return;
    };
    let path = std::path::Path::new(&appdata)
        .join("OpenMBS")
        .join("preferences.json");
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return;
    };
    if let Some(u) = val.get("unit_system").and_then(|v| v.as_str()) {
        match u {
            "MetricSI" => {
                project.unit_system = UnitSystem::MetricSI;
                project.drawing_control.unit_system = UnitSystem::MetricSI;
            }
            "ImperialUS" => {
                project.unit_system = UnitSystem::ImperialUS;
                project.drawing_control.unit_system = UnitSystem::ImperialUS;
            }
            _ => {}
        }
    }
    if let Some(m) = val.get("design_method").and_then(|v| v.as_str()) {
        match m {
            "LRFD" => project.hazard.design_method = DesignMethod::LRFD,
            "ASD" => project.hazard.design_method = DesignMethod::ASD,
            _ => {}
        }
    }
}

impl Default for App {
    fn default() -> Self {
        let mut project = EngineeringProject::default();
        apply_user_preferences(&mut project);
        let target_len = project.building.total_length_m();
        Self {
            job: None,
            export_job: None,
            navigation_filter: String::new(),
            result_filter: String::new(),
            bom_filter: String::new(),
            show_home: true,
            confirm_close: false,
            pending_action: PendingAction::Close,
            allow_close: false,
            failed_only: false,
            max_trailer_payload_kg: 20_000.0,
            saved_snapshot: project.clone(),
            edit_checkpoint: project.clone(),
            project,
            run: None,
            path: None,
            active_tab: MbsTab::Dashboard,
            view_mode: ViewportMode::Isometric3D,
            message: "Review geometry and load criteria, then analyze the building.".into(),
            undo: vec![],
            redo: vec![],
            yaw: 0.62,
            pitch: 0.60,
            zoom: 1.0,
            show_frames: true,
            show_purlins: true,

            selected_bay: None,
            selected_opening: None,
            target_length_m: target_len,

            show_wizard: false,
            wizard_preset_idx: 1, // Commercial Warehouse by default
            wizard_name: "Midwest Logistics Facility".into(),
            wizard_customer: "Apex Industrial Logistics".into(),
            wizard_zip: "60601".into(),
            wizard_width_ft: 60.0,
            wizard_length_ft: 100.0,
            wizard_eave_ft: 20.0,

            show_solve_summary: false,

            cad_sheet_idx: 0,
            cad_zoom: 1.0,
            cad_pan: Vec2::ZERO,
            cad_layer_grid: true,
            cad_layer_steel: true,
            cad_layer_dims: true,
            cad_layer_text: true,
            cad_layer_bolts: true,
            cad_caliper_active: false,
            cad_caliper_start: None,
            cad_caliper_end: None,
        }
    }
}

fn num_m_field(
    ui: &mut egui::Ui,
    label: &str,
    value_m: &mut f64,
    sys: UnitSystem,
    range_m: std::ops::RangeInclusive<f64>,
) {
    let mut disp = Length::from_m(*value_m).in_system(sys);
    let lo = Length::from_m(*range_m.start()).in_system(sys);
    let hi = Length::from_m(*range_m.end()).in_system(sys);
    ui.horizontal(|ui| {
        ui.add_sized([170.0, 22.0], egui::Label::new(label).wrap());
        if ui
            .add(
                egui::DragValue::new(&mut disp)
                    .range(lo..=hi)
                    .speed(0.1)
                    .max_decimals(3),
            )
            .changed()
        {
            *value_m = match sys {
                UnitSystem::MetricSI => disp,
                UnitSystem::ImperialUS => disp * 0.3048,
            };
        }
        ui.label(sys.length_unit());
    });
}

impl App {
    fn start_solve(&mut self) {
        self.launch_job(false);
    }

    fn launch_job(&mut self, optimize: bool) {
        if self.job.is_some() {
            return;
        }
        self.record_edit();
        self.run = None;
        self.job = Some(jobs::EngineeringJob::spawn(self.project.clone(), optimize));
        self.message = if optimize {
            "Sizing candidate sections…"
        } else {
            "Analyzing building…"
        }
        .into();
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else {
            return;
        };
        if let Some(result) = job.poll() {
            self.job = None;
            match result {
                Ok(done) if done.input == self.project => {
                    self.project = done.output;
                    self.record_edit();
                    self.message = format!(
                        "Analysis complete · member ratio {:.3} · drift/limit {:.3}",
                        done.run.max_aisc_ratio, done.run.max_drift_ratio
                    );
                    self.run = Some(done.run);
                }
                Ok(_) => {
                    self.message =
                        "Inputs changed during analysis. Run analysis again for current results."
                            .into()
                }
                Err(error) => self.message = format!("Analysis failed: {error}"),
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    fn may_discard(&self) -> bool {
        self.project == self.saved_snapshot
    }

    fn request_close(&mut self) -> bool {
        if self.allow_close || self.may_discard() {
            return true;
        }
        self.pending_action = PendingAction::Close;
        self.confirm_close = true;
        false
    }

    fn request_action(&mut self, action: PendingAction) {
        if self.may_discard() {
            self.execute_action(action);
        } else {
            self.pending_action = action;
            self.confirm_close = true;
        }
    }

    fn execute_action(&mut self, action: PendingAction) {
        match action {
            PendingAction::Close => self.allow_close = true,
            PendingAction::NewProject => self.show_wizard = true,
            PendingAction::OpenProject => self.open_unchecked(),
            PendingAction::ReturnHome => {
                let fresh = EngineeringProject::default();
                self.target_length_m = fresh.building.total_length_m();
                self.saved_snapshot = fresh.clone();
                self.edit_checkpoint = fresh.clone();
                self.project = fresh;
                self.path = None;
                self.job = None;
                self.run = None;
                self.undo.clear();
                self.redo.clear();
                self.selected_bay = None;
                self.selected_opening = None;
                self.show_wizard = false;
                self.show_solve_summary = false;
                self.show_home = true;
                self.message = "Create a new project or open an existing file.".into();
            }
        }
    }

    fn resolve_close(&mut self, choice: CloseChoice, saved: bool) {
        match choice {
            CloseChoice::Cancel => {
                self.confirm_close = false;
                self.allow_close = false;
            }
            CloseChoice::Discard => {
                self.confirm_close = false;
                self.execute_action(self.pending_action);
            }
            CloseChoice::Save if saved => {
                self.confirm_close = false;
                self.execute_action(self.pending_action);
            }
            CloseChoice::Save => {
                self.confirm_close = true;
                self.allow_close = false;
            }
        }
    }

    fn install_document(&mut self, project: EngineeringProject, path: Option<PathBuf>) {
        self.target_length_m = project.building.total_length_m();
        self.saved_snapshot = project.clone();
        self.edit_checkpoint = project.clone();
        self.project = project;
        self.path = path;
        self.run = None;
        self.job = None;
        self.undo.clear();
        self.redo.clear();
        self.selected_bay = None;
        self.selected_opening = None;
        self.result_filter.clear();
        self.bom_filter.clear();
        self.failed_only = false;
        self.show_solve_summary = false;
        self.show_home = false;
    }

    fn current_run(&self) -> Option<&EngineeringRun> {
        self.run.as_ref().filter(|r| r.is_current(&self.project))
    }

    fn process(&mut self) {
        self.launch_job(false);
    }

    fn auto_size(&mut self) {
        self.launch_job(true);
    }

    fn save(&mut self, as_new: bool) -> bool {
        let path = if as_new || self.path.is_none() {
            rfd::FileDialog::new()
                .add_filter("OpenMBS PEB Project", &["json"])
                .set_file_name("project.peb.openmbs.json")
                .save_file()
        } else {
            self.path.clone()
        };
        if let Some(path) = path {
            if let Err(error) = self.project.sync_active_building() {
                self.message = error;
                return false;
            }
            let res = serde_json::to_vec_pretty(&self.project)
                .map_err(|e| e.to_string())
                .and_then(|bytes| atomic_write(&path, &bytes));
            match res {
                Ok(()) => {
                    self.saved_snapshot = self.project.clone();
                    self.message = format!("Saved to {}", path.display());
                    self.path = Some(path);
                    return true;
                }
                Err(e) => self.message = format!("Save Error: {e}"),
            }
        }
        false
    }

    fn open(&mut self) {
        self.request_action(PendingAction::OpenProject);
    }

    fn open_unchecked(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("OpenMBS Project", &["json"])
            .pick_file()
        {
            let loaded = std::fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| {
                    if let Ok(v2) = serde_json::from_slice::<EngineeringProject>(&bytes) {
                        v2.validate_document()?;
                        Ok(v2)
                    } else {
                        let v1 = openmbs_core::storage::ProjectFile::load(&path)?.latest()?;
                        Ok(EngineeringProject::from_v1(&v1))
                    }
                });
            match loaded {
                Ok(p) => {
                    self.install_document(p, Some(path));
                    self.message = "Project loaded successfully.".into();
                }
                Err(e) => self.message = format!("Open Error: {e}"),
            }
        }
    }

    fn export(&mut self) {
        if self.export_job.is_some() {
            self.message = "An export is already running.".into();
            return;
        }
        if !self
            .run
            .as_ref()
            .is_some_and(|r| r.is_current(&self.project))
        {
            self.message = "Analyze the current inputs before exporting.".into();
            return;
        }
        if let Some(r) = &self.run
            && r.is_current(&self.project)
            && let Some(parent) = rfd::FileDialog::new()
                .set_title("Choose folder for OpenMBS export bundle")
                .pick_folder()
        {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            let path = parent.join(format!("openmbs-peb-{}-{stamp}", &r.revision[..8]));
            self.export_job = Some(jobs::ExportJob::spawn(
                self.project.clone(),
                Some(r.clone()),
                path,
            ));
            self.message = "Exporting the analyzed building snapshot…".into();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && !self.request_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm_close = true;
        }
        self.poll_job(ctx);
        if let Some(job) = &self.export_job {
            if let Some(result) = job.poll() {
                self.export_job = None;
                self.message = result.unwrap_or_else(|error| format!("Export failed: {error}"));
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }

        if self.show_home {
            if self.show_wizard {
                self.draw_wizard_modal(ctx);
            }
            self.draw_home_screen(ctx);
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) {
                self.show_wizard = true;
            }
            if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
                self.open_unchecked();
            }
            return;
        }

        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.start_solve();
        }

        if self.show_solve_summary {
            self.draw_solve_summary_modal(ctx);
        }

        if self.show_wizard {
            self.draw_wizard_modal(ctx);
        }

        self.draw_toolbar(ctx);

        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(25.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let status = if self.job.is_some() {
                        "Calculating"
                    } else if self.export_job.is_some() {
                        "Exporting"
                    } else if self
                        .run
                        .as_ref()
                        .is_some_and(|r| r.is_current(&self.project))
                    {
                        "Results current"
                    } else {
                        "Ready"
                    };
                    ui.label(status);
                    ui.separator();
                    ui.label(match self.project.unit_system {
                        UnitSystem::MetricSI => "SI",
                        UnitSystem::ImperialUS => "US",
                    });
                    ui.separator();
                    if self.project != self.saved_snapshot {
                        ui.label("Modified");
                        ui.separator();
                    }
                    ui.add(egui::Label::new(&self.message).truncate())
                        .on_hover_text(&self.message);
                });
            });

        workspace::navigation(ctx, &mut self.active_tab, &mut self.navigation_filter);

        let results_page = matches!(
            self.active_tab,
            MbsTab::EngineeringReview
                | MbsTab::Detailing
                | MbsTab::BillOfMaterials
                | MbsTab::QualityControl
        );
        if !results_page {
            egui::SidePanel::right("input_side_panel")
                .resizable(true)
                .default_width(370.0)
                .min_width(320.0)
                .show(ctx, |ui| {
                    ui.label(RichText::new("Properties / Input").strong());
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.draw_tab_content(ui);
                    });
                });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            if results_page {
                egui::ScrollArea::both()
                    .id_salt("results_workspace")
                    .show(ui, |ui| self.draw_tab_content(ui));
                return;
            }
            if let Err(err) = self.project.building.validate() {
                ui.colored_label(workspace::ERROR, format!(" Validation Warning: {err}"));
            }
            self.draw_viewport(ui);
        });

        self.record_edit();

        if self.confirm_close {
            let mut decision = 0;
            let prompt = match self.pending_action {
                PendingAction::Close => "Save changes before closing this project?",
                PendingAction::NewProject => "Save changes before creating a new project?",
                PendingAction::OpenProject => "Save changes before opening another project?",
                PendingAction::ReturnHome => "Save changes before returning to the home screen?",
            };
            egui::Window::new("Unsaved Changes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(prompt);
                    ui.horizontal(|ui| {
                        if ui.button("Save").clicked() {
                            decision = 1;
                        }
                        if ui.button("Discard").clicked() {
                            decision = 2;
                        }
                        if ui.button("Cancel").clicked() {
                            decision = 3;
                        }
                    });
                });
            if decision == 1 {
                let saved = self.save(false);
                self.resolve_close(CloseChoice::Save, saved);
            } else if decision == 2 {
                self.resolve_close(CloseChoice::Discard, false);
            } else if decision == 3 {
                self.resolve_close(CloseChoice::Cancel, false);
            }
            if self.allow_close {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }

        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::S)) {
            self.save(false);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::N)) {
            self.request_action(PendingAction::NewProject);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::O)) {
            self.request_action(PendingAction::OpenProject);
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::E)) {
            self.export();
        }
        if !ctx.wants_keyboard_input()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z))
        {
            self.undo_edit();
        }
        if !ctx.wants_keyboard_input()
            && ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y))
        {
            self.redo_edit();
        }
    }
}

fn app_icon() -> std::sync::Arc<egui::IconData> {
    std::sync::Arc::new(egui::IconData {
        rgba: include_bytes!("../assets/openmbs-icon.rgba").to_vec(),
        width: 128,
        height: 128,
    })
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(app_icon())
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1024.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "OpenMBS — Building Design",
        options,
        Box::new(|cc| {
            workspace::configure(&cc.egui_ctx);
            Ok(Box::<App>::default())
        }),
    )
}
