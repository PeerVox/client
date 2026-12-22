#!/usr/bin/env bash
# Firefox publie, WebKit s'abonne et joue comme l'application : on enregistre ce
# qui sort réellement, sur une sortie virtuelle (rien d'audible).
here=$(dirname "$(readlink -f "$0")")
base='http://127.0.0.1:1420/e2e/webkit-media/index.html'
module=$(pactl load-module module-null-sink sink_name=bs_bench) || exit 1
trap 'pactl unload-module "$module"' EXIT
PULSE_SINK=bs_bench "$here/${PEER:-firefox}.sh" "$base?role=pub&publish=audio&wait=45000" 50 >/tmp/bs-ff.log &
ff=$!
# Deux autres voix : une déjà là, une qui arrive en cours d'appel.
if [ "${MANY:-0}" = 1 ]; then
  PULSE_SINK=bs_bench "$here/${PEER:-firefox}.sh" "$base?role=pub&publish=audio,video&cam=canvas&wait=45000&codec=vp8&who=1" 50 >/dev/null &
  { [ "${PRESENT:-0}" = 1 ] || sleep 7; PULSE_SINK=bs_bench "$here/${PEER:-firefox}.sh" "$base?role=pub&publish=audio&wait=40000&who=2" 45 >/dev/null; } &
fi
[ "${PRESENT:-0}" = 1 ] && sleep 9
GST_DEBUG="${GST_DEBUG:-0}" GST_DEBUG_NO_COLOR=1 PULSE_SINK=bs_bench timeout 40 python3 "$here/run.py" "$base?role=sub&wait=14000&${1:-play=app}" 30 >/tmp/bs-wk.log 2>&1 &
wk=$!
for i in $(seq 1 100); do grep -q '^abonné\|^lecture par' /tmp/bs-wk.log 2>/dev/null && break; sleep 0.2; done
sleep ${DELAY:-0}; timeout 6 parec -d bs_bench.monitor --format=s16le --channels=1 --rate=48000 >/tmp/bs-rec.raw
wait
python3 -c 'import array; d=array.array("h", open("/tmp/bs-rec.raw","rb").read()); print("sortie réelle : crête", max(map(abs,d), default=0), "non nuls", sum(1 for v in d if abs(v)>100), "/", len(d))'
grep -E '^(piste voix|lecteurs|abonné|lecture|STATS B|signal|ÉCHEC|play)|rejection|window.error' /tmp/bs-wk.log | cut -c1-300
