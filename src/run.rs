use std::{
    fs,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context, Result, anyhow, bail};
use serde_json::Value;
use tiny_http::{Header, Response, Server};

fn execute(program: &str, command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("could not start `{program}`, is it installed?"))?;
    if !status.success() {
        // The tool has already printed its error.
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

pub fn cargo(args: &[&str]) -> Result<()> {
    execute("cargo", Command::new("cargo").args(args))
}

pub fn run(release: bool, args: &[String]) -> Result<()> {
    let mut command = Command::new("cargo");
    command.arg("run");
    if release {
        command.arg("--release");
    }
    command.arg("--").args(args);
    execute("cargo", &mut command)
}

pub fn build(release: bool) -> Result<()> {
    if !release {
        return cargo(&["build"]);
    }
    cargo(&["build", "--release"])?;
    eprintln!(
        "note: if `dynamic_linking` is enabled in Cargo.toml, comment it out and rebuild before distributing."
    );
    Ok(())
}

struct Project {
    root: PathBuf,
    target: PathBuf,
    binary: String,
    lockfile: PathBuf,
}

fn project() -> Result<Project> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .stderr(Stdio::inherit())
        .output()
        .context("could not start `cargo`")?;
    if !output.status.success() {
        bail!("`cargo metadata` failed");
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let current = std::env::current_dir()?;

    // The package whose directory contains us, preferring the innermost one.
    let package = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((Path::new(p["manifest_path"].as_str()?).parent()?, p)))
        .filter(|(dir, _)| current.starts_with(dir))
        .max_by_key(|(dir, _)| dir.components().count());
    let (root, package) = package.ok_or_else(|| anyhow!("run this inside a package directory"))?;

    let binaries: Vec<&str> = package["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| {
            t["kind"]
                .as_array()
                .is_some_and(|k| k.iter().any(|k| k == "bin"))
        })
        .filter_map(|t| t["name"].as_str())
        .collect();
    let name = package["name"].as_str().unwrap_or_default();
    let binary = match binaries.as_slice() {
        [only] => only,
        many => many
            .iter()
            .find(|b| **b == name)
            .context("no binary named like the package found")?,
    };

    Ok(Project {
        root: root.to_path_buf(),
        target: metadata["target_directory"]
            .as_str()
            .context("no target directory")?
            .into(),
        binary: binary.to_string(),
        lockfile: Path::new(
            metadata["workspace_root"]
                .as_str()
                .context("no workspace root")?,
        )
        .join("Cargo.lock"),
    })
}

pub fn wasm(serve_after: bool, port: u16) -> Result<()> {
    let project = project()?;
    let name = &project.binary;
    cargo(&[
        "build",
        "--profile",
        "wasm-release",
        "--target",
        "wasm32-unknown-unknown",
        "--bin",
        name,
    ])?;

    check_bindgen_version(&project.lockfile)?;

    let out = project.root.join("out");
    let input = project
        .target
        .join(format!("wasm32-unknown-unknown/wasm-release/{name}.wasm"));
    execute(
        "wasm-bindgen",
        Command::new("wasm-bindgen")
            .args(["--target", "web", "--out-dir"])
            .arg(&out)
            .arg(input),
    )?;

    let index = out.join("index.html");
    if !index.exists() {
        fs::write(
            &index,
            include_str!("../templates/index.html").replace("{{name}}", name),
        )?;
    }
    let assets = project.root.join("assets");
    if assets.is_dir() {
        copy_dir(&assets, &out.join("assets"))?;
    }
    println!("Web build written to {}", out.display());

    if serve_after {
        serve(&out, port)?;
    }
    Ok(())
}

/// The wasm-bindgen CLI must have exactly the version of the library in Cargo.lock.
fn check_bindgen_version(lockfile: &Path) -> Result<()> {
    let lock = fs::read_to_string(lockfile).context("reading Cargo.lock")?;
    let Some(needed) = locked_version(&lock, "wasm-bindgen") else {
        return Ok(());
    };
    let install = format!("cargo install -f wasm-bindgen-cli --version {needed}");
    let output = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .with_context(|| format!("could not start `wasm-bindgen`, install it with: {install}"))?;
    let version = String::from_utf8_lossy(&output.stdout);
    let installed = version.split_whitespace().nth(1).unwrap_or("unknown");
    if installed != needed {
        bail!(
            "wasm-bindgen {installed} is installed, but this project needs {needed}. Run: {install}"
        );
    }
    Ok(())
}

fn locked_version<'a>(lock: &'a str, package: &str) -> Option<&'a str> {
    let mut lines = lock.lines();
    lines.find(|line| *line == format!("name = \"{package}\""))?;
    lines
        .next()?
        .strip_prefix("version = ")?
        .trim()
        .strip_prefix('"')?
        .strip_suffix('"')
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn serve(dir: &Path, port: u16) -> Result<()> {
    let server = Server::http(("127.0.0.1", port))
        .map_err(|e| anyhow!("could not listen on port {port}: {e}"))?;
    println!("Serving on http://127.0.0.1:{port} (Ctrl+C to stop)");

    for request in server.incoming_requests() {
        let file = resolve(dir, request.url()).and_then(|path| {
            let file = fs::File::open(&path).ok()?;
            file.metadata().ok()?.is_file().then_some((path, file))
        });
        // A closed browser connection must not stop the server.
        let _ = match file {
            Some((path, file)) => {
                let header = Header::from_bytes("Content-Type", content_type(&path))
                    .expect("static header is valid");
                request.respond(Response::from_file(file).with_header(header))
            }
            None => request.respond(Response::from_string("Not found").with_status_code(404)),
        };
    }
    Ok(())
}

/// Maps a request URL to a file below `dir`, rejecting anything that escapes it.
fn resolve(dir: &Path, url: &str) -> Option<PathBuf> {
    let path = percent_decode(url.split(['?', '#']).next()?)?;
    let relative = Path::new(path.trim_start_matches('/'));
    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        return None;
    }
    Some(if path == "/" {
        dir.join("index.html")
    } else {
        dir.join(relative)
    })
}

fn percent_decode(input: &str) -> Option<String> {
    let mut bytes = input.bytes();
    let mut decoded = Vec::with_capacity(input.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
        } else {
            decoded.push(byte);
        }
    }
    String::from_utf8(decoded).ok()
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_locked_version() {
        let lock = "name = \"wasm-bindgen-shared\"\nversion = \"1.0.0\"\n\nname = \"wasm-bindgen\"\nversion = \"0.2.130\"\n";
        assert_eq!(locked_version(lock, "wasm-bindgen"), Some("0.2.130"));
    }

    #[test]
    fn resolves_only_inside_dir() {
        let dir = Path::new("out");
        assert_eq!(resolve(dir, "/"), Some(dir.join("index.html")));
        assert_eq!(resolve(dir, "/a%20b.png?x=1"), Some(dir.join("a b.png")));
        assert_eq!(resolve(dir, "/../secret"), None);
        assert_eq!(resolve(dir, "/%2e%2e/secret"), None);
        assert_eq!(resolve(dir, "/%2fetc/passwd"), Some(dir.join("etc/passwd")));
    }
}
