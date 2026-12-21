//! The window (`allymacb --ui`): timelines written before, read by their bursts of
//! activity. A strip of rows over time to drag a range on, the table of the 19 columns
//! with its fast filters and the detail of the row selected, the records the hunt flagged
//! one a line, and the activity of each folder. The analyst's verdict and note are written
//! into the timeline itself. Everything it does is built on `crate::sheet`, which the
//! command line uses too.
//!
//! Nothing here goes over every row in a frame: a timeline is read, narrowed and summed
//! up on other threads, and the frame draws the rows in sight.

pub mod calm;
mod detail;
mod dialogs;
mod folders;
mod grid;
mod hunt;
mod strip;
pub mod theme;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use egui::{pos2, vec2, Align2, Rect, Sense, Stroke};

use crate::error::{AllyError, ErrorCode, Result};
use crate::sheet::agentlink::{self, Named};
use crate::sheet::filter::{self, Clause, Filter, Quick};
use crate::sheet::marks::{self, Patch};
use crate::sheet::remember::{self, RowKey, Saved};
use crate::sheet::statefile;
use crate::sheet::summary::{self, Density, Finding, Folder};
use crate::sheet::table::{self, thousands, Col, LoadOptions, Progress, Table, Warning};

/// The slices the strip of activity is drawn in.
const BINS: usize = 240;

/// The most rows a selection holds, and the most findings and folders listed.
const MOST_SELECTED: usize = 100_000;
pub(crate) const MOST_LISTED: usize = 20_000;

/// How long after the last key the text typed in the filter is asked for.
const TYPING_WAIT: f64 = 0.18;

/// How often the files are looked at for a write of another program, in seconds.
const STAMP_EVERY: f64 = 2.0;

/// What the window opens with.
#[derive(Clone, Debug, Default)]
pub struct StartOptions {
    pub timelines: Vec<PathBuf>,
    /// The hunt's own table (`--hunt-out`); without it, the one kept with the first
    /// timeline by the run that wrote it is read when it is of the content read now.
    pub hunt: Option<PathBuf>,
    pub view: View,
    pub from: Option<String>,
    pub to: Option<String>,
    pub filters: Vec<String>,
    pub events: Vec<Named>,
    /// The row to open on, counted from 1 among the rows shown.
    pub row: Option<u64>,
    pub columns: Option<Vec<Col>>,
    pub newest_first: bool,
    pub folders_depth: usize,
    /// Open on the dialog that takes the timeline to agentc00pr, or on the list of keys.
    pub agent: bool,
    pub keys: bool,
    pub max_rows: Option<u64>,
    pub renderer: Option<String>,
    pub shot: Option<PathBuf>,
    pub shot_after: Option<f64>,
    pub shot_scale: f32,
    /// The size of the picture in points; 1500 x 940 when not given.
    pub shot_size: Option<(f32, f32)>,
    /// Keep the effects of the window when the CPU draws it (`--ui-motion`).
    pub motion: bool,
    /// Open without putting back what was remembered of the timeline (`--ui-fresh`).
    pub fresh: bool,
    /// The parts given on the command line: they are what the window opens with, whatever
    /// was remembered of them.
    pub given: Given,
    /// The CPU draws the window (set by what opens it).
    pub on_cpu: bool,
}

/// Which parts of how the window opens were given on the command line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Given {
    pub view: bool,
    pub filter: bool,
    pub range: bool,
    pub columns: bool,
    pub order: bool,
    pub row: bool,
    pub folders_depth: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Timeline,
    Hunt,
    Folders,
}

impl View {
    /// The name `--ui-view` takes, and the one remembered.
    pub fn name(self) -> &'static str {
        match self {
            View::Timeline => "timeline",
            View::Hunt => "hunt",
            View::Folders => "folders",
        }
    }

    pub fn parse(s: &str) -> Result<View> {
        match s.trim().to_ascii_lowercase().as_str() {
            "timeline" => Ok(View::Timeline),
            "hunt" => Ok(View::Hunt),
            "folders" => Ok(View::Folders),
            _ => Err(AllyError::window(ErrorCode::WindowBadView, format!("--ui-view '{s}': the views are timeline, hunt and folders"))),
        }
    }
}

/// The columns the table shows when none are asked for: the ones a row is read by. The
/// rest are a click away (Columns) and always in the detail of the row.
pub const DEFAULT_COLUMNS: [Col; 12] = [Col::Time, Col::Host, Col::Action, Col::Type, Col::Source, Col::Size, Col::Deleted, Col::FileName, Col::Hunt, Col::Score, Col::Verdict, Col::Notes];

/// `--ui-columns`: `all`, `default`, or names of columns between commas.
pub fn parse_columns(text: &str) -> Result<Vec<Col>> {
    match text.trim().to_ascii_lowercase().as_str() {
        "all" => return Ok(Col::ALL.to_vec()),
        "default" | "" => return Ok(DEFAULT_COLUMNS.to_vec()),
        _ => {}
    }
    let mut cols = Vec::new();
    for name in text.split(',') {
        let col = Col::parse(name).ok_or_else(|| {
            let names: Vec<&str> = Col::ALL.iter().map(|c| c.name()).collect();
            AllyError::window(ErrorCode::WindowBadColumns, format!("--ui-columns: `{}` is not a column. The columns: {}; or all, or default", name.trim(), names.join(", ")))
        })?;
        if !cols.contains(&col) {
            cols.push(col);
        }
    }
    // in the order of the file, whatever the order they were named in
    cols.sort();
    Ok(cols)
}

/// `--ui-shot-size`: `WIDTHxHEIGHT` in points, 800x500 to 7680x4320.
pub fn parse_shot_size(text: &str) -> Result<(f32, f32)> {
    let bad = || AllyError::window(ErrorCode::WindowBadShotSize, format!("--ui-shot-size '{text}': WIDTHxHEIGHT in points, from 800x500 to 7680x4320 (1280x720, 1500x940, 3840x2160)"));
    let (w, h) = text.trim().to_ascii_lowercase().split_once('x').map(|(w, h)| (w.to_string(), h.to_string())).ok_or_else(bad)?;
    match (w.parse::<u32>(), h.parse::<u32>()) {
        (Ok(w), Ok(h)) if (800..=7680).contains(&w) && (500..=4320).contains(&h) => Ok((w as f32, h as f32)),
        _ => Err(bad()),
    }
}

/// How a click on a row picks it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    /// This row alone.
    One,
    /// From the row picked before to this one (Shift).
    Range,
    /// This row too, or no longer (Ctrl, Cmd).
    Toggle,
}

/// What a frame decided to do, done once it is drawn.
pub enum Action {
    Cursor(u32, Pick),
    Verdict(&'static str),
    Copy(String),
    CopyRow(u32),
    /// Adds a term to the filter typed.
    Term(String),
    /// Puts this in the place of the filter typed, with every fast filter off.
    Only(String),
    Range(Option<i64>, Option<i64>),
    View(View),
    Agent(Vec<u32>),
    Order,
    SelectAll,
    Open(Vec<PathBuf>),
    ScrollTo(u32),
    Span(SpanMode),
    Finding(usize),
    FolderPick(usize),
    /// Narrow the rows with a saved filter, by its name.
    UseSaved(String),
    /// Move a column of the table one place to the left (-1) or to the right (1).
    MoveColumn(Col, i32),
    HideColumn(Col),
}

/// A change of the filters saved under a name.
#[derive(Clone, Debug, PartialEq)]
pub enum FilterOp {
    Save(Saved),
    Rename(String, String),
    Delete(String),
}

impl FilterOp {
    /// Makes the change on the value kept under `filters`.
    pub fn apply(&self, v: &mut serde_json::Value) -> std::result::Result<(), remember::Problem> {
        match self {
            FilterOp::Save(f) => remember::save(v, f).map(|_| ()),
            FilterOp::Rename(old, new) => remember::rename(v, old, new),
            FilterOp::Delete(name) => remember::delete(v, name),
        }
    }
}

/// The fast filters as they are remembered: only the ones that are on.
pub fn quick_json(q: &Quick) -> serde_json::Value {
    let mut o = serde_json::Map::new();
    let list = |s: &BTreeSet<String>| serde_json::Value::from(s.iter().cloned().collect::<Vec<_>>());
    if !q.hosts.is_empty() {
        o.insert("hosts".to_string(), list(&q.hosts));
    }
    if q.macb != 0 {
        o.insert("macb".to_string(), serde_json::Value::from(q.macb));
    }
    if !q.actions.is_empty() {
        o.insert("actions".to_string(), list(&q.actions));
    }
    if !q.sources.is_empty() {
        o.insert("sources".to_string(), list(&q.sources));
    }
    if let Some(d) = q.deleted {
        o.insert("deleted".to_string(), serde_json::Value::from(d));
    }
    if !q.hunt.is_empty() {
        o.insert("hunt".to_string(), serde_json::Value::from(q.hunt.clone()));
    }
    if !q.verdict.is_empty() {
        o.insert("verdict".to_string(), serde_json::Value::from(q.verdict.clone()));
    }
    if o.is_empty() { serde_json::Value::Null } else { serde_json::Value::Object(o) }
}

/// The fast filters from what was remembered. A word that is not one of a menu's is left
/// out: a file written by hand never leaves a filter on that no button shows.
pub fn quick_from(v: &serde_json::Value) -> Quick {
    let set = |k: &str| v.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect::<BTreeSet<String>>()).unwrap_or_default();
    let word = |k: &str, of: &[&str]| v.get(k).and_then(|x| x.as_str()).filter(|w| of.contains(w)).unwrap_or("").to_string();
    Quick {
        hosts: set("hosts"),
        macb: v.get("macb").and_then(|x| x.as_u64()).map_or(0, |m| (m & 15) as u8),
        actions: set("actions"),
        sources: set("sources"),
        deleted: v.get("deleted").and_then(|x| x.as_bool()),
        hunt: word("hunt", &["flagged", "significant", "candidate"]),
        verdict: word("verdict", &["marked", "none", "confirmed", "suspicious", "benign"]),
    }
}

/// What the load of a timeline read of what is remembered of it.
#[derive(Default)]
struct Kept {
    /// Where it is kept; `None` when the file does not read (nothing is written then).
    home: Option<statefile::Home>,
    window: Option<serde_json::Value>,
    filters: serde_json::Value,
    agent: Option<String>,
    /// The parts of it this version does not read (`window.span`): not used, left in the
    /// file, written back as found.
    unread: Vec<String>,
}

/// Reads what is remembered of a timeline, on the thread that loads it, from its one place
/// and no other file. A window (`writes`) asks for the place it writes to, which gives the
/// timeline `X.csv` its name when `X.<tool>.csv` has it; a picture writes nothing. A file
/// that does not read is said (`notes`) and gives no home: nothing is written to it.
fn read_kept(timeline: &Path, writes: bool, notes: &mut Vec<AllyError>) -> Kept {
    let home = if writes { statefile::home_to_write(timeline) } else { Ok(statefile::home_of(timeline)) };
    let home = match home {
        Ok(h) => h,
        Err(e) => {
            notes.push(e.into());
            return Kept::default();
        }
    };
    match statefile::read_at(&home) {
        Ok(Some(m)) if statefile::is_of(&m, timeline) => Kept { unread: remember::unread(&m), home: Some(home), window: m.get(remember::WINDOW).cloned(), filters: m.get(remember::FILTERS).cloned().unwrap_or(serde_json::Value::Null), agent: remember::agent_case_of(m.get(remember::AGENT)) },
        Ok(Some(_)) => Kept::default(),
        Ok(None) => Kept { home: Some(home), ..Kept::default() },
        Err(e) => {
            notes.push(e.into());
            Kept::default()
        }
    }
}

/// What the strip of activity spans.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum SpanMode {
    /// Where nearly all the rows lie.
    #[default]
    Usual,
    /// From the first row to the last.
    Whole,
    /// A part of it, zoomed into.
    Custom(i64, i64),
}

struct Loaded {
    t: Table,
    warnings: Vec<Warning>,
    findings: Vec<Finding>,
    /// What reading the hunt's own table gave: how many findings it spoke of.
    hunt: Option<Result<usize>>,
    kept: Kept,
    /// What to say without stopping: a file of what is remembered that does not read, a
    /// hunt table kept that is of another content.
    notes: Vec<AllyError>,
    /// The thread that read all of the above: never the one that draws the window.
    on: std::thread::ThreadId,
}

/// What a write of marks into one file came to.
struct SavedFile {
    file: u16,
    patches: Vec<Patch>,
    result: Result<()>,
    stamp: Option<(u64, std::time::SystemTime)>,
}

enum Msg {
    Loaded(u64, Box<Result<Loaded>>),
    Filtered { generation: u64, base: Vec<u32>, density: Density },
    Density { generation: u64, density: Density },
    Folders { key: (u64, usize, usize, usize), folders: Vec<Folder> },
    Saved(Vec<SavedFile>),
    Cases(Result<Vec<(String, String)>>),
    Agent(Result<(String, Option<PathBuf>, String)>),
}

struct Loading {
    progress: Arc<Progress>,
    paths: Vec<PathBuf>,
}

/// A line across the window that says something went wrong, with its code.
pub struct Banner {
    pub code: Option<ErrorCode>,
    pub text: String,
    /// What the button beside it does, when there is one.
    pub fix: Option<Fix>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fix {
    /// Read the timelines again.
    Reload,
    /// Try to write the marks again.
    SaveAgain,
}

/// A place in millions of rows: the first row in sight, and how much of it is above the
/// top edge. Counted in pixels as one number it would fall between rows.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Scroll {
    pub first: usize,
    pub off: f32,
}

pub const ROW_H: f32 = 24.0;

impl Scroll {
    const ROW: f64 = ROW_H as f64;

    fn most(total: usize, height: f32) -> f64 {
        (total as f64 * Self::ROW - height as f64).max(0.0)
    }

    fn at(&self) -> f64 {
        self.first as f64 * Self::ROW + self.off as f64
    }

    fn set(&mut self, at: f64, total: usize, height: f32) {
        let at = at.clamp(0.0, Self::most(total, height));
        self.first = (at / Self::ROW).floor() as usize;
        self.off = (at - self.first as f64 * Self::ROW) as f32;
    }

    /// Moves by so many pixels (down when positive), as far as the rows go.
    pub fn by(&mut self, pixels: f32, total: usize, height: f32) {
        self.set(self.at() + pixels as f64, total, height);
    }

    /// Brings the row at `place` into sight, moving as little as that takes.
    pub fn show(&mut self, place: usize, total: usize, height: f32) {
        let top = place as f64 * Self::ROW;
        if top < self.at() {
            self.set(top, total, height);
        } else if top + Self::ROW > self.at() + height as f64 {
            self.set(top + Self::ROW - height as f64, total, height);
        }
    }

    /// Puts the row at `place` a few rows down from the top.
    pub fn go(&mut self, place: usize, total: usize, height: f32) {
        self.set(place.saturating_sub(4) as f64 * Self::ROW, total, height);
    }

    /// The places, among the rows shown, of the rows to draw.
    pub fn rows(&self, total: usize, height: f32) -> std::ops::Range<usize> {
        let first = self.first.min(total);
        first..total.min(first + ((height + self.off) / ROW_H).ceil() as usize)
    }

    /// The handle of the bar at the side: its top and its length, in a track `height` tall.
    pub fn handle(&self, total: usize, height: f32) -> Option<(f32, f32)> {
        let most = Self::most(total, height);
        if most <= 0.0 {
            return None;
        }
        let len = ((height as f64 * height as f64 / (total as f64 * Self::ROW)) as f32).clamp(28.0_f32.min(height), height);
        Some((((height - len) as f64 * (self.at() / most)) as f32, len))
    }

    /// Puts the handle of the bar with its top at `top`: the table follows.
    pub fn drag(&mut self, top: f32, total: usize, height: f32) {
        if let Some((_, len)) = self.handle(total, height) {
            let room = (height - len).max(1.0) as f64;
            self.set((top as f64 / room).clamp(0.0, 1.0) * Self::most(total, height), total, height);
        }
    }
}

pub struct App {
    start: StartOptions,
    renderer: String,
    time: f64,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
    mark: egui::TextureHandle,

    pub t: Arc<Table>,
    pub findings: Arc<Vec<Finding>>,
    pub warnings: Vec<Warning>,
    loading: Option<Loading>,
    /// Timelines to read once the marks being written are in their files.
    reopen: Option<(Vec<PathBuf>, Option<PathBuf>)>,
    load_generation: u64,
    /// What the hunt's own table said, in words, for the hunt view.
    pub hunt_table: Option<String>,
    pub view: View,

    // what the rows are narrowed by
    pub quick: Quick,
    pub expr: String,
    clauses: Vec<Clause>,
    pub expr_error: Option<AllyError>,
    expr_due: Option<f64>,
    pub from_text: String,
    pub to_text: String,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub time_error: Option<AllyError>,
    pub events: Vec<Named>,
    generation: u64,
    /// The generation the rows shown are of.
    shown_generation: u64,
    cancel: Arc<AtomicBool>,
    pub base: Arc<Vec<u32>>,
    pub lo: usize,
    pub hi: usize,
    pub newest_first: bool,

    // the strip
    pub density: Density,
    pub span_mode: SpanMode,
    density_generation: u64,
    density_pending: bool,

    // the folders
    pub folders: Arc<Vec<Folder>>,
    folders_key: (u64, usize, usize, usize),
    folders_pending: Option<(u64, usize, usize, usize)>,
    pub folders_depth: usize,
    pub folder_picked: Option<usize>,
    pub folder_sort: usize,

    // the hunt
    pub finding_picked: Option<usize>,
    pub finding_rule: Option<String>,
    pub finding_state: Option<&'static str>,

    // the rows picked
    pub selected: BTreeSet<u32>,
    pub cursor: Option<u32>,
    anchor: Option<u32>,
    pub scroll: Scroll,
    pub hscroll: f32,
    scroll_to: Option<u32>,
    pub columns: Vec<Col>,
    /// Columns with nothing in any row of this timeline are left out of the table.
    pub hide_empty: bool,
    /// Columns give way (narrower, then out of the table) so that the table fits the
    /// window; off, the table moves sideways.
    pub fit: bool,
    /// The widths given to columns by hand, in points.
    pub widths: std::collections::BTreeMap<Col, f32>,
    /// The columns that gave way in the last frame: chosen, and not in the table for lack
    /// of room.
    pub gave_way: Vec<Col>,
    pub detail_open: bool,
    /// The width given to the detail by hand.
    pub detail_width: Option<f32>,

    // what is remembered of the timeline
    /// Whether this window writes what it remembers (a picture of the window does not).
    writes: bool,
    closed: bool,
    /// The first timeline open and where what is remembered of it is kept.
    home: Option<(PathBuf, statefile::Home)>,
    /// The `window` object as the file had it, for the keys of others in it.
    kept_window: Option<serde_json::Value>,
    /// How the window was when it was last written (or read): nothing is written until it
    /// differs.
    last_window: Option<remember::Window>,
    /// The timelines what is remembered was put back for.
    remembered_for: Vec<PathBuf>,
    /// The parts of what is remembered that were said not to read: said once.
    unread_said: Vec<String>,
    /// The thread that read the timeline open, its findings and the hunt's table.
    pub loaded_on: Option<std::thread::ThreadId>,
    /// The filters saved under a name, as the value kept under `filters`.
    pub saved: serde_json::Value,
    /// The case of agentc00pr the timeline was taken to before.
    pub agent_case: Option<String>,
    /// The row to pick once the rows are shown: the one picked the last time.
    restore_row: Option<RowKey>,
    /// When to ask what went wrong with the writings of what is remembered.
    state_check: Option<f64>,

    // how it is drawn
    /// The effects of the window (fades, glides) are on.
    pub effects: bool,
    pub guard: calm::FrameGuard,
    /// What the last frame took, when a test says it.
    #[cfg(test)]
    pub frame_cost: Option<f64>,
    /// What the check of the memory before a load goes by, when it is not the environment.
    pub memory: Option<crate::sheet::machine::Check>,
    /// The note being typed, and the row it is of.
    pub note: String,
    note_row: Option<u32>,
    /// The note typed for several rows at once.
    pub note_many: String,

    // the marks on their way to the files
    queue: Vec<(u16, Patch)>,
    saving: Option<std::thread::JoinHandle<()>>,
    /// The marks of the write under way, to keep if it ends without saying how it went.
    in_flight: Vec<(u16, Patch)>,
    /// Marks a write failed to put in their file: kept, to be written again.
    unsaved: Vec<(u16, Patch)>,
    saved_at: Option<f64>,
    last_stamp_check: f64,
    /// Each file as it was when read, or when the window last wrote it.
    stamps: Vec<Option<(u64, std::time::SystemTime)>>,
    /// The files another program wrote since they were read.
    changed: Vec<u16>,

    pub banners: Vec<Banner>,
    toast: Option<(String, f64)>,
    pub dialog: Option<dialogs::Dialog>,
    agent_working: bool,
    events_files: Vec<PathBuf>,
    focus_search: bool,
    pub search_id: egui::Id,

    shot: Option<PathBuf>,
    shot_asked: bool,
    shot_ready_at: Option<f64>,
    shot_done: Arc<AtomicBool>,
    shot_error: Arc<std::sync::Mutex<Option<String>>>,
    /// Where the rows of the table start, for the tests to click on them.
    #[cfg(test)]
    pub table_rect: Rect,
    #[cfg(test)]
    pub strip_rect: Rect,
}

fn icon_image() -> Option<egui::ColorImage> {
    let img = image::load_from_memory(include_bytes!("../../resources/allymacb_icon.png")).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()))
}

fn window_icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../../resources/allymacb_icon.png")) {
        Ok(img) => {
            let rgba = img.to_rgba8();
            let (width, height) = (rgba.width(), rgba.height());
            egui::IconData { rgba: rgba.into_raw(), width, height }
        }
        Err(_) => egui::IconData::default(),
    }
}

impl App {
    pub fn new(ctx: &egui::Context, renderer: String, start: StartOptions) -> App {
        theme::apply(ctx);
        // drawn by the CPU nothing moves by itself: every frame of an effect is a frame the
        // processor draws whole (--ui-motion keeps them)
        calm::set_effects(ctx, calm::effects_on(start.on_cpu, start.motion));
        let (tx, rx) = channel();
        let mark = ctx.load_texture("allymacb_mark", icon_image().unwrap_or_else(|| egui::ColorImage::filled([2, 2], theme::CORAL)), egui::TextureOptions::LINEAR);
        let mut app = App {
            renderer,
            time: 0.0,
            tx,
            rx,
            ctx: ctx.clone(),
            mark,
            t: Arc::new(Table::default()),
            findings: Arc::new(Vec::new()),
            warnings: Vec::new(),
            loading: None,
            reopen: None,
            load_generation: 0,
            hunt_table: None,
            view: start.view,
            quick: Quick::default(),
            expr: start.filters.join(" "),
            clauses: Vec::new(),
            expr_error: None,
            expr_due: None,
            from_text: start.from.clone().unwrap_or_default(),
            to_text: start.to.clone().unwrap_or_default(),
            from: None,
            to: None,
            time_error: None,
            events: start.events.clone(),
            generation: 0,
            shown_generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            base: Arc::new(Vec::new()),
            lo: 0,
            hi: 0,
            newest_first: start.newest_first,
            density: Density::default(),
            span_mode: SpanMode::Usual,
            density_generation: 0,
            density_pending: false,
            folders: Arc::new(Vec::new()),
            folders_key: (u64::MAX, 0, 0, 0),
            folders_pending: None,
            folders_depth: start.folders_depth,
            folder_picked: None,
            folder_sort: 0,
            finding_picked: None,
            finding_rule: None,
            finding_state: None,
            selected: BTreeSet::new(),
            cursor: None,
            anchor: None,
            scroll: Scroll::default(),
            hscroll: 0.0,
            scroll_to: None,
            columns: start.columns.clone().unwrap_or_else(|| DEFAULT_COLUMNS.to_vec()),
            hide_empty: start.columns.is_none(),
            fit: start.columns.is_none(),
            widths: Default::default(),
            gave_way: Vec::new(),
            detail_open: true,
            detail_width: None,
            writes: start.shot.is_none(),
            closed: false,
            home: None,
            kept_window: None,
            last_window: None,
            unread_said: Vec::new(),
            loaded_on: None,
            remembered_for: Vec::new(),
            saved: serde_json::Value::Null,
            agent_case: None,
            restore_row: None,
            state_check: None,
            effects: calm::effects_on(start.on_cpu, start.motion),
            guard: calm::FrameGuard::default(),
            #[cfg(test)]
            frame_cost: None,
            memory: None,
            note: String::new(),
            note_row: None,
            note_many: String::new(),
            queue: Vec::new(),
            saving: None,
            in_flight: Vec::new(),
            unsaved: Vec::new(),
            saved_at: None,
            last_stamp_check: 0.0,
            stamps: Vec::new(),
            changed: Vec::new(),
            banners: Vec::new(),
            toast: None,
            dialog: if start.keys { Some(dialogs::Dialog::Keys) } else { None },
            agent_working: false,
            events_files: Vec::new(),
            focus_search: false,
            search_id: egui::Id::unique("allymacb_search"),
            shot: start.shot.clone(),
            shot_asked: false,
            shot_ready_at: None,
            shot_done: Arc::new(AtomicBool::new(false)),
            shot_error: Arc::new(std::sync::Mutex::new(None)),
            #[cfg(test)]
            table_rect: Rect::NOTHING,
            #[cfg(test)]
            strip_rect: Rect::NOTHING,
            start,
        };
        app.read_times();
        if let Err(e) = filter::parse_expr(&app.expr).map(|c| app.clauses = c) {
            app.expr_error = Some(e);
        }
        if !app.start.timelines.is_empty() {
            let (paths, hunt) = (app.start.timelines.clone(), app.start.hunt.clone());
            app.open(paths, hunt);
        }
        if app.start.agent {
            app.agent(Vec::new());
        }
        app
    }

    // ------------------------------------------------------------- reading timelines

    /// Reads these timelines in the place of the ones open. What was being typed is
    /// written first.
    pub fn open(&mut self, paths: Vec<PathBuf>, hunt: Option<PathBuf>) {
        self.commit_note();
        if let Some(l) = &self.loading {
            l.progress.cancel.store(true, Ordering::Relaxed);
        }
        // the marks on their way to the files are written first: the timeline read after
        // them has them, and no write lands on a file while it is being read
        self.reopen = Some((paths, hunt));
        self.start_reopen();
    }

    fn start_reopen(&mut self) {
        if self.pending() > 0 {
            return;
        }
        let Some((paths, hunt)) = self.reopen.take() else { return };
        self.load_generation += 1;
        let generation = self.load_generation;
        let progress = Arc::new(Progress::default());
        self.loading = Some(Loading { progress: progress.clone(), paths: paths.clone() });
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        let max_rows = self.start.max_rows;
        let writes = self.writes;
        let memory = self.memory;
        std::thread::spawn(move || {
            use crate::sheet::machine;
            let opts = LoadOptions { max_rows: max_rows.unwrap_or(table::MAX_ROWS) };
            // a table that would not fit in the memory that is free is not started
            let fits = memory.map_or_else(|| machine::check(&paths), |asked| machine::check_as(&paths, asked)).map_err(|e| AllyError::table(ErrorCode::TableMemory, paths.first().map(|p| p.as_path()).unwrap_or(Path::new("")), e.text()));
            let loaded = fits.and_then(|_| table::load(&paths, &progress, &opts)).map(|(t, warnings)| {
                let mut findings = summary::findings(&t, &t.flagged);
                let mut notes = Vec::new();
                let (mut kept, mut hunt_read) = (Kept::default(), None);
                // what is remembered of the first timeline, and the hunt's own table: the
                // one named, or the one kept with the timeline
                if let Some(first) = paths.first() {
                    kept = read_kept(first, writes, &mut notes);
                    let read = crate::sheet::hunttable::read_for(first, hunt.as_deref(), &mut findings);
                    notes.extend(read.notes);
                    hunt_read = read.spoken.map(|(_, spoken)| spoken);
                }
                Loaded { t, warnings, findings, hunt: hunt_read, kept, notes, on: std::thread::current().id() }
            });
            let _ = tx.send(Msg::Loaded(generation, Box::new(loaded)));
            ctx.request_repaint();
        });
    }

    fn loaded(&mut self, loaded: Result<Loaded>) {
        self.loading = None;
        let l = match loaded {
            Ok(l) => l,
            Err(e) if e.code() == ErrorCode::TableLoadCancelled => return,
            Err(e) => {
                self.banner(Some(e.code()), e.to_string(), None);
                return;
            }
        };
        // marks that never reached their file go on the rows of the table read now
        let carried: Vec<(PathBuf, Patch)> = self.unsaved.drain(..).chain(self.queue.drain(..)).filter_map(|(f, p)| self.t.files.get(f as usize).map(|i| (i.path.clone(), p))).collect();
        let keep = self.cursor.and_then(|c| self.t.rows.get(c as usize).map(|r| (self.t.files[r.file as usize].path.clone(), r.record, r.key)));
        self.t = Arc::new(l.t);
        self.stamps = self.t.files.iter().map(|f| f.stamp).collect();
        for e in &l.notes {
            self.banner(Some(e.code()), e.to_string(), None);
        }
        // what is remembered of these timelines is put back once, when they are first
        // opened: reading them again leaves the window as it is
        let paths: Vec<PathBuf> = self.t.files.iter().map(|f| f.path.clone()).collect();
        let first_time = paths != self.remembered_for;
        let kept = l.kept;
        // a part of what is remembered that this version does not read: said once, with
        // where it is; it is not used, and every writing puts it back as it was found
        if !kept.unread.is_empty() && kept.unread != self.unread_said {
            let place = kept.home.as_ref().map(|h| h.to_string()).unwrap_or_default();
            let e = AllyError::state(ErrorCode::StateUnread, remember::unread_said(&kept.unread, &place));
            self.banner(Some(e.code()), e.to_string(), None);
        }
        self.unread_said = kept.unread;
        self.loaded_on = Some(l.on);
        self.home = paths.first().cloned().zip(kept.home);
        if first_time {
            let given = if self.remembered_for.is_empty() { self.start.given } else { Given::default() };
            self.remembered_for = paths;
            self.saved = kept.filters;
            self.agent_case = kept.agent;
            self.restore_row = None;
            if let Some(w) = kept.window.as_ref().filter(|_| !self.start.fresh) {
                self.put_back(&remember::Window::read(Some(w)), given);
            }
            self.kept_window = kept.window;
            self.last_window = None;
        }
        self.findings = Arc::new(l.findings);
        self.warnings = l.warnings;
        self.hunt_table = match l.hunt {
            Some(Ok(n)) => Some(format!("the hunt's own table measured {} of them", thousands(n as u64))),
            Some(Err(e)) => {
                self.banner(Some(e.code()), e.to_string(), None);
                None
            }
            None => None,
        };
        self.changed.clear();
        self.banners.retain(|b| b.fix != Some(Fix::Reload));
        self.selected.clear();
        self.cursor = None;
        self.anchor = None;
        self.note_row = None;
        self.note.clear();
        self.scroll = Scroll::default();
        self.finding_picked = None;
        self.folder_picked = None;
        self.base = Arc::new(Vec::new());
        (self.lo, self.hi) = (0, 0);
        self.density = Density::default();
        self.folders = Arc::new(Vec::new());
        self.folders_key = (u64::MAX, 0, 0, 0);
        let mut lost = 0;
        for (path, p) in carried {
            let file = self.t.files.iter().position(|f| f.path == path);
            let row = file.and_then(|f| self.t.find_record(f as u16, p.record, p.key).or_else(|| self.t.rows.iter().position(|r| r.file == f as u16 && r.key == p.key).map(|i| i as u32)));
            match (file, row) {
                (Some(f), Some(row)) => {
                    let mut m = self.t.mark(row);
                    if let Some(v) = &p.verdict {
                        m.verdict = v.clone();
                    }
                    if let Some(n) = &p.notes {
                        m.notes = n.clone();
                    }
                    self.t.set_mark(row, m);
                    let r = &self.t.rows[row as usize];
                    self.queue.push((f as u16, Patch { record: r.record, key: r.key, ..p }));
                }
                _ => lost += 1,
            }
        }
        if lost > 0 {
            self.banner(Some(ErrorCode::MarksFileChanged), format!("[{}] {} mark(s) made before the timeline was read again have no row any more: their rows are not in the file as it is now", ErrorCode::MarksFileChanged, lost), None);
        }
        if let Some((path, record, key)) = keep {
            let file = self.t.files.iter().position(|f| f.path == path);
            if let Some(row) = file.and_then(|f| self.t.find_record(f as u16, record, key)) {
                self.cursor = Some(row);
                self.selected.insert(row);
                self.scroll_to = Some(row);
                self.note = self.t.mark(row).notes;
                self.note_row = Some(row);
            }
        }
        self.refilter();
        self.flush();
        // from here on, a change of the window is a change to remember
        if self.last_window.is_none() {
            self.last_window = Some(self.window_now());
        }
    }

    // ------------------------------------------------------------- what is remembered

    /// Puts the window as it was left, but for the parts given on the command line.
    fn put_back(&mut self, w: &remember::Window, given: Given) {
        if !given.view {
            self.view = match w.view.as_str() {
                "hunt" => View::Hunt,
                "folders" => View::Folders,
                _ => View::Timeline,
            };
        }
        // rows named by agentc00pr are what the window was opened for: no filter of the
        // last time narrows them further
        if !given.filter && self.events.is_empty() {
            self.expr = w.filter.clone();
            self.quick = quick_from(&w.quick);
        }
        if !given.range {
            self.from_text = w.from.clone();
            self.to_text = w.to.clone();
            (self.from, self.to) = (None, None);
            self.read_times();
        }
        self.span_mode = match w.span {
            remember::Span::Usual => SpanMode::Usual,
            remember::Span::Whole => SpanMode::Whole,
            remember::Span::Custom(a, b) => SpanMode::Custom(a, b),
        };
        if !given.order {
            self.newest_first = w.newest_first;
        }
        if !given.columns {
            if let Some(names) = &w.columns {
                let mut cols: Vec<Col> = Vec::new();
                for c in names.iter().filter_map(|n| Col::parse(n)) {
                    if !cols.contains(&c) {
                        cols.push(c);
                    }
                }
                if !cols.is_empty() {
                    self.columns = cols;
                }
            }
            self.hide_empty = w.hide_empty;
            self.fit = w.fit;
        }
        self.widths = w.widths.iter().filter_map(|(n, x)| Col::parse(n).map(|c| (c, x.clamp(grid::NARROWEST, grid::WIDEST)))).collect();
        self.detail_open = w.detail_open;
        self.detail_width = w.detail_width;
        if !given.folders_depth
            && let Some(d) = w.folders_depth
        {
            self.folders_depth = (d as usize).min(32);
        }
        if !given.row {
            self.restore_row = w.row.clone();
        }
    }

    /// How the window is now, as it is remembered.
    pub fn window_now(&self) -> remember::Window {
        let row = self.cursor.and_then(|c| self.t.rows.get(c as usize)).map(|r| RowKey { file: file_name(&self.t.files[r.file as usize].path), record: r.record as u64, key: r.key });
        remember::Window {
            view: if self.view == View::Timeline { String::new() } else { self.view.name().to_string() },
            filter: self.expr.trim().to_string(),
            quick: quick_json(&self.quick),
            from: self.from_text.trim().to_string(),
            to: self.to_text.trim().to_string(),
            span: match self.span_mode {
                SpanMode::Usual => remember::Span::Usual,
                SpanMode::Whole => remember::Span::Whole,
                SpanMode::Custom(a, b) => remember::Span::Custom(a, b),
            },
            newest_first: self.newest_first,
            columns: if self.columns == DEFAULT_COLUMNS { None } else { Some(self.columns.iter().map(|c| c.name().to_string()).collect()) },
            widths: self.widths.iter().map(|(c, w)| (c.name().to_string(), w.round())).collect(),
            hide_empty: self.hide_empty,
            fit: self.fit,
            detail_open: self.detail_open,
            detail_width: self.detail_width.map(|w| w.round()),
            folders_depth: if self.folders_depth == 0 { None } else { Some(self.folders_depth as u64) },
            row,
        }
    }

    /// Asks for the window to be written as it is now, when it is not as it was last
    /// written. The one thread that owns the file writes it, a moment later: this never
    /// waits on the disk.
    fn remember(&mut self) {
        if !self.writes || self.loading.is_some() || self.reopen.is_some() || self.t.files.is_empty() {
            return;
        }
        let (Some((timeline, home)), Some(last)) = (&self.home, &self.last_window) else { return };
        let now = self.window_now();
        if *last == now {
            return;
        }
        let value = now.write(self.kept_window.as_ref());
        statefile::later(home, statefile::keys_change(timeline, vec![(remember::WINDOW.to_string(), value)]));
        self.last_window = Some(now);
        self.state_check = Some(self.time + 1.0);
    }

    /// What went wrong with the writings of what is remembered, said once each.
    fn state_problems(&mut self) {
        let Some(at) = self.state_check else { return };
        if self.time < at {
            self.ctx.request_repaint_after(std::time::Duration::from_secs_f64(at - self.time));
            return;
        }
        self.state_check = None;
        let said = self.home.as_ref().map(|(_, home)| statefile::problems_at(home)).unwrap_or_default();
        for e in said {
            let e = AllyError::from(e);
            self.banner(Some(e.code()), e.to_string(), None);
        }
    }

    /// The filters saved under a name for the timeline open, in the order they were saved.
    pub fn saved_filters(&self) -> Vec<Saved> {
        remember::list(Some(&self.saved))
    }

    /// The filter as it stands, to be saved under `name`: what is typed and the fast
    /// filters as one text, and the range as it is typed.
    pub fn filter_to_save(&self, name: &str) -> Saved {
        let mut clauses = self.quick.clauses();
        clauses.extend(self.clauses.iter().cloned());
        Saved { name: name.to_string(), filter: Filter { from: None, to: None, clauses, events: Vec::new() }.expr(), from: self.from_text.trim().to_string(), to: self.to_text.trim().to_string() }
    }

    /// Changes the filters saved: here at once, and in the file through its one writer.
    pub fn saved_op(&mut self, op: FilterOp) -> std::result::Result<(), remember::Problem> {
        let mut v = self.saved.clone();
        op.apply(&mut v)?;
        self.saved = v;
        if self.writes
            && let Some((timeline, home)) = &self.home
        {
            // the change is made on the list as the file has it when it is written, so a
            // filter another program saved meanwhile is not lost
            statefile::later(
                home,
                statefile::change_for(timeline, move |m| {
                    let mut v = m.remove(remember::FILTERS).unwrap_or(serde_json::Value::Null);
                    let _ = op.apply(&mut v);
                    if !v.is_null() {
                        m.insert(remember::FILTERS.to_string(), v);
                    }
                }),
            );
            self.state_check = Some(self.time + 1.0);
        }
        Ok(())
    }

    /// Narrows the rows with a saved filter: it takes the place of what is typed, of the
    /// fast filters and of the range.
    pub fn use_saved(&mut self, name: &str) {
        let f = match remember::find(Some(&self.saved), name) {
            Ok(f) => f,
            Err(p) => return self.banner(Some(ErrorCode::SavedFilterNotFound), AllyError::state(ErrorCode::SavedFilterNotFound, p.text().to_string()).to_string(), None),
        };
        self.quick = Quick::default();
        self.events.clear();
        self.expr = f.filter.clone();
        self.from_text = f.from.clone();
        self.to_text = f.to.clone();
        (self.from, self.to) = (None, None);
        self.read_times();
        self.refilter();
        self.say(format!("Saved filter: {}", f.name));
    }

    // ------------------------------------------------------------- narrowing the rows

    fn read_times(&mut self) {
        self.time_error = None;
        let read = |text: &str, end: bool| if text.trim().is_empty() { Ok(None) } else { filter::parse_time(text, end).map(Some) };
        match (read(&self.from_text, false), read(&self.to_text, true)) {
            (Ok(a), Ok(b)) => {
                if let (Some(a), Some(b)) = (a, b)
                    && a > b
                {
                    self.time_error = Some(AllyError::filter(ErrorCode::FilterTimeOrder, &format!("{} .. {}", self.from_text.trim(), self.to_text.trim()), "the range starts after it ends"));
                    return;
                }
                (self.from, self.to) = (a, b);
            }
            (Err(e), _) | (_, Err(e)) => self.time_error = Some(e),
        }
    }

    /// The filter as it stands: what is typed, the fast filters, the range and the rows
    /// agentc00pr named.
    pub fn filter(&self) -> Filter {
        let mut clauses = self.quick.clauses();
        clauses.extend(self.clauses.iter().cloned());
        Filter { from: self.from, to: self.to, clauses, events: self.events.clone() }
    }

    pub fn filtered(&self) -> bool {
        !self.filter().is_empty()
    }

    /// Asks for the rows again, on another thread. A filter that cannot be read leaves the
    /// rows as they are and says why.
    pub fn refilter(&mut self) {
        self.expr_due = None;
        match filter::parse_expr(&self.expr) {
            Ok(c) => {
                self.clauses = c;
                self.expr_error = None;
            }
            Err(e) => {
                self.expr_error = Some(e);
                return;
            }
        }
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.generation += 1;
        let (generation, cancel, t, f, mode) = (self.generation, self.cancel.clone(), self.t.clone(), self.filter(), self.span_mode);
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let applied = filter::apply(&t, &f, &t.marks(), &cancel);
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let density = density_of(&t, &applied.base, mode);
            let _ = tx.send(Msg::Filtered { generation, base: applied.base, density });
            ctx.request_repaint();
        });
    }

    /// Whether the rows shown are the ones asked for.
    pub fn settled(&self) -> bool {
        self.loading.is_none() && self.reopen.is_none() && self.shown_generation == self.generation && self.expr_due.is_none() && !self.density_pending && (self.view != View::Folders || (self.folders_pending.is_none() && self.folders_key == self.folders_wanted()))
    }

    fn set_range(&mut self) {
        (self.lo, self.hi) = filter::range_of(&self.t, &self.base, self.from, self.to);
        // a row picked that is no longer in sight is not marked by a key pressed without seeing it
        let shown = &self.base[self.lo..self.hi];
        self.selected.retain(|r| shown.binary_search(r).is_ok());
        self.scroll.by(0.0, self.shown_len(), 0.0);
    }

    fn respan(&mut self, mode: SpanMode) {
        self.span_mode = mode;
        self.density_generation += 1;
        self.density_pending = true;
        let (generation, t, base) = (self.density_generation, self.t.clone(), self.base.clone());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Density { generation, density: density_of(&t, &base, mode) });
            ctx.request_repaint();
        });
    }

    fn folders_wanted(&self) -> (u64, usize, usize, usize) {
        (self.shown_generation, self.lo, self.hi, self.folders_depth)
    }

    fn ask_folders(&mut self) {
        let key = self.folders_wanted();
        if self.folders_pending == Some(key) || self.folders_key == key || self.shown_generation != self.generation {
            return;
        }
        self.folders_pending = Some(key);
        let (t, base, lo, hi, depth) = (self.t.clone(), self.base.clone(), self.lo, self.hi, self.folders_depth);
        let (tx, ctx, cancel) = (self.tx.clone(), self.ctx.clone(), self.cancel.clone());
        std::thread::spawn(move || {
            let folders = summary::folders(&t, &base[lo..hi], depth, &cancel);
            let _ = tx.send(Msg::Folders { key, folders });
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------- the rows shown

    pub fn shown_len(&self) -> usize {
        self.hi - self.lo
    }

    /// The row at a place among the rows shown, in the order they are shown in.
    pub fn row_at(&self, place: usize) -> u32 {
        let shown = &self.base[self.lo..self.hi];
        if self.newest_first { shown[shown.len() - 1 - place] } else { shown[place] }
    }

    /// The place a row has among the rows shown, when it is one of them.
    pub fn place_of(&self, row: u32) -> Option<usize> {
        let shown = &self.base[self.lo..self.hi];
        let i = shown.binary_search(&row).ok()?;
        Some(if self.newest_first { shown.len() - 1 - i } else { i })
    }

    /// The columns the table shows: the ones chosen, without the ones this timeline has
    /// nothing in (a host when the evidence named none, an action outside the journal).
    pub fn shown_columns(&self) -> Vec<Col> {
        if !self.hide_empty {
            return self.columns.clone();
        }
        let cols: Vec<Col> = self.columns.iter().copied().filter(|c| !self.column_empty(*c)).collect();
        if cols.is_empty() { self.columns.clone() } else { cols }
    }

    /// Whether no row of the table has anything in this column. Known without going over
    /// the rows for the columns whose values are counted when the table is read.
    pub fn column_empty(&self, col: Col) -> bool {
        matches!(col, Col::Host | Col::Action | Col::Source | Col::Volume | Col::Deleted) && !self.t.rows.is_empty() && self.t.facet(col).iter().all(|(s, _)| self.t.syms.text(*s).is_empty())
    }

    /// The rows a verdict or a hand-over is about: the ones picked, or the one in the
    /// detail when none is.
    pub fn targets(&self) -> Vec<u32> {
        if self.selected.is_empty() { self.cursor.into_iter().collect() } else { self.selected.iter().copied().collect() }
    }

    fn pick(&mut self, row: u32, how: Pick) {
        // what was being typed belongs to the row it was typed on
        if self.cursor != Some(row) {
            self.commit_note();
        }
        match how {
            Pick::One => {
                self.selected.clear();
                self.selected.insert(row);
                self.anchor = Some(row);
            }
            Pick::Toggle => {
                if !self.selected.remove(&row) {
                    if self.selected.len() >= MOST_SELECTED {
                        return;
                    }
                    self.selected.insert(row);
                }
                self.anchor = Some(row);
            }
            Pick::Range => {
                let (Some(a), Some(b)) = (self.anchor.or(self.cursor).and_then(|r| self.place_of(r)), self.place_of(row)) else {
                    return self.pick(row, Pick::One);
                };
                let (lo, hi) = (a.min(b), a.max(b).min(a.min(b) + MOST_SELECTED - 1));
                self.selected = (lo..=hi).map(|p| self.row_at(p)).collect();
            }
        }
        self.cursor = Some(row);
        if self.note_row != Some(row) {
            self.note = self.t.mark(row).notes;
            self.note_row = Some(row);
        }
    }

    fn step(&mut self, by: isize, extend: bool) {
        let n = self.shown_len();
        if n == 0 {
            return;
        }
        let at = self.cursor.and_then(|c| self.place_of(c));
        let to = match at {
            Some(p) => (p as isize + by).clamp(0, n as isize - 1) as usize,
            // with no row picked, a key starts from above the first row (or below the last)
            None if by >= 0 => (by - 1).clamp(0, n as isize - 1) as usize,
            None if by < -(n as isize) => 0,
            None => n - 1,
        };
        let row = self.row_at(to);
        self.pick(row, if extend { Pick::Range } else { Pick::One });
        self.scroll_to = Some(row);
    }

    // ------------------------------------------------------------- the analyst's marks

    /// Gives the rows picked a verdict; the one they all have already takes it off.
    pub fn verdict(&mut self, verdict: &str) {
        let rows = self.targets();
        if rows.is_empty() {
            return;
        }
        let all_have = !verdict.is_empty() && rows.iter().all(|&r| self.t.mark(r).verdict == verdict);
        let new = if all_have { "" } else { verdict };
        for row in rows {
            let mut m = self.t.mark(row);
            if m.verdict == new {
                continue;
            }
            m.verdict = new.to_string();
            self.t.set_mark(row, m);
            let r = &self.t.rows[row as usize];
            self.queue.push((r.file, Patch { record: r.record, key: r.key, verdict: Some(new.to_string()), notes: None }));
        }
        self.flush();
    }

    /// Writes a note on a row.
    fn note_on(&mut self, row: u32, text: &str) {
        let text = marks::note_typed(text);
        let mut m = self.t.mark(row);
        if m.notes == text {
            return;
        }
        m.notes = text.clone();
        self.t.set_mark(row, m);
        let r = &self.t.rows[row as usize];
        self.queue.push((r.file, Patch { record: r.record, key: r.key, verdict: None, notes: Some(text) }));
    }

    /// What is typed in the note of the row in the detail goes to its row and its file.
    pub fn commit_note(&mut self) {
        if let Some(row) = self.note_row
            && (row as usize) < self.t.rows.len()
        {
            let text = self.note.clone();
            self.note_on(row, &text);
            self.flush();
        }
    }

    /// The note typed for the rows picked goes on every one of them.
    pub fn note_all(&mut self) {
        let text = self.note_many.clone();
        for row in self.targets() {
            self.note_on(row, &text);
            if self.note_row == Some(row) {
                self.note = marks::note_typed(&text);
            }
        }
        self.note_many.clear();
        self.flush();
    }

    /// Starts writing the marks that wait, when no write is under way.
    fn flush(&mut self) {
        // one write at a time, and the next only once the last has said how it went
        if self.queue.is_empty() || self.saving.is_some() {
            return;
        }
        let batch = std::mem::take(&mut self.queue);
        self.in_flight = batch.clone();
        let t = self.t.clone();
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.saving = Some(std::thread::spawn(move || {
            let _ = tx.send(Msg::Saved(write_batch(&t, batch)));
            ctx.request_repaint();
        }));
    }

    fn saved(&mut self, files: Vec<SavedFile>) {
        self.saving = None;
        self.in_flight.clear();
        let mut failed = None;
        for f in files {
            match f.result {
                Ok(()) => {
                    // the write of the window itself is not another program's
                    if let Some(s) = self.stamps.get_mut(f.file as usize) {
                        *s = f.stamp;
                    }
                    self.saved_at = Some(self.time);
                }
                Err(e) => {
                    self.unsaved.extend(f.patches.into_iter().map(|p| (f.file, p)));
                    failed = Some(e);
                }
            }
        }
        if let Some(e) = failed {
            self.banners.retain(|b| b.fix != Some(Fix::SaveAgain));
            let fix = if e.code() == ErrorCode::MarksFileChanged { Fix::Reload } else { Fix::SaveAgain };
            self.banner(Some(e.code()), e.to_string(), Some(fix));
        }
        self.flush();
    }

    fn save_again(&mut self) {
        let again = std::mem::take(&mut self.unsaved);
        self.queue.splice(0..0, again);
        self.flush();
    }

    pub fn pending(&self) -> usize {
        self.queue.len() + usize::from(self.saving.is_some())
    }

    pub fn unsaved(&self) -> usize {
        self.unsaved.len()
    }

    /// Looks whether another program wrote a timeline since it was read.
    fn check_stamps(&mut self) {
        if self.time - self.last_stamp_check < STAMP_EVERY || self.saving.is_some() || !self.queue.is_empty() || self.loading.is_some() {
            return;
        }
        self.last_stamp_check = self.time;
        for (i, f) in self.t.files.iter().enumerate() {
            let known = self.stamps.get(i).copied().unwrap_or(f.stamp);
            let now = table::stamp(&f.path);
            if now != known && !self.changed.contains(&(i as u16)) {
                self.changed.push(i as u16);
                let e = AllyError::table(ErrorCode::TableChangedOnDisk, &f.path, if now.is_none() { "the file is gone: the marks made from now on have nowhere to be written" } else { "another program wrote the file while it was open here: read it again to see it as it is. The marks made here are kept" });
                self.banners.push(Banner { code: Some(e.code()), text: e.to_string(), fix: Some(Fix::Reload) });
            }
        }
    }

    pub fn banner(&mut self, code: Option<ErrorCode>, text: String, fix: Option<Fix>) {
        if self.banners.iter().any(|b| b.text == text) {
            return;
        }
        if self.banners.len() >= 3 {
            self.banners.remove(0);
        }
        self.banners.push(Banner { code, text, fix });
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), self.time + 5.0));
    }

    // ------------------------------------------------------------- agentc00pr

    /// Takes the timeline to agentc00pr, on these rows alone when any are given: to the
    /// case this window was opened from, or to the one chosen in a dialog.
    pub fn agent(&mut self, rows: Vec<u32>) {
        if rows.len() > agentlink::MOST_ROWS {
            let e = AllyError::agent(ErrorCode::AgentTooManyRows, format!("{} rows at once; agentc00pr is handed {} at most: narrow them, or take the whole timeline (with no row picked)", thousands(rows.len() as u64), agentlink::MOST_ROWS));
            return self.banner(Some(e.code()), e.to_string(), None);
        }
        let exe = match agentlink::find_exe() {
            Ok(e) => e,
            Err(e) => return self.banner(Some(e.code()), e.to_string(), None),
        };
        if let Some(case) = agentlink::opened_from() {
            return self.agent_go(exe, case, None, rows);
        }
        self.dialog = Some(dialogs::Dialog::Agent(dialogs::AgentDialog { exe: exe.clone(), rows, cases: Vec::new(), listing: true, pick: None, new_name: String::new(), new_folder: String::new(), error: None }));
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Cases(agentlink::cases(&exe)));
            ctx.request_repaint();
        });
    }

    pub fn agent_go(&mut self, exe: PathBuf, folder: String, new_name: Option<String>, rows: Vec<u32>) {
        self.agent_working = true;
        let t = self.t.clone();
        let writes = self.writes;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let go = || -> Result<(String, Option<PathBuf>, String)> {
                let timelines: Vec<PathBuf> = t.files.iter().map(|f| std::fs::canonicalize(&f.path).unwrap_or_else(|_| f.path.clone())).collect();
                let missing: Vec<PathBuf> = timelines.iter().filter(|p| !agentlink::in_case(&folder, p)).cloned().collect();
                if !missing.is_empty() || new_name.is_some() {
                    agentlink::add(&exe, &folder, new_name.as_deref(), &missing)?;
                }
                let events: Vec<String> = rows.iter().map(|&r| agentlink::event_of_row(&t, &t.rows[r as usize])).collect();
                let file = agentlink::open(&exe, &folder, &events, &std::env::temp_dir())?;
                // the case it was taken to is remembered with the timeline (on this thread:
                // the window does not wait on the disk)
                if writes && let Some(first) = t.files.first() {
                    crate::sheet::ops::remember_case(&first.path, &folder);
                }
                Ok((if events.is_empty() { format!("agentc00pr opens on the case in {folder}") } else { format!("agentc00pr opens on {} row(s), in the case in {folder}", events.len()) }, file, folder.clone()))
            };
            let _ = tx.send(Msg::Agent(go()));
            ctx.request_repaint();
        });
    }

    // ------------------------------------------------------------- what arrives

    fn poll(&mut self) {
        // a write that ended without a word (it should not): its marks are kept as not saved
        let ended = self.saving.as_ref().filter(|h| h.is_finished()).map(|h| h.thread().id());
        self.poll_messages();
        // the write that had ended is still the one held: nothing arrived from it. (When its
        // word did arrive, the write held now is the next one, started on its heels.)
        if ended.is_some() && self.saving.as_ref().map(|h| h.thread().id()) == ended {
            self.saving = None;
            self.unsaved.append(&mut self.in_flight);
            let e = AllyError::marks(ErrorCode::MarksSaveFailed, Path::new(""), "the write of your marks ended without saying how it went; they are kept here");
            self.banner(Some(e.code()), e.to_string(), Some(Fix::SaveAgain));
        }
    }

    fn poll_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Loaded(generation, loaded) => {
                    if generation == self.load_generation {
                        self.loaded(*loaded);
                    }
                }
                Msg::Filtered { generation, base, density } => {
                    if generation != self.generation {
                        continue;
                    }
                    self.shown_generation = generation;
                    self.base = Arc::new(base);
                    self.density = density;
                    self.set_range();
                    // rows agentc00pr named that are not in these timelines: said, not left as an empty table
                    if !self.events.is_empty() && self.base.is_empty() && !self.t.rows.is_empty() {
                        let e = AllyError::agent(ErrorCode::AgentNoRows, format!("none of the {} row(s) it named is in the timeline(s) open here: they are rows of another timeline, or it was written again since", self.events.len()));
                        self.banner(Some(e.code()), e.to_string(), None);
                    }
                    // the row picked the last time, when the file still has it
                    if let Some(k) = self.restore_row.take()
                        && self.start.row.is_none()
                        && self.cursor.is_none()
                    {
                        let file = self.t.files.iter().position(|f| file_name(&f.path) == k.file);
                        let row = file.zip(u32::try_from(k.record).ok()).and_then(|(f, record)| self.t.find_record(f as u16, record, k.key));
                        if let Some(row) = row {
                            self.pick(row, Pick::One);
                            self.scroll_to = Some(row);
                            // (a row put back is not a change to remember)
                            if let Some(last) = &mut self.last_window {
                                last.row = Some(k);
                            }
                        }
                    }
                    if let Some(n) = self.start.row.take() {
                        if n >= 1 && (n as usize) <= self.shown_len() {
                            let row = self.row_at(n as usize - 1);
                            self.pick(row, Pick::One);
                            self.scroll_to = Some(row);
                        } else {
                            let e = AllyError::window(ErrorCode::WindowRowNotFound, format!("--ui-row {}: the rows shown are {}", n, thousands(self.shown_len() as u64)));
                            self.banner(Some(e.code()), e.to_string(), None);
                        }
                    }
                }
                Msg::Density { generation, density } => {
                    if generation == self.density_generation {
                        self.density = density;
                        self.density_pending = false;
                    }
                }
                Msg::Folders { key, folders } => {
                    if self.folders_pending == Some(key) {
                        self.folders_pending = None;
                        self.folders_key = key;
                        self.folders = Arc::new(folders);
                        self.folder_picked = None;
                    }
                }
                Msg::Saved(files) => self.saved(files),
                Msg::Cases(cases) => {
                    if let Some(dialogs::Dialog::Agent(d)) = &mut self.dialog {
                        d.listing = false;
                        match cases {
                            Ok(c) => {
                                // the case the timeline was taken to before is the one offered
                                if d.pick.is_none()
                                    && let Some(before) = &self.agent_case
                                {
                                    let same = |a: &str| a == before || std::fs::canonicalize(a).ok().is_some_and(|x| Some(x) == std::fs::canonicalize(before).ok());
                                    d.pick = c.iter().position(|(_, folder)| same(folder));
                                }
                                d.cases = c;
                            }
                            Err(e) => d.error = Some(e.to_string()),
                        }
                    }
                }
                Msg::Agent(done) => {
                    self.agent_working = false;
                    match done {
                        Ok((said, file, folder)) => {
                            self.events_files.extend(file);
                            self.dialog = None;
                            self.say(said);
                            self.agent_case = Some(folder);
                        }
                        Err(e) => match &mut self.dialog {
                            Some(dialogs::Dialog::Agent(d)) => d.error = Some(e.to_string()),
                            _ => self.banner(Some(e.code()), e.to_string(), None),
                        },
                    }
                }
            }
        }
    }

    pub fn do_action(&mut self, a: Action) {
        match a {
            Action::Cursor(row, how) => self.pick(row, how),
            Action::Verdict(v) => self.verdict(v),
            Action::Copy(text) => {
                self.ctx.copy_text(text);
                self.say("Copied");
            }
            Action::CopyRow(row) => {
                let r = &self.t.rows[row as usize];
                match table::record_text(&self.t.files[r.file as usize].path, r.record, r.key) {
                    Ok(line) => {
                        self.ctx.copy_text(line);
                        self.say("The row, as the CSV has it, copied");
                    }
                    Err(e) => self.banner(Some(e.code()), e.to_string(), Some(Fix::Reload)),
                }
            }
            Action::Term(term) => {
                if !self.expr.trim().is_empty() {
                    self.expr.push(' ');
                }
                self.expr.push_str(&term);
                self.refilter();
            }
            Action::Only(expr) => {
                self.quick = Quick::default();
                self.events.clear();
                self.expr = expr;
                self.refilter();
            }
            Action::Range(from, to) => {
                self.from = from;
                self.to = to;
                self.from_text = from.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_default();
                self.to_text = to.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_default();
                self.time_error = None;
                self.set_range();
            }
            Action::View(v) => self.view = v,
            Action::Agent(rows) => self.agent(rows),
            Action::Order => {
                self.newest_first = !self.newest_first;
                self.scroll = Scroll::default();
                self.scroll_to = self.cursor;
            }
            Action::SelectAll => {
                let n = self.shown_len().min(MOST_SELECTED);
                self.selected = (0..n).map(|p| self.row_at(p)).collect();
            }
            Action::Open(paths) => self.open(paths, None),
            Action::ScrollTo(row) => self.scroll_to = Some(row),
            Action::Span(mode) => self.respan(mode),
            Action::Finding(i) => {
                if let Some(f) = self.findings.get(i) {
                    let (expr, row) = (f.filter(), f.first_row);
                    self.do_action(Action::Only(expr));
                    self.do_action(Action::Range(None, None));
                    self.view = View::Timeline;
                    self.pick(row, Pick::One);
                    self.scroll_to = Some(row);
                }
            }
            Action::UseSaved(name) => self.use_saved(&name),
            Action::MoveColumn(col, by) => {
                if let Some(i) = self.columns.iter().position(|c| *c == col) {
                    // past the columns that are not in the table now, to the next one that is
                    let shown = self.shown_columns();
                    let mut j = i as i32 + by;
                    while j >= 0 && (j as usize) < self.columns.len() && !shown.contains(&self.columns[j as usize]) {
                        j += by;
                    }
                    if j >= 0 && (j as usize) < self.columns.len() {
                        let c = self.columns.remove(i);
                        self.columns.insert(j as usize, c);
                    }
                }
            }
            Action::HideColumn(col) => {
                if self.columns.len() > 1 {
                    self.columns.retain(|c| *c != col);
                }
            }
            Action::FolderPick(i) => {
                if let Some(f) = self.folders.get(i) {
                    let sep = if f.path.contains('/') && !f.path.contains('\\') { '/' } else { '\\' };
                    let mut term = if f.path.is_empty() { String::new() } else { format!("path:\"{}{}\"", f.path.trim_end_matches(sep), sep) };
                    if !f.host.is_empty() && self.t.facet(Col::Host).len() > 1 {
                        term.push_str(&format!(" host=\"{}\"", f.host));
                    }
                    if !term.is_empty() {
                        self.do_action(Action::Term(term.trim().to_string()));
                    }
                    self.view = View::Timeline;
                }
            }
        }
    }

    /// The window is going: what the analyst wrote is in its file before it does.
    pub fn closing(&mut self) {
        self.commit_note();
        if let Some(h) = self.saving.take() {
            let _ = h.join();
        }
        self.in_flight.clear();
        // what the last write said, and what still waits
        while let Ok(msg) = self.rx.try_recv() {
            if let Msg::Saved(files) = msg {
                for f in files {
                    if let Err(e) = f.result {
                        eprintln!("[!] {e}");
                        self.unsaved.extend(f.patches.into_iter().map(|p| (f.file, p)));
                    }
                }
            }
        }
        let batch = std::mem::take(&mut self.queue);
        if !batch.is_empty() {
            for f in write_batch(&self.t, batch) {
                if let Err(e) = f.result {
                    eprintln!("[!] {e}");
                    self.unsaved.extend(f.patches.into_iter().map(|p| (f.file, p)));
                }
            }
        }
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(l) = &self.loading {
            l.progress.cancel.store(true, Ordering::Relaxed);
        }
        // how the window is left is in its file before the window is gone
        if self.writes && !self.closed {
            self.closed = true;
            self.remember();
            if let Some((_, home)) = &self.home {
                statefile::flush_at(home);
                for e in statefile::problems_at(home) {
                    eprintln!("[!] {}", AllyError::from(e));
                }
            }
        }
    }

    // ------------------------------------------------------------- the frame

    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let began = std::time::Instant::now();
        self.time = ctx.input(|i| i.time);
        // a window behind another one, or minimised, is not being looked at
        let focused = ctx.input(|i| i.focused && i.viewport().focused != Some(false) && i.viewport().minimized != Some(true));
        self.poll();
        self.start_reopen();
        // the files are looked at for a write of another program when a frame is drawn
        // anyway (a key, the pointer, the window coming back to the front): never on a
        // timer of its own, so a window left alone asks for no frame
        if focused {
            self.check_stamps();
        }
        self.state_problems();
        if let Some(due) = self.expr_due {
            if self.time >= due {
                self.refilter();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(due - self.time));
            }
        }
        if self.view == View::Folders {
            self.ask_folders();
        }
        if !self.events_files.is_empty() && agentlink::remove_events(&std::env::temp_dir(), agentlink::EVENTS_KEPT) > 0 {
            self.events_files.retain(|f| f.exists());
        }

        let mut actions: Vec<Action> = Vec::new();
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            actions.push(Action::Open(dropped));
        }
        self.keys(&ctx, &mut actions);

        self.header(ui, &mut actions);
        self.banner_bars(ui);
        self.status(ui);
        if self.t.files.is_empty() {
            self.welcome(ui, &mut actions);
        } else {
            self.filter_bar(ui, &mut actions);
            strip::show(self, ui, &mut actions);
            if self.detail_open && self.view == View::Timeline && self.cursor.is_some() {
                detail::show(self, ui, &mut actions);
            }
            match self.view {
                View::Timeline => grid::show(self, ui, &mut actions),
                View::Hunt => hunt::show(self, ui, &mut actions),
                View::Folders => folders::show(self, ui, &mut actions),
            }
        }
        dialogs::show(self, &ctx);
        if let Some((text, until)) = self.toast.clone() {
            if self.time < until {
                let screen = ctx.content_rect();
                let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("toast")));
                let g = p.layout_no_wrap(text, theme::sans(13.0), theme::WOOL);
                let r = Rect::from_center_size(pos2(screen.center().x, screen.bottom() - 58.0), g.size() + vec2(28.0, 14.0));
                p.rect_filled(r, 8.0, theme::CARD);
                p.rect_stroke(r, 8.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                p.galley(r.center() - g.size() * 0.5, g, theme::WOOL);
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - self.time));
            } else {
                self.toast = None;
            }
        }

        for a in actions {
            self.do_action(a);
        }
        // the filter takes the keyboard on the frame after `/`, so the `/` is not typed in it
        if std::mem::take(&mut self.focus_search) {
            ctx.memory_mut(|m| m.request_focus(self.search_id));
        }
        self.shoot(&ctx);
        self.remember();
        // frames that take long for a while, with the effects on: the effects go off, said
        // once. Not when they were asked for by name (--ui-motion).
        let cost = began.elapsed().as_secs_f64();
        #[cfg(test)]
        let cost = self.frame_cost.unwrap_or(cost);
        if self.effects && !self.start.motion {
            if self.guard.frame(cost) {
                self.effects = false;
                calm::set_effects(&ctx, false);
                let said = format!("[{}] {}", ErrorCode::WindowSlowFrames, self.guard.said());
                self.banner(Some(ErrorCode::WindowSlowFrames), said, None);
            }
        } else {
            self.guard.rest();
        }
        // a window with nothing under way asks for no frame: the next one is the one a key
        // or the pointer brings. Work under way is shown ten times a second, twice a second
        // in a window nobody is looking at.
        let working = self.loading.is_some() || !self.settled() || self.pending() > 0 || self.agent_working;
        if let calm::Next::After(secs) = calm::next_frame(working, 0.1, None, focused) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(secs));
        }
    }

    /// The keys. None of them is taken while a text is being typed, nor with Ctrl, Cmd or
    /// Alt held; Esc closes a dialog before anything else.
    fn keys(&mut self, ctx: &egui::Context, actions: &mut Vec<Action>) {
        use egui::Key;
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if self.dialog.is_some() {
            if pressed(Key::Escape) {
                self.dialog = None;
            }
            return;
        }
        let mods = ctx.input(|i| i.modifiers);
        if ctx.egui_wants_keyboard_input() || mods.ctrl || mods.command || mods.alt || mods.mac_cmd {
            return;
        }
        if pressed(Key::Slash) && !self.t.files.is_empty() {
            self.focus_search = true;
            return;
        }
        if pressed(Key::Questionmark) {
            self.dialog = Some(dialogs::Dialog::Keys);
            return;
        }
        if self.t.files.is_empty() {
            return;
        }
        for (key, view) in [(Key::T, View::Timeline), (Key::H, View::Hunt), (Key::F, View::Folders)] {
            if pressed(key) {
                actions.push(Action::View(view));
            }
        }
        if pressed(Key::Escape) {
            if self.selected.len() > 1 {
                let keep = self.cursor;
                self.selected.clear();
                self.selected.extend(keep);
            } else if self.cursor.is_some() {
                self.commit_note();
                self.selected.clear();
                self.cursor = None;
                self.note_row = None;
            }
        }
        let (down, up) = (pressed(Key::ArrowDown) || pressed(Key::J), pressed(Key::ArrowUp) || pressed(Key::K));
        match self.view {
            View::Timeline => {
                let page = ((self.scroll_height() / ROW_H) as isize - 1).max(1);
                let by = if down {
                    1
                } else if up {
                    -1
                } else if pressed(Key::PageDown) {
                    page
                } else if pressed(Key::PageUp) {
                    -page
                } else if pressed(Key::End) {
                    isize::MAX / 2
                } else if pressed(Key::Home) {
                    isize::MIN / 2
                } else {
                    0
                };
                if by != 0 {
                    self.step(by, mods.shift);
                }
                if pressed(Key::Enter) || pressed(Key::Space) {
                    self.detail_open = !self.detail_open || self.cursor.is_none();
                    if self.cursor.is_none() {
                        self.step(1, false);
                    }
                }
                // a key marks what is on the screen: the row of the detail, when the filters
                // have left it out, is marked with the buttons of the detail and not by a key
                let in_sight = !self.selected.is_empty() || self.cursor.is_some_and(|c| self.place_of(c).is_some());
                for (key, verdict) in [(Key::Num1, "confirmed"), (Key::Num2, "suspicious"), (Key::Num3, "benign"), (Key::Num0, "")] {
                    if pressed(key) && in_sight {
                        actions.push(Action::Verdict(verdict));
                    }
                }
                if pressed(Key::N) {
                    // the next row the hunt flagged, after the one picked; with Shift, the one before
                    let n = self.shown_len();
                    let at = self.cursor.and_then(|c| self.place_of(c));
                    let flagged = |p: &usize| self.t.is_flagged(&self.t.rows[self.row_at(*p) as usize]);
                    let found = if mods.shift { (0..at.unwrap_or(n)).rev().find(flagged) } else { (at.map_or(0, |p| p + 1)..n).find(flagged) };
                    match found {
                        Some(p) => {
                            let row = self.row_at(p);
                            actions.push(Action::Cursor(row, Pick::One));
                            actions.push(Action::ScrollTo(row));
                        }
                        None => self.say(if mods.shift { "No flagged row before this one" } else { "No flagged row after this one" }),
                    }
                }
            }
            View::Hunt => {
                let shown = hunt::listed(self);
                if (down || up) && !shown.is_empty() {
                    let at = self.finding_picked.and_then(|f| shown.iter().position(|&i| i == f));
                    let to = match (at, down) {
                        (Some(p), true) => (p + 1).min(shown.len() - 1),
                        (Some(p), false) => p.saturating_sub(1),
                        (None, _) => 0,
                    };
                    self.finding_picked = Some(shown[to]);
                }
                if (pressed(Key::Enter) || pressed(Key::Space))
                    && let Some(f) = self.finding_picked
                {
                    actions.push(Action::Finding(f));
                }
            }
            View::Folders => {
                let shown = folders::listed(self);
                if (down || up) && !shown.is_empty() {
                    let at = self.folder_picked.and_then(|f| shown.iter().position(|&i| i == f));
                    let to = match (at, down) {
                        (Some(p), true) => (p + 1).min(shown.len() - 1),
                        (Some(p), false) => p.saturating_sub(1),
                        (None, _) => 0,
                    };
                    self.folder_picked = Some(shown[to]);
                }
                if (pressed(Key::Enter) || pressed(Key::Space))
                    && let Some(f) = self.folder_picked
                {
                    actions.push(Action::FolderPick(f));
                }
            }
        }
    }

    fn scroll_height(&self) -> f32 {
        self.ctx.data(|d| d.get_temp::<f32>(egui::Id::unique("table_height"))).unwrap_or(600.0)
    }

    fn header(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::Panel::top("header").exact_size(48.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(14, 8))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                ui.painter().image(self.mark.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                ui.label(egui::RichText::new("allymacb").font(theme::strong(17.0)).color(theme::WOOL));
                ui.label(egui::RichText::new(env!("CARGO_PKG_VERSION")).font(theme::mono(11.0)).color(theme::FAINT));
                ui.add_space(14.0);
                let flagged = self.findings.len();
                let hunt_label = if flagged > 0 { format!("Hunt  {}", thousands(flagged as u64)) } else { "Hunt".to_string() };
                for (view, label, tip) in [(View::Timeline, "Timeline".to_string(), "Every row, in time order, with the detail of the one picked (T)"), (View::Hunt, hunt_label, "The records the hunt flagged, one a line, strongest first (H)"), (View::Folders, "Folders".to_string(), "The activity of each folder in the time range chosen (F)")] {
                    let on = self.view == view;
                    let g = ui.painter().layout_no_wrap(label.clone(), theme::strong(13.0), theme::WOOL);
                    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 30.0), Sense::click());
                    let p = ui.painter();
                    if on {
                        p.rect_filled(r, 7.0, theme::ACCENT_DEEP);
                        p.rect_stroke(r, 7.0, Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
                    } else if resp.hovered() {
                        p.rect_filled(r, 7.0, theme::CARD);
                    }
                    p.text(r.center(), Align2::CENTER_CENTER, &label, theme::strong(13.0), if on { theme::WOOL } else { theme::DIM });
                    if resp.on_hover_text(tip).clicked() && !self.t.files.is_empty() {
                        actions.push(Action::View(view));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Keys").on_hover_text("Every key of the window (?)").clicked() {
                        self.dialog = Some(dialogs::Dialog::Keys);
                    }
                    if !self.t.files.is_empty() {
                        let rows = if self.selected.len() > 1 || (self.selected.len() == 1 && self.view == View::Timeline) { self.targets() } else { Vec::new() };
                        let tip = if rows.is_empty() { "Take the timeline into a case of agentc00pr, the workbench of the family, and open it there".to_string() } else { format!("Open agentc00pr on the {} row(s) picked, next to what the other tools say of the same host", rows.len()) };
                        if ui.add_enabled(!self.agent_working, egui::Button::new(if self.agent_working { "agentc00pr..." } else { "agentc00pr" })).on_hover_text(tip).clicked() {
                            actions.push(Action::Agent(rows));
                        }
                        if !self.changed.is_empty() && ui.button("Read again").on_hover_text("Reads the timelines again as they are on disk now").clicked() {
                            self.reload();
                        }
                    }
                    if ui.button("Open...").on_hover_text("Open timelines that allymacb wrote (-o). A CSV dropped on the window opens too").clicked()
                        && let Some(paths) = rfd::FileDialog::new().set_title("Timelines of allymacb").add_filter("timeline", &["csv"]).pick_files()
                    {
                        actions.push(Action::Open(paths));
                    }
                });
            });
        });
    }

    pub fn reload(&mut self) {
        let paths: Vec<PathBuf> = self.t.files.iter().map(|f| f.path.clone()).collect();
        if !paths.is_empty() {
            let hunt = self.start.hunt.clone();
            self.open(paths, hunt);
        }
    }

    fn banner_bars(&mut self, ui: &mut egui::Ui) {
        let mut dismiss = None;
        let mut fix = None;
        for (i, b) in self.banners.iter().enumerate() {
            egui::Panel::top(("banner", i)).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::mix(theme::PANEL, theme::HEATHER, 0.18)).inner_margin(egui::Margin::symmetric(14, 6))).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Dismiss").clicked() {
                            dismiss = Some(i);
                        }
                        match b.fix {
                            Some(Fix::Reload) => {
                                if ui.button("Read it again").clicked() {
                                    fix = Some(Fix::Reload);
                                    dismiss = Some(i);
                                }
                            }
                            Some(Fix::SaveAgain) => {
                                if ui.button("Save again").clicked() {
                                    fix = Some(Fix::SaveAgain);
                                    dismiss = Some(i);
                                }
                            }
                            None => {}
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(&b.text).color(theme::WOOL)).wrap());
                        });
                    });
                });
            });
        }
        if let Some(i) = dismiss {
            self.banners.remove(i);
        }
        match fix {
            Some(Fix::Reload) => self.reload(),
            Some(Fix::SaveAgain) => self.save_again(),
            None => {}
        }
    }

    fn status(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status").exact_size(26.0).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(14, 4))).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let small = |s: String, c: egui::Color32| egui::RichText::new(s).font(theme::sans(11.5)).color(c);
                if let Some(l) = &self.loading {
                    let names: Vec<String> = l.paths.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
                    ui.label(small(format!("Reading {}: {} rows, {:.0} %", short(&names.join(", "), 60), thousands(l.progress.rows.load(Ordering::Relaxed)), l.progress.share() * 100.0), theme::ACCENT));
                } else if self.t.files.is_empty() {
                    ui.label(small("No timeline open".to_string(), theme::DIM));
                } else {
                    let names: Vec<String> = self.t.files.iter().filter_map(|f| f.path.file_name().map(|n| n.to_string_lossy().to_string())).collect();
                    let what = if names.len() == 1 { names[0].clone() } else { format!("{} timelines ({})", names.len(), names.join(", ")) };
                    ui.label(small(short(&what, 70), theme::WOOL)).on_hover_text(self.t.files.iter().map(|f| format!("{}  ({} rows)", f.path.display(), thousands(f.rows))).collect::<Vec<_>>().join("\n"));
                    ui.label(small("\u{b7}".to_string(), theme::FAINT));
                    let (shown, all) = (self.shown_len() as u64, self.t.rows.len() as u64);
                    let rows = if !self.settled() && self.shown_generation != self.generation {
                        "narrowing the rows...".to_string()
                    } else if shown == all {
                        format!("{} rows, all shown", thousands(all))
                    } else {
                        format!("{} of {} rows shown", thousands(shown), thousands(all))
                    };
                    ui.label(small(rows, if shown == all { theme::DIM } else { theme::ACCENT }));
                    if self.filtered() {
                        let f = self.filter();
                        let mut said: Vec<String> = Vec::new();
                        if f.from.is_some() || f.to.is_some() {
                            said.push(format!("{} to {}", f.from.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_else(|| "the start".into()), f.to.map(|t| table::fmt_time(t, 0, 0)).unwrap_or_else(|| "the end".into())));
                        }
                        if !f.clauses.is_empty() {
                            said.push(f.expr());
                        }
                        if !f.events.is_empty() {
                            said.push(format!("{} row(s) named by agentc00pr", f.events.len()));
                        }
                        let args: Vec<String> = f.args().iter().map(|a| if a.starts_with("--") { a.clone() } else { format!("\"{}\"", a.replace('"', "\\\"")) }).collect();
                        ui.label(small(short(&said.join("  \u{b7}  "), 90), theme::DIM)).on_hover_text(format!("The same rows from the command line:\nallymacb --ui-timeline <CSV> {} --filter-out rows.csv", args.join(" ")));
                    }
                    if self.selected.len() > 1 {
                        ui.label(small("\u{b7}".to_string(), theme::FAINT));
                        ui.label(small(format!("{} rows picked", thousands(self.selected.len() as u64)), theme::WOOL));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(small(format!("drawn by {}", self.renderer), theme::FAINT));
                    if !self.warnings.is_empty() {
                        let n: u64 = self.warnings.iter().map(|w| w.count).sum();
                        ui.label(small(format!("{} row(s) with a problem", thousands(n)), theme::EMBER)).on_hover_text(self.warnings.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("\n"));
                    }
                    if self.unsaved() > 0 {
                        ui.label(small(format!("{} mark(s) NOT saved", self.unsaved()), theme::HEATHER)).on_hover_text("A write into the timeline failed: the marks are kept here. Save again, in the line above, tries once more");
                    } else if self.pending() > 0 {
                        ui.label(small("saving your marks...".to_string(), theme::BROOM));
                    } else if self.saved_at.is_some() {
                        ui.label(small(format!("{} mark(s), all saved in the CSV", thousands(self.t.marked() as u64)), theme::MOSS));
                    } else if self.t.marked() > 0 {
                        ui.label(small(format!("{} mark(s) in the CSV", thousands(self.t.marked() as u64)), theme::DIM));
                    }
                });
            });
        });
    }

    /// With no timeline open: what the window is for and how one is opened.
    fn welcome(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::INK)).show(ui, |ui| {
            let area = ui.available_rect_before_wrap();
            let card = Rect::from_center_size(area.center(), vec2(640.0_f32.min(area.width() - 40.0), 372.0_f32.min(area.height() - 20.0)));
            ui.painter().rect_filled(card, 12.0, theme::PANEL);
            ui.painter().rect_stroke(card, 12.0, Stroke::new(1.0, theme::LINE_SOFT), egui::StrokeKind::Inside);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(card.shrink2(vec2(34.0, 26.0))).layout(egui::Layout::top_down(egui::Align::Min)));
            let ui = &mut inner;
            if let Some(l) = &self.loading {
                let names: Vec<String> = l.paths.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
                ui.label(egui::RichText::new("Reading the timeline").font(theme::strong(22.0)).color(theme::WOOL));
                ui.add_space(6.0);
                ui.label(egui::RichText::new(short(&names.join(", "), 80)).font(theme::mono(12.0)).color(theme::DIM));
                ui.add_space(18.0);
                let share = l.progress.share();
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                ui.painter().rect_filled(bar, 5.0, theme::INK_DEEP);
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * share, bar.height())), 5.0, theme::ACCENT);
                ui.add_space(10.0);
                ui.label(egui::RichText::new(format!("{} rows read  \u{b7}  {} of {}  \u{b7}  {:.0} %", thousands(l.progress.rows.load(Ordering::Relaxed)), table::human_size(l.progress.bytes.load(Ordering::Relaxed)), table::human_size(l.progress.total.load(Ordering::Relaxed)), share * 100.0)).color(theme::DIM));
                ui.add_space(6.0);
                ui.label(egui::RichText::new("The window stays free while it reads: a timeline of millions of rows takes some seconds.").color(theme::FAINT));
                return;
            }
            ui.label(egui::RichText::new("No timeline open").font(theme::strong(22.0)).color(theme::WOOL));
            ui.add_space(4.0);
            ui.label(egui::RichText::new("This window reads a timeline allymacb wrote: every row is a moment a file was modified, accessed, changed or born.").color(theme::DIM));
            ui.add_space(14.0);
            for (n, what, how) in [
                ("1", "Write a timeline from the evidence", "allymacb -f disk.E01 --investigation-from 2026-11-01 -o timeline.csv"),
                ("2", "Open it here", "the Open... button, a CSV dropped on this window, or"),
                ("", "", "allymacb --ui --ui-timeline timeline.csv"),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    if !n.is_empty() {
                        ui.painter().circle_filled(r.center(), 11.0, theme::ACCENT_DEEP);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, n, theme::strong(12.0), theme::ACCENT);
                    }
                    ui.vertical(|ui| {
                        if !what.is_empty() {
                            ui.label(egui::RichText::new(what).font(theme::strong(13.5)).color(theme::WOOL));
                        }
                        ui.label(egui::RichText::new(how).font(theme::mono(12.0)).color(theme::DIM));
                    });
                });
                ui.add_space(2.0);
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let open = egui::Button::new(egui::RichText::new("Open a timeline...").font(theme::strong(14.0)).color(theme::INK_DEEP)).fill(theme::ACCENT).min_size(vec2(190.0, 36.0));
                if ui.add(open).clicked()
                    && let Some(paths) = rfd::FileDialog::new().set_title("Timelines of allymacb").add_filter("timeline", &["csv"]).pick_files()
                {
                    actions.push(Action::Open(paths));
                }
            });
            ui.add_space(10.0);
            ui.label(egui::RichText::new("Your verdict and notes are written into the CSV itself, in its last two columns.").color(theme::FAINT));
        });
    }

    /// The fast filters and the filter typed.
    fn filter_bar(&mut self, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
        let t = self.t.clone();
        let mut changed = false;
        egui::Panel::top("filters").resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(theme::INK).inner_margin(egui::Margin { left: 14, right: 14, top: 8, bottom: 4 })).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let wide = (ui.available_width() * 0.30).clamp(210.0, 420.0);
                let find = ui.add(egui::TextEdit::singleline(&mut self.expr).id(self.search_id).font(theme::mono(12.0)).hint_text("Filter: a word of the path, or column:text   ( / )").desired_width(wide).margin(egui::Margin::symmetric(8, 6)));
                let find = find.on_hover_text("Narrows the rows. A word is looked for in the path; column:text asks a column to contain a text, column=text to be it, -term leaves rows out, a|b is either, size>10k and hunt_score>=50 compare. Example:  temp .exe -path:\"Program Files\" macb:b size>1m\nThe same text is what --ui-filter takes on the command line.");
                if find.changed() {
                    self.expr_due = Some(self.time + TYPING_WAIT);
                }
                if find.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    changed = true;
                }
                // the four letters, each in the colour the logo gives it
                for (k, (letter, what)) in [("M", "modified: the content was written"), ("A", "accessed: the file was read"), ("C", "changed: the record (MFT entry, inode) was written"), ("B", "born: the file was created")].iter().enumerate() {
                    let on = self.quick.macb & (1 << k) != 0;
                    let c = theme::MACB[k];
                    let text = egui::RichText::new(*letter).font(theme::strong(13.0)).color(if on { theme::INK_DEEP } else { c });
                    let b = egui::Button::new(text).fill(if on { c } else { theme::PANEL }).stroke(Stroke::new(1.0, theme::tint(c, if on { 1.0 } else { 0.55 }))).min_size(vec2(28.0, 28.0));
                    if ui.add(b).on_hover_text(format!("Only rows with {letter}, {what}. Several letters: rows with any of them (macb:)")).clicked() {
                        self.quick.macb ^= 1 << k;
                        changed = true;
                    }
                }
                changed |= facet_menu(ui, "Host", &t, Col::Host, &mut self.quick.hosts);
                changed |= facet_menu(ui, "Action", &t, Col::Action, &mut self.quick.actions);
                changed |= facet_menu(ui, "Source", &t, Col::Source, &mut self.quick.sources);
                let (label, tip) = match self.quick.deleted {
                    None => ("Deleted: any", "Every row. Click: only rows of deleted files"),
                    Some(true) => ("Only deleted", "Only rows of files known to be deleted (deleted=yes). Click: only the ones that are not"),
                    Some(false) => ("Not deleted", "Only rows of files not known to be deleted (deleted=no). Click: every row"),
                };
                if ui.add(toggle(label, self.quick.deleted.is_some(), theme::SNOW)).on_hover_text(tip).clicked() {
                    self.quick.deleted = match self.quick.deleted {
                        None => Some(true),
                        Some(true) => Some(false),
                        Some(false) => None,
                    };
                    changed = true;
                }
                changed |= choice_menu(ui, "Hunt", &mut self.quick.hunt, &[("", "any"), ("flagged", "flagged: significant or candidate"), ("significant", "significant"), ("candidate", "candidate")], theme::HEATHER);
                changed |= choice_menu(ui, "Verdict", &mut self.quick.verdict, &[("", "any"), ("marked", "marked: any verdict"), ("none", "not marked"), ("confirmed", "confirmed"), ("suspicious", "suspicious"), ("benign", "benign")], theme::BROOM);
                let gave_way = if self.view == View::Timeline { self.gave_way.clone() } else { Vec::new() };
                let label = if gave_way.is_empty() { "Columns".to_string() } else { format!("Columns  \u{2212}{}", gave_way.len()) };
                let tip = if gave_way.is_empty() {
                    "Which of the 19 columns the table shows. All of them are always in the detail of the row".to_string()
                } else {
                    format!("Which of the 19 columns the table shows. {} chosen column(s) are not in the table now, for lack of room: {}. They are in the detail of the row; a wider window, or the detail closed (Enter), brings them back", gave_way.len(), gave_way.iter().map(|c| c.name()).collect::<Vec<_>>().join(", "))
                };
                let cols = ui.button(label).on_hover_text(tip);
                egui::Popup::menu(&cols).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(230.0);
                    ui.horizontal(|ui| {
                        if ui.button("All 19").clicked() {
                            self.columns = Col::ALL.to_vec();
                        }
                        if ui.button("The usual").on_hover_text("The usual columns, in the order of the file, at their usual widths").clicked() {
                            self.columns = DEFAULT_COLUMNS.to_vec();
                            self.widths.clear();
                        }
                    });
                    ui.separator();
                    ui.checkbox(&mut self.hide_empty, "Leave out the empty ones").on_hover_text("A column with nothing in any row of this timeline (host, when the evidence named none; action, outside the change journal) is not shown");
                    ui.checkbox(&mut self.fit, "Fit them to the window").on_hover_text("On: the table never moves sideways. When the window is too narrow for the columns chosen they get narrower, and then the ones that matter least leave the table (the time and the path never do). Off: every column chosen is in the table, which moves sideways when they do not fit");
                    ui.separator();
                    for c in Col::ALL {
                        let mut on = self.columns.contains(&c);
                        let label = if self.hide_empty && on && self.column_empty(c) {
                            format!("{}   (empty here)", c.name())
                        } else if on && gave_way.contains(&c) {
                            format!("{}   (no room now)", c.name())
                        } else {
                            c.name().to_string()
                        };
                        if ui.checkbox(&mut on, label).changed() {
                            if on {
                                // in the order of the file while the others are; last otherwise
                                let in_order = self.columns.is_sorted();
                                self.columns.push(c);
                                if in_order {
                                    self.columns.sort();
                                }
                            } else if self.columns.len() > 1 {
                                self.columns.retain(|x| *x != c);
                            }
                        }
                    }
                    ui.separator();
                    ui.colored_label(theme::FAINT, "Drag the right edge of a column's name to size it;\nright click the name to move it or take it out.");
                });
                // the filters saved under a name for this timeline
                let saved = self.saved_filters();
                let label = if saved.is_empty() { "Saved".to_string() } else { format!("Saved  {}", saved.len()) };
                let resp = ui.button(label).on_hover_text("Filters saved under a name for this timeline: the filter typed, the fast filters and the time range, together. Kept with what the window remembers of the timeline (--state says where); --use-filter NAME asks for one from the command line");
                egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    ui.set_min_width(300.0);
                    let can_save = self.filtered() && self.events.is_empty() && self.expr_error.is_none() && self.time_error.is_none();
                    if ui.add_enabled(can_save, egui::Button::new("Save the filter as...")).on_hover_text("Gives the filter as it stands a name. Nothing to save while every row is shown").clicked() {
                        self.dialog = Some(dialogs::Dialog::FilterName(dialogs::FilterName { old: None, name: String::new(), error: None, focus: true }));
                        ui.close();
                    }
                    ui.separator();
                    if saved.is_empty() {
                        ui.colored_label(theme::FAINT, "No filter is saved for this timeline yet.");
                    }
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        for f in &saved {
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.add(egui::Button::new(egui::RichText::new("delete").font(theme::sans(11.0)).color(theme::DIM)).frame(false)).on_hover_text("Deletes this saved filter. The rows and the marks are not touched").clicked() {
                                        let _ = self.saved_op(FilterOp::Delete(f.name.clone()));
                                    }
                                    if ui.add(egui::Button::new(egui::RichText::new("rename").font(theme::sans(11.0)).color(theme::DIM)).frame(false)).clicked() {
                                        self.dialog = Some(dialogs::Dialog::FilterName(dialogs::FilterName { old: Some(f.name.clone()), name: f.name.clone(), error: None, focus: true }));
                                        ui.close();
                                    }
                                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        if ui.add(egui::Button::new(short(&f.name, 34)).frame(false)).on_hover_text(format!("{}\nClick: narrow the rows with it", f.said())).clicked() {
                                            actions.push(Action::UseSaved(f.name.clone()));
                                            ui.close();
                                        }
                                    });
                                });
                            });
                        }
                    });
                });
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(egui::RichText::new("From").color(theme::FAINT));
                let from = ui.add(egui::TextEdit::singleline(&mut self.from_text).font(theme::mono(12.0)).hint_text("first row").desired_width(150.0)).on_hover_text("The start of the time range, UTC: a day, or a day and an hour (--ui-from). A drag over the strip below sets both ends");
                ui.label(egui::RichText::new("to").color(theme::FAINT));
                let to = ui.add(egui::TextEdit::singleline(&mut self.to_text).font(theme::mono(12.0)).hint_text("last row").desired_width(150.0)).on_hover_text("The end of the time range, UTC, itself included: a day ends at its last second (--ui-to)");
                if from.lost_focus() || to.lost_focus() {
                    let before = (self.from, self.to);
                    self.read_times();
                    if (self.from, self.to) != before && self.time_error.is_none() {
                        self.set_range();
                    }
                }
                if (self.from.is_some() || self.to.is_some()) && ui.add(egui::Button::new(egui::RichText::new("\u{d7} range").color(theme::DIM)).frame(false)).on_hover_text("Every time again").clicked() {
                    actions.push(Action::Range(None, None));
                }
                if !self.events.is_empty() {
                    let chip = egui::Button::new(egui::RichText::new(format!("\u{d7} {} row(s) named by agentc00pr", self.events.len())).color(theme::ACCENT)).fill(theme::ACCENT_DEEP);
                    if ui.add(chip).on_hover_text("The window was opened on these rows alone. Click to see every row").clicked() {
                        self.events.clear();
                        changed = true;
                    }
                }
                if let Some(e) = self.expr_error.as_ref().or(self.time_error.as_ref()) {
                    ui.add(egui::Label::new(egui::RichText::new(e.to_string()).color(theme::HEATHER)).truncate()).on_hover_text(e.to_string());
                } else if self.filtered() {
                    if ui.add(egui::Button::new(egui::RichText::new("Clear every filter").color(theme::DIM)).frame(false)).clicked() {
                        self.quick = Quick::default();
                        self.expr.clear();
                        self.events.clear();
                        actions.push(Action::Range(None, None));
                        changed = true;
                    }
                }
            });
        });
        if changed {
            self.refilter();
        }
    }

    /// The picture `--ui-shot` asks for, once what opens has opened.
    fn shoot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot.clone() else { return };
        if self.settled() && self.pending() == 0 && self.shot_ready_at.is_none() {
            self.shot_ready_at = Some(self.time);
        }
        let wait = self.start.shot_after.unwrap_or(0.4);
        let due = self.shot_ready_at.is_some_and(|at| self.time > at + wait);
        if !self.shot_asked && due && self.settled() {
            self.shot_asked = true;
            let (done, error, ctx2) = (self.shot_done.clone(), self.shot_error.clone(), ctx.clone());
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image: Arc<egui::ColorImage>| {
                let [w, h] = image.size;
                if let Err(e) = image::save_buffer(&path, image.as_raw(), w as u32, h as u32, image::ExtendedColorType::Rgba8) {
                    *error.lock().unwrap() = Some(format!("{}: {e}", path.display()));
                }
                done.store(true, Ordering::SeqCst);
                ctx2.request_repaint();
            })));
        }
        if self.shot_done.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }
}

/// The strip of a table's rows over what `mode` spans.
fn density_of(t: &Table, base: &[u32], mode: SpanMode) -> Density {
    let span = match mode {
        SpanMode::Custom(a, b) => Some((a, b)),
        SpanMode::Usual => summary::usual_span(t, base),
        SpanMode::Whole => {
            let first = base.partition_point(|&i| !t.rows[i as usize].has_time());
            base.get(first).zip(base.last()).map(|(a, b)| (t.rows[*a as usize].secs, t.rows[*b as usize].secs))
        }
    };
    match span {
        Some((from, to)) => summary::density(t, base, from, to.max(from + BINS as i64 - 1), BINS),
        None => Density { no_time: base.len() as u64, ..Default::default() },
    }
}

/// Writes a batch of marks, file by file.
fn write_batch(t: &Table, batch: Vec<(u16, Patch)>) -> Vec<SavedFile> {
    let mut files: Vec<u16> = batch.iter().map(|(f, _)| *f).collect();
    files.sort_unstable();
    files.dedup();
    files
        .into_iter()
        .map(|file| {
            let patches: Vec<Patch> = batch.iter().filter(|(f, _)| *f == file).map(|(_, p)| p.clone()).collect();
            let path = &t.files[file as usize].path;
            let result = marks::write_marks(path, &patches);
            SavedFile { file, patches, result, stamp: table::stamp(path) }
        })
        .collect()
}

/// A text cut to `max` characters, with dots where it was cut.
pub fn short(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut s: String = text.chars().take(max.saturating_sub(1)).collect();
    s.push('\u{2026}');
    s
}

/// The text of a cell on one line, cut with dots where its room ends. The right edge of
/// what was drawn.
pub fn cell_text(p: &egui::Painter, at: egui::Pos2, room: f32, text: &str, font: egui::FontId, color: egui::Color32) -> f32 {
    if text.is_empty() || room <= 4.0 {
        return at.x;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let g = p.layout_job(job);
    let right = at.x + g.size().x;
    p.galley(pos2(at.x, at.y - g.size().y * 0.5), g, color);
    right
}

pub fn caption(text: &str) -> egui::RichText {
    egui::RichText::new(text).font(theme::strong(10.5)).color(theme::FAINT)
}

/// A button that is on or off.
fn toggle(label: &str, on: bool, color: egui::Color32) -> egui::Button<'static> {
    let text = egui::RichText::new(label.to_string()).color(if on { color } else { theme::DIM });
    egui::Button::new(text).fill(if on { theme::mix(theme::PANEL, color, 0.2) } else { theme::PANEL }).stroke(Stroke::new(1.0, if on { color } else { theme::LINE }))
}

/// A menu of the values of a column, to keep the rows of some of them.
fn facet_menu(ui: &mut egui::Ui, label: &str, t: &Table, col: Col, chosen: &mut BTreeSet<String>) -> bool {
    let mut changed = false;
    let text = if chosen.is_empty() { label.to_string() } else if chosen.len() == 1 { format!("{}: {}", label, short(chosen.iter().next().map(|s| if s.is_empty() { "(none)" } else { s }).unwrap_or(""), 16)) } else { format!("{}: {}", label, chosen.len()) };
    let resp = ui.add(toggle(&text, !chosen.is_empty(), theme::ACCENT)).on_hover_text(format!("Only the rows whose {} is one of the ones ticked ({}=a|b)", col.name(), col.name()));
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.set_min_width(230.0);
        if ui.add_enabled(!chosen.is_empty(), egui::Button::new("Every one")).clicked() {
            chosen.clear();
            changed = true;
        }
        ui.separator();
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for &(sym, n) in t.facet(col).iter().take(400) {
                let value = t.syms.text(sym).to_string();
                let mut on = chosen.contains(&value);
                let name = if value.is_empty() { "(none)".to_string() } else { short(&value, 40) };
                if ui.checkbox(&mut on, format!("{}   {}", name, thousands(n))).changed() {
                    if on {
                        chosen.insert(value);
                    } else {
                        chosen.remove(&value);
                    }
                    changed = true;
                }
            }
        });
    });
    changed
}

/// A menu to choose one of a few words.
fn choice_menu(ui: &mut egui::Ui, label: &str, chosen: &mut String, choices: &[(&str, &str)], color: egui::Color32) -> bool {
    let mut changed = false;
    let text = if chosen.is_empty() { label.to_string() } else { format!("{}: {}", label, if chosen == "none" { "not marked" } else { chosen.as_str() }) };
    let resp = ui.add(toggle(&text, !chosen.is_empty(), color));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(220.0);
        for (value, said) in choices {
            if ui.selectable_label(chosen == value, *said).clicked() {
                *chosen = value.to_string();
                changed = true;
                ui.close();
            }
        }
    });
    changed
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.closing();
    }
}

impl softwin::SoftApp for App {
    fn frame(&mut self, ui: &mut egui::Ui) {
        App::frame(self, ui);
    }

    fn on_exit(&mut self) {
        self.closing();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // however the window went: what the analyst wrote is in its file
        self.closing();
    }
}

fn window_options(start: &StartOptions) -> eframe::NativeOptions {
    let size = start.shot_size.filter(|_| start.shot.is_some()).unwrap_or((1480.0, 920.0));
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("allymacb {}", env!("CARGO_PKG_VERSION")))
            .with_inner_size([size.0, size.1])
            .with_min_inner_size([1000.0, 620.0])
            .with_drag_and_drop(true)
            .with_icon(Arc::new(window_icon()))
            .with_app_id("allymacb"),
        centered: true,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    }
}

/// Checks what the window was asked to open with, before anything is opened.
pub fn check(start: &StartOptions) -> Result<()> {
    let renderer = renderer_of(start.renderer.as_deref(), None)?;
    if renderer == calm::Renderer::Picture && start.shot.is_none() {
        return Err(AllyError::window(ErrorCode::WindowPictureNeedsShot, "--ui-renderer picture opens no window: it needs --ui-shot <PNG> to have something to do"));
    }
    if start.shot.is_some() && !(1.0..=3.0).contains(&start.shot_scale) {
        return Err(AllyError::window(ErrorCode::WindowBadShotSize, format!("--ui-shot-scale {}: pixels for each point of the picture, from 1 to 3", start.shot_scale)));
    }
    Ok(())
}

/// What is said when neither OpenGL nor the CPU could open a window.
pub fn open_failed(e: String) -> AllyError {
    AllyError::window(ErrorCode::WindowOpenFailed, format!("the window could not be opened ({e}). On a host with no screen, --ui-renderer picture with --ui-shot draws it into a PNG"))
}

/// What draws the window, from `--ui-renderer` and, when it is not given, from the
/// environment (`ALLYMACB_UI_RENDERER`, what the command started again after OpenGL failed
/// is told). A name that is not a renderer is refused.
pub fn renderer_of(option: Option<&str>, env: Option<&str>) -> Result<calm::Renderer> {
    let asked = calm::renderer_asked(option, env);
    calm::renderer_named(&asked).ok_or_else(|| {
        let from = if option.is_some() { "--ui-renderer".to_string() } else { calm::renderer_env() };
        AllyError::window(ErrorCode::WindowBadRenderer, format!("{from} '{asked}': glow (OpenGL), software (the CPU) or picture (no window: frames drawn in memory for --ui-shot)"))
    })
}

/// Opens the window and stays in it until it is closed.
///
/// With nothing asked, the machine decides: the CPU draws on a remote desktop and where
/// there is no GPU driver (`softwin::should_draw_on_cpu`), OpenGL elsewhere. When OpenGL
/// cannot open the window, one line says so (`ERR_WINDOW_FELL_BACK_15013`) and the same
/// command is started again drawn by the CPU; this process waits for it and ends with its
/// exit code. (A process has one window-system loop for its whole life: the CPU's window
/// cannot open in the process whose attempt with OpenGL made one.)
pub fn run(start: StartOptions) -> Result<()> {
    check(&start)?;
    let failed = open_failed;
    let renderer = renderer_of(start.renderer.as_deref(), std::env::var(calm::renderer_env()).ok().as_deref())?;
    let fell_back = std::env::var_os(calm::fell_back_env()).is_some();
    let software = |why: &str, start: StartOptions| {
        let ctx = egui::Context::default();
        let name = format!("the CPU ({}, {why})", softwin::simd_name());
        let options = window_options(&start);
        let app = App::new(&ctx, name, StartOptions { on_cpu: true, ..start });
        softwin::run(options.viewport, ctx, app)
    };
    // whether OpenGL got as far as making the window: after that a failure is not a missing driver
    let opened = std::rc::Rc::new(std::cell::Cell::new(false));
    let gpu = |start: StartOptions| {
        let opened = opened.clone();
        eframe::run_native(
            "allymacb",
            window_options(&start),
            Box::new(move |cc| {
                opened.set(true);
                Ok(Box::new(App::new(&cc.egui_ctx, "OpenGL".to_string(), start)))
            }),
        )
        .map_err(|e| e.to_string())
    };
    let gave_up = |text: String| AllyError::window(ErrorCode::WindowOpenFailed, text);
    match renderer {
        calm::Renderer::OpenGl => gpu(start).map_err(|e| match calm::after_opengl_failed(&e, true, opened.get(), fell_back) {
            calm::AfterOpenGl::GiveUp(t) | calm::AfterOpenGl::StartAgain(t) => gave_up(t),
        }),
        calm::Renderer::Cpu => software(if fell_back { "OpenGL could not open the window" } else { "asked for" }, start).map_err(failed),
        calm::Renderer::Picture => picture(start),
        calm::Renderer::Auto => {
            let (on_cpu, why) = softwin::should_draw_on_cpu();
            if on_cpu {
                return software(&why, start).map_err(failed);
            }
            let Err(e) = gpu(start) else { return Ok(()) };
            // OpenGL could not open the window (a server, a VM without a GPU): the CPU can,
            // in a process of its own
            match calm::after_opengl_failed(&e, false, opened.get(), fell_back) {
                calm::AfterOpenGl::GiveUp(t) => Err(gave_up(t)),
                calm::AfterOpenGl::StartAgain(line) => {
                    eprintln!("[!] [{}] {line}", ErrorCode::WindowFellBack);
                    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
                    match calm::start_again(std::env::current_exe(), &args) {
                        calm::Ended::Well => Ok(()),
                        // the exit code of this command is the one of the window that was drawn
                        calm::Ended::Code(code) => std::process::exit(code),
                        calm::Ended::Failed(t) => Err(AllyError::window(ErrorCode::WindowStartAgain, format!("{t}. --ui-renderer software asks for the CPU from the start"))),
                    }
                }
            }
        }
    }
}

/// The window with no screen at all (`--ui-renderer picture`): the same frames, drawn by
/// the CPU into memory, until the picture `--ui-shot` asks for is written. For a server
/// with no display, a build machine, a sandbox.
pub fn picture(start: StartOptions) -> Result<()> {
    picture_within(start, std::time::Duration::from_secs(900))
}

/// [`picture`], giving up after `limit`.
pub fn picture_within(start: StartOptions, limit: std::time::Duration) -> Result<()> {
    use softwin::soft::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
    check(&start)?;
    let Some(shot) = start.shot.clone() else {
        return Err(AllyError::window(ErrorCode::WindowPictureNeedsShot, "--ui-renderer picture opens no window: it needs --ui-shot <PNG> to have something to do"));
    };
    let scale = start.shot_scale.clamp(1.0, 3.0);
    let (sw, sh) = start.shot_size.unwrap_or((1500.0, 940.0));
    let size = vec2(sw, sh);
    let (w, h) = ((size.x * scale).round() as usize, (size.y * scale).round() as usize);
    let ctx = egui::Context::default();
    let mut app = App::new(&ctx, format!("the CPU, no screen ({})", softwin::simd_name()), StartOptions { on_cpu: true, ..start });
    let mut render = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
    let fill = ctx.global_style().visuals.panel_fill;
    let mut pixels = vec![[fill.r(), fill.g(), fill.b(), 255]; w * h];
    let began = std::time::Instant::now();
    loop {
        let area = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut raw = egui::RawInput { screen_rect: Some(area), time: Some(began.elapsed().as_secs_f64()), focused: true, ..Default::default() };
        let info = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
        info.native_pixels_per_point = Some(scale);
        info.inner_rect = Some(area);
        info.focused = Some(true);
        let mut out = ctx.run_ui(raw, |ui| app.frame(ui));
        let mut textures = std::mem::take(&mut out.textures_delta);
        let prims = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        {
            let mut target = BufferMutRef::new(&mut pixels, w, h);
            render.render(&mut target, &prims, &textures, out.pixels_per_point);
        }
        // the rasteriser read the texture changes without taking them: they are done with
        textures.clear();
        let mut close = false;
        if let Some(vo) = out.viewport_output.remove(&egui::ViewportId::ROOT) {
            for command in vo.commands {
                match command {
                    egui::ViewportCommand::Screenshot(callback) => {
                        let rgba: Vec<u8> = pixels.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
                        callback.complete(Arc::new(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba)));
                    }
                    egui::ViewportCommand::Close => close = true,
                    _ => {}
                }
            }
        }
        if close {
            app.closing();
            if let Some(e) = app.shot_error.lock().unwrap().take() {
                return Err(AllyError::window(ErrorCode::WindowShotWrite, format!("the picture could not be written ({e})")));
            }
            let _ = &shot;
            return Ok(());
        }
        if began.elapsed() > limit {
            app.closing();
            return Err(AllyError::window(ErrorCode::WindowShotTimeout, format!("the picture was not taken in {:.0} seconds: what was opening did not end", limit.as_secs_f64())));
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

/// A path as a short name for a title.
pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
