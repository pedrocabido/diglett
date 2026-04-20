use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Dig into your codebase: extract symbols and cross-file references.
///
/// Exit codes:
///   0  success
///   1  usage error / bad arguments
///   2  I/O or parse error
#[derive(Parser, Debug)]
#[command(name = "diglett", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Analyse one or more files and emit a JSON context document.
    ///
    /// Symbols extracted: functions, classes, interfaces, type aliases,
    /// enums, and const/let/var declarations at the top level.
    ///
    /// v1 limitations (no silent failures):
    ///   - nested scopes and re-exports are not resolved
    ///   - generic instantiation sites are not tracked
    ///   - dynamic imports are listed as unresolved
    Dig {
        /// Entry-point file(s) or directory to analyse.
        #[arg(required = true)]
        paths: Vec<PathBuf>,

        /// Maximum BFS depth for cross-file resolution (0 = entry files only).
        #[arg(long, default_value = "3")]
        max_depth: u32,

        /// Emit pretty-printed JSON (default: compact).
        #[arg(long)]
        pretty: bool,

        /// Write output to FILE instead of stdout.
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
    },
}

impl Cli {
    pub fn run(self) -> Result<()> {
        match self.command {
            Command::Dig { paths, max_depth, pretty, output } => {
                crate::resolver::dig(paths, max_depth, pretty, output)
            }
        }
    }
}
