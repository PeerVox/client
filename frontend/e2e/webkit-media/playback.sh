#!/usr/bin/env bash
# Mesure la sortie réelle de WebKitGTK sur une sortie virtuelle (rien d'audible).
here=$(dirname "$(readlink -f "$0")")
module=$(pactl load-module module-null-sink sink_name=bs_bench) || exit 1
trap 'pactl unload-module "$module"' EXIT
for mode in ${MODES:-local app webaudio element}; do
  raw=$(mktemp /tmp/bs-rec.XXXXXX)
  PULSE_SINK=bs_bench timeout 30 python3 "$here/run.py" "http://127.0.0.1:1420/e2e/webkit-media/playback.html?mode=$mode" 20 >"$raw.log" 2>&1 &
  run=$!
  timeout 7 parec -d bs_bench.monitor --format=s16le --channels=1 --rate=48000 >"$raw"
  wait $run
  python3 -c 'import array,sys; d=array.array("h", open(sys.argv[1],"rb").read()); print(sys.argv[2], "crête", max(map(abs,d), default=0), "non nuls", sum(1 for v in d if abs(v)>100))' "$raw" "$mode"
  grep -E '^(contexte|LECTURE|ÉCHEC|play)' "$raw.log" | tr '\n' ' '; echo
  rm "$raw" "$raw.log"
done
