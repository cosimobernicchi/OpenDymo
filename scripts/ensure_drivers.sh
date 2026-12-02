#!/usr/bin/env bash
# Driver discovery and package-manager installation; never edits queues/defaults.
# OPENDYMO_DRIVER_ROOT is a read-only discovery prefix used by isolated tests.
source "${BASH_SOURCE[0]%/*}/language.sh"
dymo_driver_sources() {
    printf '%s\n' \
        "$(dymo_text 'Ambito OpenDymo: LabelWriter 450 Duo Address/Tape e LabelManager PnP (taglio manuale).' 'OpenDymo scope: LabelWriter 450 Duo Address/Tape and LabelManager PnP (manual cutter).')" \
        "$(dymo_text 'Arch/CachyOS: dymo-cups-drivers dai repository configurati o AUR:' 'Arch/CachyOS: dymo-cups-drivers from configured repositories or AUR:')" \
        '  https://aur.archlinux.org/packages/dymo-cups-drivers' \
        "$(dymo_text 'Sorgente indicata dal PKGBUILD locale 1.4.0.5-5 (non mirror ufficiale DYMO):' 'Source listed by the local PKGBUILD 1.4.0.5-5 (not an official DYMO mirror):')" \
        '  https://github.com/jkl1337/dymo-cups-drivers' \
        "$(dymo_text 'Debian/Ubuntu: printer-driver-dymo dai repository APT configurati:' 'Debian/Ubuntu: printer-driver-dymo from configured APT repositories:')" \
        '  https://packages.debian.org/trixie/printer-driver-dymo' \
        '  https://salsa.debian.org/printing-team/dymo-cups-drivers' \
        "$(dymo_text 'Riferimento sorgenti storico, mirror non ufficiale:' 'Historical source reference, unofficial mirror:')" \
        '  https://github.com/matthiasbock/dymo-cups-drivers' \
        "$(dymo_text 'Nessun driver scaricato direttamente da questi link; installazione tramite gestore pacchetti.' 'Drivers are not downloaded directly from these links; installation uses the package manager.')"
}
dymo_filter_present() {
    local root=${OPENDYMO_DRIVER_ROOT:-} name=$1 dir
    for dir in "$root/usr/lib/cups/filter" "$root/usr/libexec/cups/filter" "$root/usr/lib64/cups/filter"; do
        [[ -x "$dir/$name" ]] && return 0
    done
    return 1
}
dymo_models_present() {
    local root=${OPENDYMO_DRIVER_ROOT:-} label=0 tape=0 pnp=0 dir listing
    for dir in "$root/usr/share/cups/model" "$root/usr/share/cups/model/dymo" "$root/usr/share/ppd/dymo" "$root/usr/share/ppd/dymo-cups-drivers"; do
        [[ -f "$dir/lw450dl.ppd" || -f "$dir/lw450dl.ppd.gz" ]] && label=1
        [[ -f "$dir/lw450dt.ppd" || -f "$dir/lw450dt.ppd.gz" ]] && tape=1
        [[ -f "$dir/lmpnp.ppd" || -f "$dir/lmpnp.ppd.gz" ]] && pnp=1
    done
    if [[ ${OPENDYMO_DRIVER_MODEL:-duo} == pnp && $pnp == 1 ]]; then return 0; fi
    if [[ ${OPENDYMO_DRIVER_MODEL:-duo} == duo && $label == 1 && $tape == 1 ]]; then return 0; fi
    for dir in "$root/usr/lib/cups/driver" "$root/usr/libexec/cups/driver" "$root/usr/lib64/cups/driver"; do
        if [[ -x "$dir/dymo" ]] && command -v timeout >/dev/null; then
            if listing=$(timeout 10 "$dir/dymo" list 2>/dev/null); then
                [[ $listing == *lw450dl.ppd* ]] && label=1
                [[ $listing == *lw450dt.ppd* ]] && tape=1
                [[ $listing == *lmpnp.ppd* ]] && pnp=1
            fi
        fi
    done
    case ${OPENDYMO_DRIVER_MODEL:-duo} in
        pnp) [[ $pnp == 1 ]];;
        duo) [[ $label == 1 && $tape == 1 ]];;
        *) printf "$(dymo_text 'Modello driver non supportato.\n' 'Unsupported driver model.\n')" >&2; return 1;;
    esac
}
dymo_drivers_present() {
    dymo_filter_present raster2dymolm && { [[ ${OPENDYMO_DRIVER_MODEL:-duo} == pnp ]] || dymo_filter_present raster2dymolw; } && dymo_models_present &&
        command -v lp >/dev/null && command -v lpstat >/dev/null && command -v lpoptions >/dev/null && command -v lpinfo >/dev/null && command -v lpadmin >/dev/null
}
dymo_driver_report() {
    local item missing=0
    dymo_driver_sources
    for item in lp lpstat lpoptions lpinfo lpadmin; do
        if command -v "$item" >/dev/null; then printf 'OK: %s\n' "$item";
        else printf "$(dymo_text 'MANCANTE: %s (CUPS client)\n' 'MISSING: %s (CUPS client)\n')" "$item"; missing=1; fi
    done
    local filters=(raster2dymolm)
    [[ ${OPENDYMO_DRIVER_MODEL:-duo} == pnp ]] || filters+=(raster2dymolw)
    for item in "${filters[@]}"; do
        if dymo_filter_present "$item"; then printf 'OK: %s\n' "$item";
        else printf "$(dymo_text 'MANCANTE: %s (filtro DYMO)\n' 'MISSING: %s (DYMO filter)\n')" "$item"; missing=1; fi
    done
    if dymo_models_present; then printf "$(dymo_text 'OK: modelli %s\n' 'OK: %s models\n')" "${OPENDYMO_DRIVER_MODEL:-duo}";
    else printf "$(dymo_text 'MANCANTI: modelli DYMO richiesti (PPD o generatore CUPS; richiede timeout per la verifica)\n' 'MISSING: required DYMO models (PPD or CUPS generator; verification needs timeout)\n')"; missing=1; fi
    return "$missing"
}
ensure_dymo_drivers() {
    local mode=${1:-auto} answer
    if [[ $mode == skip || -n ${OPENDYMO_PREFIX:-} ]]; then
        printf "$(dymo_text 'Verifica driver saltata (installazione app isolata o --skip-drivers).\n' 'Driver check skipped (isolated installation or --skip-drivers).\n')"
        return 0
    fi
    if dymo_drivers_present; then
        printf "$(dymo_text 'CUPS e driver DYMO Label/Tape già presenti: nessuna modifica ai driver.\n' 'CUPS and DYMO Label/Tape drivers already installed: drivers unchanged.\n')"
        return 0
    fi
    dymo_driver_report || true
    printf "$(dymo_text 'Mancano CUPS o componenti driver DYMO Label/Tape.\n' 'CUPS or DYMO Label/Tape driver components are missing.\n')"
    if [[ $mode != install ]]; then
        if [[ ! -t 0 ]]; then
            printf "$(dymo_text 'Esegui ./install.sh --install-drivers da un terminale, oppure --skip-drivers per la sola app.\n' 'Run ./install.sh --install-drivers in a terminal, or --skip-drivers for the app only.\n')" >&2
            return 1
        fi
        read -r -p "$(dymo_text 'Installare i componenti mancanti tramite il gestore pacchetti? [S/n] ' 'Install missing components using the package manager? [Y/n] ')" answer
        case "$answer" in n|N|no|NO) printf "$(dymo_text 'Installazione interrotta; usa --skip-drivers per la sola app.\n' 'Installation interrupted; use --skip-drivers for the app only.\n')" >&2; return 1;; esac
    fi
    if command -v pacman >/dev/null; then
        if pacman -Si dymo-cups-drivers >/dev/null 2>&1; then
            printf "$(dymo_text 'Fonte scelta: repository pacman configurati (vedi pacman -Si dymo-cups-drivers).\n' 'Selected source: configured pacman repositories (see pacman -Si dymo-cups-drivers).\n')"
            sudo pacman -S --needed cups dymo-cups-drivers || return 1
        elif command -v paru >/dev/null; then
            printf "$(dymo_text 'Fonte scelta: AUR, https://aur.archlinux.org/packages/dymo-cups-drivers (revisione PKGBUILD tramite paru).\n' 'Selected source: AUR, https://aur.archlinux.org/packages/dymo-cups-drivers (PKGBUILD review through paru).\n')"
            paru -S --needed cups dymo-cups-drivers || return 1
        elif command -v yay >/dev/null; then
            printf "$(dymo_text 'Fonte scelta: AUR, https://aur.archlinux.org/packages/dymo-cups-drivers (revisione PKGBUILD tramite yay).\n' 'Selected source: AUR, https://aur.archlinux.org/packages/dymo-cups-drivers (PKGBUILD review through yay).\n')"
            yay -S --needed cups dymo-cups-drivers || return 1
        else
            printf "$(dymo_text 'Il driver dymo-cups-drivers richiede AUR su questo sistema. Serve paru o yay già configurato; non vengono scaricati script esterni.\n' 'dymo-cups-drivers requires AUR on this system. Configure paru or yay first; no external scripts are downloaded.\n')" >&2
            return 1
        fi
    elif command -v apt-get >/dev/null; then
        printf "$(dymo_text 'Fonte scelta: repository APT configurati; pacchetto printer-driver-dymo.\n' 'Selected source: configured APT repositories; printer-driver-dymo package.\n')"
        sudo apt-get install cups cups-client printer-driver-dymo || return 1
    else
        printf "$(dymo_text 'Gestore pacchetti non supportato: installa CUPS e i driver DYMO della distribuzione, poi riprova.\n' 'Unsupported package manager: install CUPS and the distribution DYMO drivers, then retry.\n')" >&2
        return 1
    fi
    if ! dymo_drivers_present; then
        printf "$(dymo_text 'Componenti DYMO ancora mancanti dopo il comando: nessun successo dichiarato. Controlla i pacchetti/percorsi.\n' 'DYMO components still missing after the command. Check packages and paths; installation not confirmed.\n')" >&2
        return 1
    fi
    printf "$(dymo_text 'CUPS e driver DYMO Label/Tape rilevati correttamente.\n' 'CUPS and DYMO Label/Tape drivers detected successfully.\n')"
}
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    set -euo pipefail
    case ${1:---check} in
        --check) dymo_drivers_present;;
        --info) dymo_driver_report;;
        --install) ensure_dymo_drivers install;;
        *) printf 'Uso: ensure-drivers.sh --check|--info|--install\n' >&2; exit 2;;
    esac
fi
