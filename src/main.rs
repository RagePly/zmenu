mod apps;
mod doc_hub;

use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use gtk::gio::prelude::ListModelExt;
use gtk::prelude::*;
use gtk::{gdk, glib, Application, ApplicationWindow};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

const APP_ID: &str = "dev.zmenu.Zmenu";
/// Window width (px). Fixed, and used below to compute the left margin that
/// centers the window horizontally — see `monitor_anchor_margins`.
const WINDOW_WIDTH_PX: i32 = 640;
/// Height cap (px), shared by the two panels that alternate above the
/// prompt. All matches in the search list are selectable/cyclable
/// regardless of count (§ move_selection) — this only caps how much of the
/// list is visible at once, via GTK's propagate-natural-height/
/// max-content-height mechanism, scrolling for the rest. The doc hub can't
/// rely on that mechanism for a wrapping TextView child (see
/// `set_doc_content`) and clamps manually to this same constant instead, so
/// the two stay capped identically.
const MAX_LIST_HEIGHT_PX: i32 = 600;
/// Rough height of the entry row alone (px), used with MAX_LIST_HEIGHT_PX to
/// estimate the window's height at its largest (list fully expanded), so
/// that size can be centered on the monitor — see `monitor_anchor_margins`.
const ENTRY_HEIGHT_ESTIMATE_PX: i32 = 50;
/// Fallback monitor size (px) if none can be queried (see
/// `primary_monitor_size`) — a common 1080p logical size.
const FALLBACK_MONITOR_SIZE_PX: (i32, i32) = (1920, 1080);
/// Number of rows to keep visible past the selection before the list scrolls
/// (vim `scrolloff`-style), on both the top and bottom edge.
const SCROLL_MARGIN: i32 = 2;
/// Conservative estimate of one result row's height (px: label line height +
/// margins + CSS padding), used only to decide whether the list is short
/// enough to safely use `PolicyType::Never` for the scrollbar — see
/// `refilter`'s scrollbar-policy comment for why that matters.
const ROW_HEIGHT_ESTIMATE_PX: i32 = 30;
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
"#;

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

/// Logical-pixel size (already DPI/scale-adjusted by GDK) of the first
/// monitor reported by the display, or `FALLBACK_MONITOR_SIZE_PX` if none is
/// available.
fn primary_monitor_size() -> (i32, i32) {
    gdk::Display::default()
        .and_then(|display| display.monitors().item(0))
        .and_then(|obj| obj.downcast::<gdk::Monitor>().ok())
        .map(|monitor| {
            let geometry = monitor.geometry();
            (geometry.width(), geometry.height())
        })
        .unwrap_or(FALLBACK_MONITOR_SIZE_PX)
}

/// Left/bottom layer-shell margins that center the window horizontally, and
/// vertically center its *largest* possible size (list fully expanded) on
/// the real monitor — so the prompt lands in the same, correctly-centered
/// spot on any screen, regardless of resolution or DPI scaling.
fn monitor_anchor_margins() -> (i32, i32) {
    let (monitor_width, monitor_height) = primary_monitor_size();
    let margin_left = ((monitor_width - WINDOW_WIDTH_PX) / 2).max(0);
    let margin_bottom = ((monitor_height - ENTRY_HEIGHT_ESTIMATE_PX) / 2).max(0);
    (margin_left, margin_bottom)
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

/// Loads `content` into the doc hub, scrolls to the top, and caps the
/// hub's height to match the search list's `MAX_LIST_HEIGHT_PX`.
///
/// The obvious way to get that cap — `ScrolledWindow`'s
/// `propagate-natural-height` + `max-content-height` — doesn't reliably
/// work for a wrapping `TextView` child; it's a confirmed upstream GTK bug
/// (https://gitlab.gnome.org/GNOME/gtk/-/issues/3515), which is also why
/// the search list (whose rows are plain non-wrapping `Label`s, unaffected
/// by that bug) can just use it directly and the doc hub can't. Instead,
/// this measures the buffer's natural height at the fixed prompt width and
/// sets an explicit `size_request`, clamped to the cap — sidestepping that
/// negotiation path entirely.
fn set_doc_content(
    doc_view: &gtk::TextView,
    doc_buffer: &gtk::TextBuffer,
    doc_scroller: &gtk::ScrolledWindow,
    content: &str,
) {
    doc_buffer.set_text(content);
    doc_buffer.place_cursor(&doc_buffer.start_iter());
    doc_scroller.vadjustment().set_value(0.0);

    let (_, natural_height, _, _) = doc_view.measure(gtk::Orientation::Vertical, WINDOW_WIDTH_PX);
    doc_scroller.set_size_request(-1, natural_height.min(MAX_LIST_HEIGHT_PX));
}

/// Refreshes whichever of the search list / doc hub the current stage calls
/// for, and hides the other one.
fn update_view(
    entry: &gtk::Entry,
    candidates: &[String],
    list_box: &gtk::ListBox,
    scroller: &gtk::ScrolledWindow,
    shown: &RefCell<Vec<String>>,
    doc_view: &gtk::TextView,
    doc_buffer: &gtk::TextBuffer,
    doc_scroller: &gtk::ScrolledWindow,
) {
    let text = entry.text();
    match stage_for(&text, entry.position()) {
        Stage::Search => {
            doc_scroller.set_visible(false);
            refilter(program_name(&text), candidates, list_box, scroller, shown, entry);
        }
        Stage::Args => {
            scroller.set_visible(false);
            let program = program_name(&text);
            let content = doc_hub::load_cached_help(program).unwrap_or_else(|| {
                format!(
                    "No documentation captured yet for `{program}`.\n\n\
                     Type its help flags (e.g. --help) after the program name, \
                     then press Alt-h to capture and save the output here."
                )
            });
            set_doc_content(doc_view, doc_buffer, doc_scroller, &content);
            doc_scroller.set_visible(true);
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
    load_css();

    let candidates = Rc::new(apps::path_executables());

    let window = ApplicationWindow::builder()
        .application(app)
        .title("zmenu")
        .decorated(false)
        .default_width(640)
        .resizable(false)
        .build();

    // Turn the window into a wlr-layer-shell surface (must happen before it's
    // realized). Anchored to the bottom-left corner (two perpendicular edges,
    // so the surface isn't stretched) with margins computed from the actual
    // monitor size below, rather than relying on the compositor's own
    // (unspecified, and on at least one setup incorrect) placement of an
    // unanchored surface. Left anchor + a centering margin gives horizontal
    // centering explicitly; bottom anchor + a margin sized for the window's
    // *largest* possible height keeps the prompt (the last child in the box
    // below) fixed on screen as the result list above it grows or shrinks —
    // see docs/SCOPE.md §5.2 and docs/STYLE.md.
    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_namespace(Some("zmenu"));
    window.set_anchor(Edge::Left, true);
    window.set_anchor(Edge::Bottom, true);
    let (margin_left, margin_bottom) = monitor_anchor_margins();
    window.set_margin(Edge::Left, margin_left);
    window.set_margin(Edge::Bottom, margin_bottom);
    // Exclusive: grab keyboard focus immediately on map, no click needed —
    // this is a keyboard-driven launcher, so on-demand focus would be wrong.
    window.set_keyboard_mode(KeyboardMode::Exclusive);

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
    // Height is capped manually in `set_doc_content`, not via
    // ScrolledWindow's usual mechanism — see that function's doc comment.
    let doc_buffer = gtk::TextBuffer::new(None::<&gtk::TextTagTable>);
    let doc_view = gtk::TextView::builder()
        .buffer(&doc_buffer)
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .hexpand(true)
        .width_request(WINDOW_WIDTH_PX)
        .left_margin(8)
        .right_margin(8)
        .top_margin(4)
        .bottom_margin(4)
        .build();
    let doc_scroller = gtk::ScrolledWindow::builder()
        .child(&doc_view)
        .vexpand(false)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Never)
        .visible(false)
        .build();

    let entry = gtk::Entry::builder().placeholder_text("Run...").build();

    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    container.append(&scroller);
    container.append(&doc_scroller);
    container.append(&entry);
    window.set_child(Some(&container));

    // Currently displayed (filtered) results, kept in sync with `list_box`'s
    // rows so keyboard navigation and launch can look up a row's command by
    // index without re-parsing widgets.
    let shown: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

    update_view(
        &entry,
        &candidates,
        &list_box,
        &scroller,
        &shown,
        &doc_view,
        &doc_buffer,
        &doc_scroller,
    );

    entry.connect_changed({
        let candidates = candidates.clone();
        let list_box = list_box.clone();
        let scroller = scroller.clone();
        let shown = shown.clone();
        let doc_view = doc_view.clone();
        let doc_buffer = doc_buffer.clone();
        let doc_scroller = doc_scroller.clone();
        move |entry| {
            update_view(
                entry,
                &candidates,
                &list_box,
                &scroller,
                &shown,
                &doc_view,
                &doc_buffer,
                &doc_scroller,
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
        let doc_view = doc_view.clone();
        let doc_buffer = doc_buffer.clone();
        let doc_scroller = doc_scroller.clone();
        move |entry, _pspec| {
            update_view(
                entry,
                &candidates,
                &list_box,
                &scroller,
                &shown,
                &doc_view,
                &doc_buffer,
                &doc_scroller,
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
        let doc_view = doc_view.clone();
        let doc_buffer = doc_buffer.clone();
        let doc_scroller = doc_scroller.clone();
        move |_controller, keyval, _keycode, state| {
            let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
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
                // Alt-h: run whatever's currently typed (e.g. `git --help`),
                // capture its stdout, save it, and show it in the doc hub —
                // regardless of cursor position, since invoking this is an
                // explicit request to see the result. docs/SCOPE.md §5.3.
                gdk::Key::h if alt => {
                    if let Some(text) = doc_hub::capture_help(&entry.text()) {
                        set_doc_content(&doc_view, &doc_buffer, &doc_scroller, &text);
                        scroller.set_visible(false);
                        doc_scroller.set_visible(true);
                    }
                    glib::Propagation::Stop
                }
                gdk::Key::Down => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), 1);
                    glib::Propagation::Stop
                }
                // Trial: Tab moves the selection up (toward the closer
                // matches at the bottom), opposite of its old pairing with
                // Down; Shift-Tab moves down, opposite of Tab — see
                // docs/STYLE.md.
                gdk::Key::Tab => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), -1);
                    glib::Propagation::Stop
                }
                gdk::Key::ISO_Left_Tab => {
                    move_selection(&list_box, &scroller, shown.borrow().len(), 1);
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

    window.present();
    entry.grab_focus();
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
        scored.sort_by(|a, b| b.0.cmp(&a.0));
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
        let click = gtk::GestureClick::new();
        click.connect_released({
            let entry = entry.clone();
            let name = name.clone();
            move |_gesture, _n_press, _x, _y| {
                entry.set_text(&name);
                entry.grab_focus();
                // grab_focus() alone leaves the entire text selected (GTK's
                // default focus-in behavior for entries) — select_region
                // with equal bounds collapses that to a plain cursor, and
                // has to run *after* grab_focus() to override it rather
                // than the other way around.
                entry.select_region(-1, -1);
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
    let likely_fits_uncapped = top.len() as i32 * ROW_HEIGHT_ESTIMATE_PX <= MAX_LIST_HEIGHT_PX;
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

/// The command to launch on Enter. In `Search` stage, prefers the selected
/// fuzzy-match row (falling back to whatever's typed if none); in `Args`
/// stage, a list row selected earlier is stale (the list isn't even shown
/// anymore) so it's ignored in favor of the full typed command + args.
fn selected_or_typed(stage: Stage, list_box: &gtk::ListBox, entry: &gtk::Entry) -> Option<String> {
    if stage == Stage::Search {
        if let Some(row) = list_box.selected_row() {
            if let Some(label) = row.child().and_then(|w| w.downcast::<gtk::Label>().ok()) {
                return Some(label.text().to_string());
            }
        }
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
