//! FluidStore's engine. The window and the command line only call [`app::App`].
//!
//! Every source is a [`source::Source`]: it says what it can do, which command to run, and how to
//! read the answer. It never runs anything itself, so each one is tested with made-up output in the
//! tool's layout.
pub mod addons;
pub mod android;
pub mod app;
pub mod assets;
pub mod auto;
pub mod catalog;
pub mod desktop;
pub mod fdroid;
pub mod flatpak;
pub mod fluid;
pub mod github;
pub mod hub;
pub mod info;
pub mod log;
pub mod merge;
pub mod phone;
pub mod picture;
pub mod polite;
pub mod publish;
pub mod reach;
pub mod run;
pub mod source;
pub mod sources;
pub mod store;
pub mod tools;
pub mod version;
pub mod web;
