# Installazione / Installation

## Italiano

Il pacchetto è per Linux x86_64, compilato su CachyOS/Arch; non è garantita la compatibilità con tutte le distribuzioni o versioni di glibc. Servono una sessione grafica Wayland o X11 e librerie grafiche compatibili; per i selettori file serve `kdialog` oppure `zenity`. Per stampare servono CUPS, il driver DYMO appropriato e una coda configurata.

Scaricare il pacchetto e il checksum nella stessa cartella, quindi:

```bash
sha256sum -c opendymo-1.0.0-beta.2-linux-x86_64.tar.gz.sha256
tar -xzf opendymo-1.0.0-beta.2-linux-x86_64.tar.gz
cd opendymo-1.0.0-beta.2-linux-x86_64
./install.sh
```

Non eseguire l'installer come root. Scegliere italiano o inglese; la scelta sarà confermata al primo avvio. Per l'installazione non interattiva usare `./install.sh --language=it` o `--language=en`. Avviare OpenDymo dal menu applicazioni o con `~/.local/bin/opendymo`.

L'installer rileva i driver e, se mancanti, può proporre l'installazione tramite i gestori pacchetti configurati (pacman/AUR oppure APT), con le loro conferme. `--skip-drivers` installa solo l'app. Le code possono essere configurate separatamente oppure con l'opzione esplicita `--configure-printers`; il servizio CUPS deve essere operativo. Driver e code preesistenti non vengono rimossi dal disinstallatore.

Per compilare i sorgenti: Rust 1.88 o successivo e `cargo build --release --locked`. Le dipendenze devono essere disponibili nella cache o scaricabili dai registri configurati.

## English

The package targets Linux x86_64 and is built on CachyOS/Arch; compatibility with every distribution or glibc version is not guaranteed. A Wayland or X11 graphical session and compatible graphics libraries are required; file dialogs need `kdialog` or `zenity`. Printing also requires CUPS, the appropriate DYMO driver and a configured queue.

Download the package and checksum into the same directory and run the commands above. Do not run the installer as root. Choose Italian or English; confirm the choice on first launch. For non-interactive installation use `./install.sh --language=en` or `--language=it`. Start OpenDymo from the applications menu or with `~/.local/bin/opendymo`.

The installer detects drivers and can offer to install missing components using configured package managers (pacman/AUR or APT), with their normal confirmations. `--skip-drivers` installs only the app. Configure queues separately or explicitly use `--configure-printers`; CUPS must be running. The uninstaller does not remove existing drivers or queues.

To build from source: Rust 1.88 or later and `cargo build --release --locked`. Dependencies must be cached or available from the configured registries.
