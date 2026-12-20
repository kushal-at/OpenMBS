//! Lightweight vector UI icons rendered directly via `egui::Painter`.
//! Works at every DPI with zero missing font glyphs and zero external assets.

use crate::MbsTab;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Open,
    Save,
    Undo,
    Redo,
    Play,
    Optimize,
    Export,
    Dashboard,
    Projects,
    Shape,
    Grid,
    Frame,
    Secondary,
    Opening,
    Crane,
    Storage,
    Loads,
    Chart,
    Bolt,
    Check,
    Drawing,
    List,
    Currency,
    Factory,
    Truck,
    Database,
    Shield,
    Plus,
    Home,
}

impl MbsTab {
    pub fn icon(self) -> Icon {
        match self {
            Self::Dashboard => Icon::Dashboard,
            Self::Projects => Icon::Projects,
            Self::Shape => Icon::Shape,
            Self::BaySpacing => Icon::Grid,
            Self::RigidFrames => Icon::Frame,
            Self::SecondaryFraming => Icon::Secondary,
            Self::Openings => Icon::Opening,
            Self::FeaturesCranes => Icon::Crane,
            Self::MiniStorage => Icon::Storage,
            Self::CodesLoads => Icon::Loads,
            Self::EngineeringReview => Icon::Chart,
            Self::Detailing => Icon::Bolt,
            Self::QualityControl => Icon::Check,
            Self::DrawingSheets => Icon::Drawing,
            Self::BillOfMaterials => Icon::List,
            Self::Costing => Icon::Currency,
            Self::Manufacturing => Icon::Factory,
            Self::Shipping => Icon::Truck,
            Self::Inventory => Icon::Database,
            Self::AdminRoles => Icon::Shield,
        }
    }
}

/// Draw a 1:1 normalized vector icon inside `rect` using `color`.
pub fn paint(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = Stroke::new(1.35_f32, color);
    let p = |x: f32, y: f32| -> Pos2 {
        Pos2::new(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    let line = |a: (f32, f32), b: (f32, f32)| {
        painter.line_segment([p(a.0, a.1), p(b.0, b.1)], s);
    };
    let poly = |pts: &[(f32, f32)], closed: bool| {
        let v: Vec<Pos2> = pts.iter().map(|&(x, y)| p(x, y)).collect();
        if closed {
            painter.add(egui::Shape::closed_line(v, s));
        } else {
            painter.add(egui::Shape::line(v, s));
        }
    };

    match icon {
        Icon::Open => {
            poly(
                &[
                    (0.10, 0.25),
                    (0.42, 0.25),
                    (0.52, 0.38),
                    (0.90, 0.38),
                    (0.90, 0.82),
                    (0.10, 0.82),
                ],
                true,
            );
        }
        Icon::Save => {
            poly(
                &[
                    (0.16, 0.14),
                    (0.74, 0.14),
                    (0.86, 0.28),
                    (0.86, 0.86),
                    (0.16, 0.86),
                ],
                true,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.30, 0.14), p(0.68, 0.40)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.28, 0.56), p(0.72, 0.86)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
        }
        Icon::Undo => {
            poly(&[(0.42, 0.22), (0.16, 0.46), (0.42, 0.70)], false);
            poly(
                &[(0.18, 0.46), (0.68, 0.46), (0.84, 0.60), (0.84, 0.78)],
                false,
            );
        }
        Icon::Redo => {
            poly(&[(0.58, 0.22), (0.84, 0.46), (0.58, 0.70)], false);
            poly(
                &[(0.82, 0.46), (0.32, 0.46), (0.16, 0.60), (0.16, 0.78)],
                false,
            );
        }
        Icon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.24, 0.16), p(0.86, 0.50), p(0.24, 0.84)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Optimize => {
            // Sliders / tuning icon
            line((0.14, 0.28), (0.86, 0.28));
            line((0.14, 0.52), (0.86, 0.52));
            line((0.14, 0.76), (0.86, 0.76));
            painter.circle_filled(p(0.36, 0.28), rect.width() * 0.10, color);
            painter.circle_filled(p(0.68, 0.52), rect.width() * 0.10, color);
            painter.circle_filled(p(0.42, 0.76), rect.width() * 0.10, color);
        }
        Icon::Export => {
            poly(
                &[(0.16, 0.62), (0.16, 0.86), (0.84, 0.86), (0.84, 0.62)],
                false,
            );
            line((0.50, 0.66), (0.50, 0.16));
            poly(&[(0.30, 0.34), (0.50, 0.14), (0.70, 0.34)], false);
        }
        Icon::Dashboard => {
            for (x0, y0, x1, y1) in [
                (0.14, 0.14, 0.46, 0.46),
                (0.54, 0.14, 0.86, 0.46),
                (0.14, 0.54, 0.46, 0.86),
                (0.54, 0.54, 0.86, 0.86),
            ] {
                painter.rect_stroke(
                    Rect::from_min_max(p(x0, y0), p(x1, y1)),
                    0.0,
                    s,
                    egui::StrokeKind::Inside,
                );
            }
        }
        Icon::Projects => {
            poly(
                &[(0.12, 0.84), (0.12, 0.32), (0.48, 0.16), (0.48, 0.84)],
                true,
            );
            poly(
                &[(0.48, 0.42), (0.88, 0.42), (0.88, 0.84), (0.48, 0.84)],
                true,
            );
        }
        Icon::Shape => {
            // Gable building outline
            poly(
                &[
                    (0.12, 0.84),
                    (0.12, 0.42),
                    (0.50, 0.16),
                    (0.88, 0.42),
                    (0.88, 0.84),
                ],
                true,
            );
        }
        Icon::Grid => {
            line((0.14, 0.28), (0.86, 0.28));
            line((0.14, 0.56), (0.86, 0.56));
            line((0.14, 0.84), (0.86, 0.84));
            line((0.22, 0.16), (0.22, 0.86));
            line((0.50, 0.16), (0.50, 0.86));
            line((0.78, 0.16), (0.78, 0.86));
        }
        Icon::Frame => {
            // Portal rigid frame
            poly(
                &[
                    (0.16, 0.86),
                    (0.16, 0.42),
                    (0.50, 0.16),
                    (0.84, 0.42),
                    (0.84, 0.86),
                ],
                false,
            );
            line((0.16, 0.46), (0.28, 0.34));
            line((0.84, 0.46), (0.72, 0.34));
        }
        Icon::Secondary => {
            line((0.14, 0.22), (0.86, 0.22));
            line((0.14, 0.50), (0.86, 0.50));
            line((0.14, 0.78), (0.86, 0.78));
            line((0.28, 0.22), (0.72, 0.50));
            line((0.72, 0.50), (0.28, 0.78));
        }
        Icon::Opening => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.16), p(0.84, 0.86)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
            line((0.30, 0.86), (0.30, 0.36));
            line((0.70, 0.86), (0.70, 0.36));
            line((0.30, 0.36), (0.70, 0.36));
        }
        Icon::Crane => {
            line((0.18, 0.86), (0.18, 0.20));
            line((0.14, 0.24), (0.86, 0.24));
            line((0.68, 0.24), (0.68, 0.58));
            painter.circle_stroke(p(0.68, 0.68), rect.width() * 0.10, s);
        }
        Icon::Storage => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.12, 0.24), p(0.88, 0.84)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
            line((0.38, 0.24), (0.38, 0.84));
            line((0.64, 0.24), (0.64, 0.84));
            line((0.12, 0.54), (0.88, 0.54));
        }
        Icon::Loads => {
            // Downward force arrows onto beam
            line((0.12, 0.80), (0.88, 0.80));
            for x in [0.24, 0.50, 0.76] {
                line((x, 0.18), (x, 0.68));
                poly(&[(x - 0.10, 0.54), (x, 0.68), (x + 0.10, 0.54)], false);
            }
        }
        Icon::Chart => {
            poly(&[(0.14, 0.16), (0.14, 0.84), (0.86, 0.84)], false);
            poly(
                &[(0.24, 0.68), (0.42, 0.44), (0.60, 0.56), (0.80, 0.24)],
                false,
            );
        }
        Icon::Bolt => {
            // Hex bolt head
            poly(
                &[
                    (0.50, 0.14),
                    (0.82, 0.32),
                    (0.82, 0.68),
                    (0.50, 0.86),
                    (0.18, 0.68),
                    (0.18, 0.32),
                ],
                true,
            );
            painter.circle_stroke(p(0.50, 0.50), rect.width() * 0.14, s);
        }
        Icon::Check => {
            painter.circle_stroke(p(0.50, 0.50), rect.width() * 0.36, s);
            poly(&[(0.32, 0.52), (0.45, 0.66), (0.70, 0.36)], false);
        }
        Icon::Drawing => {
            poly(
                &[
                    (0.20, 0.14),
                    (0.64, 0.14),
                    (0.82, 0.32),
                    (0.82, 0.86),
                    (0.20, 0.86),
                ],
                true,
            );
            line((0.32, 0.48), (0.70, 0.48));
            line((0.32, 0.66), (0.58, 0.66));
        }
        Icon::List => {
            for y in [0.26, 0.50, 0.74] {
                painter.circle_filled(p(0.20, y), rect.width() * 0.06, color);
                line((0.34, y), (0.84, y));
            }
        }
        Icon::Currency => {
            painter.circle_stroke(p(0.50, 0.50), rect.width() * 0.36, s);
            line((0.50, 0.24), (0.50, 0.76));
            poly(
                &[
                    (0.62, 0.36),
                    (0.42, 0.36),
                    (0.40, 0.49),
                    (0.60, 0.51),
                    (0.58, 0.64),
                    (0.38, 0.64),
                ],
                false,
            );
        }
        Icon::Factory => {
            poly(
                &[
                    (0.14, 0.84),
                    (0.14, 0.44),
                    (0.38, 0.58),
                    (0.38, 0.44),
                    (0.62, 0.58),
                    (0.62, 0.22),
                    (0.86, 0.22),
                    (0.86, 0.84),
                ],
                true,
            );
        }
        Icon::Truck => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.10, 0.28), p(0.62, 0.70)),
                0.0,
                s,
                egui::StrokeKind::Inside,
            );
            poly(
                &[
                    (0.62, 0.40),
                    (0.82, 0.40),
                    (0.90, 0.56),
                    (0.90, 0.70),
                    (0.62, 0.70),
                ],
                true,
            );
            painter.circle_stroke(p(0.28, 0.74), rect.width() * 0.09, s);
            painter.circle_stroke(p(0.74, 0.74), rect.width() * 0.09, s);
        }
        Icon::Database => {
            let rx = rect.width() * 0.34;
            let ry = rect.height() * 0.12;
            painter.add(egui::Shape::ellipse_stroke(
                p(0.50, 0.26),
                Vec2::new(rx, ry),
                s,
            ));
            line((0.16, 0.26), (0.16, 0.74));
            line((0.84, 0.26), (0.84, 0.74));
            painter.add(egui::Shape::ellipse_stroke(
                p(0.50, 0.50),
                Vec2::new(rx, ry),
                s,
            ));
            painter.add(egui::Shape::ellipse_stroke(
                p(0.50, 0.74),
                Vec2::new(rx, ry),
                s,
            ));
        }
        Icon::Shield => {
            poly(
                &[
                    (0.50, 0.14),
                    (0.84, 0.26),
                    (0.80, 0.58),
                    (0.50, 0.86),
                    (0.20, 0.58),
                    (0.16, 0.26),
                ],
                true,
            );
        }
        Icon::Plus => {
            line((0.50, 0.18), (0.50, 0.82));
            line((0.18, 0.50), (0.82, 0.50));
        }
        Icon::Home => {
            poly(&[(0.12, 0.50), (0.50, 0.16), (0.88, 0.50)], false);
            poly(
                &[(0.22, 0.44), (0.22, 0.84), (0.78, 0.84), (0.78, 0.44)],
                false,
            );
            poly(
                &[(0.42, 0.84), (0.42, 0.60), (0.58, 0.60), (0.58, 0.84)],
                false,
            );
        }
    }
}

/// Reserve a square slot and paint an icon inline.
pub fn inline(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint(ui.painter(), rect, icon, color);
}

/// Compact button with a leading vector icon.
pub fn button(ui: &mut egui::Ui, icon: Icon, label: &str, color: Color32) -> egui::Response {
    let text_galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::TextStyle::Button.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    let icon_sz = 14.0;
    let gap = 5.0;
    let pad = ui.spacing().button_padding;
    let desired = Vec2::new(
        pad.x * 2.0 + icon_sz + gap + text_galley.size().x,
        (pad.y * 2.0 + text_galley.size().y.max(icon_sz)).max(ui.spacing().interact_size.y),
    );
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            visuals.corner_radius,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let icon_color = if ui.is_enabled() {
            color
        } else {
            visuals.text_color()
        };
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + pad.x + icon_sz * 0.5, rect.center().y),
            Vec2::splat(icon_sz),
        );
        paint(ui.painter(), icon_rect, icon, icon_color);
        let text_pos = Pos2::new(
            icon_rect.right() + gap,
            rect.center().y - text_galley.size().y * 0.5,
        );
        ui.painter()
            .galley(text_pos, text_galley, visuals.text_color());
    }
    response
}

/// Selectable navigation row with a leading vector icon.
pub fn nav_item(
    ui: &mut egui::Ui,
    selected: bool,
    icon: Icon,
    label: &str,
    icon_color: Color32,
) -> egui::Response {
    let text_color = if selected {
        ui.visuals().strong_text_color()
    } else {
        ui.visuals().text_color()
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        egui::TextStyle::Body.resolve(ui.style()),
        text_color,
    );
    let icon_sz = 14.0;
    let gap = 6.0;
    let h = galley.size().y.max(icon_sz) + 6.0;
    let desired = Vec2::new(
        ui.available_width()
            .max(icon_sz + gap + galley.size().x + 8.0),
        h,
    );
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        if selected {
            ui.painter().rect(
                rect,
                egui::CornerRadius::ZERO,
                ui.visuals().selection.bg_fill,
                ui.visuals().selection.stroke,
                egui::StrokeKind::Inside,
            );
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::ZERO, ui.visuals().faint_bg_color);
        }
        let icon_rect = Rect::from_center_size(
            Pos2::new(rect.left() + 11.0, rect.center().y),
            Vec2::splat(icon_sz),
        );
        paint(ui.painter(), icon_rect, icon, icon_color);
        let text_pos = Pos2::new(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, text_color);
    }
    response
}
