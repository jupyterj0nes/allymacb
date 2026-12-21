//! What a tool keeps about a timeline, in one file.
//!
//! This file is the same in every tool whose window is built on `sheet`: everything that
//! changes from one tool to another is in the first section below ([`TOOL`], [`TABLE_KEYS`],
//! [`code`], [`summary`]). It uses the standard library, `serde_json` and `crate::casefile`.
//!
//! Where that one file is depends on whether the timeline is inside a case of agentc00pr:
//!
//! - Outside a case: `DIR/BASE.<tool>` next to the timeline `DIR/NAME.csv`, BASE being NAME
//!   without a `.<tool>` at its end (`WS01.allymacb.csv` -> `WS01.allymacb`, not
//!   `WS01.allymacb.allymacb`). Made only when there is something to keep.
//! - Inside a case (one of the folders above the timeline holds a `case.json`; the nearest
//!   one is the case): ONE file for the whole case, `<case folder>/case.agentc00pr`, and
//!   nothing next to the timeline. Its layout:
//!   `{"agentc00pr_file": 2, "timelines": {"processed/WS01/allymacb/WS01.csv": {"allymacb": {...}}}}`,
//!   the key of a timeline being its path from the case folder, with forward slashes. The
//!   tool writes its own object alone: other top-level keys, other timelines and the
//!   objects of other tools under the same timeline stay as found. `case.json` is never
//!   written. That file holds what is remembered, which is small. The keys named in
//!   [`TABLE_KEYS`] are tables that can be worked out again (megabytes for a large
//!   timeline): inside a case they are in `<case folder>/cache/<tool>/<path of the
//!   timeline>.json`, the part of a case that may be deleted. To whoever calls this module
//!   they are keys of the one object like the others.
//!
//! Both files are written by `crate::casefile`, under a lock on the file itself, so that no
//! writing of another window or another tool is lost.
//!
//! The object is the same in both places. It names its timeline (`timeline`, the file name
//! of the CSV). Whoever writes a key leaves every other key as it was, the ones it does not
//! know too.
//!
//! Two timelines of one folder can ask for the same name: `WS01.csv` and
//! `WS01.<tool>.csv` both give `WS01.<tool>`. The object says which timeline it is of, and
//! `WS01.csv` has the name: `WS01.<tool>.csv` then keeps its part in `WS01.<tool>.<tool>`,
//! for as long as `WS01.<tool>` is the file of `WS01.csv` (see [`home_of`] and
//! [`home_to_write`]).
//!
//! That is the whole of it: no other file is looked at. What a build of before kept
//! elsewhere (a `.<tool>` next to a timeline of a case, a doubled name while `BASE.<tool>`
//! is free, a `NAME.agentc00pr` for each timeline, a side file of a table) is not read, not
//! moved, not removed and not said.
//!
//! The object is read part by part (`sheet::remember`): a part that is not of the kind this
//! version reads is said once ([`Kind::Unread`]), is not used, and is written back as found.

use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

use crate::casefile;

// ---------------------------------------------------------------- what changes from tool to tool

/// The tool's key in the file of a case, and the extension of its own file.
pub const TOOL: &str = "allymacb";

/// The keys of the object that are tables worked out from the timeline or its evidence:
/// inside a case they are kept in the cache of the case, not in its one file.
pub const TABLE_KEYS: &[&str] = &["hunt"];

/// The code of each kind of failure, in this tool's scheme.
pub fn code(kind: Kind) -> &'static str {
    use crate::error::ErrorCode as C;
    match kind {
        Kind::Corrupt => C::StateCorrupt,
        Kind::Write => C::StateWrite,
        Kind::Busy => C::StateBusy,
        Kind::Part => C::StatePart,
        Kind::Other => C::StateOther,
        Kind::NoLock => C::StateNoLock,
        Kind::Unread => C::StateUnread,
    }
    .as_str()
}

impl From<Error> for crate::error::AllyError {
    fn from(e: Error) -> Self {
        use crate::error::ErrorCode as C;
        let code = match e.kind {
            Kind::Corrupt => C::StateCorrupt,
            Kind::Write => C::StateWrite,
                Kind::Busy => C::StateBusy,
            Kind::Part => C::StatePart,
            Kind::Other => C::StateOther,
            Kind::NoLock => C::StateNoLock,
            Kind::Unread => C::StateUnread,
        };
        crate::error::AllyError::state(code, e.text)
    }
}

/// What a key of the object holds, in a few words, for `--state`.
pub fn summary(key: &str, v: &Value) -> String {
    match (key, v) {
        ("timeline", Value::String(s)) => format!("the timeline it is of: {}", s),
        ("window", v) => {
            let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let filter = text("filter");
            format!(
                "how the window was left: view {}, filter {}, {} column(s), the detail {}",
                v.get("view").and_then(|w| w.as_str()).unwrap_or("timeline"),
                if filter.is_empty() { "none".to_string() } else { format!("`{}`", filter) },
                v.get("columns").and_then(|c| c.as_array()).map_or(0, |c| c.len()),
                if v.get("detail_open").and_then(|d| d.as_bool()).unwrap_or(true) { "open" } else { "closed" }
            )
        }
        ("filters", Value::Array(a)) => {
            let names: Vec<&str> = a.iter().filter_map(|f| f.get("name").and_then(|n| n.as_str())).collect();
            format!("{} saved filter(s): {}", a.len(), names.join(", "))
        }
        ("agentc00pr", v) => format!("the agentc00pr case it was taken to: {}", v.get("case").and_then(|c| c.as_str()).unwrap_or("?")),
        ("hunt", v) => format!("the hunt's own table: {} record(s) measured ({} bytes packed)", v.get("count").and_then(|c| c.as_u64()).unwrap_or(0), v.get("table").and_then(|t| t.as_str()).map_or(0, |t| t.len())),
        (_, Value::Array(a)) => format!("{} item(s) (not {}'s: kept as found)", a.len(), TOOL),
        (_, Value::Object(o)) => format!("{} key(s) (not {}'s: kept as found)", o.len(), TOOL),
        (_, _) => format!("(not {}'s: kept as found)", TOOL),
    }
}

// ---------------------------------------------------------------- the same in every tool

/// The extension of agentc00pr's files.
pub const AGENT_EXT: &str = "agentc00pr";
pub use crate::casefile::{case_of, CASE_FILE, CASE_FORMAT, CASE_MARK};

/// What went wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The file is there and is not what it should be (not JSON, not an object): it is left
    /// as it is and nothing is written over it.
    Corrupt,
    /// The file could not be written (a folder without write permission, a full disk).
    Write,
    /// Another program held the file for longer than the wait.
    Busy,
    /// A part asked for is not kept.
    Part,
    /// The file under the name this timeline would use is the one of another timeline.
    Other,
    /// The folder gives no file locks (a warning).
    NoLock,
    /// A part of what is kept is not of the kind this version reads: it is not used, and
    /// is written back as found (a warning).
    Unread,
}

/// A failure, with its kind and what to say of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub kind: Kind,
    pub text: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", code(self.kind), self.text)
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

fn fail(kind: Kind, text: String) -> Error {
    Error { kind, text }
}

/// An error of the file routine, as this module says it.
fn said(e: casefile::Error) -> Error {
    match e {
        casefile::Error::Corrupt(p) => not_an_object(&p),
        casefile::Error::Write(p, e) => fail(Kind::Write, format!("{} cannot be written: {}. What is kept stays in memory until the window closes; check the folder's permissions and its free space", p.display(), e)),
        casefile::Error::Busy(p) => fail(Kind::Busy, format!("{} was held by another program for more than {} seconds: {}'s part was not written. It is written at the next change, or try again when the other program is done", p.display(), casefile::WAIT.as_secs(), TOOL)),
        casefile::Error::Read(p, e) => fail(Kind::Corrupt, format!("{} cannot be read: {}", p.display(), e)),
    }
}

/// Where what the tool keeps of a timeline is: a file, and in the file of a case the key of
/// the timeline there (its path from the case folder, with forward slashes).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Home {
    pub file: PathBuf,
    pub slot: Option<String>,
}

impl Home {
    /// A file of the tool's own, the whole of it.
    pub fn own(file: &Path) -> Home {
        Home { file: file.to_path_buf(), slot: None }
    }

    /// Whether it is the file of a case of agentc00pr.
    pub fn in_case(&self) -> bool {
        self.slot.is_some()
    }
}

impl std::fmt::Display for Home {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.slot {
            Some(slot) => write!(f, "{} (timeline \"{}\")", self.file.display(), slot),
            None => write!(f, "{}", self.file.display()),
        }
    }
}

/// The place in the file of its case, for a timeline inside one.
pub fn case_home(timeline: &Path) -> Option<Home> {
    case_of(timeline).map(|(dir, slot)| Home { file: dir.join(CASE_FILE), slot: Some(slot) })
}

/// The name of the timeline's file without `.csv`, or `timeline`.
fn name_of(timeline: &Path) -> String {
    timeline.file_stem().map(|s| s.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "timeline".to_string())
}

/// `NAME` without a `.<tool>` at its end, whatever its case.
fn base_of(name: &str) -> &str {
    let cut = name.len().saturating_sub(TOOL.len() + 1);
    match name.get(cut..) {
        Some(tail) if cut > 0 && tail.len() == TOOL.len() + 1 && tail.starts_with('.') && tail[1..].eq_ignore_ascii_case(TOOL) => &name[..cut],
        _ => name,
    }
}

/// The tool's own file of a timeline: `host.csv` -> `host.<tool>`, `WS01.<tool>.csv` ->
/// `WS01.<tool>`, next to it.
pub fn own_path(timeline: &Path) -> PathBuf {
    let name = name_of(timeline);
    timeline.with_file_name(format!("{}.{}", base_of(&name), TOOL))
}

/// The name with the extension twice: `WS01.<tool>.csv` -> `WS01.<tool>.<tool>`. The one
/// such a timeline keeps while `WS01.<tool>` is the file of `WS01.csv`, and at no other
/// time. None for a timeline whose name gives no such one.
pub fn doubled_path(timeline: &Path) -> Option<PathBuf> {
    let name = name_of(timeline);
    (base_of(&name).len() != name.len()).then(|| timeline.with_file_name(format!("{}.{}", name, TOOL)))
}

/// Whether a path is a file of agentc00pr's (by its extension).
pub fn is_agent_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(AGENT_EXT))
}

fn parse(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok()? {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

/// The text of a file, None when it is not there.
fn text_of(path: &Path) -> Result<Option<String>> {
    casefile::read_text(path).map_err(said)
}

fn not_an_object(path: &Path) -> Error {
    fail(Kind::Corrupt, format!("{} is there and cannot be read as what {} keeps (a JSON object): it is left as it is and nothing is written to it. Repair it or move it away", path.display(), TOOL))
}

/// The file name the object says it is of, lower case; None when it does not say.
fn timeline_named(object: &Map<String, Value>) -> Option<String> {
    let t = object.get("timeline")?.as_str()?;
    let name = t.rsplit(['/', '\\']).next().unwrap_or(t).trim();
    (!name.is_empty()).then(|| name.to_lowercase())
}

fn file_name_lower(timeline: &Path) -> String {
    timeline.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Whether an object is the one of this timeline: it names it, or names none.
pub fn is_of(object: &Map<String, Value>, timeline: &Path) -> bool {
    timeline_named(object).is_none_or(|n| n == file_name_lower(timeline))
}

/// The tool's object in a file of its own named by its path: the whole of a `.<tool>`.
/// None when the file is not there; [`Kind::Corrupt`] when it is there and does not read.
/// A file of agentc00pr's is not one of the tool's own: it is not opened, and None.
pub fn read_object(path: &Path) -> Result<Option<Map<String, Value>>> {
    if is_agent_file(path) {
        return Ok(None);
    }
    let Some(text) = text_of(path)? else { return Ok(None) };
    parse(&text).map(Some).ok_or_else(|| not_an_object(path))
}

/// The tool's object at a place, as the file has it: the whole of its own file, or
/// `timelines[slot].<tool>` of the file of a case. None when it is not there;
/// [`Kind::Corrupt`] when the file does not read, or its `timelines` is not an object.
pub fn read_at(home: &Home) -> Result<Option<Map<String, Value>>> {
    match &home.slot {
        None => read_object(&home.file),
        Some(slot) => match casefile::read(&home.file, Some(slot), TOOL).map_err(said)? {
            Some(m) => Ok(Some(m)),
            None => {
                // a file of a case whose `timelines` is not an object holds nothing that
                // reads, and is not one to write into
                let broken = text_of(&home.file)?.and_then(|t| parse(&t)).is_some_and(|w| w.get("timelines").is_some_and(|t| !t.is_object()));
                if broken { Err(not_an_object(&home.file)) } else { Ok(None) }
            }
        },
    }
}

/// Change the tool's object at a place and write it (`casefile::update`): under a lock on
/// the file itself, read again, `change` given the object as it is there (empty when new),
/// everything else in the file left as found, written beside the file and put in its place.
/// No writing of another window or another tool is lost. Nothing is written when the change
/// leaves the file as it is, and no file is made to hold nothing. A file that does not read
/// is never written over ([`Kind::Corrupt`]); one held by another program for five seconds
/// is [`Kind::Busy`].
pub fn update_at(home: &Home, change: &dyn Fn(&mut Map<String, Value>)) -> Result<()> {
    let path = home.file.as_path();
    if is_agent_file(path) && home.slot.is_none() {
        return Err(fail(Kind::Write, format!("{} is a file of agentc00pr's, which {} never writes whole: what it keeps goes to its own file, or under its key of the {} of a case", path.display(), TOOL, CASE_FILE)));
    }
    // the folder of the file, when it is not there yet (a timeline about to be written)
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty() && !d.is_dir()) {
        std::fs::create_dir_all(dir).map_err(|e| said(casefile::Error::Write(path.to_path_buf(), e)))?;
    }
    // the file has one writer in this program: when a keeper has it, the writing is its own
    // (the list of keepers is let go before the disk is touched: nobody waits on it)
    let keeper = keepers().lock().unwrap_or_else(|e| e.into_inner()).get(home).cloned();
    let done = match keeper {
        Some(keeper) => keeper.now(change),
        None => casefile::update(path, home.slot.as_deref(), TOOL, change),
    };
    if done.as_ref().is_ok_and(|o| *o == casefile::Outcome::WrittenUnlocked) {
        no_lock(path);
    }
    done.map(|_| ()).map_err(said)
}

// ---------------------------------------------------------------- one writer, for the window

type Keepers = std::sync::Mutex<std::collections::HashMap<Home, std::sync::Arc<casefile::Keeper>>>;

fn keepers() -> &'static Keepers {
    static KEEPERS: std::sync::OnceLock<Keepers> = std::sync::OnceLock::new();
    KEEPERS.get_or_init(Default::default)
}

/// The warnings of the file routine, each with the folder it is about.
fn notes() -> &'static std::sync::Mutex<Vec<(PathBuf, Error)>> {
    static NOTES: std::sync::Mutex<Vec<(PathBuf, Error)>> = std::sync::Mutex::new(Vec::new());
    &NOTES
}

/// Says once for each folder ([`Kind::NoLock`]) that it gives no file locks.
fn no_lock(file: &Path) {
    static SAID: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let folder = file.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if said.contains(&folder) {
        return;
    }
    said.push(folder.clone());
    let note = fail(Kind::NoLock, format!("{} gives no file locks (a network share does this): what {} keeps there is written and read back to check it, but two programs saving in the same instant could lose a change. Keep the case on a local disk to rule that out", folder.display(), TOOL));
    eprintln!("[!] {note}");
    notes().lock().unwrap_or_else(|e| e.into_inner()).push((folder, note));
}

/// Ask for a change of the tool's object at a place, to be written by the one thread that
/// owns that file in this program (`casefile::Keeper`): this returns at once, changes that
/// come close together go into one writing, and [`flush`] writes what waits. What goes
/// wrong is said by [`problems`]. For the window, which must not wait on the disk.
pub fn later(home: &Home, change: impl Fn(&mut Map<String, Value>) + Send + 'static) {
    let keeper = keepers().lock().unwrap_or_else(|e| e.into_inner()).get(home).cloned();
    let keeper = match keeper {
        Some(keeper) => keeper,
        None => {
            // (read outside the list, so that opening one does not hold the others)
            let new = std::sync::Arc::new(casefile::Keeper::open(&home.file, home.slot.as_deref(), TOOL));
            keepers().lock().unwrap_or_else(|e| e.into_inner()).entry(home.clone()).or_insert(new).clone()
        }
    };
    keeper.change(change);
}

/// The tool's object at a place as the keeper of [`later`] has it: last written or read,
/// with the changes asked for since, and whether all of them are in the file. None when
/// nothing was asked of that place. No disk.
pub fn snapshot(home: &Home) -> Option<(std::sync::Arc<Map<String, Value>>, bool)> {
    let keepers = keepers().lock().unwrap_or_else(|e| e.into_inner());
    keepers.get(home).map(|k| (k.snapshot(), k.settled()))
}

/// Write everything asked for with [`later`], now, and return when it is in its files.
pub fn flush() {
    let all: Vec<_> = keepers().lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
    for keeper in all {
        keeper.flush();
    }
}

/// [`flush`] of one place alone.
pub fn flush_at(home: &Home) {
    let keeper = keepers().lock().unwrap_or_else(|e| e.into_inner()).get(home).cloned();
    if let Some(keeper) = keeper {
        keeper.flush();
    }
}

/// What went wrong with the writings of [`later`], and the warnings of the file routine,
/// since this was last asked: of every place.
pub fn problems() -> Vec<Error> {
    let all: Vec<_> = keepers().lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(h, k)| (h.clone(), k.clone())).collect();
    let mut out = Vec::new();
    for (home, keeper) in all.iter() {
        if keeper.wrote_unlocked() {
            no_lock(&home.file);
        }
        out.extend(keeper.problems().into_iter().map(said));
    }
    let mut noted: Vec<Error> = std::mem::take(&mut *notes().lock().unwrap_or_else(|e| e.into_inner())).into_iter().map(|(_, e)| e).collect();
    noted.append(&mut out);
    noted
}

/// [`problems`] of one place alone: what went wrong with its writings, and the warning
/// about its folder. What a window asks, so that it says nothing of another window's file.
pub fn problems_at(home: &Home) -> Vec<Error> {
    let keeper = keepers().lock().unwrap_or_else(|e| e.into_inner()).get(home).cloned();
    let mut out = Vec::new();
    if let Some(keeper) = keeper {
        if keeper.wrote_unlocked() {
            no_lock(&home.file);
        }
        out.extend(keeper.problems().into_iter().map(said));
    }
    let folder = home.file.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut all = notes().lock().unwrap_or_else(|e| e.into_inner());
    let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *all).into_iter().partition(|(f, _)| *f == folder);
    *all = rest;
    let mut noted: Vec<Error> = mine.into_iter().map(|(_, e)| e).collect();
    noted.append(&mut out);
    noted
}

// ---------------------------------------------------------------- the tables of a case, in its cache

/// The file the tables of a timeline inside a case are kept in:
/// `<case>/cache/<tool>/<path of the timeline from the case folder>.json`. None outside a
/// case, where they are keys of the tool's own file.
pub fn cache_path(timeline: &Path) -> Option<PathBuf> {
    case_of(timeline).map(|(dir, slot)| casefile::cache_file(&dir, TOOL, &slot))
}

/// The tables kept in the cache of a case for a timeline. A cache that is not there, or
/// does not read, holds none: it is made again.
fn cached_tables(timeline: &Path) -> Map<String, Value> {
    let Some(path) = cache_path(timeline) else { return Map::new() };
    let Some(mut whole) = std::fs::read_to_string(&path).ok().and_then(|t| parse(&t)) else { return Map::new() };
    TABLE_KEYS.iter().filter_map(|k| whole.remove(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v))).collect()
}

/// Writes the tables of a timeline into the cache of its case, whole; with none to keep
/// the file is removed.
fn cache_tables(timeline: &Path, tables: &Map<String, Value>) -> Result<()> {
    let Some(path) = cache_path(timeline) else { return Ok(()) };
    if tables.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(fail(Kind::Write, format!("{} cannot be removed: {}", path.display(), e))),
            _ => Ok(()),
        };
    }
    let mut whole = Map::new();
    whole.insert("cache_format".to_string(), Value::from(1));
    whole.insert("tool".to_string(), Value::from(TOOL));
    whole.insert("timeline".to_string(), Value::from(case_of(timeline).map(|(_, slot)| slot).unwrap_or_default()));
    whole.extend(tables.clone());
    let text = serde_json::to_string(&Value::Object(whole)).map_err(|e| fail(Kind::Write, format!("{} cannot be written: {}", path.display(), e)))?;
    casefile::write_whole(&path, TOOL, &text).map_err(|e| fail(Kind::Write, format!("{} cannot be written: {}. The tables are not kept: they are worked out again when they are asked for", path.display(), e)))
}

/// Where what the tool keeps of a timeline goes, without writing anything: the file of its
/// case when it is inside one, the tool's own next to it otherwise (whether either exists
/// yet or not).
pub fn home_of(timeline: &Path) -> Home {
    if let Some(home) = case_home(timeline) {
        return home;
    }
    let own = own_path(timeline);
    match doubled_path(timeline) {
        // the right name is the file of another timeline: this one keeps the doubled name
        Some(doubled) if read_object(&own).ok().flatten().is_some_and(|m| !is_of(&m, timeline)) => Home::own(&doubled),
        _ => Home::own(&own),
    }
}

/// Moves the object of the timeline `X.<tool>.csv` out of `X.<tool>`, the name `X.csv`
/// has, into its doubled name: written there, read back, and only when it reads the same
/// removed from where it was. A failure leaves both as they were.
fn give_way(from: &Path, to: &Path) -> Result<()> {
    let Some(theirs) = read_object(from)? else { return Ok(()) };
    let to = Home::own(to);
    update_at(&to, &|m| *m = theirs.clone())?;
    if read_at(&to)?.as_ref() != Some(&theirs) {
        return Err(fail(Kind::Write, format!("{} was copied into {} and did not read back the same: both are left as they are", from.display(), to)));
    }
    std::fs::remove_file(from).map_err(|e| fail(Kind::Write, format!("{} is now in {} and could not be removed: {}", from.display(), to, e)))
}

/// Where the tool's part of this timeline is written (see [`home_of`]), with the one thing
/// a writing does that a reading does not: `X.<tool>` holds the part of `X.<tool>.csv` and
/// this timeline is `X.csv`, which has the name. That part moves to `X.<tool>.<tool>`
/// (written, read back, then removed from where it was) and `X.<tool>` is this timeline's.
///
/// [`Kind::Other`] when the name is taken by a timeline that has no other name to go to;
/// [`Kind::Corrupt`] when the file under the name does not read. Nothing else is looked at.
pub fn home_to_write(timeline: &Path) -> Result<Home> {
    if let Some(home) = case_home(timeline) {
        return Ok(home);
    }
    let own = own_path(timeline);
    match (doubled_path(timeline), read_object(&own)?) {
        // the right name is the file of another timeline: this one keeps the doubled name
        (Some(d), Some(m)) if !is_of(&m, timeline) => Ok(Home::own(&d)),
        (None, Some(m)) if !is_of(&m, timeline) => {
            // the timeline that has another name to go to (`X.<tool>.csv`) goes to it
            let theirs = timeline.with_file_name(format!("{}.{}.csv", name_of(timeline), TOOL));
            let room = doubled_path(&theirs).filter(|p| !p.exists());
            match room {
                Some(to) if timeline_named(&m).as_deref() == Some(file_name_lower(&theirs).as_str()) => {
                    give_way(&own, &to)?;
                    Ok(Home::own(&own))
                }
                _ => Err(fail(Kind::Other, format!("{} is the file of another timeline ({}): what {} keeps of {} is not written there. Rename one of the two timelines", own.display(), timeline_named(&m).unwrap_or_default(), TOOL, timeline.display()))),
            }
        }
        _ => Ok(Home::own(&own)),
    }
}

/// The whole of what the tool keeps of a timeline, read from its place ([`home_of`]) and
/// from no other file. Nothing is written. None when nothing is kept there, or when the
/// file under the timeline's name is the one of another timeline. Inside a case what is
/// remembered comes from the file of the case and the tables ([`TABLE_KEYS`]) from its
/// cache alone: a table found in the file of the case is not one this layout keeps there,
/// and is not used. [`Kind::Corrupt`] when the file is there and does not read.
pub fn read_all(timeline: &Path) -> Result<Option<Map<String, Value>>> {
    let home = home_of(timeline);
    if !home.in_case() {
        return Ok(read_at(&home)?.filter(|m| is_of(m, timeline)));
    }
    let tables = cached_tables(timeline);
    match read_at(&home)? {
        Some(mut m) => {
            for k in TABLE_KEYS {
                m.remove(*k);
            }
            m.extend(tables);
            Ok(Some(m))
        }
        None if !tables.is_empty() => Ok(Some(tables)),
        None => Ok(None),
    }
}

/// One key of what the tool keeps of a timeline.
pub fn get(timeline: &Path, key: &str) -> Option<Value> {
    read_all(timeline).ok().flatten()?.remove(key).filter(|v| !v.is_null())
}

/// Change what the tool keeps of a timeline, leaving the keys the change does not touch as
/// they are. It goes where [`home_to_write`] says; the own file is made when it is not there. The
/// object names its timeline.
pub fn change(timeline: &Path, with: &dyn Fn(&mut Map<String, Value>)) -> Result<Home> {
    let home = home_to_write(timeline)?;
    let name = timeline.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    if !home.in_case() {
        update_at(&home, &|m| {
            with(m);
            if !m.is_empty() && !m.contains_key("timeline") {
                m.insert("timeline".to_string(), Value::from(name.clone()));
            }
            if m.len() == 1 && m.contains_key("timeline") {
                m.clear();
            }
        })?;
        return Ok(home);
    }
    // inside a case the change sees one object, and its tables go to the cache of the case
    // while the rest goes to the file of the case (a table found in that file is not one
    // this layout keeps there: it is set aside, and put back as it was found)
    let before = cached_tables(timeline);
    let after = std::cell::RefCell::new(before.clone());
    update_at(&home, &|m| {
        let found: Vec<(String, Value)> = TABLE_KEYS.iter().filter_map(|k| m.remove(*k).map(|v| (k.to_string(), v))).collect();
        m.extend(before.clone());
        with(m);
        let mut tables = Map::new();
        for k in TABLE_KEYS {
            if let Some(v) = m.remove(*k).filter(|v| !v.is_null()) {
                tables.insert(k.to_string(), v);
            }
        }
        if !m.is_empty() && !m.contains_key("timeline") {
            m.insert("timeline".to_string(), Value::from(name.clone()));
        }
        // (a timeline of which only tables are kept has nothing in the file of the case)
        if m.len() == 1 && m.contains_key("timeline") {
            m.clear();
        }
        m.extend(found);
        *after.borrow_mut() = tables;
    })?;
    let after = after.into_inner();
    if after != before {
        cache_tables(timeline, &after)?;
    }
    Ok(home)
}

/// Write one key of what the tool keeps of a timeline.
pub fn set(timeline: &Path, key: &str, value: Value) -> Result<Home> {
    change(timeline, &|m| {
        m.insert(key.to_string(), value.clone());
    })
}

/// Take keys out of what the tool keeps of a timeline, when anything is kept. No file is
/// made to take a key out of it.
pub fn forget(timeline: &Path, keys: &[&str]) -> Result<()> {
    match read_all(timeline)? {
        Some(m) if keys.iter().any(|k| m.contains_key(*k)) => change(timeline, &|m| {
            for k in keys {
                m.remove(*k);
            }
        })
        .map(|_| ()),
        _ => Ok(()),
    }
}

/// A change the window asks for with [`later`], made ready to be run on the object of a
/// place: `with` changes the object, then the object names its timeline, and one that
/// would hold its name alone is left empty. Tables are not written this way.
pub fn change_for(timeline: &Path, with: impl Fn(&mut Map<String, Value>) + Send + 'static) -> impl Fn(&mut Map<String, Value>) + Send + 'static {
    let name = timeline.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    move |m: &mut Map<String, Value>| {
        with(m);
        if !m.is_empty() && !m.contains_key("timeline") {
            m.insert("timeline".to_string(), Value::from(name.clone()));
        }
        if m.len() == 1 && m.contains_key("timeline") {
            m.clear();
        }
    }
}

/// [`change_for`] that sets the keys given (a `Value::Null` takes the key out).
pub fn keys_change(timeline: &Path, keys: Vec<(String, Value)>) -> impl Fn(&mut Map<String, Value>) + Send + 'static {
    change_for(timeline, move |m: &mut Map<String, Value>| {
        for (k, v) in &keys {
            if v.is_null() {
                m.remove(k);
            } else {
                m.insert(k.clone(), v.clone());
            }
        }
    })
}

// ---------------------------------------------------------------- the command line

/// What `--state` says of a timeline: where the tool's part is kept and what it holds, one
/// line a key.
pub fn describe(timeline: &Path) -> Vec<String> {
    let home = home_of(timeline);
    let mut out = Vec::new();
    // which of the two places, and why
    match (case_of(timeline), &home.slot) {
        (Some((dir, _)), Some(slot)) => out.push(format!("Kept in: {} under timelines[\"{}\"].{} (the timeline is inside the agentc00pr case {}: that folder holds a {}; one file for the whole case, nothing next to the timeline)", home.file.display(), slot, TOOL, dir.display(), CASE_MARK)),
        _ => out.push(format!("Kept in: {} (the timeline is in no agentc00pr case: no folder above it holds a {}; {}'s own file, next to the timeline)", home.file.display(), CASE_MARK, TOOL)),
    }
    if let Some(cache) = cache_path(timeline) {
        out.push(format!("Tables: {} ({} can be worked out again, so inside a case it is kept in the cache of the case, not in {}; {})", cache.display(), TABLE_KEYS.join(", "), CASE_FILE, if cache.is_file() { "the file is there" } else { "none kept yet" }));
    }
    let object = match read_all(timeline) {
        Err(e) => {
            out.push(e.to_string());
            return out;
        }
        Ok(object) => object,
    };
    match object {
        None => match read_at(&home) {
            Ok(Some(m)) if !is_of(&m, timeline) => out.push(format!("[{}] that file is the one of another timeline ({}): nothing of {} is kept in it", code(Kind::Other), timeline_named(&m).unwrap_or_default(), timeline.display())),
            Err(e) => out.push(e.to_string()),
            _ => out.push("Nothing is kept yet: it is written when there is something to remember (the window left on another view, a filter, a saved filter, the hunt's table of a run)".to_string()),
        },
        Some(m) => {
            for (k, v) in &m {
                out.push(format!("  {:<14} {}", k, summary(k, v)));
            }
            // the parts this version does not read: left as they are, the rest in use
            let unread = super::remember::unread(&m);
            if !unread.is_empty() {
                out.push(fail(Kind::Unread, super::remember::unread_said(&unread, &home.file.display().to_string())).to_string());
            }
            let size = serde_json::to_string(&Value::Object(m.iter().filter(|(k, _)| !home.in_case() || !TABLE_KEYS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect())).map_or(0, |t| t.len());
            out.push(format!("Size: {} bytes in {}", size, home.file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()));
        }
    }
    out
}

/// Whether what `--state` says holds an error (a file that does not read, the file of
/// another timeline).
pub fn describes_an_error(lines: &[String]) -> bool {
    lines.iter().any(|l| l.contains(&format!("[{}]", code(Kind::Corrupt))) || l.contains(&format!("[{}]", code(Kind::Other))))
}

/// One part of what the tool keeps of a timeline: the value under `key`, or the whole
/// object for `all`. [`Kind::Part`] when nothing is kept or the key is not there.
pub fn part(timeline: &Path, key: &str) -> Result<Value> {
    let all = read_all(timeline)?;
    let Some(mut m) = all else {
        return Err(fail(Kind::Part, format!("nothing is kept of {} yet: there is no part `{}` to write", timeline.display(), key)));
    };
    if key == "all" {
        return Ok(Value::Object(m));
    }
    match m.remove(key) {
        Some(v) => Ok(v),
        None => Err(fail(Kind::Part, format!("`{}` is not a part kept of {}. The parts it has: {}, or `all`", key, timeline.display(), m.keys().cloned().collect::<Vec<_>>().join(", ")))),
    }
}

/// Adds one to a number kept for a timeline under `key`, in the object of `tool` (the whole
/// object, in the tool's own file), as one writing of its own. For the tests of the file
/// routine with several processes: the sum at the end says whether a writing was lost.
pub fn add_one(timeline: &Path, tool: &str, key: &str) -> Result<()> {
    let home = home_of(timeline);
    casefile::update(&home.file, home.slot.as_deref(), tool, &|m| {
        let n = m.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
        m.insert(key.to_string(), Value::from(n + 1));
    })
    .map(|_| ())
    .map_err(said)
}

/// Where the tables of a timeline are kept, for a message: the cache file of its case, or
/// the tool's own file.
pub fn tables_place(timeline: &Path) -> String {
    match cache_path(timeline) {
        Some(cache) => cache.display().to_string(),
        None => home_of(timeline).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("{}_state_{}_{}", TOOL, name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    fn on_disk(path: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// `WS01` with the tool's extension and what follows: `ext("WS01", ".csv")` is
    /// `WS01.<tool>.csv`.
    fn ext(stem: &str, tail: &str) -> String {
        format!("{}.{}{}", stem, TOOL, tail)
    }

    /// The first of the keys that are tables.
    const TABLE: &str = TABLE_KEYS[0];

    #[test]
    fn the_names_of_the_two_files() {
        let own = |t: &str| own_path(Path::new(t)).file_name().unwrap().to_string_lossy().to_string();
        let doubled = |t: &str| doubled_path(Path::new(t)).map(|p| p.file_name().unwrap().to_string_lossy().to_string());
        assert_eq!(own("/c/WS01.csv"), ext("WS01", ""));
        assert_eq!(own(&format!("/c/{}", ext("WS01", ".csv"))), ext("WS01", ""), "never the extension twice");
        assert_eq!(own(&format!("/c/WS01.{}.csv", TOOL.to_uppercase())), ext("WS01", ""));
        assert_eq!(own(&format!("/c/.{}.csv", TOOL)), format!(".{}.{}", TOOL, TOOL), "a name that is only the extension keeps it");
        assert_eq!(own("/c/web.2026.csv"), ext("web.2026", ""));
        assert_eq!(doubled("/c/WS01.csv"), None);
        assert_eq!(doubled(&format!("/c/{}", ext("WS01", ".csv"))), Some(format!("{}.{}", ext("WS01", ""), TOOL)));
        assert!(is_agent_file(Path::new("x.AgentC00pr")) && !is_agent_file(Path::new("x.other")));
    }

    #[test]
    fn one_file_is_made_by_the_first_thing_kept_and_a_key_leaves_the_others() {
        let d = folder("one");
        let t = d.join("WS01.csv");
        std::fs::write(&t, "").unwrap();
        assert_eq!(read_all(&t).unwrap(), None);
        assert_eq!(names(&d), ["WS01.csv"], "nothing is made by reading");
        forget(&t, &["window"]).unwrap();
        assert_eq!(names(&d), ["WS01.csv"], "nor by forgetting what is not there");
        let home = set(&t, "window", json!({"view": "hunt"})).unwrap().file;
        assert_eq!(home, d.join(ext("WS01", "")));
        set(&t, TABLE, json!({"count": 2})).unwrap();
        assert_eq!(on_disk(&home), json!({"timeline": "WS01.csv", "window": {"view": "hunt"}, TABLE: {"count": 2}}));
        // a key of someone else's, and one inside ours, stay through a change of ours
        std::fs::write(&home, r#"{"timeline": "WS01.csv", "window": {"view": "hunt", "theirs": [1]}, "later": {"a": 1}}"#).unwrap();
        set(&t, TABLE, json!({"count": 3})).unwrap();
        let v = on_disk(&home);
        assert_eq!(v["later"], json!({"a": 1}));
        assert_eq!(v["window"]["theirs"], json!([1]));
        assert_eq!(get(&t, TABLE), Some(json!({"count": 3})));
        forget(&t, &[TABLE, "nothing"]).unwrap();
        assert_eq!(get(&t, TABLE), None);
        assert_eq!(names(&d), [ext("WS01", ""), "WS01.csv".to_string()], "the CSV and one file");
        // everything taken out: the name of the timeline alone is not worth a file's content
        forget(&t, &["window", "later"]).unwrap();
        assert_eq!(read_all(&t).unwrap().map(|m| m.len()), Some(0));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A case of agentc00pr in a folder of its own: `case.json`, and the folder of one tool
    /// of one host under `processed`.
    fn case(name: &str) -> (PathBuf, PathBuf) {
        let d = folder(name);
        std::fs::write(d.join(CASE_MARK), r#"{"name": "example"}"#).unwrap();
        let tool = d.join("processed").join("WS01").join(TOOL);
        std::fs::create_dir_all(&tool).unwrap();
        (d, tool)
    }

    fn slot_of(name: &str) -> String {
        format!("processed/WS01/{}/{}", TOOL, name)
    }

    #[test]
    fn inside_a_case_there_is_one_file_for_the_case_and_nothing_next_to_the_timeline() {
        let (d, tool) = case("case");
        let t = tool.join("WS01.csv");
        std::fs::write(&t, "").unwrap();
        let mark = std::fs::read_to_string(d.join(CASE_MARK)).unwrap();
        // walking up from processed/<host>/<tool>/ finds the case
        assert_eq!(case_of(&t), Some((d.clone(), slot_of("WS01.csv"))));
        let home = home_of(&t);
        assert_eq!((home.file.clone(), home.slot.clone()), (d.join(CASE_FILE), Some(slot_of("WS01.csv"))));
        assert_eq!(read_all(&t).unwrap(), None);
        forget(&t, &[TABLE]).unwrap();
        assert!(!d.join(CASE_FILE).exists(), "reading and forgetting make no file");
        assert_eq!(set(&t, "window", json!({"view": "timeline"})).unwrap(), home);
        set(&t, TABLE, json!({"count": 1})).unwrap();
        assert_eq!(names(&tool), ["WS01.csv"], "next to the timeline: the CSV and nothing else");
        assert_eq!(names(&d), ["cache", CASE_FILE, CASE_MARK, "processed"]);
        // what is remembered in the file of the case; the table, which can be made again, in its cache
        assert_eq!(on_disk(&d.join(CASE_FILE)), json!({"agentc00pr_file": 2, "rev": 1, "timelines": {slot_of("WS01.csv"): {TOOL: {"timeline": "WS01.csv", "window": {"view": "timeline"}}}}}), "one writing: the table did not go through this file");
        let cache = d.join("cache").join(TOOL).join("processed").join("WS01").join(TOOL).join("WS01.csv.json");
        assert_eq!(cache_path(&t), Some(cache.clone()));
        assert_eq!(on_disk(&cache), json!({"cache_format": 1, "tool": TOOL, "timeline": slot_of("WS01.csv"), TABLE: {"count": 1}}));
        assert_eq!(get(&t, TABLE), Some(json!({"count": 1})), "read as a key like the others");
        assert_eq!(tables_place(&t), cache.display().to_string());
        // the cache deleted (agentc00pr may): the table is gone, what is remembered is not
        std::fs::remove_dir_all(d.join("cache")).unwrap();
        assert_eq!((get(&t, TABLE), get(&t, "window")), (None, Some(json!({"view": "timeline"}))));
        set(&t, TABLE, json!({"count": 1})).unwrap();
        // one that does not read is no table, not an error
        std::fs::write(&cache, "{\"hunt\": ").unwrap();
        assert_eq!(get(&t, TABLE), None);
        set(&t, TABLE, json!({"count": 1})).unwrap();
        assert_eq!(get(&t, TABLE), Some(json!({"count": 1})));
        // taken out: the file of the cache goes
        forget(&t, &[TABLE]).unwrap();
        assert!(!cache.exists());
        set(&t, TABLE, json!({"count": 1})).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(CASE_MARK)).unwrap(), mark, "case.json is agentc00pr's: never written");
        // the nearest case wins: a case inside the case has its own file
        let inner = tool.join("inner");
        std::fs::create_dir_all(inner.join("out")).unwrap();
        std::fs::write(inner.join(CASE_MARK), "{}").unwrap();
        let t2 = inner.join("out").join("SRV01.csv");
        assert_eq!(case_of(&t2), Some((inner.clone(), "out/SRV01.csv".to_string())));
        set(&t2, "window", json!({"view": "hunt"})).unwrap();
        assert!(inner.join(CASE_FILE).is_file());
        assert!(on_disk(&d.join(CASE_FILE))["timelines"].get(slot_of("inner/out/SRV01.csv")).is_none());
        // what says where: the place and why
        let said = describe(&t);
        assert!(said[0].contains(CASE_FILE) && said[0].contains(&slot_of("WS01.csv")) && said[0].contains("inside the agentc00pr case") && said[0].contains(CASE_MARK), "{:?}", said);
        assert!(said[1].starts_with("Tables: ") && said[1].contains("cache"), "{:?}", said);
        // forgetting everything of a timeline takes its entry out, and leaves the others
        set(&tool.join("other.csv"), "window", json!(1)).unwrap();
        forget(&t, &["window", TABLE, "timeline"]).unwrap();
        assert!(!cache.exists());
        let v = on_disk(&d.join(CASE_FILE));
        assert!(v["timelines"].get(slot_of("WS01.csv")).is_none(), "{v}");
        assert_eq!(v["timelines"][slot_of("other.csv")][TOOL]["window"], 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_timeline_outside_every_case_never_makes_the_file_of_a_case() {
        let d = folder("outside");
        let t = d.join("WS01.csv");
        // a case elsewhere: it does not make this timeline its own (the environment naming a
        // case is not looked at by this module at all)
        let (elsewhere, _) = case("outside_case");
        assert_eq!(case_of(&t), None);
        let home = set(&t, "window", json!({"view": "hunt"})).unwrap();
        assert_eq!(home, Home::own(&d.join(ext("WS01", ""))));
        assert_eq!(names(&d), [ext("WS01", "")]);
        assert_eq!(names(&elsewhere), [CASE_MARK, "processed"], "nothing written into the other case");
        let said = describe(&t);
        assert!(said[0].contains(&ext("WS01", "")) && said[0].contains("in no agentc00pr case"), "{:?}", said);
        // a folder named like the mark is not a case
        std::fs::create_dir_all(d.join("sub").join(CASE_MARK)).unwrap();
        assert_eq!(case_of(&d.join("sub").join("x.csv")), None);
        for dir in [d, elsewhere] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn in_the_file_of_a_case_the_other_tools_and_timelines_stay_as_found() {
        let (d, tool) = case("others");
        let (a, b) = (tool.join("WS01.csv"), d.join("processed").join("SRV01.csv"));
        let file = d.join(CASE_FILE);
        std::fs::write(&file, format!(r#"{{"agentc00pr_file": 2, "unknown": {{"deep": [1, {{"x": 2}}]}}, "timelines": {{"{}": {{"masstin": {{"views": [1]}}, "later": 7}}, "processed/WS01/masstin/logons.csv": {{"masstin": {{"a": 1}}}}}}}}"#, slot_of("WS01.csv"))).unwrap();
        let before = on_disk(&file);
        set(&a, "window", json!({"view": "hunt"})).unwrap();
        set(&b, TABLE, json!({"count": 3})).unwrap();
        set(&a, TABLE, json!({"count": 1})).unwrap();
        let v = on_disk(&file);
        assert_eq!(v["unknown"], before["unknown"]);
        assert_eq!(v["agentc00pr_file"], 2);
        assert_eq!(v["timelines"]["processed/WS01/masstin/logons.csv"], before["timelines"]["processed/WS01/masstin/logons.csv"]);
        let ours = &v["timelines"][slot_of("WS01.csv")];
        assert_eq!((&ours["masstin"], &ours["later"]), (&json!({"views": [1]}), &json!(7)), "another tool's object of the same timeline");
        assert_eq!(ours[TOOL], json!({"timeline": "WS01.csv", "window": {"view": "hunt"}}), "the table is not in the file of the case");
        assert!(v["timelines"].get("processed/SRV01.csv").is_none(), "a timeline of which only a table is kept has nothing in the file of the case: {v}");
        assert_eq!(get(&a, TABLE), Some(json!({"count": 1})));
        assert_eq!(get(&b, TABLE), Some(json!({"count": 3})));
        // two tools and two timelines at the same time, each through the same routine: every
        // writing of every one is there at the end
        let mut threads = Vec::new();
        for i in 0..4u64 {
            let (a, b, file) = (a.clone(), b.clone(), file.clone());
            threads.push(std::thread::spawn(move || {
                for n in 0..40u64 {
                    let t = if i % 2 == 0 { &a } else { &b };
                    set(t, &format!("k{}", i), json!(n)).unwrap();
                    change(t, &|m| {
                        let all = m.get("all").and_then(|v| v.as_u64()).unwrap_or(0);
                        m.insert("all".to_string(), json!(all + 1));
                    })
                    .unwrap();
                    let slot = if i % 2 == 0 { slot_of("WS01.csv") } else { "processed/WS01/masstin/logons.csv".to_string() };
                    crate::casefile::update(&file, Some(&slot), "masstin", &|m| {
                        let all = m.get("n").and_then(|v| v.as_u64()).unwrap_or(0);
                        m.insert("n".to_string(), json!(all + 1));
                    })
                    .unwrap();
                }
            }));
        }
        for th in threads {
            th.join().unwrap();
        }
        let v = on_disk(&file);
        for i in 0..4u64 {
            let slot = if i % 2 == 0 { slot_of("WS01.csv") } else { "processed/SRV01.csv".to_string() };
            assert_eq!(v["timelines"][&slot][TOOL][format!("k{}", i)], 39, "{v}");
            assert!(v["timelines"][&slot][TOOL].get(TABLE).is_none());
            assert_eq!(v["timelines"][&slot][TOOL]["all"], 80, "two writers of this timeline, forty additions each: {v}");
        }
        assert_eq!(v["timelines"][slot_of("WS01.csv")]["masstin"]["n"], 80, "{v}");
        assert_eq!(v["timelines"]["processed/WS01/masstin/logons.csv"]["masstin"]["n"], 80, "{v}");
        assert_eq!(v["timelines"][slot_of("WS01.csv")][TOOL]["window"], json!({"view": "hunt"}));
        assert_eq!(v["unknown"], before["unknown"]);
        assert_eq!(names(&d), ["cache", CASE_FILE, CASE_MARK, "processed"], "no temporary file is left");
        assert_eq!((get(&a, TABLE), get(&b, TABLE)), (Some(json!({"count": 1})), Some(json!({"count": 3}))), "the tables stayed through all of it");
        // an object of the tool's that is not an object is not written over, and neither is
        // a file whose `timelines` is not one
        for broken in [format!(r#"{{"timelines": {{"{}": {{"{}": [1, 2]}}}}}}"#, slot_of("WS01.csv"), TOOL), r#"{"timelines": 7}"#.to_string()] {
            std::fs::write(&file, &broken).unwrap();
            assert_eq!(set(&a, "window", json!(1)).unwrap_err().kind, Kind::Corrupt, "{broken}");
            assert_eq!(read_all(&a).unwrap_err().kind, Kind::Corrupt, "{broken}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), broken);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Every file a build of before kept things in, next to a timeline, with something in
    /// each: a per-timeline file of agentc00pr's, the side file of a table, and one that is
    /// not even JSON.
    fn files_of_before(dir: &Path, name: &str) -> Vec<(PathBuf, String)> {
        let files = [
            (format!("{name}.agentc00pr"), format!(r#"{{"agentc00pr_file": 1, "{}": {{"timeline": "{name}.csv", "window": {{"view": "folders"}}}}, "masstin": {{"views": [1]}}}}"#, TOOL)),
            (format!("{name}.{}.csv", TABLE), "rank,significant\n1,yes\n".to_string()),
            (format!("{name}.{}.json", TABLE), "not json".to_string()),
        ];
        files
            .into_iter()
            .map(|(n, text)| {
                std::fs::write(dir.join(&n), &text).unwrap();
                (dir.join(n), text)
            })
            .collect()
    }

    #[test]
    fn no_other_file_is_looked_at() {
        // outside a case: the doubled name while BASE.<tool> is free, a per-timeline file of
        // agentc00pr's, side files
        let d = folder("only_one");
        let t = d.join(ext("WS01", ".csv"));
        std::fs::write(&t, "x\n").unwrap();
        let mut others = files_of_before(&d, &ext("WS01", ""));
        let doubled = d.join(format!("{}.{}", ext("WS01", ""), TOOL));
        others.push((doubled.clone(), format!(r#"{{"timeline": "{}", "window": {{"view": "hunt"}}}}"#, ext("WS01", ".csv"))));
        std::fs::write(&doubled, &others.last().unwrap().1).unwrap();
        let listed = names(&d);
        assert_eq!(home_of(&t), Home::own(&d.join(ext("WS01", ""))));
        assert_eq!((read_all(&t).unwrap(), get(&t, "window")), (None, None));
        let said = describe(&t);
        assert!(said.len() == 2 && said[1].starts_with("Nothing is kept yet"), "{:?}", said);
        assert_eq!(part(&t, "window").unwrap_err().kind, Kind::Part);
        forget(&t, &["window"]).unwrap();
        assert_eq!(names(&d), listed, "reading made nothing and removed nothing");
        // a writing goes to BASE.<tool>, with nothing of theirs in it
        assert_eq!(set(&t, "filters", json!([{"name": "a"}])).unwrap(), Home::own(&d.join(ext("WS01", ""))));
        assert_eq!(on_disk(&d.join(ext("WS01", ""))), json!({"timeline": ext("WS01", ".csv"), "filters": [{"name": "a"}]}));
        let said = describe(&t).join("\n");
        assert!(!said.contains(&format!("{}.{}", ext("WS01", ""), TOOL)) && !said.contains(".agentc00pr") && !said.contains(&format!(".{}.", TABLE)) && !said.contains("before"), "{said}");
        for (p, text) in &others {
            assert_eq!(&std::fs::read_to_string(p).unwrap(), text, "{} is as it was", p.display());
        }
        assert_eq!(names(&d).len(), listed.len() + 1, "the one file, and no other made");
        // the tool never writes a file of agentc00pr's whole, and does not open one as its own
        let agent = d.join(ext("WS01", ".agentc00pr"));
        assert_eq!(read_object(&agent).unwrap(), None);
        let e = update_at(&Home::own(&agent), &|m| {
            m.insert("window".to_string(), Value::Null);
        })
        .unwrap_err();
        assert_eq!(e.kind, Kind::Write, "{e}");
        // one that is not JSON at all stops nothing: it is not opened
        let d2 = folder("only_one_words");
        std::fs::write(d2.join("WS01.agentc00pr"), "not json at all").unwrap();
        set(&d2.join("WS01.csv"), "x", json!(1)).unwrap();
        assert_eq!(names(&d2), ["WS01.agentc00pr".to_string(), ext("WS01", "")]);
        assert_eq!(std::fs::read_to_string(d2.join("WS01.agentc00pr")).unwrap(), "not json at all");

        // inside a case: the same, and a BASE.<tool> next to the timeline too
        let (c, tool) = case("only_one_case");
        let t = tool.join(ext("WS01", ".csv"));
        std::fs::write(&t, "x\n").unwrap();
        let mut others = files_of_before(&tool, &ext("WS01", ""));
        for (n, text) in [(ext("WS01", ""), format!(r#"{{"timeline": "{}", "window": {{"view": "hunt"}}, "{}": {{"count": 9, "table": "AAAA"}}}}"#, ext("WS01", ".csv"), TABLE)), (format!("{}.{}", ext("WS01", ""), TOOL), "not json".to_string())] {
            std::fs::write(tool.join(&n), &text).unwrap();
            others.push((tool.join(n), text));
        }
        let listed = names(&tool);
        assert_eq!(read_all(&t).unwrap(), None);
        let said = describe(&t);
        assert!(said.len() == 3 && said[0].contains(CASE_FILE) && said[1].starts_with("Tables: ") && said[2].starts_with("Nothing is kept yet"), "{:?}", said);
        assert!(!c.join(CASE_FILE).exists() && !c.join("cache").exists());
        assert!(home_to_write(&t).unwrap().in_case());
        assert_eq!(set(&t, "filters", json!([1])).unwrap().file, c.join(CASE_FILE));
        assert_eq!(on_disk(&c.join(CASE_FILE))["timelines"][slot_of(&ext("WS01", ".csv"))][TOOL], json!({"timeline": ext("WS01", ".csv"), "filters": [1]}));
        assert_eq!(get(&t, TABLE), None, "the table of the file next to the timeline is not taken");
        assert!(!c.join("cache").exists());
        for (p, text) in &others {
            assert_eq!(&std::fs::read_to_string(p).unwrap(), text, "{} is as it was", p.display());
        }
        assert_eq!(names(&tool), listed, "nothing made and nothing removed next to the timeline");
        for dir in [d, d2, c] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_table_in_the_file_of_a_case_is_not_used_and_stays_as_found() {
        // the tables of a timeline of a case are in the cache of the case: one under the
        // tool's object of case.agentc00pr is not of this layout
        let (c, tool) = case("stray_table");
        let t = tool.join("WS01.csv");
        let file = c.join(CASE_FILE);
        let stray = json!({"count": 9, "table": "AAAA"});
        std::fs::write(&file, json!({"agentc00pr_file": 2, "timelines": {slot_of("WS01.csv"): {TOOL: {"timeline": "WS01.csv", "window": {"view": "hunt"}, TABLE: stray}}}}).to_string()).unwrap();
        assert_eq!(get(&t, TABLE), None, "not read");
        assert_eq!(get(&t, "window"), Some(json!({"view": "hunt"})));
        assert_eq!(part(&t, TABLE).unwrap_err().kind, Kind::Part);
        // a writing of another key, of the table and a forgetting of it leave it as found,
        // and nothing of it goes to the cache
        set(&t, "filters", json!([1])).unwrap();
        assert!(!c.join("cache").exists());
        set(&t, TABLE, json!({"count": 1})).unwrap();
        assert_eq!(get(&t, TABLE), Some(json!({"count": 1})), "the one of the cache");
        assert_eq!(on_disk(&file)["timelines"][slot_of("WS01.csv")][TOOL], json!({"timeline": "WS01.csv", "window": {"view": "hunt"}, "filters": [1], TABLE: stray}));
        forget(&t, &[TABLE]).unwrap();
        assert_eq!(get(&t, TABLE), None);
        assert!(!cache_path(&t).unwrap().exists());
        assert_eq!(on_disk(&file)["timelines"][slot_of("WS01.csv")][TOOL][TABLE], stray);
        let _ = std::fs::remove_dir_all(&c);
    }

    #[test]
    fn two_timelines_that_ask_for_one_name_each_keep_their_own_file() {
        // WS01.csv first: WS01.<tool>.csv goes to the doubled name
        let d = folder("shared_a");
        let (plain, suffixed) = (d.join("WS01.csv"), d.join(ext("WS01", ".csv")));
        let doubled = format!("{}.{}", ext("WS01", ""), TOOL);
        set(&plain, "window", json!({"view": "timeline"})).unwrap();
        assert_eq!(get(&suffixed, "window"), None, "the file of WS01.csv is not read as the other's");
        assert_eq!(home_of(&suffixed).file, d.join(&doubled));
        set(&suffixed, "window", json!({"view": "hunt"})).unwrap();
        assert_eq!(names(&d), [ext("WS01", ""), doubled.clone()]);
        assert_eq!(get(&plain, "window"), Some(json!({"view": "timeline"})));
        assert_eq!(get(&suffixed, "window"), Some(json!({"view": "hunt"})));
        // WS01.<tool>.csv first: it has WS01.<tool> until WS01.csv wants it, then it moves
        let d2 = folder("shared_b");
        let (plain, suffixed) = (d2.join("WS01.csv"), d2.join(ext("WS01", ".csv")));
        assert_eq!(set(&suffixed, "window", json!({"view": "hunt"})).unwrap().file, d2.join(ext("WS01", "")));
        assert_eq!(get(&plain, "window"), None);
        assert_eq!(set(&plain, "window", json!({"view": "timeline"})).unwrap().file, d2.join(ext("WS01", "")));
        assert_eq!(names(&d2), [ext("WS01", ""), doubled.clone()]);
        assert_eq!(get(&plain, "window"), Some(json!({"view": "timeline"})));
        assert_eq!(get(&suffixed, "window"), Some(json!({"view": "hunt"})), "moved whole, nothing lost");
        assert_eq!(on_disk(&d2.join(&doubled))["timeline"], ext("WS01", ".csv"));
        // a file that names a timeline with no other name to go to is not written over
        let d3 = folder("shared_c");
        std::fs::write(d3.join(ext("example", "")), r#"{"window": 1, "timeline": "other.csv"}"#).unwrap();
        let e = set(&d3.join("example.csv"), "window", json!(1)).unwrap_err();
        assert!(e.kind == Kind::Other && e.text.contains("other.csv"), "{e}");
        assert_eq!(on_disk(&d3.join(ext("example", ""))), json!({"window": 1, "timeline": "other.csv"}));
        let said = describe(&d3.join("example.csv"));
        assert!(said.iter().any(|l| l.contains(code(Kind::Other))) && describes_an_error(&said), "{:?}", said);
        for dir in [d, d2, d3] {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn a_file_that_does_not_read_is_left_alone() {
        let d = folder("corrupt");
        let t = d.join("WS01.csv");
        for (name, broken) in [(ext("WS01", ""), "{\"window\": "), (ext("WS01", ""), "[1, 2]")] {
            let _ = std::fs::remove_file(d.join(ext("WS01", "")));
            let file = d.join(&name);
            std::fs::write(&file, broken).unwrap();
            let e = set(&t, "window", json!({"view": "hunt"})).unwrap_err();
            assert!(e.kind == Kind::Corrupt && e.text.contains(&name) && e.to_string().starts_with(&format!("[{}]", code(Kind::Corrupt))), "{e}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), broken, "not a byte changed");
            assert_eq!(read_all(&t).unwrap_err().kind, Kind::Corrupt);
            let said = describe(&t);
            assert!(said.iter().any(|l| l.contains(code(Kind::Corrupt))) && describes_an_error(&said), "{:?}", said);
            assert_eq!(part(&t, "window").unwrap_err().kind, Kind::Corrupt);
            assert!(!names(&d).iter().any(|n| n.contains("tmp")), "{:?}", names(&d));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_writers_one_after_the_other_keep_each_others_keys() {
        let d = folder("writers");
        let t = d.join("WS01.csv");
        // a run writes its table, the window its state, a run again, another tool a key
        set(&t, TABLE, json!({"count": 1})).unwrap();
        set(&t, "window", json!({"view": "hunt"})).unwrap();
        set(&t, TABLE, json!({"count": 2})).unwrap();
        let home = home_of(&t).file;
        let mut v = on_disk(&home);
        v["somebody"] = json!("else");
        std::fs::write(&home, v.to_string()).unwrap();
        set(&t, "window", json!({"view": "timeline"})).unwrap();
        assert_eq!(on_disk(&home), json!({"timeline": "WS01.csv", TABLE: {"count": 2}, "window": {"view": "timeline"}, "somebody": "else"}));
        // many at once, each its own key: none is lost
        let threads: Vec<_> = (0..8)
            .map(|i| {
                let t = t.clone();
                std::thread::spawn(move || {
                    for n in 0..5 {
                        while let Err(e) = set(&t, &format!("k{}", i), json!(n)) {
                            assert_eq!(e.kind, Kind::Busy, "{e}");
                        }
                    }
                })
            })
            .collect();
        for th in threads {
            th.join().unwrap();
        }
        let v = on_disk(&home);
        for i in 0..8 {
            assert_eq!(v[format!("k{}", i)], 4, "{v}");
        }
        assert_eq!(v["somebody"], "else");
        assert_eq!(names(&d), [ext("WS01", "")], "no temporary file is left");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_is_written_when_nothing_changes() {
        let d = folder("same");
        let t = d.join("WS01.csv");
        let home = set(&t, "window", json!({"view": "hunt"})).unwrap().file;
        let before = std::fs::metadata(&home).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        set(&t, "window", json!({"view": "hunt"})).unwrap();
        assert_eq!(std::fs::metadata(&home).unwrap().modified().unwrap(), before);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_written_says_so_and_leaves_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let d = folder("readonly");
        let t = d.join("WS01.csv");
        std::fs::write(&t, "").unwrap();
        set(&t, "window", json!({"view": "hunt"})).unwrap();
        let before = std::fs::read_to_string(d.join(ext("WS01", ""))).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        let e = set(&t, "window", json!({"view": "timeline"}));
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        // (root writes anywhere: the test says nothing then)
        if let Err(e) = e {
            assert_eq!(e.kind, Kind::Write, "{e}");
            assert_eq!(std::fs::read_to_string(d.join(ext("WS01", ""))).unwrap(), before);
            assert_eq!(names(&d), [ext("WS01", ""), "WS01.csv".to_string()]);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_of_the_file_that_is_not_there_yet_is_made() {
        let d = folder("parent");
        let t = d.join("out").join("deep").join("WS01.csv");
        set(&t, "window", json!({"view": "hunt"})).unwrap();
        assert_eq!(names(&d.join("out").join("deep")), [ext("WS01", "")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_window_s_changes_go_through_one_writer_and_are_in_the_file_after_a_flush() {
        let d = folder("later");
        let t = d.join("WS01.csv");
        let home = home_of(&t);
        assert_eq!(snapshot(&home), None);
        for n in 0..50u64 {
            later(&home, keys_change(&t, vec![("window".to_string(), json!({"row": n}))]));
        }
        let (snap, _) = snapshot(&home).unwrap();
        assert_eq!(snap.get("window"), Some(&json!({"row": 49})), "in the snapshot at once");
        flush();
        assert_eq!(on_disk(&home.file), json!({"timeline": "WS01.csv", "window": {"row": 49}}));
        assert!(snapshot(&home).unwrap().1, "settled");
        // a key set to null is taken out; the name alone is not kept
        later(&home, keys_change(&t, vec![("window".to_string(), Value::Null)]));
        flush();
        assert_eq!(on_disk(&home.file), json!({}));
        // a change made at once goes through the same writer
        set(&t, "filters", json!([{"name": "a"}])).unwrap();
        assert_eq!(snapshot(&home).unwrap().0.get("filters"), Some(&json!([{"name": "a"}])));
        assert!(problems_at(&home).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn where_it_is_kept_and_what_it_holds() {
        let d = folder("describe");
        let t = d.join("WS01.csv");
        std::fs::write(&t, "").unwrap();
        let said = describe(&t);
        assert!(said[0].contains(&format!("{} (the timeline is in no agentc00pr case", ext("WS01", ""))) && said[1].contains("Nothing is kept yet"), "{:?}", said);
        assert!(!describes_an_error(&said));
        set(&t, "window", json!({"view": "hunt", "filter": "temp .exe", "columns": ["time_created", "file_name"], "detail_open": false})).unwrap();
        set(&t, "filters", json!([{"name": "births in temp"}, {"name": "big"}])).unwrap();
        set(&t, "theirs", json!([1, 2, 3])).unwrap();
        let said = describe(&t).join("\n");
        assert!(said.contains("view hunt, filter `temp .exe`, 2 column(s), the detail closed"), "{said}");
        assert!(said.contains("2 saved filter(s): births in temp, big") && said.contains(&format!("3 item(s) (not {}'s: kept as found)", TOOL)), "{said}");
        assert!(said.contains("the timeline it is of: WS01.csv") && said.contains("Size: "), "{said}");
        assert_eq!(part(&t, "theirs").unwrap(), json!([1, 2, 3]));
        assert_eq!(part(&t, "all").unwrap()["window"]["view"], "hunt");
        let e = part(&t, "views").unwrap_err();
        assert!(e.kind == Kind::Part && e.text.contains("filters"), "{e}");
        assert_eq!(part(&d.join("none.csv"), "window").unwrap_err().kind, Kind::Part);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_folder_that_gives_no_locks_is_said_once_with_its_code() {
        let d = folder("nolock_said");
        no_lock(&d.join(CASE_FILE));
        no_lock(&d.join(CASE_FILE));
        no_lock(&d.join("WS01.x"));
        let said: Vec<Error> = problems_at(&Home::own(&d.join("WS01.x")));
        assert_eq!(said.len(), 1, "{:?}", said);
        assert!(said[0].kind == Kind::NoLock && said[0].to_string().starts_with(&format!("[{}]", code(Kind::NoLock))) && said[0].text.contains("gives no file locks") && said[0].text.contains("could lose a change"), "{}", said[0]);
        assert!(problems_at(&Home::own(&d.join("WS01.x"))).is_empty(), "and not again");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn additions_one_at_a_time_are_all_there() {
        let d = folder("add");
        let t = d.join("WS01.csv");
        for _ in 0..7 {
            add_one(&t, TOOL, "n").unwrap();
        }
        assert_eq!(on_disk(&home_of(&t).file)["n"], 7);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn every_kind_of_failure_has_its_code_and_says_what_to_do() {
        use crate::error::ErrorCode as C;
        let want = [
            (Kind::Corrupt, C::StateCorrupt, "ERR_STATE_CORRUPT_17001"),
            (Kind::Write, C::StateWrite, "ERR_STATE_WRITE_17002"),
            (Kind::Busy, C::StateBusy, "ERR_STATE_BUSY_17004"),
            (Kind::Part, C::StatePart, "ERR_STATE_PART_17005"),
            (Kind::Other, C::StateOther, "ERR_STATE_OTHER_17007"),
            (Kind::NoLock, C::StateNoLock, "ERR_STATE_NO_LOCK_17009"),
            (Kind::Unread, C::StateUnread, "ERR_STATE_UNREAD_17014"),
        ];
        for (kind, enum_code, id) in want {
            assert_eq!(code(kind), id);
            let e: crate::error::AllyError = fail(kind, "what happened".to_string()).into();
            assert_eq!(e.code(), enum_code);
            assert!(e.to_string().contains("what happened"), "{e}");
        }
        // a file held by another program for longer than the wait: said with the seconds
        // waited and what happens to the change
        let e = said(casefile::Error::Busy(PathBuf::from("case.agentc00pr")));
        assert_eq!(e.kind, Kind::Busy);
        assert!(e.to_string().starts_with("[ERR_STATE_BUSY_17004] case.agentc00pr was held by another program for more than 5 seconds"), "{e}");
        assert!(e.text.contains("written at the next change"), "{e}");
        let e = said(casefile::Error::Write(PathBuf::from("WS01.x"), std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
        assert!(e.kind == Kind::Write && e.text.contains("WS01.x cannot be written") && e.text.contains("permissions"), "{e}");
        let e = said(casefile::Error::Corrupt(PathBuf::from("WS01.x")));
        assert!(e.kind == Kind::Corrupt && e.text.contains("never written over") || e.text.contains("left as it is"), "{e}");
    }
}
