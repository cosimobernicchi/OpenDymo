//! Shared physical text metrics for automatic layout, preview and printing.
use crate::document::{Document, Medium, TextObject};
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use std::sync::OnceLock;

pub const TAPE_MARGIN_MM: f32 = 75.0 * 25.4 / 180.0;
pub const TEXT_PADDING_MM: f32 = 0.45;

pub fn font(bold: bool) -> &'static FontArc {
    static REGULAR: OnceLock<FontArc> = OnceLock::new();
    static BOLD: OnceLock<FontArc> = OnceLock::new();
    if bold {
        BOLD.get_or_init(|| {
            FontArc::try_from_slice(include_bytes!("../assets/DejaVuSans-Bold.ttf"))
                .expect("Embedded font")
        })
    } else {
        REGULAR.get_or_init(|| {
            FontArc::try_from_slice(include_bytes!("../assets/DejaVuSans.ttf"))
                .expect("Embedded font")
        })
    }
}

#[cfg(test)]
pub fn tape_print_height_mm(height_mm: f32) -> f32 {
    crate::printer_model::PrinterModel::Duo.print_height_mm(height_mm)
}

pub fn object_font(object: &TextObject) -> Result<FontArc, String> {
    if object.font_family.is_none() && !object.italic {
        return Ok(font(object.bold).clone());
    }
    crate::system_fonts::load(
        object.font_family.as_deref().unwrap_or("DejaVu Sans"),
        object.bold,
        object.italic,
    )
}
pub fn display_text(object: &TextObject) -> std::borrow::Cow<'_, str> {
    use unicode_segmentation::UnicodeSegmentation;
    if object.text_flow == crate::document::TextFlow::Normal {
        return std::borrow::Cow::Borrowed(&object.text);
    }
    std::borrow::Cow::Owned(
        object
            .text
            .split('\n')
            .map(|line| line.graphemes(true).collect::<Vec<_>>().join("\n"))
            .collect::<Vec<_>>()
            .join("\n\n"),
    )
}
pub fn measure_object(object: &TextObject, size_pt: f32) -> Result<(f32, f32), String> {
    if object.font_family.is_none() && !object.italic {
        return Ok(measure(&display_text(object), object.bold, size_pt));
    }
    Ok(measure_font(
        &display_text(object),
        &object_font(object)?,
        size_pt,
    ))
}
pub fn measure(text: &str, bold: bool, size_pt: f32) -> (f32, f32) {
    measure_font(text, font(bold), size_pt)
}
fn measure_font(text: &str, font: &FontArc, size_pt: f32) -> (f32, f32) {
    let scaled = font.as_scaled(PxScale::from(size_pt));
    let mut width = 0.0_f32;
    let mut rows = 0;
    for line in text.split('\n') {
        let mut advance = 0.0;
        let mut previous = None;
        for ch in line.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(prev) = previous {
                advance += scaled.kern(prev, id);
            }
            advance += scaled.h_advance(id);
            previous = Some(id);
        }
        width = width.max(advance);
        rows += 1;
    }
    (
        width * 25.4 / 72.0,
        size_pt * (1.0 + (rows - 1) as f32 * 1.2) * 25.4 / 72.0,
    )
}

pub fn effective_size_pt(doc: &Document, object: &TextObject) -> Result<f32, String> {
    if object.address_field {
        let (width, height) = measure_object(object, object.font_size_pt)?;
        return Ok(object.font_size_pt
            * ((object.width_mm - 0.6).max(0.1) / width.max(0.1))
                .min(((object.height_mm - 0.6).max(0.1)) / height.max(0.1))
                .min(1.));
    }
    if doc.medium != Medium::Tape || !doc.auto_length {
        return Ok(object.font_size_pt);
    }
    let (width, height) = measure_object(object, object.font_size_pt)?;
    let cross = if doc.vertical_tape() { width } else { height };
    let available =
        (doc.printer_model.print_height_mm(doc.tape_width_mm()) - 2.0 * TEXT_PADDING_MM).max(0.1);
    Ok(object.font_size_pt * (available / cross.max(0.1)).min(1.0))
}

/// Return a normalized clone so a failed adaptation never corrupts the source.
pub fn resolve(doc: &Document) -> Result<Document, String> {
    doc.validate()?;
    if doc.medium != Medium::Tape || !doc.auto_length {
        return Ok(doc.clone());
    }
    let mut result = doc.clone();
    let printable = doc.printer_model.print_height_mm(doc.tape_width_mm());
    let top = (doc.tape_width_mm() - printable) / 2.0;
    let vertical = doc.vertical_tape();
    let mut right = 0.0_f32;
    for object in &mut result.objects {
        if object.graphic.is_some() {
            let cross = if vertical {
                object.width_mm
            } else {
                object.height_mm
            };
            if cross > printable {
                return Err(crate::i18n::text(
                    "Oggetto grafico più largo della fascia stampabile: riduci il riquadro",
                )
                .into());
            }
            if vertical {
                object.y_mm = object.y_mm.max(TAPE_MARGIN_MM + TEXT_PADDING_MM);
                object.x_mm = object
                    .x_mm
                    .clamp(top, (top + printable - object.width_mm).max(top));
                right = right.max(object.y_mm + object.height_mm);
            } else {
                object.x_mm = object.x_mm.max(TAPE_MARGIN_MM + TEXT_PADDING_MM);
                object.y_mm = object
                    .y_mm
                    .clamp(top, (top + printable - object.height_mm).max(top));
                right = right.max(object.x_mm + object.width_mm);
            }
            continue;
        }
        let size = effective_size_pt(doc, object)?;
        if size < 4.0 {
            return Err(if vertical {
                crate::i18n::text("Testo troppo largo per il nastro verticale: inserisci a capo, usa Lettere impilate o un nastro più largo").into()
            } else {
                crate::i18n::text("Troppe righe per la larghezza del nastro: riduci le righe o usa un nastro più largo").into()
            });
        }
        let (width, height) = measure_object(object, size)?;
        if !vertical {
            object.x_mm = object.x_mm.max(TAPE_MARGIN_MM + TEXT_PADDING_MM);
        }
        object.width_mm = (width + 2.0 * TEXT_PADDING_MM).max(1.0);
        object.height_mm = (height + 2.0 * TEXT_PADDING_MM).max(1.0);
        if vertical {
            object.y_mm = object.y_mm.max(TAPE_MARGIN_MM + TEXT_PADDING_MM);
            object.x_mm = object
                .x_mm
                .clamp(top, (top + printable - object.width_mm).max(top));
            right = right.max(object.y_mm + object.height_mm);
        } else {
            object.y_mm = object
                .y_mm
                .clamp(top, (top + printable - object.height_mm).max(top));
            right = right.max(object.x_mm + object.width_mm);
        }
    }
    let length = ((right + TAPE_MARGIN_MM + TEXT_PADDING_MM).max(35.0) * 10.0).ceil() / 10.0;
    if length > 1000.0 {
        return Err(crate::i18n::text(
            "Il testo richiede un nastro oltre 1000 mm: riduci il testo o il corpo del carattere",
        )
        .into());
    }
    if vertical {
        result.height_mm = length;
    } else {
        result.width_mm = length;
    }
    result.validate()?;
    Ok(result)
}

pub fn validate_text_boxes(doc: &Document) -> Result<(), String> {
    for object in &doc.objects {
        if object.graphic.is_some() {
            continue;
        }
        let size = effective_size_pt(doc, object)?;
        if object.address_field && size < 4. {
            return Err(crate::i18n::text("Indirizzo troppo lungo per il riquadro: allargalo o scegli un’etichetta più grande").into());
        }
        let (width, height) = measure_object(object, size)?;
        if width > object.width_mm + 0.15 || height > object.height_mm + 0.15 {
            return Err(crate::i18n::text("Il testo non entra nel riquadro. Per D1 attiva Lunghezza automatica, oppure allarga il riquadro/riduci il carattere. Nessuna stampa inviata.").into());
        }
    }
    Ok(())
}
