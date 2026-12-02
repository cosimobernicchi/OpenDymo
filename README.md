# OpenDymo

**[⬇ OpenDymo 1.0.0-beta.1 — Linux x86_64](https://github.com/cosimobernicchi/OpenDymo/releases/download/v1.0.0-beta.1/opendymo-1.0.0-beta.1-linux-x86_64.tar.gz)** · [Installazione / Installation](INSTALLAZIONE.md) · [SHA-256](https://github.com/cosimobernicchi/OpenDymo/releases/download/v1.0.0-beta.1/opendymo-1.0.0-beta.1-linux-x86_64.tar.gz.sha256) · [Release notes / Note di rilascio](https://github.com/cosimobernicchi/OpenDymo/releases/tag/v1.0.0-beta.1)

[Italiano](#italiano) · [English](#english) · [Installazione / Installation](INSTALLAZIONE.md) · [GPL-3.0](LICENSE)

## Italiano

OpenDymo è un editor di etichette per Linux, scritto in Rust, con interfaccia in italiano e inglese e stampa tramite CUPS. Permette di creare etichette con testo, immagini, QR e codici a barre, salvare progetti e usare una rubrica locale. La rubrica usa il formato degli indirizzi italiani e la stampa da rubrica è limitata alle etichette Address.

**Progetto indipendente:** OpenDymo non è affiliato, associato, autorizzato, approvato o sponsorizzato da DYMO o dai suoi titolari. DYMO e i nomi dei prodotti appartengono ai rispettivi proprietari e sono usati per indicare la compatibilità.

### Stampanti provate

- **DYMO LabelWriter 450 Duo:** stampa Address e nastri D1 confermata dal proprietario; prove effettuate con nastro da 12 e 24 mm, etichetta 99012 e un formato Address standard non specificato.
- **DYMO LabelManager PnP:** stampa confermata dal proprietario dopo la sostituzione della batteria. Il taglio è manuale; la larghezza del nastro della prova non è stata indicata.

Non tutti i formati sono stati provati fisicamente. La stampa verticale e la lettura dei codici con uno scanner non sono ancora state confermate fisicamente. Altri modelli non sono dichiarati supportati.

L'app richiede CUPS, il driver adatto e una coda configurata. I driver non sono inclusi: l'installer può proporre l'installazione dai repository configurati del sistema; vedere [Installazione](INSTALLAZIONE.md). L'interfaccia si può cambiare da **Visualizza → Lingua / Language**.

## English

OpenDymo is a Linux label editor written in Rust, with an Italian and English interface and CUPS printing. It supports text, images, QR codes and barcodes, saved projects and a local address book. Address-book formatting is Italian and address-book printing is limited to Address labels.

**Independent project:** OpenDymo is not affiliated with, associated with, authorized, endorsed or sponsored by DYMO or its owners. DYMO and product names belong to their respective owners and are used solely to indicate compatibility.

### Tested printers

- **DYMO LabelWriter 450 Duo:** Address and D1 tape printing confirmed by the owner; tests used 12 and 24 mm tape, 99012 labels and an unspecified standard Address stock.
- **DYMO LabelManager PnP:** printing confirmed by the owner after battery replacement. Cutting is manual; the tape width used in that test was not specified.

Not all media have been physically tested. Vertical printing and barcode readability with a scanner have not yet been physically confirmed. Other models are not claimed to be supported.

The app requires CUPS, a suitable driver and a configured queue. Drivers are not bundled: the installer can offer to install them from configured system repositories; see [Installation](INSTALLAZIONE.md). Change the interface language under **View → Lingua / Language**.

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
