# bevy

A small command line tool to create and work with [Bevy](https://bevy.org) 0.20 projects.

## Requirements

- Rust 1.97.1 or newer
- For web builds:
  - `rustup target add wasm32-unknown-unknown`
  - `cargo install wasm-bindgen-cli` (see [version mismatch](#wasm-bindgen-version-mismatch))

## Installation

From this directory:

```sh
cargo install --path .
```

This installs `bevy` into `~/.cargo/bin`. The official `bevy_cli` uses the same name, so one replaces the other.

## Quick start

```sh
bevy new my-game
cd my-game
bevy add plugin Player
bevy run
```

`bevy help` or `bevy <command> --help` lists the options.

## Commands

### `bevy new <name>`

Creates a new project in the directory `<name>`. It fails if that directory already exists.

```
my-game/
├── .cargo/config.toml   # `cargo wasm` alias
├── assets/              # textures, sounds, models
├── src/main.rs          # App with DefaultPlugins
├── .gitignore           # ignores /target and /out
└── Cargo.toml
```

`Cargo.toml` contains:

| Setting | Effect |
|---|---|
| `dynamic_linking` (native only) | Faster rebuilds during development |
| `dev`: `opt-level = 1`, dependencies `3` | Playable debug builds |
| `release`: `opt-level = 3` | Optimized native build |
| `wasm-release` | Optimized for small size: `opt-level = "z"`, LTO, stripped, `panic = "abort"` |

The new `main.rs` has no camera or scene, so the game shows an empty window.

### `bevy run [--release] [-- <args>]`

Builds and starts the game, like `cargo run`. Everything after `--` is passed to the game:

```sh
bevy run
bevy run --release
bevy run -- --level 2
```

### `bevy build [--release]`

Builds without starting, like `cargo build`.

**Before sharing a release build**, comment out these lines in your `Cargo.toml` and build again. Otherwise the binary depends on a shared Bevy library and will not run on its own.

```toml
[target.'cfg(not(target_arch = "wasm32"))'.dependencies]
bevy = { version = "0.20", features = ["dynamic_linking"] }
```

Ship the `assets/` directory next to the binary.

### `bevy wasm [--serve] [--port <port>]`

Builds the game for the browser:

1. Compiles with the `wasm-release` profile for `wasm32-unknown-unknown`.
2. Checks that your `wasm-bindgen` version fits the project.
3. Generates the JavaScript bindings into `out/`.
4. Writes `out/index.html` if there is none, so your own changes to it are kept.
5. Copies `assets/` to `out/assets/`.

With `--serve`, it then serves `out/` at `http://127.0.0.1:8080` until you press Ctrl+C. `--port` changes the port and only works together with `--serve`.

```sh
bevy wasm
bevy wasm --serve
bevy wasm --serve --port 3000
```

The server is meant for local testing. To publish the game, upload the contents of `out/` to a web host. Files you delete from `assets/` remain in `out/assets/`; delete `out/` for a clean build.

The `cargo wasm` alias in new projects only compiles (step 1).

### `bevy add <kind> <name>`

Creates `src/<name>.rs` with starter code and adds `mod <name>;` to `src/main.rs`. Run it anywhere inside the project.

| Command | Creates | Then add to `main.rs` |
|---|---|---|
| `bevy add plugin Player` | `PlayerPlugin` in `player.rs` | `.add_plugins(player::PlayerPlugin)` |
| `bevy add component Health` | component `Health` in `health.rs` | `commands.spawn(health::Health);` (inside a system) |
| `bevy add resource Score` | resource `Score` in `score.rs` | `.init_resource::<score::Score>()` |
| `bevy add system move_player` | system `move_player` in `move_player.rs` | `.add_systems(Update, move_player::move_player)` |

The tool prints the line to add but does not insert it for you.

Names may be written as `PlayerHealth`, `player_health` or `player-health`; all give the module `player_health` and the type `PlayerHealth`. A trailing `Plugin` is not doubled. Rust keywords are rejected, and existing modules are never overwritten.

## Troubleshooting

### wasm-bindgen version mismatch

The installed `wasm-bindgen` must be exactly the version your project uses. `bevy wasm` prints the command to fix it, for example:

```sh
cargo install -f wasm-bindgen-cli --version 0.2.130
```

### Warning about `target_features`

This comes from `strip = true` in the `wasm-release` profile. The build still completes. Remove that line to silence it.
