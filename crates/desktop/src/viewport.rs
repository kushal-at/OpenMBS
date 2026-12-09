use super::*;

impl App {
    pub(super) fn draw_viewport(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("View:");
            egui::ComboBox::from_id_salt("model_view")
                .width(140.0)
                .selected_text(match self.view_mode {
                    ViewportMode::Isometric3D => "Isometric",
                    ViewportMode::FrameOnly3D => "Rigid Frames",
                    ViewportMode::RoofFraming3D => "Roof Framing",
                    ViewportMode::Elevation2D => "Elevation",
                    ViewportMode::RoofPlan2D => "Roof Plan",
                    ViewportMode::CADViewer2D => "Drawing Sheets",
                })
                .show_ui(ui, |ui| {
                    for (mode, label) in [
                        (ViewportMode::Isometric3D, "Isometric"),
                        (ViewportMode::FrameOnly3D, "Rigid Frames"),
                        (ViewportMode::RoofFraming3D, "Roof Framing"),
                        (ViewportMode::Elevation2D, "Elevation"),
                        (ViewportMode::RoofPlan2D, "Roof Plan"),
                        (ViewportMode::CADViewer2D, "Drawing Sheets"),
                    ] {
                        ui.selectable_value(&mut self.view_mode, mode, label);
                    }
                });
            if self.view_mode == ViewportMode::CADViewer2D {
                egui::ComboBox::from_id_salt("drawing_sheet")
                    .width(130.0)
                    .selected_text(match self.cad_sheet_idx {
                        0 => "E1 - Anchor Plan",
                        1 => "RF1 - Frame",
                        2 => "ER1 - Erection",
                        _ => "Base Plate",
                    })
                    .show_ui(ui, |ui| {
                        for (i, label) in [
                            "E1 - Anchor Plan",
                            "RF1 - Frame",
                            "ER1 - Erection",
                            "Base Plate",
                        ]
                        .iter()
                        .enumerate()
                        {
                            ui.selectable_value(&mut self.cad_sheet_idx, i, *label);
                        }
                    });
                ui.menu_button("Layers", |ui| {
                    ui.checkbox(&mut self.cad_layer_grid, "Grids");
                    ui.checkbox(&mut self.cad_layer_steel, "Steel");
                    ui.checkbox(&mut self.cad_layer_dims, "Dimensions");
                    ui.checkbox(&mut self.cad_layer_text, "Text");
                    ui.checkbox(&mut self.cad_layer_bolts, "Bolts");
                });
                if ui
                    .selectable_label(self.cad_caliper_active, "Measure")
                    .clicked()
                {
                    self.cad_caliper_active = !self.cad_caliper_active;
                    self.cad_caliper_start = None;
                    self.cad_caliper_end = None;
                }
                if ui.button("Fit").clicked() {
                    self.cad_zoom = 1.0;
                    self.cad_pan = Vec2::ZERO;
                }
                ui.add(
                    egui::DragValue::new(&mut self.cad_zoom)
                        .range(0.3..=5.0)
                        .speed(0.05)
                        .prefix("Scale ")
                        .max_decimals(2),
                );
            } else {
                ui.menu_button("Display", |ui| {
                    ui.checkbox(&mut self.show_frames, "Primary frames");
                    ui.checkbox(&mut self.show_purlins, "Secondary members");
                });
                if ui.button("Fit").clicked() {
                    self.zoom = 1.0;
                }
                ui.add(
                    egui::DragValue::new(&mut self.zoom)
                        .range(0.4..=3.0)
                        .speed(0.05)
                        .prefix("Scale ")
                        .max_decimals(2),
                );
            }
        });
        ui.separator();

        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(
                ui.available_width().max(1.0),
                (ui.available_height() - 8.0).max(1.0),
            ),
            egui::Sense::click_and_drag(),
        );

        if self.view_mode == ViewportMode::CADViewer2D {
            if response.dragged() && !self.cad_caliper_active {
                self.cad_pan += response.drag_delta();
            }
            if self.cad_caliper_active
                && response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                if self.cad_caliper_start.is_none() {
                    self.cad_caliper_start = Some(pos);
                    self.cad_caliper_end = None;
                } else if self.cad_caliper_end.is_none() {
                    self.cad_caliper_end = Some(pos);
                } else {
                    self.cad_caliper_start = Some(pos);
                    self.cad_caliper_end = None;
                }
            }
        } else if response.dragged() {
            self.yaw += response.drag_delta().x * 0.01;
            self.pitch = (self.pitch + response.drag_delta().y * 0.01).clamp(0.1, 1.45);
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(34, 36, 38));

        let b = &self.project.building;
        let len = b.total_length_m();
        let center = rect.center();

        match self.view_mode {
            ViewportMode::CADViewer2D => {
                self.draw_cad_viewer(ui, rect);
            }

            ViewportMode::Isometric3D | ViewportMode::FrameOnly3D | ViewportMode::RoofFraming3D => {
                let s = (rect.height() / (b.width_m.max(len) as f32 * 1.5)) * self.zoom;
                let cos_y = self.yaw.cos();
                let sin_y = self.yaw.sin();
                let cos_p = self.pitch.cos();
                let sin_p = self.pitch.sin();

                let project = |x: f64, y: f64, z: f64| -> Pos2 {
                    let xc = (x - b.width_m / 2.0) as f32;
                    let yc = (y - len / 2.0) as f32;
                    let zc = z as f32;

                    let rx = xc * cos_y - yc * sin_y;
                    let ry = xc * sin_y + yc * cos_y;
                    let px = rx;
                    let py = -zc * cos_p + ry * sin_p;
                    Pos2::new(center.x + px * s, center.y + py * s)
                };

                let cyan = Color32::from_rgb(56, 189, 248);
                let slate = Color32::from_rgb(71, 85, 105);
                let pts = b.frame_points_xz();
                let ys = b.frame_y_positions();

                if self.view_mode != ViewportMode::RoofFraming3D && self.show_frames {
                    for (i, &y) in ys.iter().enumerate() {
                        for j in 0..4 {
                            painter.line_segment(
                                [
                                    project(pts[j][0], y, pts[j][1]),
                                    project(pts[j + 1][0], y, pts[j + 1][1]),
                                ],
                                Stroke::new(2.0_f32, cyan),
                            );
                        }
                        painter.text(
                            project(0.0, y, 0.0) + Vec2::new(-8.0, 12.0),
                            egui::Align2::CENTER_CENTER,
                            format!("FL{}", i + 1),
                            egui::FontId::proportional(11.0),
                            Color32::LIGHT_GRAY,
                        );
                    }

                    for pt in &pts {
                        painter.line_segment(
                            [project(pt[0], 0.0, pt[1]), project(pt[0], len, pt[1])],
                            Stroke::new(1.0_f32, slate),
                        );
                    }

                    // Bi-directional 3D selection highlight for Bay
                    if let Some(bay_idx) = self.selected_bay
                        && bay_idx < b.bay_lengths_m.len()
                    {
                        let y0 = ys[bay_idx];
                        let y1 = ys[bay_idx + 1];
                        let amber = Color32::from_rgb(251, 146, 60);

                        for j in 0..4 {
                            painter.line_segment(
                                [
                                    project(pts[j][0], y0, pts[j][1]),
                                    project(pts[j][0], y1, pts[j][1]),
                                ],
                                Stroke::new(3.5_f32, amber),
                            );
                            painter.line_segment(
                                [
                                    project(pts[j + 1][0], y0, pts[j + 1][1]),
                                    project(pts[j + 1][0], y1, pts[j + 1][1]),
                                ],
                                Stroke::new(3.5_f32, amber),
                            );
                        }

                        painter.text(
                            project(b.ridge_x_m, (y0 + y1) / 2.0, b.ridge_height_m + 0.8),
                            egui::Align2::CENTER_CENTER,
                            format!(
                                "★ BAY {} (Span = {:.2} m / {})",
                                bay_idx + 1,
                                b.bay_lengths_m[bay_idx],
                                format_ft_in(Length::from_m(b.bay_lengths_m[bay_idx]))
                            ),
                            egui::FontId::proportional(13.0),
                            Color32::from_rgb(254, 240, 138),
                        );
                    }
                }

                if (self.show_purlins || self.view_mode == ViewportMode::RoofFraming3D)
                    && self.view_mode != ViewportMode::FrameOnly3D
                {
                    let p_lines =
                        (b.left_rafter_length_m() / b.purlin_spacing_m).ceil() as usize + 1;
                    for (p0, p1) in [(pts[1], pts[2]), (pts[3], pts[2])] {
                        for row in 1..p_lines.saturating_sub(1) {
                            let t = row as f64 / (p_lines - 1) as f64;
                            let x = p0[0] * (1.0 - t) + p1[0] * t;
                            let z = p0[1] * (1.0 - t) + p1[1] * t;
                            painter.line_segment(
                                [project(x, 0.0, z), project(x, len, z)],
                                Stroke::new(0.8_f32, Color32::from_rgb(51, 90, 120)),
                            );
                        }
                    }
                }

                if self.view_mode != ViewportMode::FrameOnly3D {
                    for &bb in &b.braced_bays {
                        if bb < b.bay_lengths_m.len() {
                            let y0 = ys[bb];
                            let y1 = ys[bb + 1];
                            for (x, h) in [(0.0, b.left_eave_m), (b.width_m, b.right_eave_m)] {
                                painter.line_segment(
                                    [project(x, y0, 0.0), project(x, y1, h)],
                                    Stroke::new(1.5_f32, Color32::from_rgb(249, 115, 22)),
                                );
                                painter.line_segment(
                                    [project(x, y1, 0.0), project(x, y0, h)],
                                    Stroke::new(1.5_f32, Color32::from_rgb(249, 115, 22)),
                                );
                            }
                        }
                    }

                    for o in &b.openings {
                        let is_sel = self.selected_opening.as_deref() == Some(&o.id);
                        let corners = match o.wall {
                            WallSide::LeftSidewall => [
                                project(0.0, o.offset_m, o.sill_m),
                                project(0.0, o.offset_m + o.width_m, o.sill_m),
                                project(0.0, o.offset_m + o.width_m, o.sill_m + o.height_m),
                                project(0.0, o.offset_m, o.sill_m + o.height_m),
                            ],
                            WallSide::RightSidewall => [
                                project(b.width_m, o.offset_m, o.sill_m),
                                project(b.width_m, o.offset_m + o.width_m, o.sill_m),
                                project(b.width_m, o.offset_m + o.width_m, o.sill_m + o.height_m),
                                project(b.width_m, o.offset_m, o.sill_m + o.height_m),
                            ],
                            WallSide::FrontEndwall => [
                                project(o.offset_m, 0.0, o.sill_m),
                                project(o.offset_m + o.width_m, 0.0, o.sill_m),
                                project(o.offset_m + o.width_m, 0.0, o.sill_m + o.height_m),
                                project(o.offset_m, 0.0, o.sill_m + o.height_m),
                            ],
                            WallSide::BackEndwall => [
                                project(o.offset_m, len, o.sill_m),
                                project(o.offset_m + o.width_m, len, o.sill_m),
                                project(o.offset_m + o.width_m, len, o.sill_m + o.height_m),
                                project(o.offset_m, len, o.sill_m + o.height_m),
                            ],
                        };
                        let stroke = if is_sel {
                            Stroke::new(4.0_f32, Color32::from_rgb(251, 146, 60))
                        } else {
                            Stroke::new(2.0_f32, Color32::YELLOW)
                        };
                        for k in 0..4 {
                            painter.line_segment([corners[k], corners[(k + 1) % 4]], stroke);
                        }
                        if is_sel {
                            let center_pt = Pos2::new(
                                (corners[0].x + corners[2].x) / 2.0,
                                (corners[0].y + corners[2].y) / 2.0 - 15.0,
                            );
                            painter.text(
                                center_pt,
                                egui::Align2::CENTER_CENTER,
                                format!("★ OPENING: {}", o.id),
                                egui::FontId::proportional(12.0),
                                Color32::from_rgb(254, 240, 138),
                            );
                        }
                    }
                }
            }

            ViewportMode::Elevation2D => {
                let s = (rect.height() / (b.ridge_height_m.max(b.width_m / 2.0) as f32 * 1.8))
                    * self.zoom;
                let ox = center.x - (b.width_m as f32 * s / 2.0);
                let base_y = center.y + (b.ridge_height_m as f32 * s / 3.0);

                let p = |x: f64, z: f64| -> Pos2 {
                    Pos2::new(ox + (x as f32 * s), base_y - (z as f32 * s))
                };

                let cyan = Color32::from_rgb(56, 189, 248);
                let white = Color32::WHITE;

                painter.line_segment(
                    [p(-5.0, 0.0), p(b.width_m + 5.0, 0.0)],
                    Stroke::new(1.0_f32, Color32::DARK_GRAY),
                );

                let p_base_l = p(0.0, 0.0);
                let p_eave_l = p(0.0, b.left_eave_m);
                let p_ridge = p(b.ridge_x_m, b.ridge_height_m);
                let p_eave_r = p(b.width_m, b.right_eave_m);
                let p_base_r = p(b.width_m, 0.0);

                painter.line_segment([p_base_l, p_eave_l], Stroke::new(3.0_f32, cyan));
                painter.line_segment([p_eave_l, p_ridge], Stroke::new(3.0_f32, cyan));
                painter.line_segment([p_ridge, p_eave_r], Stroke::new(3.0_f32, cyan));
                painter.line_segment([p_eave_r, p_base_r], Stroke::new(3.0_f32, cyan));

                let dim_y = base_y + 25.0;
                painter.line_segment(
                    [Pos2::new(p_base_l.x, dim_y), Pos2::new(p_base_r.x, dim_y)],
                    Stroke::new(1.0_f32, white),
                );
                painter.text(
                    Pos2::new((p_base_l.x + p_base_r.x) / 2.0, dim_y + 12.0),
                    egui::Align2::CENTER_CENTER,
                    format!("SPAN = {:.2} m ({:.1} ft)", b.width_m, b.width_m * 3.28084),
                    egui::FontId::proportional(12.0),
                    white,
                );

                let dim_xl = p_base_l.x - 30.0;
                painter.line_segment(
                    [Pos2::new(dim_xl, p_base_l.y), Pos2::new(dim_xl, p_eave_l.y)],
                    Stroke::new(1.0_f32, white),
                );
                painter.text(
                    Pos2::new(dim_xl - 10.0, (p_base_l.y + p_eave_l.y) / 2.0),
                    egui::Align2::RIGHT_CENTER,
                    format!("EAVE = {:.2} m", b.left_eave_m),
                    egui::FontId::proportional(11.0),
                    white,
                );

                let dim_xr = p_ridge.x;
                painter.text(
                    Pos2::new(dim_xr, p_ridge.y - 15.0),
                    egui::Align2::CENTER_CENTER,
                    format!("RIDGE = {:.2} m", b.ridge_height_m),
                    egui::FontId::proportional(11.0),
                    Color32::GOLD,
                );
            }

            ViewportMode::RoofPlan2D => {
                let s = (rect.width() / (len as f32 * 1.3))
                    .min(rect.height() / (b.width_m as f32 * 1.5))
                    * self.zoom;
                let ox = center.x - (len as f32 * s / 2.0);
                let oy = center.y - (b.width_m as f32 * s / 2.0);

                let p = |y: f64, x: f64| -> Pos2 {
                    Pos2::new(ox + (y as f32 * s), oy + (x as f32 * s))
                };

                let w_px = len as f32 * s;
                let h_px = b.width_m as f32 * s;

                painter.rect_filled(
                    egui::Rect::from_min_size(Pos2::new(ox, oy), Vec2::new(w_px, h_px)),
                    0.0,
                    Color32::from_rgb(15, 23, 42),
                );
                painter.line_segment(
                    [Pos2::new(ox, oy), Pos2::new(ox + w_px, oy)],
                    Stroke::new(2.0_f32, Color32::from_rgb(56, 189, 248)),
                );
                painter.line_segment(
                    [Pos2::new(ox + w_px, oy), Pos2::new(ox + w_px, oy + h_px)],
                    Stroke::new(2.0_f32, Color32::from_rgb(56, 189, 248)),
                );
                painter.line_segment(
                    [Pos2::new(ox + w_px, oy + h_px), Pos2::new(ox, oy + h_px)],
                    Stroke::new(2.0_f32, Color32::from_rgb(56, 189, 248)),
                );
                painter.line_segment(
                    [Pos2::new(ox, oy + h_px), Pos2::new(ox, oy)],
                    Stroke::new(2.0_f32, Color32::from_rgb(56, 189, 248)),
                );

                let ys = b.frame_y_positions();
                for (idx, &y) in ys.iter().enumerate() {
                    let top = p(y, 0.0);
                    let bot = p(y, b.width_m);
                    painter.line_segment(
                        [top, bot],
                        Stroke::new(1.5_f32, Color32::from_rgb(148, 163, 184)),
                    );
                    painter.text(
                        top - Vec2::new(0.0, 12.0),
                        egui::Align2::CENTER_CENTER,
                        format!("FL-{}", idx + 1),
                        egui::FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                }

                let p_lines = (b.left_rafter_length_m() / b.purlin_spacing_m).ceil() as usize;
                for p_idx in 1..p_lines {
                    let frac = p_idx as f64 / p_lines as f64;
                    let x_purlin = (b.width_m / 2.0) * frac;
                    painter.line_segment(
                        [p(0.0, x_purlin), p(len, x_purlin)],
                        Stroke::new(0.8_f32, Color32::from_rgb(51, 90, 120)),
                    );
                    painter.line_segment(
                        [p(0.0, b.width_m - x_purlin), p(len, b.width_m - x_purlin)],
                        Stroke::new(0.8_f32, Color32::from_rgb(51, 90, 120)),
                    );
                }

                for &bb in &b.braced_bays {
                    if bb < b.bay_lengths_m.len() {
                        let y0 = ys[bb];
                        let y1 = ys[bb + 1];
                        painter.line_segment(
                            [p(y0, 0.0), p(y1, b.width_m)],
                            Stroke::new(1.5_f32, Color32::from_rgb(249, 115, 22)),
                        );
                        painter.line_segment(
                            [p(y1, 0.0), p(y0, b.width_m)],
                            Stroke::new(1.5_f32, Color32::from_rgb(249, 115, 22)),
                        );
                    }
                }
            }
        }
    }

    pub(super) fn draw_cad_viewer(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(11, 20, 38)); // CAD dark blueprint

        let current_run = self.current_run().cloned();
        let b = &self.project.building;
        let len = b.total_length_m();
        let _sys = self.project.unit_system;

        let center = rect.center() + self.cad_pan;
        let max_dim = b.width_m.max(len).max(20.0);
        let s = (rect.height() / (max_dim as f32 * 1.35)) * self.cad_zoom;
        let caliper_scale = if self.cad_sheet_idx == 3 { s * 6.0 } else { s };

        let to_screen = |x: f64, y: f64| -> Pos2 {
            Pos2::new(center.x + (x as f32 * s), center.y + (y as f32 * s))
        };
        let from_screen = |p: Pos2| -> (f64, f64) {
            let x = (p.x - center.x) / caliper_scale;
            let y = (p.y - center.y) / caliper_scale;
            (x as f64, y as f64)
        };

        let cyan = Color32::from_rgb(56, 189, 248);
        let white = Color32::WHITE;
        let gold = Color32::from_rgb(251, 191, 36);
        let gray = Color32::from_rgb(148, 163, 184);
        let dark_slate = Color32::from_rgb(30, 41, 59);

        match self.cad_sheet_idx {
            0 => {
                // SHEET E1: FOUNDATION ANCHOR BOLT SETTING PLAN
                let ox = -b.width_m / 2.0;
                let oy = -len / 2.0;

                // Slab outline
                if self.cad_layer_steel {
                    let p_min = to_screen(ox - 0.3, oy - 0.3);
                    let p_max = to_screen(ox + b.width_m + 0.3, oy + len + 0.3);
                    painter.rect_stroke(
                        Rect::from_min_max(p_min, p_max),
                        0.0,
                        Stroke::new(2.0_f32, cyan),
                        StrokeKind::Inside,
                    );
                }

                let ys = b.frame_y_positions();
                for (idx, &y) in ys.iter().enumerate() {
                    let p_start = to_screen(ox - 1.5, oy + y);
                    let p_end = to_screen(ox + b.width_m + 1.5, oy + y);

                    if self.cad_layer_grid {
                        painter.line_segment([p_start, p_end], Stroke::new(1.0_f32, gray));
                        let bubble_pos = to_screen(ox - 2.2, oy + y);
                        painter.circle_filled(bubble_pos, 13.0, Color32::from_rgb(15, 23, 42));
                        painter.circle_stroke(bubble_pos, 13.0, Stroke::new(1.5_f32, white));
                        painter.text(
                            bubble_pos,
                            egui::Align2::CENTER_CENTER,
                            format!("{}", idx + 1),
                            egui::FontId::proportional(11.0),
                            white,
                        );
                    }

                    if self.cad_layer_steel || self.cad_layer_bolts {
                        let bp_opt = current_run
                            .as_ref()
                            .and_then(|r| r.detail.base_plates.first());
                        let bp_len_m = bp_opt.map(|bp| bp.plate_length_m).unwrap_or(0.45);
                        let bp_wid_m = bp_opt.map(|bp| bp.plate_width_m).unwrap_or(0.35);
                        let n_anchors = bp_opt.map(|bp| bp.anchor_count).unwrap_or(4);
                        let show_anchors = bp_opt
                            .map(|bp| {
                                bp.anchor_scope
                                    != openmbs_core::inventory::AnchorSupplyScope::ByOthers
                            })
                            .unwrap_or(true);
                        for &col_x in &[ox, ox + b.width_m] {
                            let bp_center = to_screen(col_x, oy + y);
                            let bp_w = (bp_len_m as f32) * s;
                            let bp_h = (bp_wid_m as f32) * s;
                            let bp_rect = Rect::from_center_size(bp_center, Vec2::new(bp_w, bp_h));

                            if self.cad_layer_steel {
                                painter.rect_filled(bp_rect, 0.0, dark_slate);
                                painter.rect_stroke(
                                    bp_rect,
                                    0.0,
                                    Stroke::new(1.5_f32, cyan),
                                    StrokeKind::Inside,
                                );
                            }

                            if self.cad_layer_bolts && show_anchors {
                                let rows = (n_anchors / 2).max(2);
                                let bolt_dx = (bp_len_m * 0.30) as f32 * s;
                                let bolt_dy = (bp_wid_m * 0.30) as f32 * s;
                                for r_idx in 0..rows {
                                    let frac = r_idx as f32 / (rows - 1).max(1) as f32 - 0.5;
                                    let bx = frac * 2.0 * bolt_dx;
                                    for by in [-bolt_dy, bolt_dy] {
                                        let b_pos = bp_center + Vec2::new(bx, by);
                                        painter.circle_filled(b_pos, 3.5, gold);
                                    }
                                }
                            }
                        }
                    }
                }

                if self.cad_layer_dims {
                    let dim_x = ox + b.width_m + 2.5;
                    painter.line_segment(
                        [to_screen(dim_x, oy), to_screen(dim_x, oy + len)],
                        Stroke::new(1.0_f32, white),
                    );
                    painter.text(
                        to_screen(dim_x + 0.8, oy + len / 2.0),
                        egui::Align2::LEFT_CENTER,
                        format!(
                            "TOTAL LENGTH = {:.3} m ({})",
                            len,
                            format_ft_in(Length::from_m(len))
                        ),
                        egui::FontId::proportional(12.0),
                        white,
                    );

                    let dim_y = oy - 2.5;
                    painter.line_segment(
                        [to_screen(ox, dim_y), to_screen(ox + b.width_m, dim_y)],
                        Stroke::new(1.0_f32, white),
                    );
                    painter.text(
                        to_screen(ox + b.width_m / 2.0, dim_y - 0.8),
                        egui::Align2::CENTER_CENTER,
                        format!(
                            "TOTAL WIDTH = {:.3} m ({})",
                            b.width_m,
                            format_ft_in(Length::from_m(b.width_m))
                        ),
                        egui::FontId::proportional(12.0),
                        white,
                    );
                }

                if self.cad_layer_text {
                    let rx_box = Rect::from_min_size(
                        Pos2::new(rect.right() - 320.0, rect.top() + 20.0),
                        Vec2::new(300.0, 120.0),
                    );
                    painter.rect_filled(rx_box, 4.0, Color32::from_rgb(15, 23, 42));
                    painter.rect_stroke(
                        rx_box,
                        4.0,
                        Stroke::new(1.5_f32, gray),
                        StrokeKind::Inside,
                    );
                    painter.text(
                        rx_box.min + Vec2::new(12.0, 16.0),
                        egui::Align2::LEFT_CENTER,
                        format!(
                            "FOUNDATION REACTIONS ({:?})",
                            self.project.hazard.design_method
                        ),
                        egui::FontId::proportional(12.0),
                        gold,
                    );
                    if let Some(run) = &current_run {
                        let bp = run.detail.base_plates.first();
                        let pu = bp.map(|p| p.max_compression_n / 1000.0).unwrap_or(0.0);
                        let tu = bp.map(|p| p.max_uplift_n / 1000.0).unwrap_or(0.0);
                        let vu = bp.map(|p| p.max_shear_n / 1000.0).unwrap_or(0.0);
                        painter.text(
                            rx_box.min + Vec2::new(12.0, 42.0),
                            egui::Align2::LEFT_CENTER,
                            format!(
                                "Max Column Pu (Comp): {:.1} kN ({:.1} kips)",
                                pu,
                                pu * 0.224809
                            ),
                            egui::FontId::proportional(11.0),
                            white,
                        );
                        painter.text(
                            rx_box.min + Vec2::new(12.0, 68.0),
                            egui::Align2::LEFT_CENTER,
                            format!(
                                "Max Column Tu (Uplift): {:.1} kN ({:.1} kips)",
                                tu,
                                tu * 0.224809
                            ),
                            egui::FontId::proportional(11.0),
                            white,
                        );
                        painter.text(
                            rx_box.min + Vec2::new(12.0, 94.0),
                            egui::Align2::LEFT_CENTER,
                            format!(
                                "Base Shear Vu (Lateral): {:.1} kN ({:.1} kips)",
                                vu,
                                vu * 0.224809
                            ),
                            egui::FontId::proportional(11.0),
                            white,
                        );
                    } else {
                        painter.text(
                            rx_box.min + Vec2::new(12.0, 56.0),
                            egui::Align2::LEFT_CENTER,
                            "Run Analysis (F5) for live reactions",
                            egui::FontId::proportional(11.0),
                            gray,
                        );
                    }
                }

                let tb_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 320.0, rect.bottom() - 110.0),
                    Vec2::new(305.0, 95.0),
                );
                painter.rect_filled(tb_rect, 4.0, Color32::from_rgb(15, 23, 42));
                painter.rect_stroke(tb_rect, 4.0, Stroke::new(1.5_f32, cyan), StrokeKind::Inside);
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 16.0),
                    egui::Align2::LEFT_CENTER,
                    "OPENMBS STRUCTURAL DRAFTING",
                    egui::FontId::proportional(13.0),
                    cyan,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 38.0),
                    egui::Align2::LEFT_CENTER,
                    format!("PROJECT: {}", self.project.name),
                    egui::FontId::proportional(11.0),
                    white,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 58.0),
                    egui::Align2::LEFT_CENTER,
                    "SHEET E1: ANCHOR BOLT PLAN & FOUNDATION REACTIONS",
                    egui::FontId::proportional(10.5),
                    gold,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 78.0),
                    egui::Align2::LEFT_CENTER,
                    "SCALE: 1/8\" = 1'-0\" | REV: 0 | PRELIMINARY",
                    egui::FontId::proportional(10.0),
                    gray,
                );
            }

            1 => {
                // SHEET RF1: RIGID FRAME SHOP ASSEMBLY ELEVATION
                let ox = -b.width_m / 2.0;
                let oy = b.ridge_height_m / 2.0;
                let p = |x: f64, z: f64| -> Pos2 {
                    Pos2::new(
                        center.x + ((ox + x) as f32 * s),
                        center.y - ((z - oy) as f32 * s),
                    )
                };

                let h_e = b.left_eave_m;
                let h_r = b.ridge_height_m;
                let rx = b.ridge_x_m;
                let w = b.width_m;

                let col_sec = self
                    .project
                    .database
                    .built_up_sections
                    .iter()
                    .find(|sec| sec.id == self.project.column_section_id);
                let raf_sec = self
                    .project
                    .database
                    .built_up_sections
                    .iter()
                    .find(|sec| sec.id == self.project.rafter_section_id);
                let col_d_base = col_sec.map(|sec| sec.depth_start_m).unwrap_or(0.40);
                let col_d_knee = col_sec.map(|sec| sec.depth_end_m).unwrap_or(0.85);
                let raf_d_ridge = raf_sec.map(|sec| sec.depth_start_m).unwrap_or(0.40);
                let raf_d_knee = raf_sec.map(|sec| sec.depth_end_m).unwrap_or(0.85);

                if self.cad_layer_steel {
                    painter.line_segment([p(0.0, 0.0), p(0.0, h_e)], Stroke::new(3.0_f32, cyan));
                    painter.line_segment([p(0.0, h_e), p(rx, h_r)], Stroke::new(3.0_f32, cyan));
                    painter.line_segment(
                        [p(rx, h_r), p(w, b.right_eave_m)],
                        Stroke::new(3.0_f32, cyan),
                    );
                    painter.line_segment(
                        [p(w, b.right_eave_m), p(w, 0.0)],
                        Stroke::new(3.0_f32, cyan),
                    );

                    painter.line_segment(
                        [p(col_d_base, 0.0), p(col_d_knee, h_e - raf_d_knee * 0.35)],
                        Stroke::new(2.0_f32, cyan),
                    );
                    painter.line_segment(
                        [
                            p(col_d_knee, h_e - raf_d_knee * 0.35),
                            p(rx, h_r - raf_d_ridge),
                        ],
                        Stroke::new(2.0_f32, cyan),
                    );
                    painter.line_segment(
                        [
                            p(rx, h_r - raf_d_ridge),
                            p(w - col_d_knee, b.right_eave_m - raf_d_knee * 0.35),
                        ],
                        Stroke::new(2.0_f32, cyan),
                    );
                    painter.line_segment(
                        [
                            p(w - col_d_knee, b.right_eave_m - raf_d_knee * 0.35),
                            p(w - col_d_base, 0.0),
                        ],
                        Stroke::new(2.0_f32, cyan),
                    );

                    painter.line_segment(
                        [p(-0.15, 0.0), p(col_d_base + 0.15, 0.0)],
                        Stroke::new(4.0_f32, white),
                    );
                    painter.line_segment(
                        [p(w - col_d_base - 0.15, 0.0), p(w + 0.15, 0.0)],
                        Stroke::new(4.0_f32, white),
                    );

                    painter.line_segment(
                        [p(-0.05, h_e), p(col_d_knee + 0.05, h_e - raf_d_knee * 0.40)],
                        Stroke::new(3.5_f32, gold),
                    );
                    painter.line_segment(
                        [
                            p(w + 0.05, b.right_eave_m),
                            p(w - col_d_knee - 0.05, b.right_eave_m - raf_d_knee * 0.40),
                        ],
                        Stroke::new(3.5_f32, gold),
                    );

                    painter.line_segment(
                        [p(rx, h_r + 0.05), p(rx, h_r - raf_d_ridge - 0.05)],
                        Stroke::new(3.5_f32, gold),
                    );
                }

                if self.cad_layer_text {
                    painter.text(
                        p(0.18, h_e / 2.0),
                        egui::Align2::CENTER_CENTER,
                        "MARK: C1",
                        egui::FontId::proportional(12.0),
                        gold,
                    );
                    painter.text(
                        p(rx / 2.0, (h_e + h_r) / 2.0),
                        egui::Align2::CENTER_CENTER,
                        "MARK: R1",
                        egui::FontId::proportional(12.0),
                        gold,
                    );
                    painter.text(
                        p(rx + (w - rx) / 2.0, (h_e + h_r) / 2.0),
                        egui::Align2::CENTER_CENTER,
                        "MARK: R2",
                        egui::FontId::proportional(12.0),
                        gold,
                    );
                    painter.text(
                        p(w - 0.18, h_e / 2.0),
                        egui::Align2::CENTER_CENTER,
                        "MARK: C2",
                        egui::FontId::proportional(12.0),
                        gold,
                    );

                    painter.text(
                        p(-0.2, h_e + 0.3),
                        egui::Align2::RIGHT_CENTER,
                        "DM15 HAUNCH SPLICE (A325)",
                        egui::FontId::proportional(11.0),
                        cyan,
                    );
                    painter.text(
                        p(rx, h_r + 0.4),
                        egui::Align2::CENTER_CENTER,
                        "DM106 RIDGE SPLICE (A325)",
                        egui::FontId::proportional(11.0),
                        cyan,
                    );
                    painter.text(
                        p(0.0, -0.4),
                        egui::Align2::CENTER_CENTER,
                        "DM81 BASE PL (A36)",
                        egui::FontId::proportional(11.0),
                        cyan,
                    );
                }

                if self.cad_layer_dims {
                    painter.text(
                        p(w / 2.0, -0.8),
                        egui::Align2::CENTER_CENTER,
                        format!("SPAN = {:.3} m ({})", w, format_ft_in(Length::from_m(w))),
                        egui::FontId::proportional(12.0),
                        white,
                    );
                    painter.text(
                        p(-0.8, h_e / 2.0),
                        egui::Align2::RIGHT_CENTER,
                        format!(
                            "EAVE = {:.3} m ({})",
                            h_e,
                            format_ft_in(Length::from_m(h_e))
                        ),
                        egui::FontId::proportional(11.0),
                        white,
                    );
                }

                let tb_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 320.0, rect.bottom() - 110.0),
                    Vec2::new(305.0, 95.0),
                );
                painter.rect_filled(tb_rect, 4.0, Color32::from_rgb(15, 23, 42));
                painter.rect_stroke(tb_rect, 4.0, Stroke::new(1.5_f32, cyan), StrokeKind::Inside);
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 16.0),
                    egui::Align2::LEFT_CENTER,
                    "OPENMBS SHOP FABRICATION",
                    egui::FontId::proportional(13.0),
                    cyan,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 38.0),
                    egui::Align2::LEFT_CENTER,
                    "FRAME: TYPICAL RIGID FRAME RF-1",
                    egui::FontId::proportional(11.0),
                    white,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 58.0),
                    egui::Align2::LEFT_CENTER,
                    "SHEET RF1: RIGID FRAME SHOP ASSEMBLY",
                    egui::FontId::proportional(10.5),
                    gold,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 78.0),
                    egui::Align2::LEFT_CENTER,
                    "SCALE: 1/4\" = 1'-0\" | AISC 360-16 / AWS D1.1",
                    egui::FontId::proportional(10.0),
                    gray,
                );
            }

            2 => {
                // SHEET ER1: ROOF & WALL ERECTION PLAN
                let ox = -b.width_m / 2.0;
                let oy = -len / 2.0;

                let ys = b.frame_y_positions();
                if self.cad_layer_grid {
                    for (idx, &y) in ys.iter().enumerate() {
                        painter.line_segment(
                            [to_screen(ox, oy + y), to_screen(ox + b.width_m, oy + y)],
                            Stroke::new(2.0_f32, cyan),
                        );
                        painter.text(
                            to_screen(ox - 0.8, oy + y),
                            egui::Align2::RIGHT_CENTER,
                            format!("FL{}", idx + 1),
                            egui::FontId::proportional(11.0),
                            white,
                        );
                    }
                }

                if self.cad_layer_steel {
                    let left_lines =
                        (b.left_rafter_length_m() / b.purlin_spacing_m).ceil() as usize;
                    for p_i in 1..left_lines {
                        let frac = p_i as f64 / left_lines.max(1) as f64;
                        let px = frac * b.ridge_x_m;
                        painter.line_segment(
                            [to_screen(ox + px, oy), to_screen(ox + px, oy + len)],
                            Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
                        );
                    }
                    let right_lines =
                        (b.right_rafter_length_m() / b.purlin_spacing_m).ceil() as usize;
                    for p_i in 1..right_lines {
                        let frac = p_i as f64 / right_lines.max(1) as f64;
                        let px = b.width_m - frac * (b.width_m - b.ridge_x_m);
                        painter.line_segment(
                            [to_screen(ox + px, oy), to_screen(ox + px, oy + len)],
                            Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
                        );
                    }
                    painter.line_segment(
                        [
                            to_screen(ox + b.ridge_x_m, oy),
                            to_screen(ox + b.ridge_x_m, oy + len),
                        ],
                        Stroke::new(1.5_f32, gold),
                    );

                    for &bb in &b.braced_bays {
                        if bb < b.bay_lengths_m.len() {
                            let y0 = ys[bb];
                            let y1 = ys[bb + 1];
                            painter.line_segment(
                                [to_screen(ox, oy + y0), to_screen(ox + b.width_m, oy + y1)],
                                Stroke::new(1.8_f32, Color32::from_rgb(251, 146, 60)),
                            );
                            painter.line_segment(
                                [to_screen(ox, oy + y1), to_screen(ox + b.width_m, oy + y0)],
                                Stroke::new(1.8_f32, Color32::from_rgb(251, 146, 60)),
                            );
                        }
                    }
                }

                let tb_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 320.0, rect.bottom() - 110.0),
                    Vec2::new(305.0, 95.0),
                );
                painter.rect_filled(tb_rect, 4.0, Color32::from_rgb(15, 23, 42));
                painter.rect_stroke(tb_rect, 4.0, Stroke::new(1.5_f32, cyan), StrokeKind::Inside);
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 16.0),
                    egui::Align2::LEFT_CENTER,
                    "OPENMBS FIELD ERECTION",
                    egui::FontId::proportional(13.0),
                    cyan,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 38.0),
                    egui::Align2::LEFT_CENTER,
                    format!("PROJECT: {}", self.project.name),
                    egui::FontId::proportional(11.0),
                    white,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 58.0),
                    egui::Align2::LEFT_CENTER,
                    "SHEET ER1: ROOF & WALL ERECTION PLAN",
                    egui::FontId::proportional(10.5),
                    gold,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 78.0),
                    egui::Align2::LEFT_CENTER,
                    "SCALE: 1/16\" = 1'-0\" | FIELD ERECTION ONLY",
                    egui::FontId::proportional(10.0),
                    gray,
                );
            }

            _ => {
                // SHOP CNC: 1:1 COLUMN BASE PLATE PROFILE (from current run detail when available)
                let bp_opt = current_run
                    .as_ref()
                    .and_then(|r| r.detail.base_plates.first());
                let plate_w = bp_opt.map(|bp| bp.plate_width_m).unwrap_or(0.35);
                let plate_h = bp_opt.map(|bp| bp.plate_length_m).unwrap_or(0.55);
                let plate_t_mm = bp_opt
                    .map(|bp| bp.plate_thickness_m * 1000.0)
                    .unwrap_or(20.0);
                let n_anchors = bp_opt.map(|bp| bp.anchor_count).unwrap_or(4);
                let anchor_label = bp_opt
                    .map(|bp| bp.anchor_id.as_str())
                    .unwrap_or("UNSOLVED (RUN F5)");
                let p_s = caliper_scale;

                let bp_center = center;
                let bp_rect = Rect::from_center_size(
                    bp_center,
                    Vec2::new((plate_w as f32) * p_s, (plate_h as f32) * p_s),
                );

                painter.rect_filled(bp_rect, 0.0, Color32::from_rgb(20, 30, 45));
                painter.rect_stroke(bp_rect, 0.0, Stroke::new(2.5_f32, cyan), StrokeKind::Inside);

                let rows = (n_anchors / 2).max(2);
                let h_dx = (plate_w * 0.30) as f32 * p_s;
                let h_dy = (plate_h * 0.30) as f32 * p_s;
                for r_idx in 0..rows {
                    let frac = r_idx as f32 / (rows - 1).max(1) as f32 - 0.5;
                    let hy = frac * 2.0 * h_dy;
                    for hx in [-h_dx, h_dx] {
                        let hp = bp_center + Vec2::new(hx, hy);
                        painter.circle_filled(hp, 7.0, Color32::from_rgb(11, 20, 38));
                        painter.circle_stroke(hp, 7.0, Stroke::new(1.5_f32, gold));
                        painter.line_segment(
                            [hp - Vec2::new(11.0, 0.0), hp + Vec2::new(11.0, 0.0)],
                            Stroke::new(1.0_f32, gray),
                        );
                        painter.line_segment(
                            [hp - Vec2::new(0.0, 11.0), hp + Vec2::new(0.0, 11.0)],
                            Stroke::new(1.0_f32, gray),
                        );
                    }
                }

                let col_web_rect = Rect::from_center_size(
                    bp_center,
                    Vec2::new(0.04 * p_s, (plate_h as f32 * 0.55) * p_s),
                );
                painter.rect_stroke(
                    col_web_rect,
                    0.0,
                    Stroke::new(1.2_f32, Color32::from_rgb(249, 115, 22)),
                    StrokeKind::Inside,
                );

                let tb_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 340.0, rect.bottom() - 110.0),
                    Vec2::new(325.0, 95.0),
                );
                painter.rect_filled(tb_rect, 4.0, Color32::from_rgb(15, 23, 42));
                painter.rect_stroke(tb_rect, 4.0, Stroke::new(1.5_f32, cyan), StrokeKind::Inside);
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 16.0),
                    egui::Align2::LEFT_CENTER,
                    "CNC 1:1 PLATE BURNING",
                    egui::FontId::proportional(13.0),
                    cyan,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 38.0),
                    egui::Align2::LEFT_CENTER,
                    format!(
                        "PART: BP-1 ({:.0}x{:.0} mm)",
                        plate_w * 1000.0,
                        plate_h * 1000.0
                    ),
                    egui::FontId::proportional(11.0),
                    white,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 58.0),
                    egui::Align2::LEFT_CENTER,
                    format!(
                        "THICKNESS: {:.1} mm ({:.2}\")",
                        plate_t_mm,
                        plate_t_mm / 25.4
                    ),
                    egui::FontId::proportional(10.5),
                    gold,
                );
                painter.text(
                    tb_rect.min + Vec2::new(12.0, 78.0),
                    egui::Align2::LEFT_CENTER,
                    format!("ANCHORS: {}x {}", n_anchors, anchor_label),
                    egui::FontId::proportional(10.0),
                    gray,
                );
            }
        }

        // Caliper overlay measurement
        if let (Some(p1), Some(p2)) = (self.cad_caliper_start, self.cad_caliper_end) {
            let (x1, y1) = from_screen(p1);
            let (x2, y2) = from_screen(p2);
            let dist_m = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt();
            let lime = Color32::from_rgb(132, 204, 22);

            painter.line_segment([p1, p2], Stroke::new(2.5_f32, lime));
            painter.circle_filled(p1, 5.0, lime);
            painter.circle_filled(p2, 5.0, lime);

            let mid = Pos2::new((p1.x + p2.x) / 2.0, (p1.y + p2.y) / 2.0 - 18.0);
            let badge_rect = Rect::from_center_size(mid, Vec2::new(180.0, 26.0));
            painter.rect_filled(badge_rect, 4.0, Color32::from_rgb(15, 23, 42));
            painter.rect_stroke(
                badge_rect,
                4.0,
                Stroke::new(1.5_f32, lime),
                StrokeKind::Inside,
            );
            painter.text(
                mid,
                egui::Align2::CENTER_CENTER,
                format!("{:.3} m | {}", dist_m, format_ft_in(Length::from_m(dist_m))),
                egui::FontId::proportional(12.0),
                white,
            );
        }
    }
}
