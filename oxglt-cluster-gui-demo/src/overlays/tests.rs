use eframe::egui;

use crate::app::{Config, DemoApp, UiMode};

fn test_app(ctx: &egui::Context) -> DemoApp {
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    DemoApp::new(
        &cc,
        Config {
            resource_pack: None,
            tps: 10,
            play: false,
            floor: true,
            auto_discover: false,
        },
    )
}

#[test]
fn pause_inventory_packs_and_help_overlays_render() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let mut time = 0.0;
    for mode in [
        UiMode::Pause,
        UiMode::Inventory,
        UiMode::ResourcePacks,
        UiMode::Help,
    ] {
        app.mode = mode;
        time += 0.016;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                focused: true,
                time: Some(time),
                ..Default::default()
            },
            |ui| {
                egui::CentralPanel::no_frame().show(ui, |ui| {
                    app.paint_scene(ui);
                });
                app.show_overlays(&ctx);
            },
        );
        assert!(!output.shapes.is_empty(), "overlay {mode:?} drew nothing");
        output.textures_delta.clear();
    }
}

#[test]
fn inventory_item_grid_selects_hotbar_slot() {
    let ctx = egui::Context::default();
    let mut app = test_app(&ctx);
    // Exercise the selection path directly (the UI button calls select_slot).
    app.select_slot(0);
    assert_eq!(app.selected_kind().name(), "Stone");
    app.select_slot(8);
    assert_eq!(app.selected_kind().name(), "Observer");
    assert_eq!(app.mode, UiMode::Playing);
}
