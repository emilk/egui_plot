use super::LineExample;
use eframe::egui;
use egui::Pos2;

#[test]
fn square_view_fits_the_available_space() {
    for size in [egui::vec2(640.0, 240.0), egui::vec2(240.0, 640.0)] {
        let mut example = LineExample {
            square: true,
            ..Default::default()
        };
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
            ..Default::default()
        };
        egui::Context::default()
            .run_ui(input, |ui| {
                let available = ui.available_rect_before_wrap();
                let rect = example.show_plot(ui).rect;
                assert_eq!(rect.width(), rect.height());
                assert!(available.contains_rect(rect), "{rect:?} outside {available:?}");
            })
            .drop_without_applying_deltas();
    }
}
