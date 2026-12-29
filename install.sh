#!/usr/bin/env bash
# Installeur Linux de PeerVox (x86_64). Voir « Installation » dans README.md.
#
#   install.sh [--version vX.Y.Z] [--format appimage|deb|rpm] [--user] [--yes]
#   install.sh --list
#   install.sh --uninstall [--user]
#
# Dépôt privé : exporter GITHUB_TOKEN, ou être connecté avec « gh auth login ».
set -euo pipefail

REPO="${PEERVOX_REPO:-PeerVox/client}"
API="${PEERVOX_API:-https://api.github.com}"
ROOT="${PEERVOX_ROOT:-}" # préfixe des chemins système, pour les tests

say() { printf '%s\n' "$*" >&2; }
die() { say "Erreur : $*"; exit 1; }

usage() {
  say 'Usage : install.sh [--version TAG] [--format appimage|deb|rpm] [--user] [--yes] [--list] [--uninstall]'
}

# Le jeton passe par un descripteur : il n'apparaît pas dans la liste des processus.
fetch() { # url accept
  if [ -n "${TOKEN:-}" ]; then
    curl -fsSL -H "Accept: $2" -K <(printf 'header = "Authorization: Bearer %s"\n' "$TOKEN") "$1"
  else
    curl -fsSL -H "Accept: $2" "$1"
  fi
}

# Lit la liste des publications (JSON) sur l'entrée standard.
query() {
  python3 -I -c '
import json, sys
mode, args = sys.argv[1], sys.argv[2:]
releases = [r for r in json.load(sys.stdin) if not r.get("draft")]
if mode == "list":
    for r in releases:
        print(r["tag_name"], "(préversion)" if r.get("prerelease") else "(stable)")
elif mode == "latest":
    stable = [r for r in releases if not r.get("prerelease")]
    if releases:
        print((stable or releases)[0]["tag_name"])
else:
    tag, suffix = args
    for r in releases:
        if r["tag_name"] != tag:
            continue
        for a in r["assets"]:
            if a["name"] == "PeerVox-%s-%s" % (tag, suffix):
                print(a["url"], a.get("digest") or "-")
' "$@"
}

ask() { # question défaut
  local answer=''
  if [ "$YES" = 0 ] && { : </dev/tty; } 2>/dev/null; then
    read -r -p "$1 [$2] : " answer </dev/tty || true
  fi
  printf '%s' "${answer:-$2}"
}

is_like() { # motif sur ID et ID_LIKE de la distribution
  [ -r /etc/os-release ] && (. /etc/os-release; printf ' %s %s ' "${ID:-}" "${ID_LIKE:-}") | grep -qE " ($1) "
}

# sudo seulement si la destination n'est pas modifiable.
as_owner() { # chemin commande...
  local path="$1"; shift
  while [ ! -e "$path" ]; do path="$(dirname "$path")"; done
  if [ -w "$path" ]; then "$@"; else
    command -v sudo >/dev/null || die "droits insuffisants sur $path (relancez avec --user)"
    sudo "$@"
  fi
}

main() {
  local version='' format='' action=install scope=system
  YES=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --version) [ $# -ge 2 ] || die '--version attend un tag'; version="$2"; shift ;;
      --format) [ $# -ge 2 ] || die '--format attend appimage, deb ou rpm'; format="$2"; shift ;;
      --user) scope=user ;;
      --yes|-y) YES=1 ;;
      --list) action=list ;;
      --uninstall) action=uninstall ;;
      --help|-h) usage; return 0 ;;
      *) usage; die "option inconnue : $1" ;;
    esac
    shift
  done

  local dir bin apps
  if [ "$scope" = user ]; then
    dir="$HOME/.local/opt/peervox"; bin="$HOME/.local/bin"; apps="$HOME/.local/share/applications"
  else
    dir="$ROOT/opt/peervox"; bin="$ROOT/usr/local/bin"; apps="$ROOT/usr/local/share/applications"
  fi

  if [ "$action" = uninstall ]; then
    as_owner "$bin" rm -f "$bin/peervox"
    as_owner "$apps" rm -f "$apps/peervox.desktop"
    as_owner "$dir" rm -f "$dir/PeerVox.AppImage" "$dir/peervox.png" "$dir/VERSION"
    if [ -d "$dir" ]; then as_owner "$(dirname "$dir")" rmdir "$dir" || say "$dir n'est pas vide, conservé."; fi
    say 'PeerVox (AppImage) désinstallé. Un paquet deb ou rpm se retire avec apt ou dnf.'
    return 0
  fi

  [ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] || die 'seul Linux x86_64 est pris en charge.'
  command -v curl >/dev/null || die 'curl est requis.'
  command -v python3 >/dev/null || die 'python3 est requis.'

  TOKEN="${GITHUB_TOKEN:-}"
  if [ -z "$TOKEN" ] && command -v gh >/dev/null; then TOKEN="$(gh auth token 2>/dev/null || true)"; fi

  local releases
  releases="$(fetch "$API/repos/$REPO/releases?per_page=30" application/vnd.github+json)" ||
    die "impossible de lire les versions de $REPO. Dépôt privé : « gh auth login » ou GITHUB_TOKEN."

  if [ "$action" = list ]; then query list <<<"$releases"; return 0; fi

  if [ -z "$version" ]; then
    local latest; latest="$(query latest <<<"$releases")"
    [ -n "$latest" ] || die 'aucune version publiée.'
    say 'Versions disponibles :'
    query list <<<"$releases" | head -8 >&2
    version="$(ask 'Version à installer' "$latest")"
  fi

  if [ -z "$format" ]; then
    local default=appimage
    say 'Formats : appimage (dans /opt ou ~/.local), deb (Debian, Ubuntu), rpm (Fedora).'
    format="$(ask 'Format' "$default")"
  fi

  local suffix
  case "$format" in
    appimage) if is_like 'arch'; then suffix=linux-arch.AppImage; else suffix=linux-x64.AppImage; fi ;;
    deb) suffix=linux-x64.deb ;;
    rpm) suffix=linux-x64.rpm ;;
    *) die "format inconnu : $format" ;;
  esac

  local url digest
  read -r url digest <<<"$(query asset "$version" "$suffix" <<<"$releases")" || true
  [ -n "$url" ] || die "aucun fichier PeerVox-$version-$suffix (voir --list)."

  TMP="$(mktemp -d)"
  # -f : sous « curl … | bash », une question de rm lirait sa réponse dans le script.
  trap 'rm -rf -- "$TMP"' EXIT
  local file="$TMP/PeerVox-$version-$suffix"
  say "Téléchargement de PeerVox $version ($suffix)…"
  fetch "$url" application/octet-stream >"$file" || die 'téléchargement interrompu.'
  # Sans empreinte, rien ne prouve que le fichier est celui publié : on refuse.
  [ "$digest" != - ] || die 'GitHub ne fournit pas d’empreinte SHA-256 pour ce fichier, installation refusée.'
  printf '%s  %s\n' "${digest#sha256:}" "$file" | sha256sum -c --quiet || die 'empreinte SHA-256 incorrecte.'

  case "$format" in
    deb)
      command -v apt-get >/dev/null || die 'apt-get introuvable : choisissez --format appimage.'
      chmod 755 "$TMP"; as_owner /usr apt-get install -y "$file"; return 0 ;;
    rpm)
      command -v dnf >/dev/null || die 'dnf introuvable : choisissez --format appimage.'
      as_owner /usr dnf install -y "$file"; return 0 ;;
  esac

  chmod +x "$file"
  # L'icône à la racine de l'AppImage est un lien : on extrait les vrais fichiers.
  (cd "$TMP" && "$file" --appimage-extract 'usr/share/icons/hicolor/*/apps/*.png' >/dev/null 2>&1) || true
  local icon=''
  if [ -d "$TMP/squashfs-root" ]; then
    icon="$(find "$TMP/squashfs-root" -type f -name '*.png' -printf '%s %p\n' | sort -rn | sed -n '1s/^[0-9]* //p')"
  fi
  [ -n "$icon" ] || say 'Attention : icône introuvable, le menu utilisera une icône par défaut.'

  cat >"$TMP/peervox.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=PeerVox
Comment=Messagerie texte, voix et vidéo
Exec="$dir/PeerVox.AppImage"
Icon=$dir/peervox.png
Terminal=false
Categories=Network;InstantMessaging;
EOF

  as_owner "$dir" mkdir -p "$dir"
  as_owner "$bin" mkdir -p "$bin"
  as_owner "$apps" mkdir -p "$apps"
  as_owner "$dir" install -m 755 "$file" "$dir/PeerVox.AppImage"
  if [ -n "$icon" ]; then as_owner "$dir" install -m 644 "$icon" "$dir/peervox.png"; fi
  printf '%s\n' "$version" >"$TMP/VERSION"
  as_owner "$dir" install -m 644 "$TMP/VERSION" "$dir/VERSION"
  as_owner "$apps" install -m 644 "$TMP/peervox.desktop" "$apps/peervox.desktop"
  as_owner "$bin" ln -sfn "$dir/PeerVox.AppImage" "$bin/peervox"
  # La mise à jour intégrée remplace l'AppImage : le dossier appartient à l'utilisateur.
  if [ "$scope" = system ]; then as_owner "$dir" chown -R "$(id -u):$(id -g)" "$dir"; fi

  say "PeerVox $version installé dans $dir. Lancez « peervox » ou le menu des applications."
  if ! command -v fusermount >/dev/null && ! command -v fusermount3 >/dev/null; then
    say 'Attention : FUSE est absent, installez fuse2 (ou libfuse2) pour lancer l’AppImage.'
  fi
}

# Tout le script est lu avant exécution : un téléchargement tronqué ne fait rien.
main "$@"
