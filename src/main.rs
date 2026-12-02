mod address_book;
mod battery;
mod book_ui;
mod document;
mod editor;
mod graphics;
mod i18n;
mod label_profiles;
mod preferences;
mod printer_indicator;
mod printer_model;
mod printing;
mod system_fonts;
mod text_layout;
mod translations;
mod ui_style;

fn main() -> eframe::Result {
    if let Ok((language, _)) = i18n::directory().and_then(|p| i18n::load(&p)) {
        i18n::set(language);
    }
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--battery-status") {
        match battery::query(args.get(2).map(String::as_str)) {
            Ok(reading) => crate::localized_println!(
                "Batteria PnP: {}% (riportato dalla stampante)",
                "PnP battery: {}% (reported by the printer)",
                reading.percent
            ),
            Err(error) => {
                crate::localized_eprintln!(
                    "Batteria non disponibile: {error}",
                    "Battery unavailable: {error}"
                );
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    if args.iter().any(|a| a == "--version") {
        println!("OpenDymo {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args.get(1).is_some_and(|a| {
        matches!(
            a.as_str(),
            "--render-print" | "--prepare-print" | "--print" | "--print-status"
        )
    }) {
        let result = (|| -> Result<(), String> {
            let command = &args[1];
            if command == "--print-status" {
                let job = args
                    .get(2)
                    .ok_or(crate::i18n::text("Specificare l'identificativo CUPS"))?;
                println!("{}", printing::status(job)?);
                return Ok(());
            }
            let path = args
                .get(2)
                .ok_or(crate::i18n::text("Specificare un progetto .opendymo"))?;
            let doc = document::Document::load(std::path::Path::new(path))?;
            if command == "--render-print" {
                let output = args
                    .get(3)
                    .ok_or(crate::i18n::text("Specificare la cartella di output"))?;
                printing::write_diagnostic(&doc, std::path::Path::new(output))?;
                crate::localized_println!(
                    "Raster offline scritto in {output}; nessuna stampa inviata",
                    "Offline raster written to {output}; no print sent"
                );
            } else {
                let prepared = printing::prepare(&doc)?;
                for warning in &prepared.warnings {
                    crate::localized_eprintln!("Attenzione: {warning}", "Warning: {warning}");
                }
                crate::localized_println!(
                    "Coda: {} · {} dpi · log: {}",
                    "Queue: {} · {} dpi · log: {}",
                    prepared.plan.queue,
                    prepared.plan.dpi,
                    prepared.directory.display()
                );
                if command == "--print" {
                    if !args.iter().any(|a| a == "--confirm-print") {
                        return Err(crate::i18n::text("Stampa non inviata: aggiungere --confirm-print per autorizzare questa etichetta").into());
                    }
                    let submitted = printing::submit(prepared)?;
                    crate::localized_println!(
                        "Lavoro CUPS: {} · log: {}",
                        "CUPS job: {} · log: {}",
                        submitted.job,
                        submitted.directory.display()
                    );
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            crate::localized_eprintln!("Errore: {error}", "Error: {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let path = args
        .get(1)
        .filter(|a| !a.starts_with('-'))
        .map(std::path::PathBuf::from);
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(format!(
                "OpenDymo {} · {}",
                env!("CARGO_PKG_VERSION"),
                if i18n::is_english() {
                    "Label editor"
                } else {
                    "Editor etichette"
                }
            ))
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([880.0, 600.0])
            .with_app_id("it.opendymo.OpenDymo"),
        ..Default::default()
    };
    eframe::run_native(
        "OpenDymo",
        options,
        Box::new(move |cc| Ok(Box::new(editor::Editor::new(cc, path)))),
    )
}
