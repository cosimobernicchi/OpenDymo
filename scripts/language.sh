#!/usr/bin/env bash
# Shared installer/helper UI language. No Python or Rust toolchain required.
dymo_text() {
    if [[ ${OPENDYMO_LANGUAGE:-it} == en ]]; then printf '%s' "$2"; else printf '%s' "$1"; fi
}
dymo_language_directory() {
    if [[ -n ${OPENDYMO_PREFIX:-} ]]; then
        printf '%s/config/opendymo' "$OPENDYMO_PREFIX"
    else
        printf '%s/opendymo' "${XDG_CONFIG_HOME:-$HOME/.config}"
    fi
}
dymo_select_language() {
    local choice=${1:-} previous=it directory
    directory=$(dymo_language_directory)
    if [[ -f "$directory/language" ]]; then
        IFS= read -r previous < "$directory/language" || true
        [[ $previous == it || $previous == en ]] || previous=it
    fi
    if [[ -z $choice ]]; then
        if [[ ! -t 0 ]]; then
            printf '%s\n' 'Scegli una lingua / Choose a language: ./install.sh --language=it|en' >&2
            return 1
        fi
        while :; do
            printf 'Lingua / Language: Italiano [it] · English [en] (%s): ' "$previous"
            IFS= read -r choice || return 1
            choice=${choice:-$previous}
            case "$choice" in it|en) break;; *) printf '%s\n' 'Scelta non valida / Invalid choice: it, en'; choice=;; esac
        done
    fi
    case "$choice" in it|en) export OPENDYMO_LANGUAGE=$choice;; *) printf '%s\n' 'Lingua non valida / Invalid language: it, en' >&2; return 1;; esac
}
dymo_save_install_language() {
    local directory temporary
    directory=$(dymo_language_directory)
    (umask 077; mkdir -p -- "$directory") || return 1
    temporary=$(mktemp "$directory/language.XXXXXX") || return 1
    if ! printf '%s\n' "$OPENDYMO_LANGUAGE" > "$temporary"; then rm -f -- "$temporary"; return 1; fi
    mv -f -- "$temporary" "$directory/language"
    # The app still asks for confirmation on its first launch. Do not mark it here.
}
