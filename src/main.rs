mod add;
mod new;
mod run;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// Scaffold and work with Bevy projects.
#[derive(Parser)]
#[command(name = "bevy", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new Bevy 0.20 project
    New { name: String },
    /// Run the project
    Run {
        #[arg(long)]
        release: bool,
        /// Arguments passed to the game (after `--`)
        #[arg(last = true)]
        args: Vec<String>,
    },
    /// Build the project
    Build {
        #[arg(long)]
        release: bool,
    },
    /// Build for the web into out/
    Wasm {
        /// Serve out/ on localhost after building
        #[arg(long)]
        serve: bool,
        #[arg(long, default_value_t = 8080, requires = "serve")]
        port: u16,
    },
    /// Add a boilerplate module to src/
    Add {
        kind: add::Kind,
        /// For example `Player` or `move_player`
        name: String,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::New { name } => new::new(&name),
        Command::Run { release, args } => run::run(release, &args),
        Command::Build { release } => run::build(release),
        Command::Wasm { serve, port } => run::wasm(serve, port),
        Command::Add { kind, name } => add::add(kind, &name),
    }
}
