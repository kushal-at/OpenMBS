use super::*;

fn ratio(ui: &mut egui::Ui, value: f64) {
    ui.colored_label(
        if value <= 1.0 {
            workspace::SUCCESS
        } else {
            workspace::ERROR
        },
        format!("{value:.3}"),
    );
}

fn header(ui: &mut egui::Ui, titles: &[&str]) {
    for title in titles {
        ui.label(RichText::new(*title).strong());
    }
    ui.end_row();
}

impl App {
    /// Results are hidden after an input change rather than presented as current.
    fn results_available(&mut self, ui: &mut egui::Ui) -> bool {
        if self
            .run
            .as_ref()
            .is_some_and(|r| r.is_current(&self.project))
        {
            return true;
        }
        if self.job.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Calculating engineering results…");
            });
        } else {
            ui.label("Analyze the current building inputs to populate this view.");
            if self.run.is_some() {
                ui.colored_label(
                    workspace::WARNING,
                    "Inputs have changed since the previous analysis.",
                );
            }
            if ui.button("Analyze · F5").clicked() {
                self.start_solve();
            }
        }
        false
    }

    pub(super) fn draw_analysis_results(&mut self, ui: &mut egui::Ui) {
        ui.heading("Analysis results");
        ui.label(format!(
            "Frame and member checks by load combination (kN, kN·m). Kernel: {} | Direct Analysis: {}",
            openmbs_core::solver::solver_backend_info(),
            if self.project.direct_analysis { "ON" } else { "OFF" }
        ));
        if !self.results_available(ui) {
            return;
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.result_filter)
                    .hint_text("Filter frame, combination or member"),
            );
            ui.checkbox(&mut self.failed_only, "Ratios above 1.0 only");
        });
        let run = self.run.as_ref().unwrap();
        ui.horizontal(|ui| {
            ui.label("Member");
            ratio(ui, run.max_aisc_ratio);
            ui.label("Drift / allowable");
            ratio(ui, run.max_drift_ratio);
            ui.label("Connection");
            ratio(ui, run.max_connection_ratio);
        });
        ui.separator();
        let filter = self.result_filter.to_lowercase();
        egui::ScrollArea::both()
            .id_salt("member_results")
            .max_height(380.0)
            .show(ui, |ui| {
                egui::Grid::new("member_grid")
                    .striped(true)
                    .min_col_width(85.0)
                    .show(ui, |ui| {
                        header(
                            ui,
                            &[
                                "Frame",
                                "Combination",
                                "Member",
                                "Station ξ",
                                "N · kN",
                                "V · kN",
                                "M · kN·m",
                                "Interaction",
                                "Shear",
                                "Governing clause",
                            ],
                        );
                        for frame in &run.frames {
                            if frame.is_serviceability {
                                continue;
                            }
                            for check in &frame.member_checks {
                                if self.failed_only
                                    && check.aisc.interaction_ratio <= 1.0
                                    && check.aisc.shear_ratio <= 1.0
                                {
                                    continue;
                                }
                                if !format!(
                                    "{} {} {}",
                                    frame.frame_label, frame.combination, check.member
                                )
                                .to_lowercase()
                                .contains(&filter)
                                {
                                    continue;
                                }
                                ui.label(&frame.frame_label);
                                ui.label(&frame.combination);
                                ui.label(&check.member);
                                ui.label(format!("{:.3}", check.governing_xi));
                                for value in [check.axial_n, check.shear_n, check.moment_nm] {
                                    ui.label(format!("{:.2}", value / 1000.0));
                                }
                                ratio(ui, check.aisc.interaction_ratio);
                                ratio(ui, check.aisc.shear_ratio);
                                ui.label(&check.aisc.governing_clause);
                                ui.end_row();
                            }
                        }
                    });
            });
        ui.add_space(12.0);
        egui::CollapsingHeader::new("Support reactions · global axes").show(ui, |ui| {
            ui.label("Reactions act on the frame. Actions on the foundation have opposite signs. Positive X is right; positive Y is up.");
            egui::ScrollArea::both().id_salt("reaction_results").max_height(250.0).show(ui, |ui| {
                egui::Grid::new("reaction_grid").striped(true).show(ui, |ui| {
                    header(ui,&["Frame","Combination","Type","Support","Rx · kN","Ry · kN","Mz · kN·m"]);
                    for frame in &run.frames {
                        if !format!("{} {}",frame.frame_label,frame.combination).to_lowercase().contains(&filter) {continue;}
                        for (name,reaction) in [("Left",frame.solution.reaction.first()),("Right",frame.solution.reaction.last())] {
                            if let Some(reaction) = reaction {
                                ui.label(&frame.frame_label);ui.label(&frame.combination);
                                ui.label(if frame.is_serviceability {"Service"} else {"Strength"});ui.label(name);
                                for value in reaction {ui.label(format!("{:.2}",value/1000.0));} ui.end_row();
                            }
                        }
                    }
                });
            });
        });
        egui::CollapsingHeader::new("Serviceability displacements").show(ui, |ui| {
            egui::Grid::new("displacement_grid")
                .striped(true)
                .show(ui, |ui| {
                    header(
                        ui,
                        &["Frame", "Combination", "Horizontal · mm", "Vertical · mm"],
                    );
                    for frame in run.frames.iter().filter(|f| f.is_serviceability) {
                        ui.label(&frame.frame_label);
                        ui.label(&frame.combination);
                        ui.label(format!("{:.2}", frame.max_drift_x_m * 1000.0));
                        ui.label(format!("{:.2}", frame.max_vertical_m * 1000.0));
                        ui.end_row();
                    }
                });
        });
    }

    pub(super) fn draw_connection_results(&mut self, ui: &mut egui::Ui) {
        ui.heading("Connections");
        ui.horizontal(|ui| {
            ui.label("Anchor supply:");
            ui.selectable_value(
                &mut self.project.anchor_scope,
                AnchorSupplyScope::ByManufacturer,
                "Manufacturer",
            );
            ui.selectable_value(
                &mut self.project.anchor_scope,
                AnchorSupplyScope::ByOthers,
                "Others",
            );
        });
        if !self.results_available(ui) {
            return;
        }
        let run = self.run.as_ref().unwrap();
        ui.label("Moment end plates · calculated dimensions");
        egui::Grid::new("endplate_results")
            .striped(true)
            .show(ui, |ui| {
                header(
                    ui,
                    &[
                        "Location",
                        "Bolt",
                        "Count",
                        "W × H × t · mm",
                        "Bolt ratio",
                        "Plate ratio",
                        "Clause",
                    ],
                );
                for plate in &run.detail.end_plates {
                    ui.label(&plate.location);
                    ui.label(&plate.bolt_id);
                    ui.label(plate.bolt_count.to_string());
                    ui.label(format!(
                        "{:.0} × {:.0} × {:.1}",
                        plate.plate_width_m * 1000.0,
                        plate.plate_height_m * 1000.0,
                        plate.plate_thickness_m * 1000.0
                    ));
                    ratio(ui, plate.bolt_utilization);
                    ratio(ui, plate.plate_utilization);
                    ui.label(&plate.governing_clause);
                    ui.end_row();
                }
            });
        ui.add_space(16.0);
        ui.label("Column base plates");
        egui::Grid::new("baseplate_results")
            .striped(true)
            .show(ui, |ui| {
                header(
                    ui,
                    &[
                        "Location",
                        "Anchor",
                        "Count",
                        "W × L × t · mm",
                        "Anchor ratio",
                        "Plate ratio",
                    ],
                );
                for plate in &run.detail.base_plates {
                    ui.label(&plate.location);
                    ui.label(&plate.anchor_id);
                    ui.label(plate.anchor_count.to_string());
                    ui.label(format!(
                        "{:.0} × {:.0} × {:.1}",
                        plate.plate_width_m * 1000.0,
                        plate.plate_length_m * 1000.0,
                        plate.plate_thickness_m * 1000.0
                    ));
                    ratio(ui, plate.anchor_utilization);
                    ratio(ui, plate.plate_utilization);
                    ui.end_row();
                }
            });
    }

    pub(super) fn draw_bom_results(&mut self, ui: &mut egui::Ui) {
        ui.heading("Bill of materials");
        if !self.results_available(ui) {
            return;
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.bom_filter)
                .hint_text("Filter mark, category or description"),
        );
        let run = self.run.as_ref().unwrap();
        let sys = self.project.unit_system;
        let mass_label = match sys {
            UnitSystem::MetricSI => "kg",
            UnitSystem::ImperialUS => "lb",
        };
        let mass_factor = match sys {
            UnitSystem::MetricSI => 1.0,
            UnitSystem::ImperialUS => 2.204_622_621_85,
        };
        ui.label(format!(
            "{} marks · {} pieces · {:.1} {mass_label}",
            run.bom.len(),
            run.bom.iter().map(|l| l.count).sum::<usize>(),
            run.steel_mass_kg() * mass_factor
        ));
        let filter = self.bom_filter.to_lowercase();
        let len_header = format!("Length each · {}", sys.length_unit());
        let mass_header = format!("Total mass · {mass_label}");
        egui::ScrollArea::both()
            .id_salt("bom_results")
            .show(ui, |ui| {
                egui::Grid::new("bom_grid").striped(true).show(ui, |ui| {
                    header(
                        ui,
                        &[
                            "Mark",
                            "Category",
                            "Quantity",
                            &len_header,
                            &mass_header,
                            "Finish",
                            "Description",
                        ],
                    );
                    for line in &run.bom {
                        if !format!("{} {} {}", line.mark, line.category, line.description)
                            .to_lowercase()
                            .contains(&filter)
                        {
                            continue;
                        }
                        ui.label(&line.mark);
                        ui.label(&line.category);
                        ui.label(line.count.to_string());
                        ui.label(format!(
                            "{:.3}",
                            Length::from_m(line.length_each_m).in_system(sys)
                        ));
                        ui.label(format!("{:.2}", line.total_mass_kg * mass_factor));
                        ui.label(&line.finish_code);
                        ui.label(&line.description);
                        ui.end_row();
                    }
                });
            });
    }

    pub(super) fn draw_issue_results(&mut self, ui: &mut egui::Ui) {
        ui.heading("Checks & issues");
        if !self.results_available(ui) {
            return;
        }
        let run = self.run.as_ref().unwrap();
        ui.label(format!(
            "{} QA findings · {} database findings · {} clashes",
            run.qa_findings.len(),
            run.db_issues.len(),
            run.detail.clashes.len()
        ));
        for finding in &run.qa_findings {
            ui.group(|ui| {
                ui.label(finding);
            });
        }
        for finding in &run.db_issues {
            ui.label(format!(
                "{:?} · {} · {} · {}",
                finding.severity, finding.rule_id, finding.record_id, finding.actual
            ));
        }
        ui.separator();
        egui::Grid::new("clash_results")
            .striped(true)
            .show(ui, |ui| {
                header(ui, &["ID", "Severity", "Part A", "Part B", "Description"]);
                for clash in &run.detail.clashes {
                    ui.label(&clash.clash_id);
                    ui.label(&clash.severity);
                    ui.label(&clash.part_a);
                    ui.label(&clash.part_b);
                    ui.label(&clash.description);
                    ui.end_row();
                }
            });
        ui.add_space(12.0);
        egui::CollapsingHeader::new("BOM reconciliation").show(ui, |ui| {
            egui::Grid::new("bomcheck_results")
                .striped(true)
                .show(ui, |ui| {
                    header(ui, &["Mark", "Location", "Count", "Status"]);
                    for line in &run.detail.bomcheck {
                        ui.label(&line.mark);
                        ui.label(&line.location_tag);
                        ui.label(line.count.to_string());
                        ui.label(&line.status);
                        ui.end_row();
                    }
                });
        });
    }
}
