//! What the window remembers of a timeline, as the keys of the one object
//! `sheet::statefile` keeps: how the window was left (`window`), the filters saved under a
//! name (`filters`) and the case of agentc00pr the timeline was taken to (`agentc00pr`).
//!
//! Everything here is text and numbers: the window turns its own types into them, so this
//! file is the same in every tool but for its first section ([`VIEWS`], [`is_column`],
//! [`QUICK`]). It uses the standard library and `serde_json`. A key it does not know, at
//! any depth, is left as found.
//!
//! It is read part by part. A part that is there and is not of the kind this version reads
//! (`"span": "decade"`, `"newest_first": "yes"`, a view a later version added) is not used:
//! the window takes the usual value for it. That part alone is set aside: it is named by
//! [`unread`] (`window.span`), stays in the file, and every writing puts it back exactly as
//! it was found, so a file a later version wrote loses nothing by being opened with this
//! one. Everything else is read and written as always.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- what changes from tool to tool

/// The names a view is remembered under. Another name is a view of another version: the
/// window opens on its first view and the name stays in the file.
pub const VIEWS: &[&str] = &["timeline", "hunt", "folders"];

/// Whether a name is a column of the table.
pub fn is_column(name: &str) -> bool {
    super::table::Col::parse(name).is_some()
}

/// What the value of a fast filter is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// A list of texts.
    Texts,
    /// A whole number from 0 to this one.
    Bits(u64),
    /// `true` or `false`.
    Flag,
    /// One of these words.
    Word(&'static [&'static str]),
}

/// The fast filters of the window, each with what its value is. A key of `quick` that is
/// not among them is somebody else's and stays.
pub const QUICK: &[(&str, Shape)] = &[
    ("hosts", Shape::Texts),
    ("macb", Shape::Bits(15)),
    ("actions", Shape::Texts),
    ("sources", Shape::Texts),
    ("deleted", Shape::Flag),
    ("hunt", Shape::Word(&["flagged", "significant", "candidate"])),
    ("verdict", Shape::Word(&["marked", "none", "confirmed", "suspicious", "benign"])),
];

// ---------------------------------------------------------------- the same in every tool

/// The key of how the window was left.
pub const WINDOW: &str = "window";
/// The key of the filters saved under a name.
pub const FILTERS: &str = "filters";
/// The key of the case of agentc00pr the timeline was taken to.
pub const AGENT: &str = "agentc00pr";

/// The longest name a saved filter takes, in characters.
pub const NAME_MOST: usize = 80;
/// The most filters saved for one timeline.
pub const FILTERS_MOST: usize = 200;

/// What the strip of rows over time spans.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Span {
    /// Where nearly all the rows lie.
    #[default]
    Usual,
    /// From the first row to the last.
    Whole,
    /// A part zoomed into, from one second to another.
    Custom(i64, i64),
}

/// The row picked, said in a way that finds it again in the file as it is later: the name
/// of its file, the number of its record there and the key of its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowKey {
    pub file: String,
    pub record: u64,
    pub key: u64,
}

/// How the window was left. The default is a window nobody touched: it is not written.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// The view open, by its name; empty for the first one.
    pub view: String,
    /// The filter typed.
    pub filter: String,
    /// The fast filters, as the window writes them; `Null` with none on.
    pub quick: Value,
    /// The range of time, as typed.
    pub from: String,
    pub to: String,
    pub span: Span,
    /// The order of the rows: newest first when true.
    pub newest_first: bool,
    /// The columns shown, by name, in the order shown; `None` for the usual ones.
    pub columns: Option<Vec<String>>,
    /// The width given by hand to a column, by its name, in points.
    pub widths: BTreeMap<String, f32>,
    /// Columns with nothing in any row are left out.
    pub hide_empty: bool,
    /// Columns give way so that the table fits the window without moving sideways.
    pub fit: bool,
    pub detail_open: bool,
    /// The width given by hand to the detail panel, in points.
    pub detail_width: Option<f32>,
    /// How deep the folders view goes; `None` for the usual depth.
    pub folders_depth: Option<u64>,
    pub row: Option<RowKey>,
}

impl Default for Window {
    fn default() -> Self {
        Window { view: String::new(), filter: String::new(), quick: Value::Null, from: String::new(), to: String::new(), span: Span::Usual, newest_first: false, columns: None, widths: BTreeMap::new(), hide_empty: true, fit: true, detail_open: true, detail_width: None, folders_depth: None, row: None }
    }
}

/// The keys of `window` this version writes; any other is somebody else's and stays.
const WINDOW_KEYS: [&str; 15] = ["view", "filter", "quick", "from", "to", "span", "newest_first", "columns", "widths", "hide_empty", "fit", "detail_open", "detail_width", "folders_depth", "row"];

fn fits(shape: Shape, v: &Value) -> bool {
    match shape {
        Shape::Texts => v.as_array().is_some_and(|a| a.iter().all(|x| x.is_string())),
        Shape::Bits(most) => v.as_u64().is_some_and(|n| n <= most),
        Shape::Flag => v.is_boolean(),
        Shape::Word(of) => v.as_str().is_some_and(|w| of.contains(&w)),
    }
}

/// A width in points this version takes.
fn width_reads(v: &Value) -> bool {
    v.as_f64().is_some_and(|x| x.is_finite() && (1.0..=10_000.0).contains(&x))
}

/// Whether the value under a key of `window` is of the kind this version reads. `null` is
/// a key that is not set.
fn key_reads(k: &str, v: &Value) -> bool {
    if v.is_null() {
        return true;
    }
    match k {
        "view" => v.as_str().is_some_and(|s| s.is_empty() || VIEWS.contains(&s)),
        "filter" | "from" | "to" => v.is_string(),
        "quick" | "widths" => v.is_object(),
        "span" => match v {
            Value::String(s) => s == "whole",
            Value::Array(a) => a.len() == 2 && matches!((a[0].as_i64(), a[1].as_i64()), (Some(from), Some(to)) if from < to),
            _ => false,
        },
        "newest_first" | "hide_empty" | "fit" | "detail_open" => v.is_boolean(),
        "columns" => v.as_array().is_some_and(|a| a.iter().all(|x| x.as_str().is_some_and(is_column))),
        "detail_width" => width_reads(v),
        "folders_depth" => v.is_u64(),
        "row" => v.get("file").is_some_and(|f| f.is_string()) && v.get("record").is_some_and(|r| r.is_u64()) && v.get("key").is_some_and(|r| r.is_u64()),
        _ => true,
    }
}

/// What of a `window` object this version does not read: whole keys, and inside `widths`
/// and `quick` (objects that read) the entries that do not.
#[derive(Default)]
struct Aside {
    keys: Vec<String>,
    widths: Vec<String>,
    quick: Vec<String>,
}

impl Aside {
    fn of(o: &Map<String, Value>) -> Aside {
        let mut a = Aside::default();
        for k in WINDOW_KEYS {
            let Some(v) = o.get(k) else { continue };
            if !key_reads(k, v) {
                a.keys.push(k.to_string());
                continue;
            }
            match (k, v.as_object()) {
                // (the width of a column this version does not have is somebody else's key)
                ("widths", Some(m)) => a.widths = m.iter().filter(|(c, w)| !w.is_null() && is_column(c) && !width_reads(w)).map(|(c, _)| c.clone()).collect(),
                ("quick", Some(m)) => a.quick = m.iter().filter(|(q, x)| !x.is_null() && QUICK.iter().any(|(name, shape)| name == q && !fits(*shape, x))).map(|(q, _)| q.clone()).collect(),
                _ => {}
            }
        }
        a
    }

    fn key(&self, k: &str) -> bool {
        self.keys.iter().any(|a| a == k)
    }
}

/// The entries of `quick` that are not this version's to write: the keys it does not know
/// and the ones whose value it does not read.
fn quick_kept(found: Option<&Value>, aside: &Aside) -> Map<String, Value> {
    found.and_then(|q| q.as_object()).map(|q| q.iter().filter(|(k, x)| !x.is_null() && (!QUICK.iter().any(|(name, _)| name == k) || aside.quick.contains(k))).map(|(k, x)| (k.clone(), x.clone())).collect()).unwrap_or_default()
}

impl Window {
    /// From the value under `window`. What is missing is as in a window nobody touched,
    /// and so is a part that is not of the kind this version reads (see [`unread`]): an
    /// object written by hand, or by a later version, never stops the window.
    pub fn read(v: Option<&Value>) -> Window {
        let mut w = Window::default();
        let Some(o) = v.and_then(|v| v.as_object()) else { return w };
        let aside = Aside::of(o);
        let o: Map<String, Value> = o.iter().filter(|(k, _)| !aside.key(k)).map(|(k, x)| (k.clone(), x.clone())).collect();
        let text = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        w.view = text("view");
        w.filter = text("filter");
        // (the fast filters this version has, each with a value it reads)
        w.quick = o.get("quick").and_then(|q| q.as_object()).map(|q| q.iter().filter(|(k, x)| !x.is_null() && QUICK.iter().any(|(name, _)| name == k) && !aside.quick.contains(k)).map(|(k, x)| (k.clone(), x.clone())).collect::<Map<String, Value>>()).filter(|q| !q.is_empty()).map_or(Value::Null, Value::Object);
        w.from = text("from");
        w.to = text("to");
        w.span = match o.get("span") {
            Some(Value::String(s)) if s == "whole" => Span::Whole,
            Some(Value::Array(a)) => match (a.first().and_then(|x| x.as_i64()), a.get(1).and_then(|x| x.as_i64())) {
                (Some(from), Some(to)) if a.len() == 2 && from < to => Span::Custom(from, to),
                _ => Span::Usual,
            },
            _ => Span::Usual,
        };
        w.newest_first = o.get("newest_first").and_then(|x| x.as_bool()).unwrap_or(false);
        w.columns = o.get("columns").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect::<Vec<_>>()).filter(|c| !c.is_empty());
        if let Some(m) = o.get("widths").and_then(|x| x.as_object()) {
            w.widths = m.iter().filter(|(k, v)| is_column(k) && width_reads(v)).filter_map(|(k, v)| v.as_f64().map(|x| (k.clone(), x as f32))).collect();
        }
        w.hide_empty = o.get("hide_empty").and_then(|x| x.as_bool()).unwrap_or(true);
        w.fit = o.get("fit").and_then(|x| x.as_bool()).unwrap_or(true);
        w.detail_open = o.get("detail_open").and_then(|x| x.as_bool()).unwrap_or(true);
        w.detail_width = o.get("detail_width").and_then(|x| x.as_f64()).filter(|x| x.is_finite() && *x >= 1.0 && *x <= 10_000.0).map(|x| x as f32);
        w.folders_depth = o.get("folders_depth").and_then(|x| x.as_u64());
        w.row = o.get("row").and_then(|r| Some(RowKey { file: r.get("file")?.as_str()?.to_string(), record: r.get("record")?.as_u64()?, key: r.get("key")?.as_u64()? }));
        w
    }

    /// As the value to put under `window`, over the one there before: the keys of this
    /// version are written (the ones at their usual value are taken out), the rest stay.
    /// A part found there that this version does not read stays exactly as it was found,
    /// whatever the window holds for it. `Null`, which takes the key out, when nothing is
    /// left to keep.
    pub fn write(&self, before: Option<&Value>) -> Value {
        // a `window` that is not an object is not this version's to write
        if let Some(found) = before.filter(|b| !b.is_null() && !b.is_object()) {
            return found.clone();
        }
        let mut o: Map<String, Value> = before.and_then(|b| b.as_object()).cloned().unwrap_or_default();
        let aside = Aside::of(&o);
        // the entries of the two objects that stay: somebody else's, and the unread ones
        let mut widths: Map<String, Value> = if aside.key("widths") { Map::new() } else { o.get("widths").and_then(|m| m.as_object()).map(|m| m.iter().filter(|(c, w)| !w.is_null() && (!is_column(c) || aside.widths.contains(c))).map(|(c, w)| (c.clone(), w.clone())).collect()).unwrap_or_default() };
        let mut quick = if aside.key("quick") { Map::new() } else { quick_kept(o.get("quick"), &aside) };
        for k in WINDOW_KEYS {
            if !aside.key(k) {
                o.remove(k);
            }
        }
        let usual = Window::default();
        let mut put = |k: &str, v: Value| {
            if !aside.key(k) {
                o.insert(k.to_string(), v);
            }
        };
        if !self.view.is_empty() {
            put("view", json!(self.view));
        }
        if !self.filter.trim().is_empty() {
            put("filter", json!(self.filter));
        }
        for (k, x) in self.quick.as_object().into_iter().flatten().filter(|(k, _)| !aside.quick.contains(k)) {
            quick.insert(k.clone(), x.clone());
        }
        if !quick.is_empty() {
            put("quick", Value::Object(quick));
        }
        if !self.from.trim().is_empty() {
            put("from", json!(self.from));
        }
        if !self.to.trim().is_empty() {
            put("to", json!(self.to));
        }
        match self.span {
            Span::Usual => {}
            Span::Whole => put("span", json!("whole")),
            Span::Custom(a, b) => put("span", json!([a, b])),
        }
        if self.newest_first {
            put("newest_first", json!(true));
        }
        if let Some(c) = &self.columns {
            put("columns", json!(c));
        }
        // (whole points: a width does not change the file with every pixel of a drag's rounding)
        for (k, v) in self.widths.iter().filter(|(k, _)| !aside.widths.contains(k)) {
            widths.insert(k.clone(), json!(v.round() as i64));
        }
        if !widths.is_empty() {
            put("widths", Value::Object(widths));
        }
        if self.hide_empty != usual.hide_empty {
            put("hide_empty", json!(self.hide_empty));
        }
        if self.fit != usual.fit {
            put("fit", json!(self.fit));
        }
        if self.detail_open != usual.detail_open {
            put("detail_open", json!(self.detail_open));
        }
        if let Some(w) = self.detail_width {
            put("detail_width", json!(w.round() as i64));
        }
        if let Some(d) = self.folders_depth {
            put("folders_depth", json!(d));
        }
        if let Some(r) = &self.row {
            put("row", json!({"file": r.file, "record": r.record, "key": r.key}));
        }
        if o.is_empty() { Value::Null } else { Value::Object(o) }
    }
}

/// A filter saved under a name: the filter as it is typed (the fast filters written out in
/// the same language), and the range of time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Saved {
    pub name: String,
    pub filter: String,
    pub from: String,
    pub to: String,
}

impl Saved {
    /// Whether it asks for nothing: no filter and no range.
    pub fn is_empty(&self) -> bool {
        self.filter.trim().is_empty() && self.from.trim().is_empty() && self.to.trim().is_empty()
    }

    /// In a few words, for a list: `temp .exe  ·  2026-11-03 to 2026-11-04`.
    pub fn said(&self) -> String {
        let mut parts = Vec::new();
        if !self.filter.trim().is_empty() {
            parts.push(self.filter.trim().to_string());
        }
        if !self.from.trim().is_empty() || !self.to.trim().is_empty() {
            parts.push(format!("{} to {}", if self.from.trim().is_empty() { "the start" } else { self.from.trim() }, if self.to.trim().is_empty() { "the end" } else { self.to.trim() }));
        }
        parts.join("  \u{b7}  ")
    }
}

/// What stops a change of the saved filters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The name is empty, too long, has a line break, or is taken (on a rename).
    Name(String),
    /// No filter is saved under the name.
    NotFound(String),
    /// There is no filter to save.
    Empty(String),
    /// What is kept under `filters`, or the entry of that name, is not of the kind this
    /// version reads: it is left as found and not written over.
    Unread(String),
}

impl Problem {
    pub fn text(&self) -> &str {
        match self {
            Problem::Name(t) | Problem::NotFound(t) | Problem::Empty(t) | Problem::Unread(t) => t,
        }
    }
}

/// The name of a saved filter as it is kept: without the blanks around it. Refused when
/// empty, longer than [`NAME_MOST`] characters, or with a line break or another control
/// character in it.
pub fn check_name(name: &str) -> Result<String, Problem> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Problem::Name("the name of a saved filter is empty: give it a few words, as in `births in temp`".to_string()));
    }
    if name.chars().count() > NAME_MOST {
        return Err(Problem::Name(format!("the name of a saved filter is {} characters long; the most is {}", name.chars().count(), NAME_MOST)));
    }
    if name.chars().any(|c| c.is_control()) {
        return Err(Problem::Name("the name of a saved filter has a line break or another control character in it: a name is one line of text".to_string()));
    }
    Ok(name.to_string())
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn name_in(v: &Value) -> &str {
    v.get("name").and_then(|n| n.as_str()).unwrap_or("")
}

/// Whether an entry of `filters` is one this version reads: an object with a name, whose
/// filter and range, where given, are text.
fn entry_reads(e: &Value) -> bool {
    e.is_object() && !name_in(e).trim().is_empty() && ["filter", "from", "to"].iter().all(|k| e.get(*k).is_none_or(|x| x.is_null() || x.is_string()))
}

/// The filters saved, from the value under `filters`, in the order they were saved. An
/// entry this version does not read (no name, a filter that is not text) is not listed,
/// and stays.
pub fn list(v: Option<&Value>) -> Vec<Saved> {
    let text = |e: &Value, k: &str| e.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter(|e| entry_reads(e)).map(|e| Saved { name: name_in(e).trim().to_string(), filter: text(e, "filter"), from: text(e, "from"), to: text(e, "to") }).collect()).unwrap_or_default()
}

/// Refuses a change of the saved filters when what is kept under `filters` is not a list:
/// it is somebody else's, or a later version's, and is not written over.
fn a_list(v: &Value) -> Result<(), Problem> {
    if v.is_null() || v.is_array() {
        return Ok(());
    }
    Err(Problem::Unread("what is kept under `filters` for this timeline is not a list of saved filters, so this allymacb does not read it: it is left as it is, and no filter can be saved, renamed or deleted until that part is repaired or taken out of the file".to_string()))
}

fn entry_unread(name: &str) -> Problem {
    Problem::Unread(format!("a filter is kept under the name `{}` in a form this allymacb does not read (its filter or its range is not text): it is left as it is and not written over. Choose another name, or repair that entry in the file", name.trim()))
}

/// The filter saved under a name (capital letters do not matter).
pub fn find(v: Option<&Value>, name: &str) -> Result<Saved, Problem> {
    let all = list(v);
    all.iter().find(|f| same(&f.name, name)).cloned().ok_or_else(|| not_found(name, &all))
}

fn not_found(name: &str, all: &[Saved]) -> Problem {
    let have = if all.is_empty() { "no filter is saved for this timeline yet".to_string() } else { format!("the ones saved: {}", all.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ")) };
    Problem::NotFound(format!("no filter is saved under the name `{}`; {}", name.trim(), have))
}

fn entries(v: &mut Value) -> &mut Vec<Value> {
    if !v.is_array() {
        *v = Value::Array(Vec::new());
    }
    match v {
        Value::Array(a) => a,
        // (made an array on the line above)
        _ => unreachable!(),
    }
}

/// Saves a filter under its name in the value under `filters`: one of the same name is
/// written over where it is (its other keys stay), a new one goes last. Whether one was
/// written over comes back.
pub fn save(v: &mut Value, f: &Saved) -> Result<bool, Problem> {
    let name = check_name(&f.name)?;
    if f.is_empty() {
        return Err(Problem::Empty(format!("there is no filter to save under `{}`: type a filter, turn a fast filter on or choose a range of time first", name)));
    }
    a_list(v)?;
    let list = entries(v);
    let mut entry = Map::new();
    let at = list.iter().position(|e| same(name_in(e), &name));
    if at.is_some_and(|i| !entry_reads(&list[i])) {
        return Err(entry_unread(&name));
    }
    if let Some(i) = at {
        entry = list[i].as_object().cloned().unwrap_or_default();
    } else if list.len() >= FILTERS_MOST {
        return Err(Problem::Name(format!("{} filters are saved for this timeline, the most there can be: delete one first", FILTERS_MOST)));
    }
    entry.insert("name".to_string(), json!(name));
    for (k, text) in [("filter", &f.filter), ("from", &f.from), ("to", &f.to)] {
        if text.trim().is_empty() {
            entry.remove(k);
        } else {
            entry.insert(k.to_string(), json!(text.trim()));
        }
    }
    match at {
        Some(i) => list[i] = Value::Object(entry),
        None => list.push(Value::Object(entry)),
    }
    Ok(at.is_some())
}

/// Gives a saved filter another name. Refused when the new name is the one of another.
pub fn rename(v: &mut Value, old: &str, new: &str) -> Result<(), Problem> {
    let new = check_name(new)?;
    a_list(v)?;
    let all = list(Some(v));
    let list = entries(v);
    let Some(i) = list.iter().position(|e| same(name_in(e), old)) else { return Err(not_found(old, &all)) };
    if !entry_reads(&list[i]) {
        return Err(entry_unread(old));
    }
    if list.iter().enumerate().any(|(j, e)| j != i && same(name_in(e), &new)) {
        return Err(Problem::Name(format!("a filter is already saved under the name `{}`: delete it first, or choose another name", new)));
    }
    if let Some(o) = list[i].as_object_mut() {
        o.insert("name".to_string(), json!(new));
    }
    Ok(())
}

/// Takes a saved filter out. The value is `Null` (the key goes) when it was the last.
pub fn delete(v: &mut Value, name: &str) -> Result<(), Problem> {
    a_list(v)?;
    let all = list(Some(v));
    let list = entries(v);
    let Some(i) = list.iter().position(|e| entry_reads(e) && same(name_in(e), name)) else {
        if list.is_empty() {
            *v = Value::Null;
        }
        return Err(not_found(name, &all));
    };
    list.remove(i);
    if list.is_empty() {
        *v = Value::Null;
    }
    Ok(())
}

/// Whether the value under `agentc00pr` is one this version reads: an object whose `case`,
/// when it has one, is text.
pub fn agent_reads(v: Option<&Value>) -> bool {
    v.is_none_or(|v| v.is_null() || (v.is_object() && v.get("case").is_none_or(|c| c.is_null() || c.is_string())))
}

/// The case of agentc00pr a timeline was taken to: the folder of the case, under
/// `agentc00pr`, over what was there before. What was there stays as it was found when
/// this version does not read it ([`agent_reads`]).
pub fn agent_case(before: Option<&Value>, folder: &str) -> Value {
    if let Some(found) = before.filter(|_| !agent_reads(before)) {
        return found.clone();
    }
    let mut o = before.and_then(|b| b.as_object()).cloned().unwrap_or_default();
    o.insert("case".to_string(), json!(folder));
    Value::Object(o)
}

/// The parts of what is kept of a timeline (the whole object) that this version does not
/// read, each by its path: `window.span`, `window.widths.size`, `window.quick.hunt`,
/// `filters[2]`, `agentc00pr.case`, or a whole key (`window`, `filters`). They are not
/// used, stay in the file, and are written back as found. Empty when everything reads.
pub fn unread(object: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    if object.get("timeline").is_some_and(|t| !t.is_null() && !t.is_string()) {
        out.push("timeline".to_string());
    }
    match object.get(WINDOW) {
        None | Some(Value::Null) => {}
        Some(Value::Object(o)) => {
            let aside = Aside::of(o);
            out.extend(aside.keys.iter().map(|k| format!("{WINDOW}.{k}")));
            out.extend(aside.widths.iter().map(|k| format!("{WINDOW}.widths.{k}")));
            out.extend(aside.quick.iter().map(|k| format!("{WINDOW}.quick.{k}")));
        }
        Some(_) => out.push(WINDOW.to_string()),
    }
    match object.get(FILTERS) {
        None | Some(Value::Null) => {}
        Some(Value::Array(a)) => out.extend(a.iter().enumerate().filter(|(_, e)| !entry_reads(e)).map(|(i, _)| format!("{FILTERS}[{i}]"))),
        Some(_) => out.push(FILTERS.to_string()),
    }
    match object.get(AGENT) {
        Some(v) if !v.is_null() && !v.is_object() => out.push(AGENT.to_string()),
        v if !agent_reads(v) => out.push(format!("{AGENT}.case")),
        _ => {}
    }
    out
}

/// What is said of the parts [`unread`] names, in one sentence: which, and what happens
/// to them.
pub fn unread_said(parts: &[String], place: &str) -> String {
    let named = parts.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(", ");
    format!(
        "{} part{} of what is kept in {} {} not of the kind this version reads (a value of another type, or a word a later version added): {}. {} left in the file as {} and written back as found; the usual value is used in {} place, and that setting is not remembered until the part is repaired or taken out. Everything else is read as always",
        parts.len(),
        if parts.len() == 1 { "" } else { "s" },
        place,
        if parts.len() == 1 { "is" } else { "are" },
        named,
        if parts.len() == 1 { "It is" } else { "They are" },
        if parts.len() == 1 { "it is" } else { "they are" },
        if parts.len() == 1 { "its" } else { "their" },
    )
}

/// The folder of the case a timeline was taken to, when one is remembered.
pub fn agent_case_of(v: Option<&Value>) -> Option<String> {
    v?.get("case")?.as_str().map(|s| s.to_string()).filter(|s| !s.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Window {
        Window {
            view: "hunt".to_string(),
            filter: "temp .exe -path:\"Program Files\"".to_string(),
            quick: json!({"hosts": ["WS01"], "macb": 9}),
            from: "2026-11-03".to_string(),
            to: "2026-11-04 12:00".to_string(),
            span: Span::Custom(1_793_000_000, 1_793_003_600),
            newest_first: true,
            columns: Some(vec!["time".to_string(), "file_name".to_string(), "notes".to_string()]),
            widths: [("file_name".to_string(), 412.0), ("time".to_string(), 180.0)].into_iter().collect(),
            hide_empty: false,
            fit: false,
            detail_open: false,
            detail_width: Some(444.0),
            folders_depth: Some(5),
            row: Some(RowKey { file: "WS01.csv".to_string(), record: 1_999_999, key: u64::MAX }),
        }
    }

    #[test]
    fn a_window_nobody_touched_is_not_written() {
        assert_eq!(Window::default().write(None), Value::Null);
        assert_eq!(Window::read(None), Window::default());
        assert_eq!(Window::read(Some(&json!({}))), Window::default());
        assert_eq!(Window::read(Some(&json!("text"))), Window::default());
        // blanks typed in the filter are nothing to remember
        let blank = Window { filter: "   ".to_string(), from: " ".to_string(), ..Window::default() };
        assert_eq!(blank.write(None), Value::Null);
    }

    #[test]
    fn everything_the_window_remembers_goes_and_comes_back() {
        let w = full();
        let v = w.write(None);
        assert_eq!(Window::read(Some(&v)), w);
        assert_eq!(v["span"], json!([1_793_000_000i64, 1_793_003_600i64]));
        assert_eq!(v["row"], json!({"file": "WS01.csv", "record": 1_999_999, "key": u64::MAX}));
        assert_eq!(v["widths"], json!({"file_name": 412, "time": 180}));
        // one thing at a time, each alone
        for (w, key) in [
            (Window { view: "folders".to_string(), ..Window::default() }, "view"),
            (Window { newest_first: true, ..Window::default() }, "newest_first"),
            (Window { span: Span::Whole, ..Window::default() }, "span"),
            (Window { hide_empty: false, ..Window::default() }, "hide_empty"),
            (Window { fit: false, ..Window::default() }, "fit"),
            (Window { detail_open: false, ..Window::default() }, "detail_open"),
            (Window { detail_width: Some(400.0), ..Window::default() }, "detail_width"),
            (Window { folders_depth: Some(2), ..Window::default() }, "folders_depth"),
            (Window { quick: json!({"deleted": true}), ..Window::default() }, "quick"),
        ] {
            let v = w.write(None);
            assert_eq!(v.as_object().unwrap().keys().collect::<Vec<_>>(), [key], "{v}");
            assert_eq!(Window::read(Some(&v)), w, "{key}");
        }
    }

    #[test]
    fn keys_of_somebody_else_stay_and_ours_at_their_usual_value_go() {
        let before = json!({"view": "hunt", "filter": "temp", "theirs": {"deep": [1, {"x": 2}]}, "later": 7});
        let v = Window { view: "folders".to_string(), ..Window::default() }.write(Some(&before));
        assert_eq!(v, json!({"view": "folders", "theirs": {"deep": [1, {"x": 2}]}, "later": 7}), "the filter was cleared, the foreign keys kept");
        // back to a window nobody touched: only the foreign keys are left
        assert_eq!(Window::default().write(Some(&before)), json!({"theirs": {"deep": [1, {"x": 2}]}, "later": 7}));
        assert_eq!(Window::default().write(Some(&json!({"view": "hunt"}))), Value::Null);
    }

    #[test]
    fn an_object_written_by_hand_never_stops_the_window() {
        let odd = json!({"view": 7, "filter": ["a"], "quick": "x", "from": null, "span": [5, 1], "newest_first": "yes", "columns": [1, 2], "widths": {"time": "wide", "file_name": -4, "notes": 1e9, "size": 90}, "hide_empty": 0, "fit": "no", "detail_open": [], "detail_width": "x", "folders_depth": -1, "row": {"file": "a.csv"}});
        let w = Window::read(Some(&odd));
        assert_eq!(w, Window { widths: [("size".to_string(), 90.0)].into_iter().collect(), ..Window::default() });
        assert_eq!(Window::read(Some(&json!({"span": [1, 2, 3]}))).span, Span::Usual);
        assert_eq!(Window::read(Some(&json!({"span": "whole"}))).span, Span::Whole);
        assert_eq!(Window::read(Some(&json!({"span": "other"}))).span, Span::Usual);
        assert_eq!(Window::read(Some(&json!({"columns": []}))).columns, None);
    }

    fn saved(name: &str, filter: &str) -> Saved {
        Saved { name: name.to_string(), filter: filter.to_string(), ..Saved::default() }
    }

    #[test]
    fn a_filter_is_saved_found_renamed_and_deleted() {
        let mut v = Value::Null;
        assert_eq!(list(Some(&v)), []);
        assert_eq!(save(&mut v, &saved("  births in temp ", "temp macb:b")), Ok(false));
        assert_eq!(save(&mut v, &Saved { name: "night".to_string(), from: "2026-11-03 22:00".to_string(), to: "2026-11-04 06:00".to_string(), ..Saved::default() }), Ok(false));
        assert_eq!(v, json!([{"name": "births in temp", "filter": "temp macb:b"}, {"name": "night", "from": "2026-11-03 22:00", "to": "2026-11-04 06:00"}]));
        assert_eq!(list(Some(&v)).iter().map(|f| f.name.clone()).collect::<Vec<_>>(), ["births in temp", "night"]);
        assert_eq!(find(Some(&v), "BIRTHS IN TEMP").unwrap().filter, "temp macb:b", "capital letters do not matter");
        assert_eq!(find(Some(&v), "night").unwrap().said(), "2026-11-03 22:00 to 2026-11-04 06:00");
        assert_eq!(saved("a", "temp .exe").said(), "temp .exe");
        // saved again under the same name: written over where it is, its foreign keys kept
        v[0]["theirs"] = json!([1]);
        assert_eq!(save(&mut v, &Saved { name: "Births in temp".to_string(), filter: ".exe".to_string(), from: "2026-11-01".to_string(), ..Saved::default() }), Ok(true));
        assert_eq!(v[0], json!({"name": "Births in temp", "filter": ".exe", "from": "2026-11-01", "theirs": [1]}));
        assert_eq!(v.as_array().unwrap().len(), 2);
        // renamed
        assert_eq!(rename(&mut v, "night", "the night of the 3rd"), Ok(()));
        assert_eq!(v[1]["name"], "the night of the 3rd");
        assert!(matches!(rename(&mut v, "night", "x"), Err(Problem::NotFound(t)) if t.contains("`night`") && t.contains("Births in temp, the night of the 3rd")));
        assert!(matches!(rename(&mut v, "the night of the 3rd", "births in TEMP"), Err(Problem::Name(t)) if t.contains("already saved")));
        assert_eq!(rename(&mut v, "births in temp", "BIRTHS in temp"), Ok(()), "its own name in other letters is no clash");
        // deleted
        assert!(matches!(delete(&mut v, "none"), Err(Problem::NotFound(_))));
        assert_eq!(delete(&mut v, "births in temp"), Ok(()));
        assert_eq!(v.as_array().unwrap().len(), 1);
        assert_eq!(delete(&mut v, "the night of the 3rd"), Ok(()));
        assert_eq!(v, Value::Null, "the last one out: the key goes");
        assert!(matches!(find(Some(&v), "x"), Err(Problem::NotFound(t)) if t.contains("no filter is saved for this timeline yet")));
        assert!(matches!(delete(&mut v, "x"), Err(Problem::NotFound(_))));
        assert_eq!(v, Value::Null);
    }

    #[test]
    fn a_name_that_is_no_name_and_a_filter_that_asks_nothing_are_refused() {
        assert_eq!(check_name("  a b  ").unwrap(), "a b");
        for bad in ["", "   ", "two\nlines", "a\tb", &"x".repeat(NAME_MOST + 1)] {
            assert!(matches!(check_name(bad), Err(Problem::Name(_))), "{bad:?}");
        }
        assert!(check_name(&"x".repeat(NAME_MOST)).is_ok());
        assert!(check_name("caf\u{e9} \u{2014} 3").is_ok());
        let mut v = Value::Null;
        assert!(matches!(save(&mut v, &saved("", "temp")), Err(Problem::Name(_))));
        assert!(matches!(save(&mut v, &saved("empty", "  ")), Err(Problem::Empty(t)) if t.contains("`empty`")));
        assert_eq!(v, Value::Null, "nothing written by a refusal");
        // entries of another kind are not listed, and stay
        let mut v = json!([7, {"other": 1}, {"name": "a", "filter": "x"}]);
        assert_eq!(list(Some(&v)), [saved("a", "x")]);
        save(&mut v, &saved("b", "y")).unwrap();
        assert_eq!(v, json!([7, {"other": 1}, {"name": "a", "filter": "x"}, {"name": "b", "filter": "y"}]));
        // the most there can be
        let mut v = Value::Array((0..FILTERS_MOST).map(|i| json!({"name": format!("f{i}"), "filter": "x"})).collect());
        assert!(matches!(save(&mut v, &saved("one more", "x")), Err(Problem::Name(t)) if t.contains("delete one first")));
        assert_eq!(save(&mut v, &saved("f3", "z")), Ok(true), "one there already can still be written over");
    }

    /// A `window` as a later version, or a hand, could leave it: some keys this version
    /// reads, some it does not.
    fn mixed() -> Value {
        json!({
            "view": "graph",
            "filter": "temp",
            "quick": {"hosts": ["WS01"], "hunt": "certain", "macb": 99, "theirs": {"a": 1}},
            "from": 20261103,
            "span": "decade",
            "newest_first": "yes",
            "columns": ["time_created", "risk"],
            "widths": {"size": 90, "file_name": "wide", "risk": 120},
            "detail_width": "x",
            "folders_depth": 3,
            "row": {"file": "WS01.csv"},
            "later": {"deep": [1, {"x": 2}]}
        })
    }

    #[test]
    fn a_part_that_does_not_read_is_named_and_the_rest_is_read() {
        let v = mixed();
        let w = Window::read(Some(&v));
        // what reads is used; what does not is as in a window nobody touched
        assert_eq!(w, Window { filter: "temp".to_string(), quick: json!({"hosts": ["WS01"]}), widths: [("size".to_string(), 90.0)].into_iter().collect(), folders_depth: Some(3), ..Window::default() });
        let object: Map<String, Value> = [("window".to_string(), v)].into_iter().collect();
        assert_eq!(unread(&object), ["window.view", "window.from", "window.span", "window.newest_first", "window.columns", "window.detail_width", "window.row", "window.widths.file_name", "window.quick.hunt", "window.quick.macb"]);
        // nothing to name in what this version wrote itself, nor in keys it does not know
        let own: Map<String, Value> = [("window".to_string(), full().write(None)), ("filters".to_string(), json!([{"name": "a", "filter": "x", "theirs": 1}])), ("agentc00pr".to_string(), json!({"case": "/cases/example", "theirs": 1})), ("timeline".to_string(), json!("WS01.csv")), ("later".to_string(), json!(7))].into_iter().collect();
        assert_eq!(unread(&own), Vec::<String>::new());
        assert_eq!(unread(&Map::new()), Vec::<String>::new());
        // whole keys of another kind, and entries of the saved filters
        let odd: Map<String, Value> = [("window".to_string(), json!("text")), ("filters".to_string(), json!({"a": 1})), ("agentc00pr".to_string(), json!([1])), ("timeline".to_string(), json!(7))].into_iter().collect();
        assert_eq!(unread(&odd), ["timeline", "window", "filters", "agentc00pr"]);
        let odd: Map<String, Value> = [("filters".to_string(), json!([{"name": "a", "filter": "x"}, 7, {"name": "b", "filter": ["x"]}, {"other": 1}])), ("agentc00pr".to_string(), json!({"case": 7}))].into_iter().collect();
        assert_eq!(unread(&odd), ["filters[1]", "filters[2]", "filters[3]", "agentc00pr.case"]);
        let said = unread_said(&unread(&odd), "WS01.allymacb");
        assert!(said.starts_with("4 parts of what is kept in WS01.allymacb are not of the kind") && said.contains("`filters[2]`, `filters[3]`, `agentc00pr.case`") && said.contains("written back as found"), "{said}");
        assert!(unread_said(&["window.span".to_string()], "x").starts_with("1 part of what is kept in x is not"));
    }

    #[test]
    fn a_part_that_does_not_read_is_written_back_exactly_as_found_by_every_writing() {
        let found = mixed();
        // the window as it opened on it, written at once: not a byte of the file's part changes
        assert_eq!(Window::read(Some(&found)).write(Some(&found)), found);
        // everything changed in the window: the parts that read follow, the others stay as found
        let v = full().write(Some(&found));
        for k in ["view", "from", "span", "newest_first", "columns", "detail_width", "row", "later"] {
            assert_eq!(v[k], found[k], "{k} is as it was found");
        }
        assert_eq!(v["filter"], full().filter);
        assert_eq!(v["to"], "2026-11-04 12:00");
        assert_eq!(v["folders_depth"], 5);
        assert_eq!(v["widths"], json!({"file_name": "wide", "risk": 120, "time": 180}), "the width that does not read and the column of another version stay; ours are written");
        assert_eq!(v["quick"], json!({"hosts": ["WS01"], "hunt": "certain", "macb": 99, "theirs": {"a": 1}}));
        // and again over what was written: the same
        assert_eq!(full().write(Some(&v)), v);
        // back to a window nobody touched: what does not read, and what is not ours, is all that is left
        let v = Window::default().write(Some(&found));
        assert_eq!(v, json!({"view": "graph", "quick": {"hunt": "certain", "macb": 99, "theirs": {"a": 1}}, "from": 20261103, "span": "decade", "newest_first": "yes", "columns": ["time_created", "risk"], "widths": {"file_name": "wide", "risk": 120}, "detail_width": "x", "row": {"file": "WS01.csv"}, "later": {"deep": [1, {"x": 2}]}}));
        // a `window` that is not an object at all is left whole
        for odd in [json!("text"), json!([1, 2]), json!(7)] {
            assert_eq!(full().write(Some(&odd)), odd);
            assert_eq!(Window::read(Some(&odd)), Window::default());
        }
        assert_eq!(full().write(Some(&Value::Null)), full().write(None));
    }

    #[test]
    fn saved_filters_this_version_does_not_read_are_never_written_over() {
        // not a list: nothing is changed in it
        for odd in [json!({"a": 1}), json!("text"), json!(7)] {
            let mut v = odd.clone();
            assert!(matches!(save(&mut v, &saved("a", "x")), Err(Problem::Unread(t)) if t.contains("not a list")));
            assert!(matches!(rename(&mut v, "a", "b"), Err(Problem::Unread(_))));
            assert!(matches!(delete(&mut v, "a"), Err(Problem::Unread(_))));
            assert_eq!(v, odd);
            assert_eq!(list(Some(&v)), []);
        }
        // an entry whose filter is not text: not listed, not saved over, not renamed, not deleted
        let found = json!([{"name": "new kind", "filter": {"all": ["temp"]}}, {"name": "a", "filter": "x"}]);
        let mut v = found.clone();
        assert_eq!(list(Some(&v)), [saved("a", "x")]);
        assert!(matches!(save(&mut v, &saved("NEW kind", "y")), Err(Problem::Unread(t)) if t.contains("`NEW kind`")));
        assert!(matches!(rename(&mut v, "new kind", "b"), Err(Problem::Unread(_))));
        assert!(matches!(rename(&mut v, "a", "new kind"), Err(Problem::Name(_))), "its name is taken all the same");
        assert!(matches!(delete(&mut v, "new kind"), Err(Problem::NotFound(_))));
        assert_eq!(v, found);
        // the ones that read are changed around it
        save(&mut v, &saved("b", "y")).unwrap();
        delete(&mut v, "a").unwrap();
        assert_eq!(v, json!([{"name": "new kind", "filter": {"all": ["temp"]}}, {"name": "b", "filter": "y"}]));
        delete(&mut v, "b").unwrap();
        assert_eq!(v, json!([{"name": "new kind", "filter": {"all": ["temp"]}}]), "the last one that reads is gone; the other stays");
    }

    #[test]
    fn a_note_of_the_case_that_does_not_read_stays_as_found() {
        for odd in [json!("text"), json!({"case": 7, "theirs": 1})] {
            assert!(!agent_reads(Some(&odd)));
            assert_eq!(agent_case(Some(&odd), "/cases/example"), odd);
        }
        assert!(agent_reads(None) && agent_reads(Some(&Value::Null)) && agent_reads(Some(&json!({"theirs": 1}))));
    }

    #[test]
    fn the_case_a_timeline_was_taken_to() {
        assert_eq!(agent_case_of(None), None);
        let v = agent_case(Some(&json!({"theirs": 1, "case": "/old"})), "/cases/example");
        assert_eq!(v, json!({"theirs": 1, "case": "/cases/example"}));
        assert_eq!(agent_case_of(Some(&v)), Some("/cases/example".to_string()));
        assert_eq!(agent_case_of(Some(&json!({"case": " "}))), None);
        assert_eq!(agent_case_of(Some(&json!({"case": 7}))), None);
    }
}
