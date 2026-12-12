mod apps;
mod cli;
mod doc_hub;
mod man_page;
mod timing;

use clap::Parser;
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use gtk::gio;
use gtk::prelude::*;
use gtk::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const APP_ID: &str = "dev.zmenu.Zmenu";
/// Window width (px). Fixed; the compositor centers it horizontally.
const WINDOW_WIDTH_PX: i32 = 640;
/// Height cap (px) shared by the two panels that alternate above the
/// prompt, lowered on monitors too short for it (see `fit_to_shown_monitor`).
/// Both the search list and the doc hub shrink to fit their content up to
/// the cap via GTK's propagate-natural-height/max-content-height
/// mechanism, scrolling internally for anything taller. All matches in the
/// search list are selectable/cyclable regardless of count (§
/// move_selection) — only how much is visible at once is capped here.
const MAX_LIST_HEIGHT_PX: i32 = 600;
/// Rough height of the entry row alone (px), used to center the prompt
/// vertically on the monitor — see `centering_bottom_margin`.
const ENTRY_HEIGHT_ESTIMATE_PX: i32 = 50;
/// Gap (px) kept between the top edge of the monitor and a panel tall enough
/// to reach it — see `panel_height_cap`.
const SCREEN_TOP_GAP_PX: i32 = 5;
/// Fallback monitor height (px) if none can be queried (see
/// `smallest_monitor_height`) — a common 1080p logical size.
const FALLBACK_MONITOR_HEIGHT_PX: i32 = 1080;
/// Number of rows to keep visible past the selection before the list scrolls
/// (vim `scrolloff`-style), on both the top and bottom edge.
const SCROLL_MARGIN: i32 = 2;
/// Conservative estimate of one result row's height (px: label line height +
/// margins + CSS padding), used only to decide whether the list is short
/// enough to safely use `PolicyType::Never` for the scrollbar — see
/// `refilter`'s scrollbar-policy comment for why that matters.
const ROW_HEIGHT_ESTIMATE_PX: i32 = 30;
/// Left/right margin (px) on the doc hub's text view — used both to build
/// the widget itself and, doubled, to derive the actual usable text width
/// for `doc_hub_columns`'s man-page-wrapping column count (docs/SCOPE.md
/// §5.6), so the two stay in sync instead of matching by coincidence.
const DOC_TEXT_MARGIN_PX: i32 = 8;
/// Color used to highlight fuzzy-matched characters: bold light blue, legible
/// against the dark gruvbox-style background below.
const MATCH_COLOR: &str = "#87cefa";

/// Dark, slightly-brown gruvbox-style theme. Selected rows get a much darker
/// background than the base so the (still-highlighted) matched characters
/// stay readable, and bold text on top of it for the selection itself.
const CSS: &str = r#"
window {
    background-color: #3c3836;
    font-family: monospace;
}

entry {
    background-color: #3c3836;
    color: #ffffff;
    caret-color: #ffffff;
    border: none;
    box-shadow: none;
    font-family: monospace;
}

list {
    background-color: #3c3836;
}

list row {
    background-color: transparent;
    color: #ffffff;
    padding: 2px 4px;
    font-family: monospace;
}

list row:selected {
    background-color: #1d2021;
    color: #ffffff;
    font-weight: bold;
}

textview, textview text {
    background-color: #3c3836;
    color: #ffffff;
    font-family: monospace;
}

label.doc-title {
    color: #ffffff;
    font-family: monospace;
}

label.doc-title-stale {
    color: #fb4934;
    font-family: monospace;
}

separator {
    background-color: #504945;
    min-height: 1px;
}
"#;

fn main() -> glib::ExitCode {
    // strace on a cold launch (docs/LOGS.md) caught GDK blocking main() for
    // 300+ms on a single D-Bus call to /org/freedesktop/portal/desktop
    // (org.freedesktop.portal.Settings) — GTK's built-in query for the
    // system's light/dark preference. The wait is D-Bus activating
    // xdg-desktop-portal because it isn't running yet (the case right
    // after login/reboot, before anything else has used a portal); once
    // it's up, the same call returns in microseconds, which is why only
    // the first launch pays for it. zmenu's CSS below hardcodes its own
    // palette and never reads that preference either way, so the query is
    // pure overhead here. GDK_DEBUG=no-portals (a real, documented GDK4
    // flag — confirmed via `GDK_DEBUG=help`; GTK_DEBUG has no such value
    // despite the similar name) skips it. Set before any GTK/glib call so
    // it's in place before GDK reads it; done via env var (not a public
    // API) since the portal query itself is internal to GtkSettings.
    //
    // With the portal query gone, the next-largest cold-launch cost (see
    // docs/LOGS.md) sits in window realization itself: GTK4's default GL
    // renderer initializes the GPU driver stack (Mesa's Xe kernel driver —
    // GEM_CREATE, VM_BIND, EXEC and hundreds of sync-object ioctls, per
    // strace) the first time anything touches the GPU render node since
    // boot. That's real driver/kernel work, not something file-cache
    // warming reaches. zmenu's UI is flat colors and text with no
    // animations or GPU-bound effects, so there's nothing to lose by
    // rendering it in software instead: GSK_RENDERER=cairo (a real,
    // documented GSK value — confirmed via `GSK_RENDERER=help`) skips GPU
    // initialization entirely. Measured even on an already-warm system,
    // this alone cut present()->realize from ~12ms to ~0.15ms and
    // present()->map (visible) from ~20ms to ~8ms.
    //
    // SAFETY: no other threads exist yet — this is the first line of
    // main(), before GTK, glib, or any thread pool has started.
    unsafe {
        if std::env::var_os("GSK_RENDERER").is_none() {
            std::env::set_var("GSK_RENDERER", "cairo");
        }
        match std::env::var("GDK_DEBUG") {
            Ok(existing) if !existing.is_empty() => {
                std::env::set_var("GDK_DEBUG", format!("{existing},no-portals"));
            }
            _ => std::env::set_var("GDK_DEBUG", "no-portals"),
        }
    }

    timing::init();

    // clap's Parser::parse() handles --help/--version itself (prints and
    // exits) before this ever returns, so the GUI never launches for those
    // either — only the explicit --clean-cache branch below needs its own
    // early return.
    let cli = cli::Cli::parse();
    if cli.clean_cache {
        return match doc_hub::clean_cache() {
            Ok(()) => {
                println!("zmenu: cache cleared.");
                glib::ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("zmenu: failed to clear cache: {err}");
                glib::ExitCode::FAILURE
            }
        };
    }

    // NON_UNIQUE skips GApplication's D-Bus registration/single-instance
    // handshake: zmenu calls app.quit() right after Escape or Enter (see
    // below), so it's never a resident process a second launch could
    // re-activate — that handshake was pure overhead, and a cold D-Bus/dconf
    // config read made it worse on the first launch after a restart.
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    timing::mark("gtk Application built");
    app.connect_activate(build_ui);
    app.run()
}

/// Logical-pixel height (already DPI/scale-adjusted by GDK) of the shortest
/// connected monitor, or `FALLBACK_MONITOR_HEIGHT_PX` if none is available.
fn smallest_monitor_height() -> i32 {
    gdk::Display::default()
        .and_then(|display| {
            display
                .monitors()
                .iter::<gdk::Monitor>()
                .flatten()
                .map(|monitor| monitor.geometry().height())
                .min()
        })
        .unwrap_or(FALLBACK_MONITOR_HEIGHT_PX)
}

/// Bottom layer-shell margin that vertically centers the prompt on a monitor
/// of the given height.
fn centering_bottom_margin(monitor_height: i32) -> i32 {
    ((monitor_height - ENTRY_HEIGHT_ESTIMATE_PX) / 2).max(0)
}

/// Height cap (px) for a panel above the prompt so that the window stops
/// `SCREEN_TOP_GAP_PX` short of the monitor's top edge: the space left there,
/// up to `MAX_LIST_HEIGHT_PX`.
/// `chrome_height` is whatever else shares that space with the panel, the
/// prompt included.
fn panel_height_cap(monitor_height: i32, chrome_height: i32) -> i32 {
    let available = monitor_height
        - centering_bottom_margin(monitor_height)
        - chrome_height
        - SCREEN_TOP_GAP_PX;
    available.clamp(ROW_HEIGHT_ESTIMATE_PX, MAX_LIST_HEIGHT_PX)
}

/// Fits the window to whichever monitor the compositor opens it on: centers
/// the prompt vertically, and caps the panels above it to the space there.
/// That monitor isn't known until the surface is actually shown, so start
/// from a margin that is on-screen on every monitor (a surface placed
/// off-screen may never be reported as entering one), then correct it once
/// GDK reports the real one.
fn fit_to_shown_monitor(
    window: &ApplicationWindow,
    entry: &gtk::Entry,
    list_scroller: &gtk::ScrolledWindow,
    hub: &DocHub,
) {
    window.set_margin(
        Edge::Bottom,
        centering_bottom_margin(smallest_monitor_height()),
    );
    let entry = entry.clone();
    let list_scroller = list_scroller.clone();
    let hub = hub.clone();
    window.connect_realize(move |window| {
        let Some(surface) = window.surface() else {
            return;
        };
        let window = window.downgrade();
        let entry = entry.clone();
        let list_scroller = list_scroller.clone();
        let hub = hub.clone();
        // Only the first monitor counts: a tall result list can later spill
        // onto a monitor stacked above, which must not move the prompt.
        let positioned = Cell::new(false);
        surface.connect_enter_monitor(move |_, monitor| {
            if positioned.replace(true) {
                return;
            }
            let Some(window) = window.upgrade() else {
                return;
            };
            let height = monitor.geometry().height();
            window.set_margin(Edge::Bottom, centering_bottom_margin(height));

            let (_, entry_height, _, _) = entry.measure(gtk::Orientation::Vertical, -1);
            list_scroller.set_max_content_height(panel_height_cap(height, entry_height));
            hub.scroller
                .set_max_content_height(panel_height_cap(height, entry_height + hub.header_height()));
        });
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Fuzzy-finding the program on PATH (docs/SCOPE.md §5.1 S1).
    Search,
    /// Editing args for an already-chosen program; the doc hub is shown
    /// instead of the search list (§5.1 S2).
    Args,
}

/// The program-name token: everything before the first space, or the whole
/// string if there isn't one yet.
fn program_name(text: &str) -> &str {
    text.split(' ').next().unwrap_or("")
}

/// The args tokens after the program name, e.g. `"pacman -Q abc"` ->
/// `["-Q", "abc"]`. Empty if there's no space yet (still on the program
/// name) or nothing typed after it.
fn args_tail(text: &str) -> Vec<String> {
    match text.find(' ') {
        Some(byte_idx) => text[byte_idx + 1..]
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    }
}

/// Whether `key` is a prefix of `args`, token for token. An empty `key`
/// (bare `<program> --help` with no other args) is a prefix of anything.
fn is_prefix(key: &[String], args: &[String]) -> bool {
    key.len() <= args.len() && key.iter().zip(args.iter()).all(|(k, a)| k == a)
}

/// Which stage the prompt is in: Search iff a character typed right now
/// would land *inside the program-name token* (i.e. the cursor is at or
/// before the separating space, not past it) — so it's exactly the range of
/// cursor positions where typing extends the search query. Anywhere past
/// the space, into the args, is Args. See docs/STYLE.md.
fn stage_for(text: &str, cursor: i32) -> Stage {
    match text.find(' ') {
        None => Stage::Search,
        Some(byte_idx) => {
            let space_char_idx = text[..byte_idx].chars().count() as i32;
            if cursor <= space_char_idx {
                Stage::Search
            } else {
                Stage::Args
            }
        }
    }
}

/// Loads `content` into the doc hub and scrolls to the top. Sizing itself
/// isn't handled here — `doc_scroller`'s own GTK properties in `build_ui`
/// (`propagate_natural_height` + `min/max-content-height`) shrink it to fit
/// the content up to the shared cap, same mechanism as the search list.
fn set_doc_content(doc_buffer: &gtk::TextBuffer, doc_scroller: &gtk::ScrolledWindow, content: &str) {
    doc_buffer.set_text(content);
    doc_buffer.place_cursor(&doc_buffer.start_iter());
    doc_scroller.vadjustment().set_value(0.0);
}

/// Which doc is shown for a program, and the args it was picked for — so a
/// later call can tell whether the args are unchanged (keep this selection,
/// whether it came from auto-matching or manual cycling) or have moved on
/// (recompute the default). This is what makes cycling "stick" across
/// redundant re-renders (e.g. cursor-only updates) but still get discarded
/// the moment the user types something that changes the args, per
/// docs/SCOPE.md §5.5.
struct DocSelection {
    args: Vec<String>,
    index: usize,
}

type DocSelections = HashMap<String, DocSelection>;

/// Widgets that make up the doc hub panel, bundled together since most doc
/// hub functions need every one of them and the individual-parameter list
/// was already at the clippy-flagged too-many-arguments point before man
/// pages added a background cache and column-width lookup on top. GTK
/// widgets are cheap reference-counted handles, so cloning the whole bundle
/// per closure costs no more than cloning one of them did.
#[derive(Clone)]
struct DocHub {
    title: gtk::Label,
    separator: gtk::Separator,
    buffer: gtk::TextBuffer,
    scroller: gtk::ScrolledWindow,
    view: gtk::TextView,
    panel: gtk::Box,
}

impl DocHub {
    /// Height (px) of the title and separator above the doc text. Computed
    /// from the font rather than `Widget::measure`, which reports 0 for
    /// widgets that are currently hidden.
    fn header_height(&self) -> i32 {
        const SEPARATOR_HEIGHT_PX: i32 = 1;
        let (_, line_height) = self.title.create_pango_layout(Some("X")).pixel_size();
        line_height + self.title.margin_top() + self.title.margin_bottom() + SEPARATOR_HEIGHT_PX
    }
}

/// A man page fetch's outcome, keyed per `(program, key)` in `ManPageCache`
/// below — `Loading` while the background thread is still working so a
/// second trigger (re-entering S2, or Alt-m pressed twice) doesn't start a
/// duplicate fetch (docs/SCOPE.md §5.6).
#[derive(Clone)]
enum ManPageState {
    Loading,
    Found(String),
    NotFound,
}

/// `program -> (args-prefix key -> fetch state)`, mirroring captured docs'
/// `(program, key)` keying (docs/SCOPE.md §5.5) so a man page slots into
/// the same selection/cycling logic. In-memory only for the running
/// session — see docs/SCOPE.md §5.4 for why this doesn't join the on-disk
/// captured-doc store.
type ManPageCache = HashMap<String, HashMap<Vec<String>, ManPageState>>;

/// The man page name a `(program, key)` pair resolves to, e.g.
/// (`"git"`, `["commit"]`) -> `"git-commit"` — matches how subcommand man
/// pages are conventionally named (docs/SCOPE.md §5.6). An empty key is
/// just the program's own top-level page.
fn man_page_name(program: &str, key: &[String]) -> String {
    if key.is_empty() {
        program.to_string()
    } else {
        format!("{program}-{}", key.join("-"))
    }
}

/// Character columns the doc hub's text area can currently fit, for wrapping
/// man pages (docs/SCOPE.md §5.6). Character width is measured by laying out
/// a run of digits through Pango on the actual doc view, since
/// `PangoFontMetrics::approximate_char_width` is documented as inexact. The
/// available width is the view's allocated width, falling back to
/// `WINDOW_WIDTH_PX` before it has ever been allocated.
fn doc_hub_columns(doc_view: &gtk::TextView) -> u16 {
    const SAMPLE_LEN: usize = 40;

    let layout = doc_view.create_pango_layout(Some(&"0".repeat(SAMPLE_LEN)));
    // `size`, not `pixel_size`: the latter rounds to whole pixels.
    let (sample_width, _) = layout.size();
    let char_width_px =
        f64::from(sample_width) / f64::from(gtk::pango::SCALE) / SAMPLE_LEN as f64;

    let allocated_px = doc_view.width();
    let base_px = if allocated_px > 0 { allocated_px } else { WINDOW_WIDTH_PX };
    columns_fitting(base_px - 2 * DOC_TEXT_MARGIN_PX, char_width_px)
}

/// Whole characters of `char_width_px` that fit in `usable_px`, less a small
/// reserve for the scrollbar. The character width must stay fractional:
/// truncating e.g. 8.8px to 8px overestimates the columns by 10%.
fn columns_fitting(usable_px: i32, char_width_px: f64) -> u16 {
    const SCROLLBAR_RESERVE_COLUMNS: u16 = 2;

    let columns = (f64::from(usable_px) / char_width_px.max(1.0)) as u16;
    columns.saturating_sub(SCROLLBAR_RESERVE_COLUMNS).max(1)
}

/// Kicks off a background `man` lookup for `(program, key)` unless one is
/// already in flight or resolved, so a redundant trigger (re-entering S2
/// for the same program, Alt-m pressed twice) is a no-op. Runs the
/// subprocess on its own OS thread and polls for the result on a short
/// local timeout instead of blocking the GTK main loop at all (docs/SCOPE.md
/// §5.6) — `on_done` runs once the result lands in `cache`, whatever it was.
fn fetch_man_page_async(
    program: &str,
    key: &[String],
    columns: u16,
    cache: &Rc<RefCell<ManPageCache>>,
    on_done: impl Fn() + 'static,
) {
    if cache.borrow().get(program).and_then(|m| m.get(key)).is_some() {
        return;
    }
    cache
        .borrow_mut()
        .entry(program.to_string())
        .or_default()
        .insert(key.to_vec(), ManPageState::Loading);

    let name = man_page_name(program, key);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(man_page::render(&name, columns));
    });

    let cache = cache.clone();
    let program = program.to_string();
    let key = key.to_vec();
    glib::source::timeout_add_local(std::time::Duration::from_millis(20), move || {
        match rx.try_recv() {
            Ok(result) => {
                cache.borrow_mut().entry(program.clone()).or_default().insert(
                    key.clone(),
                    result.map(ManPageState::Found).unwrap_or(ManPageState::NotFound),
                );
                on_done();
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => glib::ControlFlow::Break,
        }
    });
}

/// One entry in the doc hub's cycle list — either a fetched man page or a
/// disk-persisted captured `--help` doc (`doc_hub::DocEntry`). Unified so
/// selection/cycling/staleness logic (`default_doc_index`,
/// `render_doc_hub_at`) doesn't need to know which kind it's looking at;
/// see docs/SCOPE.md §5.6.
enum DocPanelEntry {
    Man { key: Vec<String>, title: String, content: String },
    Captured(doc_hub::DocEntry),
}

impl DocPanelEntry {
    fn key(&self) -> &[String] {
        match self {
            DocPanelEntry::Man { key, .. } => key,
            DocPanelEntry::Captured(entry) => &entry.key,
        }
    }

    fn title(&self) -> &str {
        match self {
            DocPanelEntry::Man { title, .. } => title,
            DocPanelEntry::Captured(entry) => &entry.command,
        }
    }

    fn content(&self) -> String {
        match self {
            DocPanelEntry::Man { content, .. } => content.clone(),
            DocPanelEntry::Captured(entry) => doc_hub::load_doc_content(entry)
                .unwrap_or_else(|| "zmenu: this doc's saved content is missing on disk.".to_string()),
        }
    }

    fn is_man(&self) -> bool {
        matches!(self, DocPanelEntry::Man { .. })
    }
}

/// Orders two doc entries by relevance to the currently-typed `args`: a key
/// that's a prefix of `args` sorts before one that isn't; among prefix
/// matches, the longer (more specific) key wins; among non-matches,
/// alphabetical by key. Man pages win a tie against a captured doc at
/// equal specificity either way (docs/SCOPE.md §5.6). Extracted from
/// `doc_panel_entries`'s sort so it can be unit-tested directly against a
/// hand-built list, without needing `doc_hub`'s on-disk captured docs.
fn doc_relevance_order(a: &DocPanelEntry, b: &DocPanelEntry, args: &[String]) -> std::cmp::Ordering {
    let man_first = |a: &DocPanelEntry, b: &DocPanelEntry| b.is_man().cmp(&a.is_man());
    match (is_prefix(a.key(), args), is_prefix(b.key(), args)) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        (true, true) => b.key().len().cmp(&a.key().len()).then_with(|| man_first(a, b)),
        (false, false) => a.key().cmp(b.key()).then_with(|| man_first(a, b)),
    }
}

/// All docs available for `program`, ordered by relevance to the
/// currently-typed `args` rather than a fixed program-wide order. Entries
/// whose key is a prefix of `args` sort first ("candidates" in
/// docs/SCOPE.md §5.5's terms), ranked by longest-key-first (most specific
/// wins) with man before captured on a length tie (§5.6) — this is also
/// what makes `default_doc_index` below trivial: index 0 of this list
/// already *is* the correct default pick. Everything else (docs for a
/// *different* subcommand of the same program) follows, grouped
/// alphabetically by key with the same man-before-captured tie-break.
///
/// This ordering is also what `Ctrl-Shift-Left`/`Right` cycling walks. It
/// used to be a fixed man-then-alphabetical order independent of what was
/// typed, which meant cycling from the best match for the current args
/// could land on a doc for a completely unrelated subcommand before
/// reaching the next-best match for the one actually being typed — e.g.
/// typing `git log` and cycling from `man git-log` landing on `git add
/// --help` instead of `git log --help`. Ranking the whole list by
/// relevance fixes both default-selection and cycling with one mechanism
/// instead of two.
///
/// A man page still `Loading`, not found, or never triggered contributes
/// nothing yet; the hub just shows whatever else is available until a
/// fetch lands and re-renders.
fn doc_panel_entries(program: &str, man_cache: &ManPageCache, args: &[String]) -> Vec<DocPanelEntry> {
    let mut entries: Vec<DocPanelEntry> = man_cache
        .get(program)
        .into_iter()
        .flat_map(|by_key| by_key.iter())
        .filter_map(|(key, state)| match state {
            ManPageState::Found(content) => Some(DocPanelEntry::Man {
                title: format!("man {}", man_page_name(program, key)),
                key: key.clone(),
                content: content.clone(),
            }),
            _ => None,
        })
        .collect();

    entries.extend(
        doc_hub::docs_for_program(program)
            .into_iter()
            .map(DocPanelEntry::Captured),
    );

    entries.sort_by(|a, b| doc_relevance_order(a, b, args));
    entries
}

/// The default doc to show for `args`: index 0 if it's actually a prefix
/// match (`doc_panel_entries` already sorted the best-matching candidate
/// there), else fall back to `previous` (a prior selection for this
/// program, manual or auto) if it's still in range, else index 0 anyway —
/// "the first doc in cycle order" per docs/SCOPE.md §5.5's fallback rule,
/// which this list's ordering already provides for free. `docs` must be
/// non-empty.
fn default_doc_index(docs: &[DocPanelEntry], args: &[String], previous: Option<usize>) -> usize {
    let best_is_candidate = docs.first().is_some_and(|d| is_prefix(d.key(), args));
    if best_is_candidate {
        0
    } else {
        previous.filter(|&i| i < docs.len()).unwrap_or(0)
    }
}

/// Pure rendering: shows `docs[index]` (or the empty-state placeholder if
/// `docs` is empty) with no selection logic of its own.
fn render_doc_hub_at(docs: &[DocPanelEntry], index: usize, args: &[String], program: &str, hub: &DocHub) {
    let Some(selected) = docs.get(index) else {
        hub.title.set_visible(false);
        hub.separator.set_visible(false);
        set_doc_content(
            &hub.buffer,
            &hub.scroller,
            &format!(
                "No documentation captured yet for `{program}`.\n\n\
                 Type its help flags (e.g. --help) after the program name, \
                 then press Alt-h to capture and save the output here."
            ),
        );
        return;
    };

    hub.title.set_text(selected.title());
    hub.title.set_visible(true);
    hub.separator.set_visible(true);
    if is_prefix(selected.key(), args) {
        hub.title.remove_css_class("doc-title-stale");
    } else {
        hub.title.add_css_class("doc-title-stale");
    }
    set_doc_content(&hub.buffer, &hub.scroller, &selected.content());
}

/// Selects (auto-matching unless the args are unchanged from a previous
/// selection, manual or not — see `DocSelection`) and renders the doc hub
/// for `program`/`args`. Independent of the current stage: help capture
/// needs to force this regardless of cursor position, and doc cycling
/// needs to set an explicit index rather than auto-select — both call
/// `render_doc_hub_at` directly instead of this, see below.
fn render_doc_hub(
    program: &str,
    args: &[String],
    selections: &RefCell<DocSelections>,
    man_cache: &ManPageCache,
    hub: &DocHub,
) {
    let docs = doc_panel_entries(program, man_cache, args);
    if docs.is_empty() {
        selections.borrow_mut().remove(program);
        render_doc_hub_at(&docs, 0, args, program, hub);
        return;
    }

    let mut selections = selections.borrow_mut();
    let index = match selections.get(program) {
        Some(sel) if sel.args == args => sel.index,
        previous => default_doc_index(&docs, args, previous.map(|s| s.index)),
    };
    selections.insert(
        program.to_string(),
        DocSelection { args: args.to_vec(), index },
    );
    drop(selections);

    render_doc_hub_at(&docs, index, args, program, hub);
}

/// Steps the shown doc for `program` by `delta` (wrapping), per
/// docs/SCOPE.md §5.5's cycling. No-op if the program has no docs.
fn cycle_doc(
    program: &str,
    args: &[String],
    delta: i32,
    selections: &RefCell<DocSelections>,
    man_cache: &ManPageCache,
    hub: &DocHub,
) {
    let docs = doc_panel_entries(program, man_cache, args);
    if docs.is_empty() {
        return;
    }

    let mut selections = selections.borrow_mut();
    let current = match selections.get(program) {
        Some(sel) if sel.args == args => sel.index,
        _ => 0,
    };
    let index = (current as i32 + delta).rem_euclid(docs.len() as i32) as usize;
    selections.insert(
        program.to_string(),
        DocSelection { args: args.to_vec(), index },
    );
    drop(selections);

    render_doc_hub_at(&docs, index, args, program, hub);
}

/// The leading args tokens that look like subcommands rather than flags —
/// stops at the first token starting with `-`, e.g. `["commit", "-m"]` ->
/// `["commit"]`. Used to build the adaptive-manpage lookup key
/// (docs/SCOPE.md §5.6): real subcommand-keyed man pages (`git-commit`,
/// `docker-container-ls`) are named after the subcommand path, not flags.
fn subcommand_tokens(args: &[String]) -> &[String] {
    let end = args.iter().take_while(|a| !a.starts_with('-')).count();
    &args[..end]
}

/// The subcommand path (`subcommand_tokens`) that's actually finished being
/// typed — i.e. excluding a trailing token the cursor is still positioned
/// to extend. Mirrors `stage_for`'s "would a character typed right now
/// extend this" cursor reasoning, generalized from the S1/S2 program-name
/// boundary to the last args token, so the adaptive-manpage auto-fetch
/// below (docs/SCOPE.md §5.6) triggers once a subcommand word is
/// word-delimited (space typed after it) rather than once per keystroke
/// while it's still being written — fetching `man` on every partial word
/// (`comm`, `commi`, `commit`) would be both wasteful and wrong.
fn completed_subcommand_tokens(text: &str, cursor: i32) -> Vec<String> {
    let cursor_byte_idx = text
        .char_indices()
        .nth(cursor.max(0) as usize)
        .map_or(text.len(), |(i, _)| i);
    let before_cursor = &text[..cursor_byte_idx];
    let Some(space_idx) = before_cursor.find(' ') else {
        return Vec::new();
    };
    let args_before_cursor = &before_cursor[space_idx + 1..];
    let mut tokens: Vec<String> = args_before_cursor.split_whitespace().map(str::to_string).collect();
    let last_token_ready = tokens.is_empty() || args_before_cursor.ends_with(char::is_whitespace);
    if !last_token_ready {
        tokens.pop();
    }
    subcommand_tokens(&tokens).to_vec()
}

/// Re-renders the doc hub for whatever's actually in `entry` right now,
/// rather than trusting values captured when a background fetch was kicked
/// off — the prompt may have moved on by the time it lands. Always clears
/// any cached selection for the program first, forcing a fresh
/// longest-prefix auto-selection instead of `render_doc_hub`'s normal
/// "keep it if args are unchanged" stickiness: every caller here
/// represents new information becoming available (a capture or man page
/// fetch just landed) or an explicit re-evaluate request (`Alt-h`/`Alt-m`),
/// not an incidental re-render like a cursor move — reusing a selection
/// computed *before* that new doc existed is exactly how a freshly-landed,
/// more specific man page (e.g. `git-commit` completing after `git`'s own
/// page was already showing) failed to displace it (docs/SCOPE.md §5.6).
fn rerender_doc_hub(entry: &gtk::Entry, doc_selections: &RefCell<DocSelections>, man_cache: &ManPageCache, hub: &DocHub) {
    let text = entry.text();
    let program = program_name(&text);
    doc_selections.borrow_mut().remove(program);
    render_doc_hub(program, &args_tail(&text), doc_selections, man_cache, hub);
}

/// Refreshes whichever of the search list / doc hub the current stage calls
/// for, and hides the other one. Entering Args stage (S2) also triggers two
/// background man page fetches if they haven't run yet (docs/SCOPE.md
/// §5.6): the program's own default page, and — once at least one
/// subcommand word has been word-delimited — the adaptive-manpage page for
/// the subcommand path typed so far, the same lookup `Alt-m` triggers
/// manually. Both fetches are lazy (never pre-fetched for every `PATH`
/// binary) and no-ops once already loading/resolved, so this running on
/// every keystroke in Args stage doesn't spawn a fetch per keystroke.
#[allow(clippy::too_many_arguments)]
fn update_view(
    entry: &gtk::Entry,
    candidates: &[String],
    list_box: &gtk::ListBox,
    scroller: &gtk::ScrolledWindow,
    shown: &RefCell<Vec<String>>,
    doc_selections: &Rc<RefCell<DocSelections>>,
    man_cache: &Rc<RefCell<ManPageCache>>,
    hub: &DocHub,
) {
    let text = entry.text();
    match stage_for(&text, entry.position()) {
        Stage::Search => {
            hub.panel.set_visible(false);
            refilter(program_name(&text), candidates, list_box, scroller, shown, entry);
        }
        Stage::Args => {
            scroller.set_visible(false);
            let program = program_name(&text);
            let columns = doc_hub_columns(&hub.view);

            let on_fetched = {
                let entry = entry.clone();
                let doc_selections = doc_selections.clone();
                let man_cache = man_cache.clone();
                let hub = hub.clone();
                move || rerender_doc_hub(&entry, &doc_selections, &man_cache.borrow(), &hub)
            };
            fetch_man_page_async(program, &[], columns, man_cache, on_fetched.clone());

            let completed_key = completed_subcommand_tokens(&text, entry.position());
            if !completed_key.is_empty() {
                fetch_man_page_async(program, &completed_key, columns, man_cache, on_fetched);
            }

            render_doc_hub(program, &args_tail(&text), doc_selections, &man_cache.borrow(), hub);
            hub.panel.set_visible(true);
        }
    }
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(CSS);
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("no default display"),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn build_ui(app: &Application) {
    timing::mark("build_ui entered (activate signal fired)");
    timing::time("load_css", load_css);

    // Populated asynchronously below, off the main thread: scanning every
    // `PATH` directory can hit real disk I/O on a cold cache (the first
    // launch after boot/restart), and blocking here would delay
    // `window.present()`/keyboard grab by however long that scan takes.
    // Starting empty and filling in once the scan lands keeps the window
    // and keyboard responsive immediately, matching dmenu's instant-typing
    // feel; the search list itself only appears once a query is typed
    // (see `refilter`), so an empty `candidates` in the meantime is
    // invisible unless the scan is still running when typing starts.
    let candidates: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    let window = ApplicationWindow::builder()
        .application(app)
        .title("zmenu")
        .decorated(false)
        .default_width(640)
        .resizable(false)
        .build();
    timing::mark("ApplicationWindow built");

    // Turn the window into a wlr-layer-shell surface (must happen before it's
    // realized). Anchored to the bottom edge only: layer-shell centers a
    // surface along any axis it isn't anchored on, so horizontal centering is
    // right on any monitor without knowing its width. The bottom anchor keeps
    // the prompt (the last child in the box below) fixed on screen as the
    // result list above it grows or shrinks — see docs/SCOPE.md §5.2 and
    // docs/STYLE.md.
    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_namespace(Some("zmenu"));
    window.set_anchor(Edge::Bottom, true);
    // Exclusive: grab keyboard focus immediately on map, no click needed —
    // this is a keyboard-driven launcher, so on-demand focus would be wrong.
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    timing::mark("layer shell configured");

    window.connect_realize(|_| timing::mark("window: realize"));
    window.connect_map(|_| timing::mark("window: map (compositor-visible)"));

    let list_box = gtk::ListBox::new();
    list_box.set_selection_mode(gtk::SelectionMode::Single);

    // No list is shown at all until there are matches (refilter toggles
    // visibility). propagate_natural_height + max_content_height makes the
    // scroller shrink to fit however many rows there are, capped at
    // MAX_LIST_HEIGHT_PX. vscrollbar_policy starts at Never but is flipped
    // dynamically in `refilter` based on how many rows there are — see the
    // comment there for why it can't just be one or the other.
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list_box)
        .vexpand(false)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .min_content_height(0)
        .max_content_height(MAX_LIST_HEIGHT_PX)
        .visible(false)
        .build();

    // Doc hub (S2): read-only, shown instead of the search list once the
    // cursor moves past the program name into its args — see `update_view`.
    //
    // Shrinks to fit its content up to MAX_LIST_HEIGHT_PX, same as the
    // search list's `scroller` below, and for the same reason that one
    // works: `vscrollbar_policy(Automatic)` (not `Never`) makes GTK
    // actually honor `min/max-content-height`, and `propagate_natural_height`
    // is what makes the *natural* (shrink-to-fit) size follow the child's
    // content within that clamp. Per gtk_scrolled_window_measure(), Never
    // unconditionally sizes to fit all content regardless of
    // min/max-content-height, which both breaks the cap for long content
    // and is irrelevant to shrinking for short content — Automatic is
    // required for both halves of "shrink to fit, capped".
    let doc_buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    let doc_view = gtk::TextView::builder()
        .buffer(&doc_buffer)
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .hexpand(true)
        .width_request(WINDOW_WIDTH_PX)
        .left_margin(DOC_TEXT_MARGIN_PX)
        .right_margin(DOC_TEXT_MARGIN_PX)
        .top_margin(4)
        .bottom_margin(4)
        .build();
    let doc_scroller = gtk::ScrolledWindow::builder()
        .child(&doc_view)
        .vexpand(false)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_height(true)
        .min_content_height(0)
        .max_content_height(MAX_LIST_HEIGHT_PX)
        .build();

    // Title/hline header above the doc content, showing the exact command
    // the shown doc was captured with — same font size as the body (no
    // "heading" styling), red when the shown doc isn't actually a prefix
    // match for what's currently typed: it's still shown as a fallback
    // (better than nothing), but the color warns that it may not apply to
    // the args as they stand right now (docs/SCOPE.md §5.5).
    let doc_title = gtk::Label::builder()
        .xalign(0.0)
        .margin_start(8)
        .margin_end(8)
        .margin_top(4)
        .margin_bottom(4)
        .build();
    doc_title.add_css_class("doc-title");
    let doc_separator = gtk::Separator::new(gtk::Orientation::Horizontal);

    let doc_panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    doc_panel.append(&doc_title);
    doc_panel.append(&doc_separator);
    doc_panel.append(&doc_scroller);
    doc_panel.set_visible(false);

    let entry = gtk::Entry::builder().placeholder_text("Run...").build();

    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.append(&scroller);
    container.append(&doc_panel);
    container.append(&entry);
    window.set_child(Some(&container));

    // Bundled once the individual widgets above are built — see `DocHub`.
    let hub = DocHub {
        title: doc_title,
        separator: doc_separator,
        buffer: doc_buffer,
        scroller: doc_scroller,
        view: doc_view,
        panel: doc_panel,
    };
    fit_to_shown_monitor(&window, &entry, &scroller, &hub);

    // Currently displayed (filtered) results, kept in sync with `list_box`'s
    // rows so keyboard navigation and launch can look up a row's command by
    // index without re-parsing widgets.
    let shown: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    // Which doc is shown per program, and for what args — see `DocSelection`.
    let doc_selections: Rc<RefCell<DocSelections>> = Rc::new(RefCell::new(HashMap::new()));
    // Fetched man pages, in-memory only for this run — see `ManPageCache`.
    let man_cache: Rc<RefCell<ManPageCache>> = Rc::new(RefCell::new(HashMap::new()));

    update_view(
        &entry,
        &candidates.borrow(),
        &list_box,
        &scroller,
        &shown,
        &doc_selections,
        &man_cache,
        &hub,
    );

    // Off-thread PATH scan (see `candidates`'s declaration above): once it
    // lands, refresh whichever view is current so a query typed while the
    // scan was still running picks up the full candidate list.
    glib::spawn_future_local({
        let candidates = candidates.clone();
        let entry = entry.clone();
        let list_box = list_box.clone();
        let scroller = scroller.clone();
        let shown = shown.clone();
        let doc_selections = doc_selections.clone();
        let man_cache = man_cache.clone();
        let hub = hub.clone();
        async move {
            timing::mark("PATH scan: spawning off main thread");
            if let Ok(found) = gio::spawn_blocking(|| timing::time("PATH scan", apps::path_executables)).await {
                timing::mark("PATH scan: result received on main thread");
                *candidates.borrow_mut() = found;
                update_view(
                    &entry,
                    &candidates.borrow(),
                    &list_box,
                    &scroller,
                    &shown,
                    &doc_selections,
                    &man_cache,
                    &hub,
                );
            }
        }
    });

    entry.connect_changed({
        let candidates = candidates.clone();
        let list_box = list_box.clone();
        let scroller = scroller.clone();
        let shown = shown.clone();
        let doc_selections = doc_selections.clone();
        let man_cache = man_cache.clone();
        let hub = hub.clone();
        move |entry| {
            update_view(
                entry,
                &candidates.borrow(),
                &list_box,
                &scroller,
                &shown,
                &doc_selections,
                &man_cache,
                &hub,
            );
        }
    });

    // Cursor can move (arrows, Home/End, click) without the text changing —
    // that alone can flip Search<->Args, so it needs its own hook.
    entry.connect_notify_local(Some("cursor-position"), {
        let candidates = candidates.clone();
        let list_box = list_box.clone();
        let scroller = scroller.clone();
        let shown = shown.clone();
        let doc_selections = doc_selections.clone();
        let man_cache = man_cache.clone();
        let hub = hub.clone();
        move |entry, _pspec| {
            update_view(
                entry,
                &candidates.borrow(),
                &list_box,
                &scroller,
                &shown,
                &doc_selections,
                &man_cache,
                &hub,
            );
        }
    });

    let key_controller = gtk::EventControllerKey::new();
    key_controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    key_controller.connect_key_pressed({
        let app = app.clone();
        let list_box = list_box.clone();
        let scroller = scroller.clone();
        let entry = entry.clone();
        let shown = shown.clone();
        let doc_selections = doc_selections.clone();
        let man_cache = man_cache.clone();
        let hub = hub.clone();
        move |_controller, keyval, _keycode, state| {
            let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
            let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
            let alt = state.contains(gdk::ModifierType::ALT_MASK);
            match keyval {
                gdk::Key::Escape => {
                    app.quit();
                    glib::Propagation::Stop
                }
                gdk::Key::Return | gdk::Key::KP_Enter => {
                    let stage = stage_for(&entry.text(), entry.position());
                    if let Some(cmd) = selected_or_typed(stage, &list_box, &entry) {
                        launch(&cmd);
                    }
                    app.quit();
                    glib::Propagation::Stop
                }
                // Help capture (Alt-h): run whatever's currently typed (e.g.
                // `git --help`), capture its stdout, save it, and show it in
                // the doc hub — regardless of cursor position, since
                // invoking this is an explicit request to see the result.
                // docs/SCOPE.md §5.3.
                gdk::Key::h if alt => {
                    let text = entry.text();
                    if doc_hub::capture_help(&text).is_some() {
                        // rerender_doc_hub forces a fresh auto-selection —
                        // the new/updated capture should generally become
                        // the shown doc, not whatever was selected before.
                        rerender_doc_hub(&entry, &doc_selections, &man_cache.borrow(), &hub);
                        scroller.set_visible(false);
                        hub.panel.set_visible(true);
                    }
                    glib::Propagation::Stop
                }
                // Adaptive-manpage (Alt-m): look up the man page named after
                // the currently-typed subcommand path (e.g. `git commit` ->
                // `git-commit`, docs/SCOPE.md §5.6), fetching it in the
                // background if it isn't cached yet. Reuses the doc hub's
                // existing longest-prefix selection (like Alt-h) rather than
                // a bespoke "pin this doc" path: once resolved it's just
                // another entry in the program's doc list, and already
                // outranks shorter/captured-doc matches for as long as the
                // typed args still start with its subcommand key. On a miss,
                // briefly says so before falling back to whatever the normal
                // selection would already show.
                gdk::Key::m if alt => {
                    let text = entry.text();
                    let program = program_name(&text).to_string();
                    let key = subcommand_tokens(&args_tail(&text)).to_vec();
                    let columns = doc_hub_columns(&hub.view);

                    let on_ready = {
                        let entry = entry.clone();
                        let doc_selections = doc_selections.clone();
                        let man_cache = man_cache.clone();
                        let hub = hub.clone();
                        let scroller = scroller.clone();
                        let program = program.clone();
                        let key = key.clone();
                        move || {
                            let found = matches!(
                                man_cache.borrow().get(&program).and_then(|m| m.get(&key)),
                                Some(ManPageState::Found(_))
                            );
                            if found {
                                rerender_doc_hub(&entry, &doc_selections, &man_cache.borrow(), &hub);
                                scroller.set_visible(false);
                                hub.panel.set_visible(true);
                                return;
                            }

                            let name = man_page_name(&program, &key);
                            set_doc_content(
                                &hub.buffer,
                                &hub.scroller,
                                &format!("zmenu: no man page found for `{name}`."),
                            );
                            hub.title.set_text(&format!("man {name}"));
                            hub.title.set_visible(true);
                            hub.title.add_css_class("doc-title-stale");
                            hub.separator.set_visible(true);
                            scroller.set_visible(false);
                            hub.panel.set_visible(true);

                            // Brief failure message, then fall back to
                            // whatever the normal selection would already
                            // show (docs/SCOPE.md §5.6) — args re-read fresh
                            // from the entry rather than trusting what was
                            // typed when Alt-m was pressed.
                            let entry = entry.clone();
                            let doc_selections = doc_selections.clone();
                            let man_cache = man_cache.clone();
                            let hub = hub.clone();
                            glib::source::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
                                rerender_doc_hub(&entry, &doc_selections, &man_cache.borrow(), &hub);
                            });
                        }
                    };

                    // Bound to a `let` rather than matched on directly: a
                    // match scrutinee's temporaries live until the end of
                    // the whole match (all arms), so matching on
                    // `man_cache.borrow()....cloned()` directly would keep
                    // that `Ref` alive into the `None` arm below and panic
                    // on its `cache.borrow_mut()`.
                    let cached = man_cache.borrow().get(&program).and_then(|m| m.get(&key)).cloned();
                    match cached {
                        Some(ManPageState::Found(_)) | Some(ManPageState::NotFound) => on_ready(),
                        Some(ManPageState::Loading) => {} // already in flight
                        None => fetch_man_page_async(&program, &key, columns, &man_cache, on_ready),
                    }
                    glib::Propagation::Stop
                }
                // Doc cycling: cycle through all saved docs for the current
                // program, scoped to whatever's typed regardless of stage
                // (same cursor-position independence as help capture) —
                // docs/SCOPE.md §5.3/§5.5.
                gdk::Key::Left if ctrl && shift => {
                    let text = entry.text();
                    cycle_doc(
                        program_name(&text),
                        &args_tail(&text),
                        -1,
                        &doc_selections,
                        &man_cache.borrow(),
                        &hub,
                    );
                    scroller.set_visible(false);
                    hub.panel.set_visible(true);
                    glib::Propagation::Stop
                }
                gdk::Key::Right if ctrl && shift => {
                    let text = entry.text();
                    cycle_doc(
                        program_name(&text),
                        &args_tail(&text),
                        1,
                        &doc_selections,
                        &man_cache.borrow(),
                        &hub,
                    );
                    scroller.set_visible(false);
                    hub.panel.set_visible(true);
                    glib::Propagation::Stop
                }
                // Doc hub scrolling — docs/SCOPE.md §5.3. Intercepted
                // unconditionally (not gated on Args stage) so these always
                // shadow GtkEntry's own Ctrl-k/Ctrl-u (delete to end/start
                // of line); scroll_doc_hub no-ops if the hub isn't shown.
                gdk::Key::j if ctrl => {
                    scroll_doc_hub(&hub.scroller, &hub.panel, false, 1);
                    glib::Propagation::Stop
                }
                gdk::Key::k if ctrl => {
                    scroll_doc_hub(&hub.scroller, &hub.panel, false, -1);
                    glib::Propagation::Stop
                }
                gdk::Key::d if ctrl => {
                    scroll_doc_hub(&hub.scroller, &hub.panel, true, 1);
                    glib::Propagation::Stop
                }
                gdk::Key::u if ctrl => {
                    scroll_doc_hub(&hub.scroller, &hub.panel, true, -1);
                    glib::Propagation::Stop
                }
                gdk::Key::Down => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), 1);
                    glib::Propagation::Stop
                }
                // Tab/Shift-Tab don't move the selection (docs/STYLE.md) —
                // in Search stage they commit the selected result into the
                // prompt, same as clicking it. Scoped to Search stage only:
                // in Args stage list_box can still hold a stale selection
                // from before the space was typed (its rows aren't cleared
                // on stage switch, just hidden), and committing that would
                // clobber typed args.
                gdk::Key::Tab | gdk::Key::ISO_Left_Tab
                    if stage_for(&entry.text(), entry.position()) == Stage::Search =>
                {
                    if let Some(name) = selected_row_text(&list_box) {
                        commit_to_prompt(&entry, &name);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::Up => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), -1);
                    glib::Propagation::Stop
                }
                gdk::Key::n if ctrl => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), 1);
                    glib::Propagation::Stop
                }
                gdk::Key::p if ctrl => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), -1);
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        }
    });
    window.add_controller(key_controller);

    timing::mark("window.present() about to be called");
    window.present();
    entry.grab_focus();
    timing::mark("entry.grab_focus() called");
}

fn refilter(
    query: &str,
    candidates: &[String],
    list_box: &gtk::ListBox,
    scroller: &gtk::ScrolledWindow,
    shown: &RefCell<Vec<String>>,
    entry: &gtk::Entry,
) {
    while let Some(child) = list_box.first_child() {
        list_box.remove(&child);
    }

    // (name, indices of chars in `name` that matched `query`, for highlighting)
    // Nothing typed yet -> no list at all, per docs/STYLE.md. All matches are
    // kept (not capped) so cycling can reach every one of them, even with
    // hundreds/thousands of matches — only MAX_LIST_HEIGHT_PX's visible
    // window is capped, not the underlying match/row count.
    let top: Vec<(String, Vec<usize>)> = if query.is_empty() {
        Vec::new()
    } else {
        let matcher = SkimMatcherV2::default();
        let mut scored: Vec<(i64, &String, Vec<usize>)> = candidates
            .iter()
            .filter_map(|c| {
                matcher
                    .fuzzy_indices(c, query)
                    .map(|(score, indices)| (score, c, indices))
            })
            .collect();
        scored.sort_by_key(|s| std::cmp::Reverse(s.0));
        scored
            .into_iter()
            .map(|(_, c, indices)| (c.clone(), indices))
            .collect()
    };

    // `top` is sorted best-match-first; rendered in reverse so the closest
    // match ends up in the last (bottom) row, right above the prompt, per
    // docs/STYLE.md — least-relevant matches are further away, up top.
    for (name, match_indices) in top.iter().rev() {
        let label = gtk::Label::new(None);
        label.set_markup(&highlight_markup(name, match_indices));
        label.set_xalign(0.0);
        label.set_margin_start(8);
        label.set_margin_end(8);
        label.set_margin_top(4);
        label.set_margin_bottom(4);

        // Clicking a row commits that command into the prompt (cursor at
        // the end, so args can be typed straight after), same as if the
        // user had typed it out themselves — it doesn't launch on its own.
        // Tab does the same thing to the currently-selected row instead of
        // cycling the selection — see key_controller.
        let click = gtk::GestureClick::new();
        click.connect_released({
            let entry = entry.clone();
            let name = name.clone();
            move |_gesture, _n_press, _x, _y| {
                commit_to_prompt(&entry, &name);
            }
        });
        label.add_controller(click);

        list_box.append(&label);
    }
    // Default selection is the closest match, now the last (bottom) row.
    if let Some(last) = list_box.row_at_index(top.len() as i32 - 1) {
        list_box.select_row(Some(&last));
    }
    // Scroll to the bottom so the closest match is visible without the user
    // having to scroll up first. Deferred to idle so it runs after GTK has
    // laid out the new rows and `vadjustment().upper()` reflects them.
    if !top.is_empty() {
        let scroller = scroller.clone();
        glib::idle_add_local_once(move || {
            let adj = scroller.vadjustment();
            adj.set_value(adj.upper() - adj.page_size());
        });
    }
    scroller.set_visible(!top.is_empty());

    // Scrollbar policy has to flip dynamically: `Never` gives the list its
    // shrink-to-fit look with no stray gap for a short list (a
    // `PolicyType::Automatic` scrollbar, even never drawn, makes GTK
    // reserve extra minimum height for a handful of rows — the very gap
    // this was `Never` to begin with), but per
    // gtk_scrolled_window_measure(), `Never` also makes GTK ignore
    // `max-content-height` entirely and grow to fit ALL rows, which is
    // exactly wrong once there are more matches than fit in the cap. Using
    // `Never` only while the list is conservatively short enough to be
    // guaranteed under the cap anyway gets both: no gap when short, a real
    // cap once it's long enough that "gap or not" isn't visible either way.
    let likely_fits_uncapped = top.len() as i32 * ROW_HEIGHT_ESTIMATE_PX <= scroller.max_content_height();
    scroller.set_vscrollbar_policy(if likely_fits_uncapped {
        gtk::PolicyType::Never
    } else {
        gtk::PolicyType::Automatic
    });

    *shown.borrow_mut() = top.into_iter().map(|(name, _)| name).collect();
}

/// Renders `text` as Pango markup with the characters at `match_indices` (as
/// produced by `fuzzy_matcher`'s char-indexed match positions) bolded and
/// colored, fzf-style.
fn highlight_markup(text: &str, match_indices: &[usize]) -> String {
    let match_indices: HashSet<usize> = match_indices.iter().copied().collect();
    let mut markup = String::new();
    for (i, ch) in text.chars().enumerate() {
        let escaped = glib::markup_escape_text(&ch.to_string());
        if match_indices.contains(&i) {
            markup.push_str(&format!(
                "<span weight=\"bold\" foreground=\"{MATCH_COLOR}\">{escaped}</span>"
            ));
        } else {
            markup.push_str(&escaped);
        }
    }
    markup
}

fn move_selection(list_box: &gtk::ListBox, scroller: &gtk::ScrolledWindow, len: usize, delta: i32) {
    if len == 0 {
        return;
    }
    let current = list_box.selected_row().map(|r| r.index()).unwrap_or(0);
    let new_index = (current + delta).rem_euclid(len as i32);
    if let Some(row) = list_box.row_at_index(new_index) {
        list_box.select_row(Some(&row));
    }
    scroll_to_index(scroller, new_index, len);
}

/// Keeps `index` visible in `scroller`, scrolling once it comes within
/// `SCROLL_MARGIN` rows of the top/bottom edge (vim `scrolloff`-style),
/// clamped to the start/end of the list. Assumes uniform row heights, which
/// holds here since every row is a single-line label with fixed margins.
fn scroll_to_index(scroller: &gtk::ScrolledWindow, index: i32, len: usize) {
    if len == 0 {
        return;
    }
    let adj = scroller.vadjustment();
    let upper = adj.upper();
    let page_size = adj.page_size();
    if upper <= page_size || page_size <= 0.0 {
        return; // everything fits already, or not laid out yet
    }

    let row_height = upper / len as f64;
    let margin = SCROLL_MARGIN.min((len as i32 - 1) / 2).max(0);
    let first_visible = adj.value() / row_height;
    let last_visible = (adj.value() + page_size) / row_height;

    let mut new_value = adj.value();
    if (index as f64) >= last_visible - margin as f64 {
        new_value = (index + margin + 1) as f64 * row_height - page_size;
    } else if (index as f64) < first_visible + margin as f64 {
        new_value = (index - margin) as f64 * row_height;
    }

    adj.set_value(new_value.clamp(0.0, upper - page_size));
}

/// Scrolls the doc hub by one line (`page: false`) or one page (`page:
/// true`), per docs/SCOPE.md §5.3's Ctrl-jk/Ctrl-du. Uses the
/// `ScrolledWindow`'s own `step_increment`/`page_increment` — `GtkTextView`
/// keeps these tied to its actual line height, so this doesn't need its own
/// pixel-height guess the way `scroll_to_index` above does for the flat
/// list. No-op if the doc hub isn't currently shown, so Ctrl-j/k/d/u are
/// still safe to intercept unconditionally in the key handler (needed
/// regardless of visibility, to shadow `GtkEntry`'s own destructive
/// emacs-style Ctrl-k/Ctrl-u — delete to end/start of line).
fn scroll_doc_hub(doc_scroller: &gtk::ScrolledWindow, doc_panel: &gtk::Box, page: bool, delta: i32) {
    if !doc_panel.is_visible() {
        return;
    }
    let adj = doc_scroller.vadjustment();
    let step = if page { adj.page_increment() } else { adj.step_increment() };
    let new_value = adj.value() + step * delta as f64;
    adj.set_value(new_value.clamp(0.0, (adj.upper() - adj.page_size()).max(0.0)));
}

/// The currently-selected row's command text, if any.
fn selected_row_text(list_box: &gtk::ListBox) -> Option<String> {
    let row = list_box.selected_row()?;
    let label = row.child()?.downcast::<gtk::Label>().ok()?;
    Some(label.text().to_string())
}

/// Commits `name` into the prompt — clicking a result and pressing Tab on
/// the selected one both do this. Appends a trailing space so the cursor
/// lands past it: per `stage_for`, that's already past the program-name
/// token, so this drops straight into Args stage (the doc hub) instead of
/// requiring a separate space keystroke. Sets the text, focuses the entry,
/// and collapses the cursor to a plain one at the end rather than the
/// full-text selection `grab_focus()` leaves by default (see
/// `select_region`'s call site ordering below).
fn commit_to_prompt(entry: &gtk::Entry, name: &str) {
    entry.set_text(&format!("{name} "));
    entry.grab_focus();
    // grab_focus() alone leaves the entire text selected (GTK's default
    // focus-in behavior for entries) — select_region with equal bounds
    // collapses that to a plain cursor, and has to run *after* grab_focus()
    // to override it rather than the other way around.
    entry.select_region(-1, -1);
}

/// The command to launch on Enter. In `Search` stage, prefers the selected
/// fuzzy-match row (falling back to whatever's typed if none); in `Args`
/// stage, a list row selected earlier is stale (the list isn't even shown
/// anymore) so it's ignored in favor of the full typed command + args.
fn selected_or_typed(stage: Stage, list_box: &gtk::ListBox, entry: &gtk::Entry) -> Option<String> {
    if stage == Stage::Search
        && let Some(text) = selected_row_text(list_box)
    {
        return Some(text);
    }
    let text = entry.text().to_string();
    (!text.trim().is_empty()).then_some(text)
}

/// Splits `command_line` on whitespace (no shell involved — no
/// globbing/pipes/quoting) and spawns it directly, so typed args are
/// actually passed to the program instead of becoming part of a single
/// (nonexistent) binary name.
fn launch(command_line: &str) {
    let mut parts = command_line.split_whitespace();
    let Some(program) = parts.next() else {
        return;
    };
    if let Err(err) = std::process::Command::new(program).args(parts).spawn() {
        eprintln!("zmenu: failed to launch `{command_line}`: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::{columns_fitting, panel_height_cap, completed_subcommand_tokens, default_doc_index, doc_hub, doc_relevance_order, DocPanelEntry};

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn man(key: &[&str]) -> DocPanelEntry {
        DocPanelEntry::Man {
            key: v(key),
            title: format!("man {}", key.join("-")),
            content: String::new(),
        }
    }

    fn captured(key: &[&str]) -> DocPanelEntry {
        DocPanelEntry::Captured(doc_hub::DocEntry {
            command: key.join(" "),
            key: v(key),
            content_hash: "unused-in-these-tests".to_string(),
        })
    }

    fn sort(mut docs: Vec<DocPanelEntry>, args: &[String]) -> Vec<DocPanelEntry> {
        docs.sort_by(|a, b| doc_relevance_order(a, b, args));
        docs
    }

    fn titles(docs: &[DocPanelEntry]) -> Vec<&str> {
        docs.iter().map(|d| d.title()).collect()
    }

    #[test]
    fn longer_prefix_wins_regardless_of_kind() {
        // args = ["b", "c"]: a captured doc keyed ["b"] beats a man page
        // keyed [] (the program's own top-level page) — longer prefix wins
        // no matter which kind it is.
        let docs = sort(vec![man(&[]), captured(&["b"])], &v(&["b", "c"]));
        assert_eq!(titles(&docs), vec!["b", "man "]);
        assert_eq!(default_doc_index(&docs, &v(&["b", "c"]), None), 0);
    }

    #[test]
    fn man_page_wins_a_tied_prefix_length() {
        // args = ["b", "c"]: a man page keyed ["b"] and a captured doc also
        // keyed ["b"] are tied in specificity — the man page wins the tie,
        // regardless of which order they started in.
        for docs in [vec![captured(&["b"]), man(&["b"])], vec![man(&["b"]), captured(&["b"])]] {
            let docs = sort(docs, &v(&["b", "c"]));
            assert_eq!(titles(&docs), vec!["man b", "b"]);
            assert_eq!(default_doc_index(&docs, &v(&["b", "c"]), None), 0);
        }
    }

    #[test]
    fn cycle_order_matches_relevance_not_a_fixed_program_wide_order() {
        // Reproduces the exact reported scenario: typed "git log", docs
        // for both "log" and an unrelated "add" subcommand exist. Cycling
        // must walk the "log"-relevant docs (longest-prefix, man first)
        // before falling through to the unrelated "add" ones — not a fixed
        // man-then-alphabetical order that ignores what's typed.
        let docs = sort(
            vec![man(&[]), man(&["log"]), captured(&["add"]), captured(&["log"])],
            &v(&["log"]),
        );
        assert_eq!(
            titles(&docs),
            vec!["man log", "log", "man ", "add"],
            "expected man-git-log, git-log --help, man-git, git-add --help in that order"
        );
    }

    #[test]
    fn no_args_yet_is_empty() {
        assert_eq!(completed_subcommand_tokens("git", 3), v(&[]));
    }

    #[test]
    fn program_name_with_no_space_is_empty() {
        assert_eq!(completed_subcommand_tokens("git", 0), v(&[]));
    }

    #[test]
    fn just_the_separating_space_is_empty() {
        assert_eq!(completed_subcommand_tokens("git ", 4), v(&[]));
    }

    #[test]
    fn subcommand_still_being_typed_is_not_completed() {
        // "git commit", cursor at the end — "commit" has no trailing
        // delimiter yet, so it isn't done being typed.
        assert_eq!(completed_subcommand_tokens("git commit", 10), v(&[]));
    }

    #[test]
    fn subcommand_word_delimited_by_a_space_is_completed() {
        // "git commit ", cursor at the end — the space closes "commit" off.
        assert_eq!(completed_subcommand_tokens("git commit ", 11), v(&["commit"]));
    }

    #[test]
    fn second_subcommand_still_typing_keeps_first_only() {
        // "git commit -m", cursor at the end: "commit" is closed off by its
        // trailing space, "-m" is a flag so subcommand_tokens stops there.
        assert_eq!(completed_subcommand_tokens("git commit -m", 13), v(&["commit"]));
    }

    #[test]
    fn cursor_moved_back_into_program_name_is_empty() {
        // Cursor placed back inside "git" (before the space) — no args are
        // "before the cursor" from the S1/S2 boundary's perspective.
        assert_eq!(completed_subcommand_tokens("git commit ", 1), v(&[]));
    }

    #[test]
    fn columns_account_for_fractional_character_width() {
        // 70 characters of 8.8px fit in 624px (78 if truncated to 8px),
        // less the two reserved for the scrollbar.
        assert_eq!(columns_fitting(624, 8.8), 68);
    }

    #[test]
    fn columns_never_reach_zero() {
        assert_eq!(columns_fitting(0, 8.8), 1);
    }

    #[test]
    fn panel_keeps_full_height_on_a_tall_monitor() {
        assert_eq!(panel_height_cap(1800, 60), 600);
    }

    #[test]
    fn panel_stops_just_below_the_top_edge_of_a_short_monitor() {
        // 1080 - 515 (bottom margin) - 60 (prompt + header) - 5 (gap).
        assert_eq!(panel_height_cap(1080, 60), 500);
    }
}
