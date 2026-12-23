#!/usr/bin/env bash
# Publie la release GitHub d'un tag puis, si les trois plateformes sont signées,
# le manifeste de mise à jour sur la branche `update-manifests`.
#
# Usage : gh-publish-release.sh <tag> <dossier_assets> <dossier_signatures>
# Env    : GH_TOKEN, GITHUB_REPOSITORY, GITHUB_SERVER_URL.
set -euo pipefail

TAG="${1:?tag requis}"
ASSETS="${2:?dossier assets requis}"
SIGNATURES="${3:?dossier signatures requis}"

if [[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+-rc\.[0-9]+$ ]]; then
  manifest=latest-preview.json
  flags=(--prerelease)
elif [[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  manifest=latest.json
  flags=()
else
  echo "Tag de release non pris en charge : $TAG" >&2
  exit 1
fi

# Jamais de remplacement : une release existante fait échouer le job.
gh release create "$TAG" "$ASSETS"/* --verify-tag --title "$TAG" --generate-notes "${flags[@]}"

for platform in linux-x86_64-appimage linux-x86_64-appimage-arch windows-x86_64-nsis; do
  if [[ ! -s "$SIGNATURES/$platform.sig" ]]; then
    echo "::warning::Signature $platform absente : manifeste $manifest non publié."
    exit 0
  fi
done

work="$(mktemp -d)"
if git ls-remote --exit-code --heads origin update-manifests >/dev/null; then
  git fetch --quiet origin update-manifests
  git worktree add --quiet "$work/tree" FETCH_HEAD
else
  git worktree add --quiet --detach "$work/tree"
  git -C "$work/tree" checkout --quiet --orphan update-manifests
  git -C "$work/tree" rm -rfq .
fi

version="${TAG#v}"
if [[ -s "$work/tree/$manifest" ]]; then
  current="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$work/tree/$manifest")"
  if [[ "$(printf '%s\n%s\n' "$current" "$version" | sort -V | tail -n1)" != "$version" ]]; then
    echo "Manifeste $manifest déjà en $current : $version ne le rétrograde pas."
    exit 0
  fi
fi

python3 - "$version" "$SIGNATURES" \
  "$GITHUB_SERVER_URL/$GITHUB_REPOSITORY/releases/download/$TAG" >"$work/tree/$manifest" <<'PY'
import datetime, json, pathlib, sys

version, signatures, base = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3]
platforms = {
    name: {
        "url": f"{base}/{(signatures / f'{name}.name').read_text().strip()}",
        "signature": (signatures / f"{name}.sig").read_text(),
    }
    for name in ("linux-x86_64-appimage", "linux-x86_64-appimage-arch", "windows-x86_64-nsis")
}
now = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
json.dump({"version": version, "notes": f"Backspace {version}", "pub_date": now, "platforms": platforms}, sys.stdout, indent=2)
PY
git -C "$work/tree" add "$manifest"
git -C "$work/tree" -c user.name='github-actions[bot]' \
  -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
  commit --quiet -m "ci: publier $manifest $version"
git -C "$work/tree" push --quiet origin HEAD:refs/heads/update-manifests
echo "Manifeste $manifest publié ($version)."
