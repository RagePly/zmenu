use std::fs;
use std::path::PathBuf;

/// `$XDG_DATA_HOME/zmenu`, falling back to `~/.local/share/zmenu` per
/// docs/SCOPE.md §5.4.
fn data_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("zmenu");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/zmenu")
}

/// Where a captured `--help` output for `program` is stored, or `None` if
/// `program` isn't safe to use as a single path component (empty, contains a
/// path separator, or is `.`/`..`) — `program` comes from user-typed text, so
/// this keeps it from writing/reading outside `data_dir()`.
fn help_cache_path(program: &str) -> Option<PathBuf> {
    if program.is_empty() || program.contains('/') || program == "." || program == ".." {
        return None;
    }
    Some(data_dir().join(program).join("help.txt"))
}

/// Previously captured `--help` output for `program`, if any.
pub fn load_cached_help(program: &str) -> Option<String> {
    fs::read_to_string(help_cache_path(program)?).ok()
}

/// Runs `command_line` (split on whitespace, no shell involved — so no
/// globbing/pipes/quoting) and returns its captured stdout, saving it to
/// disk under the program name (its first word) for reuse next time this
/// program's doc hub is shown. Returns `None` only if `command_line` has no
/// program token; a failure to spawn is rendered as an error message rather
/// than dropped, so it's visible in the doc hub instead of disappearing.
pub fn capture_help(command_line: &str) -> Option<String> {
    let mut parts = command_line.split_whitespace();
    let program = parts.next()?;
    let args: Vec<&str> = parts.collect();

    let text = match std::process::Command::new(program).args(&args).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(err) => format!("zmenu: failed to run `{command_line}`: {err}"),
    };

    if let Some(path) = help_cache_path(program) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, &text);
    }

    Some(text)
}
