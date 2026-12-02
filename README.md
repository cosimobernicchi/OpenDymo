# OpenDymo

**[⬇ OpenDymo 1.0.0-beta.1 — Linux x86_64](https://github.com/cosimobernicchi/OpenDymo/releases/download/v1.0.0-beta.1/opendymo-1.0.0-beta.1-linux-x86_64.tar.gz)** · [Installazione / Installation](INSTALLAZIONE.md) · [SHA-256](https://github.com/cosimobernicchi/OpenDymo/releases/download/v1.0.0-beta.1/opendymo-1.0.0-beta.1-linux-x86_64.tar.gz.sha256) · [Release notes / Note di rilascio](https://github.com/cosimobernicchi/OpenDymo/releases/tag/v1.0.0-beta.1)

[Italiano](#italiano) · [English](#english) · [Installazione / Installation](INSTALLAZIONE.md) · [GPL-3.0](LICENSE)

## Italiano

OpenDymo è un editor di etichette per Linux, scritto in Rust, con interfaccia in italiano e inglese e stampa tramite CUPS. Permette di creare etichette con testo, immagini, QR e codici a barre, salvare progetti e usare una rubrica locale. La rubrica usa il formato degli indirizzi italiani e la stampa da rubrica è limitata alle etichette Address.

**Progetto indipendente:** OpenDymo non è affiliato, associato, autorizzato, approvato o sponsorizzato da DYMO o dai suoi titolari. DYMO e i nomi dei prodotti appartengono ai rispettivi proprietari e sono usati per indicare la compatibilità.

### Cosa puoi fare

- Creare etichette Address e nastri D1, scegliere formato, dimensioni e orientamento e adattare automaticamente la lunghezza del nastro.
- Comporre etichette con testo modificabile direttamente sul foglio, font, immagini PNG/JPEG, codici QR e barcode Code128, Code39, EAN-13 ed EAN-8.
- Salvare e riaprire progetti `.opendymo`, organizzare gli oggetti su più livelli e controllare l'anteprima prima della stampa.
- Gestire una rubrica locale italiana, importare o esportare contatti CSV e stampare più indirizzi su etichette Address.
- Stampare più copie tramite CUPS; sulle 450 Duo Tape è previsto il taglio tra le copie, mentre sulla PnP il taglio è manuale. L'app può mostrare la carica comunicata dalla PnP quando l'accesso è abilitato.

### Stampanti provate

- **DYMO LabelWriter 450 Duo:** stampa Address e nastri D1 confermata dal proprietario; prove effettuate con nastro da 12 e 24 mm, etichetta 99012 e un formato Address standard non specificato.
- **DYMO LabelManager PnP:** stampa confermata dal proprietario dopo la sostituzione della batteria. Il taglio è manuale; la larghezza del nastro della prova non è stata indicata.

Non tutti i formati sono stati provati fisicamente. La stampa verticale e la lettura dei codici con uno scanner non sono ancora state confermate fisicamente. Altri modelli non sono dichiarati supportati.

L'app richiede CUPS, il driver adatto e una coda configurata. I driver non sono inclusi: l'installer può proporre l'installazione dai repository configurati del sistema; vedere [Installazione](INSTALLAZIONE.md). L'interfaccia si può cambiare da **Visualizza → Lingua / Language**.

### Collaborare e supportare altre stampanti

Lo sviluppo del supporto per altre stampanti è momentaneamente fermo perché il progetto dispone soltanto della 450 Duo e della LabelManager PnP. Il lavoro prosegue nell'affinamento delle funzionalità e del supporto attuali. Ogni altro modello richiede sviluppo e verifiche dedicate: la presenza di un driver CUPS non ne garantisce la compatibilità con OpenDymo.

In prospettiva, altre stampanti DYMO che utilizzano etichette Address e dispongono di un driver CUPS potrebbero essere candidate al supporto. È un'ipotesi da verificare caso per caso: la versione attuale non seleziona questi modelli e possono essere necessari adattamenti a formato, risoluzione e margini di stampa.

Chiunque può partire dai sorgenti, secondo la licenza GPLv3, per integrare il supporto ad altre stampanti. Sono benvenuti contributi al codice, traduzioni, segnalazioni e prove su altre configurazioni. Sono gradite anche proposte di stampanti in prestito o in dono, per sviluppare e verificare il supporto ad altri modelli. Per parlarne, [apri una issue su GitHub](https://github.com/cosimobernicchi/OpenDymo/issues) indicando il modello e come vorresti contribuire.

## English

OpenDymo is a Linux label editor written in Rust, with an Italian and English interface and CUPS printing. It supports text, images, QR codes and barcodes, saved projects and a local address book. Address-book formatting is Italian and address-book printing is limited to Address labels.

**Independent project:** OpenDymo is not affiliated with, associated with, authorized, endorsed or sponsored by DYMO or its owners. DYMO and product names belong to their respective owners and are used solely to indicate compatibility.

### Features

- Create Address labels and D1 tapes, select media size and orientation, and automatically adjust tape length.
- Compose labels with on-canvas text editing, fonts, PNG/JPEG images, QR codes and Code128, Code39, EAN-13 and EAN-8 barcodes.
- Save and reopen `.opendymo` projects, arrange objects in layers and review the preview before printing.
- Manage a local Italian address book, import or export CSV contacts, and print multiple addresses on Address labels.
- Print multiple copies through CUPS; the 450 Duo Tape can cut between copies, while the PnP is manually cut. The app can show the charge reported by the PnP when access is enabled.

### Tested printers

- **DYMO LabelWriter 450 Duo:** Address and D1 tape printing confirmed by the owner; tests used 12 and 24 mm tape, 99012 labels and an unspecified standard Address stock.
- **DYMO LabelManager PnP:** printing confirmed by the owner after battery replacement. Cutting is manual; the tape width used in that test was not specified.

Not all media have been physically tested. Vertical printing and barcode readability with a scanner have not yet been physically confirmed. Other models are not claimed to be supported.

The app requires CUPS, a suitable driver and a configured queue. Drivers are not bundled: the installer can offer to install them from configured system repositories; see [Installation](INSTALLAZIONE.md). Change the interface language under **View → Lingua / Language**.

### Contributing and support for other printers

Development of support for additional printers is currently on hold because the project only has access to a 450 Duo and a LabelManager PnP. Work continues on refining the existing features and supported models. Every other model needs dedicated implementation and testing: having a CUPS driver does not guarantee compatibility with OpenDymo.

In the future, other DYMO printers using Address labels and having a CUPS driver could be candidates for support. This is a hypothesis to be checked model by model: the current version does not select these models, and media size, resolution and print margins may require adaptations.

Anyone is free to build on the source code under the GPLv3 license to add support for other printers. Code contributions, translations, reports and testing on other configurations are welcome. Offers to lend or donate printers are also welcome to help develop and test support for other models. To discuss a contribution, [open a GitHub issue](https://github.com/cosimobernicchi/OpenDymo/issues) with the model and how you would like to help.

## Schermate / Screenshots

Anteprime generate offline dalla versione privata 1.1.0-beta.13, con dati dimostrativi; alcuni dettagli differiscono dalla beta pubblica attuale. / Offline-rendered previews from private version 1.1.0-beta.13, using sample data; some details differ from the current public beta.

**Editor etichette Address / Address label editor**

![Editor Address / Address editor](docs/screenshots/address.png)

**Editor nastro D1 / D1 tape editor**

![Editor nastro D1 / D1 tape editor](docs/screenshots/tape.png)

**Rubrica italiana / Italian address book**

![Rubrica con dati dimostrativi / Address book with sample data](docs/screenshots/address-book.png)

## License / Licenza

OpenDymo: GPL-3.0-only. Third-party components retain their own licenses and notices; see [THIRD_PARTY.md](THIRD_PARTY.md).
