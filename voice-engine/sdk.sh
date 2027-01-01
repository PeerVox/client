#!/usr/bin/env bash
# Prépare sdk/ : les paquets livekit et webrtc-sys publiés, plus sdk.patch. À lancer avant cargo build.
set -euo pipefail
cd "$(dirname "$0")"
[ -e sdk ] && { echo "sdk/ existe déjà : à supprimer pour le refaire" >&2; exit 1; }
tmp=$(mktemp -d ./sdk.XXXXXX)
trap 'rm -r "$tmp" 2>/dev/null || true' EXIT
while read -r nom version somme; do
  curl -fsSL -o "$tmp/$nom.crate" "https://static.crates.io/crates/$nom/$nom-$version.crate"
  # macOS n'a sha256sum que depuis peu ; shasum y est toujours.
  if command -v sha256sum >/dev/null; then lue=$(sha256sum "$tmp/$nom.crate"); else lue=$(shasum -a 256 "$tmp/$nom.crate"); fi
  [ "${lue%% *}" = "$somme" ] || { echo "empreinte inattendue : $nom $version" >&2; exit 1; }
  tar -xzf "$tmp/$nom.crate" -C "$tmp" && mv "$tmp/$nom-$version" "$tmp/$nom" && rm "$tmp/$nom.crate"
done <<'L'
livekit 0.15.0 fbf8598a862e3e47b872dc1352c0f532feac5e9904a11476d02d546f47d00b6f
webrtc-sys 0.4.2 1b84005da1a0089470a5f3ff18b99ac1166f8feee5bd5d6e802059697befba09
L
patch -s -d "$tmp" -p1 <sdk.patch
# Code amont inutilisé avec nos features (default-features = false). Une dépendance locale n'est
# pas bridée comme une dépendance publiée : sans [lints], Cargo affiche ses avertissements.
# Le compilateur écarte déjà ce code du binaire ; le retirer ne ferait que grossir sdk.patch.
printf '\n[lints.rust]\nunused = "allow"\n' >>"$tmp/livekit/Cargo.toml"
mv "$tmp" sdk
