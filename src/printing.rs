//! One-page monochrome CUPS raster, physical geometry and explicit queue routing.
//! The installed DYMO CUPS driver owns USB and cutting. No direct USB access.
use crate::document::{Alignment, Document, Medium, VerticalAlignment};
use ab_glyph::{Font, Glyph, PxScale, ScaleFont, point};
use serde::Serialize;
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const TAPE_LEADER_DOTS: u32 = 75;
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PrintArea {
    pub x_mm: f32,
    pub y_mm: f32,
    pub width_mm: f32,
    pub height_mm: f32,
}
#[derive(Clone, Debug, Serialize)]
pub struct PrintPlan {
    pub printer_model: crate::printer_model::PrinterModel,
    #[serde(skip_serializing_if = "crate::document::TapeOrientation::is_horizontal")]
    pub tape_orientation: crate::document::TapeOrientation,
    pub queue: String,
    pub dpi: u32,
    pub width_mm: f32,
    pub height_mm: f32,
    pub area: PrintArea,
    pub raster_width: u32,
    pub raster_height: u32,
    pub options: Vec<String>,
    pub auto_cut: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_profile: Option<String>,
}
#[derive(Clone, Debug)]
pub struct PreparedPrint {
    pub plan: PrintPlan,
    pub directory: PathBuf,
    pub warnings: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct SubmittedPrint {
    pub queue: String,
    pub job: String,
    pub directory: PathBuf,
}

pub fn printable_area(doc: &Document) -> Result<PrintArea, String> {
    doc.validate()?;
    if doc.medium == Medium::Tape {
        let margin = TAPE_LEADER_DOTS as f32 * 25.4 / 180.0;
        if doc.tape_length_mm() < 35.0 {
            return Err(crate::i18n::text(
                "Il driver D1 richiede almeno 35 mm di lunghezza per i margini del cutter",
            )
            .into());
        }
        let height = doc.printer_model.print_height_mm(doc.tape_width_mm());
        if doc.vertical_tape() {
            Ok(PrintArea {
                x_mm: (doc.width_mm - height) / 2.,
                y_mm: margin,
                width_mm: height,
                height_mm: doc.height_mm - 2. * margin,
            })
        } else {
            Ok(PrintArea {
                x_mm: margin,
                y_mm: (doc.height_mm - height) / 2.,
                width_mm: doc.width_mm - 2. * margin,
                height_mm: height,
            })
        }
    } else {
        if let Some(p) = doc
            .label_profile
            .as_deref()
            .and_then(crate::label_profiles::find)
        {
            let [x_mm, y_mm, width_mm, height_mm] = p.area_mm();
            return Ok(PrintArea {
                x_mm,
                y_mm,
                width_mm,
                height_mm,
            });
        }
        if doc.height_mm > 56.0 {
            return Err(crate::i18n::text(
                "La sezione Address supporta al massimo 56 mm trasversali",
            )
            .into());
        }
        Ok(PrintArea {
            x_mm: 1.5,
            y_mm: 1.5,
            width_mm: doc.width_mm - 3.0,
            height_mm: doc.height_mm - 3.0,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InstalledPrinter {
    pub queue: String,
    pub model: &'static str,
    pub printer_model: Option<crate::printer_model::PrinterModel>,
    pub medium: Option<Medium>,
}

/// Inventory is separate from supported transport/geometry. Unknown DYMO queues
/// remain visible, but cannot inherit the Duo backend accidentally.
pub fn printers_from_listing(listing: &str) -> Vec<InstalledPrinter> {
    let mut printers = Vec::new();
    for line in listing.lines() {
        let Some((name, uri)) = line
            .strip_prefix("device for ")
            .and_then(|s| s.split_once(": "))
        else {
            continue;
        };
        let uri = uri.to_lowercase().replace("%20", " ");
        if !uri.contains("dymo") && !name.to_lowercase().contains("dymo") {
            continue;
        }
        let duo = uri.contains("dymo") && uri.contains("450") && uri.contains("duo");
        let pnp =
            uri.contains("dymo") && uri.contains("labelmanager pnp") && !uri.contains("wireless");
        let medium = if pnp || (duo && uri.contains("tape")) {
            Some(Medium::Tape)
        } else if duo && uri.contains("label") {
            Some(Medium::Address)
        } else {
            None
        };
        printers.push(InstalledPrinter {
            queue: name.into(),
            printer_model: if pnp {
                Some(crate::printer_model::PrinterModel::Pnp)
            } else if duo && medium.is_some() {
                Some(crate::printer_model::PrinterModel::Duo)
            } else {
                None
            },
            model: if pnp {
                "LabelManager PnP"
            } else if medium.is_some() {
                "LabelWriter 450 Duo"
            } else {
                crate::i18n::text("DYMO · modello non ancora supportato")
            },
            medium,
        });
    }
    printers.sort_by(|a, b| (a.model, &a.queue).cmp(&(b.model, &b.queue)));
    printers.dedup_by(|a, b| a.queue == b.queue);
    printers
}
pub fn installed_printers() -> Result<Vec<InstalledPrinter>, String> {
    run("lpstat", &["-v".into()]).map(|s| printers_from_listing(&s))
}
pub fn queue_from_listing(listing: &str, medium: Medium) -> Result<String, String> {
    let found: Vec<_> = printers_from_listing(listing)
        .into_iter()
        .filter(|p| {
            p.medium == Some(medium)
                && p.printer_model == Some(crate::printer_model::PrinterModel::Duo)
        })
        .map(|p| p.queue)
        .collect();
    let expected = match medium {
        Medium::Tape => "DYMO_LabelWriter_450_DUO_Tape",
        Medium::Address => "DYMO_LabelWriter_450_DUO_INDIRIZZI",
    };
    if found.iter().any(|n| n == expected) {
        return Ok(expected.into());
    }
    match found.as_slice() {
        [name] => Ok(name.clone()),
        [] => Err(crate::localized_format!(
            "Nessuna coda DYMO 450 Duo {:?} trovata in CUPS",
            "No DYMO 450 Duo {:?} queue found in CUPS",
            medium
        )),
        _ => Err(crate::i18n::text(
            "Più code compatibili: scegli la stampante dall’immagine in basso",
        )
        .into()),
    }
}

fn selected_queue_from_listing(
    listing: &str,
    medium: Medium,
    selected: Option<&str>,
    model: crate::printer_model::PrinterModel,
) -> Result<String, String> {
    match selected {
        Some(queue) => {
            if !printers_from_listing(listing).iter().any(|p| {
                p.queue == queue && p.medium == Some(medium) && p.printer_model == Some(model)
            }) {
                return Err(crate::i18n::text("La coda selezionata non è più disponibile o non supporta questo meccanismo. Riseleziona la stampante.").into());
            }
            Ok(queue.to_string())
        }
        None if model == crate::printer_model::PrinterModel::Duo => {
            queue_from_listing(listing, medium)
        }
        None => {
            let candidates: Vec<_> = printers_from_listing(listing)
                .into_iter()
                .filter(|p| p.printer_model == Some(model) && p.medium == Some(medium))
                .collect();
            match candidates.as_slice() {
                [p] => Ok(p.queue.clone()),
                [] => Err(crate::i18n::text(
                    "Nessuna coda LabelManager PnP rilevata. Usa Configura stampanti.",
                )
                .into()),
                _ => Err(crate::i18n::text("Più PnP rilevate: seleziona la coda.").into()),
            }
        }
    }
}

pub fn plan(doc: &Document, queue: String) -> Result<PrintPlan, String> {
    let area = printable_area(doc)?;
    let dpi = if doc.medium == Medium::Tape { 180 } else { 300 };
    let cross = if doc.vertical_tape() {
        area.width_mm
    } else {
        area.height_mm
    };
    let raw_width = (cross * dpi as f32 / 25.4).round() as u32;
    let raster_width = raw_width.div_ceil(8) * 8;
    // The PPD top margin belongs to the device's initial feed position.
    // Do not emit it again as blank raster rows. Keep the trailing page margin.
    let feed_mm = if doc.vertical_tape() {
        area.height_mm
    } else if doc.label_profile.is_some() {
        area.x_mm + area.width_mm
    } else {
        area.width_mm
    };
    let raster_height = (feed_mm * dpi as f32 / 25.4).round() as u32;
    let mut options = vec![
        "document-format=application/vnd.cups-raster".into(),
        format!("Resolution={dpi}dpi"),
        "job-sheets=none,none".into(),
    ];
    if doc.medium == Medium::Tape {
        options.extend([
            format!("MediaType={:02}mm", doc.tape_width_mm() as u32),
            "DymoPrintChainMarksAtDocEnd=0".into(),
            "DymoContinuousPaper=0".into(),
            "DymoLabelAlignment=Center".into(),
            "DymoTapeColor=0".into(),
        ]);
    }
    if doc.medium == Medium::Tape && doc.printer_model.auto_cut() {
        options.push("DymoCutOptions=Cut".into());
    }
    if let Some(p) = doc
        .label_profile
        .as_deref()
        .and_then(crate::label_profiles::find)
    {
        options.push(format!("PageSize={}", p.page_size));
    }
    Ok(PrintPlan {
        printer_model: doc.printer_model,
        tape_orientation: doc.tape_orientation,
        queue,
        dpi,
        width_mm: if doc.vertical_tape() {
            doc.height_mm
        } else {
            doc.width_mm
        },
        height_mm: if doc.vertical_tape() {
            doc.width_mm
        } else {
            doc.height_mm
        },
        area,
        raster_width,
        raster_height,
        options,
        auto_cut: doc.medium == Medium::Tape && doc.printer_model.auto_cut(),
        label_profile: doc.label_profile.clone(),
    })
}

/// Render using the same embedded font and point-size convention as the editor.
/// Return a physical-page, grayscale preview; reject ink outside the printable area.
pub fn render_page(doc: &Document, dpi: u32) -> Result<image::GrayImage, String> {
    doc.validate()?;
    let scale = dpi as f32 / 25.4;
    let width = (doc.width_mm * scale).round() as u32;
    let height = (doc.height_mm * scale).round() as u32;
    if width as u64 * height as u64 > 20_000_000 {
        return Err(crate::i18n::text("Raster di stampa troppo grande").into());
    }
    let mut image = image::GrayImage::from_pixel(width, height, image::Luma([255]));
    for object in &doc.objects {
        if let Some(graphic) = &object.graphic {
            let x = (object.x_mm * scale).round() as u32;
            let y = (object.y_mm * scale).round() as u32;
            let w = (object.width_mm * scale).round() as u32;
            let h = (object.height_mm * scale).round() as u32;
            if x.checked_add(w).is_none_or(|r| r > width)
                || y.checked_add(h).is_none_or(|b| b > height)
            {
                return Err(crate::i18n::text(
                    "Oggetto grafico fuori dalla pagina: sposta o riduci il riquadro",
                )
                .into());
            }
            let bitmap = graphic.render(w, h)?;
            image::imageops::overlay(&mut image, &bitmap, i64::from(x), i64::from(y));
            continue;
        }
        let font = crate::text_layout::object_font(object)?;
        let effective = crate::text_layout::effective_size_pt(doc, object)?;
        if object.address_field && effective < 4. {
            return Err(crate::i18n::text("Indirizzo troppo lungo per il riquadro: allargalo o scegli un’etichetta più grande").into());
        }
        let size = effective * dpi as f32 / 72.0;
        let scaled = font.as_scaled(PxScale::from(size));
        let (_, text_height) = crate::text_layout::measure_object(
            object,
            crate::text_layout::effective_size_pt(doc, object)?,
        )?;
        let extra = (object.height_mm - text_height).max(0.0) * scale;
        let vertical = match object.vertical_alignment {
            VerticalAlignment::Top => 0.,
            VerticalAlignment::Middle => extra / 2.,
            VerticalAlignment::Bottom => extra,
        };
        for (row, line) in crate::text_layout::display_text(object)
            .split('\n')
            .enumerate()
        {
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
            let start = object.x_mm * scale
                + match object.alignment {
                    Alignment::Left => 0.0,
                    Alignment::Center => (object.width_mm * scale - advance) / 2.0,
                    Alignment::Right => object.width_mm * scale - advance,
                };
            let baseline =
                object.y_mm * scale + vertical + scaled.ascent() + row as f32 * size * 1.2;
            let mut cursor = start;
            previous = None;
            for ch in line.chars() {
                let id = scaled.glyph_id(ch);
                if id.0 == 0 && !ch.is_whitespace() {
                    return Err(crate::localized_format!(
                        "Carattere non disponibile nel font di stampa: {ch}",
                        "Character unavailable in print font: {ch}"
                    ));
                }
                if let Some(prev) = previous {
                    cursor += scaled.kern(prev, id);
                }
                let glyph = Glyph {
                    id,
                    scale: PxScale::from(size),
                    position: point(cursor, baseline),
                };
                if let Some(outline) = font.outline_glyph(glyph) {
                    let bounds = outline.px_bounds();
                    outline.draw(|x, y, coverage| {
                        let px = bounds.min.x as i32 + x as i32;
                        let py = bounds.min.y as i32 + y as i32;
                        if px >= 0 && py >= 0 && (px as u32) < width && (py as u32) < height {
                            let mmx = px as f32 / scale;
                            let mmy = py as f32 / scale;
                            if mmx >= object.x_mm
                                && mmy >= object.y_mm
                                && mmx < object.x_mm + object.width_mm
                                && mmy < object.y_mm + object.height_mm
                            {
                                let old = image.get_pixel(px as u32, py as u32)[0] as f32;
                                image.put_pixel(
                                    px as u32,
                                    py as u32,
                                    image::Luma([(old * (1.0 - coverage)).round() as u8]),
                                );
                            }
                        }
                    });
                }
                cursor += scaled.h_advance(id);
                previous = Some(id);
            }
        }
    }
    Ok(image)
}

pub fn render(doc: &Document, plan: &PrintPlan) -> Result<image::GrayImage, String> {
    crate::text_layout::validate_text_boxes(doc)?;
    for o in doc.objects.iter().filter(|o| o.graphic.is_some()) {
        let a = &plan.area;
        if o.x_mm < a.x_mm
            || o.y_mm < a.y_mm
            || o.x_mm + o.width_mm > a.x_mm + a.width_mm
            || o.y_mm + o.height_mm > a.y_mm + a.height_mm
        {
            return Err(crate::i18n::text(
                "Riquadro grafico (incluse quiet zone) fuori dall'area stampabile",
            )
            .into());
        }
    }
    let image = render_page(doc, plan.dpi)?;
    let scale = plan.dpi as f32 / 25.4;
    let area = &plan.area;
    let x0 = (area.x_mm * scale).round() as u32;
    let y0 = (area.y_mm * scale).round() as u32;
    let x1 = x0 + (area.width_mm * scale).round() as u32;
    let y1 = y0 + (area.height_mm * scale).round() as u32;
    let mut ink = 0;
    let mut outside = 0;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[0] < 128 {
            ink += 1;
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                outside += 1;
            }
        }
    }
    if ink == 0 {
        return Err(
            crate::i18n::text("L'etichetta non contiene testo visibile da stampare").into(),
        );
    }
    if outside > 0 {
        return Err(crate::localized_format!(
            "Testo fuori dall'area stampabile ({outside} pixel). Spostalo nel riquadro: margini D1 circa 10,6 mm alle estremità e fascia centrale utile {:.1} mm.",
            "Text outside the printable area ({outside} pixels). Move it into the box: D1 end margins are about 10.6 mm and printable central band is {:.1} mm.",
            if doc.vertical_tape() {
                area.width_mm
            } else {
                area.height_mm
            }
        ));
    }
    Ok(image)
}

/// Compare final pixels to each symbol, without blocking intentional composition.
pub fn composition_warnings(
    doc: &Document,
    dpi: u32,
    image: &image::GrayImage,
) -> Result<Vec<String>, String> {
    let scale = dpi as f32 / 25.4;
    let mut warnings = Vec::new();
    for (index, object) in doc.objects.iter().enumerate() {
        if let Some(
            graphic @ (crate::graphics::Graphic::Qr { .. }
            | crate::graphics::Graphic::Barcode { .. }),
        ) = &object.graphic
        {
            let x = (object.x_mm * scale).round() as u32;
            let y = (object.y_mm * scale).round() as u32;
            let expected = graphic.render(
                (object.width_mm * scale).round() as u32,
                (object.height_mm * scale).round() as u32,
            )?;
            if expected.enumerate_pixels().any(|(dx, dy, p)| {
                (image
                    .get_pixel_checked(x + dx, y + dy)
                    .is_some_and(|p| p[0] < 128))
                    != (p[0] < 128)
            }) {
                warnings.push(crate::localized_format!("Il codice nel livello {} è coperto: potrebbe non essere leggibile, inclusa la sua quiet zone.","The code on layer {} is covered and may be unreadable, including its quiet zone.", index + 1));
            }
        }
    }
    Ok(warnings)
}

/// Uncompressed, network-endian CUPS Raster v3 with a standard 1796-byte header.
pub fn cups_raster(preview: &image::GrayImage, plan: &PrintPlan, medium: Medium) -> Vec<u8> {
    let rotated;
    let physical_area;
    let (preview, area) = if plan.tape_orientation == crate::document::TapeOrientation::Vertical {
        rotated = image::imageops::rotate90(preview);
        physical_area = PrintArea {
            x_mm: plan.width_mm - plan.area.y_mm - plan.area.height_mm,
            y_mm: plan.area.x_mm,
            width_mm: plan.area.height_mm,
            height_mm: plan.area.width_mm,
        };
        (&rotated, &physical_area)
    } else {
        (preview, &plan.area)
    };

    let mut header = [0u8; 1796];
    fn put(h: &mut [u8], offset: usize, value: u32) {
        h[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
    put(&mut header, 276, plan.dpi);
    put(&mut header, 280, plan.dpi);
    put(&mut header, 340, 1);
    put(
        &mut header,
        352,
        (plan.height_mm * 72.0 / 25.4).round() as u32,
    );
    put(
        &mut header,
        356,
        (plan.width_mm * 72.0 / 25.4).round() as u32,
    );
    put(&mut header, 372, plan.raster_width);
    put(&mut header, 376, plan.raster_height);
    put(
        &mut header,
        380,
        if medium == Medium::Tape {
            match plan.height_mm as u32 {
                6 => 0,
                9 => 1,
                12 => 2,
                19 => 3,
                24 => 4,
                _ => 0,
            }
        } else {
            0
        },
    );
    put(&mut header, 384, 1);
    put(&mut header, 388, 1);
    put(&mut header, 392, plan.raster_width / 8);
    put(&mut header, 400, 3);
    put(&mut header, 420, 1);
    put(&mut header, 424, 1f32.to_bits());
    put(&mut header, 428, (plan.height_mm * 72.0 / 25.4).to_bits());
    put(&mut header, 432, (plan.width_mm * 72.0 / 25.4).to_bits());
    if medium == Medium::Address {
        put(
            &mut header,
            452,
            (area.y_mm * plan.dpi as f32 / 25.4).round() as u32,
        );
    }
    if let Some(p) = plan
        .label_profile
        .as_deref()
        .and_then(crate::label_profiles::find)
    {
        put(&mut header, 352, p.page_pt[0]);
        put(&mut header, 356, p.page_pt[1]);
        put(&mut header, 428, (p.page_pt[0] as f32).to_bits());
        put(&mut header, 432, (p.page_pt[1] as f32).to_bits());
    }
    let mut output = b"RaS3".to_vec();
    output.extend(header);
    let scale = plan.dpi as f32 / 25.4;
    let origin_x = if plan.label_profile.is_some() {
        0
    } else {
        (area.x_mm * scale).round() as u32
    };
    let origin_y = (area.y_mm * scale).round() as u32;
    let useful = (area.height_mm * scale).round() as u32;
    let padding = if plan.label_profile.is_some() {
        0
    } else {
        (plan.raster_width - useful) / 2
    };
    // Rotate counter-clockwise: long document X becomes feed, Y becomes head.
    for row in 0..plan.raster_height {
        for byte in 0..plan.raster_width / 8 {
            let mut bits = 0;
            for bit in 0..8 {
                let head = byte * 8 + bit;
                if head >= padding && head < padding + useful {
                    let x = origin_x + plan.raster_height - 1 - row;
                    let y = origin_y + head - padding;
                    if x < preview.width()
                        && y < preview.height()
                        && preview.get_pixel(x, y)[0] < 128
                    {
                        bits |= 128 >> bit;
                    }
                }
            }
            output.push(bits);
        }
    }
    output
}

pub(crate) fn run(program: &str, args: &[String]) -> Result<String, String> {
    let mut stdout = tempfile::tempfile().map_err(|e| e.to_string())?;
    let mut stderr = tempfile::tempfile().map_err(|e| e.to_string())?;
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(stdout.try_clone().map_err(|e| e.to_string())?)
        .stderr(stderr.try_clone().map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(crate::localized_format!(
                "Timeout {program}. Controllare CUPS prima di riprovare: il lavoro potrebbe essere già stato accettato.",
                "Timeout {program}. Check CUPS before retrying: the job may already have been accepted."
            ));
        }
        thread::sleep(Duration::from_millis(30));
    };
    let mut out = String::new();
    let mut err = String::new();
    stdout
        .seek(SeekFrom::Start(0))
        .and_then(|_| stdout.read_to_string(&mut out))
        .map_err(|e| e.to_string())?;
    stderr
        .seek(SeekFrom::Start(0))
        .and_then(|_| stderr.read_to_string(&mut err))
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(out)
    } else {
        Err(format!(
            "{program}: {}",
            if err.trim().is_empty() {
                out.trim()
            } else {
                err.trim()
            }
        ))
    }
}

pub fn prepare(doc: &Document) -> Result<PreparedPrint, String> {
    prepare_for_queue(doc, None)
}
pub fn prepare_for_queue(doc: &Document, selected: Option<&str>) -> Result<PreparedPrint, String> {
    let resolved = crate::text_layout::resolve(doc)?;
    let doc = &resolved;
    let listing = run("lpstat", &["-v".into()])?;
    let queue = selected_queue_from_listing(&listing, doc.medium, selected, doc.printer_model)?;
    let state = run("lpstat", &["-p".into(), queue.clone()])?;
    if state.contains(" disabled ") {
        return Err(crate::localized_format!(
            "La coda {queue} è disabilitata",
            "Queue {queue} is disabled"
        ));
    }
    let accepting = run("lpstat", &["-a".into(), queue.clone()])?;
    if accepting.contains("not accepting") {
        return Err(crate::localized_format!(
            "La coda {queue} non accetta lavori",
            "Queue {queue} is not accepting jobs"
        ));
    }
    let options = run("lpoptions", &["-p".into(), queue.clone(), "-l".into()])?;
    if doc.medium == Medium::Tape
        && doc.printer_model.auto_cut()
        && (!options.contains("DymoCutOptions/") || !options.contains("Cut"))
    {
        return Err(crate::i18n::text("La coda Tape non espone il taglio DYMO previsto").into());
    }
    if let Some(p) = doc
        .label_profile
        .as_deref()
        .and_then(crate::label_profiles::find)
    {
        let supported = options
            .lines()
            .filter(|l| l.starts_with("PageSize/"))
            .filter_map(|l| l.split_once(':').map(|(_, choices)| choices))
            .any(|choices| {
                choices
                    .split_whitespace()
                    .any(|c| c.trim_start_matches('*') == p.page_size)
            });
        if !supported {
            return Err(crate::localized_format!(
                "La coda non espone il formato {} ({})",
                "The queue does not expose format {} ({})",
                p.id,
                p.page_size
            ));
        }
    }
    let plan = plan(doc, queue)?;
    let preview = render(doc, &plan)?;
    let root = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let directory = root
        .join("opendymo/print-jobs")
        .join(format!("{stamp}-{}", std::process::id()));
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&directory)
            .map_err(|e| e.to_string())?;
    }
    fs::write(
        directory.join("document.opendymo"),
        serde_json::to_vec_pretty(doc).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("plan.json"),
        serde_json::to_vec_pretty(&plan).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    preview
        .save(directory.join("preview.png"))
        .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("page.ras"),
        cups_raster(&preview, &plan, doc.medium),
    )
    .map_err(|e| e.to_string())?;
    let warnings = composition_warnings(doc, plan.dpi, &preview)?;
    fs::write(
        directory.join("warnings.json"),
        serde_json::to_vec_pretty(&warnings).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(PreparedPrint {
        plan,
        directory,
        warnings,
    })
}

/// Render all contacts/copies before any submission. One raster, one lp job.
pub fn address_batch_raster(
    doc: &Document,
    contacts: &[crate::address_book::Contact],
    copies: u16,
    queue: &str,
) -> Result<Vec<u8>, String> {
    if doc.medium != Medium::Address || !doc.has_address_fields() {
        return Err(crate::i18n::text(
            "Rubrica: serve un oggetto Indirizzo su etichette Address; nastro non consentito",
        )
        .into());
    }
    doc.validate()?;
    if contacts.is_empty()
        || !(1..=100).contains(&copies)
        || contacts.len() * usize::from(copies) > 1000
    {
        return Err(crate::i18n::text(
            "Rubrica: da 1 a 1000 etichette complessive, copie da 1 a 100",
        )
        .into());
    }
    let mut output = Vec::new();
    for contact in contacts {
        let page = crate::address_book::apply_contact(doc, contact, None)?;
        let plan = plan(&page, queue.into())?;
        let raster = cups_raster(&render(&page, &plan)?, &plan, Medium::Address);
        if output.len() + raster.len() * usize::from(copies) > 128 * 1024 * 1024 {
            return Err(
                crate::i18n::text("Lotto rubrica oltre 128 MiB: seleziona meno contatti").into(),
            );
        }
        if output.is_empty() {
            output.extend_from_slice(&raster[..4]);
        }
        for _ in 0..copies {
            output.extend_from_slice(&raster[4..]);
        }
    }
    Ok(output)
}
pub fn prepare_address_batch(
    doc: &Document,
    contacts: &[crate::address_book::Contact],
    copies: u16,
    queue: Option<&str>,
) -> Result<PreparedPrint, String> {
    // Offline checks first, then queue compatibility; no partial batch can print.
    let raster = address_batch_raster(doc, contacts, copies, "OFFLINE")?;
    let first = crate::address_book::apply_contact(
        doc,
        contacts
            .first()
            .ok_or(crate::i18n::text("Seleziona almeno un contatto"))?,
        None,
    )?;
    let mut prepared = prepare_for_queue(&first, queue)?;
    let file = prepared.directory.join("page.ras");
    crate::document::atomic_write(&file, &raster)?;
    fs::write(prepared.directory.join("batch.json"),serde_json::to_vec_pretty(&serde_json::json!({"contacts":contacts.len(),"copies_per_contact":copies,"pages":contacts.len()*usize::from(copies)})).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    prepared.warnings.push(crate::localized_format!(
        "Rubrica: {} contatti, {} copie ciascuno",
        "Address book: {} contacts, {} copies each",
        contacts.len(),
        copies
    ));
    Ok(prepared)
}

pub fn submit(prepared: PreparedPrint) -> Result<SubmittedPrint, String> {
    submit_copies(prepared, 1)
}

// Explicit pages avoid relying on filter-specific handling of the lp copy count.
// DYMO coCut cuts before each subsequent page and once at EndDoc.
fn write_copies(source: &Path, destination: &Path, copies: u16) -> Result<(), String> {
    use std::io::Write;
    if !(1..=100).contains(&copies) {
        return Err(crate::i18n::text("Il numero di copie deve essere tra 1 e 100").into());
    }
    let mut input = fs::File::open(source).map_err(|e| e.to_string())?;
    let mut magic = [0; 4];
    input.read_exact(&mut magic).map_err(|e| e.to_string())?;
    if &magic != b"RaS3" || input.metadata().map_err(|e| e.to_string())?.len() < 1800 {
        return Err(crate::i18n::text("Raster CUPS non valido").into());
    }
    let mut output = fs::File::create(destination).map_err(|e| e.to_string())?;
    output.write_all(&magic).map_err(|e| e.to_string())?;
    for _ in 0..copies {
        input.seek(SeekFrom::Start(4)).map_err(|e| e.to_string())?;
        std::io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
    }
    output.sync_all().map_err(|e| e.to_string())
}

pub fn submit_copies(prepared: PreparedPrint, copies: u16) -> Result<SubmittedPrint, String> {
    if !(1..=100).contains(&copies) {
        return Err(crate::i18n::text("Il numero di copie deve essere tra 1 e 100").into());
    }
    // Do not rewrite a job that may already have been submitted.
    if prepared.directory.join("submission-attempt.json").exists() {
        return Err(
            crate::i18n::text("Invio già tentato: controllare CUPS prima di riprovare").into(),
        );
    }
    let raster = if copies == 1 {
        "page.ras"
    } else {
        "copies.ras"
    };
    if copies > 1 {
        write_copies(
            &prepared.directory.join("page.ras"),
            &prepared.directory.join(raster),
            copies,
        )?;
    }
    let mut args = vec![
        "-d".into(),
        prepared.plan.queue.clone(),
        "-n".into(),
        "1".into(),
        "-t".into(),
        "OpenDymo etichetta".into(),
    ];
    for option in &prepared.plan.options {
        args.extend(["-o".into(), option.clone()]);
    }
    args.push(
        prepared
            .directory
            .join(raster)
            .to_string_lossy()
            .into_owned(),
    );
    {
        use std::io::Write;
        let mut attempt = fs::OpenOptions::new().write(true).create_new(true)
            .open(prepared.directory.join("submission-attempt.json"))
            .map_err(|e|crate::localized_format!("Invio già tentato o log non scrivibile: {e}. Controllare CUPS, nessun reinvio automatico.","Submission already attempted or log not writable: {e}. Check CUPS; no automatic resubmission."))?;
        attempt
            .write_all(&serde_json::to_vec_pretty(&args).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    }
    let result = run("lp", &args);
    let message = match &result {
        Ok(out) => out.clone(),
        Err(err) => err.clone(),
    };
    // A logging failure after submission must not turn an accepted job into a retry.
    let _ = fs::write(prepared.directory.join("submission.txt"), &message);
    let out = result?;
    let job = out
        .strip_prefix("request id is ")
        .and_then(|s| s.split_whitespace().next())
        .ok_or_else(|| {
            crate::localized_format!(
                "Risposta CUPS inattesa; controllare i lavori prima di riprovare: {out}",
                "Unexpected CUPS response; check jobs before retrying: {out}"
            )
        })?
        .to_string();
    Ok(SubmittedPrint {
        queue: prepared.plan.queue,
        job,
        directory: prepared.directory,
    })
}

fn queue_for_job(job: &str) -> Result<&str, String> {
    let (queue, id) = job
        .rsplit_once('-')
        .ok_or(crate::i18n::text("Identificativo CUPS non valido"))?;
    if queue.is_empty()
        || queue.starts_with('-')
        || id.is_empty()
        || !id.chars().all(|c| c.is_ascii_digit())
    {
        return Err(crate::i18n::text("Identificativo CUPS non valido").into());
    }
    Ok(queue)
}
fn job_block(listing: &str, job: &str) -> Option<String> {
    let mut found = false;
    let mut lines = vec![];
    for line in listing.lines() {
        if !line.starts_with(char::is_whitespace) {
            if found {
                break;
            }
            found = line.split_whitespace().next() == Some(job);
        }
        if found {
            lines.push(line);
        }
    }
    found.then(|| lines.join("\n"))
}
pub fn status(job: &str) -> Result<String, String> {
    // lpstat -o accepts queue names, not queue-jobid request identifiers.
    let queue = queue_for_job(job)?;
    let pending = run(
        "lpstat",
        &[
            "-W".into(),
            "not-completed".into(),
            "-l".into(),
            "-o".into(),
            queue.into(),
        ],
    )?;
    if let Some(block) = job_block(&pending, job) {
        return Ok(crate::localized_format!(
            "Lavoro ancora in CUPS: {block}",
            "Job still in CUPS: {block}"
        ));
    }
    let done = run(
        "lpstat",
        &[
            "-W".into(),
            "completed".into(),
            "-l".into(),
            "-o".into(),
            queue.into(),
        ],
    )?;
    if let Some(block) = job_block(&done, job) {
        Ok(crate::localized_format!(
            "Lavoro terminato in CUPS (anche lavori annullati o falliti possono essere in cronologia). Verificare stampa e taglio fisici.\n{block}",
            "Job finished in CUPS (cancelled or failed jobs may also appear in history). Check the physical print and cut.\n{block}"
        ))
    } else {
        Ok(crate::i18n::text(
            "Lavoro non presente nella cronologia CUPS; verificare stampante e log locale.",
        )
        .into())
    }
}

pub fn write_diagnostic(doc: &Document, directory: &Path) -> Result<(), String> {
    let resolved = crate::text_layout::resolve(doc)?;
    let doc = &resolved;
    let p = plan(doc, "OFFLINE-NESSUNA-STAMPA".into())?;
    let preview = render(doc, &p)?;
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let warnings = composition_warnings(doc, p.dpi, &preview)?;
    fs::write(
        directory.join("warnings.json"),
        serde_json::to_vec_pretty(&warnings).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    preview
        .save(directory.join("preview.png"))
        .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("page.ras"),
        cups_raster(&preview, &p, doc.medium),
    )
    .map_err(|e| e.to_string())?;
    fs::write(
        directory.join("plan.json"),
        serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
