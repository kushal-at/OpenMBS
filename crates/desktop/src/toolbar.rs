use super::*;

impl App {
    pub(super) fn draw_toolbar(&mut self, ctx: &egui::Context) {
        let current = self
            .run
            .as_ref()
            .is_some_and(|r| r.is_current(&self.project));
        let idle = self.job.is_none();
        egui::TopBottomPanel::top("main_menu").show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New Project...").clicked() {
                        if self.may_discard() {
                            self.show_wizard = true;
                        } else {
                            self.message = "Save changes before creating another project.".into();
                        }
                        ui.close();
                    }
                    if ui.button("Open...").clicked() {
                        self.open();
                        ui.close();
                    }
                    if ui.button("Save               Ctrl+S").clicked() {
                        self.save(false);
                        ui.close();
                    }
                    if ui.button("Save As...").clicked() {
                        self.save(true);
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(current, egui::Button::new("Export Results..."))
                        .clicked()
                    {
                        self.export();
                        ui.close();
                    }
                });
                ui.menu_button("Edit", |ui| {
                    if ui
                        .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo    Ctrl+Z"))
                        .clicked()
                    {
                        self.undo_edit();
                        ui.close();
                    }
                    if ui
                        .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo    Ctrl+Y"))
                        .clicked()
                    {
                        self.redo_edit();
                        ui.close();
                    }
                });
                ui.menu_button("View", |ui| {
                    for (mode, name) in [
                        (ViewportMode::Isometric3D, "Isometric"),
                        (ViewportMode::FrameOnly3D, "Rigid Frames"),
                        (ViewportMode::RoofFraming3D, "Roof Framing"),
                        (ViewportMode::Elevation2D, "Elevation"),
                        (ViewportMode::RoofPlan2D, "Roof Plan"),
                        (ViewportMode::CADViewer2D, "Drawing Sheets"),
                    ] {
                        if ui
                            .selectable_value(&mut self.view_mode, mode, name)
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button("Fit Model").clicked() {
                        self.zoom = 1.0;
                        self.cad_zoom = 1.0;
                        self.cad_pan = Vec2::ZERO;
                        ui.close();
                    }
                });
                ui.menu_button("Calculate", |ui| {
                    if ui
                        .add_enabled(idle, egui::Button::new("Analyze Building    F5"))
                        .clicked()
                    {
                        self.start_solve();
                        ui.close();
                    }
                    if ui
                        .add_enabled(idle, egui::Button::new("Optimize Sections"))
                        .clicked()
                    {
                        self.auto_size();
                        ui.close();
                    }
                });
                ui.menu_button("Reports", |ui| {
                    for tab in [
                        MbsTab::EngineeringReview,
                        MbsTab::Detailing,
                        MbsTab::BillOfMaterials,
                        MbsTab::QualityControl,
                    ] {
                        if ui.button(tab.title()).clicked() {
                            self.active_tab = tab;
                            ui.close();
                        }
                    }
                });
            });
        });
        egui::TopBottomPanel::top("standard_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open").clicked() {
                    self.open();
                }
                if ui.button("Save").clicked() {
                    self.save(false);
                }
                ui.separator();
                if ui
                    .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                    .clicked()
                {
                    self.undo_edit();
                }
                if ui
                    .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                    .clicked()
                {
                    self.redo_edit();
                }
                ui.separator();
                if ui
                    .add_enabled(idle, egui::Button::new("Calculate [F5]"))
                    .clicked()
                {
                    self.start_solve();
                }
                if ui
                    .add_enabled(idle, egui::Button::new("Optimize"))
                    .clicked()
                {
                    self.auto_size();
                }
                if ui
                    .add_enabled(
                        current && self.export_job.is_none(),
                        egui::Button::new("Export"),
                    )
                    .clicked()
                {
                    self.export();
                }
                ui.separator();
                ui.label("Units:");
                egui::ComboBox::from_id_salt("units")
                    .width(100.0)
                    .selected_text(match self.project.unit_system {
                        UnitSystem::MetricSI => "Metric (SI)",
                        UnitSystem::ImperialUS => "US Customary",
                    })
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(
                                &mut self.project.unit_system,
                                UnitSystem::MetricSI,
                                "Metric (SI)",
                            )
                            .clicked()
                            || ui
                                .selectable_value(
                                    &mut self.project.unit_system,
                                    UnitSystem::ImperialUS,
                                    "US Customary",
                                )
                                .clicked()
                        {
                            self.project.drawing_control.unit_system = self.project.unit_system;
                        }
                    });
                if !idle || self.export_job.is_some() {
                    ui.spinner();
                }
            });
        });
        egui::TopBottomPanel::top("document_caption").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&self.project.name).strong());
                if self.project != self.saved_snapshot {
                    ui.label("*");
                }
                ui.separator();
                ui.label(self.active_tab.title());
            });
        });
    }

    pub(super) fn undo_edit(&mut self) {
        self.record_edit();
        if let Some(previous) = self.undo.pop() {
            self.redo.push(self.project.clone());
            self.project = previous;
            self.edit_checkpoint = self.project.clone();
            self.message = "Edit undone.".into();
        }
    }

    pub(super) fn redo_edit(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.project.clone());
            self.project = next;
            self.edit_checkpoint = self.project.clone();
            self.message = "Edit restored.".into();
        }
    }

    pub(super) fn record_edit(&mut self) {
        if let Err(error) = self.project.sync_active_building() {
            self.message = format!("Document synchronization failed: {error}");
        }
        if self.project != self.edit_checkpoint {
            self.undo.push(self.edit_checkpoint.clone());
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.edit_checkpoint = self.project.clone();
        }
    }
}
