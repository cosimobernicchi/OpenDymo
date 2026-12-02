//! Physical document model. This module has no GUI dependencies.
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io::Write, path::Path};

pub const FORMAT_VERSION: u32 = 1;
const MAX_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Medium {
    Address,
    Tape,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Alignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum VerticalAlignment {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// Logical canvas orientation; the driver still receives physical tape width/feed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum TapeOrientation {
    #[default]
    Horizontal,
    Vertical,
}
impl TapeOrientation {
    pub fn is_horizontal(&self) -> bool {
        *self == Self::Horizontal
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum TextFlow {
    #[default]
    Normal,
    Stacked,
}
impl TextFlow {
    pub fn is_normal(&self) -> bool {
        *self == Self::Normal
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextObject {
    pub id: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub address_field: bool,
    #[serde(default, skip_serializing_if = "TextFlow::is_normal")]
    pub text_flow: TextFlow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graphic: Option<crate::graphics::Graphic>,
    pub x_mm: f32,
    pub y_mm: f32,
    pub width_mm: f32,
    pub height_mm: f32,
    pub font_size_pt: f32,
    pub bold: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub vertical_alignment: VerticalAlignment,
    pub alignment: Alignment,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub format_version: u32,
    pub medium: Medium,
    #[serde(default, skip_serializing_if = "TapeOrientation::is_horizontal")]
    pub tape_orientation: TapeOrientation,
    #[serde(
        default,
        skip_serializing_if = "crate::printer_model::PrinterModel::is_duo"
    )]
    pub printer_model: crate::printer_model::PrinterModel,
    pub width_mm: f32,
    pub height_mm: f32,
    pub objects: Vec<TextObject>,
    #[serde(default = "default_auto_length")]
    pub auto_length: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_profile: Option<String>,
}

impl Document {
    pub fn has_address_fields(&self) -> bool {
        self.objects.iter().any(|o| o.address_field)
    }
    pub fn vertical_tape(&self) -> bool {
        self.medium == Medium::Tape && self.tape_orientation == TapeOrientation::Vertical
    }
    pub fn tape_width_mm(&self) -> f32 {
        if self.vertical_tape() {
            self.width_mm
        } else {
            self.height_mm
        }
    }
    pub fn tape_length_mm(&self) -> f32 {
        if self.vertical_tape() {
            self.height_mm
        } else {
            self.width_mm
        }
    }
    pub fn set_tape_orientation(&mut self, orientation: TapeOrientation) -> Result<(), String> {
        if self.medium != Medium::Tape {
            return Err(
                crate::i18n::text("Orientamento verticale disponibile per i nastri").into(),
            );
        }
        if self.tape_orientation != orientation {
            std::mem::swap(&mut self.width_mm, &mut self.height_mm);
            for object in &mut self.objects {
                std::mem::swap(&mut object.x_mm, &mut object.y_mm);
                std::mem::swap(&mut object.width_mm, &mut object.height_mm);
            }
            self.tape_orientation = orientation;
        }
        Ok(())
    }
    /// Objects are painted back to front; moving preserves IDs and geometry.
    pub fn move_layer(&mut self, id: u64, destination: usize) {
        if let Some(index) = self.objects.iter().position(|o| o.id == id) {
            let destination = destination.min(self.objects.len() - 1);
            let object = self.objects.remove(index);
            self.objects.insert(destination, object);
        }
    }
    pub fn new(medium: Medium) -> Self {
        let (width_mm, height_mm) = match medium {
            Medium::Address => (89.0, 28.0),
            Medium::Tape => (70.0, 24.0),
        };
        let mut doc = Self {
            format_version: FORMAT_VERSION,
            medium,
            tape_orientation: TapeOrientation::Horizontal,
            printer_model: crate::printer_model::PrinterModel::Duo,
            width_mm,
            height_mm,
            objects: vec![],
            auto_length: medium == Medium::Tape,
            label_profile: None,
        };
        doc.add_text();
        if medium == Medium::Address {
            doc.select_label_profile(Some("99012"))
                .expect("Built-in profile");
        }
        doc
    }

    pub fn new_for_printer(model: crate::printer_model::PrinterModel, medium: Medium) -> Self {
        let mut doc = Self::new(medium);
        if model == crate::printer_model::PrinterModel::Pnp {
            doc = Self::new(Medium::Tape);
            doc.printer_model = model;
            doc.height_mm = 12.;
            doc.objects.clear();
            doc.add_text();
        }
        doc
    }
    pub fn select_label_profile(&mut self, code: Option<&str>) -> Result<(), String> {
        if self.medium != Medium::Address {
            return Err(crate::i18n::text("Il profilo Label richiede Address").into());
        }
        if let Some(code) = code {
            let p = crate::label_profiles::find(code)
                .ok_or(crate::i18n::text("Profilo Label sconosciuto"))?;
            [self.width_mm, self.height_mm] = p.dimensions_mm();
            self.label_profile = Some(p.id.into());
            let [x, y, w, h] = p.area_mm();
            for o in &mut self.objects {
                o.width_mm = o.width_mm.min((w - 1.).max(1.));
                o.height_mm = o.height_mm.min((h - 1.).max(1.));
                o.x_mm = o.x_mm.clamp(x + 0.4, (x + w - o.width_mm).max(x + 0.4));
                o.y_mm = o.y_mm.clamp(y + 0.4, (y + h - o.height_mm).max(y + 0.4));
            }
        } else {
            self.label_profile = None;
        }
        Ok(())
    }

    pub fn add_text(&mut self) -> u64 {
        let id = (1..=1_000_000)
            .find(|candidate| self.objects.iter().all(|object| object.id != *candidate))
            .expect("Validated documents contain at most 500 objects");
        self.objects.push(TextObject {
            id,
            text: String::new(),
            address_field: false,
            text_flow: TextFlow::Normal,
            graphic: None,
            x_mm: if self.medium == Medium::Tape {
                12.0
            } else {
                2.0
            },
            y_mm: if self.medium == Medium::Tape {
                3.0
            } else {
                2.0
            },
            width_mm: (self.width_mm
                - if self.medium == Medium::Tape {
                    24.0
                } else {
                    4.0
                })
            .max(1.0),
            height_mm: (self.height_mm
                - if self.medium == Medium::Tape {
                    6.0
                } else {
                    4.0
                })
            .max(1.0),
            font_size_pt: if self.medium == Medium::Tape {
                14.0
            } else {
                18.0
            },
            bold: false,
            font_family: None,
            italic: false,
            vertical_alignment: VerticalAlignment::Top,
            alignment: Alignment::Left,
        });
        if self.vertical_tape() {
            let band = self.printer_model.print_height_mm(self.tape_width_mm());
            let o = self.objects.last_mut().expect("Added object");
            o.x_mm = (self.width_mm - band) / 2. + 0.45;
            o.y_mm = crate::text_layout::TAPE_MARGIN_MM + 0.45;
            o.width_mm = (band - 0.9).max(1.);
            o.height_mm = (self.height_mm - 2. * o.y_mm).max(1.);
        }
        if let Some(p) = self
            .label_profile
            .as_deref()
            .and_then(crate::label_profiles::find)
        {
            let [x, y, w, h] = p.area_mm();
            let o = self.objects.last_mut().expect("Added object");
            o.x_mm = x + 0.4;
            o.y_mm = y + 0.4;
            o.width_mm = (w - 0.8).max(1.);
            o.height_mm = (h - 0.8).max(1.);
        }
        id
    }

    pub fn add_graphic(&mut self, graphic: crate::graphics::Graphic) -> u64 {
        let id = self.add_text();
        let band = if self.medium == Medium::Tape {
            self.printer_model.print_height_mm(self.tape_width_mm())
        } else {
            self.height_mm - 4.
        };
        let o = self.objects.last_mut().expect("Added object");
        o.text = graphic.title().into();
        let side = (band - 0.8).clamp(4., 20.);
        o.width_mm = if matches!(graphic, crate::graphics::Graphic::Barcode { .. }) {
            if self.medium == Medium::Tape && self.auto_length {
                60.
            } else {
                60_f32.min(self.width_mm - 6.)
            }
        } else {
            side
        };
        o.height_mm = if matches!(graphic, crate::graphics::Graphic::Barcode { .. }) {
            10_f32.min(band - 0.8)
        } else {
            side
        };
        o.x_mm = if self.medium == Medium::Tape { 12. } else { 3. };
        o.y_mm = (self.height_mm - band) / 2. + 0.4;
        o.graphic = Some(graphic);
        if self.vertical_tape() {
            let width = self.width_mm;
            let o = self.objects.last_mut().expect("Added graphic");
            o.width_mm = o.width_mm.min(band - 0.8).max(1.);
            o.x_mm = (width - band) / 2. + 0.4;
            o.y_mm = crate::text_layout::TAPE_MARGIN_MM + 0.45;
        }
        id
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.has_address_fields()
            && (self.medium != Medium::Address
                || self.printer_model != crate::printer_model::PrinterModel::Duo)
        {
            return Err(crate::i18n::text("Gli indirizzi della rubrica richiedono etichette Address; stampa su nastro vietata").into());
        }

        if self.printer_model == crate::printer_model::PrinterModel::Pnp
            && (self.medium != Medium::Tape
                || !self
                    .printer_model
                    .tape_widths()
                    .contains(&self.tape_width_mm()))
        {
            return Err(crate::i18n::text(
                "La LabelManager PnP supporta soltanto nastri da 6, 9 o 12 mm",
            )
            .into());
        }
        if self.format_version != FORMAT_VERSION {
            return Err(crate::i18n::text("Versione del progetto non supportata").into());
        }
        if self.medium != Medium::Tape && self.tape_orientation != TapeOrientation::Horizontal {
            return Err(crate::i18n::text("Orientamento nastro non valido per Address").into());
        }
        let dimensions_valid = if self.vertical_tape() {
            bounded(self.width_mm, 6., 24.) && bounded(self.height_mm, 10., 1000.)
        } else {
            bounded(self.width_mm, 10., 1000.) && bounded(self.height_mm, 6., 300.)
        };
        if !dimensions_valid {
            return Err(crate::i18n::text("Dimensioni etichetta non valide").into());
        }
        if self.medium == Medium::Tape
            && ![6.0, 9.0, 12.0, 19.0, 24.0].contains(&self.tape_width_mm())
        {
            return Err(crate::i18n::text("Larghezza nastro non supportata").into());
        }
        if let Some(code) = &self.label_profile {
            let p = crate::label_profiles::find(code)
                .ok_or(crate::i18n::text("Profilo Label sconosciuto"))?;
            let [w, h] = p.dimensions_mm();
            if self.medium != Medium::Address
                || (self.width_mm - w).abs() > 0.001
                || (self.height_mm - h).abs() > 0.001
            {
                return Err(crate::i18n::text("Dimensioni incoerenti con il profilo Label").into());
            }
        }
        if self.objects.len() > 500 {
            return Err(crate::i18n::text("Troppi oggetti (massimo 500)").into());
        }
        if self.objects.iter().filter(|o| o.graphic.is_some()).count() > 32 {
            return Err(crate::i18n::text("Massimo 32 oggetti grafici").into());
        }
        let total_images: usize = self
            .objects
            .iter()
            .filter_map(|o| match &o.graphic {
                Some(crate::graphics::Graphic::Image { png_base64, .. }) => Some(png_base64.len()),
                _ => None,
            })
            .sum();
        if total_images > 3_000_000 {
            return Err(crate::i18n::text("Immagini incorporate oltre 3 MB per progetto").into());
        }
        let mut ids = HashSet::new();
        for o in &self.objects {
            if o.address_field
                && (self.medium != Medium::Address
                    || self.printer_model != crate::printer_model::PrinterModel::Duo
                    || o.graphic.is_some()
                    || o.text_flow != TextFlow::Normal)
            {
                return Err(crate::i18n::text(
                    "Oggetto Indirizzo consentito solo su etichette Address, mai su nastro",
                )
                .into());
            }
            if let Some(g) = &o.graphic {
                if o.text_flow != TextFlow::Normal {
                    return Err(crate::i18n::text(
                        "Disposizione testo non applicabile a un oggetto grafico",
                    )
                    .into());
                }
                g.validate()?;
            }
            if o.id == 0 || o.id > 1_000_000 || !ids.insert(o.id) {
                return Err(
                    crate::i18n::text("Identificativo oggetto non valido o duplicato").into(),
                );
            }
            if o.font_family
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.len() > 200 || s.chars().any(char::is_control))
            {
                return Err(crate::i18n::text("Nome font non valido").into());
            }
            if o.text.len() > 20_000
                || !bounded(o.x_mm, 0.0, 1000.0)
                || !bounded(o.y_mm, 0.0, if self.vertical_tape() { 1000. } else { 300. })
                || !bounded(o.width_mm, 1.0, 1000.0)
                || !bounded(
                    o.height_mm,
                    1.0,
                    if self.vertical_tape() { 1000. } else { 300. },
                )
                || !bounded(o.font_size_pt, 4.0, 144.0)
            {
                return Err(crate::i18n::text("Proprietà del testo non valide").into());
            }
            // Objects may extend beyond the label: the editor clips them and warns.
        }
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(crate::i18n::text("File troppo grande (massimo 5 MiB)").into());
        }
        let doc: Self = serde_json::from_slice(&bytes).map_err(|e| {
            crate::localized_format!("Progetto non valido: {e}", "Invalid project: {e}")
        })?;
        crate::text_layout::resolve(&doc)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let resolved = crate::text_layout::resolve(self)?;
        let bytes = serde_json::to_vec_pretty(&resolved).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(
                crate::i18n::text("Progetto oltre 5 MiB: riduci le immagini incorporate").into(),
            );
        }
        atomic_write(path, &bytes)
    }

    pub fn svg(&self) -> Result<String, String> {
        let resolved = crate::text_layout::resolve(self)?;
        let this = &resolved;
        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n",
            this.width_mm, this.height_mm, this.width_mm, this.height_mm
        );
        if this.objects.iter().any(|o| o.graphic.is_some()) {
            return Err(crate::i18n::text("SVG diagnostico per soli testi: per gli oggetti grafici usare anteprima/stampa raster").into());
        }
        for o in &this.objects {
            let (anchor, x) = match o.alignment {
                Alignment::Left => ("start", o.x_mm),
                Alignment::Center => ("middle", o.x_mm + o.width_mm / 2.0),
                Alignment::Right => ("end", o.x_mm + o.width_mm),
            };
            svg.push_str(&format!("<defs><clipPath id=\"c{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath></defs>\n",o.id,o.x_mm,o.y_mm,o.width_mm,o.height_mm));
            let size = crate::text_layout::effective_size_pt(this, o)? * 25.4 / 72.0;
            svg.push_str(&format!("<g clip-path=\"url(#c{})\"><text text-anchor=\"{}\" font-family=\"{}\" font-size=\"{}\" font-weight=\"{}\" font-style=\"{}\" fill=\"black\">",o.id,anchor,escape_xml(o.font_family.as_deref().unwrap_or("DejaVu Sans")),size,if o.bold {700}else{400},if o.italic {"italic"}else{"normal"}));
            let (_, height) = crate::text_layout::measure_object(
                o,
                crate::text_layout::effective_size_pt(this, o)?,
            )?;
            let extra = (o.height_mm - height).max(0.);
            let vertical = match o.vertical_alignment {
                VerticalAlignment::Top => 0.,
                VerticalAlignment::Middle => extra / 2.,
                VerticalAlignment::Bottom => extra,
            };
            for (line, text) in crate::text_layout::display_text(o).split('\n').enumerate() {
                svg.push_str(&format!(
                    "<tspan x=\"{}\" y=\"{}\" xml:space=\"preserve\">{}</tspan>",
                    x,
                    o.y_mm + vertical + size * (1.0 + line as f32 * 1.2),
                    escape_xml(text)
                ));
            }
            svg.push_str("</text></g>\n");
        }
        svg.push_str("</svg>\n");
        Ok(svg)
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn default_auto_length() -> bool {
    true
}

fn bounded(n: f32, min: f32, max: f32) -> bool {
    n.is_finite() && n >= min && n <= max
}
fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temp.write_all(bytes)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}
