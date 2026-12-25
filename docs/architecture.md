# Architecture

* `crates/core`: the engine. No UI and no async runtime, and `serde` is its only dependency.
  * `source.rs`: the interface every source follows. A source says what it can do, gives the command
    to run, and reads the answer. It never runs anything itself.
  * `sources.rs`: the sources that work through a command-line tool.
  * `fluid.rs` and `assets.rs`: the Fluid apps, and picking the right file from a release.
  * `merge.rs`: joins copies of the same app. npm, Cargo, pipx and Docker packages are never joined
    with others, because anyone can publish there under any name.
  * `run.rs`: starts commands, with time limits and the system's permission prompt.
  * `app.rs`: the one door in, `App::call(command, json)`.
* `crates/cli`: the `fluidstore` command.
* `mockups/store`: the clickable design. The real screens come after it is approved.

Sources are asked at the same time, eight at once. One that fails is reported next to the results of
the others.
