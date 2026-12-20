use super::*;

impl App {
    pub(super) fn remove_opening(&mut self, index: usize) -> bool {
        if index >= self.project.building.openings.len() {
            return false;
        }
        let removed = self.project.building.openings.remove(index);
        if self.selected_opening.as_deref() == Some(&removed.id) {
            self.selected_opening = None;
        }
        true
    }
    pub(super) fn draw_tab_content(&mut self, ui: &mut egui::Ui) {
        let sys = self.project.unit_system;
        match self.active_tab {
            MbsTab::Dashboard => self.draw_overview(ui),

            MbsTab::Projects => {
                ui.heading("Projects & Multi-Building Coordination");
                ui.label("Manage project details, customer CRM, and multiple buildings.");
                ui.separator();

                ui.group(|ui| {
                    ui.label(RichText::new("Customer & Project CRM").strong());
                    let c = &mut self.project.customer_info;
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Company:");
                        ui.text_edit_singleline(&mut c.company_name);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Contact Person:");
                        ui.text_edit_singleline(&mut c.contact_person);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Email:");
                        ui.text_edit_singleline(&mut c.email);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Phone:");
                        ui.text_edit_singleline(&mut c.phone);
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Delivery Address:");
                        ui.text_edit_singleline(&mut c.delivery_address);
                    });
                });

                ui.separator();
                ui.label(RichText::new("Buildings in this Project:").strong());
                if ui.button("Analyze & Export All Buildings").clicked()
                    && let Some(parent) = rfd::FileDialog::new().pick_folder()
                {
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis();
                    let path = parent.join(format!("openmbs-project-{stamp}"));
                    if self.export_job.is_none() {
                        self.export_job =
                            Some(jobs::ExportJob::spawn(self.project.clone(), None, path));
                        self.message = "Analyzing and exporting the project snapshot…".into();
                    } else {
                        self.message = "An export is already running.".into();
                    }
                }
                ui.small("Project analysis treats buildings independently; adjacent loads are not transferred.");
                let mut switch_to = None;
                for (idx, bld) in self.project.buildings.iter().enumerate() {
                    let is_active = idx == self.project.active_building_index;
                    ui.horizontal_wrapped(|ui| {
                        let text = format!(
                            "{} — {} ({:.1}m x {:.1}m)",
                            bld.id,
                            bld.name,
                            bld.building.width_m,
                            bld.building.total_length_m()
                        );
                        if is_active {
                            ui.colored_label(workspace::LINK, format!("▶ {text} (ACTIVE)"));
                        } else {
                            ui.label(text);
                            if ui.button("Activate").clicked() {
                                switch_to = Some(idx);
                            }
                        }
                    });
                }
                if let Some(idx) = switch_to {
                    match self.project.activate_building(idx) {
                        Ok(()) => {
                            self.target_length_m = self.project.building.total_length_m();
                            self.process();
                        }
                        Err(error) => self.message = error,
                    }
                }

                if ui.button("+ Add New Building to Project").clicked() {
                    let next_num = self.project.buildings.len() + 1;
                    self.project.buildings.push(BuildingEntry {
                        id: format!("BLD-00{next_num}"),
                        name: format!("Building Annex #{next_num}"),
                        position_m: [((next_num - 1) as f64) * 35.0, 0.0, 0.0],
                        rotation_deg: 0.0,
                        building: BuildingSpec::default(),
                    });
                }

                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Lifecycle Stage:");
                    egui::ComboBox::from_id_salt("lifecycle_stage_cb")
                        .selected_text(format!("{:?}", self.project.lifecycle_stage))
                        .show_ui(ui, |ui| {
                            for stage in [
                                ProjectLifecycleStage::Inquiry,
                                ProjectLifecycleStage::BuildingConfiguration,
                                ProjectLifecycleStage::EngineeringReview,
                                ProjectLifecycleStage::Detailing,
                                ProjectLifecycleStage::EstimationQuotation,
                                ProjectLifecycleStage::OrderApproved,
                                ProjectLifecycleStage::Manufacturing,
                                ProjectLifecycleStage::ShippingDispatch,
                                ProjectLifecycleStage::Completed,
                            ] {
                                ui.selectable_value(
                                    &mut self.project.lifecycle_stage,
                                    stage,
                                    format!("{stage:?}"),
                                );
                            }
                        });
                });
            }

            MbsTab::Shape => {
                ui.heading("Building Geometry");
                ui.label("Project Name:");
                ui.text_edit_singleline(&mut self.project.name);
                ui.label("Site Location:");
                ui.text_edit_singleline(&mut self.project.site);
                ui.separator();

                ui.label("Quick Geometry Presets:");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Standard 80x120 ft").clicked() {
                        self.project.building.width_m = 24.384;
                        self.project.building.bay_lengths_m = vec![6.096; 6];
                        self.project.building.left_eave_m = 6.096;
                        self.project.building.right_eave_m = 6.096;
                        self.project.building.ridge_x_m = 12.192;
                        self.project.building.ridge_height_m = 7.112;
                    }
                    if ui.button("Single Slope 60x100 ft").clicked() {
                        self.project.building.width_m = 18.288;
                        self.project.building.bay_lengths_m = vec![6.096; 5];
                        self.project.building.left_eave_m = 4.876;
                        self.project.building.right_eave_m = 6.705;
                        self.project.building.ridge_x_m = 18.288;
                        self.project.building.ridge_height_m = 6.705;
                    }
                    if ui.button("Warehouse 100x200 ft").clicked() {
                        self.project.building.width_m = 30.48;
                        self.project.building.bay_lengths_m = vec![7.62; 8];
                        self.project.building.left_eave_m = 7.62;
                        self.project.building.right_eave_m = 7.62;
                        self.project.building.ridge_x_m = 15.24;
                        self.project.building.ridge_height_m = 8.89;
                    }
                });
                ui.separator();

                let b = &mut self.project.building;
                num_m_field(
                    ui,
                    "Building Width (Transverse Span)",
                    &mut b.width_m,
                    sys,
                    2.0..=200.0,
                );
                num_m_field(
                    ui,
                    "Left Sidewall Eave Height",
                    &mut b.left_eave_m,
                    sys,
                    2.0..=50.0,
                );
                num_m_field(
                    ui,
                    "Right Sidewall Eave Height",
                    &mut b.right_eave_m,
                    sys,
                    2.0..=50.0,
                );
                num_m_field(
                    ui,
                    "Peak Offset (Ridge X from Left)",
                    &mut b.ridge_x_m,
                    sys,
                    0.5..=199.5,
                );
                num_m_field(
                    ui,
                    "Peak / Ridge Elevation",
                    &mut b.ridge_height_m,
                    sys,
                    2.0..=60.0,
                );

                let slope = if b.ridge_x_m > 0.0 {
                    (b.ridge_height_m - b.left_eave_m) / b.ridge_x_m
                } else {
                    0.0
                };
                ui.label(format!(
                    "Calculated Roof Slope: {:.4} ({:.2} : 12 in US)",
                    slope,
                    slope * 12.0
                ));
                ui.checkbox(
                    &mut b.fixed_bases,
                    "Fixed Base Plate Foundation (Rigid Moment Base)",
                );

                ui.separator();
                ui.label("Endwall Configuration:");
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        &mut b.endwall_type,
                        EndwallType::PostAndBeam,
                        "Post-and-Beam Endwall",
                    );
                    ui.selectable_value(
                        &mut b.endwall_type,
                        EndwallType::ExpandableRigidFrame,
                        "Expandable Rigid Frame",
                    );
                });
            }

            MbsTab::BaySpacing => {
                ui.heading("Bay Spacing / Grid Lines");
                let b = &mut self.project.building;
                let n_bays = b.bay_lengths_m.len();
                let current_sum: f64 = b.bay_lengths_m.iter().sum();
                let delta = self.target_length_m - current_sum;

                // Live status banner & Remaining Distance indicator (MBS UI-0004)
                ui.group(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Target Building Length:").strong());
                        num_m_field(ui, "", &mut self.target_length_m, sys, 2.0..=1000.0);
                        ui.label(format!("({:.1} ft)", self.target_length_m * 3.28084));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "Current Sum of Defined Bays: {:.3} m ({})",
                            current_sum,
                            format_ft_in(Length::from_m(current_sum))
                        ));
                    });

                    if delta.abs() < 1e-4 {
                        ui.colored_label(
                            workspace::SUCCESS,
                            format!(
                                " BALANCED: All {} bays span target length (Remaining = 0.000 m / 0'-0\")",
                                n_bays
                            ),
                        );
                    } else if delta > 0.0 {
                        ui.colored_label(
                            Color32::from_rgb(251, 146, 60),
                            format!(
                                " UNALLOCATED DISTANCE: Δ = +{:.3} m ({}) unassigned",
                                delta,
                                format_ft_in(Length::from_m(delta))
                            ),
                        );
                    } else {
                        ui.colored_label(
                            workspace::ERROR,
                            format!(
                                " OVER-ALLOCATED: Bays exceed target length by Δ = {:.3} m ({})",
                                -delta,
                                format_ft_in(Length::from_m(-delta))
                            ),
                        );
                    }

                    // 1-Click Auto-Balance Action Buttons
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(" Auto-Divide Evenly").clicked() && n_bays > 0 {
                            let avg = self.target_length_m / n_bays as f64;
                            b.bay_lengths_m.fill(avg);
                        }
                        if ui.button(" Snap Remaining to Last Bay").clicked()
                            && let Some(last) = b.bay_lengths_m.last_mut()
                        {
                            *last = (*last + delta).max(1.0);
                        }
                        if n_bays >= 3 && ui.button(" Equalize Interior Bays").clicked() {
                            let end_bays = b.bay_lengths_m[0] + b.bay_lengths_m[n_bays - 1];
                            let rem = (self.target_length_m - end_bays).max(1.0);
                            let int_bay = rem / (n_bays - 2) as f64;
                            for bay in b.bay_lengths_m.iter_mut().take(n_bays - 1).skip(1) {
                                *bay = int_bay;
                            }
                        }
                        if ui.button(" Set Target = Current Bays").clicked() {
                            self.target_length_m = current_sum;
                        }
                    });
                });

                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ Add Bay").clicked() {
                        b.bay_lengths_m.push(6.0);
                    }
                    if n_bays > 1 && ui.button("- Remove Bay").clicked() {
                        b.bay_lengths_m.pop();
                    }
                });
                ui.separator();

                ui.label("Bay Lengths (Y-Direction Spacing - Click to Highlight in 3D):");
                let mut remove_bay = None;
                for i in 0..b.bay_lengths_m.len() {
                    let is_selected = self.selected_bay == Some(i);
                    let row_fill = if is_selected {
                        Color32::from_rgb(219, 234, 254)
                    } else {
                        Color32::TRANSPARENT
                    };

                    egui::Frame::NONE
                        .fill(row_fill)
                        .corner_radius(4.0)
                        .inner_margin(4.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let bay_btn = ui.selectable_label(
                                    is_selected,
                                    format!("Bay {} (FL{} -> FL{})", i + 1, i + 1, i + 2),
                                );
                                if bay_btn.clicked() {
                                    self.selected_bay = if is_selected { None } else { Some(i) };
                                }
                                let val = &mut b.bay_lengths_m[i];
                                num_m_field(ui, "", val, sys, 1.0..=30.0);
                                if is_selected {
                                    ui.colored_label(workspace::LINK, " Active in 3D");
                                }
                                if b.bay_lengths_m.len() > 1 && ui.button("Delete").clicked() {
                                    remove_bay = Some(i);
                                }
                            });
                        });
                }
                if let Some(i) = remove_bay {
                    b.bay_lengths_m.remove(i);
                    if self.selected_bay == Some(i) {
                        self.selected_bay = None;
                    }
                }

                ui.separator();
                ui.label("Sidewall & Roof Diagonal X-Braced Bays:");
                for i in 0..b.bay_lengths_m.len() {
                    let mut is_braced = b.braced_bays.contains(&i);
                    if ui
                        .checkbox(
                            &mut is_braced,
                            format!("Bay {} (FL{} - FL{}) X-Braced", i + 1, i + 1, i + 2),
                        )
                        .changed()
                    {
                        if is_braced {
                            b.braced_bays.push(i);
                            b.braced_bays.sort_unstable();
                        } else {
                            b.braced_bays.retain(|&x| x != i);
                        }
                    }
                }
            }

            MbsTab::RigidFrames => {
                ui.heading("Rigid Frames & Primary Framing");
                ui.label("Tapered built-up 3-plate welded I-sections and AISC auto-sizing.");
                ui.separator();

                let db = &self.project.database;
                let col_id = &mut self.project.column_section_id;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Exterior Column Section:");
                    egui::ComboBox::from_id_salt("col_section_combo")
                        .selected_text(col_id.clone())
                        .show_ui(ui, |ui| {
                            for sec in &db.built_up_sections {
                                ui.selectable_value(
                                    col_id,
                                    sec.id.clone(),
                                    format!(
                                        "{} (d={:.0}-{:.0}mm)",
                                        sec.id,
                                        sec.depth_start_m * 1000.0,
                                        sec.depth_end_m * 1000.0
                                    ),
                                );
                            }
                        });
                });

                let raf_id = &mut self.project.rafter_section_id;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Roof Rafter Section:");
                    egui::ComboBox::from_id_salt("raf_section_combo")
                        .selected_text(raf_id.clone())
                        .show_ui(ui, |ui| {
                            for sec in &db.built_up_sections {
                                ui.selectable_value(
                                    raf_id,
                                    sec.id.clone(),
                                    format!(
                                        "{} (d={:.0}-{:.0}mm)",
                                        sec.id,
                                        sec.depth_start_m * 1000.0,
                                        sec.depth_end_m * 1000.0
                                    ),
                                );
                            }
                        });
                });

                ui.checkbox(
                    &mut self.project.second_order_pdelta,
                    "Include 2nd-Order P-Delta Geometric Stiffness",
                );
                ui.checkbox(
                    &mut self.project.direct_analysis,
                    "AISC Ch. C Direct Analysis (0.8E + 0.002 Notional Loads)",
                );
                ui.label(
                    RichText::new(format!(
                        "Solver Kernel: {}",
                        openmbs_core::solver::solver_backend_info()
                    ))
                    .size(11.0)
                    .color(workspace::LINK),
                );

                ui.separator();
                if ui
                    .button(
                        RichText::new(" Run 1-Click Discrete Auto-Sizer")
                            .strong()
                            .color(workspace::LINK),
                    )
                    .clicked()
                {
                    self.auto_size();
                }

                if let Some(r) = self.current_run() {
                    ui.separator();
                    ui.label(RichText::new("AISC 360-16 Stress Ratios:").strong());
                    let governing = r
                        .frames
                        .iter()
                        .filter(|f| !f.is_serviceability)
                        .flat_map(|f| {
                            f.member_checks.iter().map(move |c| {
                                (
                                    f.frame_label.as_str(),
                                    f.combination.as_str(),
                                    c.member.as_str(),
                                    c.governing_xi,
                                    c.aisc.interaction_ratio.max(c.aisc.shear_ratio),
                                )
                            })
                        })
                        .max_by(|a, b| a.4.total_cmp(&b.4));
                    if let Some((fl, combo, member, xi, ratio)) = governing {
                        ui.label(format!("Governing Load Combination: {combo} ({fl})"));
                        ui.label(format!(
                            "Max Unity Ratio: {ratio:.3} ({member} @ xi={xi:.2})"
                        ));
                    } else {
                        ui.label(format!("Max Unity Ratio: {:.3}", r.max_aisc_ratio));
                    }
                    let drift_denom = if r.max_drift_ratio > 1e-9 {
                        format!("H/{:.0}", 200.0 / r.max_drift_ratio)
                    } else {
                        "negligible".into()
                    };
                    ui.label(format!("Lateral Sway Drift: {drift_denom}"));
                }
            }

            MbsTab::SecondaryFraming => {
                ui.heading("Secondary Framing (Purlins, Girts & Bracing)");
                ui.label("Cold-formed Z/C purlins, girts, eave struts, sag rods & flange braces.");
                ui.separator();

                let b = &mut self.project.building;
                num_m_field(
                    ui,
                    "Roof Purlin Spacing",
                    &mut b.purlin_spacing_m,
                    sys,
                    0.5..=3.0,
                );
                num_m_field(
                    ui,
                    "Continuous Purlin Lap Length",
                    &mut b.purlin_lap_m,
                    sys,
                    0.1..=1.5,
                );
                num_m_field(
                    ui,
                    "Wall Girt Spacing",
                    &mut b.girt_spacing_m,
                    sys,
                    0.5..=3.0,
                );
                num_m_field(
                    ui,
                    "Flange Brace Spacing along Rafter",
                    &mut b.flange_brace_spacing_m,
                    sys,
                    1.0..=6.0,
                );

                ui.separator();
                let db = &self.project.database;
                let purlin_id = &mut self.project.purlin_profile_id;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Cold-Formed Profile:");
                    egui::ComboBox::from_id_salt("purlin_profile_cb")
                        .selected_text(purlin_id.clone())
                        .show_ui(ui, |ui| {
                            for prof in &db.cold_formed_profiles {
                                ui.selectable_value(
                                    purlin_id,
                                    prof.id.clone(),
                                    format!("{} (t={:.2}mm)", prof.id, prof.thickness_m * 1000.0),
                                );
                            }
                        });
                });
            }

            MbsTab::FeaturesCranes => {
                ui.heading("Features: Mezzanines, Canopies & Cranes");
                let b = &mut self.project.building;

                ui.collapsing("Mezzanines & Floor Systems", |ui| {
                    if ui.button("+ Add Mezzanine").clicked() {
                        b.mezzanines.push(MezzanineSpec {
                            id: format!("MZ{}", b.mezzanines.len() + 1),
                            elevation_m: 3.5,
                            bay_start: 0,
                            bay_count: b.bay_lengths_m.len().min(2),
                            width_m: b.width_m / 2.0,
                            live_load_kpa: 4.8, // 100 psf
                            beam_spacing_m: 6.0,
                            joist_spacing_m: 1.5,
                            deck_type: "1.5 B-Deck + 4in Concrete".into(),
                        });
                    }
                    let mut remove_mz = None;
                    for (i, mz) in b.mezzanines.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&mz.id);
                            num_m_field(ui, "Elev", &mut mz.elevation_m, sys, 1.0..=15.0);
                            num_m_field(ui, "Width", &mut mz.width_m, sys, 1.0..=100.0);
                            if ui.button("Remove").clicked() {
                                remove_mz = Some(i);
                            }
                        });
                    }
                    if let Some(idx) = remove_mz {
                        b.mezzanines.remove(idx);
                    }
                });

                ui.collapsing("Lean-To Attachments", |ui| {
                    if ui.button("+ Add Lean-To").clicked() {
                        b.lean_tos.push(LeanToSpec {
                            id: format!("LT{}", b.lean_tos.len() + 1),
                            wall: WallSide::LeftSidewall,
                            span_m: 6.0,
                            eave_height_m: 4.5,
                            slope: 0.08,
                            bay_start: 0,
                            bay_count: b.bay_lengths_m.len().min(4),
                        });
                    }
                    let mut remove_lt = None;
                    for (i, lt) in b.lean_tos.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&lt.id);
                            num_m_field(ui, "Span", &mut lt.span_m, sys, 1.0..=30.0);
                            num_m_field(ui, "Eave", &mut lt.eave_height_m, sys, 1.0..=20.0);
                            if ui.button("Remove").clicked() {
                                remove_lt = Some(i);
                            }
                        });
                    }
                    if let Some(idx) = remove_lt {
                        b.lean_tos.remove(idx);
                    }
                });

                ui.collapsing("Canopies & Overhangs", |ui| {
                    if ui.button("+ Add Canopy").clicked() {
                        b.canopies.push(CanopySpec {
                            id: format!("CAN{}", b.canopies.len() + 1),
                            wall: WallSide::LeftSidewall,
                            projection_m: 2.5,
                            height_m: b.left_eave_m,
                            bay_start: 0,
                            bay_count: b.bay_lengths_m.len(),
                        });
                    }
                    let mut remove_can = None;
                    for (i, can) in b.canopies.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&can.id);
                            num_m_field(ui, "Projection", &mut can.projection_m, sys, 0.5..=10.0);
                            if ui.button("Remove").clicked() {
                                remove_can = Some(i);
                            }
                        });
                    }
                    if let Some(idx) = remove_can {
                        b.canopies.remove(idx);
                    }
                });

                ui.collapsing("Overhead Bridge Cranes", |ui| {
                    if ui.button("+ Add Overhead Crane").clicked() {
                        b.cranes.push(CraneSpec {
                            id: format!("CRN{}", b.cranes.len() + 1),
                            capacity_metric_tons: 10.0,
                            runway_height_m: 5.0,
                            bracket_eccentricity_m: 0.45,
                            wheel_base_m: 3.5,
                            max_wheel_load_kn: 85.0,
                            lateral_thrust_pct: 20.0,
                        });
                    }
                    let mut remove_crn = None;
                    for (i, cr) in b.cranes.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&cr.id);
                            ui.add(
                                egui::DragValue::new(&mut cr.capacity_metric_tons)
                                    .prefix("Tons: ")
                                    .range(1.0..=100.0),
                            );
                            num_m_field(
                                ui,
                                "Runway Elev",
                                &mut cr.runway_height_m,
                                sys,
                                2.0..=30.0,
                            );
                            if ui.button("Remove").clicked() {
                                remove_crn = Some(i);
                            }
                        });
                    }
                    if let Some(idx) = remove_crn {
                        b.cranes.remove(idx);
                    }
                });
            }

            MbsTab::MiniStorage => {
                ui.heading("Mini-Storage Facility Designer");
                ui.label(
                    "Dedicated self-storage building configuration and rentable locker layout.",
                );
                ui.separator();

                let b = &mut self.project.building;
                let mut enabled = b.mini_storage.is_some();
                if ui
                    .checkbox(&mut enabled, "Enable Mini-Storage Facility Configuration")
                    .changed()
                {
                    if enabled {
                        b.mini_storage = Some(MiniStorageSpec {
                            unit_width_m: 3.048,     // 10 ft
                            unit_depth_m: 6.096,     // 20 ft
                            corridor_width_m: 1.524, // 5 ft
                            unit_type: StorageUnitType::StandardDriveUp,
                            door_type: StorageDoorType::RollUp9x7,
                            partition_sheet_gauge: 26,
                            climate_controlled: false,
                            stepped_pad_elevation_m: 0.0,
                        });
                    } else {
                        b.mini_storage = None;
                    }
                }

                let b_width = b.width_m;
                let b_total_len = b.total_length_m();
                if let Some(ref mut ms) = b.mini_storage {
                    ui.separator();
                    num_m_field(
                        ui,
                        "Individual Locker Width",
                        &mut ms.unit_width_m,
                        sys,
                        1.0..=10.0,
                    );
                    num_m_field(
                        ui,
                        "Individual Locker Depth",
                        &mut ms.unit_depth_m,
                        sys,
                        1.0..=20.0,
                    );
                    num_m_field(
                        ui,
                        "Central Corridor Width",
                        &mut ms.corridor_width_m,
                        sys,
                        0.0..=5.0,
                    );

                    ui.horizontal_wrapped(|ui| {
                        ui.label("Partition Sheet Thickness:");
                        ui.add(
                            egui::DragValue::new(&mut ms.partition_sheet_gauge)
                                .suffix(" Gauge")
                                .range(20..=29),
                        );
                    });

                    ui.checkbox(
                        &mut ms.climate_controlled,
                        "Climate-Controlled Units (Insulated Partitions)",
                    );

                    let units_x = (b_width / ms.unit_width_m.max(1.0)).floor() as usize;
                    let units_y = (b_total_len / ms.unit_depth_m.max(1.0)).floor() as usize;
                    let total_units = units_x * units_y;
                    ui.group(|ui| {
                        ui.label(
                            RichText::new("LOCKER MATRIX CAPACITY")
                                .strong()
                                .color(workspace::SUCCESS),
                        );
                        ui.label(format!(
                            "Total Rentable Storage Units: {total_units} Lockers"
                        ));
                        ui.label(format!("Grid Layout: {units_x} rows x {units_y} bays"));
                    });
                }
            }

            MbsTab::Openings => {
                ui.heading("4-Wall Framed Openings");
                let b = &mut self.project.building;

                ui.label("Add Opening Preset:");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("+ 12x14 Overhead Door").clicked() {
                        let id = format!("OHD{}", b.openings.len() + 1);
                        b.openings.push(WallOpening {
                            id,
                            wall: WallSide::LeftSidewall,
                            offset_m: 3.0,
                            sill_m: 0.0,
                            width_m: 3.658,
                            height_m: 4.267,
                            shop_framed: true,
                        });
                    }
                    if ui.button("+ 3x7 Personnel Door").clicked() {
                        let id = format!("PD{}", b.openings.len() + 1);
                        b.openings.push(WallOpening {
                            id,
                            wall: WallSide::LeftSidewall,
                            offset_m: 10.0,
                            sill_m: 0.0,
                            width_m: 0.914,
                            height_m: 2.134,
                            shop_framed: true,
                        });
                    }
                    if ui.button("+ 4x4 Window").clicked() {
                        let id = format!("WIN{}", b.openings.len() + 1);
                        b.openings.push(WallOpening {
                            id,
                            wall: WallSide::LeftSidewall,
                            offset_m: 14.0,
                            sill_m: 1.2,
                            width_m: 1.219,
                            height_m: 1.219,
                            shop_framed: true,
                        });
                    }
                });
                ui.separator();

                let mut remove_op = None;
                for (idx, op) in b.openings.iter_mut().enumerate() {
                    let is_selected = self.selected_opening.as_deref() == Some(&op.id);
                    let card_fill = if is_selected {
                        Color32::from_rgb(219, 234, 254)
                    } else {
                        Color32::from_rgb(248, 250, 252)
                    };
                    let border_color = if is_selected {
                        workspace::LINK
                    } else {
                        Color32::from_rgb(203, 213, 225)
                    };

                    egui::Frame::NONE
                        .fill(card_fill)
                        .stroke(Stroke::new(
                            if is_selected { 2.0_f32 } else { 1.0_f32 },
                            border_color,
                        ))
                        .corner_radius(6.0)
                        .inner_margin(8.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                let btn = ui.selectable_label(
                                    is_selected,
                                    RichText::new(&op.id).strong().size(13.0),
                                );
                                if btn.clicked() {
                                    self.selected_opening = if is_selected {
                                        None
                                    } else {
                                        Some(op.id.clone())
                                    };
                                }
                                if is_selected {
                                    ui.colored_label(
                                        Color32::from_rgb(251, 146, 60),
                                        " Highlighted in 3D",
                                    );
                                }
                                ui.selectable_value(
                                    &mut op.wall,
                                    WallSide::LeftSidewall,
                                    "Left Sidewall",
                                );
                                ui.selectable_value(
                                    &mut op.wall,
                                    WallSide::RightSidewall,
                                    "Right Sidewall",
                                );
                                ui.selectable_value(
                                    &mut op.wall,
                                    WallSide::FrontEndwall,
                                    "Front Endwall",
                                );
                                ui.selectable_value(
                                    &mut op.wall,
                                    WallSide::BackEndwall,
                                    "Back Endwall",
                                );
                                if ui.button("Delete").clicked() {
                                    remove_op = Some(idx);
                                }
                            });
                            ui.horizontal_wrapped(|ui| {
                                num_m_field(ui, "Offset", &mut op.offset_m, sys, 0.0..=100.0);
                                num_m_field(ui, "Sill", &mut op.sill_m, sys, 0.0..=10.0);
                            });
                            ui.horizontal_wrapped(|ui| {
                                num_m_field(ui, "Width", &mut op.width_m, sys, 0.5..=30.0);
                                num_m_field(ui, "Height", &mut op.height_m, sys, 0.5..=20.0);
                            });
                        });
                }
                if let Some(idx) = remove_op {
                    self.remove_opening(idx);
                }
            }

            MbsTab::CodesLoads => {
                ui.heading("Codes & Hazard Loads (ASCE 7-22 / AISC 360-16)");
                let h = &mut self.project.hazard;

                ui.horizontal_wrapped(|ui| match sys {
                    UnitSystem::ImperialUS => {
                        ui.label("Basic Wind Speed V (mph):");
                        let mut v_mph = Speed::from_mps(h.wind_speed_mps).mph();
                        if ui
                            .add(
                                egui::DragValue::new(&mut v_mph)
                                    .range(70.0..=220.0)
                                    .speed(1.0),
                            )
                            .changed()
                        {
                            h.wind_speed_mps = Speed::from_mph(v_mph).mps();
                        }
                    }
                    UnitSystem::MetricSI => {
                        ui.label("Basic Wind Speed V (m/s):");
                        ui.add(
                            egui::DragValue::new(&mut h.wind_speed_mps)
                                .range(30.0..=100.0)
                                .speed(0.5)
                                .max_decimals(1),
                        );
                    }
                });

                ui.horizontal_wrapped(|ui| match sys {
                    UnitSystem::ImperialUS => {
                        ui.label("Ground Snow pg (psf):");
                        let mut pg_psf = Pressure::from_kpa(h.ground_snow_pg_kpa).psf();
                        if ui
                            .add(
                                egui::DragValue::new(&mut pg_psf)
                                    .range(0.0..=120.0)
                                    .speed(1.0),
                            )
                            .changed()
                        {
                            h.ground_snow_pg_kpa = Pressure::from_psf(pg_psf).kpa();
                        }
                    }
                    UnitSystem::MetricSI => {
                        ui.label("Ground Snow pg (kPa):");
                        ui.add(
                            egui::DragValue::new(&mut h.ground_snow_pg_kpa)
                                .range(0.0..=6.0)
                                .speed(0.05)
                                .max_decimals(2),
                        );
                    }
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Wind Exposure Category:");
                    ui.selectable_value(&mut h.wind_exposure, WindExposure::B, "B (Urban)");
                    ui.selectable_value(&mut h.wind_exposure, WindExposure::C, "C (Open)");
                    ui.selectable_value(&mut h.wind_exposure, WindExposure::D, "D (Coastal)");
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Risk Category:");
                    ui.selectable_value(&mut h.risk_category, RiskCategory::I, "I");
                    ui.selectable_value(&mut h.risk_category, RiskCategory::II, "II");
                    ui.selectable_value(&mut h.risk_category, RiskCategory::III, "III");
                    ui.selectable_value(&mut h.risk_category, RiskCategory::IV, "IV");
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Design Method:");
                    ui.selectable_value(&mut h.design_method, DesignMethod::LRFD, "LRFD");
                    ui.selectable_value(&mut h.design_method, DesignMethod::ASD, "ASD");
                });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Seismic Sds (g):");
                    ui.add(
                        egui::DragValue::new(&mut h.seismic_sds)
                            .range(0.0..=2.5)
                            .speed(0.02),
                    );
                    ui.label("R:");
                    ui.add(
                        egui::DragValue::new(&mut h.seismic_r_factor)
                            .range(1.0..=8.0)
                            .speed(0.1),
                    );
                });
            }

            MbsTab::EngineeringReview => self.draw_analysis_results(ui),

            MbsTab::Detailing => self.draw_connection_results(ui),

            MbsTab::Costing => {
                ui.heading("Costing, Pricing & Multi-Tier Quotations");
                ui.label("Complete 4-tier cost buildup and quotation version comparisons.");
                ui.separator();

                let cur = self.project.base_rates.currency.clone();
                let r = &mut self.project.base_rates;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Currency:");
                    ui.text_edit_singleline(&mut r.currency);
                });
                ui.horizontal_wrapped(|ui| {
                    let mut rate = r.steel_minor_per_kg as f64 / 100.0;
                    ui.label(format!("Steel Rate ({}/kg):", r.currency));
                    if ui
                        .add(
                            egui::DragValue::new(&mut rate)
                                .range(0.50..=10.00)
                                .speed(0.05)
                                .max_decimals(2),
                        )
                        .changed()
                    {
                        r.steel_minor_per_kg = (rate * 100.0).round() as u64;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let mut rate = r.fabrication_minor_per_kg as f64 / 100.0;
                    ui.label(format!("Fabrication Rate ({}/kg):", r.currency));
                    if ui
                        .add(
                            egui::DragValue::new(&mut rate)
                                .range(0.20..=5.00)
                                .speed(0.05)
                                .max_decimals(2),
                        )
                        .changed()
                    {
                        r.fabrication_minor_per_kg = (rate * 100.0).round() as u64;
                    }
                });

                ui.separator();
                if let Some(run) = self.current_run().cloned() {
                    ui.label(
                        RichText::new("Calculated Project Cost Takeoff (Current Run):").strong(),
                    );
                    for line in &run.costs {
                        ui.label(format!(
                            "{}: {:.1} {} @ {:.2} -> {cur} {:.2} ({})",
                            line.description,
                            line.quantity,
                            line.unit,
                            line.rate_minor as f64 / 100.0,
                            line.total_minor as f64 / 100.0,
                            line.rule_trace
                        ));
                    }
                    ui.label(
                        RichText::new(format!(
                            "Subtotal: {cur} {:.2} | Markup: {cur} {:.2} | Total: {cur} {:.2}",
                            run.subtotal_minor as f64 / 100.0,
                            run.markup_minor as f64 / 100.0,
                            run.total_minor as f64 / 100.0
                        ))
                        .strong(),
                    );
                    if ui
                        .button("Generate 4-Tier Quote from Current Run")
                        .clicked()
                    {
                        self.project.quotations = generate_quotations_from_run(&self.project, &run);
                        self.message =
                            "Generated 4 live quotation tiers from the current run.".into();
                    }
                } else {
                    ui.colored_label(
                        workspace::WARNING,
                        "Run Analysis (F5) to compute itemized project costs and generate live quotations.",
                    );
                }

                ui.separator();
                ui.label(RichText::new("Quotation Proposal Records:").strong());
                if self.project.quotations.is_empty() {
                    ui.label(
                        "No quotations yet. Analyze the building and click Generate 4-Tier Quote.",
                    );
                }
                let mut toggle_approve = None;
                for (idx, q) in self.project.quotations.iter().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&q.version_id).strong().color(workspace::LINK));
                            ui.label(&q.description);
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!(
                                "Cost: {cur} {:.2}",
                                q.total_cost_cents as f64 / 100.0
                            ));
                            ui.label(format!(
                                "Selling Price: {cur} {:.2}",
                                q.selling_price_cents as f64 / 100.0
                            ));
                            ui.label(format!("Margin: {:.1}%", q.margin_pct));
                            if q.approved {
                                ui.colored_label(workspace::SUCCESS, "APPROVED");
                            }
                            if ui
                                .small_button(if q.approved { "Unapprove" } else { "Approve" })
                                .clicked()
                            {
                                toggle_approve = Some(idx);
                            }
                        });
                    });
                }
                if let Some(idx) = toggle_approve
                    && let Some(q) = self.project.quotations.get_mut(idx)
                {
                    q.approved = !q.approved;
                }
            }

            MbsTab::BillOfMaterials => self.draw_bom_results(ui),

            MbsTab::Inventory => {
                ui.heading("Inventory & Manufacturer Database");
                ui.label("Steel plate thickness schedules, cold-formed catalogs & finishes.");
                ui.separator();

                let db = &self.project.database;
                ui.label(format!(
                    "Built-Up Sections in DB: {}",
                    db.built_up_sections.len()
                ));
                ui.label(format!(
                    "Cold-Formed Profiles in DB: {}",
                    db.cold_formed_profiles.len()
                ));
                ui.label(format!("Finishes / Coatings in DB: {}", db.finishes.len()));

                ui.separator();
                let issues = dbcheck(db, sys, self.project.anchor_scope);
                if issues.is_empty() {
                    ui.colored_label(
                        workspace::SUCCESS,
                        "DBCHECK: All manufacturer database rules PASS.",
                    );
                } else {
                    ui.colored_label(
                        workspace::ERROR,
                        format!("DBCHECK: {} issues detected", issues.len()),
                    );
                    for issue in &issues {
                        ui.group(|ui| {
                            ui.label(format!(
                                "[{:?}] {} · {}::{} ({})",
                                issue.severity,
                                issue.rule_id,
                                issue.table,
                                issue.field,
                                issue.record_id
                            ));
                            ui.small(format!(
                                "Actual: {} | Expected: {}",
                                issue.actual, issue.expected
                            ));
                        });
                    }
                }
            }

            MbsTab::Manufacturing => {
                ui.heading("Manufacturing Execution (Work Orders)");
                if let Some(run) = self.current_run().cloned() {
                    if ui.button("Generate Work Orders from Current BOM").clicked() {
                        self.project.work_orders =
                            generate_work_orders_from_run(&self.project, &run);
                        self.message = format!(
                            "Generated {} shop work orders from live BOM.",
                            self.project.work_orders.len()
                        );
                    }
                } else {
                    ui.colored_label(
                        workspace::WARNING,
                        "Run Analysis (F5) to generate work orders from live BOM piece marks.",
                    );
                }
                ui.separator();

                if self.project.work_orders.is_empty() {
                    ui.label("No work orders scheduled yet.");
                }
                for (idx, wo) in self.project.work_orders.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&wo.order_id).strong().color(workspace::LINK));
                            ui.label(format!("Category: {}", wo.batch_id));
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Stage:");
                            egui::ComboBox::from_id_salt(("wo_stage", idx))
                                .selected_text(format!("{:?}", wo.current_stage))
                                .show_ui(ui, |ui| {
                                    for stage in [
                                        ManufacturingStage::MaterialAllocation,
                                        ManufacturingStage::CNCPlateBurning,
                                        ManufacturingStage::FittingAssembly,
                                        ManufacturingStage::SubmergedArcWelding,
                                        ManufacturingStage::DrillingPunching,
                                        ManufacturingStage::BlastAndPaint,
                                        ManufacturingStage::FinalInspection,
                                        ManufacturingStage::Packaged,
                                    ] {
                                        ui.selectable_value(
                                            &mut wo.current_stage,
                                            stage,
                                            format!("{stage:?}"),
                                        );
                                    }
                                });
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Completed:");
                            let max_pieces = wo.total_pieces;
                            ui.add(
                                egui::DragValue::new(&mut wo.completed_pieces)
                                    .range(0..=max_pieces),
                            );
                            ui.label(format!("/ {max_pieces} pieces"));
                            ui.label("Target:");
                            ui.add(
                                egui::TextEdit::singleline(&mut wo.target_date).desired_width(90.0),
                            );
                        });
                    });
                }
            }

            MbsTab::Shipping => {
                ui.heading("Shipping, Logistics & Dispatch");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Max Trailer Payload (kg):");
                    ui.add(
                        egui::DragValue::new(&mut self.max_trailer_payload_kg)
                            .range(1000.0..=40_000.0)
                            .speed(250.0)
                            .max_decimals(0),
                    );
                });
                if let Some(run) = self.current_run().cloned() {
                    if ui.button("Pack Trailers from Current BOM").clicked() {
                        self.project.shipments =
                            generate_shipments_from_run(&run, self.max_trailer_payload_kg);
                        self.message = format!(
                            "Packed live BOM into {} trailer(s).",
                            self.project.shipments.len()
                        );
                    }
                } else {
                    ui.colored_label(
                        workspace::WARNING,
                        "Run Analysis (F5) to pack trailers from live BOM piece marks.",
                    );
                }
                ui.separator();

                if self.project.shipments.is_empty() {
                    ui.label("No trailer shipments planned yet.");
                }
                for (idx, shp) in self.project.shipments.iter_mut().enumerate() {
                    ui.group(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&shp.shipment_id)
                                    .strong()
                                    .color(workspace::SUCCESS),
                            );
                            ui.label(format!("Trailer #{}", shp.trailer_number));
                            egui::ComboBox::from_id_salt(("ship_status", idx))
                                .selected_text(format!("{:?}", shp.dispatch_status))
                                .show_ui(ui, |ui| {
                                    for st in [
                                        DispatchStatus::StagedInYard,
                                        DispatchStatus::LoadedOnTrailer,
                                        DispatchStatus::DispatchedInTransit,
                                        DispatchStatus::DeliveredToSite,
                                    ] {
                                        ui.selectable_value(
                                            &mut shp.dispatch_status,
                                            st,
                                            format!("{st:?}"),
                                        );
                                    }
                                });
                        });
                        let util = if shp.max_payload_kg > 0.0 {
                            (shp.assigned_weight_kg / shp.max_payload_kg) * 100.0
                        } else {
                            0.0
                        };
                        ui.label(format!(
                            "Assigned Payload: {:.1} kg / {:.1} kg ({util:.0}% full, {} pieces)",
                            shp.assigned_weight_kg, shp.max_payload_kg, shp.piece_count
                        ));
                    });
                }
            }

            MbsTab::QualityControl => self.draw_issue_results(ui),

            MbsTab::DrawingSheets => {
                ui.heading("CAD & BIM Deliverables");
                ui.label("Sheet E1, RF1, ER1, 1:1 CNC Plate DXF, and ISO IFC4 STEP.");
                ui.separator();

                if ui
                    .button(
                        RichText::new("Open Interactive 2D CAD Vector Viewer Canvas")
                            .strong()
                            .color(workspace::LINK)
                            .size(13.5),
                    )
                    .clicked()
                {
                    self.view_mode = ViewportMode::CADViewer2D;
                }
                ui.separator();

                ui.label(RichText::new("Select Vector CAD Sheet to View in Canvas:").strong());
                for (idx, name, desc) in [
                    (
                        0,
                        "Sheet E1: Foundation Anchor Bolt Layout",
                        "Anchor bolt setting plan, foundation reactions (Pu, Tu, Vu), base details",
                    ),
                    (
                        1,
                        "Sheet RF1: Rigid Frame Shop Assembly",
                        "Tapered column/rafter elevations, knee haunch DM15, ridge splice DM106",
                    ),
                    (
                        2,
                        "Sheet ER1: Roof & Wall Erection Plan",
                        "Purlin spans, eave struts, diagonal rod X-bracing, erection grid lines",
                    ),
                    (
                        3,
                        "Shop CNC: 1:1 Column Base Plate",
                        "1:1 CNC profile burning plate with punched anchor bolt holes & bevels",
                    ),
                ] {
                    let selected =
                        self.view_mode == ViewportMode::CADViewer2D && self.cad_sheet_idx == idx;
                    if ui
                        .selectable_label(selected, RichText::new(name).strong())
                        .clicked()
                    {
                        self.cad_sheet_idx = idx;
                        self.view_mode = ViewportMode::CADViewer2D;
                    }
                    ui.label(RichText::new(desc).size(11.0).color(Color32::GRAY));
                    ui.add_space(3.0);
                }

                ui.separator();
                ui.label("Available Solid BIM Deliverables:");
                ui.label("• Solid BIM: ISO-10303-21 IFC4 STEP model for Tekla / Revit");

                ui.separator();
                if ui
                    .button(
                        RichText::new("Export Complete Deliverable Bundle")
                            .strong()
                            .color(workspace::LINK),
                    )
                    .clicked()
                {
                    self.export();
                }
            }

            MbsTab::AdminRoles => {
                ui.heading("Administration & Role-Based Access Control");
                ui.label("Manage user roles, permissions, and audit logs.");
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    ui.label("Active User Role:");
                    egui::ComboBox::from_id_salt("user_role_combo")
                        .selected_text(format!("{:?}", self.project.user_role))
                        .show_ui(ui, |ui| {
                            for role in [
                                UserRole::Administrator,
                                UserRole::ProjectManager,
                                UserRole::SalesEstimator,
                                UserRole::BuildingDesigner,
                                UserRole::StructuralPE,
                                UserRole::SteelDetailer,
                                UserRole::ShopSupervisor,
                                UserRole::QualityInspector,
                                UserRole::ExecutiveViewer,
                            ] {
                                ui.selectable_value(
                                    &mut self.project.user_role,
                                    role,
                                    format!("{role:?}"),
                                );
                            }
                        });
                });

                ui.separator();
                ui.label(RichText::new("Engineer of Record (EOR) Sign-Off:").strong());
                let mut eor = self
                    .project
                    .engineer_approved_by
                    .clone()
                    .unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Approved By:");
                    if ui.text_edit_singleline(&mut eor).changed() {
                        let trimmed = eor.trim();
                        self.project.engineer_approved_by = if trimmed.is_empty() {
                            None
                        } else {
                            Some(trimmed.to_string())
                        };
                    }
                    if self.project.engineer_approved_by.is_some() && ui.button("Clear").clicked() {
                        self.project.engineer_approved_by = None;
                    }
                });

                ui.separator();
                ui.label(
                    RichText::new("Role Permissions Matrix (Preview Only — Not Enforced):")
                        .strong(),
                );
                ui.label(format!("Current Role: {:?}", self.project.user_role));
                match self.project.user_role {
                    UserRole::Administrator => ui.label("• Full administrative privileges across all 20 modules."),
                    UserRole::StructuralPE => ui.label("• Engineering FEA solver, AISC 360-16 design checks & PE certification sign-off."),
                    UserRole::BuildingDesigner => ui.label("• Parametric 3D building geometry, bay spacing, and framed openings editing."),
                    UserRole::SteelDetailer => ui.label("• Connection detailing (DG-4/DG-1), drawing generation & CNC DXF tooling."),
                    UserRole::SalesEstimator => ui.label("• Costing, pricing markups & customer quotation proposal management."),
                    _ => ui.label("• Standard operational access."),
                };
            }
        }
    }
}
