#!/usr/bin/env bash
# Active sccache s'il est vérifié et démarre; le cache distant n'est jamais requis.
set -uo pipefail

backend=disabled
wrapper=false
if bash scripts/ci-install-sccache.sh; then
  if [[ -z "${AWS_ACCESS_KEY_ID:-}" || -z "${AWS_SECRET_ACCESS_KEY:-}" ]]; then
    echo 'Secrets Ceph absents; sccache utilisera son cache local.'
    export SCCACHE_BUCKET='' SCCACHE_ENDPOINT=''
    echo 'SCCACHE_BUCKET=' >> "$GITHUB_ENV"
    echo 'SCCACHE_ENDPOINT=' >> "$GITHUB_ENV"
  fi

  if sccache --start-server; then
    wrapper=true
    if [[ -n "${SCCACHE_BUCKET:-}" && -n "${AWS_ACCESS_KEY_ID:-}" && -n "${AWS_SECRET_ACCESS_KEY:-}" ]]; then
      backend=s3
    else
      backend=local
    fi
  else
    echo 'Démarrage sccache distant échoué; nouvelle tentative en cache local.' >&2
    sccache --stop-server >/dev/null 2>&1 || true
    export SCCACHE_BUCKET='' SCCACHE_ENDPOINT='' SCCACHE_S3_KEY_PREFIX=''
    echo 'SCCACHE_BUCKET=' >> "$GITHUB_ENV"
    echo 'SCCACHE_ENDPOINT=' >> "$GITHUB_ENV"
    echo 'SCCACHE_S3_KEY_PREFIX=' >> "$GITHUB_ENV"
    if sccache --start-server; then
      backend=local-fallback
      wrapper=true
    fi
  fi
fi

echo "SCCACHE_BACKEND=$backend" >> "$GITHUB_ENV"
if [[ "$wrapper" == true ]]; then
  echo 'SCCACHE_WRAPPER_ENABLED=true' >> "$GITHUB_ENV"
  echo 'RUSTC_WRAPPER=sccache' >> "$GITHUB_ENV"
else
  echo 'SCCACHE_WRAPPER_ENABLED=false' >> "$GITHUB_ENV"
  echo 'RUSTC_WRAPPER=' >> "$GITHUB_ENV"
  echo 'sccache indisponible; le build continuera sans cache.'
fi
echo "backend=$backend" >> "$GITHUB_OUTPUT"
if command -v sccache >/dev/null 2>&1; then sccache --show-stats || true; fi
