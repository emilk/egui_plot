use egui::emath::TSTransform;
use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2, vec2};
use egui_plot::{Plot, PlotBounds};

fn check_boxed_zoom(transform: TSTransform) {
    let ctx = Context::default();
    let mut time = 0.0;
    let mut frame = |events: Vec<Event>| {
        time += 0.02;
        let mut result = (Rect::NOTHING, PlotBounds::NOTHING, false);
        let output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                events,
                time: Some(time),
                ..RawInput::default()
            },
            |ui| {
                ui.ctx().set_transform_layer(ui.layer_id(), transform);
                ui.add_space(60.0);
                let plot = Plot::new("transform-test")
                    .width(400.)
                    .height(240.)
                    .show_axes(false)
                    .show_grid(false)
                    .default_x_bounds(0., 10.)
                    .default_y_bounds(0., 10.)
                    .set_margin_fraction(Vec2::ZERO)
                    .show(ui, |_| {});
                result = (
                    *plot.transform.frame(),
                    *plot.transform.bounds(),
                    plot.response.is_pointer_button_down_on(),
                );
            },
        );
        output.drop_without_applying_deltas();
        result
    };
    frame(vec![]);
    let (rect, bounds, _) = frame(vec![]);
    let start = rect.lerp_inside(vec2(0.25, 0.25));
    let end = rect.lerp_inside(vec2(0.75, 0.75));
    let press = transform * start;
    let release = transform * end;
    let btn = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![Event::PointerMoved(press)]);
    let (_, _, owns_press) = frame(vec![btn(press, true)]);
    assert!(owns_press, "the original press must be routed to the test plot");
    frame(vec![Event::PointerMoved(press + vec2(20., 12.))]);
    frame(vec![Event::PointerMoved(release)]);
    frame(vec![btn(release, false)]);
    let (_, result, _) = frame(vec![]);
    assert_eq!(
        bounds,
        PlotBounds::from_min_max([0., 0.], [10., 10.]),
        "the initial plot bounds must span both axes"
    );
    for axis in 0..2 {
        assert!((result.min()[axis] - 2.5).abs() < 1e-5, "{result:?}");
        assert!((result.max()[axis] - 7.5).abs() < 1e-5, "{result:?}");
    }
}

#[test]
fn boxed_zoom_uses_press_and_release_in_plot_coordinates() {
    check_boxed_zoom(TSTransform::IDENTITY);
    check_boxed_zoom(TSTransform::new(vec2(220.0, 110.0), 1.25));
}
