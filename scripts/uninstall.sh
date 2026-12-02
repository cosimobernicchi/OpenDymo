#!/usr/bin/env bash
set -euo pipefail
if [[ ${EUID} -eq 0 ]]; then echo 'Eseguire come utente normale, senza sudo.' >&2; exit 1; fi
install_root=${OPENDYMO_PREFIX:-"$HOME/.local"}
if [[ -n ${OPENDYMO_PREFIX:-} ]]; then data_root="$install_root/share"; else data_root=${XDG_DATA_HOME:-"$install_root/share"}; fi
app_dir="$data_root/opendymo"
if [[ -L "$install_root/bin/opendymo" && $(readlink -- "$install_root/bin/opendymo") == "$app_dir/bin/opendymo" ]]; then rm -- "$install_root/bin/opendymo"; fi
rm -f -- "$data_root/applications/it.opendymo.OpenDymo.desktop" "$data_root/icons/hicolor/scalable/apps/opendymo.svg"
rm -f -- "$app_dir/bin/opendymo" "$app_dir/docs/INSTALLAZIONE.md" "$app_dir/docs/DejaVu-LICENSE.txt" "$app_dir/docs/DRIVERS.md" "$app_dir/ensure-drivers.sh" "$app_dir/language.sh" "$app_dir/setup-printers.sh" "$app_dir/uninstall.sh"
rmdir -- "$app_dir/bin" "$app_dir/docs" "$app_dir" 2>/dev/null || true
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$data_root/applications" >/dev/null 2>&1 || true; fi
echo 'OpenDymo disinstallato. I progetti salvati sono stati conservati.'
