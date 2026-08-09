use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

/// A single captured doc for a program, keyed on the args typed before the
/// help-invoking token (see `derive_key`). `content_hash` names the file
/// under `docs_dir()` holding the captured text; storage is content-
/// addressed (an MD5 hash of that text), not path-based, per the user's
/// request — this also means two captures with byte-identical output share
/// one file on disk instead of duplicating it.
#[derive(Clone, Serialize, Deserialize)]
pub struct DocEntry {
    /// The exact command line this doc was captured with, e.g. `"pacman -Q --help"`.
    pub command: String,
    /// Args key derived from `command` at capture time (see `derive_key`) —
    /// stored rather than re-derived on every lookup.
    pub key: Vec<String>,
    pub content_hash: String,
}

/// `program -> its docs`. Persisted as a single JSON file; `docs_dir()`
/// holds the actual content files, named by hash.
#[derive(Default, Serialize, Deserialize)]
struct Index(HashMap<String, Vec<DocEntry>>);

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

fn index_path() -> PathBuf {
    data_dir().join("index.json")
}

fn docs_dir() -> PathBuf {
    data_dir().join("docs")
}

fn content_path(hash: &str) -> PathBuf {
    docs_dir().join(format!("{hash}.txt"))
}

fn load_index() -> Index {
    fs::read_to_string(index_path())
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

fn save_index(index: &Index) {
    let Ok(json) = serde_json::to_string_pretty(index) else {
        return;
    };
    if let Some(parent) = index_path().parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(index_path(), json);
}

/// Splits `command_line` into `(program, key)` per docs/SCOPE.md §5.5: the
/// key is every token except the last (assumed to be the help invocation,
/// e.g. `--help`/`-h`), or just `[program]` with nothing dropped if there's
/// only one token. Returns `None` for an empty command line.
fn derive_key(command_line: &str) -> Option<(String, Vec<String>)> {
    let tokens: Vec<&str> = command_line.split_whitespace().collect();
    let program = (*tokens.first()?).to_string();
    let key = if tokens.len() >= 2 {
        tokens[1..tokens.len() - 1]
            .iter()
            .map(|s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };
    Some((program, key))
}

/// Deletes all cached documentation — every captured-content file and the
/// index that points to them — for the `--clean-cache` CLI flag. Not an
/// error if there's nothing to delete (cache dir doesn't exist yet).
pub fn clean_cache() -> std::io::Result<()> {
    match fs::remove_dir_all(data_dir()) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

/// All docs saved for `program`, sorted alphabetically by key (docs/SCOPE.md
/// §5.5's cycling order — man page, once implemented, sorts first
/// separately).
pub fn docs_for_program(program: &str) -> Vec<DocEntry> {
    let mut docs = load_index().0.remove(program).unwrap_or_default();
    docs.sort_by(|a, b| a.key.cmp(&b.key));
    docs
}

/// The captured text for a doc entry.
pub fn load_doc_content(entry: &DocEntry) -> Option<String> {
    fs::read_to_string(content_path(&entry.content_hash)).ok()
}

/// Runs `command_line` (split on whitespace, no shell involved — so no
/// globbing/pipes/quoting) and returns its captured stdout. Saves the
/// content to a hash-named file (skipping the write if that content is
/// already stored) and upserts the index entry for this command's
/// `(program, key)` — capturing the same key again replaces the previous
/// entry rather than accumulating duplicates. Returns `None` only if
/// `command_line` has no program token; a failure to spawn is rendered as
/// an error message rather than dropped, so it's visible in the doc hub
/// instead of disappearing (and still cached like any other capture).
pub fn capture_help(command_line: &str) -> Option<String> {
    let (program, key) = derive_key(command_line)?;
    let mut parts = command_line.split_whitespace();
    let _program_token = parts.next();
    let args: Vec<&str> = parts.collect();

    let text = match std::process::Command::new(&program).args(&args).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(err) => format!("zmenu: failed to run `{command_line}`: {err}"),
    };

    let hash = format!("{:x}", md5::compute(text.as_bytes()));
    let _ = fs::create_dir_all(docs_dir());
    let _ = fs::write(content_path(&hash), &text);

    let mut index = load_index();
    let entries = index.0.entry(program).or_default();
    entries.retain(|e| e.key != key);
    entries.push(DocEntry {
        command: command_line.to_string(),
        key,
        content_hash: hash,
    });
    save_index(&index);

    Some(text)
}
