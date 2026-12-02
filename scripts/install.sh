#!/usr/bin/env bash
set -euo pipefail
driver_mode=auto
configure_printers=0
language_choice=
for arg in "$@"; do
    case "$arg" in
        --language=*) language_choice=${arg#--language=};;
        --install-drivers) driver_mode=install;;
        --skip-drivers) driver_mode=skip;;
        --printer-model=pnp) export OPENDYMO_DRIVER_MODEL=pnp;;
        --printer-model=duo) export OPENDYMO_DRIVER_MODEL=duo;;
        --configure-printers) configure_printers=1;;
        --driver-info) driver_mode=info;;
        --help|-h) printf 'Usage / Uso: ./install.sh [--language=it|en] [--install-drivers | --skip-drivers | --driver-info] [--configure-printers] [--printer-model=duo|pnp]\nMissing drivers / Driver mancanti: package-manager installation with confirmation / installazione tramite gestore pacchetti con conferma.\n'; exit 0;;
        *) printf 'Opzione sconosciuta / Unknown option: %s\n' "$arg" >&2; exit 2;;
    esac
done
package_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
source "$package_dir/language.sh"
if [[ -n $language_choice ]]; then dymo_select_language "$language_choice"; fi
if [[ ${EUID} -eq 0 ]]; then
    echo "$(dymo_text 'Eseguire come utente normale, senza sudo.' 'Run as a normal user, without sudo.')" >&2
    exit 1
fi
(cd -- "$package_dir" && sha256sum --check --quiet SHA256SUMS)
install_root=${OPENDYMO_PREFIX:-"$HOME/.local"}
if [[ -n ${OPENDYMO_PREFIX:-} ]]; then data_root="$install_root/share"; else data_root=${XDG_DATA_HOME:-"$install_root/share"}; fi
app_dir="$data_root/opendymo"
bin_dir="$install_root/bin"
desktop_dir="$data_root/applications"
icon_dir="$data_root/icons/hicolor/scalable/apps"
if [[ -e "$bin_dir/opendymo" || -L "$bin_dir/opendymo" ]]; then
    if [[ ! -L "$bin_dir/opendymo" || $(readlink -- "$bin_dir/opendymo") != "$app_dir/bin/opendymo" ]]; then
        echo "$(dymo_text "Esiste già un comando estraneo: $bin_dir/opendymo. Installazione interrotta." "A foreign executable already exists: $bin_dir/opendymo. Installation stopped.")" >&2
        exit 1
    fi
fi
if [[ "$app_dir" == *$'\n'* || "$app_dir" == *'%'* ]]; then
    echo "$(dymo_text 'Percorso XDG_DATA_HOME non supportato.' 'Unsupported XDG_DATA_HOME path.')" >&2
    exit 1
fi
source "$package_dir/ensure-drivers.sh"
if [[ $driver_mode == info ]]; then dymo_driver_report; exit $?; fi
dymo_select_language "$language_choice"
ensure_dymo_drivers "$driver_mode"
mkdir -p -- "$app_dir/bin" "$app_dir/docs" "$bin_dir" "$desktop_dir" "$icon_dir"
install -m 755 -- "$package_dir/bin/opendymo" "$app_dir/bin/opendymo.new"
mv -f -- "$app_dir/bin/opendymo.new" "$app_dir/bin/opendymo"
install -m 644 -- "$package_dir/assets/opendymo.svg" "$icon_dir/opendymo.svg"
install -m 644 -- "$package_dir/INSTALLAZIONE.md" "$app_dir/docs/INSTALLAZIONE.md"
install -m 644 -- "$package_dir/DRIVERS.md" "$app_dir/docs/DRIVERS.md"
install -m 644 -- "$package_dir/assets/DejaVu-LICENSE.txt" "$app_dir/docs/DejaVu-LICENSE.txt"
install -m 755 -- "$package_dir/uninstall.sh" "$app_dir/uninstall.sh"
install -m 755 -- "$package_dir/language.sh" "$app_dir/language.sh"
install -m 755 -- "$package_dir/ensure-drivers.sh" "$app_dir/ensure-drivers.sh"
install -m 755 -- "$package_dir/setup-printers.sh" "$app_dir/setup-printers.sh"
ln -sfn -- "$app_dir/bin/opendymo" "$bin_dir/opendymo"
# Desktop Exec quoting is distinct from shell quoting.
exec_path=${app_dir//\\/\\\\}
exec_path=${exec_path//\"/\\\"}
exec_path=${exec_path//\$/\\\$}
exec_path=${exec_path//\`/\\\`}
cat > "$desktop_dir/it.opendymo.OpenDymo.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=OpenDymo
Comment=Address and D1 tape label editor
Comment[it]=Editor di etichette Address e nastri D1
Exec="$exec_path/bin/opendymo" %f
Icon=opendymo
Terminal=false
Categories=Office;
StartupNotify=true
StartupWMClass=it.opendymo.OpenDymo
DESKTOP
chmod 644 -- "$desktop_dir/it.opendymo.OpenDymo.desktop"
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$desktop_dir" >/dev/null 2>&1 || true; fi
dymo_save_install_language
printf "$(dymo_text 'OpenDymo installato. Avvia dal menu applicazioni oppure:\n  %s\n' 'OpenDymo installed. Launch it from the application menu or run:\n  %s\n')" "$bin_dir/opendymo"

if [[ $configure_printers == 1 ]]; then bash "$app_dir/setup-printers.sh"; fi
