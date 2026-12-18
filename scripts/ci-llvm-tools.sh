#!/usr/bin/env bash
# Expose sous leur nom non versionné les outils LLVM requis par cargo-xwin et
# aws-lc-sys (Debian/Ubuntu ne fournissent que clang-cl-14, llvm-ar-14, etc.).
# Usage : scripts/ci-llvm-tools.sh <dossier-de-liens>
set -euo pipefail
dir="$1"
mkdir -p "$dir"

find_tool() {
  local name="$1" cand
  command -v "$name" 2>/dev/null && return 0
  for cand in $(ls -d /usr/lib/llvm-*/bin 2>/dev/null | sort -rV); do
    [ -x "$cand/$name" ] && { echo "$cand/$name"; return 0; }
  done
  for cand in $(ls /usr/bin/"$name"-[0-9]* 2>/dev/null | sort -rV); do
    [ -x "$cand" ] && { echo "$cand"; return 0; }
  done
  return 1
}

for tool in ${LLVM_TOOLS:-lld-link llvm-ar llvm-lib llvm-rc nasm}; do
  src="$(find_tool "$tool")" || { echo "Outil manquant : $tool" >&2; exit 1; }
  ln -sf "$src" "$dir/$tool"
done

# clang-cl : même binaire que clang, qui bascule en mode cl selon argv[0].
if clangcl="$(find_tool clang-cl)"; then
  ln -sf "$clangcl" "$dir/clang-cl"
else
  clang="$(find_tool clang)" || { echo "Outil manquant : clang" >&2; exit 1; }
  ln -sf "$clang" "$dir/clang-cl"
fi
ls -l "$dir"
