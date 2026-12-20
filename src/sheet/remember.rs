//! What the window remembers of a timeline, as the keys of the one object
//! `sheet::statefile` keeps: how the window was left (`window`), the filters saved under a
//! name (`filters`) and the case of agentc00pr the timeline was taken to (`agentc00pr`).
//!
//! Everything here is text and numbers: the window turns its own types into them, so this
//! file is the same in every tool. It uses the standard library and `serde_json`. A key it
//! does not know, at any depth, is left as found.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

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

impl Window {
    /// From the value under `window`. What is missing, or is not of the kind expected, is
    /// as in a window nobody touched: an object written by hand never stops the window.
    pub fn read(v: Option<&Value>) -> Window {
        let mut w = Window::default();
        let Some(o) = v.and_then(|v| v.as_object()) else { return w };
        let text = |k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        w.view = text("view");
        w.filter = text("filter");
        w.quick = o.get("quick").filter(|q| q.as_object().is_some_and(|q| !q.is_empty())).cloned().unwrap_or(Value::Null);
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
            w.widths = m.iter().filter_map(|(k, v)| v.as_f64().filter(|x| x.is_finite() && *x >= 1.0 && *x <= 10_000.0).map(|x| (k.clone(), x as f32))).collect();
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
    /// `Null`, which takes the key out, when nothing is left to keep.
    pub fn write(&self, before: Option<&Value>) -> Value {
        let mut o: Map<String, Value> = before.and_then(|b| b.as_object()).cloned().unwrap_or_default();
        for k in WINDOW_KEYS {
            o.remove(k);
        }
        let usual = Window::default();
        let mut put = |k: &str, v: Value| {
            o.insert(k.to_string(), v);
        };
        if !self.view.is_empty() {
            put("view", json!(self.view));
        }
        if !self.filter.trim().is_empty() {
            put("filter", json!(self.filter));
        }
        if self.quick.as_object().is_some_and(|q| !q.is_empty()) {
            put("quick", self.quick.clone());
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
        if !self.widths.is_empty() {
            // (whole points: a width does not change the file with every pixel of a drag's rounding)
            put("widths", Value::Object(self.widths.iter().map(|(k, v)| (k.clone(), json!(v.round() as i64))).collect()));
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
}

impl Problem {
    pub fn text(&self) -> &str {
        match self {
            Problem::Name(t) | Problem::NotFound(t) | Problem::Empty(t) => t,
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

/// The filters saved, from the value under `filters`, in the order they were saved. An
/// entry without a name is not one of this version's: it is not listed (and stays).
pub fn list(v: Option<&Value>) -> Vec<Saved> {
    let text = |e: &Value, k: &str| e.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter(|e| !name_in(e).trim().is_empty()).map(|e| Saved { name: name_in(e).trim().to_string(), filter: text(e, "filter"), from: text(e, "from"), to: text(e, "to") }).collect()).unwrap_or_default()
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
    let list = entries(v);
    let mut entry = Map::new();
    let at = list.iter().position(|e| same(name_in(e), &name));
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
    let all = list(Some(v));
    let list = entries(v);
    let Some(i) = list.iter().position(|e| same(name_in(e), old)) else { return Err(not_found(old, &all)) };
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
    let all = list(Some(v));
    let list = entries(v);
    let Some(i) = list.iter().position(|e| same(name_in(e), name)) else {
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

/// The case of agentc00pr a timeline was taken to: the folder of the case, under
/// `agentc00pr`, over what was there before.
pub fn agent_case(before: Option<&Value>, folder: &str) -> Value {
    let mut o = before.and_then(|b| b.as_object()).cloned().unwrap_or_default();
    o.insert("case".to_string(), json!(folder));
    Value::Object(o)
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
