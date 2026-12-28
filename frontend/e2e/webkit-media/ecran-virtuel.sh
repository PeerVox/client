#!/usr/bin/env bash
# Lance une commande sur un écran virtuel (KWin sans affichage) : aucune fenêtre ne
# s'ouvre sur le bureau, aucun focus n'est pris. Usage : ecran-virtuel.sh COMMANDE [ARGS…]
if [ -z "$BANC_DIR" ]; then
  # Bus, configuration et sockets à part : seul le son et PipeWire viennent de la session.
  BANC_DIR=$(mktemp -d /tmp/bs-ecran.XXXXXX); mkdir -m 700 "$BANC_DIR/run"
  for s in pipewire-0 pulse; do [ -e "$XDG_RUNTIME_DIR/$s" ] && ln -s "$XDG_RUNTIME_DIR/$s" "$BANC_DIR/run/$s"; done
  export BANC_DIR XDG_RUNTIME_DIR="$BANC_DIR/run" XDG_CONFIG_HOME="$BANC_DIR" XDG_CURRENT_DESKTOP=banc GIO_USE_VFS=local NO_AT_BRIDGE=1
  unset DISPLAY WAYLAND_DISPLAY
  dbus-run-session -- "$0" "$@"; code=$?
  rm -r "$BANC_DIR"
  exit "$code"
fi
dir="$BANC_DIR"
socket="banc-$$"
env -u DISPLAY -u WAYLAND_DISPLAY kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen \
  --no-global-shortcuts --socket "$socket" >"$dir/kwin.log" 2>&1 &
kwin=$!
for _ in $(seq 50); do [ -S "$XDG_RUNTIME_DIR/$socket" ] && break; sleep 0.1; done
code=1
if [ -S "$XDG_RUNTIME_DIR/$socket" ]; then
  env -u DISPLAY WAYLAND_DISPLAY="$socket" GDK_BACKEND=wayland BANC_VIRTUEL=1 "$@"; code=$?
else
  echo "écran virtuel indisponible" >&2; cat "$dir/kwin.log" >&2
fi
kill "$kwin"; wait "$kwin" 2>/dev/null
exit "$code"
