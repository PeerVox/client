//! Raccourci PTT par xdg-desktop-portal en session Wayland Linux.

use std::str::FromStr;

use ashpd::desktop::global_shortcuts::{BindShortcutsOptions, GlobalShortcuts, NewShortcut};
use ashpd::desktop::CreateSessionOptions;
use futures_util::StreamExt;
use tauri::{async_runtime, AppHandle, Emitter};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
use tokio::sync::oneshot;

const SHORTCUT_ID: &str = "push-to-talk";

pub(crate) fn is_wayland_session(
    session_type: Option<&str>,
    wayland_display: Option<&str>,
) -> bool {
    session_type.is_some_and(|value| value.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|value| !value.is_empty())
}

/// Convertit l’accélérateur Tauri vers le format XDG (ex. CTRL+SHIFT+v).
/// Retourne None pour les touches dont le keysym XKB n’est pas défini ici.
pub(crate) fn portal_trigger(value: &str) -> Option<String> {
    let shortcut = Shortcut::from_str(value).ok()?;
    let mut parts = Vec::new();
    for (modifier, name) in [
        (Modifiers::CONTROL, "CTRL"),
        (Modifiers::ALT, "ALT"),
        (Modifiers::SHIFT, "SHIFT"),
        (Modifiers::SUPER, "LOGO"),
    ] {
        if shortcut.mods.contains(modifier) {
            parts.push(name.to_owned());
        }
    }
    parts.push(xkb_key(shortcut.key)?);
    Some(parts.join("+"))
}

fn xkb_key(key: Code) -> Option<String> {
    let key = key.to_string();
    if let Some(letter) = key.strip_prefix("Key").filter(|s| s.len() == 1) {
        return Some(letter.to_ascii_lowercase());
    }
    if let Some(digit) = key.strip_prefix("Digit").filter(|s| s.len() == 1) {
        return Some(digit.to_owned());
    }
    if let Some(digit) = key.strip_prefix("Numpad").filter(|s| s.len() == 1) {
        return Some(format!("KP_{digit}"));
    }
    if let Some(number) = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) {
        if (1..=24).contains(&number) {
            return Some(key);
        }
    }
    Some(
        match key.as_str() {
            "Backquote" => "grave",
            "Backslash" => "backslash",
            "BracketLeft" => "bracketleft",
            "BracketRight" => "bracketright",
            "Comma" => "comma",
            "Minus" => "minus",
            "Period" => "period",
            "Quote" => "apostrophe",
            "Semicolon" => "semicolon",
            "Slash" => "slash",
            "Backspace" => "BackSpace",
            "CapsLock" => "Caps_Lock",
            "Enter" => "Return",
            "Space" => "space",
            "Tab" => "Tab",
            "Delete" => "Delete",
            "End" => "End",
            "Home" => "Home",
            "Insert" => "Insert",
            "PageDown" => "Page_Down",
            "PageUp" => "Page_Up",
            "PrintScreen" => "Print",
            "ScrollLock" => "Scroll_Lock",
            "Pause" => "Pause",
            "ArrowDown" => "Down",
            "ArrowLeft" => "Left",
            "ArrowRight" => "Right",
            "ArrowUp" => "Up",
            "NumLock" => "Num_Lock",
            "Escape" => "Escape",
            "NumpadAdd" => "KP_Add",
            "NumpadDecimal" => "KP_Decimal",
            "NumpadDivide" => "KP_Divide",
            "NumpadEnter" => "KP_Enter",
            "NumpadEqual" => "KP_Equal",
            "NumpadMultiply" => "KP_Multiply",
            "NumpadSubtract" => "KP_Subtract",
            _ => return None,
        }
        .to_owned(),
    )
}

pub(crate) async fn register(
    app: AppHandle,
    trigger: String,
) -> Result<oneshot::Sender<()>, String> {
    let (ready_tx, ready_rx) = oneshot::channel();
    let (stop_tx, mut stop_rx) = oneshot::channel();
    let task = async_runtime::spawn(async move {
        let mut ready = Some(ready_tx);
        let portal = match GlobalShortcuts::new().await {
            Ok(portal) => portal,
            Err(error) => {
                let _ = ready.take().unwrap().send(Err(error.to_string()));
                return;
            }
        };
        let session = match portal.create_session(CreateSessionOptions::default()).await {
            Ok(session) => session,
            Err(error) => {
                let _ = ready.take().unwrap().send(Err(error.to_string()));
                return;
            }
        };
        let shortcut =
            NewShortcut::new(SHORTCUT_ID, "Push-to-talk").preferred_trigger(Some(trigger.as_str()));
        let bound = match portal
            .bind_shortcuts(&session, &[shortcut], None, BindShortcutsOptions::default())
            .await
        {
            Ok(request) => match request.response() {
                Ok(bound) => bound,
                Err(error) => {
                    let _ = ready.take().unwrap().send(Err(error.to_string()));
                    return;
                }
            },
            Err(error) => {
                let _ = ready.take().unwrap().send(Err(error.to_string()));
                return;
            }
        };
        if !bound
            .shortcuts()
            .iter()
            .any(|item| item.id() == SHORTCUT_ID)
        {
            let _ = ready
                .take()
                .unwrap()
                .send(Err("le portail n’a lié aucun raccourci".to_owned()));
            return;
        }
        let mut activated = match portal.receive_activated().await {
            Ok(stream) => stream,
            Err(error) => {
                let _ = ready.take().unwrap().send(Err(error.to_string()));
                return;
            }
        };
        let mut deactivated = match portal.receive_deactivated().await {
            Ok(stream) => stream,
            Err(error) => {
                let _ = ready.take().unwrap().send(Err(error.to_string()));
                return;
            }
        };
        let _ = ready.take().unwrap().send(Ok(()));
        loop {
            tokio::select! {
                _ = &mut stop_rx => break,
                event = activated.next() => match event {
                    Some(event) if event.shortcut_id() == SHORTCUT_ID => emit_ptt(&app, true),
                    Some(_) => {},
                    None => break,
                },
                event = deactivated.next() => match event {
                    Some(event) if event.shortcut_id() == SHORTCUT_ID => emit_ptt(&app, false),
                    Some(_) => {},
                    None => break,
                },
            }
        }
        let _ = session.close().await;
    });
    drop(task);
    ready_rx
        .await
        .map_err(|_| "tâche du portail arrêtée".to_owned())??;
    Ok(stop_tx)
}

pub(crate) fn emit_fallback(app: &AppHandle, detail: &str) {
    let _ = app.emit(
        "peervox://keybind-hook-error",
        serde_json::json!({ "message": detail }),
    );
}

fn emit_ptt(app: &AppHandle, pressed: bool) {
    let _ = app.emit(
        "peervox://keybind-action",
        serde_json::json!({ "actionId": "pushToTalk", "pressed": pressed }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_wayland_from_either_session_variable() {
        assert!(is_wayland_session(Some("wayland"), None));
        assert!(is_wayland_session(Some("x11"), Some("wayland-0")));
        assert!(!is_wayland_session(Some("x11"), None));
        assert!(!is_wayland_session(None, Some("")));
        assert!(!is_wayland_session(None, None));
    }

    #[test]
    fn converts_shortcuts_to_xdg_trigger_syntax() {
        assert_eq!(
            portal_trigger("Ctrl+Shift+KeyV").as_deref(),
            Some("CTRL+SHIFT+v")
        );
        assert_eq!(
            portal_trigger("Super+Alt+F12").as_deref(),
            Some("ALT+LOGO+F12")
        );
        assert_eq!(portal_trigger("NumpadAdd").as_deref(), Some("KP_Add"));
        assert_eq!(portal_trigger("Ctrl+Bogus").as_deref(), None);
    }
}
