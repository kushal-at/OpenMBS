use super::*;

impl App {
    pub(super) fn draw_wizard_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut apply_preset = false;
        let presets = BuildingSpec::presets();

        egui::Window::new("New Metal Building Project Wizard")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([880.0, 620.0])
            .show(ctx, |ui| {
                ui.heading("Select a Pre-Engineered Building Template or Enter Custom Geometry");
                ui.label(
                    "OpenMBS auto-configures structural members, loads, and detailing standards.",
                );
                ui.separator();

                ui.label(RichText::new("Step 1: Choose Flagship Template").strong());
                ui.horizontal_wrapped(|ui| {
                    for (idx, &(_id, title, desc, ref spec)) in presets.iter().enumerate() {
                        let selected = self.wizard_preset_idx == idx;
                        let card_color = if selected {
                            Color32::from_rgb(219, 234, 254)
                        } else {
                            Color32::from_rgb(248, 250, 252)
                        };
                        let border_color = if selected {
                            workspace::LINK
                        } else {
                            Color32::from_rgb(203, 213, 225)
                        };
                        egui::Frame::NONE
                            .fill(card_color)
                            .stroke(Stroke::new(
                                if selected { 2.0_f32 } else { 1.0_f32 },
                                border_color,
                            ))
                            .corner_radius(6.0)
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.set_width(155.0);
                                ui.set_height(140.0);
                                if ui
                                    .selectable_label(
                                        selected,
                                        RichText::new(title).strong().size(12.0),
                                    )
                                    .clicked()
                                {
                                    self.wizard_preset_idx = idx;
                                    self.wizard_width_ft = spec.width_m * 3.28084;
                                    self.wizard_length_ft = spec.total_length_m() * 3.28084;
                                    self.wizard_eave_ft = spec.left_eave_m * 3.28084;
                                }
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(desc)
                                        .size(10.0)
                                        .color(Color32::from_rgb(71, 85, 105)),
                                );
                            });
                    }
                });

                ui.separator();
                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Step 2: Customer & CRM Identification").strong());
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Project Name:");
                            ui.text_edit_singleline(&mut self.wizard_name);
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Customer:");
                            ui.text_edit_singleline(&mut self.wizard_customer);
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("US ZIP Code:");
                            ui.text_edit_singleline(&mut self.wizard_zip);
                            if let Some((city, _snow, _wind, _exp)) =
                                lookup_us_climate_zip(&self.wizard_zip)
                            {
                                ui.colored_label(workspace::SUCCESS, format!(" {city}"));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Quick Cities:");
                            for (zip, name) in [
                                ("60601", "Chicago"),
                                ("77001", "Houston"),
                                ("80202", "Denver"),
                                ("33101", "Miami"),
                                ("98101", "Seattle"),
                            ] {
                                if ui.small_button(name).clicked() {
                                    self.wizard_zip = zip.into();
                                }
                            }
                        });
                    });

                    cols[1].group(|ui| {
                        ui.label(
                            RichText::new("Step 3: Geometry & Dimensions (Imperial)").strong(),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Width (ft):");
                            ui.add(
                                egui::Slider::new(&mut self.wizard_width_ft, 20.0..=200.0)
                                    .step_by(5.0),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Length (ft):");
                            ui.add(
                                egui::Slider::new(&mut self.wizard_length_ft, 30.0..=500.0)
                                    .step_by(10.0),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Eave Height (ft):");
                            ui.add(
                                egui::Slider::new(&mut self.wizard_eave_ft, 10.0..=45.0)
                                    .step_by(2.0),
                            );
                        });
                        let est_area_sqft = self.wizard_width_ft * self.wizard_length_ft;
                        ui.label(format!(
                            "Estimated Enclosed Area: {:.0} sq ft ({:.1} m²)",
                            est_area_sqft,
                            est_area_sqft * 0.092903
                        ));
                    });
                });

                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(
                            RichText::new("Create Building & Open Workspace")
                                .strong()
                                .color(workspace::SUCCESS)
                                .size(14.0),
                        )
                        .clicked()
                    {
                        apply_preset = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });

        if apply_preset {
            if let Some((_, _, _, spec)) = presets.get(self.wizard_preset_idx) {
                let mut bld = spec.clone();
                let new_w_m = self.wizard_width_ft * 0.3048;
                let new_len_m = self.wizard_length_ft * 0.3048;
                let new_eave_m = self.wizard_eave_ft * 0.3048;

                bld.width_m = new_w_m;
                bld.ridge_x_m = new_w_m / 2.0;
                bld.left_eave_m = new_eave_m;
                bld.right_eave_m = new_eave_m;
                if spec.ridge_x_m > 0.0 {
                    bld.ridge_height_m = new_eave_m
                        + (new_w_m / 2.0) * (spec.ridge_height_m - spec.left_eave_m)
                            / spec.ridge_x_m;
                }

                let cur_len = bld.total_length_m();
                if cur_len > 0.0 {
                    let factor = new_len_m / cur_len;
                    for bay in &mut bld.bay_lengths_m {
                        *bay *= factor;
                    }
                }

                let mut project = EngineeringProject::default();
                apply_user_preferences(&mut project);
                if let Some((_, snow, wind, exp)) = lookup_us_climate_zip(&self.wizard_zip) {
                    project.hazard.ground_snow_pg_kpa = snow;
                    project.hazard.wind_speed_mps = wind;
                    project.hazard.wind_exposure = exp;
                }

                project.name = self.wizard_name.clone();
                project.customer = self.wizard_customer.clone();
                project.building = bld.clone();
                project.buildings = vec![BuildingEntry {
                    id: "BLD-001".into(),
                    name: self.wizard_name.clone(),
                    position_m: [0.0; 3],
                    rotation_deg: 0.0,
                    building: bld,
                }];
                project.quotations.clear();
                project.work_orders.clear();
                project.shipments.clear();
                if let Err(error) = project.building.validate() {
                    self.message = format!("Template geometry needs correction: {error}");
                    return;
                }
                self.install_document(project, None);
                self.message = format!(
                    "Project '{}' created successfully from template.",
                    self.project.name
                );
            }
            self.show_wizard = false;
        } else if close {
            self.show_wizard = false;
        }
    }

    pub(super) fn draw_solve_summary_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut goto_cad = false;
        let mut goto_costing = false;

        let Some(run) = &self.run else {
            self.show_solve_summary = false;
            return;
        };

        egui::Window::new("PEB Structural Synthesis Results Summary")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([640.0, 420.0])
            .show(ctx, |ui| {
                let passed = run.max_aisc_ratio <= 1.0;
                let status_color = if passed {
                    workspace::SUCCESS
                } else {
                    workspace::ERROR
                };
                let status_text = if passed {
                    "STRUCTURAL DESIGN CODE COMPLIANT (AISC 360-16 / AISI S100)"
                } else {
                    "STRUCTURAL OVERSTRESS DETECTED (Unity > 1.000)"
                };

                ui.label(
                    RichText::new(status_text)
                        .strong()
                        .size(15.0)
                        .color(status_color),
                );
                ui.separator();

                ui.columns(2, |cols| {
                    cols[0].group(|ui| {
                        ui.label(RichText::new("Structural Performance").strong());
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Governing AISC Unity:");
                            ui.colored_label(status_color, format!("{:.3}", run.max_aisc_ratio));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Max Lateral Eave Drift:");
                            let d_val = if run.max_drift_ratio > 1e-9 {
                                200.0 / run.max_drift_ratio
                            } else {
                                10000.0
                            };
                            ui.label(format!("H / {:.0}", d_val));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("P-Delta Second-Order:");
                            ui.label(if self.project.second_order_pdelta {
                                "Enabled (5-pt Gauss)"
                            } else {
                                "First-Order Linear"
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Column Profile:");
                            ui.label(&self.project.column_section_id);
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Rafter Profile:");
                            ui.label(&self.project.rafter_section_id);
                        });
                    });

                    cols[1].group(|ui| {
                        ui.label(RichText::new("Commercial & Shipping Rollup").strong());
                        let total_wt_kg: f64 = run.bom.iter().map(|item| item.total_mass_kg).sum();
                        let total_wt_lbs = total_wt_kg * 2.20462;
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Total Steel Weight:");
                            ui.label(format!("{:.1} lbs ({:.0} kg)", total_wt_lbs, total_wt_kg));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Flatbed Trailers Required:");
                            let n_trailers = self
                                .project
                                .shipments
                                .len()
                                .max((total_wt_kg / 20_000.0).ceil() as usize);
                            ui.label(format!("{} Trailer(s) (48-ft standard)", n_trailers));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Base Cost Buildup:");
                            ui.label(format!(
                                "{} {:.2}",
                                self.project.base_rates.currency,
                                run.total_minor as f64 / 100.0
                            ));
                        });
                        if let Some(q) = self.project.quotations.first() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Firm Fixed Price:");
                                ui.colored_label(
                                    workspace::WARNING,
                                    format!(
                                        "{} {:.2}",
                                        self.project.base_rates.currency,
                                        q.selling_price_cents as f64 / 100.0
                                    ),
                                );
                            });
                        }
                    });
                });

                ui.separator();
                ui.label(RichText::new("Executive Deliverables Ready for Inspection:").strong());
                ui.label("• Foundation Anchor Bolt Setting Plan (Sheet E1)");
                ui.label("• Rigid Frame Shop Assembly Drawing (Sheet RF1)");
                ui.label("• Roof & Wall Framing Erection Plan (Sheet ER1)");
                ui.label("• Full 4-Tier Commercial Quotation Proposal");

                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(
                            RichText::new("View Vector CAD Drawings")
                                .strong()
                                .color(workspace::LINK),
                        )
                        .clicked()
                    {
                        goto_cad = true;
                    }
                    if ui
                        .button(
                            RichText::new("View 4-Tier Proposal")
                                .strong()
                                .color(workspace::WARNING),
                        )
                        .clicked()
                    {
                        goto_costing = true;
                    }
                    if ui.button("Dismiss").clicked() {
                        close = true;
                    }
                });
            });

        if goto_cad {
            self.active_tab = MbsTab::DrawingSheets;
            self.view_mode = ViewportMode::CADViewer2D;
            self.show_solve_summary = false;
        } else if goto_costing {
            self.active_tab = MbsTab::Costing;
            self.show_solve_summary = false;
        } else if close {
            self.show_solve_summary = false;
        }
    }
}
