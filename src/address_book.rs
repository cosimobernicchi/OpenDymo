//! Private local Italian address books. No GUI, printer or network dependencies.
use crate::document::{Document, Medium, TextFlow, atomic_write};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub const FIELDS: [&str; 8] = [
    "Nome e cognome",
    "Azienda",
    "Via",
    "Civico",
    "Complemento",
    "CAP",
    "Comune",
    "Provincia",
];
const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_CONTACTS: usize = 10_000;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub id: u64,
    pub name: String,
    pub company: String,
    pub street: String,
    pub house_number: String,
    pub extra: String,
    pub postal_code: String,
    pub city: String,
    pub province: String,
}
impl Contact {
    pub fn values(&self) -> [&str; 8] {
        [
            &self.name,
            &self.company,
            &self.street,
            &self.house_number,
            &self.extra,
            &self.postal_code,
            &self.city,
            &self.province,
        ]
    }
    pub fn from_values(v: [String; 8]) -> Self {
        let [
            name,
            company,
            street,
            house_number,
            extra,
            postal_code,
            city,
            province,
        ] = v;
        Self {
            id: 0,
            name,
            company,
            street,
            house_number,
            extra,
            postal_code,
            city,
            province,
        }
    }
    pub fn validate(&self) -> Result<(), String> {
        for (name, value) in FIELDS.iter().zip(self.values()) {
            let name = crate::i18n::text(name);
            if value.chars().count() > 300 || value.chars().any(char::is_control) {
                return Err(crate::localized_format!(
                    "{name}: massimo 300 caratteri, senza a capo o controlli",
                    "{name}: maximum 300 characters, without line breaks or control characters"
                ));
            }
        }
        if self.name.trim().is_empty() && self.company.trim().is_empty() {
            return Err(crate::i18n::text("Inserisci nome e cognome oppure azienda").into());
        }
        if self.street.trim().is_empty() || self.city.trim().is_empty() {
            return Err(crate::i18n::text("Via e comune sono obbligatori").into());
        }
        if self.postal_code.trim().len() != 5
            || !self.postal_code.trim().bytes().all(|c| c.is_ascii_digit())
        {
            return Err(crate::i18n::text("CAP italiano: inserisci esattamente 5 cifre").into());
        }
        if self.province.trim().len() != 2
            || !self
                .province
                .trim()
                .bytes()
                .all(|c| c.is_ascii_alphabetic())
        {
            return Err(crate::i18n::text("Provincia: inserisci la sigla di due lettere").into());
        }
        Ok(())
    }
    pub fn title(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.company
        } else {
            &self.name
        }
    }
    pub fn formatted(&self) -> Result<String, String> {
        self.validate()?;
        let mut lines = Vec::new();
        for line in [&self.company, &self.name] {
            if !line.trim().is_empty() {
                lines.push(line.trim().to_owned());
            }
        }
        lines.push(
            format!("{} {}", self.street.trim(), self.house_number.trim())
                .trim()
                .to_owned(),
        );
        if !self.extra.trim().is_empty() {
            lines.push(self.extra.trim().into());
        }
        lines.push(format!(
            "{} {} ({})",
            self.postal_code.trim(),
            self.city.trim().to_uppercase(),
            self.province.trim().to_uppercase()
        ));
        Ok(lines.join("\n"))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Book {
    pub id: u64,
    pub name: String,
    pub next_contact_id: u64,
    pub contacts: Vec<Contact>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub version: u32,
    #[serde(default)]
    pub revision: u64,
    pub next_book_id: u64,
    pub books: Vec<Book>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            version: 1,
            revision: 0,
            next_book_id: 2,
            books: vec![Book {
                id: 1,
                name: crate::i18n::text("Rubrica personale").into(),
                next_contact_id: 1,
                contacts: vec![],
            }],
        }
    }
}
impl Library {
    pub fn path() -> Result<PathBuf, String> {
        let root = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
            .ok_or(crate::i18n::text("Directory dati utente non disponibile"))?;
        Ok(root.join("opendymo/address-books/library.json"))
    }
    pub fn book(&self, id: u64) -> Result<&Book, String> {
        self.books
            .iter()
            .find(|b| b.id == id)
            .ok_or(crate::i18n::text("Rubrica non trovata").into())
    }
    pub fn book_mut(&mut self, id: u64) -> Result<&mut Book, String> {
        self.books
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or(crate::i18n::text("Rubrica non trovata").into())
    }
    pub fn add_book(&mut self, name: &str) -> Result<u64, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
            return Err(crate::i18n::text("Nome rubrica: da 1 a 100 caratteri").into());
        }
        if self
            .books
            .iter()
            .any(|b| b.name.to_lowercase() == name.to_lowercase())
        {
            return Err(crate::i18n::text("Esiste già una rubrica con questo nome").into());
        }
        if self.books.len() >= 100 {
            return Err(crate::i18n::text("Massimo 100 rubriche").into());
        }
        let id = self.next_book_id;
        self.next_book_id = id
            .checked_add(1)
            .ok_or(crate::i18n::text("Identificativi esauriti"))?;
        self.books.push(Book {
            id,
            name: name.into(),
            next_contact_id: 1,
            contacts: vec![],
        });
        Ok(id)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1
            || self.books.is_empty()
            || self.books.len() > 100
            || self.books.iter().map(|b| b.contacts.len()).sum::<usize>() > MAX_CONTACTS
        {
            return Err(crate::i18n::text("Formato o dimensioni rubrica non validi").into());
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for book in &self.books {
            if book.id == 0
                || !ids.insert(book.id)
                || book.id >= self.next_book_id
                || book.name.trim().is_empty()
                || book.name.chars().count() > 100
                || book.name.chars().any(char::is_control)
                || !names.insert(book.name.to_lowercase())
            {
                return Err(crate::i18n::text("Identità rubrica non valida o duplicata").into());
            }
            let mut contacts = HashSet::new();
            for c in &book.contacts {
                c.validate()?;
                if c.id == 0 || c.id >= book.next_contact_id || !contacts.insert(c.id) {
                    return Err(
                        crate::i18n::text("Identità contatto non valida o duplicata").into(),
                    );
                }
            }
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e.to_string()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > MAX_BYTES {
            return Err(crate::i18n::text("Rubrica oltre 8 MiB").into());
        }
        let library: Self = serde_json::from_slice(&bytes).map_err(|e| {
            crate::localized_format!(
                "Rubrica non leggibile: {e}",
                "Cannot read address book: {e}"
            )
        })?;
        library.validate()?;
        Ok(library)
    }
    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        self.validate()?;
        use std::os::{
            fd::AsRawFd,
            unix::fs::{DirBuilderExt, OpenOptionsExt},
        };
        let parent = path
            .parent()
            .ok_or(crate::i18n::text("Percorso rubrica non valido"))?;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(parent)
            .map_err(|e| e.to_string())?;
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(parent.join(".library.lock"))
            .map_err(|e| e.to_string())?;
        // SAFETY: the file descriptor remains open throughout this save operation.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } < 0 {
            return Err(crate::i18n::text("Rubrica occupata da un’altra istanza: riprova").into());
        }
        if path.exists() {
            let disk = Self::load(path)?;
            if disk.revision != self.revision {
                return Err(crate::i18n::text(
                    "Rubrica modificata da un’altra istanza: annulla la modifica e premi Rileggi",
                )
                .into());
            }
        } else if self.revision != 0 {
            return Err(crate::i18n::text(
                "Archivio rubrica rimosso dopo la lettura: verifica i dati e premi Rileggi",
            )
            .into());
        }
        let mut next = self.clone();
        next.revision = self
            .revision
            .checked_add(1)
            .ok_or(crate::i18n::text("Revisioni esaurite"))?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_BYTES {
            return Err(crate::i18n::text("Rubrica oltre 8 MiB").into());
        }
        if path.exists() {
            atomic_write(
                &path.with_file_name("library.previous.json"),
                &std::fs::read(path).map_err(|e| e.to_string())?,
            )?;
        }
        atomic_write(path, &bytes)?;
        *self = next;
        Ok(())
    }
}
impl Book {
    pub fn upsert(&mut self, mut contact: Contact) -> Result<u64, String> {
        contact.validate()?;
        if contact.id == 0 {
            if self.contacts.len() >= MAX_CONTACTS {
                return Err(crate::i18n::text("Massimo 10000 contatti").into());
            }
            contact.id = self.next_contact_id;
            self.next_contact_id = self
                .next_contact_id
                .checked_add(1)
                .ok_or(crate::i18n::text("Identificativi esauriti"))?;
            let id = contact.id;
            self.contacts.push(contact);
            Ok(id)
        } else {
            let current = self
                .contacts
                .iter_mut()
                .find(|c| c.id == contact.id)
                .ok_or(crate::i18n::text("Contatto non trovato"))?;
            let id = contact.id;
            *current = contact;
            Ok(id)
        }
    }
    pub fn import(&mut self, contacts: Vec<Contact>) -> Result<(), String> {
        // Commit a complete validated clone; no partial import on error.
        let mut candidate = self.clone();
        for mut contact in contacts {
            contact.id = 0;
            candidate.upsert(contact)?;
        }
        *self = candidate;
        Ok(())
    }
    pub fn csv(&self) -> String {
        let quote = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        let mut rows = vec![
            FIELDS
                .iter()
                .map(|s| quote(s))
                .collect::<Vec<_>>()
                .join(";"),
        ];
        for c in &self.contacts {
            rows.push(
                c.values()
                    .into_iter()
                    .map(quote)
                    .collect::<Vec<_>>()
                    .join(";"),
            );
        }
        rows.join("\r\n") + "\r\n"
    }
}
/// Bind only the chosen text object on first use, then update all address fields.
/// Other texts, graphics and layer order remain unchanged. Stored text is a snapshot.
pub fn apply_contact(
    doc: &Document,
    contact: &Contact,
    target: Option<u64>,
) -> Result<Document, String> {
    if doc.medium != Medium::Address || doc.printer_model != crate::printer_model::PrinterModel::Duo
    {
        return Err(crate::i18n::text(
            "La rubrica può essere stampata solo su etichette Address, mai su nastro",
        )
        .into());
    }
    let text = contact.formatted()?;
    let mut result = doc.clone();
    if !result.has_address_fields() {
        let id = target
            .filter(|id| {
                result
                    .objects
                    .iter()
                    .any(|o| o.id == *id && o.graphic.is_none())
            })
            .unwrap_or_else(|| result.add_text());
        result
            .objects
            .iter_mut()
            .find(|o| o.id == id)
            .unwrap()
            .address_field = true;
    }
    for object in result.objects.iter_mut().filter(|o| o.address_field) {
        object.text = text.clone();
        object.text_flow = TextFlow::Normal;
    }
    result.validate()?;
    Ok(result)
}

#[derive(Clone, Debug)]
pub struct CsvImport {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub mapping: [Option<usize>; 8],
}
impl CsvImport {
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_BYTES {
            return Err(crate::i18n::text("CSV oltre 8 MiB").into());
        }
        let text = text.trim_start_matches('\u{feff}');
        let semicolon = csv_rows(text, ';');
        let comma = csv_rows(text, ',');
        let mut rows = match semicolon {
            Ok(rows) if rows.first().is_some_and(|r| r.len() > 1) => rows,
            _ => comma?,
        };
        if rows.is_empty() {
            return Err(crate::i18n::text("CSV vuoto").into());
        }
        let headers = rows.remove(0);
        if headers.len() < 2 {
            return Err(crate::i18n::text(
                "CSV: serve una riga di intestazioni, separatore virgola o punto e virgola",
            )
            .into());
        }
        let names: HashSet<_> = headers.iter().map(|h| h.trim().to_lowercase()).collect();
        if headers.len() > 50
            || headers.iter().any(|h| h.trim().is_empty())
            || names.len() != headers.len()
        {
            return Err(
                crate::i18n::text("CSV: massimo 50 intestazioni diverse e non vuote").into(),
            );
        }
        if rows.iter().any(|r| r.len() != headers.len()) {
            return Err(crate::i18n::text("CSV: numero di colonne incoerente").into());
        }
        let aliases: [&[&str]; 8] = [
            &["nome e cognome", "nome", "name", "full_name"],
            &["azienda", "company"],
            &["via", "indirizzo", "street", "address"],
            &["civico", "house_number"],
            &["complemento", "extra"],
            &["cap", "postal_code", "postcode"],
            &["comune", "città", "citta", "city"],
            &["provincia", "province"],
        ];
        let mapping = std::array::from_fn(|i| {
            headers
                .iter()
                .position(|h| aliases[i].contains(&h.trim().to_lowercase().as_str()))
        });
        Ok(Self {
            headers,
            rows,
            mapping,
        })
    }
    pub fn contacts(&self) -> Result<Vec<Contact>, String> {
        let mut columns = HashSet::new();
        for index in self.mapping.iter().flatten() {
            if *index >= self.headers.len() || !columns.insert(*index) {
                return Err(
                    crate::i18n::text("Associa colonne diverse ai campi della rubrica").into(),
                );
            }
        }
        if self.mapping[0].is_none() && self.mapping[1].is_none()
            || [2, 5, 6, 7].iter().any(|i| self.mapping[*i].is_none())
        {
            return Err(
                crate::i18n::text("Associa nome o azienda, via, CAP, comune e provincia").into(),
            );
        }
        self.rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                if row.len() != self.headers.len() {
                    return Err(crate::localized_format!(
                        "Riga CSV {}: numero di colonne incoerente",
                        "CSV row {}: inconsistent column count",
                        i + 2
                    ));
                }
                let values = std::array::from_fn(|f| {
                    self.mapping[f]
                        .map(|n| row[n].trim().to_owned())
                        .unwrap_or_default()
                });
                let c = Contact::from_values(values);
                c.validate().map_err(|e| {
                    crate::localized_format!("Riga CSV {}: {e}", "CSV row {}: {e}", i + 2)
                })?;
                Ok(c)
            })
            .collect()
    }
}
pub fn read_csv(path: &Path) -> Result<CsvImport, String> {
    use std::io::Read;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err(crate::i18n::text("CSV oltre 8 MiB").into());
    }
    CsvImport::parse(
        std::str::from_utf8(&bytes)
            .map_err(|_| crate::i18n::text("Il CSV deve essere UTF-8 (anche con BOM)"))?,
    )
}
fn csv_rows(text: &str, delimiter: char) -> Result<Vec<Vec<String>>, String> {
    let mut chars = text.chars().peekable();
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut closed = false;
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                    closed = true;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        if ch == delimiter {
            row.push(std::mem::take(&mut field));
            closed = false;
        } else if ch == '\r' || ch == '\n' {
            if ch == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(std::mem::take(&mut field));
            if row.iter().any(|s| !s.trim().is_empty()) {
                rows.push(std::mem::take(&mut row));
            } else {
                row.clear();
            }
            closed = false;
        } else if ch == '"' && field.is_empty() && !closed {
            quoted = true;
        } else if closed {
            if !ch.is_whitespace() {
                return Err(
                    crate::i18n::text("CSV: carattere dopo la chiusura delle virgolette").into(),
                );
            }
        } else if ch == '"' {
            return Err(crate::i18n::text("CSV: virgolette non valide").into());
        } else {
            field.push(ch);
        }
        if row.len() > 50 || rows.len() > MAX_CONTACTS + 1 {
            return Err(crate::i18n::text("CSV: massimo 50 colonne e 10000 contatti").into());
        }
    }
    if quoted {
        return Err(crate::i18n::text("CSV: virgolette non chiuse").into());
    }
    if !row.is_empty() || !field.is_empty() || closed {
        row.push(field);
        rows.push(row);
    }
    if rows.len() > MAX_CONTACTS + 1 {
        return Err(crate::i18n::text("CSV: troppi contatti").into());
    }
    Ok(rows)
}
