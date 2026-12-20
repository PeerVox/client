#!/usr/bin/env bash
# Publie (ou complète) une pré-release Gitea pour le tag du run.
# Idempotent : si le release du tag existe déjà, ses assets sont ajoutés ;
# sinon il est créé (changelog depuis le tag RC précédent). Jamais de
# remplacement ni de suppression.
#
# Usage : ci-publish-release.sh <tag> <commit_sha> <asset_dir>
# Env    : SERVER_URL, REPOSITORY, GITEA_TOKEN
set -euo pipefail

TAG="${1:?tag requis}"
COMMIT_SHA="${2:?commit requis}"
ASSET_DIR="${3:?dossier assets requis}"

test -n "${GITEA_TOKEN:-}" || { echo 'GITEA_TOKEN absent' >&2; exit 1; }
test -d "$ASSET_DIR" || { echo "Asset dir $ASSET_DIR absent" >&2; exit 1; }

# Conteneurs node (bookworm/trixie) : jq absent par défaut.
missing=''
command -v curl >/dev/null 2>&1 || missing="$missing curl"
command -v jq >/dev/null 2>&1 || missing="$missing jq"
if [[ -n "$missing" ]] && command -v apt-get >/dev/null 2>&1; then
  apt-get update -qq >/dev/null && apt-get install -y -qq $missing >/dev/null
fi
command -v jq >/dev/null 2>&1 || { echo 'jq introuvable et non installable' >&2; exit 1; }

api="${SERVER_URL%/}/api/v1"
owner="${REPOSITORY%%/*}"
repo="${REPOSITORY#*/}"
releases="$api/repos/$owner/$repo/releases"
auth="Authorization: token ${GITEA_TOKEN}"

get_release_id() {
  curl -sS -o /tmp/release-by-tag.json -w '%{http_code}' \
    -H "$auth" "$releases/tags/$TAG"
}

code="$(get_release_id)"
if [[ "$code" == "200" ]]; then
  release_id="$(jq -r '.id // empty' /tmp/release-by-tag.json)"
  test -n "$release_id"
  echo "Release $TAG existant (id $release_id) ; ajout des assets."
elif [[ "$code" != "404" ]]; then
  echo "Échec vérification release (HTTP $code)" >&2
  cat /tmp/release-by-tag.json >&2
  exit 1
else
  previous="$(git tag --list 'v1.0.0-rc.*' --sort=-version:refname | grep -Fxv "$TAG" | head -n1 || true)"
  if [[ -n "$previous" ]]; then
    changelog="$(git log --no-merges --format='- %s' "$previous..$TAG")"
  else
    changelog="$(git log --no-merges -30 --format='- %s' "$TAG")"
  fi
  [[ -n "$changelog" ]] || changelog='- Aucun changement depuis le tag RC précédent.'
  body_file="$(mktemp)"
  {
    printf 'Pré-release Backspace %s\n\n' "$TAG"
    printf 'Commit compilé : `%s`\n\n' "$COMMIT_SHA"
    printf '### Changelog\n%s\n\n' "$changelog"
    printf '### Limitations connues\n'
    printf -- '- Préversion technique (paquet 0.0.1), pas une V1.0.0 fonctionnelle.\n'
    printf -- '- Jetons en mémoire seulement (trousseau OS non corrigé).\n'
    printf -- '- Aucun test contre serveur Backspace réel.\n'
    printf -- '- Exécution runtime non validée par ce pipeline (Windows/macOS/Linux).\n'
    printf -- '- Binaires non signés.\n\n'
  } > "$body_file"
  payload="$(jq -n --arg tag "$TAG" --arg sha "$COMMIT_SHA" --rawfile body "$body_file" \
    '{tag_name:$tag,target_commitish:$sha,name:$tag,body:$body,draft:false,prerelease:true}')"
  create_code="$(curl -sS -o /tmp/created-release.json -w '%{http_code}' \
    -X POST -H "$auth" -H 'Content-Type: application/json' \
    --data "$payload" "$releases")"
  rm -f "$body_file"
  if [[ "$create_code" == "201" ]]; then
    release_id="$(jq -r '.id // empty' /tmp/created-release.json)"
  else
    # Course : un autre job a créé le release entre-temps ; le récupérer.
    code="$(get_release_id)"
    [[ "$code" == "200" ]] || {
      echo "Création release échouée (HTTP $create_code) et introuvable." >&2
      cat /tmp/created-release.json >&2
      exit 1
    }
    release_id="$(jq -r '.id // empty' /tmp/release-by-tag.json)"
    echo "Release $TAG créé par un autre job (id $release_id) ; ajout des assets."
  fi
  test -n "$release_id"
fi

shopt -s nullglob
for asset in "$ASSET_DIR"/*; do
  [[ -f "$asset" ]] || continue
  name="$(basename "$asset")"
  upload_code="$(curl -sS -o /tmp/upload-response.json -w '%{http_code}' \
    -X POST -H "$auth" -H 'Content-Type: application/octet-stream' \
    --data-binary "@$asset" "$releases/$release_id/assets?name=$name")"
  [[ "$upload_code" == "201" ]] || {
    echo "Upload $name échoué (HTTP $upload_code)" >&2
    cat /tmp/upload-response.json >&2
    exit 1
  }
done
echo "Release prerelease $TAG : assets de $ASSET_DIR publiés."