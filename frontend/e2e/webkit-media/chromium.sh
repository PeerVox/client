#!/usr/bin/env bash
# L'autre participant sous Chromium (comme le client Electron) : sans fenêtre,
# profil jetable, médias fictifs. Usage : chromium.sh URL [durée_s]
bin=$(ls -d "$HOME"/.cache/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell | tail -1)
profile=$(mktemp -d /tmp/bs-cr.XXXXXX)
timeout "${2:-40}" "$bin" --user-data-dir="$profile" --use-fake-device-for-media-stream \
  --use-fake-ui-for-media-stream --autoplay-policy=no-user-gesture-required --mute-audio \
  --disable-features=WebRtcHideLocalIpsWithMdns --enable-logging=stderr --remote-debugging-port=0 "$1" 2>&1 |
  grep --line-buffered CONSOLE
rm -r "$profile"
