use eframe::egui;
use egui::RichText;
use egui::ScrollArea;
use egui::Vec2;
use egui::special_emojis::GITHUB;
use examples_utils::PlotExample;

const GITHUB_URL: &str = "https://github.com/emilk/egui_plot";

pub struct DemoGallery {
    /// All instantiated examples.
    examples: Vec<Box<dyn PlotExample>>,

    /// Index of the currently selected example in `examples`.
    current_example: Option<usize>,

    /// Cached thumbnail textures, aligned with `examples` by index.
    thumbnail_textures: Vec<egui::TextureHandle>,
}

impl eframe::App for DemoGallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let screen_rect = ui.max_rect();
        let is_small_screen = screen_rect.width() < 1024.0;

        Self::top_bar(ui);
        if !is_small_screen && let Some(index) = self.current_example {
            self.info_panel(ui, index);
        }
        self.thumbnails_panel(ui, screen_rect.width() / 3.0);
        self.demo_panel(ui);
    }
}

impl DemoGallery {
    // Target image size in logical points, independent of the source texture resolution.
    const THUMBNAIL_SIZE: f32 = 110.0;
    const MAX_COLUMNS: usize = 3;

    fn thumbnail_layout(available: f32, padding: f32, gap: f32) -> (usize, f32) {
        let columns =
            (((available + gap) / (Self::THUMBNAIL_SIZE + padding + gap)).floor() as usize).clamp(1, Self::MAX_COLUMNS);
        let size = (available - padding).clamp(0.0, Self::THUMBNAIL_SIZE);
        (columns, size)
    }

    pub fn new(ctx: &egui::Context) -> Self {
        let examples: Vec<Box<dyn PlotExample>> = vec![
            Box::new(borrow_points::BorrowPointsExample::default()),
            Box::new(box_plot::BoxPlotExample::default()),
            Box::new(custom_axes::CustomAxesExample::default()),
            Box::new(custom_plot_manipulation::CustomPlotManipulationExample::default()),
            Box::new(filled_area::FilledAreaExample::default()),
            Box::new(heatmap::HeatmapDemo::default()),
            Box::new(histogram::HistogramExample::default()),
            Box::new(interaction::InteractionExample::default()),
            Box::new(items::ItemsExample::default()),
            Box::new(legend::LegendExample::default()),
            Box::new(legend_sort::LegendSortExample::default()),
            Box::new(lines::LineExample::default()),
            Box::new(linked_axes::LinkedAxesExample::default()),
            Box::new(markers::MarkerDemo::default()),
            Box::new(performance_lines::PerformanceLinesDemo::default()),
            Box::new(performance_markers::PerformanceMarkersDemo::default()),
            Box::new(plot_span::PlotSpanDemo::default()),
            Box::new(save_plot::SavePlotExample::default()),
            Box::new(stacked_bar::StackedBarExample::default()),
        ];
        let thumbnail_textures = Self::load_thumbnails(ctx, &examples);

        Self {
            examples,
            current_example: None,
            thumbnail_textures,
        }
    }

    fn top_bar(ui: &mut egui::Ui) {
        egui::Panel::top("top_panel").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                egui::widgets::global_theme_preference_buttons(ui);

                ui.add_space(16.0);
                ui.hyperlink_to(format!("{GITHUB} egui_plot on GitHub"), GITHUB_URL);
            });
        });
    }

    fn thumbnails_panel(&mut self, ui: &mut egui::Ui, default_width: f32) {
        // Grid spacing only falls between columns. Include the button padding in every column.
        let spacing = ui.spacing();
        let padding = 2.0 * spacing.button_padding.x.round();
        let gap = spacing.item_spacing.x.round();
        let frame = egui::Frame::side_top_panel(ui.style());
        let separator = ui.visuals().widgets.noninteractive.bg_stroke.width.round();
        let margins = frame.total_margin().sum().x + separator + spacing.scroll.allocated_width();
        let max_width = (Self::THUMBNAIL_SIZE + padding + gap) * Self::MAX_COLUMNS as f32 - gap + margins;
        let heading = egui::TextStyle::Heading.resolve(ui.style());
        let heading_width = ui.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap("Examples".into(), heading, ui.visuals().text_color())
                .size()
                .x
        });
        egui::Panel::left("examples_panel")
            .default_size(default_width)
            .min_size(heading_width + margins)
            .max_size(max_width)
            .resizable(true)
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    let (num_columns, size) = Self::thumbnail_layout(ui.available_width(), padding, gap);

                    ui.heading("Examples");
                    ui.separator();

                    let num_examples = self.examples.len();
                    egui::Grid::new("examples_grid").show(ui, |ui| {
                        for index in 0..num_examples {
                            self.make_cell(index, ui, size);
                            if (index + 1) % num_columns == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
            });
    }

    fn info_panel(&mut self, ui: &mut egui::Ui, index: usize) {
        egui::Panel::right("info_panel")
            .resizable(true)
            .default_size(600.0)
            .show(ui, |ui| {
                let example = &mut self.examples[index];
                ui.label(RichText::new(example.title()).heading());
                ui.separator();

                ui.label(RichText::new(example.description()).line_height(Some(20.0)));

                ui.horizontal_wrapped(|ui| {
                    ui.label("Tags:");
                    for &tag in example.tags() {
                        ui.label(
                            RichText::new(tag)
                                .background_color(ui.visuals().widgets.inactive.bg_fill)
                                .small(),
                        );
                    }
                });
                ui.separator();

                ui.horizontal(|ui| {
                    ui.label(format!("Code of `{}` see also on ", example.name()));
                    ui.hyperlink_to(
                        format!("{GITHUB} Github"),
                        format!("{GITHUB_URL}/tree/main/examples/{}", example.name()),
                    );
                });
                let source_code = String::from_utf8_lossy(example.code_bytes());
                ScrollArea::both().show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                    let code_theme = egui_extras::syntax_highlighting::CodeTheme::from_style(ui.style());
                    egui_extras::syntax_highlighting::code_view_ui(ui, &code_theme, &source_code, "rs");
                });
            });
    }

    fn demo_panel(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(index) = self.current_example {
                ui.vertical(|ui| {
                    self.examples[index].show_controls(ui);
                    ui.separator();
                    self.examples[index].show_ui(ui);
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.heading("Select an example from the left panel");
                });
            }
        });
    }

    fn load_thumbnails(ctx: &egui::Context, examples: &[Box<dyn PlotExample>]) -> Vec<egui::TextureHandle> {
        let mut thumbnail_textures = Vec::with_capacity(examples.len());

        for example in examples {
            let image = image::load_from_memory(example.thumbnail_bytes())
                .unwrap_or_else(|_| image::DynamicImage::new_rgba8(1, 1));
            let image = image.to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());

            let texture = ctx.load_texture(example.name(), color_image, egui::TextureOptions::default());
            thumbnail_textures.push(texture);
        }

        thumbnail_textures
    }

    fn make_cell(&mut self, index: usize, ui: &mut egui::Ui, size: f32) {
        let is_selected = self.current_example == Some(index);

        let button = {
            let texture = &self.thumbnail_textures[index];
            let image = egui::Image::new((texture.id(), Vec2::splat(size)));
            // Button::image caps the image at the text height.
            let mut button = egui::Button::new(image);

            if is_selected {
                button = button.fill(ui.visuals().selection.bg_fill);
            }

            ui.add(button)
        }
        .on_hover_text_at_pointer(format!(
            "Click to select `{}`\nTags: {}",
            self.examples[index].title(),
            self.examples[index].tags().join(", ")
        ));

        if button.clicked() {
            self.current_example = Some(index);
        }
    }
}

#[test]
fn thumbnail_layout_accounts_for_button_and_grid_spacing() {
    let padding = 16.0;
    let gap = 8.0;
    let cell = DemoGallery::THUMBNAIL_SIZE + padding;
    for (width, columns, image) in [
        (0.0, 1, 0.0),
        (100.0, 1, 84.0),
        (2.0 * cell + gap - 1.0, 1, DemoGallery::THUMBNAIL_SIZE),
        (2.0 * cell + gap, 2, DemoGallery::THUMBNAIL_SIZE),
        (4.0 * cell, 3, DemoGallery::THUMBNAIL_SIZE),
    ] {
        assert_eq!(DemoGallery::thumbnail_layout(width, padding, gap), (columns, image));
    }
}
