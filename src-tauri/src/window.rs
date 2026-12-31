use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, Monitor, PhysicalPosition, PhysicalSize, WebviewWindow, WindowEvent,
};
#[cfg(target_os = "macos")]
use tauri::{CloseRequestApi, Runtime, Window};
use tokio::{sync::mpsc, time::timeout};

const MIN_WIDTH_LOGICAL: f64 = 768.0;
const MIN_HEIGHT_LOGICAL: f64 = 480.0;
const MAX_SIZE_LOGICAL: f64 = 16_384.0;
const SAVE_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct WindowGeometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale_factor: f64,
}

#[derive(Clone, Copy, Debug)]
struct MonitorArea {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale_factor: f64,
}

fn clamp_to_work_area(
    saved: WindowGeometry,
    area: MonitorArea,
    min_width_logical: f64,
    min_height_logical: f64,
) -> WindowGeometry {
    let target_scale = valid_scale(area.scale_factor);
    let saved_scale = valid_scale(saved.scale_factor);
    let max_width = area.width.max(1);
    let max_height = area.height.max(1);
    let min_width = ((min_width_logical * target_scale).round() as u32).max(1);
    let min_height = ((min_height_logical * target_scale).round() as u32).max(1);
    let desired_width = ((saved.width as f64 / saved_scale * target_scale).round() as u32).max(1);
    let desired_height = ((saved.height as f64 / saved_scale * target_scale).round() as u32).max(1);
    let width = desired_width.clamp(min_width.min(max_width), max_width);
    let height = desired_height.clamp(min_height.min(max_height), max_height);
    let max_x = i64::from(area.x) + i64::from(area.width) - i64::from(width);
    let max_y = i64::from(area.y) + i64::from(area.height) - i64::from(height);

    WindowGeometry {
        x: i64::from(saved.x).clamp(i64::from(area.x), max_x.max(i64::from(area.x))) as i32,
        y: i64::from(saved.y).clamp(i64::from(area.y), max_y.max(i64::from(area.y))) as i32,
        width,
        height,
        scale_factor: target_scale,
    }
}

fn valid_scale(scale_factor: f64) -> f64 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

fn monitor_area(monitor: &Monitor) -> MonitorArea {
    let work_area = monitor.work_area();
    MonitorArea {
        x: work_area.position.x,
        y: work_area.position.y,
        width: work_area.size.width,
        height: work_area.size.height,
        scale_factor: monitor.scale_factor(),
    }
}

fn write_geometry(path: &Path, geometry: WindowGeometry) -> std::io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| std::io::Error::other("chemin de fenêtre invalide"))?;
    fs::create_dir_all(parent)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(std::io::Error::other)?
        .as_nanos();
    let temp_path = path.with_extension(format!("tmp-{}-{nonce}", std::process::id()));
    fs::write(
        &temp_path,
        serde_json::to_vec(&geometry).map_err(std::io::Error::other)?,
    )?;
    fs::rename(temp_path, path)
}

fn read_geometry(path: &Path) -> std::io::Result<Option<WindowGeometry>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(std::io::Error::other),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn current_geometry(window: &WebviewWindow) -> Result<Option<WindowGeometry>, String> {
    if window.is_fullscreen().map_err(|error| error.to_string())?
        || window.is_maximized().map_err(|error| error.to_string())?
    {
        return Ok(None);
    }
    let position = window.outer_position().map_err(|error| error.to_string())?;
    let size = window.inner_size().map_err(|error| error.to_string())?;
    let scale_factor = window.scale_factor().map_err(|error| error.to_string())?;
    Ok(Some(WindowGeometry {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
        scale_factor,
    }))
}

pub(crate) fn restore(window: &WebviewWindow, path: &Path) -> Result<(), String> {
    let saved = read_geometry(path)
        .map_err(|error| error.to_string())?
        .filter(|geometry| geometry.width > 0 && geometry.height > 0);
    let Some(saved) = saved else {
        return Ok(());
    };

    let monitor = window
        .monitor_from_point(f64::from(saved.x), f64::from(saved.y))
        .map_err(|error| error.to_string())?
        .or(window
            .primary_monitor()
            .map_err(|error| error.to_string())?);
    let Some(monitor) = monitor else {
        return Ok(());
    };
    let geometry = clamp_to_work_area(
        saved,
        monitor_area(&monitor),
        MIN_WIDTH_LOGICAL,
        MIN_HEIGHT_LOGICAL,
    );
    window
        .set_size(PhysicalSize::new(geometry.width, geometry.height))
        .map_err(|error| error.to_string())?;
    window
        .set_position(PhysicalPosition::new(geometry.x, geometry.y))
        .map_err(|error| error.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SaveRequest {
    Debounced,
    Flush,
}

pub(crate) fn watch_geometry(window: WebviewWindow, path: PathBuf) {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    window.on_window_event(move |event| {
        let request = match event {
            WindowEvent::Moved(_) | WindowEvent::Resized(_) => Some(SaveRequest::Debounced),
            WindowEvent::CloseRequested { .. } => Some(SaveRequest::Flush),
            _ => None,
        };
        if let Some(request) = request {
            let _ = sender.send(request);
        }
    });

    tauri::async_runtime::spawn(async move {
        while let Some(mut request) = receiver.recv().await {
            if request == SaveRequest::Debounced {
                loop {
                    match timeout(SAVE_DEBOUNCE, receiver.recv()).await {
                        Ok(Some(next)) => request = next,
                        Ok(None) => return,
                        Err(_) => break,
                    }
                    if request == SaveRequest::Flush {
                        break;
                    }
                }
            }
            if let Ok(Some(geometry)) = current_geometry(&window) {
                let path = path.clone();
                let _ = tauri::async_runtime::spawn_blocking(move || {
                    let _ = write_geometry(&path, geometry);
                })
                .await;
            }
        }
    });
}

pub(crate) fn watch_maximize_state(app: AppHandle, window: WebviewWindow) {
    let initially_maximized = window.is_maximized().unwrap_or(false);
    let last_state = Arc::new(AtomicBool::new(initially_maximized));
    let observed_window = window.clone();
    window.on_window_event(move |event| {
        if !matches!(event, WindowEvent::Resized(_) | WindowEvent::Moved(_)) {
            return;
        }
        let Ok(maximized) = observed_window.is_maximized() else {
            return;
        };
        if last_state.swap(maximized, Ordering::Relaxed) != maximized {
            let _ = app.emit("peervox://window-maximized", maximized);
        }
    });
}

/// Cmd+W masque la fenêtre macOS sans arrêter la session. Une fenêtre en
/// plein écran quitte d'abord son Space avant d'être masquée.
#[cfg(target_os = "macos")]
pub(crate) fn close_requested<R: Runtime>(window: &Window<R>, api: &CloseRequestApi) {
    api.prevent_close();
    if !window.is_fullscreen().unwrap_or(false) {
        let _ = window.hide();
        return;
    }
    if window.set_fullscreen(false).is_err() {
        return;
    }
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        let exited = timeout(Duration::from_secs(5), async {
            loop {
                if !window.is_fullscreen().unwrap_or(true) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .is_ok();
        if exited {
            let _ = window.hide();
        }
    });
}

/// Révèle une fenêtre masquée ou réduite et lui donne le focus (activation Dock sous
/// macOS, seconde instance, clic sur notification, commande `window_focus`).
pub(crate) fn reveal(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(desktop)]
    if window.is_minimized().map_err(|error| error.to_string())? {
        window.unminimize().map_err(|error| error.to_string())?;
    }
    if !window.is_visible().map_err(|error| error.to_string())? {
        window.show().map_err(|error| error.to_string())?;
    }
    window.set_focus().map_err(|error| error.to_string())
}

/// Conserve les traffic lights natifs sur macOS. Windows et Linux gardent la fenêtre
/// sans décorations système et utilisent la barre custom du frontend.
#[cfg(desktop)]
pub(crate) fn configure_native_decorations(window: &WebviewWindow) -> Result<(), String> {
    window
        .set_decorations(cfg!(target_os = "macos"))
        .map_err(|error| error.to_string())
}

pub(crate) fn set_size(window: &WebviewWindow, width: f64, height: f64) -> Result<(), String> {
    if !width.is_finite()
        || !height.is_finite()
        || !(MIN_WIDTH_LOGICAL..=MAX_SIZE_LOGICAL).contains(&width)
        || !(MIN_HEIGHT_LOGICAL..=MAX_SIZE_LOGICAL).contains(&height)
    {
        return Err("dimensions de fenêtre hors limites".into());
    }
    let monitor = window
        .current_monitor()
        .map_err(|error| error.to_string())?
        .or(window
            .primary_monitor()
            .map_err(|error| error.to_string())?)
        .ok_or_else(|| "moniteur courant introuvable".to_owned())?;
    let position = window.outer_position().map_err(|error| error.to_string())?;
    let scale_factor = valid_scale(window.scale_factor().map_err(|error| error.to_string())?);
    let geometry = clamp_to_work_area(
        WindowGeometry {
            x: position.x,
            y: position.y,
            width: (width * scale_factor).round() as u32,
            height: (height * scale_factor).round() as u32,
            scale_factor,
        },
        monitor_area(&monitor),
        MIN_WIDTH_LOGICAL,
        MIN_HEIGHT_LOGICAL,
    );
    window
        .set_size(PhysicalSize::new(geometry.width, geometry.height))
        .map_err(|error| error.to_string())?;
    window
        .set_position(PhysicalPosition::new(geometry.x, geometry.y))
        .map_err(|error| error.to_string())
}

pub(crate) fn set_position(window: &WebviewWindow, x: i32, y: i32) -> Result<(), String> {
    let monitor = window
        .monitor_from_point(f64::from(x), f64::from(y))
        .map_err(|error| error.to_string())?
        .or(window
            .current_monitor()
            .map_err(|error| error.to_string())?)
        .or(window
            .primary_monitor()
            .map_err(|error| error.to_string())?)
        .ok_or_else(|| "moniteur cible introuvable".to_owned())?;
    let size = window.inner_size().map_err(|error| error.to_string())?;
    let scale_factor = valid_scale(window.scale_factor().map_err(|error| error.to_string())?);
    let geometry = clamp_to_work_area(
        WindowGeometry {
            x,
            y,
            width: size.width,
            height: size.height,
            scale_factor,
        },
        monitor_area(&monitor),
        MIN_WIDTH_LOGICAL,
        MIN_HEIGHT_LOGICAL,
    );
    window
        .set_position(PhysicalPosition::new(geometry.x, geometry.y))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{clamp_to_work_area, read_geometry, write_geometry, MonitorArea, WindowGeometry};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn restauration_clamp_taille_et_position_dans_un_moniteur_plus_petit() {
        let saved = WindowGeometry {
            x: -1800,
            y: 1200,
            width: 1800,
            height: 1000,
            scale_factor: 1.0,
        };
        let area = MonitorArea {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
            scale_factor: 1.0,
        };

        let restored = clamp_to_work_area(saved, area, 768.0, 480.0);

        assert_eq!(restored.x, 0);
        assert_eq!(restored.y, 0);
        assert_eq!(restored.width, 1280);
        assert_eq!(restored.height, 720);
    }

    #[test]
    fn restauration_convertit_la_taille_entre_facteurs_d_echelle() {
        let saved = WindowGeometry {
            x: 0,
            y: 0,
            width: 1600,
            height: 1000,
            scale_factor: 2.0,
        };
        let area = MonitorArea {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
        };

        let restored = clamp_to_work_area(saved, area, 768.0, 480.0);

        assert_eq!(restored.x, 1920);
        assert_eq!(restored.width, 800);
        assert_eq!(restored.height, 500);
        assert_eq!(restored.scale_factor, 1.0);
    }

    #[test]
    fn persistance_geometry_aller_retour() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "backspace-window-state-{}-{nonce}.json",
            std::process::id()
        ));
        let geometry = WindowGeometry {
            x: -900,
            y: 40,
            width: 1440,
            height: 900,
            scale_factor: 1.5,
        };

        write_geometry(&path, geometry).unwrap();
        assert_eq!(read_geometry(&path).unwrap(), Some(geometry));
        std::fs::remove_file(path).unwrap();
    }
}
