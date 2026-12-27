#!/usr/bin/env python3
"""Charge le banc média dans le WebKitGTK système (mêmes bibliothèques que Tauri).

Usage : run.py URL [délai_s]. Code retour : 0 = page terminée, 2 = WebProcess mort,
3 = délai dépassé.
"""
import os
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

# Une fenêtre sur le bureau volerait le focus : passer par ecran-virtuel.sh.
if not (os.environ.get("BANC_VIRTUEL") or os.environ.get("BANC_FENETRE")):
    sys.exit("run.py : à lancer par ecran-virtuel.sh (ou BANC_FENETRE=1 pour voir la fenêtre)")
url = sys.argv[1]
limit = int(sys.argv[2]) if len(sys.argv) > 2 else 60
status = {"code": 3}


def finish(code):
    status["code"] = code
    Gtk.main_quit()


manager = WebKit2.UserContentManager()
manager.register_script_message_handler("log")


def on_log(_manager, result):
    text = result.get_js_value().to_string()
    print(text, flush=True)
    if text == "GESTE":  # getDisplayMedia exige un geste : un script de l'hôte en tient lieu
        view.evaluate_javascript("window.geste()", -1, None, None, None, None)
    if text == "FIN":
        finish(0)


manager.connect("script-message-received::log", on_log)
view = WebKit2.WebView(
    user_content_manager=manager,
    website_policies=WebKit2.WebsitePolicies(autoplay=WebKit2.AutoplayPolicy.ALLOW),
)
settings = view.get_settings()
for name in ("enable-webrtc", "enable-media-stream", "enable-webaudio",
             "enable-write-console-messages-to-stdout"):
    settings.set_property(name, True)
def on_permission(_view, request):
    # DENY_DEVICE_INFO=1 reproduit le shell Tauri, qui refuse PermissionKind::Other.
    if os.environ.get("DENY_DEVICE_INFO") and isinstance(request, WebKit2.DeviceInfoPermissionRequest):
        request.deny()
    else:
        request.allow()
    return True


view.connect("permission-request", on_permission)
view.connect("web-process-terminated", lambda _v, reason: (print("WEBPROCESS MORT", reason.value_nick), finish(2)))
window = Gtk.Window(title="Banc média Backspace")
window.set_default_size(480, 320)
window.add(view)
window.connect("destroy", lambda _w: finish(3))
window.show_all()
view.load_uri(url)
GLib.timeout_add_seconds(limit, lambda: finish(3))
Gtk.main()
sys.exit(status["code"])
