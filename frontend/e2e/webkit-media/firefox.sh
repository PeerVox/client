#!/usr/bin/env bash
# L'« autre participant » : Firefox sans fenêtre, profil jetable, médias fictifs.
# Usage : firefox.sh URL [durée_s] ; les console.log de la page sortent sur stdout.
profile=$(mktemp -d /tmp/bs-ff.XXXXXX)
cat > "$profile/user.js" <<'PREFS'
user_pref("devtools.console.stdout.content", true);
user_pref("media.navigator.streams.fake", true);
user_pref("media.navigator.permission.disabled", true);
user_pref("media.peerconnection.ice.obfuscate_host_addresses", false);
user_pref("media.autoplay.default", 0);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
PREFS
timeout "${2:-40}" firefox --headless --no-remote --profile "$profile" "$1" 2>/dev/null
rm -r "$profile"
