use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;

/// Names of executable files found on `PATH`, deduplicated and sorted.
pub fn path_executables() -> Vec<String> {
    let mut names = BTreeSet::new();

    let Some(path_var) = std::env::var_os("PATH") else {
        return Vec::new();
    };

    for dir in std::env::split_paths(&path_var) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            // Follow symlinks (common for PATH entries like `python` -> `python3.x`).
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
                continue;
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                names.insert(name.to_string());
            }
        }
    }

    names.into_iter().collect()
}
