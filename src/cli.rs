use clap::Parser;

/// Fuzzy-find and launch anything on PATH, with inline argument help shown
/// at the prompt instead of a terminal.
#[derive(Parser)]
#[command(name = "zmenu", version, about)]
pub struct Cli {
    /// Delete all cached documentation (captured --help output and its index)
    #[arg(long)]
    pub clean_cache: bool,
}
