//! Traditional desktop styling and project navigation.
use crate::MbsTab;
use eframe::egui::{self, Color32, RichText, Stroke};

pub const TEXT: Color32 = Color32::from_rgb(32, 32, 32);
pub const SUCCESS: Color32 = Color32::from_rgb(0, 100, 40);
pub const ERROR: Color32 = Color32::from_rgb(170, 20, 20);
pub const WARNING: Color32 = Color32::from_rgb(140, 85, 0);
pub const LINK: Color32 = Color32::from_rgb(0, 65, 130);

pub fn configure(ctx: &egui::Context) {
    // Use the familiar Windows UI font when available; bundled egui fonts remain
    // the fallback on other platforms and machines without this font.
    if let Some(windows) = std::env::var_os("WINDIR")
        && let Ok(bytes) = std::fs::read(std::path::Path::new(&windows).join("Fonts/segoeui.ttf"))
    {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "desktop_ui".into(),
            egui::FontData::from_owned(bytes).into(),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "desktop_ui".into());
        ctx.set_fonts(fonts);
    }
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.visuals.panel_fill = Color32::from_rgb(240, 240, 240);
    style.visuals.window_fill = Color32::from_rgb(240, 240, 240);
    style.visuals.extreme_bg_color = Color32::WHITE;
    style.visuals.faint_bg_color = Color32::from_rgb(233, 237, 242);
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.selection.bg_fill = Color32::from_rgb(201, 222, 245);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, LINK);
    style.visuals.window_corner_radius = egui::CornerRadius::ZERO;
    style.visuals.menu_corner_radius = egui::CornerRadius::ZERO;
    for widget in [
        &mut style.visuals.widgets.noninteractive,
        &mut style.visuals.widgets.inactive,
        &mut style.visuals.widgets.hovered,
        &mut style.visuals.widgets.active,
        &mut style.visuals.widgets.open,
    ] {
        widget.corner_radius = egui::CornerRadius::ZERO;
        widget.fg_stroke = Stroke::new(1.0_f32, TEXT);
        widget.bg_stroke = Stroke::new(1.0_f32, Color32::from_gray(165));
    }
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(7.0, 3.0);
    style.spacing.interact_size = egui::vec2(40.0, 22.0);
    style.spacing.window_margin = egui::Margin::same(8);
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
    style
        .text_styles
        .insert(egui::TextStyle::Heading, egui::FontId::proportional(15.0));
    ctx.set_style(style);
}

impl MbsTab {
    pub fn title(self) -> &'static str {
        match self {
            Self::Dashboard => "Project Summary",
            Self::Projects => "Project / Buildings",
            Self::Shape => "Building Geometry",
            Self::BaySpacing => "Bay Spacing",
            Self::RigidFrames => "Rigid Frames",
            Self::SecondaryFraming => "Secondary Members",
            Self::Openings => "Wall Openings",
            Self::FeaturesCranes => "Extensions / Cranes",
            Self::MiniStorage => "Mini Storage",
            Self::CodesLoads => "Design Criteria / Loads",
            Self::EngineeringReview => "Frame Analysis",
            Self::Detailing => "Connection Design",
            Self::QualityControl => "Verification / Issues",
            Self::DrawingSheets => "Drawings",
            Self::BillOfMaterials => "Material List",
            Self::Costing => "Cost Estimate",
            Self::Manufacturing => "Work Orders",
            Self::Shipping => "Shipping List",
            Self::Inventory => "Manufacturer Database",
            Self::AdminRoles => "Administration",
        }
    }
}

pub fn navigation(ctx: &egui::Context, active: &mut MbsTab, filter: &mut String) {
    egui::SidePanel::left("workspace_navigation")
        .resizable(true)
        .default_width(210.0)
        .min_width(170.0)
        .show(ctx, |ui| {
            ui.label(RichText::new("Project Explorer").strong());
            ui.separator();
            ui.add(
                egui::TextEdit::singleline(filter)
                    .hint_text("Filter items")
                    .desired_width(f32::INFINITY),
            );
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (group, entries) in [
                    ("Project", vec![MbsTab::Dashboard, MbsTab::Projects]),
                    (
                        "Building Input",
                        vec![
                            MbsTab::Shape,
                            MbsTab::BaySpacing,
                            MbsTab::RigidFrames,
                            MbsTab::SecondaryFraming,
                            MbsTab::Openings,
                            MbsTab::FeaturesCranes,
                            MbsTab::MiniStorage,
                        ],
                    ),
                    (
                        "Engineering",
                        vec![
                            MbsTab::CodesLoads,
                            MbsTab::EngineeringReview,
                            MbsTab::Detailing,
                            MbsTab::QualityControl,
                        ],
                    ),
                    (
                        "Reports / Production",
                        vec![
                            MbsTab::DrawingSheets,
                            MbsTab::BillOfMaterials,
                            MbsTab::Costing,
                            MbsTab::Manufacturing,
                            MbsTab::Shipping,
                        ],
                    ),
                    ("Setup", vec![MbsTab::Inventory, MbsTab::AdminRoles]),
                ] {
                    let items: Vec<_> = entries
                        .into_iter()
                        .filter(|t| t.title().to_lowercase().contains(&filter.to_lowercase()))
                        .collect();
                    if items.is_empty() {
                        continue;
                    }
                    egui::CollapsingHeader::new(RichText::new(group).strong())
                        .default_open(true)
                        .show(ui, |ui| {
                            for tab in items {
                                let icon_color = if *active == tab {
                                    LINK
                                } else {
                                    Color32::from_rgb(75, 85, 99)
                                };
                                if crate::icons::nav_item(
                                    ui,
                                    *active == tab,
                                    tab.icon(),
                                    tab.title(),
                                    icon_color,
                                )
                                .clicked()
                                {
                                    *active = tab;
                                }
                            }
                        });
                }
            });
        });
}
