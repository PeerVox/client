//! Interface utilisateur (Iced 0.14). L'état (`state`) est pur et testable
//! sans rendu ; `app` contient la vue et le lanceur.
pub mod app;
pub mod state;
pub mod time;
pub use state::{Effect, Load, Msg, State};
