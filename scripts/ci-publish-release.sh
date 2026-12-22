#!/usr/bin/env bash
# Publie (ou complète) une pré-release Gitea pour le tag du run.
# Idempotent : si le release du tag existe déjà, ses assets sont ajoutés ;
# sinon il est créé (changelog depuis le tag précédent). Jamais de
# remplacement ni de suppression.
#
# Usage : ci-publish-release.sh <tag> <commit_sha> <asset_dir>
# Env    : SERVER_URL, REPOSITORY, GITEA_TOKEN ; pour un manifeste, fournir
#          UPDATE_PLATFORM_KEY, UPDATE_ARTIFACT et UPDATE_SIGNATURE_FILE.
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

if [[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+-rc\.[0-9]+$ ]]; then
  release_channel=preview
  release_prerelease=true
elif [[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  release_channel=stable
  release_prerelease=false
else
  echo "Tag de release non pris en charge : $TAG" >&2
  exit 1
fi

get_release_id() {
  curl -sS -o /tmp/release-by-tag.json -w '%{http_code}' \
    -H "$auth" "$releases/tags/$TAG"
}

code="$(get_release_id)"
if [[ "$code" == "200" ]]; then
  release_id="$(jq -r '.id // empty' /tmp/release-by-tag.json)"
  test -n "$release_id"
  existing_prerelease="$(jq -r '.prerelease' /tmp/release-by-tag.json)"
  [[ "$existing_prerelease" == "$release_prerelease" ]] || {
    echo "Le statut prerelease du release $TAG ne correspond pas au type du tag." >&2
    exit 1
  }
  echo "Release $TAG existant (id $release_id) ; ajout des assets."
elif [[ "$code" != "404" ]]; then
  echo "Échec vérification release (HTTP $code)" >&2
  cat /tmp/release-by-tag.json >&2
  exit 1
else
  previous="$(git tag --list 'v*' --sort=-version:refname | awk -v current="$TAG" '$0 != current && !found {print; found=1}')"
  if [[ -n "$previous" ]]; then
    changelog="$(git log --no-merges --format='- %s' "$previous..$TAG")"
  else
    changelog="$(git log --no-merges -30 --format='- %s' "$TAG")"
  fi
  [[ -n "$changelog" ]] || changelog='- Aucun changement depuis le tag précédent.'
  body_file="$(mktemp)"
  {
    if [[ "$release_channel" == preview ]]; then
      printf 'Pré-release Backspace %s\n\n' "$TAG"
    else
      printf 'Release Backspace %s\n\n' "$TAG"
    fi
    printf 'Commit compilé : `%s`\n\n' "$COMMIT_SHA"
    printf '### Changelog\n%s\n\n' "$changelog"
    printf '### Limitations connues\n'
    if [[ "$release_channel" == preview ]]; then
      printf -- '- Préversion technique; les fonctionnalités et plateformes restent soumises aux validations documentées.\n'
    else
      printf -- '- Les fonctionnalités et plateformes restent soumises aux validations documentées.\n'
    fi
    printf -- '- Jetons en mémoire seulement (trousseau OS non corrigé).\n'
    printf -- '- Aucun test contre serveur Backspace réel.\n'
    printf -- '- Exécution runtime non validée par ce pipeline (Windows/macOS/Linux).\n'
    printf -- '- Les artefacts de mise à jour sont signés minisign; le manifeste statique est publié sur la branche `update-manifests`.\n\n'
  } > "$body_file"
  payload="$(jq -n --arg tag "$TAG" --arg sha "$COMMIT_SHA" --argjson prerelease "$release_prerelease" --rawfile body "$body_file" \
    '{tag_name:$tag,target_commitish:$sha,name:$tag,body:$body,draft:false,prerelease:$prerelease}')"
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
echo "Release $release_channel $TAG : assets de $ASSET_DIR publiés."

publish_update_manifest_fragment() {
  local branch='update-manifests'
  local branch_url="$api/repos/$owner/$repo/branches/$branch"
  local branch_code repo_code default_branch create_payload create_code
  local release_json release_code download_url fragment_file fragment_path
  local content_file status sha payload attempt target fragment_dir missing
  local manifest_file manifest_date manifest_notes manifest_version manifest_name

  [[ -n "${UPDATE_PLATFORM_KEY:-}" && -n "${UPDATE_ARTIFACT:-}" && -n "${UPDATE_SIGNATURE_FILE:-}" ]] || return 0
  test -s "$UPDATE_SIGNATURE_FILE" || { echo 'Signature updater absente ou vide.' >&2; return 1; }
  case "$UPDATE_PLATFORM_KEY" in
    linux-x86_64-appimage|linux-x86_64-appimage-arch|windows-x86_64-nsis) ;;
    *) echo "Cible updater non autorisée : $UPDATE_PLATFORM_KEY" >&2; return 1 ;;
  esac

  branch_code="$(curl -sS -o /tmp/update-branch.json -w '%{http_code}' -H "$auth" "$branch_url")"
  if [[ "$branch_code" == 404 ]]; then
    repo_code="$(curl -sS -o /tmp/update-repository.json -w '%{http_code}' -H "$auth" "$api/repos/$owner/$repo")"
    [[ "$repo_code" == 200 ]] || { echo "Lecture du dépôt pour créer update-manifests échouée (HTTP $repo_code)." >&2; return 1; }
    default_branch="$(jq -r '.default_branch // empty' /tmp/update-repository.json)"
    test -n "$default_branch" || { echo 'Branche par défaut Gitea introuvable.' >&2; return 1; }
    create_payload="$(jq -n --arg name "$branch" --arg old "$default_branch" '{new_branch_name:$name,old_branch_name:$old}')"
    create_code="$(curl -sS -o /tmp/update-branch-create.json -w '%{http_code}' -X POST \
      -H "$auth" -H 'Content-Type: application/json' --data "$create_payload" "$api/repos/$owner/$repo/branches")"
    if [[ "$create_code" != 201 && "$create_code" != 409 ]]; then
      echo "Création de update-manifests échouée (HTTP $create_code)." >&2
      return 1
    fi
    branch_code="$(curl -sS -o /tmp/update-branch.json -w '%{http_code}' -H "$auth" "$branch_url")"
  fi
  [[ "$branch_code" == 200 ]] || { echo "Branche update-manifests indisponible (HTTP $branch_code)." >&2; return 1; }

  release_code="$(curl -sS -o /tmp/release-for-manifest.json -w '%{http_code}' -H "$auth" "$releases/tags/$TAG")"
  [[ "$release_code" == 200 ]] || { echo "Lecture du release pour le manifeste échouée (HTTP $release_code)." >&2; return 1; }
  download_url="$(jq -r --arg name "$UPDATE_ARTIFACT" '.assets[]? | select(.name == $name) | .browser_download_url // empty' /tmp/release-for-manifest.json | sed -n '1p')"
  test -n "$download_url" || { echo "Asset du manifeste absent du release : $UPDATE_ARTIFACT" >&2; return 1; }

  fragment_file="$(mktemp)"
  fragment_path=".staging/$TAG/$UPDATE_PLATFORM_KEY.json"
  jq -n --arg platform "$UPDATE_PLATFORM_KEY" --arg url "$download_url" --rawfile signature "$UPDATE_SIGNATURE_FILE" \
    '{platform:$platform,url:$url,signature:$signature}' > "$fragment_file"
  put_update_file "$fragment_path" "$fragment_file"
  rm -f "$fragment_file"

  fragment_dir="$(mktemp -d)"
  for target in linux-x86_64-appimage linux-x86_64-appimage-arch windows-x86_64-nsis; do
    content_file="$fragment_dir/$target.json"
    status="$(curl -sS -o /tmp/update-fragment.json -w '%{http_code}' -G -H "$auth" \
      --data-urlencode "ref=$branch" "$api/repos/$owner/$repo/contents/.staging/$TAG/$target.json")"
    if [[ "$status" != 200 ]]; then
      echo "Manifeste $release_channel en attente : signature $target absente (HTTP $status)."
      rm -rf "$fragment_dir"
      return 0
    fi
    jq -r '.content' /tmp/update-fragment.json | tr -d '\r\n' | base64 -d > "$content_file"
  done

  manifest_version="${TAG#v}"
  if [[ "$release_channel" == preview ]]; then
    manifest_name='latest-preview.json'
  else
    manifest_name='latest.json'
  fi
  manifest_notes="$(jq -r '.body // ""' /tmp/release-for-manifest.json)"
  manifest_date="$(jq -r '.published_at // .created_at // empty' /tmp/release-for-manifest.json)"
  test -n "$manifest_date" || manifest_date="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
  manifest_file="$(mktemp)"
  jq -s --arg version "$manifest_version" --arg notes "$manifest_notes" --arg pub_date "$manifest_date" \
    '{version:$version,notes:$notes,pub_date:$pub_date,platforms:(map({(.platform):{url:.url,signature:.signature}})|add)}' \
    "$fragment_dir/linux-x86_64-appimage.json" \
    "$fragment_dir/linux-x86_64-appimage-arch.json" \
    "$fragment_dir/windows-x86_64-nsis.json" > "$manifest_file"
  [[ "$(jq '.platforms | length' "$manifest_file")" == 3 ]] || { echo 'Le manifeste updater ne contient pas les trois plateformes.' >&2; return 1; }
  if put_latest_manifest "$manifest_name" "$manifest_file" "$manifest_version"; then
    echo "Manifeste $manifest_name publié pour le canal $release_channel ($TAG)."
  else
    manifest_status=$?
    if [[ "$manifest_status" != 2 ]]; then
      rm -f "$manifest_file"
      rm -rf "$fragment_dir"
      return "$manifest_status"
    fi
    echo "Manifeste $manifest_name plus récent déjà publié; $TAG conservé dans le release sans rétrograder le canal."
  fi
  rm -f "$manifest_file"
  rm -rf "$fragment_dir"
}

put_update_file() {
  local path="$1" source_file="$2" content status sha payload attempt
  content="$(base64 < "$source_file" | tr -d '\r\n')"
  for attempt in 1 2 3 4 5; do
    status="$(curl -sS -o /tmp/update-content-current.json -w '%{http_code}' -G -H "$auth" \
      --data-urlencode 'ref=update-manifests' "$api/repos/$owner/$repo/contents/$path")"
    case "$status" in
      200) sha="$(jq -r '.sha // empty' /tmp/update-content-current.json)" ;;
      404) sha='' ;;
      *) echo "Lecture du fichier update-manifests/$path échouée (HTTP $status)." >&2; return 1 ;;
    esac
    payload="$(jq -n --arg path "$path" --arg content "$content" --arg sha "$sha" \
      '{message:("ci: publier " + $path),content:$content,branch:"update-manifests"} + (if $sha == "" then {} else {sha:$sha} end)')"
    status="$(curl -sS -o /tmp/update-content-write.json -w '%{http_code}' -X PUT \
      -H "$auth" -H 'Content-Type: application/json' --data "$payload" \
      "$api/repos/$owner/$repo/contents/$path")"
    if [[ "$status" == 200 || "$status" == 201 ]]; then return 0; fi
    if [[ "$status" != 409 && "$status" != 422 ]]; then
      echo "Écriture update-manifests/$path échouée (HTTP $status)." >&2
      return 1
    fi
    sleep 1
  done
  echo "Conflit persistant lors de l'écriture update-manifests/$path." >&2
  return 1
}

put_latest_manifest() {
  local path="$1" source_file="$2" candidate_version="$3"
  local content status sha payload current_version newest attempt
  content="$(base64 < "$source_file" | tr -d '\r\n')"
  for attempt in 1 2 3 4 5; do
    status="$(curl -sS -o /tmp/update-latest-current.json -w '%{http_code}' -G -H "$auth" \
      --data-urlencode 'ref=update-manifests' "$api/repos/$owner/$repo/contents/$path")"
    case "$status" in
      200)
        sha="$(jq -r '.sha // empty' /tmp/update-latest-current.json)"
        current_version="$(jq -r '.content' /tmp/update-latest-current.json | tr -d '\r\n' | base64 -d | jq -r '.version // empty')"
        if [[ -n "$current_version" && "$current_version" != "$candidate_version" ]]; then
          newest="$(printf '%s\n%s\n' "$current_version" "$candidate_version" | sort -V | sed -n '$p')"
          [[ "$newest" == "$candidate_version" ]] || return 2
        fi
        ;;
      404) sha='' ;;
      *) echo "Lecture du manifeste $path échouée (HTTP $status)." >&2; return 1 ;;
    esac
    payload="$(jq -n --arg path "$path" --arg content "$content" --arg sha "$sha" \
      '{message:("ci: publier " + $path),content:$content,branch:"update-manifests"} + (if $sha == "" then {} else {sha:$sha} end)')"
    status="$(curl -sS -o /tmp/update-latest-write.json -w '%{http_code}' -X PUT \
      -H "$auth" -H 'Content-Type: application/json' --data "$payload" \
      "$api/repos/$owner/$repo/contents/$path")"
    if [[ "$status" == 200 || "$status" == 201 ]]; then return 0; fi
    if [[ "$status" != 409 && "$status" != 422 ]]; then
      echo "Écriture du manifeste $path échouée (HTTP $status)." >&2
      return 1
    fi
    sleep 1
  done
  echo "Conflit persistant lors de l'écriture du manifeste $path." >&2
  return 1
}

publish_update_manifest_fragment
