use egui::{Event, Pos2, Rect, Shape, pos2};
use egui_kittest::{Harness, kittest::Queryable as _};
use egui_plot::{Legend, Plot, Points};

fn paints_segment(shape: &Shape, from: Pos2, to: Pos2) -> bool {
    match shape {
        Shape::Vec(shapes) => shapes.iter().any(|shape| paints_segment(shape, from, to)),
        Shape::LineSegment { points: [a, b], .. } => {
            (a.distance(from) < 0.01 && b.distance(to) < 0.01) || (b.distance(from) < 0.01 && a.distance(to) < 0.01)
        }
        _ => false,
    }
}

#[test]
fn free_crosshair_hides_in_legend_gap_and_returns_over_plot() {
    let mut harness = Harness::new_ui_state(
        |ui, frame| {
            let response = Plot::new("legend gap")
                .legend(Legend::default())
                .show_axes(false)
                .show_grid(false)
                .show(ui, |plot_ui| {
                    for (label, x) in [("A", 0.0), ("B", 1.0)] {
                        plot_ui.points(Points::new(label, vec![[x, 0.0]]).allow_hover(false));
                    }
                });
            *frame = *response.transform.frame();
        },
        Rect::NOTHING,
    );

    let upper = harness.get_by_label("A").rect();
    let lower = harness.get_by_label("B").rect();
    assert!(upper.bottom() < lower.top(), "the legend rows must have a gap");
    let gap = pos2(upper.center().x, upper.bottom().midpoint(lower.top()));
    assert!(lower.x_range().contains(gap.x), "the gap must lie within both rows");
    let frame = *harness.state();
    let clear = frame.center();
    assert!(
        clear.x < upper.left().min(lower.left()),
        "the control must be outside the legend"
    );

    for (pointer, visible) in [(gap, false), (clear, true)] {
        harness.event(Event::PointerMoved(pointer));
        harness.run_steps(2);
        for (from, to) in [
            (pos2(frame.left(), pointer.y), pos2(frame.right(), pointer.y)),
            (pos2(pointer.x, frame.top()), pos2(pointer.x, frame.bottom())),
        ] {
            let painted = harness
                .output()
                .shapes
                .iter()
                .any(|shape| paints_segment(&shape.shape, from, to));
            assert_eq!(painted, visible, "crosshair segment {from:?} to {to:?}");
        }
    }
}
