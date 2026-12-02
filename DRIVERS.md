# Driver / Drivers

## Italiano

OpenDymo usa CUPS e non include driver DYMO. Se mancano, l'installer può proporre l'installazione da repository configurati: `dymo-cups-drivers` su Arch/CachyOS (eventualmente AUR con `paru` o `yay` già installati) e `printer-driver-dymo` su Debian/Ubuntu. CUPS e le sue utility sono anch'essi necessari. I pacchetti e le versioni dipendono dalla distribuzione. AUR è gestito dagli utenti e non è un repository ufficiale DYMO. Non vengono installati helper AUR automaticamente.

Con `./install.sh --driver-info` si controllano componenti e fonti; `--skip-drivers` installa solo l'app. Il percorso esplicito `--configure-printers` propone la configurazione delle code. Nessun driver già funzionante viene rimosso; il disinstallatore non rimuove driver o code. Il rilevamento dei componenti non dimostra che la stampa funzioni.

Per licenza e sorgenti dei driver consultare il pacchetto esatto della propria distribuzione. Le fonti documentate includono [AUR](https://aur.archlinux.org/packages/dymo-cups-drivers), [Debian](https://packages.debian.org/trixie/printer-driver-dymo) e il [repository del fork indicato dal PKGBUILD osservato](https://github.com/jkl1337/dymo-cups-drivers).

## English

OpenDymo uses CUPS and does not bundle DYMO drivers. If missing, the installer can offer to install them from configured repositories: `dymo-cups-drivers` on Arch/CachyOS (possibly AUR with an existing `paru` or `yay`) and `printer-driver-dymo` on Debian/Ubuntu. CUPS and its utilities are also required. Availability and versions depend on the distribution. AUR is community maintained and is not an official DYMO repository. No AUR helper is installed automatically.

Use `./install.sh --driver-info` to inspect components and sources; `--skip-drivers` installs only the app. The explicit `--configure-printers` option offers queue setup. Existing working drivers are not removed; uninstalling the app does not remove drivers or queues. Detection does not prove that printing works.

For driver license and source, consult the exact distribution package. Documented sources include [AUR](https://aur.archlinux.org/packages/dymo-cups-drivers), [Debian](https://packages.debian.org/trixie/printer-driver-dymo), and the [fork referenced by the observed PKGBUILD](https://github.com/jkl1337/dymo-cups-drivers).
