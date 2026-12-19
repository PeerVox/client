#!/usr/bin/env bash
# Lance une commande Cargo avec sccache si disponible. Si le backend distant ou
# le wrapper échoue, retente en cache local, puis sans wrapper. Le cache ne doit
# jamais empêcher les quality gates ni la production de l'exécutable RC.
set -uo pipefail

if (($# == 0)); then
  echo 'Usage: ci-cargo-sccache-fallback.sh <commande cargo et arguments>' >&2
  exit 2
fi

record_backend() {
  local backend="$1"
  if [[ -n "${GITHUB_OUTPUT:-}" ]]; then
    echo "backend=$backend" >> "$GITHUB_OUTPUT"
  fi
  if [[ -n "${GITHUB_ENV:-}" ]]; then
    echo "SCCACHE_BACKEND=$backend" >> "$GITHUB_ENV"
    if [[ "$backend" == local-fallback || "$backend" == disabled ]]; then
      echo 'SCCACHE_BUCKET=' >> "$GITHUB_ENV"
      echo 'SCCACHE_ENDPOINT=' >> "$GITHUB_ENV"
      echo 'SCCACHE_S3_KEY_PREFIX=' >> "$GITHUB_ENV"
      if [[ "$backend" == local-fallback ]]; then
        echo 'SCCACHE_WRAPPER_ENABLED=true' >> "$GITHUB_ENV"
      else
        echo 'SCCACHE_WRAPPER_ENABLED=false' >> "$GITHUB_ENV"
      fi
    fi
  fi
}

show_stats() {
  if command -v sccache >/dev/null 2>&1; then
    sccache --show-stats || true
  fi
}

run_direct() {
  RUSTC_WRAPPER= "$@"
  return $?
}

if [[ "${SCCACHE_WRAPPER_ENABLED:-false}" != true ]] || ! command -v sccache >/dev/null 2>&1; then
  echo 'sccache indisponible; commande Cargo exécutée sans wrapper.' >&2
  record_backend disabled
  run_direct "$@"
  status=$?
  show_stats
  exit "$status"
fi

RUSTC_WRAPPER=sccache "$@"
status=$?
show_stats
if ((status == 0)); then
  if [[ -n "${SCCACHE_BUCKET:-}" ]]; then record_backend s3; else record_backend local; fi
  exit 0
fi

echo "Commande Cargo en échec avec sccache (code $status); repli vers le cache local." >&2
sccache --stop-server >/dev/null 2>&1 || true
export SCCACHE_BUCKET=''
export SCCACHE_ENDPOINT=''
export SCCACHE_S3_KEY_PREFIX=''
record_backend local-fallback

if sccache --start-server >/dev/null 2>&1; then
  RUSTC_WRAPPER=sccache "$@"
  status=$?
  show_stats
  if ((status == 0)); then
    exit 0
  fi
  echo "Commande Cargo en échec avec sccache local (code $status); dernier essai sans cache." >&2
  sccache --stop-server >/dev/null 2>&1 || true
fi

run_direct "$@"
status=$?
show_stats
exit "$status"
