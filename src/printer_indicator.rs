//! Original vector illustration, drawn natively; no vendor artwork is bundled.
use crate::document::{Document, Medium};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, Vec2};

pub fn show(ui: &mut egui::Ui, doc: &Document, battery: Option<&crate::battery::Monitor>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(110., 94.), Sense::click());
        clicked = response.clicked();
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(
            crate::i18n::text("Clicca per scegliere tra le DYMO installate. Il rotolo inserito non è rilevato automaticamente."),
        );
        if doc.printer_model == crate::printer_model::PrinterModel::Pnp {
            let p=ui.painter();
            let body=rect.shrink2(Vec2::new(17.,8.));
            p.rect(body, 12., Color32::from_gray(65), Stroke::new(1.0_f32,Color32::GRAY), StrokeKind::Inside);
            let slot=Rect::from_min_size(body.min+Vec2::new(8.,10.),Vec2::new(body.width()-16.,8.));
            p.rect_filled(slot,2.,Color32::BLACK);
            let tape=Rect::from_min_size(slot.min+Vec2::new(7.,-5.),Vec2::new(slot.width()-14.,12.));
            p.rect_filled(tape,1.,Color32::from_rgb(243,206,73));
            p.rect_stroke(slot.expand(4.),3.,Stroke::new(3.0_f32,Color32::from_rgb(0,151,185)),StrokeKind::Outside);
            p.circle_filled(body.center()+Vec2::new(0.,19.),5.,Color32::from_gray(185));
        } else { draw(ui.painter(), rect, doc.medium); }
        if doc.printer_model == crate::printer_model::PrinterModel::Pnp { draw_battery(ui,battery); }
        });
        ui.vertical(|ui| {
            ui.strong(doc.printer_model.name());
            ui.colored_label(
                Color32::from_rgb(0, 110, 145),
                match doc.medium {
                    Medium::Tape => format!("D1 / Tape · {:.0} mm{}", doc.tape_width_mm(), if doc.vertical_tape() { crate::i18n::text(" · verticale") } else { "" }),
                    Medium::Address => doc
                        .label_profile
                        .as_deref()
                        .and_then(crate::label_profiles::find)
                        .map(|p| {
                            format!(
                                "Address · {} · {:.0} × {:.0} mm",
                                p.id, p.nominal_mm[1], p.nominal_mm[0]
                            )
                        })
                        .unwrap_or_else(|| {
                            format!("Address · {:.1} × {:.1} mm", doc.height_mm, doc.width_mm)
                        }),
                },
            );
            ui.label(match doc.medium {
                Medium::Tape if !doc.printer_model.auto_cut() => crate::i18n::text("Nastro continuo · taglio manuale"),
                Medium::Tape => crate::i18n::text("Uscita inferiore · nastro continuo con taglio"),
                Medium::Address => crate::i18n::text("Uscita superiore · etichette su rotolo"),
            });
            ui.weak(crate::i18n::text("Formato selezionato · controlla il supporto inserito"));
        });
    });
    clicked
}

fn draw_battery(ui: &mut egui::Ui, monitor: Option<&crate::battery::Monitor>) {
    let percent = monitor
        .and_then(|m| m.result.as_ref())
        .and_then(|r| r.as_ref().ok())
        .map(|r| r.percent);
    let color = match percent {
        Some(p) if p <= 20 => Color32::from_rgb(180, 35, 40),
        Some(p) if p <= 50 => Color32::from_rgb(160, 100, 0),
        Some(_) => Color32::from_rgb(0, 120, 75),
        None => Color32::GRAY,
    };
    let tooltip = match monitor.and_then(|m| m.result.as_ref()) {
        Some(Ok(_)) => crate::localized_format!(
            "Percentuale riportata dalla stampante, non una misura esterna. Aggiornata {} s fa.",
            "Percentage reported by the printer, not an external measurement. Updated {} s ago.",
            monitor
                .and_then(|m| m.age())
                .map(|d| d.as_secs())
                .unwrap_or(0)
        ),
        Some(Err(e)) => e.clone(),
        None => crate::i18n::text("Batteria non ancora letta").into(),
    };
    ui.horizontal(|ui| {
        let (rect, response) = ui.allocate_exact_size(Vec2::new(36., 18.), Sense::hover());
        response.on_hover_text(&tooltip);
        let p = ui.painter();
        let body = Rect::from_min_size(rect.min, Vec2::new(31., 18.));
        p.rect_stroke(body, 3., Stroke::new(1.5_f32, color), StrokeKind::Inside);
        p.rect_filled(
            Rect::from_min_size(rect.min + Vec2::new(31., 5.), Vec2::new(3., 8.)),
            1.,
            color,
        );
        if let Some(level) = percent {
            if level > 0 {
                p.rect_filled(
                    Rect::from_min_size(
                        body.min + Vec2::splat(3.),
                        Vec2::new(25. * f32::from(level) / 100., 12.),
                    ),
                    1.,
                    color,
                );
            }
        } else {
            p.line_segment(
                [
                    body.left_bottom() + Vec2::new(4., -3.),
                    body.right_top() + Vec2::new(-4., 3.),
                ],
                Stroke::new(1.5_f32, color),
            );
        }
        ui.colored_label(
            color,
            percent
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "—".into()),
        )
        .on_hover_text(tooltip);
        if monitor.is_some_and(|m| m.busy()) {
            ui.spinner();
        }
    });
}

fn draw(p: &egui::Painter, rect: Rect, medium: Medium) {
    let scale = (rect.width() / 110.).min(rect.height() / 94.);
    let point = |x: f32, y: f32| rect.min + Vec2::new(x, y) * scale;
    let box_at = |x, y, w, h| Rect::from_min_size(point(x, y), Vec2::new(w, h) * scale);
    let outline = Stroke::new(scale, Color32::from_gray(85));
    // Base, rounded dark housing and silver upper roll compartment.
    p.add(egui::Shape::ellipse_filled(
        point(57., 88.),
        Vec2::new(41., 4.) * scale,
        Color32::from_gray(190),
    ));
    p.rect(
        box_at(23., 26., 65., 61.),
        10.,
        Color32::from_gray(49),
        outline,
        StrokeKind::Inside,
    );
    p.rect(
        box_at(28., 5., 55., 40.),
        12.,
        Color32::from_gray(190),
        outline,
        StrokeKind::Inside,
    );
    p.rect_filled(box_at(35., 10., 41., 29.), 7., Color32::from_gray(227));
    // Upper horizontal label exit and emerging die-cut label.
    p.rect_filled(box_at(27., 37., 57., 6.), 2., Color32::from_gray(30));
    p.rect(
        box_at(39., 27., 33., 14.),
        2.,
        Color32::WHITE,
        outline,
        StrokeKind::Inside,
    );
    for y in [30., 33., 36.] {
        p.line_segment(
            [point(44., y), point(66., y)],
            Stroke::new(scale, Color32::from_gray(120)),
        );
    }
    p.circle_filled(point(39., 55.), 3. * scale, Color32::from_gray(167));
    // Lower vertical D1 exit and yellow tape.
    p.rect(
        box_at(62., 53., 14., 29.),
        3.,
        Color32::from_gray(15),
        outline,
        StrokeKind::Inside,
    );
    p.rect_filled(
        box_at(66., 58., 6., 23.),
        1.,
        Color32::from_rgb(243, 206, 73),
    );
    let active = match medium {
        Medium::Address => box_at(23., 24., 65., 22.),
        Medium::Tape => box_at(58., 50., 22., 35.),
    };
    p.rect_stroke(
        active,
        5.,
        Stroke::new(3. * scale, Color32::from_rgb(0, 151, 185)),
        StrokeKind::Outside,
    );
    // Bright arrow points to the selected exit, not to a detected consumable.
    let (tip, a, b, tail) = match medium {
        Medium::Address => (
            point(55., 26.),
            point(49., 18.),
            point(61., 18.),
            point(55., 9.),
        ),
        Medium::Tape => (
            point(59., 67.),
            point(50., 61.),
            point(50., 73.),
            point(40., 67.),
        ),
    };
    let green = Color32::from_rgb(122, 180, 0);
    p.line_segment([tail, a + (b - a) * 0.5], Stroke::new(5. * scale, green));
    p.add(egui::Shape::convex_polygon(
        vec![tip, a, b],
        green,
        Stroke::new(scale, Color32::WHITE),
    ));
}
