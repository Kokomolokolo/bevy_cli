# bevy-cli

Personal CLI (binary `bevy`) to scaffold and work with Bevy 0.20 projects. The setup of generated projects is based on `../bevcraft`.
User-facing documentation is in `README.md`; update it when a command changes.

## Develop

```sh
cargo test
cargo clippy --all-targets
cargo fmt
cargo install --path .   # updates ~/.cargo/bin/bevy
```

Dependencies: `clap` (derive), `anyhow`, `serde_json` (parses `cargo metadata`), `tiny_http` (local web server).

## Layout

- `src/main.rs`: clap definitions and dispatch.
- `src/new.rs`: `bevy new`.
- `src/run.rs`: `run`, `build`, `wasm`, project discovery, wasm-bindgen version check, web server.
- `src/add.rs`: `bevy add`, name conversion and boilerplate (built with `format!`, not in `templates/`).
- `templates/`: files embedded with `include_str!` (`Cargo.toml.in`, `main.rs`, `config.toml`, `index.html`). Reinstall after editing them.

## Implemented

- `new <name>`: `cargo new --bin --edition 2024`, keeps `[package]` and replaces the rest of `Cargo.toml` from `[dependencies]` on; writes `src/main.rs`, `.cargo/config.toml`, `assets/.gitkeep`, `.gitignore`.
- `run [--release] [-- args]`: `cargo run`.
- `build [--release]`: `cargo build`; release builds print a dynamic-linking reminder.
- `wasm [--serve] [--port 8080]`: `wasm-release` build, version check, `wasm-bindgen --target web` into `out/`, `index.html` if missing, copy of `assets/`, optional server.
- `add plugin|component|resource|system <name>`: new `src/<snake_name>.rs` and a `mod` line in `main.rs`.

## Decisions

- Dynamic linking is always on (user's choice). It sits in a `cfg(not(target_arch = "wasm32"))` dependency table so wasm builds need no manual edit.
- `add` does not edit the `App` builder; it prints the registration line instead.
- `add` never overwrites an existing module.
- `wasm` never overwrites an existing `out/index.html`, and never deletes files from `out/`.
- The server binds to `127.0.0.1` only and rejects paths that leave `out/`.
- When cargo or wasm-bindgen fails, the CLI exits with that tool's exit code.

## Known limits

- The `wasm-bindgen` CLI must match the `wasm-bindgen` version in the project's `Cargo.lock` exactly.
- `strip = true` in `wasm-release` (copied from bevcraft) makes wasm-bindgen warn about a missing `target_features` section.
- Assets deleted from `assets/` stay in `out/assets/`.
- The server handles one request at a time and sets a specific MIME type only for html, js, wasm and png.
- The official `bevy_cli` also installs a binary named `bevy`.

## Testing notes

- Unit tests cover name conversion and validation, `mod` insertion, lockfile parsing and URL path resolution.
- A generated Bevy project needs several GB of build output. `/tmp` is a 7.8 GB tmpfs on this machine, so set `CARGO_TARGET_DIR` to a directory on disk for end-to-end tests.
- Not yet verified: `bevy run`, a game window, and the web build in a real browser.

## Ideas, not implemented

`bevy package` (release without dynamic linking, bundled with `assets/`), `bevy init`, `bevy doctor`, `bevy new --template 2d|3d`.
