//! Last successfully submitted formats, separate from label contents.
use crate::document::{Document, Medium, atomic_write};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Format {
    #[serde(
        default,
        skip_serializing_if = "crate::document::TapeOrientation::is_horizontal"
    )]
    tape_orientation: crate::document::TapeOrientation,
    width_mm: f32,
    height_mm: f32,
    auto_length: bool,
    label_profile: Option<String>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    tape: Option<Format>,
    pnp: Option<Format>,
    last_model: crate::printer_model::PrinterModel,
    address: Option<Format>,
    last_medium: Option<Medium>,
}
impl Preferences {
    pub fn path() -> Result<PathBuf, String> {
        let root = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .ok_or(crate::i18n::text(
                "Directory configurazione non disponibile",
            ))?;
        Ok(root.join("opendymo/formats.json"))
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read(path) {
            Ok(bytes) => {
                let prefs: Self = serde_json::from_slice(&bytes).map_err(|e| {
                    crate::localized_format!("Preferenze formato: {e}", "Format preferences: {e}")
                })?;
                prefs.new_document(Medium::Tape).validate()?;
                prefs.new_document(Medium::Address).validate()?;
                prefs
                    .new_document_for(crate::printer_model::PrinterModel::Pnp, Medium::Tape)
                    .validate()?;
                Ok(prefs)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(crate::localized_format!(
                "Preferenze formato: {e}",
                "Format preferences: {e}"
            )),
        }
    }
    pub fn initial_document(&self) -> Document {
        self.new_document_for(self.last_model, self.last_medium.unwrap_or(Medium::Address))
    }
    pub fn new_document(&self, medium: Medium) -> Document {
        self.new_document_for(crate::printer_model::PrinterModel::Duo, medium)
    }
    pub fn new_document_for(
        &self,
        model: crate::printer_model::PrinterModel,
        medium: Medium,
    ) -> Document {
        let mut doc = Document::new_for_printer(model, medium);
        let medium = doc.medium;
        let format = match medium {
            Medium::Tape if model == crate::printer_model::PrinterModel::Pnp => &self.pnp,
            Medium::Tape => &self.tape,
            Medium::Address => &self.address,
        };
        if let Some(f) = format {
            doc.tape_orientation = f.tape_orientation;
            doc.width_mm = f.width_mm;
            doc.height_mm = f.height_mm;
            doc.auto_length = f.auto_length;
            doc.label_profile = f.label_profile.clone();
            doc.objects.clear();
            doc.add_text();
            if medium == Medium::Address {
                let _ = doc.select_label_profile(f.label_profile.as_deref());
            }
        }
        doc
    }
    pub fn remember(&mut self, doc: &Document) {
        let format = Some(Format {
            tape_orientation: doc.tape_orientation,
            width_mm: doc.width_mm,
            height_mm: doc.height_mm,
            auto_length: doc.auto_length,
            label_profile: doc.label_profile.clone(),
        });
        match doc.medium {
            Medium::Tape if doc.printer_model == crate::printer_model::PrinterModel::Pnp => {
                self.pnp = format
            }
            Medium::Tape => self.tape = format,
            Medium::Address => self.address = format,
        }
        self.last_medium = Some(doc.medium);
        self.last_model = doc.printer_model;
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        std::fs::create_dir_all(
            path.parent()
                .ok_or(crate::i18n::text("Percorso preferenze non valido"))?,
        )
        .map_err(|e| e.to_string())?;
        atomic_write(
            path,
            &serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?,
        )
    }
}
