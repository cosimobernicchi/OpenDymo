//! Original egui artwork inspired by the layout of the classic label editor.
//! No vendor bitmap, logo or proprietary UI asset is embedded.
use eframe::egui::{self, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Vec2};

pub fn gradient(painter: &egui::Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

pub fn print_button(ui: &mut egui::Ui) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(180., 68.), Sense::click());
    let (top, bottom) = if !ui.is_enabled() {
        (
            Color32::from_rgb(129, 156, 169),
            Color32::from_rgb(95, 122, 136),
        )
    } else if response.is_pointer_button_down_on() {
        (
            Color32::from_rgb(0, 114, 168),
            Color32::from_rgb(0, 146, 193),
        )
    } else if response.hovered() {
        (
            Color32::from_rgb(74, 201, 237),
            Color32::from_rgb(0, 126, 184),
        )
    } else {
        (
            Color32::from_rgb(57, 185, 224),
            Color32::from_rgb(0, 114, 173),
        )
    };
    gradient(ui.painter(), rect.shrink(2.), top, bottom);
    ui.painter().rect_stroke(
        rect.shrink(1.),
        7.,
        Stroke::new(2.0_f32, Color32::from_rgb(70, 104, 120)),
        StrokeKind::Inside,
    );
    ui.painter().line_segment(
        [
            rect.left_top() + Vec2::new(7., 4.),
            rect.right_top() + Vec2::new(-7., 4.),
        ],
        Stroke::new(1.0_f32, Color32::from_white_alpha(170)),
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        crate::i18n::text("STAMPA"),
        FontId::proportional(26.),
        Color32::WHITE,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            crate::i18n::text("STAMPA"),
        )
    });
    response
}

pub fn label_card(
    ui: &mut egui::Ui,
    title: &str,
    codes: &str,
    mm: [f32; 2],
    selected: bool,
) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 105.), Sense::click());
    let background = if selected {
        Color32::from_rgb(168, 213, 236)
    } else if response.hovered() {
        Color32::from_rgb(212, 232, 240)
    } else {
        Color32::from_rgb(218, 226, 227)
    };
    ui.painter().rect_filled(rect.shrink(1.), 3., background);
    if selected {
        ui.painter().rect_stroke(
            rect.shrink(1.),
            3.,
            Stroke::new(1.5_f32, Color32::from_rgb(38, 139, 186)),
            StrokeKind::Inside,
        );
    }
    let scale = (158.0_f32 / 101.).min(52. / mm[1]);
    let size = Vec2::new(mm[0] * scale, mm[1] * scale);
    let paper = Rect::from_center_size(rect.center_top() + Vec2::new(0., 33.), size);
    ui.painter().rect_filled(
        paper.translate(Vec2::new(2., 3.)),
        6.,
        Color32::from_black_alpha(45),
    );
    ui.painter().rect_filled(paper, 6., Color32::WHITE);
    ui.painter().text(
        rect.center_top() + Vec2::new(0., 65.),
        Align2::CENTER_TOP,
        title,
        FontId::proportional(13.),
        Color32::from_rgb(23, 46, 59),
    );
    ui.painter().text(
        rect.center_top() + Vec2::new(0., 82.),
        Align2::CENTER_TOP,
        format!(
            "{:.0} × {:.0} mm   ·   {}",
            mm[1],
            mm[0],
            codes.split(" / ").next().unwrap_or("")
        ),
        FontId::proportional(11.),
        Color32::from_rgb(47, 65, 75),
    );
    response.on_hover_text(codes)
}

/// Original object-list row, with a small type tile and explanatory subtitle.
pub fn insert_item(ui: &mut egui::Ui, symbol: &str, title: &str, detail: &str) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.), Sense::click());
    ui.painter().rect_filled(
        rect,
        1.,
        if response.hovered() {
            Color32::from_rgb(193, 223, 235)
        } else {
            Color32::from_rgb(218, 226, 227)
        },
    );
    let icon = Rect::from_min_size(rect.left_top() + Vec2::new(7., 8.), Vec2::splat(28.));
    ui.painter().rect_filled(icon, 2., Color32::WHITE);
    ui.painter().rect_stroke(
        icon,
        2.,
        Stroke::new(1.0_f32, Color32::from_rgb(143, 167, 180)),
        StrokeKind::Inside,
    );
    ui.painter().text(
        icon.center(),
        Align2::CENTER_CENTER,
        symbol,
        FontId::proportional(15.),
        Color32::from_rgb(29, 111, 151),
    );
    ui.painter().text(
        rect.left_top() + Vec2::new(44., 6.),
        Align2::LEFT_TOP,
        title,
        FontId::proportional(14.),
        Color32::from_rgb(27, 47, 59),
    );
    ui.painter().text(
        rect.left_top() + Vec2::new(44., 26.),
        Align2::LEFT_TOP,
        detail,
        FontId::proportional(10.),
        Color32::from_rgb(60, 80, 89),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    response
}
