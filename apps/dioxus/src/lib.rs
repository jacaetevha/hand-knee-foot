//! Meldfelt: the Dioxus desktop app for scoring Hand & Foot and Hand, Knee & Foot.
//! All scoring, validation and saving lives in `meldfelt-core`; this crate only
//! holds UI state and renders what the core returns.

pub mod app;
pub mod components;
pub mod exchange;
pub mod menu;
pub mod model;
pub mod opener;
pub mod os;
pub mod routes;
pub mod screens;
#[cfg(test)]
mod snapshots;
pub mod state;
#[cfg(test)]
pub(crate) mod testing;
pub mod theme;
