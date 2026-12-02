use std::{fs, io::Write, path::PathBuf};

use anyhow::{Context, Result, bail};
use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum Kind {
    Plugin,
    Component,
    Resource,
    System,
}

const KEYWORDS: &[&str] = &[
    "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate",
    "do", "dyn", "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl",
    "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override", "priv", "pub", "ref",
    "return", "self", "static", "struct", "super", "trait", "true", "try", "type", "typeof",
    "unsafe", "unsized", "use", "virtual", "where", "while", "yield", "main",
];

/// `PlayerHealth`, `player-health` and `player_health` all become `player_health`.
fn snake_case(name: &str) -> Result<String> {
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        bail!(
            "`{name}` is not a valid name: use letters, digits, `_` or `-`, starting with a letter"
        );
    }
    let chars: Vec<char> = name.chars().collect();
    let mut snake = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' || c == '-' {
            if !snake.ends_with('_') {
                snake.push('_');
            }
            continue;
        }
        // A new word starts at `aB`, `1B` and at the `P` of `UIPanel`.
        let starts_word = c.is_ascii_uppercase()
            && i > 0
            && (!chars[i - 1].is_ascii_uppercase()
                || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase()));
        if starts_word && !snake.ends_with('_') {
            snake.push('_');
        }
        snake.push(c.to_ascii_lowercase());
    }
    let snake = snake.trim_end_matches('_').to_string();
    if KEYWORDS.contains(&snake.as_str()) {
        bail!("`{snake}` is reserved in Rust");
    }
    Ok(snake)
}

fn pascal_case(snake: &str) -> String {
    snake
        .split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect()
}

/// Returns the module source and a hint on how to use it.
fn template(kind: Kind, module: &str) -> (String, String) {
    let name = pascal_case(module);
    match kind {
        Kind::Plugin => (
            format!(
                "use bevy::prelude::*;\n\npub struct {name}Plugin;\n\nimpl Plugin for {name}Plugin {{\n    fn build(&self, app: &mut App) {{\n        app.add_systems(Startup, setup);\n    }}\n}}\n\nfn setup() {{}}\n"
            ),
            format!(".add_plugins({module}::{name}Plugin)"),
        ),
        Kind::Component => (
            format!(
                "use bevy::prelude::*;\n\n#[derive(Component, Debug, Default)]\npub struct {name};\n"
            ),
            format!("commands.spawn({module}::{name});"),
        ),
        Kind::Resource => (
            format!(
                "use bevy::prelude::*;\n\n#[derive(Resource, Debug, Default)]\npub struct {name};\n"
            ),
            format!(".init_resource::<{module}::{name}>()"),
        ),
        Kind::System => (
            format!(
                "use bevy::prelude::*;\n\npub fn {module}(time: Res<Time>) {{\n    let _delta = time.delta_secs();\n}}\n"
            ),
            format!(".add_systems(Update, {module}::{module})"),
        ),
    }
}

/// Inserts `mod x;` after the crate-level docs and attributes.
fn declare_module(main: &str, module: &str) -> String {
    let header: usize = main
        .split_inclusive('\n')
        .take_while(|line| line.starts_with("//!") || line.starts_with("#!["))
        .map(str::len)
        .sum();
    let (before, after) = main.split_at(header);
    format!("{before}mod {module};\n{after}")
}

fn find_main() -> Result<PathBuf> {
    let current = std::env::current_dir()?;
    let root = current
        .ancestors()
        .find(|dir| dir.join("Cargo.toml").is_file())
        .context("no Cargo.toml found here or in a parent directory")?;
    let main = root.join("src/main.rs");
    if !main.is_file() {
        bail!("{} does not exist", main.display());
    }
    Ok(main)
}

pub fn add(kind: Kind, name: &str) -> Result<()> {
    let mut module = snake_case(name)?;
    if matches!(kind, Kind::Plugin) {
        // `PlayerPlugin` should not become `PlayerPluginPlugin`.
        if let Some(stripped) = module.strip_suffix("_plugin") {
            module = stripped.to_string();
        }
    }

    let main_path = find_main()?;
    let main = fs::read_to_string(&main_path)?;
    let file = main_path.with_file_name(format!("{module}.rs"));
    let declared = main.lines().any(|line| {
        let line = line.trim();
        let line = line.strip_prefix("pub ").unwrap_or(line);
        line.starts_with(&format!("mod {module};"))
    });
    if declared || main_path.with_file_name(&module).exists() {
        bail!("module `{module}` already exists");
    }

    let (source, hint) = template(kind, &module);
    fs::File::create_new(&file)
        .and_then(|mut f| f.write_all(source.as_bytes()))
        .with_context(|| format!("could not create {}", file.display()))?;
    fs::write(&main_path, declare_module(&main, &module))?;

    println!("Created {}\nUse it in main.rs: {hint}", file.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_names() {
        for input in ["PlayerHealth", "player_health", "player-health"] {
            assert_eq!(snake_case(input).unwrap(), "player_health");
        }
        assert_eq!(snake_case("UIPanel").unwrap(), "ui_panel");
        assert_eq!(pascal_case("player_health"), "PlayerHealth");
    }

    #[test]
    fn rejects_bad_names() {
        for input in ["", "1abc", "../x", "a b", "mod", "Self"] {
            assert!(snake_case(input).is_err(), "{input}");
        }
    }

    #[test]
    fn declares_module_after_header() {
        assert_eq!(
            declare_module("//! Docs\nfn main() {}\n", "a"),
            "//! Docs\nmod a;\nfn main() {}\n"
        );
    }
}
