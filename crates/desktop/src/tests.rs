use super::*;
#[test]
fn unsaved_close_requires_choice_and_failed_save_cannot_close() {
    let mut app = App::default();
    assert!(app.request_close());
    app.project.name = "Unsaved change".into();
    assert!(!app.request_close());
    assert!(app.confirm_close);
    app.resolve_close(CloseChoice::Cancel, false);
    assert!(!app.allow_close);
    assert!(!app.confirm_close);
    assert_eq!(app.project.name, "Unsaved change");
    assert!(!app.request_close());
    app.path = Some(std::env::temp_dir()); // Saving a file onto a directory fails.
    let saved = app.save(false);
    assert!(!saved);
    app.resolve_close(CloseChoice::Save, saved);
    assert!(!app.allow_close);
    assert!(app.confirm_close);
    app.resolve_close(CloseChoice::Discard, false);
    assert!(app.request_close());
    app.allow_close = false;
    app.resolve_close(CloseChoice::Save, true);
    assert!(app.allow_close);
}
#[test]
fn deleting_any_opening_removes_exactly_one_and_preserves_other_ids() {
    for index in 0..3 {
        let mut app = App::default();
        app.project.building.openings = (0..3)
            .map(|i| WallOpening {
                id: format!("O{i}"),
                wall: WallSide::LeftSidewall,
                offset_m: i as f64 * 4.0,
                sill_m: 0.0,
                width_m: 2.0,
                height_m: 2.0,
                shop_framed: true,
            })
            .collect();
        app.selected_opening = Some(format!("O{index}"));
        assert!(app.remove_opening(index));
        assert_eq!(app.project.building.openings.len(), 2);
        assert!(app.selected_opening.is_none());
        for i in 0..3 {
            assert_eq!(
                app.project
                    .building
                    .openings
                    .iter()
                    .any(|o| o.id == format!("O{i}")),
                i != index
            );
        }
        assert!(!app.remove_opening(99));
    }
}

#[test]
fn compact_viewport_toolbar_stays_within_document_width() {
    let context = egui::Context::default();
    workspace::configure(&context);
    let mut app = App::default();
    for width in [420.0, 680.0, 1000.0] {
        for mode in [ViewportMode::Isometric3D, ViewportMode::CADViewer2D] {
            app.view_mode = mode;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 600.0))),
                ..Default::default()
            };
            let _ = context.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let available = ui.available_width();
                    app.draw_viewport(ui);
                    assert!(
                        ui.min_rect().width() <= available + 1.0,
                        "Viewport controls overflow at width {width}: {} > {available}",
                        ui.min_rect().width()
                    );
                });
            });
        }
    }
}

#[test]
fn replacing_document_clears_old_path_history_selection_and_worker() {
    let mut app = App {
        path: Some(PathBuf::from("old-project.json")),
        selected_bay: Some(5),
        ..Default::default()
    };
    app.project.name = "Old edit".into();
    app.record_edit();
    app.start_solve();
    let next = EngineeringProject {
        name: "New document".into(),
        ..Default::default()
    };
    app.install_document(next.clone(), None);
    assert!(app.path.is_none());
    assert!(app.job.is_none());
    assert!(app.undo.is_empty());
    assert!(app.selected_bay.is_none());
    assert_eq!(app.project, next);
    app.record_edit();
    assert!(app.undo.is_empty());
}

#[test]
fn history_tracks_toolbar_and_geometry_and_preserves_redo() {
    let mut app = App::default();
    let initial = app.project.clone();
    app.project.unit_system = UnitSystem::MetricSI;
    app.project.drawing_control.unit_system = UnitSystem::MetricSI;
    app.record_edit();
    let units = app.project.clone();
    app.project.building.bay_lengths_m[0] += 1.0;
    app.record_edit();
    let edited = app.project.clone();
    app.undo_edit();
    assert_eq!(app.project, units);
    app.record_edit(); // Idle rendering must not consume redo history.
    app.redo_edit();
    assert_eq!(app.project, edited);
    app.undo_edit();
    app.undo_edit();
    assert_eq!(app.project, initial);
    app.project.name = "New branch".into();
    app.record_edit();
    assert!(app.redo.is_empty());
}

#[test]
fn result_pages_render_with_and_without_current_results() {
    let context = egui::Context::default();
    let mut app = App::default();
    app.run = Some(openmbs_core::process_peb(&app.project).unwrap());
    for tab in [
        MbsTab::EngineeringReview,
        MbsTab::Detailing,
        MbsTab::BillOfMaterials,
        MbsTab::QualityControl,
    ] {
        app.active_tab = tab;
        let _ = context.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.draw_tab_content(ui));
        });
    }
    app.project.building.width_m += 1.0;
    let _ = context.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| app.draw_tab_content(ui));
    });
}

#[test]
fn editing_during_analysis_does_not_install_outdated_results() {
    let mut app = App::default();
    app.start_solve();
    app.project.name = "Edited during analysis".into();
    let context = egui::Context::default();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while app.job.is_some() && std::time::Instant::now() < deadline {
        app.poll_job(&context);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(app.job.is_none());
    assert!(app.run.is_none());
    assert_eq!(app.project.name, "Edited during analysis");
    assert!(app.message.contains("Inputs changed"));
}

#[test]
fn pending_new_project_prompts_on_dirty_and_opens_wizard_on_discard() {
    let mut app = App::default();
    app.request_action(PendingAction::NewProject);
    assert!(app.show_wizard);
    assert!(!app.confirm_close);

    app.show_wizard = false;
    app.project.name = "Unsaved edit".into();
    app.request_action(PendingAction::NewProject);
    assert!(app.confirm_close);
    assert!(!app.show_wizard);
    assert_eq!(app.pending_action, PendingAction::NewProject);

    app.resolve_close(CloseChoice::Cancel, false);
    assert!(!app.confirm_close);
    assert!(!app.show_wizard);

    app.request_action(PendingAction::NewProject);
    app.resolve_close(CloseChoice::Discard, false);
    assert!(!app.confirm_close);
    assert!(app.show_wizard);
    assert!(!app.allow_close);
}

#[test]
fn app_starts_on_home_screen_and_enters_workspace_on_open_or_template() {
    let context = egui::Context::default();
    workspace::configure(&context);
    let mut app = App::default();
    assert!(app.show_home);
    let _ = context.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            ..Default::default()
        },
        |ctx| app.draw_home_screen(ctx),
    );
    assert!(app.show_home);

    app.open_template_project(0);
    assert!(!app.show_home);

    app.project.name = "Dirty edit".into();
    app.request_action(PendingAction::ReturnHome);
    assert!(app.confirm_close);
    assert_eq!(app.pending_action, PendingAction::ReturnHome);
    app.resolve_close(CloseChoice::Discard, false);
    assert!(app.show_home);
    assert!(app.may_discard());
}
