//! egui address-book panel; persistence and CSV parsing live in address_book.
use crate::address_book::{Contact, CsvImport, FIELDS, Library};
use eframe::egui;
use std::collections::BTreeSet;

pub enum Action {
    Preview(Contact),
    Use(Contact),
    Save(Contact),
    Delete(u64),
    NewBook(String),
    Import,
    Export,
    CommitImport(CsvImport),
    Reload,
}
pub struct Panel {
    pub library: Library,
    pub storage_error: Option<String>,
    pub book_id: u64,
    pub contact_id: Option<u64>,
    pub checked: BTreeSet<u64>,
    search: String,
    draft: Option<Contact>,
    delete: Option<u64>,
    new_book: Option<String>,
    pub csv: Option<CsvImport>,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            library: Library::default(),
            storage_error: None,
            book_id: 1,
            contact_id: None,
            checked: BTreeSet::new(),
            search: String::new(),
            draft: None,
            delete: None,
            new_book: None,
            csv: None,
        }
    }
}
impl Panel {
    pub fn load() -> Self {
        let mut panel = Self::default();
        match Library::path().and_then(|path| Library::load(&path)) {
            Ok(library) => {
                panel.book_id = library.books[0].id;
                panel.library = library;
            }
            Err(error) => panel.storage_error = Some(error),
        }
        panel
    }
    pub fn accept(&mut self, library: Library, book: u64, contact: Option<u64>) {
        if self.book_id != book {
            self.checked.clear();
        }
        self.library = library;
        self.book_id = book;
        self.contact_id = contact;
        self.draft = None;
        self.new_book = None;
        self.delete = None;
        self.csv = None;
        self.storage_error = None;
        let valid: BTreeSet<_> = self
            .library
            .book(book)
            .unwrap()
            .contacts
            .iter()
            .map(|c| c.id)
            .collect();
        self.checked.retain(|id| valid.contains(id));
    }
    pub fn current(&self) -> Option<Contact> {
        self.library
            .book(self.book_id)
            .ok()?
            .contacts
            .iter()
            .find(|c| Some(c.id) == self.contact_id)
            .cloned()
    }
    pub fn checked_contacts(&self) -> Vec<Contact> {
        let mut contacts: Vec<Contact> = self
            .library
            .book(self.book_id)
            .map(|b| {
                b.contacts
                    .iter()
                    .filter(|c| self.checked.contains(&c.id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        contacts.sort_by_key(|c| (c.title().to_lowercase(), c.id));
        contacts
    }
    pub fn busy_dialog(&self) -> bool {
        self.draft.is_some()
            || self.delete.is_some()
            || self.new_book.is_some()
            || self.csv.is_some()
    }
    pub fn show(&mut self, ui: &mut egui::Ui, enabled: bool) -> Option<Action> {
        let mut action = None;
        ui.heading(crate::i18n::text("Rubrica italiana"));
        ui.label(crate::i18n::text(
            "Solo etichette Address · nastri disabilitati",
        ));
        if let Some(error) = &self.storage_error {
            ui.colored_label(ui.visuals().error_fg_color, error);
            ui.label(crate::i18n::text(
                "Archivio non modificabile finché il problema non viene risolto.",
            ));
            if ui.button(crate::i18n::text("Rileggi rubrica")).clicked() {
                action = Some(Action::Reload);
            }
            return action;
        }
        let can_edit = enabled && !self.busy_dialog();
        ui.add_enabled_ui(can_edit,|ui| {
            let old=self.book_id;
            egui::ComboBox::from_id_salt("address-book-list").width(235.).selected_text(self.library.book(self.book_id).map(|b|b.name.as_str()).unwrap_or(crate::i18n::text("Rubrica"))).show_ui(ui,|ui| {
                for book in &self.library.books {ui.selectable_value(&mut self.book_id,book.id,&book.name);}
            });
            if old!=self.book_id {self.checked.clear();self.contact_id=None;self.search.clear();}
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::text("Nuova rubrica…")).clicked(){self.new_book=Some(String::new());}
                if ui.button(crate::i18n::text("Rileggi")).on_hover_text(crate::i18n::text("Ricarica l’archivio locale e annulla le selezioni")).clicked(){action=Some(Action::Reload);}
            });
            ui.add_space(5.);
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(crate::i18n::text("Cerca nome, azienda o comune…")).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::text("Nuovo")).clicked(){self.draft=Some(Contact::default());}
                if ui.add_enabled(self.current().is_some(),egui::Button::new(crate::i18n::text("Modifica"))).clicked(){self.draft=self.current();}
                if ui.add_enabled(self.current().is_some(),egui::Button::new(crate::i18n::text("Elimina"))).clicked(){self.delete=self.contact_id;}
            });
            let filter=self.search.trim().to_lowercase();
            let contacts=self.library.book(self.book_id).unwrap().contacts.clone();
            let mut visible:Vec<_>=contacts.iter().filter(|c|c.values().iter().any(|v|v.to_lowercase().contains(&filter))).collect();
            visible.sort_by_key(|c|c.title().to_lowercase());
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::text("Seleziona visibili")).clicked(){self.checked.extend(visible.iter().map(|c|c.id));}
                if ui.button(crate::i18n::text("Nessuno")).clicked(){self.checked.clear();}
            });
            ui.label(crate::localized_format!("{} contatti · {} selezionati","{} contacts · {} selected",contacts.len(),self.checked.len()));
            egui::ScrollArea::vertical().id_salt("address-contacts").max_height(205.).show(ui,|ui| {
                for contact in visible {
                    ui.horizontal(|ui| {
                        let mut checked=self.checked.contains(&contact.id);
                        if ui.checkbox(&mut checked,"").changed(){if checked{self.checked.insert(contact.id);}else{self.checked.remove(&contact.id);}}
                        if ui.selectable_label(self.contact_id==Some(contact.id),format!("{} · {}",contact.title(),contact.city)).clicked(){self.contact_id=Some(contact.id);action=Some(Action::Preview(contact.clone()));}
                    });
                }
            });
            if let Some(contact)=self.current() {
                ui.separator();
                ui.label(contact.formatted().unwrap_or_else(|e|e));
                if ui.button(crate::i18n::text("Usa nell’etichetta Address")).on_hover_text(crate::i18n::text("Collega il riquadro testo selezionato; se non c’è, crea un oggetto Indirizzo. Gli altri oggetti restano invariati.")).clicked(){action=Some(Action::Use(contact));}
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::text("Importa CSV…")).clicked(){action=Some(Action::Import);}
                if ui.button(crate::i18n::text("Esporta CSV…")).clicked(){action=Some(Action::Export);}
            });
            ui.weak(crate::i18n::text("Le caselle selezionano i contatti da stampare. Copie sotto STAMPA indica le copie per ogni contatto."));
        });
        action
    }
    pub fn dialogs(&mut self, ctx: &egui::Context, enabled: bool) -> Option<Action> {
        let mut action = None;
        if let Some(mut contact) = self.draft.clone() {
            let mut cancel = false;
            egui::Window::new(if contact.id == 0 {
                crate::i18n::text("Nuovo contatto italiano")
            } else {
                crate::i18n::text("Modifica contatto")
            })
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_enabled_ui(enabled, |ui| {
                    egui::Grid::new("italian-contact-form")
                        .num_columns(2)
                        .show(ui, |ui| {
                            let fields = [
                                &mut contact.name,
                                &mut contact.company,
                                &mut contact.street,
                                &mut contact.house_number,
                                &mut contact.extra,
                                &mut contact.postal_code,
                                &mut contact.city,
                                &mut contact.province,
                            ];
                            for (label, value) in FIELDS.iter().zip(fields) {
                                ui.label(crate::i18n::text(label));
                                ui.add(
                                    egui::TextEdit::singleline(value)
                                        .char_limit(300)
                                        .desired_width(280.),
                                );
                                ui.end_row();
                            }
                        });
                    ui.separator();
                    match contact.formatted() {
                        Ok(text) => {
                            ui.label(text);
                        }
                        Err(error) => {
                            ui.colored_label(ui.visuals().warn_fg_color, error);
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                contact.validate().is_ok(),
                                egui::Button::new(crate::i18n::text("Salva contatto")),
                            )
                            .clicked()
                        {
                            action = Some(Action::Save(contact.clone()));
                        }
                        if ui.button(crate::i18n::text("Annulla")).clicked() {
                            cancel = true;
                        }
                    });
                });
            });
            self.draft = if cancel { None } else { Some(contact) };
        }
        if let Some(id) = self.delete {
            let mut cancel = false;
            egui::Window::new(crate::i18n::text("Elimina contatto")).collapsible(false).resizable(false).show(ctx,|ui| {
                ui.label(crate::i18n::text("Eliminare il contatto dalla rubrica? Le etichette salvate conservano il proprio indirizzo."));
                ui.add_enabled_ui(enabled,|ui| {ui.horizontal(|ui| {
                    if ui.button(crate::i18n::text("Elimina contatto")).clicked(){action=Some(Action::Delete(id));}
                    if ui.button(crate::i18n::text("Annulla")).clicked(){cancel=true;}
                });});
            });
            if cancel {
                self.delete = None;
            }
        }
        if let Some(mut name) = self.new_book.clone() {
            let mut cancel = false;
            egui::Window::new(crate::i18n::text("Nuova rubrica"))
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut name)
                                .char_limit(100)
                                .hint_text(crate::i18n::text("Nome della rubrica")),
                        );
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::text("Crea")).clicked() {
                                action = Some(Action::NewBook(name.clone()));
                            }
                            if ui.button(crate::i18n::text("Annulla")).clicked() {
                                cancel = true;
                            }
                        });
                    });
                });
            self.new_book = if cancel { None } else { Some(name) };
        }
        if let Some(mut csv) = self.csv.clone() {
            let mut cancel = false;
            egui::Window::new(crate::i18n::text("Importa contatti CSV")).collapsible(false).default_width(500.).show(ctx,|ui| {
                ui.add_enabled_ui(enabled,|ui| {
                    ui.label(crate::localized_format!("{} nuovi contatti. Tutte le righe devono essere valide; nessuna sostituzione dei contatti esistenti.","{} new contacts. All rows must be valid; existing contacts are not replaced.",csv.rows.len()));
                    egui::Grid::new("csv-columns").num_columns(2).show(ui,|ui| {
                        for (i,title) in FIELDS.iter().enumerate(){ui.label(crate::i18n::text(title));egui::ComboBox::from_id_salt(("csv-field",i)).selected_text(csv.mapping[i].map(|n|csv.headers[n].as_str()).unwrap_or(crate::i18n::text("Non importare"))).show_ui(ui,|ui| {
                            ui.selectable_value(&mut csv.mapping[i],None,crate::i18n::text("Non importare"));for (n,header) in csv.headers.iter().enumerate(){ui.selectable_value(&mut csv.mapping[i],Some(n),header);}
                        });ui.end_row();}
                    });
                    let contacts=csv.contacts();
                    match &contacts {Ok(contacts)=>{if let Some(c)=contacts.first(){ui.separator();ui.label(crate::i18n::text("Anteprima primo contatto:"));ui.label(c.formatted().unwrap());}},Err(error)=>{ui.colored_label(ui.visuals().error_fg_color,error);}}
                    ui.horizontal(|ui| {if ui.add_enabled(contacts.as_ref().is_ok_and(|v|!v.is_empty()),egui::Button::new(crate::i18n::text("Importa tutti"))).clicked(){action=Some(Action::CommitImport(csv.clone()));}
if ui.button(crate::i18n::text("Annulla")).clicked(){cancel=true;}});
                });
            });
            self.csv = if cancel { None } else { Some(csv) };
        }
        action
    }
}
