//! Startup Home Screen: choose Create New Project, Open Project, or jump in
//! from a flagship building template instead of landing directly in the workspace.

use super::*;

fn paint_brand_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        rect,
        egui::CornerRadius::ZERO,
        Color32::from_rgb(20, 48, 84),
    );
    let m = |x: f32, y: f32| Pos2::new(rect.left() + x * size, rect.top() + y * size);
    let stroke = Stroke::new((size * 0.065).max(1.5), Color32::WHITE);
    // Rigid portal frame silhouette
    p.add(egui::Shape::line(
        vec![
            m(0.18, 0.80),
            m(0.18, 0.44),
            m(0.50, 0.20),
            m(0.82, 0.44),
            m(0.82, 0.80),
        ],
        stroke,
    ));
    let knee_stroke = Stroke::new((size * 0.045).max(1.0), Color32::from_rgb(125, 185, 245));
    p.line_segment([m(0.18, 0.49), m(0.32, 0.36)], knee_stroke);
    p.line_segment([m(0.82, 0.49), m(0.68, 0.36)], knee_stroke);
    p.line_segment([m(0.14, 0.80), m(0.86, 0.80)], knee_stroke);
}

impl App {
    pub(super) fn draw_home_screen(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("home_status_bar")
            .exact_height(25.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("OpenMBS v".to_string() + env!("CARGO_PKG_VERSION"));
                    ui.separator();
                    ui.label("ASCE 7-22 · AISC 360-16 · AISI S100");
                    ui.separator();
                    ui.label("Ctrl+N New · Ctrl+O Open");
                    if !self.message.is_empty() {
                        ui.separator();
                        ui.add(egui::Label::new(&self.message).truncate())
                            .on_hover_text(&self.message);
                    }
                });
            });

        let mut open_wizard = false;
        let mut open_file = false;
        let mut quick_preset: Option<usize> = None;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(232, 235, 240)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let avail_w = ui.available_width();
                    let content_w = avail_w.clamp(320.0, 820.0);
                    let side_pad = ((avail_w - content_w) * 0.5).max(16.0);
                    let top_pad = (ui.available_height() * 0.10).clamp(24.0, 80.0);

                    ui.add_space(top_pad);
                    ui.horizontal(|ui| {
                        ui.add_space(side_pad);
                        ui.vertical(|ui| {
                            ui.set_max_width(content_w);

                            // Header brand row
                            ui.horizontal(|ui| {
                                paint_brand_mark(ui, 48.0);
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new("OpenMBS")
                                            .size(26.0)
                                            .strong()
                                            .color(Color32::from_rgb(20, 48, 84)),
                                    );
                                    ui.label(
                                        RichText::new(
                                            "Pre-Engineered Metal Building Design, Analysis & Drafting",
                                        )
                                        .size(13.0)
                                        .color(Color32::from_rgb(75, 85, 99)),
                                    );
                                });
                            });

                            ui.add_space(24.0);

                            // Primary actions: Create New / Open Existing
                            let card_gap = 16.0;
                            let card_w = ((content_w - card_gap) * 0.5).max(200.0);
                            ui.horizontal(|ui| {
                                egui::Frame::NONE
                                    .fill(Color32::WHITE)
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(175, 190, 210)))
                                    .inner_margin(20.0)
                                    .show(ui, |ui| {
                                        ui.set_width(card_w - 40.0);
                                        ui.horizontal(|ui| {
                                            icons::inline(
                                                ui,
                                                icons::Icon::Plus,
                                                20.0,
                                                workspace::LINK,
                                            );
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("Create New Project")
                                                    .size(16.0)
                                                    .strong()
                                                    .color(workspace::TEXT),
                                            );
                                        });
                                        ui.add_space(8.0);
                                        ui.label(
                                            "Start with the Project Wizard to choose a building template, dimensions, and site climate presets.",
                                        );
                                        ui.add_space(16.0);
                                        if icons::button(
                                            ui,
                                            icons::Icon::Plus,
                                            "Create Project...",
                                            workspace::SUCCESS,
                                        )
                                        .clicked()
                                        {
                                            open_wizard = true;
                                        }
                                    });

                                ui.add_space(card_gap);

                                egui::Frame::NONE
                                    .fill(Color32::WHITE)
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(175, 190, 210)))
                                    .inner_margin(20.0)
                                    .show(ui, |ui| {
                                        ui.set_width(card_w - 40.0);
                                        ui.horizontal(|ui| {
                                            icons::inline(
                                                ui,
                                                icons::Icon::Open,
                                                20.0,
                                                workspace::LINK,
                                            );
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new("Open Existing Project")
                                                    .size(16.0)
                                                    .strong()
                                                    .color(workspace::TEXT),
                                            );
                                        });
                                        ui.add_space(8.0);
                                        ui.label(
                                            "Open a saved OpenMBS project file (.json), including v1 legacy and v2 PEB engineering documents.",
                                        );
                                        ui.add_space(16.0);
                                        if icons::button(
                                            ui,
                                            icons::Icon::Open,
                                            "Open Project...",
                                            workspace::LINK,
                                        )
                                        .clicked()
                                        {
                                            open_file = true;
                                        }
                                    });
                            });

                            ui.add_space(28.0);
                            ui.label(
                                RichText::new("Quick Start from Template")
                                    .size(14.0)
                                    .strong()
                                    .color(workspace::TEXT),
                            );
                            ui.add_space(8.0);

                            let presets = BuildingSpec::presets();
                            ui.horizontal_wrapped(|ui| {
                                for (idx, &(_id, title, desc, ref spec)) in
                                    presets.iter().enumerate()
                                {
                                    egui::Frame::NONE
                                        .fill(Color32::from_rgb(248, 250, 252))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(195, 204, 214)))
                                        .inner_margin(12.0)
                                        .show(ui, |ui| {
                                            ui.set_width(232.0);
                                            ui.horizontal(|ui| {
                                                icons::inline(
                                                    ui,
                                                    icons::Icon::Shape,
                                                    15.0,
                                                    workspace::LINK,
                                                );
                                                ui.label(RichText::new(title).strong());
                                            });
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(format!(
                                                    "{:.0} × {:.0} ft · {:.0} ft eave",
                                                    spec.width_m * 3.28084,
                                                    spec.total_length_m() * 3.28084,
                                                    spec.left_eave_m * 3.28084
                                                ))
                                                .size(11.5)
                                                .color(workspace::LINK),
                                            );
                                            ui.add_space(4.0);
                                            ui.label(
                                                RichText::new(desc)
                                                    .size(11.0)
                                                    .color(Color32::from_rgb(82, 92, 106)),
                                            );
                                            ui.add_space(8.0);
                                            if ui.button("Open Template").clicked() {
                                                quick_preset = Some(idx);
                                            }
                                        });
                                }
                            });
                        });
                    });
                });
            });

        if open_wizard {
            self.show_wizard = true;
        } else if open_file {
            self.open_unchecked();
        } else if let Some(idx) = quick_preset {
            self.open_template_project(idx);
        }
    }

    pub(super) fn open_template_project(&mut self, preset_idx: usize) {
        let presets = BuildingSpec::presets();
        let Some(&(_id, title, _desc, ref spec)) = presets.get(preset_idx) else {
            return;
        };
        let mut project = EngineeringProject::default();
        apply_user_preferences(&mut project);
        project.name = title.into();
        project.building = spec.clone();
        project.buildings = vec![BuildingEntry {
            id: "BLD-001".into(),
            name: title.into(),
            position_m: [0.0; 3],
            rotation_deg: 0.0,
            building: spec.clone(),
        }];
        project.quotations.clear();
        project.work_orders.clear();
        project.shipments.clear();
        if let Err(err) = project.building.validate() {
            self.message = format!("Template geometry needs correction: {err}");
            return;
        }
        self.install_document(project, None);
        self.message = format!("Created '{title}'. Review inputs and press F5 to analyze.");
    }
}
