# Notes for coding agents

* FluidStore finds, installs, updates and removes apps from many sources. Everything goes through
  `App::call` in `crates/core/src/app.rs`, one JSON command at a time. `docs/architecture.md` says more.
* A source is one entry in `crates/core/src/sources.rs` plus a reader for its output, with a test on
  made-up output in the tool's real layout. Then add it to `docs/integrations.md`.
* Commands are lists of arguments, never shell lines. Names go through `check_id` first.
* Try real changes only in a container: `BOX_ARGS=--privileged scripts/box.sh scripts/try-installs.sh`.
  Never install, update or remove packages on the computer itself. `fluidstore` only shows the
  command unless `--yes` is given.
* The screens are plain JavaScript in `web/app/`, reached through `window.__TAURI__`. New or reworked
  screens start in the mockup (`mockups/store/`) and need the maintainer's approval first.
* Signing keys exist (`docs/release-key.asc`, the updater key in `tauri.conf.json`). Never replace them.
* No macOS or iOS for now.
* Check your work with `scripts/lint.sh` and `scripts/test.sh`. Commits follow Conventional Commits
  and go straight to `main`.
