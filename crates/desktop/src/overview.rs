use super::*;

impl App {
    pub(super) fn draw_overview(&mut self, ui: &mut egui::Ui) {
        ui.heading("Project Summary");
        ui.separator();
        let b = &self.project.building;
        egui::Grid::new("building_summary")
            .num_columns(2)
            .striped(true)
            .min_col_width(130.0)
            .show(ui, |ui| {
                for (name, value) in [
                    ("Project", self.project.name.clone()),
                    ("Site", self.project.site.clone()),
                    ("Buildings", self.project.buildings.len().max(1).to_string()),
                    (
                        "Width",
                        format!(
                            "{:.3} {}",
                            Length::from_m(b.width_m).in_system(self.project.unit_system),
                            self.project.unit_system.length_unit()
                        ),
                    ),
                    (
                        "Length",
                        format!(
                            "{:.3} {}",
                            Length::from_m(b.total_length_m()).in_system(self.project.unit_system),
                            self.project.unit_system.length_unit()
                        ),
                    ),
                    ("Bays", b.bay_lengths_m.len().to_string()),
                    ("Frame lines", (b.bay_lengths_m.len() + 1).to_string()),
                    ("Wall openings", b.openings.len().to_string()),
                ] {
                    ui.label(name);
                    ui.label(value);
                    ui.end_row();
                }
            });
        ui.add_space(8.0);
        ui.label(RichText::new("Calculation Status").strong());
        ui.separator();
        if let Err(error) = self.project.building.validate() {
            ui.colored_label(workspace::ERROR, error);
        } else if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Calculation in progress...");
            });
        } else if let Some(run) = self.run.as_ref().filter(|r| r.is_current(&self.project)) {
            egui::Grid::new("result_summary")
                .striped(true)
                .show(ui, |ui| {
                    for (name, value) in [
                        ("Member utilization", format!("{:.3}", run.max_aisc_ratio)),
                        ("Drift / allowable", format!("{:.3}", run.max_drift_ratio)),
                        (
                            "Connection utilization",
                            format!("{:.3}", run.max_connection_ratio),
                        ),
                        (
                            "Steel weight",
                            match self.project.unit_system {
                                UnitSystem::MetricSI => format!("{:.1} kg", run.steel_mass_kg()),
                                UnitSystem::ImperialUS => {
                                    format!("{:.1} lb", run.steel_mass_kg() * 2.204_622_621_85)
                                }
                            },
                        ),
                        (
                            "Calculated cost",
                            format!(
                                "{} {:.2}",
                                self.project.base_rates.currency,
                                run.total_minor as f64 / 100.0
                            ),
                        ),
                        ("QA findings", run.qa_findings.len().to_string()),
                        ("Clashes", run.detail.clashes.len().to_string()),
                    ] {
                        ui.label(name);
                        ui.label(value);
                        ui.end_row();
                    }
                });
        } else {
            ui.label("Not calculated for current input.");
            ui.label("Complete building input and design criteria, then run Calculate.");
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Building Input").clicked() {
                self.active_tab = MbsTab::Shape;
            }
            if ui.button("Design Criteria").clicked() {
                self.active_tab = MbsTab::CodesLoads;
            }
            if ui
                .add_enabled(self.job.is_none(), egui::Button::new("Calculate"))
                .clicked()
            {
                self.start_solve();
            }
            if ui.button("Results").clicked() {
                self.active_tab = MbsTab::EngineeringReview;
            }
        });
        ui.add_space(8.0);
        ui.separator();
        if let Some(path) = &self.path {
            ui.label(format!("File: {}", path.display()));
        } else {
            ui.label("File: Untitled (not saved)");
        }
    }
}
