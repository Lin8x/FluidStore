<div align="center">

# FluidStore

**Every app, one store.**

Find, install, update and manage free and open source apps from every source your device can use.<br>For Linux, Windows, Android and servers.

</div>

> [!NOTE]
> **Early development. There is nothing to download yet.** The [design](mockups/README.md) is waiting
> for approval, and the engine already works from the command line.

## What works today

The `fluidstore` command can search, list, check for updates, install, update and remove through 16
sources, and it knows the Fluid apps. Changes only show the command they would run until you add `--yes`.

```bash
cargo run -- search kdenlive
```

[All sources and their status](docs/integrations.md) · [Architecture](docs/architecture.md) · [Security](SECURITY.md) · [Apache-2.0](LICENSE)
