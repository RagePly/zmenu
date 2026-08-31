//! Startup instrumentation, compiled in only behind the `startup-timing`
//! Cargo feature (`cargo build --features startup-timing`) — see
//! `Cargo.toml`. Appends timestamped checkpoints to a log file (never
//! stdout, so it doesn't interfere with normal use) to help place the
//! first-launch-after-restart delay into one of three phases:
//!
//! 1. the `PATH` scan (`apps::path_executables`, now off the main thread —
//!    see `git log`'s "Scan PATH for candidates off the main thread");
//! 2. dynamic linking / shared library loading, before `main()` even
//!    starts running (measured via `/proc/self/stat`'s kernel-recorded
//!    process start time);
//! 3. GTK/Pango/fontconfig's internal font and icon-theme cache warm-up,
//!    which happens inside widget realization and isn't otherwise
//!    observable from application code — bracketed here by marks around
//!    CSS loading, window construction, and the window's `realize`/`map`
//!    signals.
//!
//! Each mark also logs the process's cumulative minor/major page-fault
//! counts (`getrusage(2)`'s `ru_minflt`/`ru_majflt`). A major fault means a
//! page had to be read from disk rather than served from the page cache —
//! that's the signal to look at when comparing a cold boot against a
//! warmed-up one, since `stat`-ing files (as opposed to reading their
//! contents) only warms the dentry/inode cache, not the page cache of the
//! file data itself (e.g. a `.so`'s mapped pages, or a font file's).

#[cfg(feature = "startup-timing")]
mod imp {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::time::Instant;

    static START: OnceLock<Instant> = OnceLock::new();

    fn log_path() -> PathBuf {
        std::env::temp_dir().join("zmenu-startup-timing.log")
    }

    fn append(line: &str) {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    /// Cumulative (minor, major) page faults for this process so far.
    fn rusage_faults() -> (i64, i64) {
        let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
        unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
        (usage.ru_minflt as i64, usage.ru_majflt as i64)
    }

    /// Seconds from this process's kernel-recorded start time to now —
    /// covers `exec()`, dynamic linking, and libc/Rust runtime startup, all
    /// of which run before `main()`'s first line and so can't be timed with
    /// an `Instant` captured inside it.
    ///
    /// `/proc/self/stat` field 22 (`starttime`) is in clock ticks since
    /// boot; `/proc/uptime`'s first field is seconds since boot. The comm
    /// field (`(zmenu)`) is skipped via its closing paren rather than a
    /// fixed split index, since it can itself contain spaces.
    fn since_exec_secs() -> Option<f64> {
        let uptime = std::fs::read_to_string("/proc/uptime").ok()?;
        let uptime_secs: f64 = uptime.split_whitespace().next()?.parse().ok()?;

        let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
        let after_comm = stat.rsplit_once(')')?.1;
        // Field 22 overall == the 20th field after the comm (fields 3..22).
        let starttime_ticks: f64 = after_comm.split_whitespace().nth(19)?.parse().ok()?;
        let ticks_per_sec = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        if ticks_per_sec <= 0 {
            return None;
        }
        Some(uptime_secs - starttime_ticks / ticks_per_sec as f64)
    }

    /// Call once, as the first line of `main()`. Establishes the epoch every
    /// later `mark`/`time` call reports elapsed time against, and logs the
    /// pre-`main()` gap (point 2: dynamic linking + runtime init) as a
    /// one-off up front since nothing else can capture it.
    pub fn init() {
        START.get_or_init(Instant::now);
        append("\n--- zmenu startup ---\n");
        let (minflt, majflt) = rusage_faults();
        match since_exec_secs() {
            Some(gap) => append(&format!(
                "[pre-main  ] exec() -> main() start: {:.3}ms (dynamic linking + runtime init) | minflt={minflt} majflt={majflt}\n",
                gap * 1000.0
            )),
            None => append("[pre-main  ] exec() -> main() start: unavailable (/proc unreadable)\n"),
        }
        mark("init (t=0)");
    }

    /// Logs `label` with elapsed time since `init()` and current cumulative
    /// fault counts.
    pub fn mark(label: &str) {
        let elapsed = START.get().map(|s| s.elapsed()).unwrap_or_default();
        let (minflt, majflt) = rusage_faults();
        append(&format!(
            "[{:>9.3}ms] {label} | minflt={minflt} majflt={majflt}\n",
            elapsed.as_secs_f64() * 1000.0
        ));
    }

    /// Times `f`, logs `label` with its own duration and the major/minor
    /// faults incurred *during* the call (not just cumulative), and returns
    /// `f`'s result.
    pub fn time<T>(label: &str, f: impl FnOnce() -> T) -> T {
        let (minflt0, majflt0) = rusage_faults();
        let start = Instant::now();
        let result = f();
        let dt_ms = start.elapsed().as_secs_f64() * 1000.0;
        let (minflt1, majflt1) = rusage_faults();
        let elapsed = START.get().map(|s| s.elapsed()).unwrap_or_default();
        append(&format!(
            "[{:>9.3}ms] {label}: {dt_ms:.3}ms | minflt+={} majflt+={}\n",
            elapsed.as_secs_f64() * 1000.0,
            minflt1 - minflt0,
            majflt1 - majflt0
        ));
        result
    }
}

#[cfg(not(feature = "startup-timing"))]
mod imp {
    #[inline(always)]
    pub fn init() {}
    #[inline(always)]
    pub fn mark(_label: &str) {}
    #[inline(always)]
    pub fn time<T>(_label: &str, f: impl FnOnce() -> T) -> T {
        f()
    }
}

pub use imp::{init, mark, time};
