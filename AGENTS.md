# Notes for coding agents

* FluidStore finds, installs, updates and removes apps from many sources. Everything goes through
  `App::call` in `crates/core/src/app.rs`, one JSON command at a time. `docs/architecture.md` says more.
* A source is one entry in `crates/core/src/sources.rs` plus a reader for its output, with a test on
  made-up output in the tool's real layout. Then add it to `docs/integrations.md`.
* Commands are lists of arguments, never shell lines. Names go through `check_id` first.
* Never install, update or remove real packages to test something. `fluidstore` only shows the
  command unless `--yes` is given.
* Screens are built only after the maintainer approves the mockup in `mockups/store/`. Run
  `scripts/mockup-status.sh` before using it as a reference.
* No macOS or iOS for now.
* Check your work with `scripts/lint.sh` and `scripts/test.sh`. Commits follow Conventional Commits
  and go straight to `main`.
