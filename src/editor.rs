use crate::document::{Alignment, Document, Medium, VerticalAlignment, atomic_write};
use crate::printing::{self, SubmittedPrint};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::{
    path::PathBuf,
    process::Command,
    sync::mpsc::{self, Receiver},
    time::Duration,
};

#[derive(Clone, Copy)]
enum Action {
    New(Medium),
    AddressBook,
    NewPrinter(crate::printer_model::PrinterModel, Medium),
    Open,
    Close,
}
enum TaskResult {
    Opened(Document, PathBuf),
    BooksSaved(crate::address_book::Library, u64, Option<u64>),
    BooksLoaded(crate::address_book::Library),
    CsvLoaded(crate::address_book::CsvImport),
    CsvExported(PathBuf),
    Saved(Document, PathBuf),
    Exported(PathBuf),
    Cancelled,
    ImageImported(crate::graphics::Graphic),
    PrintSubmitted(SubmittedPrint),
    PrintStatus(String),
    Printers(Result<Vec<printing::InstalledPrinter>, String>),
}

struct InlineEdit {
    id: u64,
    original: String,
    request_focus: bool,
}

pub struct Editor {
    doc: Document,
    saved: Document,
    path: Option<PathBuf>,
    selected: Option<u64>,
    undo: Vec<Document>,
    redo: Vec<Document>,
    zoom: f32,
    grid: bool,
    sidebar_insert: bool,
    sidebar_book: bool,
    books: crate::book_ui::Panel,
    fit_frames: u8,
    status: String,
    confirm: Option<Action>,
    next: Option<Action>,
    after_save: Option<Action>,
    task: Option<Receiver<Result<TaskResult, String>>>,
    allow_close: bool,
    capture: Option<PathBuf>,
    capture_requested: bool,
    last_print: Option<SubmittedPrint>,
    print_copies: u16,
    printer_dialog: Option<Result<Vec<printing::InstalledPrinter>, String>>,
    tape_queue: Option<String>,
    pnp_queue: Option<String>,
    battery: crate::battery::Monitor,
    address_queue: Option<String>,
    preferences: crate::preferences::Preferences,
    preview: Option<(Document, Result<egui::TextureHandle, String>)>,
    layout_error: Option<String>,
    follow_end: bool,
    follow_start: bool,
    scroll_offset: Vec2,
    inline_edit: Option<InlineEdit>,
    language_dialog: bool,
    language_error: Option<String>,
}

fn configure_context(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "label".into(),
        egui::FontData::from_static(include_bytes!("../assets/DejaVuSans.ttf")).into(),
    );
    fonts.font_data.insert(
        "label-bold".into(),
        egui::FontData::from_static(include_bytes!("../assets/DejaVuSans-Bold.ttf")).into(),
    );
    fonts
        .families
        .insert(egui::FontFamily::Name("Label".into()), vec!["label".into()]);
    fonts.families.insert(
        egui::FontFamily::Name("LabelBold".into()),
        vec!["label-bold".into()],
    );
    ctx.set_fonts(fonts);
    let mut visuals = egui::Visuals::light();
    visuals.warn_fg_color = Color32::from_rgb(145, 65, 0);
    visuals.error_fg_color = Color32::from_rgb(170, 25, 25);
    visuals.override_text_color = Some(Color32::from_rgb(34, 48, 55));
    visuals.weak_text_color = Some(Color32::from_rgb(80, 98, 107));
    visuals.panel_fill = Color32::from_rgb(240, 246, 247);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(229, 236, 238);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(235, 241, 242);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(165, 180, 184));
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(202, 230, 242);
    visuals.widgets.active.bg_fill = Color32::from_rgb(154, 208, 234);
    visuals.window_fill = Color32::from_rgb(247, 249, 250);
    visuals.selection.bg_fill = Color32::from_rgb(160, 214, 235);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(7., 5.);
        style.spacing.button_padding = Vec2::new(9., 5.);
    });
}

impl Editor {
    pub fn new(cc: &eframe::CreationContext<'_>, path: Option<PathBuf>) -> Self {
        let language = crate::i18n::directory().and_then(|p| crate::i18n::load(&p));
        if let Ok((choice, _)) = &language {
            crate::i18n::set(*choice);
        }
        configure_context(&cc.egui_ctx);
        let loaded = crate::preferences::Preferences::path()
            .and_then(|p| crate::preferences::Preferences::load(&p));
        let warning = loaded.as_ref().err().cloned();
        let preferences = loaded.unwrap_or_default();
        let doc = preferences.initial_document();
        let mut app = Self {
            saved: doc.clone(),
            doc,
            path: None,
            selected: Some(1),
            undo: vec![],
            redo: vec![],
            zoom: 1.4,
            grid: false,
            sidebar_insert: false,
            sidebar_book: false,
            books: crate::book_ui::Panel::load(),
            fit_frames: 3,
            status: crate::i18n::text("Pronto · scegli un formato e componi la tua etichetta")
                .into(),
            confirm: None,
            next: None,
            after_save: None,
            task: None,
            allow_close: false,
            capture: std::env::var_os("OPENDYMO_CAPTURE_TO").map(PathBuf::from),
            capture_requested: false,
            last_print: None,
            print_copies: 1,
            printer_dialog: None,
            tape_queue: None,
            pnp_queue: None,
            battery: crate::battery::Monitor::default(),
            address_queue: None,
            preferences: crate::preferences::Preferences::default(),
            preview: None,
            layout_error: None,
            follow_end: false,
            follow_start: false,
            scroll_offset: Vec2::ZERO,
            inline_edit: None,
            language_dialog: false,
            language_error: None,
        };
        app.language_dialog = language.as_ref().map_or(true, |(_, confirmed)| !confirmed);
        app.language_error = language.err();
        app.preferences = preferences;
        if let Some(warning) = warning {
            app.status = crate::localized_format!(
                "{warning} · uso formati predefiniti",
                "{warning} · using default formats"
            );
        }
        if let Some(path) = path {
            app.spawn(move || Document::load(&path).map(|doc| TaskResult::Opened(doc, path)));
        }
        app
    }
    fn resolve_layout(&mut self) {
        if self.inline_edit.as_ref().is_some_and(|e| {
            !self
                .doc
                .objects
                .iter()
                .any(|o| o.id == e.id && o.graphic.is_none())
        }) {
            self.inline_edit = None;
        }
        match crate::text_layout::resolve(&self.doc) {
            Ok(doc) => {
                self.doc = doc;
                self.layout_error = None;
            }
            Err(error) => self.layout_error = Some(error),
        }
    }
    fn update_preview(&mut self, ctx: &egui::Context) {
        if self
            .preview
            .as_ref()
            .is_none_or(|(doc, _)| doc != &self.doc)
        {
            let dpi = if self.doc.medium == Medium::Tape {
                180
            } else {
                300
            };
            let limit = ctx.input(|i| i.max_texture_side).clamp(1, 8192) as u32;
            let preview = printing::render_page(&self.doc, dpi).map(|image| {
                // GPU limits affect display sampling only, never print geometry/data.
                let image = if image.width().max(image.height()) > limit {
                    let ratio = limit as f32 / image.width().max(image.height()) as f32;
                    image::imageops::resize(
                        &image,
                        (image.width() as f32 * ratio).round().max(1.0) as u32,
                        (image.height() as f32 * ratio).round().max(1.0) as u32,
                        image::imageops::FilterType::Triangle,
                    )
                } else {
                    image
                };
                let rgba: Vec<u8> = image
                    .pixels()
                    .flat_map(|pixel| [0, 0, 0, 255 - pixel[0]])
                    .collect();
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [image.width() as usize, image.height() as usize],
                    &rgba,
                );
                ctx.load_texture(
                    "physical-label-preview",
                    image,
                    egui::TextureOptions::LINEAR,
                )
            });
            self.preview = Some((self.doc.clone(), preview));
        }
    }
    fn dirty(&self) -> bool {
        self.doc != self.saved
    }
    fn request(&mut self, action: Action) {
        if self.address_context()
            && matches!(
                action,
                Action::New(Medium::Tape) | Action::NewPrinter(_, Medium::Tape)
            )
        {
            self.status = crate::i18n::text(
                "Rubrica: selezione del nastro disabilitata. Usa una stampante Address.",
            )
            .into();
            return;
        }
        if matches!(action, Action::AddressBook) && self.doc.medium == Medium::Address {
            self.sidebar_book = true;
            self.inline_edit = None;
            return;
        }
        self.inline_edit = None;
        if self.dirty() {
            self.confirm = Some(action)
        } else {
            self.next = Some(action)
        }
    }
    fn spawn(&mut self, task: impl FnOnce() -> Result<TaskResult, String> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.task = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(task());
        });
        self.status = crate::i18n::text("Operazione in corso…").into();
    }
    fn save(&mut self, save_as: bool, after: Option<Action>) {
        self.inline_edit = None;
        self.after_save = after;
        let doc = self.doc.clone();
        let current = if save_as { None } else { self.path.clone() };
        self.spawn(move || {
            let path = match current {
                Some(p) => p,
                None => match choose_path("save")? {
                    Some(p) => with_extension(p, "opendymo"),
                    None => return Ok(TaskResult::Cancelled),
                },
            };
            doc.save(&path)?;
            Ok(TaskResult::Saved(doc, path))
        });
    }
    fn poll(&mut self) {
        let result = self.task.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Disconnected) => {
                Some(Err(crate::i18n::text("Operazione interrotta").into()))
            }
            Err(_) => None,
        });
        if let Some(result) = result {
            self.task = None;
            match result {
                Ok(TaskResult::BooksSaved(library, book, contact)) => {
                    self.books.accept(library, book, contact);
                    if self.doc.has_address_fields()
                        && let Some(contact) = self.books.current()
                    {
                        self.use_contact(&contact);
                    }
                    self.status = crate::i18n::text("Rubrica salvata localmente").into();
                }
                Ok(TaskResult::BooksLoaded(library)) => {
                    let book = library.books[0].id;
                    self.books.accept(library, book, None);
                    self.books.checked.clear();
                    self.status = crate::i18n::text("Rubrica riletta").into();
                }
                Ok(TaskResult::CsvLoaded(csv)) => {
                    self.books.csv = Some(csv);
                    self.status =
                        crate::i18n::text("Associa le colonne CSV e controlla l’anteprima").into();
                }
                Ok(TaskResult::CsvExported(path)) => {
                    self.status = crate::localized_format!(
                        "CSV esportato: {}",
                        "CSV exported: {}",
                        path.display()
                    );
                }
                Ok(TaskResult::Opened(doc, path)) => {
                    self.inline_edit = None;
                    self.sidebar_book = false;
                    self.books.checked.clear();
                    self.doc = doc.clone();
                    self.fit_frames = 3;
                    self.saved = doc;
                    self.path = Some(path);
                    self.selected = self.doc.objects.first().map(|o| o.id);
                    self.undo.clear();
                    self.redo.clear();
                    self.status = crate::i18n::text("Progetto aperto").into();
                }
                Ok(TaskResult::Saved(doc, path)) => {
                    self.saved = doc;
                    self.path = Some(path);
                    self.status = crate::i18n::text("Progetto salvato").into();
                    self.next = self.after_save.take();
                }
                Ok(TaskResult::Exported(path)) => {
                    self.status = crate::localized_format!(
                        "SVG esportato: {}",
                        "SVG exported: {}",
                        path.display()
                    )
                }
                Ok(TaskResult::PrintSubmitted(submitted)) => {
                    self.status = crate::localized_format!(
                        "Inviato a {} · lavoro {}. Verificare stampa e taglio sulla stampante.",
                        "Sent to {} · job {}. Check the printed output and cutter on the printer.",
                        submitted.queue,
                        submitted.job
                    );
                    match Document::load(&submitted.directory.join("document.opendymo")) {
                        Ok(doc) => {
                            self.preferences.remember(&doc);
                            if let Err(e) = crate::preferences::Preferences::path()
                                .and_then(|p| self.preferences.save(&p))
                            {
                                self.status.push_str(&crate::localized_format!(
                                    " · Formato non salvato: {e}",
                                    " · Format not saved: {e}"
                                ));
                            }
                        }
                        Err(e) => self.status.push_str(&crate::localized_format!(
                            " · Formato non recuperato: {e}",
                            " · Format not restored: {e}"
                        )),
                    }
                    self.last_print = Some(submitted);
                }
                Ok(TaskResult::PrintStatus(status)) => self.status = status,
                Ok(TaskResult::Printers(result)) => {
                    self.printer_dialog = Some(result);
                    self.status = crate::i18n::text("Rilevamento stampanti terminato").into();
                }
                Ok(TaskResult::ImageImported(graphic)) => {
                    self.undo.push(self.doc.clone());
                    if self.undo.len() > 100 {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                    self.selected = Some(self.doc.add_graphic(graphic));
                    self.resolve_layout();
                    self.status =
                        crate::i18n::text("Immagine incorporata nel progetto; originale invariato")
                            .into();
                }
                Ok(TaskResult::Cancelled) => {
                    self.after_save = None;
                    self.status = crate::i18n::text("Operazione annullata").into();
                }
                Err(error) => {
                    self.after_save = None;
                    self.status = crate::localized_format!("Errore: {error}", "Error: {error}");
                }
            }
        }
    }
    fn configure_printers(&mut self, battery_access: bool) {
        let result = (|| -> Result<(), String> {
            let executable = std::env::current_exe().map_err(|e| e.to_string())?;
            let installed = executable
                .parent()
                .and_then(|p| p.parent())
                .map(|p| p.join("setup-printers.sh"));
            let helper = installed.filter(|p| p.is_file()).unwrap_or_else(|| {
                PathBuf::from(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/scripts/setup_printers.sh"
                ))
            });
            if !helper.is_file() {
                return Err(crate::i18n::text(
                    "Helper configurazione non trovato: reinstalla il pacchetto completo",
                )
                .into());
            }
            for (terminal, args) in [
                ("konsole", vec!["--separate", "-e"]),
                ("xterm", vec!["-e"]),
                ("gnome-terminal", vec!["--wait", "--"]),
            ] {
                let mut command = Command::new(terminal);
                command.env(
                    "OPENDYMO_LANGUAGE",
                    if crate::i18n::is_english() {
                        "en"
                    } else {
                        "it"
                    },
                );
                command.args(args).arg("bash").arg(&helper);
                if battery_access {
                    command.arg("--battery-access");
                }
                match command.spawn() {
                    Ok(mut child) => {
                        std::thread::spawn(move || {
                            let _ = child.wait();
                        });
                        return Ok(());
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e.to_string()),
                }
            }
            Err(crate::localized_format!(
                "Nessun terminale supportato (konsole/xterm/gnome-terminal). Esegui bash '{}'",
                "No supported terminal (konsole/xterm/gnome-terminal). Run bash '{}'",
                helper.display()
            ))
        })();
        self.status = match result {
            Ok(()) => crate::i18n::text(
                "Configurazione aperta nel terminale. Al termine premi Aggiorna elenco.",
            )
            .into(),
            Err(e) => crate::localized_format!("Configurazione: {e}", "Setup: {e}"),
        };
    }
    fn new_document(&mut self, model: crate::printer_model::PrinterModel, medium: Medium) {
        self.sidebar_book = false;
        self.books.checked.clear();
        self.doc = self.preferences.new_document_for(model, medium);
        self.fit_frames = 3;
        self.resolve_layout();
        self.saved = self.doc.clone();
        self.path = None;
        self.selected = Some(1);
        self.undo.clear();
        self.redo.clear();
        self.status = crate::i18n::text("Nuovo progetto").into();
    }
    fn printer_selectable(&self, printer: &printing::InstalledPrinter) -> bool {
        printer.medium.is_some()
            && (!self.address_context() || printer.medium == Some(Medium::Address))
    }
    fn address_context(&self) -> bool {
        self.sidebar_book || self.doc.has_address_fields()
    }
    fn use_contact(&mut self, contact: &crate::address_book::Contact) {
        match crate::address_book::apply_contact(&self.doc, contact, self.selected) {
            Ok(doc) => {
                if doc != self.doc {
                    self.undo.push(self.doc.clone());
                    self.redo.clear();
                    self.doc = doc;
                }
                self.selected = self
                    .doc
                    .objects
                    .iter()
                    .find(|o| o.address_field)
                    .map(|o| o.id);
                self.inline_edit = None;
                self.fit_frames = 3;
                self.status =
                    crate::i18n::text("Indirizzo collegato alla rubrica · stampa solo Address")
                        .into();
            }
            Err(error) => self.status = error,
        }
    }
    fn book_action(&mut self, action: crate::book_ui::Action) {
        use crate::book_ui::Action as B;
        if self.task.is_some() {
            return;
        }
        match action {
            B::Preview(contact) => {
                if self.doc.has_address_fields() {
                    self.use_contact(&contact);
                }
            }
            B::Use(contact) => self.use_contact(&contact),
            B::Reload => self.spawn(|| {
                crate::address_book::Library::path()
                    .and_then(|p| crate::address_book::Library::load(&p))
                    .map(TaskResult::BooksLoaded)
            }),
            B::Import => self.spawn(|| {
                let Some(path) = choose_path("csv-open")? else {
                    return Ok(TaskResult::Cancelled);
                };
                crate::address_book::read_csv(&path).map(TaskResult::CsvLoaded)
            }),
            B::Export => {
                let text = match self.books.library.book(self.books.book_id) {
                    Ok(book) => book.csv(),
                    Err(e) => {
                        self.status = e;
                        return;
                    }
                };
                self.spawn(move || {
                    let Some(path) = choose_path("csv-save")? else {
                        return Ok(TaskResult::Cancelled);
                    };
                    let path = with_extension(path, "csv");
                    atomic_write(&path, text.as_bytes())?;
                    Ok(TaskResult::CsvExported(path))
                });
            }
            mutation => {
                if self.books.storage_error.is_some() {
                    self.status =
                        crate::i18n::text("Correggi l’archivio rubrica prima di modificarlo")
                            .into();
                    return;
                }
                let mut library = self.books.library.clone();
                let mut book = self.books.book_id;
                self.spawn(move || {
                    let contact = match mutation {
                        B::Save(contact) => Some(library.book_mut(book)?.upsert(contact)?),
                        B::Delete(id) => {
                            let contacts = &mut library.book_mut(book)?.contacts;
                            let before = contacts.len();
                            contacts.retain(|c| c.id != id);
                            if before == contacts.len() {
                                return Err(crate::i18n::text("Contatto non trovato").into());
                            }
                            None
                        }
                        B::NewBook(name) => {
                            book = library.add_book(&name)?;
                            None
                        }
                        B::CommitImport(csv) => {
                            library.book_mut(book)?.import(csv.contacts()?)?;
                            None
                        }
                        _ => return Err(crate::i18n::text("Operazione rubrica non valida").into()),
                    };
                    library.save(&crate::address_book::Library::path()?)?;
                    Ok(TaskResult::BooksSaved(library, book, contact))
                });
            }
        }
    }
    fn select_printer(&mut self) {
        self.printer_dialog = Some(Ok(Vec::new()));
        self.spawn(|| Ok(TaskResult::Printers(printing::installed_printers())));
    }
    fn prepare_print(&mut self) {
        let contacts = self.books.checked_contacts();
        if self.address_context() && !contacts.is_empty() {
            if self.task.is_some() || self.books.busy_dialog() {
                return;
            }
            if !self.doc.has_address_fields() {
                self.status = crate::i18n::text(
                    "Collega un contatto con Usa nell’etichetta Address prima di stampare",
                )
                .into();
                return;
            }
            let doc = self.doc.clone();
            let queue = self.address_queue.clone();
            let copies = self.print_copies;
            self.spawn(move || {
                let prepared =
                    printing::prepare_address_batch(&doc, &contacts, copies, queue.as_deref())?;
                printing::submit_copies(prepared, 1).map(TaskResult::PrintSubmitted)
            });
            return;
        }
        self.start_print(|doc, queue, copies| {
            let prepared = printing::prepare_for_queue(&doc, queue.as_deref())?;
            printing::submit_copies(prepared, copies)
        });
    }
    fn start_print(
        &mut self,
        submit: impl FnOnce(Document, Option<String>, u16) -> Result<SubmittedPrint, String>
        + Send
        + 'static,
    ) {
        if self.task.is_some() || self.books.busy_dialog() {
            return;
        }
        if self.sidebar_book && !self.doc.has_address_fields() {
            self.status =
                crate::i18n::text("Scegli un contatto e premi Usa nell’etichetta Address").into();
            return;
        }
        if let Err(error) = self.doc.validate() {
            self.status = error;
            return;
        }
        if self.battery.busy() {
            self.status =
                crate::i18n::text("Lettura batteria in corso: riprova tra un istante").into();
            return;
        }
        self.inline_edit = None;
        self.resolve_layout();
        let doc = self.doc.clone();
        let queue = match doc.medium {
            Medium::Tape if doc.printer_model == crate::printer_model::PrinterModel::Pnp => {
                self.pnp_queue.clone()
            }
            Medium::Tape => self.tape_queue.clone(),
            Medium::Address => self.address_queue.clone(),
        };
        let copies = self.print_copies;
        self.spawn(move || submit(doc, queue, copies).map(TaskResult::PrintSubmitted));
    }
    fn undo(&mut self) {
        self.inline_edit = None;
        if let Some(doc) = self.undo.pop() {
            self.redo.push(self.doc.clone());
            self.doc = doc;
            self.selected = self.doc.objects.first().map(|o| o.id);
        }
    }
    fn redo(&mut self) {
        self.inline_edit = None;
        if let Some(doc) = self.redo.pop() {
            self.undo.push(self.doc.clone());
            self.doc = doc;
            self.selected = self.doc.objects.first().map(|o| o.id);
        }
    }

    fn status_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Zoom");
                ui.add(
                    egui::Slider::new(&mut self.zoom, 0.05..=4.)
                        .fixed_decimals(1)
                        .show_value(false),
                );
                ui.label(format!("{:.0}%", self.zoom * 100.));
                ui.checkbox(&mut self.grid, crate::i18n::text("Griglia"));
                if ui.button(crate::i18n::text("Adatta")).clicked() {
                    self.fit_frames = 3;
                    self.follow_start = true;
                }
                if ui.button(crate::i18n::text("Inizio")).clicked() {
                    self.follow_start = true;
                }
                if ui.button(crate::i18n::text("Fine")).clicked() {
                    self.follow_end = true;
                }
            });
            ui.separator();
            let enabled = self.task.is_none()
                && self.confirm.is_none()
                && self.printer_dialog.is_none()
                && !self.books.busy_dialog();
            ui.horizontal(|ui| {
                let indicator_width = (ui.available_width() - 196.0).max(0.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(
                        indicator_width,
                        if self.doc.printer_model == crate::printer_model::PrinterModel::Pnp {
                            126.0
                        } else {
                            100.0
                        },
                    ),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(indicator_width);
                        ui.add_enabled_ui(enabled, |ui| {
                            if crate::printer_indicator::show(ui, &self.doc, Some(&self.battery)) {
                                self.select_printer();
                            }
                        });
                    },
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(180.0, 100.0),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| {
                        if ui
                            .add_enabled_ui(
                                enabled
                                    && !self.battery.busy()
                                    && (!self.sidebar_book
                                        || self.doc.has_address_fields()
                                            && self.books.storage_error.is_none()),
                                crate::ui_style::print_button,
                            )
                            .inner
                            .on_hover_text(crate::i18n::text(
                                "Ctrl+P · invia direttamente alla stampante",
                            ))
                            .clicked()
                        {
                            self.prepare_print();
                        }
                        ui.add_enabled_ui(enabled, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(crate::i18n::text("Copie:"));
                                ui.add(egui::DragValue::new(&mut self.print_copies).range(1..=100));
                            });
                        });
                    },
                );
            });
            let queue = match self.doc.medium {
                Medium::Tape
                    if self.doc.printer_model == crate::printer_model::PrinterModel::Pnp =>
                {
                    &self.pnp_queue
                }
                Medium::Tape => &self.tape_queue,
                Medium::Address => &self.address_queue,
            };
            if let Some(queue) = queue {
                ui.weak(crate::localized_format!(
                    "Coda selezionata: {queue}",
                    "Selected queue: {queue}"
                ));
            }
            if self.address_context() {
                let selection = if self.books.checked.is_empty() {
                    crate::i18n::text("indirizzo corrente").to_owned()
                } else {
                    crate::localized_format!(
                        "{} contatti selezionati",
                        "{} selected contacts",
                        self.books.checked.len()
                    )
                };
                ui.label(crate::localized_format!(
                    "Rubrica · solo Address · {selection} × {} copie",
                    "Address book · Address only · {selection} × {} copies",
                    self.print_copies
                ));
                if !self.doc.has_address_fields() {
                    ui.weak(crate::i18n::text(
                        "Scegli un contatto e premi Usa nell’etichetta Address.",
                    ));
                }
            }
            if self.doc.objects.len() > 1 {
                ui.colored_label(
                    Color32::from_rgb(145, 65, 0),
                    crate::i18n::text(
                        "Più livelli: controlla nell’etichetta che testo e codici siano leggibili.",
                    ),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                if self.task.is_some() {
                    ui.spinner();
                }
                ui.label(&self.status);
            });
        });
    }
    fn export_svg(&mut self) {
        let doc = self.doc.clone();
        self.spawn(move || {
            let Some(path) = choose_path("svg")? else {
                return Ok(TaskResult::Cancelled);
            };
            let path = with_extension(path, "svg");
            atomic_write(&path, doc.svg()?.as_bytes())?;
            Ok(TaskResult::Exported(path))
        });
    }
    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(245, 248, 248)))
            .show(ctx, |ui| {
                let enabled = self.task.is_none()
                    && self.confirm.is_none()
                    && self.printer_dialog.is_none()
                    && !self.books.busy_dialog();
                ui.add_enabled_ui(enabled, |ui| {
                    egui::MenuBar::new().ui(ui, |ui| {
                        ui.menu_button("File", |ui| {
                            if ui
                                .button(crate::i18n::text("Nuova etichetta Address"))
                                .clicked()
                            {
                                self.request(Action::New(Medium::Address));
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    !self.address_context(),
                                    egui::Button::new(crate::i18n::text("Nuovo nastro D1")),
                                )
                                .on_disabled_hover_text(crate::i18n::text(
                                    "Rubrica: solo etichette Address",
                                ))
                                .clicked()
                            {
                                self.request(Action::New(Medium::Tape));
                                ui.close();
                            }
                            ui.separator();
                            if ui.button(crate::i18n::text("Apri…    Ctrl+O")).clicked() {
                                self.request(Action::Open);
                                ui.close();
                            }
                            if ui.button(crate::i18n::text("Salva    Ctrl+S")).clicked() {
                                self.save(false, None);
                                ui.close();
                            }
                            if ui.button(crate::i18n::text("Salva come…")).clicked() {
                                self.save(true, None);
                                ui.close();
                            }
                            if ui.button(crate::i18n::text("Esporta SVG…")).clicked() {
                                self.export_svg();
                                ui.close();
                            }
                        });
                        ui.menu_button(crate::i18n::text("Modifica"), |ui| {
                            if ui
                                .add_enabled(
                                    !self.undo.is_empty(),
                                    egui::Button::new(crate::i18n::text("Annulla    Ctrl+Z")),
                                )
                                .clicked()
                            {
                                self.undo();
                                ui.close();
                            }
                            if ui
                                .add_enabled(
                                    !self.redo.is_empty(),
                                    egui::Button::new(crate::i18n::text("Ripeti    Ctrl+Shift+Z")),
                                )
                                .clicked()
                            {
                                self.redo();
                                ui.close();
                            }
                            if ui.button(crate::i18n::text("Proprietà oggetto")).clicked() {
                                self.sidebar_insert = true;
                                ui.close();
                            }
                        });
                        ui.menu_button(crate::i18n::text("Visualizza"), |ui| {
                            if ui.button("Lingua / Language…").clicked() {
                                self.language_dialog = true;
                                self.language_error = None;
                                ui.close();
                            }
                            ui.checkbox(&mut self.grid, crate::i18n::text("Griglia"));
                            if ui.button(crate::i18n::text("Tipi di etichetta")).clicked() {
                                self.sidebar_insert = false;
                                ui.close();
                            }
                            if ui
                                .button(crate::i18n::text("Oggetti e proprietà"))
                                .clicked()
                            {
                                self.sidebar_insert = true;
                                ui.close();
                            }
                        });
                        ui.menu_button(crate::i18n::text("Formato"), |ui| {
                            if let Some(object) = self
                                .doc
                                .objects
                                .iter_mut()
                                .find(|o| Some(o.id) == self.selected && o.graphic.is_none())
                            {
                                let flow = object.text_flow;
                                formatting_controls(ui, object);
                                if flow != object.text_flow {
                                    self.fit_frames = 3;
                                }
                            } else {
                                ui.label(crate::i18n::text("Seleziona un testo sull’etichetta."));
                            }
                        });
                        ui.menu_button(crate::i18n::text("Inserisci"), |ui| {
                            if ui.button(crate::i18n::text("Oggetti etichetta…")).clicked() {
                                self.sidebar_insert = true;
                                ui.close();
                            }
                        });
                        ui.menu_button("Layout", |ui| {
                            if let Some(index) = self
                                .doc
                                .objects
                                .iter()
                                .position(|o| Some(o.id) == self.selected)
                            {
                                let id = self.doc.objects[index].id;
                                let last = self.doc.objects.len() - 1;
                                for (title, target, enabled) in [
                                    (crate::i18n::text("In primo piano"), last, index < last),
                                    (
                                        crate::i18n::text("Avanti"),
                                        (index + 1).min(last),
                                        index < last,
                                    ),
                                    (
                                        crate::i18n::text("Indietro"),
                                        index.saturating_sub(1),
                                        index > 0,
                                    ),
                                    (crate::i18n::text("Sullo sfondo"), 0, index > 0),
                                ] {
                                    if ui.add_enabled(enabled, egui::Button::new(title)).clicked() {
                                        self.doc.move_layer(id, target);
                                        ui.close();
                                    }
                                }
                            } else {
                                ui.label(crate::i18n::text("Seleziona un oggetto sull’etichetta."));
                            }
                        });
                        ui.menu_button(crate::i18n::text("Stampante"), |ui| {
                            if ui
                                .button(crate::i18n::text("Seleziona stampante…"))
                                .clicked()
                            {
                                self.select_printer();
                                ui.close();
                            }
                            if let Some(job) = self.last_print.as_ref().map(|p| p.job.clone())
                                && ui.button(crate::i18n::text("Stato stampa")).clicked()
                            {
                                self.spawn(move || {
                                    printing::status(&job).map(TaskResult::PrintStatus)
                                });
                                ui.close();
                            }
                        });
                        ui.menu_button("?", |ui| {
                            ui.strong(concat!("OpenDymo ", env!("CARGO_PKG_VERSION")));
                            ui.label(crate::i18n::text(
                                "Doppio clic sul testo per scrivere sull’etichetta.",
                            ));
                            ui.label(crate::i18n::text(
                                "Ctrl+P stampa direttamente il numero di copie selezionato.",
                            ));
                        });
                    });
                });
                let (band, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.), Sense::hover());
                crate::ui_style::gradient(
                    ui.painter(),
                    band,
                    Color32::from_rgb(133, 148, 142),
                    Color32::from_rgb(82, 97, 91),
                );
                let tab = Rect::from_min_size(band.min + Vec2::new(7., 4.), Vec2::new(232., 28.));
                crate::ui_style::gradient(
                    ui.painter(),
                    tab,
                    Color32::from_rgb(124, 157, 168),
                    Color32::from_rgb(61, 91, 108),
                );
                ui.painter().rect_stroke(
                    tab,
                    3.,
                    Stroke::new(1.0_f32, Color32::from_rgb(190, 213, 222)),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    tab.center(),
                    Align2::CENTER_CENTER,
                    crate::i18n::text("Disegna e stampa etichette"),
                    FontId::proportional(14.),
                    Color32::WHITE,
                );
                ui.painter().text(
                    band.right_center() - Vec2::new(14., 0.),
                    Align2::RIGHT_CENTER,
                    concat!("OpenDymo  ", env!("CARGO_PKG_VERSION")),
                    FontId::proportional(13.),
                    Color32::WHITE,
                );
            });
    }
    fn editor_tools(&mut self, ui: &mut egui::Ui) {
        let enabled = self.task.is_none()
            && self.confirm.is_none()
            && self.printer_dialog.is_none()
            && !self.books.busy_dialog();
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::text("Apri…")).clicked() {
                    self.request(Action::Open);
                }
                if ui
                    .button(crate::i18n::text("Salva"))
                    .on_hover_text("Ctrl+S")
                    .clicked()
                {
                    self.save(false, None);
                }
                ui.separator();
                if ui
                    .add_enabled(
                        !self.undo.is_empty(),
                        egui::Button::new(if crate::i18n::is_english() {
                            "Undo"
                        } else {
                            "Annulla"
                        }),
                    )
                    .on_hover_text(if crate::i18n::is_english() {
                        "Undo"
                    } else {
                        "Annulla"
                    })
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(
                        !self.redo.is_empty(),
                        egui::Button::new(crate::i18n::text("Ripeti")),
                    )
                    .on_hover_text(crate::i18n::text("Ripeti"))
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();
                let name = self
                    .path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(crate::i18n::text("Senza titolo").into());
                ui.label(format!("{name}{}", if self.dirty() { " *" } else { "" }));
            });
            ui.vertical(|ui| {
                if let Some(obj) = self
                    .doc
                    .objects
                    .iter_mut()
                    .find(|o| Some(o.id) == self.selected && o.graphic.is_none())
                {
                    let flow = obj.text_flow;
                    formatting_controls(ui, obj);
                    if flow != obj.text_flow {
                        self.fit_frames = 3;
                    }
                } else {
                    ui.weak(crate::i18n::text(
                        "Seleziona un testo per modificarne carattere e allineamento.",
                    ));
                }
            });
        });
        ui.separator();
    }

    fn properties(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("properties").exact_width(280.0).resizable(false)
        .frame(egui::Frame::NONE.fill(Color32::from_rgb(237, 245, 246)).inner_margin(10))
        .show(ctx,|ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.books.busy_dialog()&&self.task.is_none()&&self.confirm.is_none()&&self.printer_dialog.is_none(),|ui| {
                    if ui.selectable_label(!self.sidebar_book&&!self.sidebar_insert,crate::i18n::text("Etichette")).clicked(){self.sidebar_book=false;self.sidebar_insert=false;}
                    if ui.selectable_label(!self.sidebar_book&&self.sidebar_insert,crate::i18n::text("Inserisci")).clicked(){self.sidebar_book=false;self.sidebar_insert=true;}
                    if ui.selectable_label(self.sidebar_book,crate::i18n::text("Rubrica")).clicked(){self.request(Action::AddressBook);}
                });
            });
            ui.separator();
            let content_height = (ui.available_height() - 107.).max(100.);
            egui::ScrollArea::vertical().max_height(content_height).show(ui, |ui| {
            if self.sidebar_book {
                if let Some(action)=self.books.show(ui,self.task.is_none()&&self.confirm.is_none()&&self.printer_dialog.is_none()) {self.book_action(action);}
                return;
            }
            ui.add_space(8.0);
            ui.heading(if self.sidebar_insert { crate::i18n::text("Oggetti etichetta") } else { crate::i18n::text("Tipi di etichetta") });
            ui.add_space(10.0);
            ui.add_enabled_ui(self.task.is_none()&&self.confirm.is_none() && self.printer_dialog.is_none(),|ui| {
                if !self.sidebar_insert {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::text("Mostra:"));
                    egui::ComboBox::from_id_salt("label-category")
                        .selected_text(if self.doc.medium==Medium::Address {crate::i18n::text("Etichette Address")} else {crate::i18n::text("Nastri D1")})
                        .width(174.).show_ui(ui, |ui| {
                            if ui.selectable_label(self.doc.medium==Medium::Address,crate::i18n::text("Etichette Address")).clicked() && self.doc.medium!=Medium::Address {self.request(Action::New(Medium::Address));}
                            if ui.add_enabled(!self.address_context(),egui::Button::selectable(self.doc.medium==Medium::Tape,crate::i18n::text("Nastri D1"))).on_disabled_hover_text(crate::i18n::text("Gli indirizzi della rubrica richiedono Address")).clicked() && self.doc.medium!=Medium::Tape {self.request(Action::New(Medium::Tape));}
                        });
                });
                ui.add_space(8.0);
                if self.doc.medium == Medium::Tape {
                    let mut orientation = self.doc.tape_orientation;
                    egui::ComboBox::from_id_salt("tape-orientation")
                        .selected_text(if self.doc.vertical_tape() {crate::i18n::text("Etichetta verticale")} else {crate::i18n::text("Etichetta orizzontale")})
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut orientation,crate::document::TapeOrientation::Horizontal,crate::i18n::text("Etichetta orizzontale"));
                            ui.selectable_value(&mut orientation,crate::document::TapeOrientation::Vertical,crate::i18n::text("Etichetta verticale"));
                        });
                    if orientation != self.doc.tape_orientation {
                        self.inline_edit = None;
                        if let Err(error)=self.doc.set_tape_orientation(orientation) {self.status=error;}
                        self.fit_frames=3;
                    }
                    ui.weak(crate::i18n::text("Larghezza = nastro montato. Lunghezza = lato di avanzamento."));
                }
                if self.doc.medium==Medium::Tape {
                    if ui.checkbox(&mut self.doc.auto_length,crate::i18n::text("Lunghezza automatica")).changed(){self.follow_end=true;}
                    ui.weak(crate::i18n::text("Il nastro cresce con il testo; i margini del taglio restano liberi."));
                }
                if self.doc.medium==Medium::Address {
                    ui.weak(crate::i18n::text("Scegli il formato inserito nella stampante."));
                    for profile in crate::label_profiles::PROFILES {
                        if crate::ui_style::label_card(ui, crate::i18n::text(profile.name), profile.codes,
                            profile.nominal_mm, self.doc.label_profile.as_deref() == Some(profile.id)).on_hover_text(profile.title()).clicked() {
                            match self.doc.select_label_profile(Some(profile.id)) {
                                Ok(()) => { self.fit_frames = 3; self.status = crate::i18n::text("Formato applicato: verifica che il contenuto entri.").into(); },
                                Err(error) => self.status = error,
                            }
                        }
                    }
                    if ui.button(crate::i18n::text("Formato personalizzato…")).clicked()
                        && let Err(error) = self.doc.select_label_profile(None) { self.status=error; }
                    if let Some(p)=self.doc.label_profile.as_deref().and_then(crate::label_profiles::find) { ui.weak(p.codes); ui.weak(crate::i18n::text("Misure tecniche e margini dal profilo. Conferma che il rotolo corrisponda.")); }
                }
                egui::Grid::new("dimensions").num_columns(2).spacing([8.0,8.0]).show(ui,|ui| {
                    ui.label(crate::i18n::text("Lunghezza"));
                    if self.doc.medium==Medium::Tape&&self.doc.auto_length {ui.label(format!("{:.1} mm · auto",self.doc.tape_length_mm()));}
                    else if self.doc.label_profile.is_some() {ui.label(format!("{:.2} mm",self.doc.width_mm));}
                    else if self.doc.medium == Medium::Address {ui.add(egui::DragValue::new(&mut self.doc.width_mm).range(10.0..=1000.0).speed(0.5).suffix(" mm"));}
                    else {
                        let mut length=self.doc.tape_length_mm();
                        if ui.add(egui::DragValue::new(&mut length).range(35.0..=1000.0).speed(0.5).suffix(" mm")).changed() {
                            if self.doc.vertical_tape() {self.doc.height_mm=length;} else {self.doc.width_mm=length;}
                        }
                    }
                    ui.end_row();
                    ui.label(crate::i18n::text("Larghezza"));
                    if self.doc.medium==Medium::Tape {
                        let mut tape_width=self.doc.tape_width_mm();
                        egui::ComboBox::from_id_salt("tape_width").selected_text(format!("{} mm",tape_width)).show_ui(ui,|ui| {
                            for &width in self.doc.printer_model.tape_widths(){ui.selectable_value(&mut tape_width,width,format!("{width} mm"));}
                        });
                        if self.doc.vertical_tape() { self.doc.width_mm=tape_width; } else {self.doc.height_mm=tape_width;}
                    }else if self.doc.label_profile.is_some(){ui.label(format!("{:.2} mm",self.doc.height_mm));}else{ui.add(egui::DragValue::new(&mut self.doc.height_mm).range(6.0..=300.0).speed(0.5).suffix(" mm"));}
                    ui.end_row();
                });
                ui.add_space(12.);
                if ui.button(crate::i18n::text("Apri etichetta salvata…")).clicked() { self.request(Action::Open); }
                } else {
                ui.add_space(14.0);ui.separator();ui.add_space(8.0);ui.heading(crate::i18n::text("Oggetti"));
                for obj in &self.doc.objects {
                    let title=match &obj.graphic {
                        Some(crate::graphics::Graphic::Qr{data}|crate::graphics::Graphic::Barcode{data,..})=>data.as_str(),
                        Some(crate::graphics::Graphic::Image{..})=>crate::i18n::text("Incorporata nel progetto"),
                        None=>obj.text.lines().next().unwrap_or(""),
                    };
                    let title:String=title.chars().take(25).collect();
                    if ui.selectable_label(self.selected==Some(obj.id),format!("{}  {}",obj.graphic.as_ref().map(|g|g.title()).unwrap_or("T"),if title.is_empty(){crate::i18n::text("Testo vuoto")}else{&title})).clicked(){self.selected=Some(obj.id);}
                }
                ui.add_space(8.);
                ui.add_enabled_ui(self.doc.objects.len()<500, |ui| {
                    if crate::ui_style::insert_item(ui, "T", crate::i18n::text("Testo"), crate::i18n::text("Testo o indirizzo sull’etichetta")).on_hover_text(crate::i18n::text("Testo o indirizzo sull’etichetta")).clicked() {
                        let id=self.doc.add_text(); self.selected=Some(id);
                        let original=self.doc.objects.last().unwrap().text.clone();
                        self.inline_edit=Some(InlineEdit{id,original,request_focus:true});
                    }
                    ui.add_enabled_ui(self.doc.objects.iter().filter(|o|o.graphic.is_some()).count()<32, |ui| {
                        if crate::ui_style::insert_item(ui, "Im", crate::i18n::text("Immagine…"), crate::i18n::text("Inserisci un’immagine PNG o JPEG")).clicked() {
                            self.spawn(|| { let Some(path)=choose_path("image")? else {return Ok(TaskResult::Cancelled);};
                                crate::graphics::import_image(&path).map(TaskResult::ImageImported) });
                        }
                        if crate::ui_style::insert_item(ui, "|||", crate::i18n::text("Codice a barre"), "Code 128, Code 39, EAN").clicked() {
                            self.selected=Some(self.doc.add_graphic(crate::graphics::Graphic::Barcode{symbology:crate::graphics::BarcodeType::Code128,data:"OPEN123".into()})); self.follow_end=true;
                        }
                        if crate::ui_style::insert_item(ui, "QR", "QR code", crate::i18n::text("Testo, indirizzo web o altri dati")).clicked() {
                            self.selected=Some(self.doc.add_graphic(crate::graphics::Graphic::Qr{data:"https://www.dymo.com".into()})); self.follow_end=true;
                        }
                    });
                });
                if ui.add_enabled(self.selected.is_some(),egui::Button::new(crate::i18n::text("Elimina oggetto selezionato"))).clicked(){self.doc.objects.retain(|o|Some(o.id)!=self.selected);self.selected=None;}
                ui.add_space(12.0);ui.separator();ui.add_space(8.0);
                let vertical_tape=self.doc.vertical_tape();
                if let Some(obj)=self.doc.objects.iter_mut().find(|o|Some(o.id)==self.selected) {
                    if let Some(graphic)=&mut obj.graphic {
                        ui.heading(graphic.title());
                        match graphic {
                            crate::graphics::Graphic::Image{dither,..}=> {ui.checkbox(dither,crate::i18n::text("Retinatura monocromatica"));ui.weak(crate::i18n::text("PNG/JPEG incorporato; proporzioni mantenute, sfondo bianco."));}
                            crate::graphics::Graphic::Qr{data}=> {ui.label(crate::i18n::text("Testo o URL"));ui.add(egui::TextEdit::multiline(data).desired_rows(3).char_limit(1500));ui.weak(crate::i18n::text("Correzione errori M; quiet zone 4 moduli inclusa."));}
                            crate::graphics::Graphic::Barcode{symbology,data}=> {
                                egui::ComboBox::from_id_salt("barcode-type").selected_text(format!("{symbology:?}")).show_ui(ui,|ui| {
                                    use crate::graphics::BarcodeType::*;
                                    for kind in [Code128,Code39,Ean13,Ean8] {ui.selectable_value(symbology,kind,format!("{kind:?}"));}
                                });
                                ui.label(crate::i18n::text("Dati da codificare"));ui.add(egui::TextEdit::singleline(data).char_limit(128));
                                ui.weak(crate::i18n::text("EAN: 12/7 cifre con checksum automatico, oppure 13/8 cifre verificate. Code128: ASCII stampabile; Code39: maiuscole e simboli ammessi."));
                                ui.weak(crate::i18n::text("Per una didascalia aggiungi un oggetto Testo separato."));
                            }
                        }
                        ui.weak(crate::i18n::text("Riquadro e margini bianchi devono stare interamente nell’area stampabile; ingrandisci se i moduli sono troppo piccoli."));
                    } else {
                        ui.heading(if obj.address_field {crate::i18n::text("Indirizzo dalla rubrica")} else {crate::i18n::text("Testo selezionato")});ui.add_space(6.0);
                        if obj.address_field {ui.weak(crate::i18n::text("Modifica il contatto nella scheda Rubrica; l’etichetta conserva il proprio indirizzo salvato."));}
                        ui.add_enabled_ui(!obj.address_field,|ui| {
                        if ui.button(crate::i18n::text("Modifica sull'etichetta")).clicked() {self.inline_edit=Some(InlineEdit{id:obj.id,original:obj.text.clone(),request_focus:true});}
                        if ui.add(egui::TextEdit::multiline(&mut obj.text).id(egui::Id::new("label-text-input")).desired_width(f32::INFINITY).desired_rows(4).char_limit(5000)).changed(){self.follow_end=true;}
                        ui.add_space(8.0);
                        });
                        ui.label(crate::i18n::text("Allineamento verticale del testo"));
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut obj.vertical_alignment,VerticalAlignment::Top,crate::i18n::text("Alto"));
                            ui.selectable_value(&mut obj.vertical_alignment,VerticalAlignment::Middle,crate::i18n::text("Centro"));
                            ui.selectable_value(&mut obj.vertical_alignment,VerticalAlignment::Bottom,crate::i18n::text("Basso"));
                        });
                    }
                    ui.add_space(8.0);
                    egui::Grid::new("object_bounds").num_columns(2).show(ui,|ui| {
                        for (name,value,max) in [("X",&mut obj.x_mm,1000.0),("Y",&mut obj.y_mm,if vertical_tape{1000.}else{300.}),(crate::i18n::text("Lunghezza"),&mut obj.width_mm,1000.0),(crate::i18n::text("Altezza"),&mut obj.height_mm,if vertical_tape{1000.}else{300.})] {
                            ui.label(crate::i18n::text(name));
                            ui.add_enabled_ui(!(self.doc.medium==Medium::Tape&&self.doc.auto_length&&obj.graphic.is_none()&&(name==crate::i18n::text("Lunghezza")||name==crate::i18n::text("Altezza"))),|ui|{
                                ui.add(egui::DragValue::new(value).range(if name=="X"||name=="Y"{0.0}else{1.0}..=max).speed(0.1).suffix(" mm"));
                            });ui.end_row();
                        }
                    });
                    if obj.graphic.is_none() && !(self.doc.medium==Medium::Tape&&self.doc.auto_length) {
                        let (width,height)=crate::text_layout::measure_object(obj,obj.font_size_pt).unwrap_or((f32::INFINITY,f32::INFINITY));
                        if width>obj.width_mm+0.15||height>obj.height_mm+0.15 {ui.colored_label(Color32::from_rgb(145, 65, 0),crate::i18n::text("Il testo non entra: attiva Lunghezza automatica o allarga il riquadro. La stampa viene bloccata."));}
                    } else if obj.graphic.is_none() {ui.weak(crate::i18n::text("Corpo ridotto automaticamente solo se necessario per l'altezza del nastro."));}
                    if obj.x_mm+obj.width_mm>self.doc.width_mm||obj.y_mm+obj.height_mm>self.doc.height_mm {ui.colored_label(Color32::from_rgb(145, 65, 0),crate::i18n::text("Il riquadro supera l’etichetta: il contenuto verrà ritagliato."));}
                }else{ui.weak(crate::i18n::text("Seleziona un testo sul foglio o aggiungine uno."));}
                ui.separator();
                ui.heading(crate::i18n::text("Livelli"));
                ui.weak(crate::i18n::text("Dall’alto: primo piano → sfondo. Clicca un livello per selezionarlo."));
                for (index, object) in self.doc.objects.iter().enumerate().rev() {
                    let title = match &object.graphic {
                        Some(crate::graphics::Graphic::Qr { .. }) => "QR".to_string(),
                        Some(crate::graphics::Graphic::Barcode { .. }) => crate::i18n::text("Codice a barre").to_string(),
                        Some(crate::graphics::Graphic::Image { .. }) => crate::i18n::text("Immagine").to_string(),
                        None => crate::localized_format!("Testo: {}","Text: {}", object.text.chars().take(22).collect::<String>()),
                    };
                    if ui.selectable_label(self.selected==Some(object.id),format!("{} · {}",index+1,title)).clicked() {
                        self.inline_edit = None;
                        self.selected = Some(object.id);
                    }
                }
                if let Some(index)=self.doc.objects.iter().position(|o|Some(o.id)==self.selected) {
                    let id=self.doc.objects[index].id;
                    let last=self.doc.objects.len()-1;
                    ui.horizontal(|ui| {
                        if ui.add_enabled(index>0,egui::Button::new(crate::i18n::text("Indietro"))).clicked() {self.doc.move_layer(id,index-1);}
                        if ui.add_enabled(index<last,egui::Button::new(crate::i18n::text("Avanti"))).clicked() {self.doc.move_layer(id,index+1);}
                    });
                    ui.horizontal(|ui| {
                        if ui.add_enabled(index>0,egui::Button::new(crate::i18n::text("Sullo sfondo"))).clicked() {self.doc.move_layer(id,0);}
                        if ui.add_enabled(index<last,egui::Button::new(crate::i18n::text("In primo piano"))).clicked() {self.doc.move_layer(id,last);}
                    });
                }
                ui.add_space(8.0);ui.label(crate::i18n::text("Posiziona il riquadro nell'area stampabile"));
                if let Ok(area)=printing::printable_area(&self.doc) {
                    let auto=self.doc.medium==Medium::Tape&&self.doc.auto_length;
                    let vertical=self.doc.vertical_tape();
                    if let Some(o)=self.doc.objects.iter_mut().find(|o|Some(o.id)==self.selected) {
                        ui.add_enabled_ui((!auto||vertical)&&o.width_mm<=area.width_mm,|ui| {ui.horizontal(|ui| {
                            for (name,fraction) in [(crate::i18n::text("Sinistra"),0.),(crate::i18n::text("Centro X"),0.5),(crate::i18n::text("Destra"),1.)] {
                                if ui.button(name).clicked(){o.x_mm=area.x_mm+(area.width_mm-o.width_mm)*fraction;}
                            }
                        });});
                        ui.add_enabled_ui((!auto||!vertical)&&o.height_mm<=area.height_mm,|ui| {ui.horizontal(|ui| {
                            for (name,fraction) in [(crate::i18n::text("Alto"),0.),(crate::i18n::text("Centro Y"),0.5),(crate::i18n::text("Basso"),1.)] {
                                if ui.button(name).clicked(){o.y_mm=area.y_mm+(area.height_mm-o.height_mm)*fraction;}
                            }
                        });});
                        if auto {ui.weak(if vertical {crate::i18n::text("Nastro verticale: la lunghezza segue il testo dall’alto in basso.")} else {crate::i18n::text("D1 automatico: la lunghezza segue il testo; posizionamento X manuale.")});}
                    }
                }
                ui.add_space(12.0);ui.separator();ui.weak(crate::i18n::text("Font incluso o font TrueType/OpenType di sistema.\nTrascina il riquadro per spostare il testo.\nDimensioni fisiche in millimetri."));
                }
            });
            });
            ui.add_space((ui.available_height() - 103.).max(0.));
            ui.separator();
            if ui.add_sized([ui.available_width(), 22.],egui::Button::new(crate::i18n::text("Tipi di etichetta")).selected(!self.sidebar_insert)).clicked() {self.sidebar_book=false;self.sidebar_insert=false;}
            if ui.add_enabled(self.task.is_none() && self.confirm.is_none() && self.printer_dialog.is_none() && !self.books.busy_dialog(),egui::Button::new(crate::i18n::text("Etichette salvate…")).min_size(Vec2::new(ui.available_width(),22.))).clicked() {self.request(Action::Open);}
            if ui.add_sized([ui.available_width(),22.],egui::Button::new(crate::i18n::text("Oggetti e livelli")).selected(self.sidebar_insert)).clicked() {self.sidebar_book=false;self.sidebar_insert=true;}
        });
    }

    fn language_selector(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(60.);
                ui.heading("OpenDymo · Lingua / Language");
                ui.label("Scegli la lingua dell’app / Choose the app language");
                ui.label(if crate::i18n::is_english() {
                    "Current choice: English"
                } else {
                    "Scelta attuale: Italiano"
                });
                ui.add_space(15.);
                for (title, language) in [
                    ("Italiano", crate::i18n::Language::Italian),
                    ("English", crate::i18n::Language::English),
                ] {
                    if ui
                        .add_sized([220., 42.], egui::Button::new(title))
                        .clicked()
                    {
                        match crate::i18n::directory().and_then(|p| crate::i18n::save(&p, language))
                        {
                            Ok(()) => {
                                crate::i18n::set(language);
                                self.language_dialog = false;
                                self.language_error = None;
                                self.preview = None;
                                self.layout_error = None;
                                self.status = crate::i18n::text(
                                    "Pronto · scegli un formato e componi la tua etichetta",
                                )
                                .into();
                                self.fit_frames = 3;
                                ctx.request_repaint();
                            }
                            Err(error) => self.language_error = Some(error),
                        }
                    }
                }
                if let Some(error) = &self.language_error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                ui.add_space(10.);
                ui.label(
                    "Puoi cambiarla in Visualizza > Lingua / Change it later in View > Language",
                );
            });
        });
    }

    fn inline_editor(&mut self, ui: &mut egui::Ui, label: Rect, scale: f32) {
        let Some(edit) = self.inline_edit.as_ref() else {
            return;
        };
        let (id, original, focus) = (edit.id, edit.original.clone(), edit.request_focus);
        // The double-click belongs to the selection widget. Start TextEdit on
        // the next frame so that its release cannot immediately steal focus.
        if focus && ui.input(|i| i.pointer.any_released()) {
            ui.ctx().request_repaint();
            return;
        }
        let Some(index) = self
            .doc
            .objects
            .iter()
            .position(|o| o.id == id && o.graphic.is_none())
        else {
            self.inline_edit = None;
            return;
        };
        let object = self.doc.objects[index].clone();
        if let Err(error) = crate::text_layout::object_font(&object) {
            self.status = error;
            self.inline_edit = None;
            return;
        }
        let size = crate::text_layout::effective_size_pt(&self.doc, &object)
            .unwrap_or(object.font_size_pt);
        let font = inline_font(ui.ctx(), &object, size * 96. / 72. * self.zoom);
        let rect = Rect::from_min_size(
            label.min + Vec2::new(object.x_mm, object.y_mm) * scale,
            Vec2::new(object.width_mm, object.height_mm) * scale,
        );
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let finish = ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Enter));
        let widget_id = egui::Id::new(("inline-label-text", id));
        if focus {
            egui::text_edit::TextEditState::default().store(ui.ctx(), widget_id);
            ui.memory_mut(|m| m.request_focus(widget_id));
        }
        let mut response = None;
        ui.scope(|ui| {
            ui.set_clip_rect(rect.intersect(label).intersect(ui.clip_rect()));
            ui.painter().rect_filled(rect, 0., Color32::WHITE);
            let (_, height) = crate::text_layout::measure_object(&object, size).unwrap_or((0., 0.));
            let extra = (object.height_mm - height).max(0.);
            let offset = match object.vertical_alignment {
                VerticalAlignment::Top => 0.,
                VerticalAlignment::Middle => extra / 2.,
                VerticalAlignment::Bottom => extra,
            };
            let edit_rect = Rect::from_min_max(rect.min + Vec2::new(0., offset * scale), rect.max);
            let align = match object.alignment {
                Alignment::Left => egui::Align::LEFT,
                Alignment::Center => egui::Align::Center,
                Alignment::Right => egui::Align::RIGHT,
            };
            // The print renderer only breaks at explicit newlines. Never let
            // TextEdit wrap words to the viewport/object width at high zoom.
            let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _width: f32| {
                let job = inline_text_job(text.as_str(), font.clone());
                ui.fonts_mut(|fonts| fonts.layout_job(job))
            };
            response = Some(
                ui.put(
                    edit_rect,
                    egui::TextEdit::multiline(&mut self.doc.objects[index].text)
                        .id(widget_id)
                        .font(font.clone())
                        .layouter(&mut layouter)
                        .horizontal_align(align)
                        .margin(Vec2::ZERO)
                        .frame(false)
                        .desired_width(edit_rect.width())
                        .char_limit(5000),
                ),
            );
        });
        let response = response.expect("Inline widget");
        if let Some(edit) = &mut self.inline_edit {
            edit.request_focus = false;
        }
        if response.changed() {
            self.follow_end = self.doc.medium == Medium::Tape && self.doc.auto_length;
        }
        if escape {
            self.doc.objects[index].text = original;
        }
        if escape || finish || response.lost_focus() {
            response.surrender_focus();
            self.inline_edit = None;
            self.status =
                crate::i18n::text("Testo aggiornato · doppio clic per modificarlo sul foglio")
                    .into();
        }
    }

    fn canvas(&mut self, ctx: &egui::Context) {
        self.update_preview(ctx);
        egui::CentralPanel::default().show(ctx, |ui| {
            self.editor_tools(ui);
            if let Some(error) = &self.layout_error {
                ui.colored_label(Color32::from_rgb(145, 65, 0), error);
            }
            if let Some((_, Err(error))) = &self.preview {
                ui.colored_label(Color32::from_rgb(145, 65, 0), error);
            }
            ui.add_space(8.0);
            if self.fit_frames > 0 {
                let width = (ui.available_width() - 100.).max(20.);
                let height = (ui.available_height() - 100.).max(20.);
                self.zoom = (width / (self.doc.width_mm * 96. / 25.4))
                    .min(height / (self.doc.height_mm * 96. / 25.4)).clamp(0.05, 4.);
                self.fit_frames -= 1;
                ctx.request_repaint();
            }
            let scroll = egui::ScrollArea::both()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .show_viewport(ui, |ui, viewport| {
                    let scale = 96.0 / 25.4 * self.zoom;
                    let label_size =
                        Vec2::new(self.doc.width_mm * scale, self.doc.height_mm * scale);
                    let area_size = (label_size + Vec2::splat(100.0)).max(viewport.size());
                    let (area, response) = ui.allocate_exact_size(area_size, Sense::click());
                    let painter = ui.painter_at(area);
                    painter.rect_filled(area, 0.0, Color32::from_rgb(160, 165, 165));
                    let label_rect = Rect::from_center_size(area.center(), label_size);
                    painter.rect_filled(
                        label_rect.translate(Vec2::new(4.0, 6.0)),
                        3.0,
                        Color32::from_black_alpha(80),
                    );
                    painter.rect_filled(label_rect, if self.doc.medium == Medium::Address { 14. } else { 2. }, Color32::WHITE);
                    // Physical rulers are editor overlays and never enter the print raster.
                    let ruler_step = if scale * 10. >= 35. {
                        10.
                    } else if scale * 50. >= 35. {
                        50.
                    } else {
                        100.
                    };
                    for i in 0..=(self.doc.width_mm / ruler_step) as usize {
                        let x = label_rect.left() + i as f32 * ruler_step * scale;
                        painter.line_segment(
                            [
                                Pos2::new(x, label_rect.top() - 6.),
                                Pos2::new(x, label_rect.top() - 2.),
                            ],
                            Stroke::new(1.0_f32, Color32::GRAY),
                        );
                        painter.text(
                            Pos2::new(x, label_rect.top() - 9.),
                            Align2::CENTER_BOTTOM,
                            format!("{}", i as f32 * ruler_step),
                            FontId::proportional(10.),
                            Color32::DARK_GRAY,
                        );
                    }
                    for i in 0..=(self.doc.height_mm / 10.) as usize {
                        let y = label_rect.top() + i as f32 * 10. * scale;
                        painter.text(
                            Pos2::new(label_rect.left() - 9., y),
                            Align2::RIGHT_CENTER,
                            format!("{}", i * 10),
                            FontId::proportional(10.),
                            Color32::DARK_GRAY,
                        );
                    }
                    let clipped = painter.with_clip_rect(label_rect.intersect(area));
                    if self.grid {
                        let step = 5.0 * scale;
                        for col in 1..(self.doc.width_mm / 5.0) as usize {
                            let x = label_rect.left() + col as f32 * step;
                            clipped.line_segment(
                                [
                                    Pos2::new(x, label_rect.top()),
                                    Pos2::new(x, label_rect.bottom()),
                                ],
                                Stroke::new(0.5_f32, Color32::from_gray(230)),
                            );
                        }
                        for row in 1..(self.doc.height_mm / 5.0) as usize {
                            let y = label_rect.top() + row as f32 * step;
                            clipped.line_segment(
                                [
                                    Pos2::new(label_rect.left(), y),
                                    Pos2::new(label_rect.right(), y),
                                ],
                                Stroke::new(0.5_f32, Color32::from_gray(230)),
                            );
                        }
                    }
                    if let Ok(area) = printing::printable_area(&self.doc) {
                        let inner = Rect::from_min_size(
                            label_rect.min + Vec2::new(area.x_mm, area.y_mm) * scale,
                            Vec2::new(area.width_mm, area.height_mm) * scale,
                        );
                        let margin = Color32::from_rgba_unmultiplied(230, 160, 30, 35);
                        for rect in [
                            Rect::from_min_max(
                                label_rect.min,
                                Pos2::new(inner.left(), label_rect.bottom()),
                            ),
                            Rect::from_min_max(
                                Pos2::new(inner.right(), label_rect.top()),
                                label_rect.max,
                            ),
                            Rect::from_min_max(
                                Pos2::new(inner.left(), label_rect.top()),
                                Pos2::new(inner.right(), inner.top()),
                            ),
                            Rect::from_min_max(
                                Pos2::new(inner.left(), inner.bottom()),
                                Pos2::new(inner.right(), label_rect.bottom()),
                            ),
                        ] {
                            clipped.rect_filled(rect, 0.0, margin);
                        }
                        clipped.rect_stroke(
                            inner,
                            0.0,
                            Stroke::new(1.0_f32, Color32::from_rgb(190, 145, 45)),
                            StrokeKind::Inside,
                        );
                    }
                    if response.clicked() {
                        self.selected = None;
                    }
                    let interactive = self.task.is_none()
                        && self.confirm.is_none()
                         && self.printer_dialog.is_none() && !self.books.busy_dialog();
                    // Last object paints on top; pointer selection below also prefers topmost.
                    let pointer = ui.input(|i| i.pointer.interact_pos());
                    let hit = pointer.and_then(|pos| {
                        self.doc
                            .objects
                            .iter()
                            .rev()
                            .find(|o| {
                                let rect = Rect::from_min_size(
                                    label_rect.min + Vec2::new(o.x_mm, o.y_mm) * scale,
                                    Vec2::new(o.width_mm, o.height_mm) * scale,
                                );
                                rect.intersect(label_rect).contains(pos)
                            })
                            .map(|o| o.id)
                    });
                    if let Some((_, Ok(texture))) = &self.preview {
                        clipped.image(
                            texture.id(),
                            label_rect,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                    for obj in &mut self.doc.objects {
                        let rect = Rect::from_min_size(
                            label_rect.min + Vec2::new(obj.x_mm, obj.y_mm) * scale,
                            Vec2::new(obj.width_mm, obj.height_mm) * scale,
                        );
                        if interactive && self.inline_edit.is_none() {
                            let sense = if hit == Some(obj.id) || self.selected == Some(obj.id) {
                                Sense::click_and_drag()
                            } else {
                                Sense::hover()
                            };
                            let response = ui.interact(
                                rect.intersect(label_rect),
                                egui::Id::new(("object", obj.id)),
                                sense,
                            );
                            if response.clicked() || response.drag_started() {
                                self.selected = Some(obj.id);
                            }
                            if response.double_clicked() && obj.address_field {self.sidebar_book=true;self.inline_edit=None;}
                            if response.double_clicked() && obj.graphic.is_none() && !obj.address_field {
                                self.selected=Some(obj.id);
                                self.sidebar_insert=true;
                                self.inline_edit=Some(InlineEdit{id:obj.id,original:obj.text.clone(),request_focus:true});
                                self.status=crate::i18n::text("Scrivi sull'etichetta · Invio: nuova riga · Ctrl+Invio: termina · Esc: annulla").into();
                            }
                            if response.hovered() && obj.graphic.is_none() {response.clone().on_hover_text(crate::i18n::text("Doppio clic per scrivere direttamente qui"));}
                            if response.dragged() && self.inline_edit.is_none() {
                                let delta = response.drag_delta() / scale;
                                obj.x_mm = (obj.x_mm + delta.x)
                                    .clamp(0.0, (self.doc.width_mm - obj.width_mm).max(0.0));
                                obj.y_mm = (obj.y_mm + delta.y)
                                    .clamp(0.0, (self.doc.height_mm - obj.height_mm).max(0.0));
                            }
                        }
                        if self.selected == Some(obj.id) {
                            clipped.rect_stroke(
                                rect,
                                0.0,
                                Stroke::new(1.5_f32, Color32::from_rgb(0, 135, 125)),
                                StrokeKind::Inside,
                            );
                        }
                    }
                    if interactive {self.inline_editor(ui,label_rect,scale);}
                    if self.follow_end {
                        ui.scroll_to_rect(
                            Rect::from_center_size(
                                Pos2::new(label_rect.right() + 20.0, label_rect.center().y),
                                Vec2::splat(1.0),
                            ),
                            Some(egui::Align::RIGHT),
                        );
                        self.follow_end = false;
                    } else if self.follow_start {
                        ui.scroll_to_rect(
                            Rect::from_center_size(
                                Pos2::new(label_rect.left() - 20.0, label_rect.center().y),
                                Vec2::splat(1.0),
                            ),
                            Some(egui::Align::LEFT),
                        );
                        self.follow_start = false;
                    }
                    painter.text(
                        Pos2::new(label_rect.center().x, label_rect.bottom() + 22.0),
                        Align2::CENTER_CENTER,
                        format!(
                            "{:.1} × {:.1} mm · {}",
                            self.doc.width_mm,
                            self.doc.height_mm,
                            if self.doc.medium == Medium::Tape {
                                crate::i18n::text("Nastro D1")
                            } else {
                                "Address"
                            }
                        ),
                        FontId::proportional(13.0),
                        Color32::from_rgb(46, 56, 60),
                    );
                });
            self.scroll_offset = scroll.state.offset;
        });
    }
}

impl eframe::App for Editor {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.language_dialog {
            self.language_selector(ctx);
            return;
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "OpenDymo {} · {}",
            env!("CARGO_PKG_VERSION"),
            if crate::i18n::is_english() {
                "Label editor"
            } else {
                "Editor etichette"
            }
        )));
        self.poll();
        if let Some(path) = self.capture.as_ref() {
            let screenshot = ctx.input(|input| {
                input.events.iter().find_map(|event| {
                    if let egui::Event::Screenshot { image, .. } = event {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(image) = screenshot {
                let pixels: Vec<u8> = image
                    .pixels
                    .iter()
                    .flat_map(|pixel| pixel.to_array())
                    .collect();
                match image::save_buffer(
                    path,
                    &pixels,
                    image.size[0] as u32,
                    image.size[1] as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(error) => {
                        self.status = crate::localized_format!(
                            "Errore cattura: {error}",
                            "Capture error: {error}"
                        )
                    }
                }
                self.capture = None;
            } else {
                if !self.capture_requested && self.task.is_none() && ctx.cumulative_pass_nr() >= 5 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                    self.capture_requested = true;
                }
                ctx.request_repaint_after(Duration::from_millis(40));
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.printer_dialog.is_none()
            && !self.books.busy_dialog()
            && (self.dirty() || self.task.is_some())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.task.is_none() {
                self.confirm = Some(Action::Close);
            } else {
                self.status =
                    crate::i18n::text("Attendi il completamento dell’operazione prima di chiudere")
                        .into();
            }
        }
        if self.printer_dialog.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status =
                crate::i18n::text("Chiudi la finestra di selezione prima di uscire").into();
        }
        let before = self.doc.clone();
        let history_before = (self.undo.len(), self.redo.len());
        if self.task.is_none()
            && self.confirm.is_none()
            && self.printer_dialog.is_none()
            && !self.battery.busy()
            && !self.books.busy_dialog()
        {
            let save_as = ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::S)
            });
            if save_as {
                self.save(true, None);
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S)) {
                self.save(false, None);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::O)) {
                self.request(Action::Open);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::N)) {
                self.request(Action::New(self.doc.medium));
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::P)) {
                self.prepare_print();
            }
            if !ctx.wants_keyboard_input() {
                if ctx.input_mut(|i| {
                    i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::Z)
                }) {
                    self.redo();
                } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Z)) {
                    self.undo();
                }
            }
        }
        self.battery.tick(
            self.doc.printer_model == crate::printer_model::PrinterModel::Pnp,
            self.pnp_queue.clone(),
            self.task.is_none() && self.confirm.is_none(),
        );
        self.toolbar(ctx);
        self.properties(ctx);
        self.status_panel(ctx);
        let layout_before = self.doc.clone();
        self.resolve_layout();
        if self.doc != layout_before {
            ctx.request_repaint();
        }
        self.canvas(ctx);
        self.resolve_layout();
        if self.doc != before {
            ctx.request_repaint();
        }
        if self.doc != before && (self.undo.len(), self.redo.len()) == history_before {
            self.undo.push(before);
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        if self.books.busy_dialog() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status =
                crate::i18n::text("Salva o annulla la modifica del contatto prima di chiudere")
                    .into();
        }
        if let Some(action) = self.books.dialogs(
            ctx,
            self.task.is_none() && self.confirm.is_none() && self.printer_dialog.is_none(),
        ) {
            self.book_action(action);
        }
        if let Some(result) = self.printer_dialog.clone() {
            let mut close = false;
            egui::Window::new(crate::i18n::text("Stampanti DYMO installate"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(crate::i18n::text("Seleziona una coda presente sul PC. Non modifica i default CUPS."));
                    if self.task.is_some() {
                        ui.spinner();
                    } else {
                        match result {
                            Err(error) => {
                                ui.colored_label(Color32::RED, error);
                            }
                            Ok(printers) if printers.is_empty() => {
                                ui.label(crate::i18n::text("Nessuna stampante DYMO rilevata in CUPS."));
                            }
                            Ok(printers) => {
                                let mut model = "";
                                for printer in printers {
                                    if model != printer.model {
                                        model = printer.model;
                                        ui.separator();
                                        ui.strong(model);
                                    }
                                    let mechanism = match printer.medium {
                                        Some(Medium::Tape) => "Tape / D1",
                                        Some(Medium::Address) => "Address",
                                        None => crate::i18n::text("Supporto non implementato"),
                                    };
                                    if ui
                                        .add_enabled(
                                            self.printer_selectable(&printer),
                                            egui::Button::new(format!(
                                                "{} · {}",
                                                mechanism, printer.queue
                                            )),
                                        )
                                        .clicked()
                                    {
                                        let medium =
                                            printer.medium.expect("enabled supported model");
                                        let model = printer.printer_model.expect("supported model");
                                        match medium {
                                            Medium::Tape
                                                if model
                                                    == crate::printer_model::PrinterModel::Pnp =>
                                            {
                                                self.pnp_queue = Some(printer.queue)
                                            }
                                            Medium::Tape => self.tape_queue = Some(printer.queue),
                                            Medium::Address => {
                                                self.address_queue = Some(printer.queue)
                                            }
                                        }
                                        if medium != self.doc.medium
                                            || model != self.doc.printer_model
                                        {
                                            self.request(Action::NewPrinter(model, medium));
                                        }
                                        self.status =
                                            crate::i18n::text("Stampante selezionata per questa sessione").into();
                                        close = true;
                                    }
                                }
                            }
                        }
                    }
                    if self.doc.printer_model == crate::printer_model::PrinterModel::Pnp {
                        ui.label(crate::i18n::text("Batteria: lettura automatica ogni 30 s, sospesa durante le stampe."));
                        if let Some(Err(error))=&self.battery.result {ui.colored_label(Color32::from_rgb(160,70,0),error);}
                        if ui.button(crate::i18n::text("Aggiorna batteria")).clicked() {self.battery.refresh();}
                        if ui.button(crate::i18n::text("Abilita lettura batteria…")).clicked() {self.configure_printers(true);self.battery.refresh();}
                    }
                    ui.weak(crate::i18n::text("PnP: supporto sperimentale, taglio manuale. Nessuna stampa automatica durante la configurazione."));
                    if ui.add_enabled(self.task.is_none(), egui::Button::new(crate::i18n::text("Installa driver / configura code…"))).clicked() { self.configure_printers(false); }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(self.task.is_none(), egui::Button::new(crate::i18n::text("Aggiorna elenco")))
                            .clicked()
                        {
                            self.spawn(|| Ok(TaskResult::Printers(printing::installed_printers())));
                        }
                        if ui
                            .add_enabled(self.task.is_none(), egui::Button::new(crate::i18n::text("Chiudi")))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
            if close {
                self.printer_dialog = None;
            }
        }
        if let Some(action) = self.confirm {
            egui::Window::new(crate::i18n::text("Modifiche non salvate"))
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(crate::i18n::text(
                        "Vuoi salvare il progetto prima di continuare?",
                    ));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::text("Salva e continua")).clicked() {
                            self.confirm = None;
                            self.save(false, Some(action));
                        }
                        if ui.button(crate::i18n::text("Scarta modifiche")).clicked() {
                            self.confirm = None;
                            self.next = Some(action);
                        }
                        if ui.button(crate::i18n::text("Annulla")).clicked() {
                            self.confirm = None;
                        }
                    });
                });
        }
        if let Some(action) = self.next.take() {
            match action {
                Action::AddressBook => {
                    if self.doc.medium != Medium::Address {
                        self.new_document(crate::printer_model::PrinterModel::Duo, Medium::Address);
                    }
                    self.sidebar_book = true;
                }
                Action::New(medium) => {
                    let model = if medium == Medium::Tape {
                        self.doc.printer_model
                    } else {
                        crate::printer_model::PrinterModel::Duo
                    };
                    self.new_document(model, medium);
                }
                Action::NewPrinter(model, medium) => self.new_document(model, medium),
                Action::Open => self.spawn(|| {
                    let Some(path) = choose_path("open")? else {
                        return Ok(TaskResult::Cancelled);
                    };
                    Document::load(&path).map(|doc| TaskResult::Opened(doc, path))
                }),
                Action::Close => {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        if self.doc.printer_model == crate::printer_model::PrinterModel::Pnp {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if self.task.is_some() || self.battery.busy() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

/// Preserve explicit lines even when the editor viewport is narrower than text.
fn inline_text_job(text: &str, font: FontId) -> egui::text::LayoutJob {
    egui::text::LayoutJob::simple(
        text.into(),
        font,
        Color32::from_rgb(32, 45, 50),
        f32::INFINITY,
    )
}

fn inline_font(ctx: &egui::Context, object: &crate::document::TextObject, size: f32) -> FontId {
    use ab_glyph::Font;
    let name = format!(
        "inline-{:?}-{}-{}",
        object.font_family, object.bold, object.italic
    );
    let exists = ctx.fonts(|f| f.definitions().font_data.contains_key(&name));
    if !exists && let Ok(font) = crate::text_layout::object_font(object) {
        let mut data = egui::FontData::from_owned(font.font_data().to_vec());
        if object.font_family.is_some() || object.italic {
            data.index = crate::system_fonts::face_index(
                object.font_family.as_deref().unwrap_or("DejaVu Sans"),
                object.bold,
                object.italic,
            )
            .unwrap_or(0);
        }
        let mut definitions = ctx.fonts(|f| f.definitions().clone());
        definitions
            .font_data
            .insert(name.clone(), std::sync::Arc::new(data));
        definitions.families.insert(
            egui::FontFamily::Name(name.clone().into()),
            vec![name.clone()],
        );
        ctx.set_fonts(definitions);
        ctx.request_repaint();
    }
    if exists {
        FontId::new(size, egui::FontFamily::Name(name.into()))
    } else {
        FontId::proportional(size)
    }
}

fn formatting_controls(ui: &mut egui::Ui, object: &mut crate::document::TextObject) {
    static FAMILIES: std::sync::OnceLock<Result<Vec<String>, String>> = std::sync::OnceLock::new();
    let families = FAMILIES.get_or_init(crate::system_fonts::families);
    ui.horizontal_wrapped(|ui| {
        ui.label(crate::i18n::text("Carattere"));
        egui::ComboBox::from_id_salt("system-font-family")
            .width(200.)
            .selected_text(
                object
                    .font_family
                    .as_deref()
                    .unwrap_or(crate::i18n::text("DejaVu Sans (incluso)")),
            )
            .show_ui(ui, |ui| {
                let id = ui.id().with("font-search");
                let mut filter = ui.data_mut(|d| d.get_temp::<String>(id).unwrap_or_default());
                ui.add(
                    egui::TextEdit::singleline(&mut filter)
                        .hint_text(crate::i18n::text("Cerca un font…")),
                );
                ui.data_mut(|d| d.insert_temp(id, filter.clone()));
                ui.selectable_value(
                    &mut object.font_family,
                    None,
                    crate::i18n::text("DejaVu Sans (incluso)"),
                );
                match families {
                    Ok(names) => {
                        let filter = filter.to_lowercase();
                        egui::ScrollArea::vertical()
                            .max_height(240.)
                            .show(ui, |ui| {
                                for name in
                                    names.iter().filter(|n| n.to_lowercase().contains(&filter))
                                {
                                    ui.selectable_value(
                                        &mut object.font_family,
                                        Some(name.clone()),
                                        name,
                                    );
                                }
                            });
                    }
                    Err(error) => {
                        ui.colored_label(Color32::DARK_RED, error);
                    }
                }
            });
        ui.add(
            egui::DragValue::new(&mut object.font_size_pt)
                .range(4.0..=144.0)
                .suffix(" pt"),
        );
        ui.toggle_value(
            &mut object.bold,
            egui::RichText::new(if crate::i18n::is_english() { "B" } else { "G" }).strong(),
        )
        .on_hover_text(crate::i18n::text("Grassetto"));
        ui.toggle_value(
            &mut object.italic,
            egui::RichText::new(if crate::i18n::is_english() { "I" } else { "C" }).italics(),
        )
        .on_hover_text(crate::i18n::text("Corsivo (richiede font di sistema)"));
        ui.separator();
        ui.selectable_value(
            &mut object.alignment,
            Alignment::Left,
            crate::i18n::text("Sinistra"),
        );
        ui.selectable_value(
            &mut object.alignment,
            Alignment::Center,
            crate::i18n::text("Centro"),
        );
        ui.selectable_value(
            &mut object.alignment,
            Alignment::Right,
            crate::i18n::text("Destra"),
        );
    });
    if !object.address_field {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::text("Disposizione testo:"));
            ui.selectable_value(
                &mut object.text_flow,
                crate::document::TextFlow::Normal,
                crate::i18n::text("Normale"),
            );
            ui.selectable_value(
            &mut object.text_flow,
            crate::document::TextFlow::Stacked,
            crate::i18n::text("Lettere impilate"),
        )
        .on_hover_text(
            crate::i18n::text("Per una colonna lungo il nastro seleziona Etichetta verticale nella scheda Etichette."),
        );
        });
    }
    if let Err(error) = crate::text_layout::object_font(object) {
        ui.colored_label(Color32::DARK_RED, error);
    }
}

fn with_extension(mut path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    path
}

fn choose_path(action: &str) -> Result<Option<PathBuf>, String> {
    let save = action != "open" && action != "image" && action != "csv-open";
    let title = if action == "csv-open" {
        crate::i18n::text("Importa contatti CSV UTF-8")
    } else if action == "csv-save" {
        crate::i18n::text("Esporta rubrica CSV")
    } else if action == "image" {
        crate::i18n::text("Inserisci immagine PNG o JPEG")
    } else if action == "svg" {
        crate::i18n::text("Esporta anteprima SVG")
    } else if save {
        crate::i18n::text("Salva progetto OpenDymo")
    } else {
        crate::i18n::text("Apri progetto OpenDymo")
    };
    let filter = if action.starts_with("csv-") {
        crate::i18n::text("*.csv|Rubrica CSV UTF-8")
    } else if action == "image" {
        crate::i18n::text("*.png *.jpg *.jpeg|Immagini PNG e JPEG")
    } else if action == "svg" {
        crate::i18n::text("*.svg|Immagine SVG")
    } else {
        crate::i18n::text("*.opendymo|Progetto OpenDymo")
    };
    let initial = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(if save {
            if action == "csv-save" {
                "rubrica.csv"
            } else if action == "svg" {
                "etichetta.svg"
            } else {
                "etichetta.opendymo"
            }
        } else {
            ""
        });
    let result = Command::new("kdialog")
        .arg(if save {
            "--getsavefilename"
        } else {
            "--getopenfilename"
        })
        .arg(&initial)
        .arg(filter)
        .args(["--title", title])
        .output();
    let output = match result {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut cmd = Command::new("zenity");
            cmd.arg("--file-selection")
                .arg(format!("--title={title}"))
                .arg(format!("--filename={}", initial.display()));
            if save {
                cmd.args(["--save", "--confirm-overwrite"]);
            }
            cmd.output().map_err(|_| {
                crate::i18n::text("Serve kdialog oppure zenity per scegliere i file").to_string()
            })?
        }
        Err(error) => return Err(error.to_string()),
    };
    if !output.status.success() {
        return Ok(None);
    }
    let path = String::from_utf8(output.stdout)
        .map_err(|_| crate::i18n::text("Percorso non UTF-8").to_string())?;
    let path = path.trim_end_matches(['\r', '\n']);
    if path.is_empty() {
        Ok(None)
    } else {
        Ok(Some(PathBuf::from(path)))
    }
}
