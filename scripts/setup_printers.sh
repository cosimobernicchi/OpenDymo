#!/usr/bin/env bash
# Explicit local queue setup. No printing, mode switching or driver detachment.
set -euo pipefail
export LC_ALL=C
setup_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
if [[ -f "$setup_dir/ensure-drivers.sh" ]]; then source "$setup_dir/ensure-drivers.sh"; else source "$setup_dir/ensure_drivers.sh"; fi

# Test/list operations can be run without entering the interactive setup.
dymo_detect_devices() {
    local line uri lower model ppd base title
    while IFS= read -r line; do
        [[ $line == 'direct usb://'* ]] || continue
        uri=${line#direct }
        lower=${uri,,}; lower=${lower//%20/ }
        [[ $lower == usb://dymo/* ]] || continue
        model= ppd= base= title=
        if [[ $lower == *'labelwriter 450 duo tape'* ]]; then
            model=duo; ppd=lw450dt; base=OpenDymo_450_Duo_Tape; title='450 Duo · Tape/D1'
        elif [[ $lower == *'labelwriter 450 duo label'* ]]; then
            model=duo; ppd=lw450dl; base=OpenDymo_450_Duo_Address; title='450 Duo · Address'
        elif [[ $lower == *'labelmanager pnp'* && $lower != *wireless* ]]; then
            model=pnp; ppd=lmpnp; base=OpenDymo_LabelManager_PnP; title="$(dymo_text 'LabelManager PnP · taglio manuale' 'LabelManager PnP · manual cutter')"
        fi
        [[ -n $model && $uri != *$'\t'* && $uri != *$'\r'* ]] || continue
        printf '%s\t%s\t%s\t%s\t%s\n' "$model" "$ppd" "$base" "$title" "$uri"
    done
}

# Resolve model by leaf, including Debian's generated PPD entries.
dymo_resolve_ppd() {
    local leaf=$1 line id
    while IFS= read -r line; do
        id=${line%% *}
        if [[ $id == */"$leaf".ppd || $id == */"$leaf".ppd.gz || $id == "$leaf".ppd || $id == "$leaf".ppd.gz ]]; then
            printf '%s\n' "$id"; return 0
        fi
    done < <(lpinfo -m)
    printf "$(dymo_text 'Modello %s non trovato in lpinfo -m.\n' 'Model %s not found in lpinfo -m.\n')" "$leaf" >&2; return 1
}

dymo_create_queue() {
    local uri=$1 leaf=$2 base=$3 title=$4 listing line queue existing model suffix=1
    if ! listing=$(lpstat -v 2>&1); then
        if [[ $listing == *'No destinations added'* ]]; then listing=;
        else printf '%s\n' "$listing" >&2; return 1; fi
    fi
    while IFS= read -r line; do
        [[ $line == 'device for '*': '* ]] || continue
        existing=${line#device for }; queue=${existing%%: *}
        if [[ ${existing#*: } == "$uri" ]]; then
            printf "$(dymo_text 'Coda già presente: %s. Nessuna modifica.\n' 'Queue already exists: %s. No changes.\n')" "$queue"; return 0
        fi
    done <<< "$listing"
    model=$(dymo_resolve_ppd "$leaf") || return 1
    queue=$base
    while [[ $listing == *"device for $queue: "* ]]; do
        queue="${base}_${suffix}"; suffix=$((suffix+1))
    done
    printf "$(dymo_text 'Creazione coda %s con modello %s. Nessun cambio del default.\n' 'Creating queue %s with model %s. Default unchanged.\n')" "$queue" "$model"
    sudo lpadmin -p "$queue" -E -v "$uri" -m "$model" -D "$title" -o printer-is-shared=false || return 1
    lpstat -p "$queue" || return 1
    lpstat -a "$queue" || return 1
}

# Enable telemetry access only for PnP HID, never keyboards or the Duo.
dymo_enable_battery() {
    if [[ -n ${OPENDYMO_PREFIX:-} ]]; then printf "$(dymo_text 'Accesso HID disabilitato in prefisso isolato.\n' 'HID access disabled in isolated prefix.\n')" >&2; return 1; fi
    local root=${OPENDYMO_HID_SYSFS_ROOT:-/sys/class/hidraw} entry parent
    local nodes=()
    for entry in "$root"/hidraw*; do
        [[ -e "$entry/device" ]] || continue
        parent=$(readlink -f "$entry/device") || continue
        while [[ $parent != / && -n $parent ]]; do
            if [[ -r "$parent/idVendor" && -r "$parent/idProduct" && $(<"$parent/idVendor") == 0922 && $(<"$parent/idProduct") == 1002 ]]; then
                nodes+=("$(readlink -f "$entry")"); break
            fi
            parent=${parent%/*}; [[ -n $parent ]] || parent=/
        done
    done
    if [[ ${#nodes[@]} == 0 ]]; then printf "$(dymo_text 'PnP HID non rilevata: collega e accendi la stampante.\n' 'PnP HID not found: connect and turn on the printer.\n')" >&2; return 1; fi
    printf "$(dymo_text 'Permessi per la sola PnP HID 0922:1002, utente della sessione locale attiva.\n' 'Permissions for PnP HID 0922:1002 only, for the active local session user.\n')"
    printf "$(dymo_text 'Nessuna stampa, interrogazione USB, distacco driver o modifica alle code.\n' 'No printing, USB query, driver detach or queue changes.\n')"
    local answer rule=/etc/udev/rules.d/70-opendymo-pnp-battery.rules temp
    read -r -p "$(dymo_text 'Abilitare lettura batteria per l’app? [s/N] ' 'Enable battery reading for the app? [y/N] ')" answer
    case $answer in s|S|si|SI|y|Y|yes|YES) ;; *) printf "$(dymo_text 'Annullato.\n' 'Cancelled.\n')"; return 0;; esac
    temp=$(mktemp) || return 1
    printf '%s\n' '# OpenDymo: local-seat access to LabelManager PnP HID only.' 'SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0922", ATTRS{idProduct}=="1002", MODE="0660", TAG+="uaccess"' > "$temp"
    if [[ -e $rule ]] && ! cmp -s "$temp" "$rule"; then
        rm -f "$temp"; printf "$(dymo_text 'Regola esistente diversa: nessuna sovrascrittura automatica.\n' 'Existing rule differs: no automatic overwrite.\n')" >&2; return 1
    fi
    if ! sudo install -o root -g root -m 644 "$temp" "$rule"; then rm -f "$temp"; return 1; fi
    rm -f "$temp"
    sudo udevadm control --reload-rules || return 1
    for entry in "${nodes[@]}"; do sudo udevadm trigger --action=add "$entry" || return 1; done
    udevadm settle --timeout=5 || return 1
    printf "$(dymo_text 'Regola PnP applicata. Chiudi la finestra di selezione e aggiorna la batteria. Se necessario ricollega la PnP.\n' 'PnP rule applied. Close the selector and refresh the battery. Reconnect the PnP if needed.\n')"
}

main() {
    if [[ ${1:-} == --list ]]; then lpinfo -v | dymo_detect_devices; return; fi
    if [[ -n ${OPENDYMO_PREFIX:-} ]]; then printf "$(dymo_text 'Configurazione code disabilitata in prefisso isolato.\n' 'Queue setup disabled in isolated prefix.\n')" >&2; return 1; fi
    if [[ $EUID == 0 ]]; then printf "$(dymo_text 'Avvia come utente normale, senza sudo.\n' 'Run as a normal user, without sudo.\n')" >&2; return 1; fi
    if [[ ! -t 0 ]]; then printf "$(dymo_text 'Aprire un terminale interattivo per configurare le stampanti.\n' 'Open an interactive terminal to set up printers.\n')" >&2; return 1; fi
    if [[ ${1:-} == --battery-access ]]; then dymo_enable_battery; return; fi
    dymo_driver_sources
    printf "$(dymo_text '\nConfigurazione di stampanti USB rilevate. Nessuna stampa di prova.\n' '\nSetup for detected USB printers. No test printing.\n')"
    if ! command -v lpinfo >/dev/null || ! command -v lpadmin >/dev/null; then
        printf "$(dymo_text 'Mancano gli strumenti CUPS; proposta installazione componenti.\n' 'CUPS tools missing; offering component installation.\n')"
        ensure_dymo_drivers auto || return 1
    fi
    local discovery selected answer model leaf base title uri
    discovery=$(lpinfo -v) || { printf "$(dymo_text 'CUPS non raggiungibile: abilita il servizio con gli strumenti della distribuzione.\n' 'Cannot reach CUPS: enable the service using distribution tools.\n')" >&2; return 1; }
    local devices=()
    mapfile -t devices < <(printf '%s\n' "$discovery" | dymo_detect_devices)
    if [[ ${#devices[@]} == 0 ]]; then printf "$(dymo_text 'Nessuna Duo/PnP USB rilevata. Collega la stampante e riprova. Nessun modeswitch automatico.\n' 'No USB Duo/PnP found. Connect the printer and retry. No automatic modeswitch.\n')"; return 0; fi
    local index=0
    for selected in "${devices[@]}"; do
        IFS=$'\t' read -r model leaf base title uri <<< "$selected"
        index=$((index+1)); printf '%s) %s\n' "$index" "$title"
    done
    read -r -p "$(dymo_text 'Numero della stampante da configurare (Invio annulla): ' 'Printer number to set up (Enter cancels): ')" answer
    [[ -n $answer ]] || return 0
    [[ $answer =~ ^[0-9]+$ && ${#answer} -le 3 ]] || { printf "$(dymo_text 'Scelta non valida.\n' 'Invalid choice.\n')" >&2; return 1; }
    index=$((10#$answer))
    ((index>=1 && index<=${#devices[@]})) || { printf "$(dymo_text 'Scelta non valida.\n' 'Invalid choice.\n')" >&2; return 1; }
    selected=${devices[index-1]}
    IFS=$'\t' read -r model leaf base title uri <<< "$selected"
    export OPENDYMO_DRIVER_MODEL=$model
    ensure_dymo_drivers auto || return 1
    read -r -p "$(dymo_text "Creare solo la coda mancante per $title? [s/N] " "Create only the missing queue for $title? [y/N] ")" answer
    case $answer in s|S|si|SI|y|Y|yes|YES) dymo_create_queue "$uri" "$leaf" "$base" "$title";; *) printf "$(dymo_text 'Annullato.\n' 'Cancelled.\n')";; esac
}
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    # Preserve diagnostics in the terminal until the user has read them.
    if [[ -t 0 ]]; then trap 'read -r -p "Premi Invio per chiudere / Press Enter to close…" _ || true' EXIT; fi
    main "$@"
fi
