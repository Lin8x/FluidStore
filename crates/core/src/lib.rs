//! FluidStore's engine. The UI and the command line only call [`app::App`].
//!
//! Every source is a [`source::Source`]: it says what it can do, which command to run, and how to
//! read the answer. It never runs anything itself, so each one is tested with made-up output in the tool's layout.
pub mod app;
pub mod assets;
pub mod fluid;
pub mod merge;
pub mod run;
pub mod source;
pub mod sources;
pub mod version;
