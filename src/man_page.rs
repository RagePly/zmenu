use std::process::Command;

/// Runs `man <name>` wrapped to `columns` characters and returns its
/// rendered text, or `None` if `name` has no man page (nonzero exit / empty
/// output) or `man` itself can't be run. `MANWIDTH` makes groff wrap to the
/// doc hub's real width instead of guessing a terminal size that doesn't
/// exist here; `MANPAGER=cat` keeps an interactive pager out of the loop
/// (stdout isn't a tty either way, but not every `man` implementation skips
/// the pager on its own).
pub fn render(name: &str, columns: u16) -> Option<String> {
    let output = Command::new("man")
        .env("MANWIDTH", columns.to_string())
        .env("MANPAGER", "cat")
        .arg(name)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = strip_overstrike(&String::from_utf8_lossy(&output.stdout));
    (!text.trim().is_empty()).then_some(text)
}

/// Strips groff's backspace-overstrike formatting — bold as `X\x08X`,
/// underline as `_\x08X` — the way `col -bx` would: each backspace erases
/// the character before it, leaving plain text.
fn strip_overstrike(text: &str) -> String {
    let mut out: Vec<char> = Vec::with_capacity(text.len());
    for c in text.chars() {
        if c == '\u{8}' {
            out.pop();
        } else {
            out.push(c);
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::strip_overstrike;

    #[test]
    fn strips_bold_overstrike() {
        let bold = |s: &str| s.chars().map(|c| format!("{c}\u{8}{c}")).collect::<String>();
        assert_eq!(strip_overstrike(&bold("foobar")), "foobar");
    }

    #[test]
    fn strips_underline_overstrike() {
        assert_eq!(strip_overstrike("_\u{8}f_\u{8}o_\u{8}o"), "foo");
    }

    #[test]
    fn leaves_plain_text_untouched() {
        assert_eq!(strip_overstrike("plain text, no formatting"), "plain text, no formatting");
    }
}
