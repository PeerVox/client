#!/usr/bin/env bash
# Installe le binaire officiel sccache v0.21.0 après validation du SHA-256 publié.
set -euo pipefail

version=v0.21.0
os="$(uname -s)"
arch="$(uname -m)"
case "$os/$arch" in
  Linux/x86_64)
    target=x86_64-unknown-linux-musl
    expected=178e37c0b0d48f8f95f72b6ea9e1f2c1327be93822dc98de36d25c851dc65c80
    ;;
  Linux/aarch64|Linux/arm64)
    target=aarch64-unknown-linux-musl
    expected=3665b29aa28a6bf40eb13cbc559a0597822d3cf6c868015de1dacd8372266918
    ;;
  Darwin/x86_64)
    target=x86_64-apple-darwin
    expected=6147262d206bc0ab3ceff0bae4abdcbc22e9e0ff9993aea1f1d56217b84157de
    ;;
  Darwin/arm64|Darwin/aarch64)
    target=aarch64-apple-darwin
    expected=64d017986906adbec6cadbae46d3c43ede9ce9a330c5a79fc4f00aaa80abecb1
    ;;
  MINGW64_NT-*/x86_64|MSYS_NT-*/x86_64)
    target=x86_64-pc-windows-msvc
    expected=70c0123db19dca4599c572908846b974c4e1a24525e34a311ce2c6476504ca22
    ;;
  MINGW64_NT-*/aarch64|MINGW64_NT-*/arm64|MSYS_NT-*/aarch64|MSYS_NT-*/arm64)
    target=aarch64-pc-windows-msvc
    expected=48c797c348701e6afd1f16df28edbfb16713163c08829608b14aae40c65c7b5c
    ;;
  *)
    echo "Plateforme non supportée par le binaire sccache épinglé : $os/$arch" >&2
    exit 1
    ;;
esac

archive="sccache-${version}-${target}.tar.gz"
release_url="https://github.com/mozilla/sccache/releases/download/${version}"
tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT
curl --proto '=https' --tlsv1.2 -fsSL "$release_url/$archive" -o "$tmp_dir/$archive"
published="$(curl --proto '=https' --tlsv1.2 -fsSL "$release_url/$archive.sha256" | awk '{print $1}')"
actual="$(sha256sum "$tmp_dir/$archive" | awk '{print $1}')"
[[ "$published" == "$expected" ]] || { echo 'Checksum publié inattendu pour sccache.' >&2; exit 1; }
[[ "$actual" == "$expected" ]] || { echo 'Checksum SHA-256 local invalide pour sccache.' >&2; exit 1; }
tar -xzf "$tmp_dir/$archive" -C "$tmp_dir"
install_dir="${CARGO_HOME:-$HOME/.cargo}/bin"
mkdir -p "$install_dir"
binary=sccache
[[ "$os" == MINGW64_NT-* || "$os" == MSYS_NT-* ]] && binary=sccache.exe
install -m 0755 "$tmp_dir/sccache-${version}-${target}/$binary" "$install_dir/$binary"
github_path="$install_dir"
if [[ "$os" == MINGW64_NT-* || "$os" == MSYS_NT-* ]] && command -v cygpath >/dev/null 2>&1; then
  github_path="$(cygpath -w "$install_dir")"
fi
echo "$github_path" >> "${GITHUB_PATH:-/dev/null}"
"$install_dir/$binary" --version
echo "sccache archive SHA-256 vérifié : $actual"
