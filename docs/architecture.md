# Architecture

* `crates/core`: the engine, with no window.
  * `source.rs` is the interface every source follows. A source says what it can do, gives the command to run, and reads the answer. It never runs anything itself. `sources.rs` holds the ones that work through a command-line tool.
  * `catalog.rs` reads Flathub's public catalog. On Windows it describes the apps in `windows.json`, which maps them to WinGet.
  * `fluid.rs`, `github.rs` and `assets.rs` install apps from releases: pick the right file, check it, swap it in one step. Fluid apps must be signed by their own key (`crates/core/keys`).
  * `desktop.rs` reads the Linux app menu, `flatpak.rs` handles permissions and remotes, `info.rs` reads what a tool says about one package.
  * `tools.rs` and `cli.json` are the well-known command line tools, with their name in every package manager.
  * `addons.rs` is the KDE Store and GNOME extensions. It unpacks into the person's own folders and writes down what it put there.
  * `fdroid.rs` and `android.rs` are Android apps through Waydroid: any number of F-Droid repositories, and Google Play inside Android.
  * `picture.rs` finishes a website's icon so it fills its rounded square. The ones in `web/app/sites` were made with `cargo run -p fluidstore-core --example icons <from> <to>`.
  * `auto.rs` is automatic updates. A systemd user timer or the Windows Task Scheduler starts the app with `--background`, which looks once without a window and ends. It never asks for a password.
  * `merge.rs` joins copies of the same app. npm, Cargo, pipx and Docker packages are never joined with others, because anyone can publish there under any name.
  * `run.rs` starts commands and downloads, with progress, live output, time limits and the system's permission prompt. Updates of several administrator sources run as one fixed script, so there is one password prompt. `store.rs` keeps settings and history in one file.
  * `app.rs` is the one door in: `App::call(command, json)` for questions and `App::job(json, progress)` for changes.
* `crates/cli`: the `fluidstore` command.
* `apps/desktop/src-tauri`: the window (Tauri 2). It only passes calls through, shows local icons and updates FluidStore itself.
* `web/app`: the screens, in plain JavaScript with no build step. `core.js` (what is known), `themes.js` (colors), `views.js` and `pages.js` (what is shown), `actions.js` (what buttons do).
* `mockups/store`: the approved design.

Sources are asked at the same time, eight at once. One that fails is reported next to the results of the others. Changes run one at a time per tool.

## Tests

* `scripts/test.sh`: the engine with made-up answers, and every screen in Chrome with a stand-in engine (`web/tests`).
* `scripts/try-installs.sh` and `.ps1`: real installs, updates and removals, only in a container or in CI.
