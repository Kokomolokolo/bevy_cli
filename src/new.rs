use std::{fs, path::Path};

use anyhow::{Context, Result};

use crate::run::cargo;

pub fn new(name: &str) -> Result<()> {
    // `cargo new` validates the name and refuses existing directories.
    // `--` keeps a name starting with `-` from being read as a cargo option.
    cargo(&["new", "--bin", "--edition", "2024", "--", name])?;
    let root = Path::new(name);

    let manifest_path = root.join("Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path).context("reading Cargo.toml")?;
    // Keep the [package] section cargo wrote, replace everything after it.
    let package = manifest
        .split("[dependencies]")
        .next()
        .unwrap_or(&manifest)
        .trim_end();
    fs::write(
        &manifest_path,
        format!("{package}\n{}", include_str!("../templates/Cargo.toml.in")),
    )?;

    fs::write(
        root.join("src/main.rs"),
        include_str!("../templates/main.rs"),
    )?;
    fs::create_dir_all(root.join(".cargo"))?;
    fs::write(
        root.join(".cargo/config.toml"),
        include_str!("../templates/config.toml"),
    )?;
    fs::create_dir_all(root.join("assets"))?;
    fs::write(root.join("assets/.gitkeep"), "")?;
    fs::write(root.join(".gitignore"), "/target\n/out\n")?;

    println!("\nCreated Bevy project `{name}`. Next: cd {name} && bevy run");
    Ok(())
}
