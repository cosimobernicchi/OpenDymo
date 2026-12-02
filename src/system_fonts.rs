//! Fontconfig discovery; font files stay on the user's machine, never in projects.
use ab_glyph::{FontArc, FontVec};
use std::{
    collections::BTreeMap,
    process::Command,
    sync::{Mutex, OnceLock},
};
#[derive(Debug)]
struct Face {
    family: String,
    path: String,
    index: u32,
    weight: i32,
    slant: i32,
}
fn faces() -> &'static Result<Vec<Face>, String> {
    static FACES: OnceLock<Result<Vec<Face>, String>> = OnceLock::new();
    FACES.get_or_init(|| {
        let out = Command::new("fc-list")
            .args([
                "--format",
                "%{family}\t%{file}\t%{index}\t%{weight}\t%{slant}\t%{fontformat}\n",
                ":scalable=true",
            ])
            .output()
            .map_err(|e| {
                crate::localized_format!(
                    "Fontconfig (fc-list) non disponibile: {e}",
                    "Fontconfig (fc-list) unavailable: {e}"
                )
            })?;
        if !out.status.success() {
            return Err(crate::i18n::text("Impossibile leggere i font di sistema").into());
        }
        let text = String::from_utf8(out.stdout).map_err(|e| e.to_string())?;
        let mut result = vec![];
        for line in text.lines() {
            let f: Vec<_> = line.split('\t').collect();
            if f.len() != 6 || !matches!(f[5], "TrueType" | "CFF") {
                continue;
            }
            let (Ok(index), Ok(weight), Ok(slant)) = (
                f[2].parse::<u32>(),
                f[3].parse::<i32>(),
                f[4].parse::<i32>(),
            ) else {
                continue;
            };
            if index > 65535 {
                continue;
            } // named variable instances need a dedicated shaping policy
            let family = f[0].split(',').next().unwrap_or("").to_string();
            result.push(Face {
                family,
                path: f[1].into(),
                index,
                weight,
                slant,
            });
        }
        Ok(result)
    })
}
pub fn families() -> Result<Vec<String>, String> {
    let mut names: Vec<_> = faces()
        .as_ref()
        .map_err(Clone::clone)?
        .iter()
        .map(|f| f.family.clone())
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}
fn find_face(family: &str, bold: bool, italic: bool) -> Result<&'static Face, String> {
    faces().as_ref().map_err(Clone::clone)?.iter()
        .filter(|f|f.family.eq_ignore_ascii_case(family) && (f.slant!=0)==italic && (f.weight>=180)==bold)
        .min_by_key(|f|((f.weight-if bold {200}else{80}).abs(),&f.path,f.index))
        .ok_or_else(||crate::localized_format!("Font o stile non disponibile: {family}{}{}. Scegli un altro font o lo stile normale.","Font or style unavailable: {family}{}{}. Choose another font or regular style.",if bold {crate::i18n::text(" grassetto")}else{""},if italic {crate::i18n::text(" corsivo")}else{""}))
}
pub fn face_index(family: &str, bold: bool, italic: bool) -> Result<u32, String> {
    Ok(find_face(family, bold, italic)?.index)
}
pub fn load(family: &str, bold: bool, italic: bool) -> Result<FontArc, String> {
    type Cache = BTreeMap<(String, bool, bool), FontArc>;
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let key = (family.to_string(), bold, italic);
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Some(font) = cache.lock().map_err(|e| e.to_string())?.get(&key) {
        return Ok(font.clone());
    }
    let face = find_face(family, bold, italic)?;
    let file = std::fs::File::open(&face.path).map_err(|e| format!("Font {family}: {e}"))?;
    use std::io::Read;
    let mut data = vec![];
    file.take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 32 * 1024 * 1024 {
        return Err(crate::i18n::text("Font oltre 32 MiB").into());
    }
    let font = FontArc::new(
        FontVec::try_from_vec_and_index(data, face.index).map_err(|_| {
            crate::localized_format!(
                "Font non supportato dal renderer: {family}",
                "Font not supported by the renderer: {family}"
            )
        })?,
    );
    let mut cache = cache.lock().map_err(|e| e.to_string())?;
    if cache.len() >= 128 {
        cache.clear();
    }
    cache.insert(key, font.clone());
    Ok(font)
}
