//! Portable image assets and native-DPI machine-readable symbols; no printer I/O.
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{GrayImage, ImageDecoder, Luma};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Cursor,
    path::Path,
    sync::{Arc, Mutex, OnceLock},
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum BarcodeType {
    Code128,
    Code39,
    Ean13,
    Ean8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum Graphic {
    Image {
        png_base64: String,
        dither: bool,
    },
    Qr {
        data: String,
    },
    Barcode {
        symbology: BarcodeType,
        data: String,
    },
}
impl Graphic {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Image { .. } => crate::i18n::text("Immagine"),
            Self::Qr { .. } => "QR code",
            Self::Barcode { .. } => crate::i18n::text("Codice a barre"),
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Image { png_base64, .. } => {
                if png_base64.len() > 1_500_000 {
                    return Err(crate::i18n::text("Immagine incorporata troppo grande").into());
                }
                decode_png(png_base64)?;
            }
            Self::Qr { data } => {
                validate_data(data, 1500)?;
                qrcode::QrCode::with_error_correction_level(data.as_bytes(), qrcode::EcLevel::M)
                    .map_err(|e| format!("QR: {e}"))?;
            }
            Self::Barcode { symbology, data } => {
                bars(*symbology, data)?;
            }
        }
        Ok(())
    }
    pub fn render(&self, width: u32, height: u32) -> Result<GrayImage, String> {
        if width == 0 || height == 0 || u64::from(width) * u64::from(height) > 20_000_000 {
            return Err(crate::i18n::text("Dimensioni raster oggetto non valide").into());
        }
        let mut target = GrayImage::from_pixel(width, height, Luma([255]));
        match self {
            Self::Image { png_base64, dither } => {
                let image = decode_png(png_base64)?;
                let ratio = (width as f32 / image.width() as f32)
                    .min(height as f32 / image.height() as f32);
                let w = (image.width() as f32 * ratio).round().max(1.) as u32;
                let h = (image.height() as f32 * ratio).round().max(1.) as u32;
                let mut image = image::imageops::resize(
                    image.as_ref(),
                    w.min(width),
                    h.min(height),
                    image::imageops::FilterType::Triangle,
                );
                if *dither {
                    image::imageops::dither(&mut image, &image::imageops::BiLevel);
                }
                image::imageops::overlay(
                    &mut target,
                    &image,
                    i64::from((width - image.width()) / 2),
                    i64::from((height - image.height()) / 2),
                );
            }
            Self::Qr { data } => {
                validate_data(data, 1500)?;
                let qr = qrcode::QrCode::with_error_correction_level(
                    data.as_bytes(),
                    qrcode::EcLevel::M,
                )
                .map_err(|e| format!("QR: {e}"))?;
                let modules = qr.width() as u32 + 8; // four-module quiet zone on each side
                let pitch = width.min(height) / modules;
                if pitch < 2 {
                    return Err(crate::i18n::text(
                        "QR troppo piccolo: allarga il riquadro (almeno 2 dot per modulo)",
                    )
                    .into());
                }
                let ox = (width - modules * pitch) / 2 + 4 * pitch;
                let oy = (height - modules * pitch) / 2 + 4 * pitch;
                for y in 0..qr.width() {
                    for x in 0..qr.width() {
                        if qr[(x, y)] == qrcode::Color::Dark {
                            fill(
                                &mut target,
                                ox + x as u32 * pitch,
                                oy + y as u32 * pitch,
                                pitch,
                                pitch,
                            );
                        }
                    }
                }
            }
            Self::Barcode { symbology, data } => {
                let bits = bars(*symbology, data)?;
                let quiet = 11; // >= Code128/39 10X, EAN13 11X/7X, EAN8 7X
                let modules = bits.len() as u32 + quiet * 2;
                let pitch = width / modules;
                if pitch < 2 || height < 24 {
                    return Err(crate::i18n::text("Barcode troppo piccolo: allarga il riquadro (modulo >=2 dot, altezza >=24 dot)").into());
                }
                let ox = (width - modules * pitch) / 2 + quiet * pitch;
                for (x, b) in bits.iter().enumerate() {
                    if *b == 1 {
                        fill(&mut target, ox + x as u32 * pitch, 0, pitch, height);
                    }
                }
            }
        }
        Ok(target)
    }
}
fn fill(image: &mut GrayImage, x: u32, y: u32, w: u32, h: u32) {
    for yy in y..(y + h).min(image.height()) {
        for xx in x..(x + w).min(image.width()) {
            image.put_pixel(xx, yy, Luma([0]));
        }
    }
}
fn validate_data(data: &str, max: usize) -> Result<(), String> {
    if data.is_empty() || data.len() > max {
        Err(crate::localized_format!(
            "Contenuto vuoto o oltre {max} byte",
            "Empty content or more than {max} bytes"
        ))
    } else {
        Ok(())
    }
}
fn bars(sym: BarcodeType, data: &str) -> Result<Vec<u8>, String> {
    validate_data(data, 128)?;
    let err = |e| {
        crate::localized_format!(
            "Dati barcode non validi: {e:?}",
            "Invalid barcode data: {e:?}"
        )
    };
    use barcoders::sym::{code39::Code39, code128::Code128, ean8::EAN8, ean13::EAN13};
    match sym {
        BarcodeType::Code128 => {
            if !data.bytes().all(|b| (32..=126).contains(&b)) {
                return Err(crate::i18n::text("Code128: usa ASCII stampabile (set B)").into());
            }
            Ok(Code128::new(format!("Ɓ{data}")).map_err(err)?.encode())
        }
        BarcodeType::Code39 => Ok(Code39::new(data).map_err(err)?.encode()),
        BarcodeType::Ean13 => Ok(EAN13::new(data).map_err(err)?.encode()),
        BarcodeType::Ean8 => Ok(EAN8::new(data).map_err(err)?.encode()),
    }
}
fn decode_png(text: &str) -> Result<Arc<GrayImage>, String> {
    type Cache = BTreeMap<String, Arc<GrayImage>>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(image) = cache.lock().map_err(|e| e.to_string())?.get(text) {
        return Ok(image.clone());
    }
    if text.len() > 1_500_000 {
        return Err(crate::i18n::text("Immagine troppo grande").into());
    }
    let bytes = STANDARD
        .decode(text)
        .map_err(|_| crate::i18n::text("Immagine base64 non valida"))?;
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(8 * 1024 * 1024);
    reader.limits(limits);
    let image = reader
        .decode()
        .map_err(|e| crate::localized_format!("PNG incorporato: {e}", "Embedded PNG: {e}"))?;
    let rgba = image.to_luma_alpha8();
    let gray = GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y);
        let a = u32::from(p[1]);
        Luma([((u32::from(p[0]) * a + 255 * (255 - a) + 127) / 255) as u8])
    });
    let image = Arc::new(gray);
    let mut cache = cache.lock().map_err(|e| e.to_string())?;
    if cache.len() >= 8 {
        cache.clear();
    }
    cache.insert(text.to_string(), image.clone());
    Ok(image)
}
pub fn import_image(path: &Path) -> Result<Graphic, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = vec![];
    file.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err(crate::i18n::text("File immagine oltre 16 MiB").into());
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    if !matches!(
        reader.format(),
        Some(image::ImageFormat::Png | image::ImageFormat::Jpeg)
    ) {
        return Err(crate::i18n::text("Sono supportate immagini PNG e JPEG").into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| crate::localized_format!("Immagine: {e}", "Image: {e}"))?;
    let orientation = decoder.orientation().map_err(|e| {
        crate::localized_format!("Orientamento immagine: {e}", "Image orientation: {e}")
    })?;
    let mut decoded = image::DynamicImage::from_decoder(decoder)
        .map_err(|e| crate::localized_format!("Immagine: {e}", "Image: {e}"))?;
    decoded.apply_orientation(orientation);
    let image = decoded.thumbnail(1024, 1024).to_luma_alpha8();
    let gray = GrayImage::from_fn(image.width(), image.height(), |x, y| {
        let p = image.get_pixel(x, y);
        let a = u32::from(p[1]);
        Luma([((u32::from(p[0]) * a + 255 * (255 - a) + 127) / 255) as u8])
    });
    let mut buffer = Cursor::new(vec![]);
    gray.write_to(&mut buffer, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let graphic = Graphic::Image {
        png_base64: STANDARD.encode(buffer.into_inner()),
        dither: false,
    };
    graphic.validate()?;
    Ok(graphic)
}
