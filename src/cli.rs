use clap::Parser;

/// A GUI application launcher (play on `dmenu` and `fzf`).
#[derive(Parser)]
#[command(name = "zmenu", version, about)]
pub struct Cli {
    /// Delete all cached documentation (captured --help output and its index)
    #[arg(long)]
    pub clean_cache: bool,
}
