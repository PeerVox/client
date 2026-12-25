//! Ouvre une vraie page WebKitGTK et y crée une connexion avec une URL TURN valide
//! (`?transport=udp`), refusée à tort par certaines versions (bug WebKit 320931).
//! Écrit le verdict en JSON sur la sortie standard.
//!
//! Compilé par `xtask arch-appimage` avec `rustc` seul : quelques fonctions C déclarées ici
//! évitent de compiler toutes les liaisons GTK pour un test de vingt lignes.

use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
use std::ptr::{null, null_mut};

type Ptr = *mut c_void;

#[link(name = "gtk-3")]
#[link(name = "gobject-2.0")]
#[link(name = "glib-2.0")]
#[link(name = "webkit2gtk-4.1")]
#[link(name = "javascriptcoregtk-4.1")]
extern "C" {
    fn gtk_init(argc: *mut c_int, argv: Ptr);
    fn gtk_window_new(kind: c_int) -> Ptr;
    fn gtk_container_add(container: Ptr, child: Ptr);
    fn gtk_widget_show_all(widget: Ptr);
    fn gtk_main();
    fn gtk_main_quit();
    fn g_timeout_add_seconds(
        seconds: c_uint,
        action: extern "C" fn(Ptr) -> c_int,
        data: Ptr,
    ) -> c_uint;
    fn g_signal_connect_data(
        object: Ptr,
        signal: *const c_char,
        handler: *const c_void,
        data: Ptr,
        destroy: *const c_void,
        flags: c_int,
    ) -> u64;
    fn webkit_web_view_new() -> Ptr;
    fn webkit_web_view_load_html(view: Ptr, html: *const c_char, base: *const c_char);
    fn webkit_web_view_evaluate_javascript(
        view: Ptr,
        script: *const c_char,
        length: isize,
        world: *const c_char,
        source: *const c_char,
        cancellable: Ptr,
        done: extern "C" fn(Ptr, Ptr, Ptr),
        data: Ptr,
    );
    fn webkit_web_view_evaluate_javascript_finish(view: Ptr, result: Ptr, error: *mut Ptr) -> Ptr;
    fn jsc_value_to_string(value: Ptr) -> *mut c_char;
}

const LOAD_FINISHED: c_int = 3;
const TIMEOUT_SECONDS: c_uint = 10;
const SCRIPT: &CStr = c"(() => {
  try {
    const pc = new RTCPeerConnection({iceServers: [{
      username: 'test', credential: 'test',
      urls: ['turn:turn.example.invalid:3478?transport=udp']
    }]});
    pc.close();
    return JSON.stringify({status: 'accepted'});
  } catch (error) {
    return JSON.stringify({status: 'rejected', name: error.name, message: error.message});
  }
})()";

extern "C" fn finished(view: Ptr, result: Ptr, _data: Ptr) {
    // SAFETY: GTK appelle cette fonction sur son fil, avec la vue et le résultat vivants.
    unsafe {
        let value = webkit_web_view_evaluate_javascript_finish(view, result, null_mut());
        if value.is_null() {
            println!("{{\"status\":\"harness-error\"}}");
        } else {
            println!(
                "{}",
                CStr::from_ptr(jsc_value_to_string(value)).to_string_lossy()
            );
        }
        gtk_main_quit();
    }
}

extern "C" fn loaded(view: Ptr, event: c_int, _data: Ptr) {
    if event == LOAD_FINISHED {
        // SAFETY: `view` est la vue émettrice ; le script est une constante terminée par zéro.
        unsafe {
            webkit_web_view_evaluate_javascript(
                view,
                SCRIPT.as_ptr(),
                -1,
                null(),
                null(),
                null_mut(),
                finished,
                null_mut(),
            );
        }
    }
}

extern "C" fn give_up(_data: Ptr) -> c_int {
    println!("{{\"status\":\"timeout\"}}");
    std::process::exit(0);
}

fn main() {
    // SAFETY: séquence GTK habituelle, sur un seul fil ; les objets vivent jusqu'à la sortie.
    unsafe {
        gtk_init(null_mut(), null_mut());
        let window = gtk_window_new(0);
        let view = webkit_web_view_new();
        gtk_container_add(window, view);
        g_signal_connect_data(
            view,
            c"load-changed".as_ptr(),
            loaded as *const c_void,
            null_mut(),
            null(),
            0,
        );
        gtk_widget_show_all(window);
        g_timeout_add_seconds(TIMEOUT_SECONDS, give_up, null_mut());
        webkit_web_view_load_html(
            view,
            c"<!doctype html><title>TURN</title>".as_ptr(),
            c"https://localhost/".as_ptr(),
        );
        gtk_main();
    }
}
