//! `--state TIMELINE.csv --state-adopt FILE…`: take files an older version of the tool
//! wrote for a timeline into what is kept for this one.
//!
//! The files may be in another folder and carry the name of another timeline: a program
//! that copies a timeline somewhere (agentc00pr importing it into a case) gives the files
//! that were next to the original, and the tool, which owns their format, reads them,
//! checks them and puts them where it keeps things for the copy (`sheet::statefile`): the
//! `case.agentc00pr` of the case the copy is inside of (a table in the cache of that case),
//! or `BASE.<tool>` next to it. It is a copy: the files given are only read, never changed,
//! moved or removed.
//!
//! What a file is is told by the end of its name and checked by its content:
//!
//! | name ends in | kind | what is done |
//! |---|---|---|
//! | `.<tool>` | `state` | the tool's own file of another timeline: each of its keys goes under the same key, but for the ones that name the other timeline ([`NAMING_KEYS`]) |
//! | `.agentc00pr` | `agentc00pr_state` | a per-timeline file of agentc00pr's of before: the keys of its `<tool>` object, the same way |
//! | the tool's own kinds | see [`tool_kind`] | a table goes under its key only when it is that table and is of the content this timeline has; a document is left alone |
//! | anything else | `other` | nothing: it is not the tool's (`not_mine`) |
//!
//! A key the timeline already has is never written over. The keys go in one writing under
//! the lock of the file (`statefile::take`), and what is there is decided inside it, so
//! another program writing at the same moment loses nothing and no key is taken twice.
//! Nothing is written when nothing is taken: a second run leaves every file as it is, byte
//! for byte.
//!
//! This file is the same in every tool whose window is built on `sheet`, but for its first
//! section.

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

use super::remember;
use super::statefile::{self as sf, Kind, Took, TOOL};

// ---------------------------------------------------------------- what changes from tool to tool

/// The keys of the tool's object that name the timeline it is of, or where that timeline
/// was taken: they are not copied to another timeline.
pub const NAMING_KEYS: &[&str] = &["timeline", remember::AGENT];

/// Why a file was not taken, each with its code in this tool's scheme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// It is not there, does not read, or is not what its name says.
    Unreadable,
    /// The timeline already has what it would bring.
    Kept,
    /// There is nothing in it to take.
    Empty,
    /// It is not a file the tool keeps things in.
    NotMine,
    /// It is a document for people, never read back.
    Document,
    /// It is a table of another content of the timeline.
    Stale,
}

/// The code of each reason.
pub fn code(why: Why) -> &'static str {
    use crate::error::ErrorCode as C;
    match why {
        Why::Unreadable => C::StateAdopt,
        Why::Kept => C::StateAdoptKept,
        Why::Empty => C::StateAdoptEmpty,
        Why::NotMine => C::StateAdoptNotMine,
        Why::Document => C::StateAdoptDocument,
        Why::Stale => C::StateStale,
    }
    .as_str()
}

/// The names of the files the tool keeps things in, for what is said of a file that is not
/// one of them.
const ITS_FILES: &str = "NAME.allymacb, a per-timeline NAME.agentc00pr and the hunt's table NAME.hunt.csv";

/// The first line of the summary `--resident-report` writes.
const RESIDENT_REPORT_OPENS: &str = "=== Resident Files Extraction Summary ===";

/// The kind of a file of the tool's own that is neither its state file nor agentc00pr's,
/// by the end of its name (lower case) and, where the name says nothing, by how it opens.
fn tool_kind(name: &str, path: &Path) -> Option<&'static str> {
    if name.ends_with(".hunt.csv") && name.len() > ".hunt.csv".len() {
        return Some("hunt_table");
    }
    // a report has whatever name it was given: it is told by its first line
    let mut head = [0u8; 64];
    let n = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    let text = String::from_utf8_lossy(&head[..n]);
    text.trim_start_matches('\u{feff}').starts_with(RESIDENT_REPORT_OPENS).then_some("resident_report")
}

/// What is read of the timeline to check a table against, once for all the files given.
#[derive(Default)]
struct Fit {
    findings: Option<std::result::Result<Vec<super::summary::Finding>, String>>,
}

impl Fit {
    /// The records the hunt flagged in the timeline, as its rows say.
    fn findings(&mut self, timeline: &Path) -> &std::result::Result<Vec<super::summary::Finding>, String> {
        self.findings.get_or_insert_with(|| {
            let paths = [timeline.to_path_buf()];
            super::machine::check(&paths).map_err(|e| e.text().to_string())?;
            let (t, _) = super::table::load(&paths, &super::table::Progress::default(), &super::table::LoadOptions { max_rows: super::table::MAX_ROWS }).map_err(|e| e.to_string())?;
            Ok(super::summary::findings(&t, &t.flagged))
        })
    }
}

/// What a file of one of the tool's own kinds ([`tool_kind`]) is to the timeline.
fn tool_look(kind: &'static str, given: &str, timeline: &Path, fit: &mut Fit) -> Plan {
    let path = Path::new(given);
    let file = File::new(given, kind);
    if kind == "resident_report" {
        return file.done("document", Why::Document, "not taken: it is the summary --resident-report wrote, a document for people; allymacb keeps nothing of it and never reads it back. Where it goes is for whoever copies the timeline to decide. It is left as it is".to_string());
    }
    // the hunt's table, as --hunt-out writes it
    let key = super::hunttable::KEY;
    let file = File { key: Some(key), ..file };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return file.done("unreadable", Why::Unreadable, format!("not taken: it cannot be read as text ({e}). It is left as it is")),
    };
    let body = text.trim_start_matches('\u{feff}');
    if body.trim().is_empty() {
        return file.done("empty", Why::Empty, "nothing in it to take (no bytes)".to_string());
    }
    let header = body.lines().next().unwrap_or("");
    if !header.replace(' ', "").starts_with("rank,significant,p_value,q_value") {
        return file.done("not_mine", Why::NotMine, "not taken: its header is not the one of the hunt's table (--hunt-out: rank,significant,p_value,q_value,...), so it is not allymacb's. It is left as it is".to_string());
    }
    if body.lines().skip(1).all(|l| l.trim().is_empty()) {
        return file.done("empty", Why::Empty, "nothing in it to take (the header of the hunt's table and no line under it)".to_string());
    }
    // it is taken only when it speaks of this timeline: of records its rows say the hunt flagged
    let mut findings = match fit.findings(timeline) {
        Ok(f) => f.clone(),
        Err(e) => return file.done("unreadable", Why::Unreadable, format!("not taken: the timeline could not be read to check the table against it ({e})")),
    };
    let spoken = match super::summary::read_hunt_from(path, text.as_bytes(), &mut findings) {
        Ok(n) => n,
        Err(e) => return file.done("unreadable", Why::Unreadable, format!("not taken: {e}. It is left as it is")),
    };
    if spoken == 0 {
        let why = if findings.is_empty() { "the rows of this timeline say the hunt flagged no record".to_string() } else { format!("it speaks of none of the {} record(s) the rows of this timeline say the hunt flagged", findings.len()) };
        return file.done("stale", Why::Stale, format!("not taken: {why}, so it is the table of another timeline or of another content of this one. It is left as it is"));
    }
    let record = super::kepttable::Print::of_file(timeline).and_then(|print| super::kepttable::record(&print, timeline, &text));
    match record {
        Ok(record) => Plan::Take(File { note: format!(" (it speaks of {} of the {} record(s) the hunt flagged in this timeline)", spoken, findings.len()), ..file }, vec![(key.to_string(), record)]),
        Err(e) => file.done("unreadable", Why::Unreadable, format!("not taken: the table could not be packed to be kept ({e})")),
    }
}

/// A table found under one of `statefile::TABLE_KEYS` in a state file given: the record to
/// keep for this timeline when it is of the content the timeline has now, or why it is not
/// taken.
fn table_fits(key: &str, record: &Value, timeline: &Path) -> std::result::Result<Value, (Why, String)> {
    use super::kepttable::{self, Unused};
    let print = kepttable::Print::of_file(timeline).map_err(|e| (Why::Unreadable, format!("the timeline could not be read to check the `{key}` table against it ({e})")))?;
    match kepttable::text_for(record, key, &print) {
        Ok(_) => {
            // the same table, said to be of this timeline
            let mut record = record.clone();
            record["of"] = print.json(timeline);
            Ok(record)
        }
        Err(Unused::Stale(why)) => Err((Why::Stale, why)),
        Err(Unused::Unreadable(why)) => Err((Why::Unreadable, why)),
    }
}

// ---------------------------------------------------------------- the same in every tool

/// The version of the JSON this prints (`<tool>_adopt`).
pub const FORMAT: u32 = 1;

/// What happened to one file given.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    /// The file, as given.
    pub path: String,
    /// `state`, `agentc00pr_state`, one of the tool's own kinds, or `other`.
    pub kind: &'static str,
    /// `taken`, `kept_existing`, `empty`, `unreadable`, `not_mine`, `document`, `stale`,
    /// `not_written`.
    pub outcome: &'static str,
    /// The code of why it was not taken; None when it was.
    pub code: Option<&'static str>,
    /// The key it goes under, for a file that holds one key.
    pub key: Option<&'static str>,
    /// The keys written for the timeline from this file.
    pub keys_taken: Vec<String>,
    /// The keys the timeline already had, left as they were.
    pub keys_kept: Vec<String>,
    /// The parts of the file this version does not read (`window.span`): taken as found
    /// with the rest.
    pub unread: Vec<String>,
    /// A sentence on it.
    pub detail: String,
    /// What is added to that sentence about the keys of the file that were left out.
    note: String,
}

impl File {
    fn new(given: &str, kind: &'static str) -> File {
        File { path: given.to_string(), kind, outcome: "taken", code: None, key: None, keys_taken: Vec::new(), keys_kept: Vec::new(), unread: Vec::new(), detail: String::new(), note: String::new() }
    }

    fn done(self, outcome: &'static str, why: Why, detail: String) -> Plan {
        Plan::Done(File { outcome, code: Some(code(why)), detail, ..self })
    }
}

/// What `--state-adopt` did.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub timeline: String,
    /// The file what is kept for the timeline is in.
    pub kept_in: String,
    /// Inside an agentc00pr case, the timeline's key in that file.
    pub slot: Option<String>,
    /// Whether anything was written: that file or, for a table of a timeline of a case, the
    /// cache of the case.
    pub changed: bool,
    /// Some: what is kept could not be written, and why.
    pub error: Option<sf::Error>,
    pub files: Vec<File>,
}

impl Report {
    /// The result for a program: one object, with a `files` list of one object a file
    /// given, in the order given.
    pub fn json(&self) -> Value {
        let mut whole = Map::new();
        whole.insert(format!("{TOOL}_adopt"), json!(FORMAT));
        whole.insert("timeline".to_string(), json!(self.timeline));
        whole.insert("kept_in".to_string(), json!(self.kept_in));
        whole.insert("slot".to_string(), json!(self.slot));
        whole.insert("changed".to_string(), json!(self.changed));
        whole.insert("rev".to_string(), json!(crate::casefile::rev(Path::new(&self.kept_in))));
        whole.insert("error".to_string(), json!(self.error.as_ref().map(|e| e.to_string())));
        whole.insert(
            "files".to_string(),
            self.files
                .iter()
                .map(|f| {
                    json!({
                        "path": f.path,
                        "kind": f.kind,
                        "outcome": f.outcome,
                        "code": f.code,
                        "key": f.key,
                        "keys_taken": f.keys_taken,
                        "keys_kept": f.keys_kept,
                        "unread": f.unread,
                        "detail": f.detail,
                    })
                })
                .collect(),
        );
        Value::Object(whole)
    }

    /// The same for a person: where it is kept, a line a file, and a count.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("Timeline: {}", self.timeline), format!("Kept in: {}{}", self.kept_in, self.slot.as_ref().map(|s| format!(" under timelines[\"{}\"].{}", s, TOOL)).unwrap_or_default())];
        for f in &self.files {
            out.push(format!("{}: {}: {}{}", f.path, f.outcome, f.detail, f.code.map(|c| format!(" [{c}]")).unwrap_or_default()));
        }
        let taken = self.files.iter().filter(|f| f.outcome == "taken").count();
        out.push(match &self.error {
            Some(e) => format!("Not written: {}", e),
            None if self.changed => format!("{} of {} file(s) taken; the files given are as they were", taken, self.files.len()),
            None => format!("Nothing taken of {} file(s): what is kept was not written; the files given are as they were", self.files.len()),
        });
        out
    }
}

/// What a file given is, before anything is written.
enum Plan {
    /// Nothing to write for it.
    Done(File),
    /// These keys, each for a key the timeline has not.
    Take(File, Vec<(String, Value)>),
}

fn ends(name: &str, end: &str) -> bool {
    name.ends_with(end) && name.len() > end.len()
}

fn look(given: &str, timeline: &Path, fit: &mut Fit) -> Plan {
    let path = Path::new(given);
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    let kind = if ends(&name, &format!(".{TOOL}")) {
        "state"
    } else if ends(&name, &format!(".{}", sf::AGENT_EXT)) {
        "agentc00pr_state"
    } else {
        match tool_kind(&name, path) {
            Some(kind) => kind,
            None => return File::new(given, "other").done("not_mine", Why::NotMine, format!("not taken: by its name it is not a file {TOOL} keeps things in (those are {ITS_FILES}). It is left as it is")),
        }
    };
    let file = File::new(given, kind);
    if !path.is_file() {
        return file.done("unreadable", Why::Unreadable, "not taken: it is not there, or is not a file".to_string());
    }
    if kind != "state" && kind != "agentc00pr_state" {
        return tool_look(kind, given, timeline, fit);
    }
    if name == sf::CASE_FILE {
        return file.done("not_mine", Why::NotMine, format!("not taken: {} is the file of a whole agentc00pr case, not of one timeline; {TOOL} reads a timeline of that case from it where it is", sf::CASE_FILE));
    }
    let object = match sf::read_object(path) {
        Err(e) => return file.done("unreadable", Why::Unreadable, format!("not taken: {e}")),
        Ok(None) if kind == "agentc00pr_state" => return file.done("not_mine", Why::NotMine, format!("not taken: it holds no `{TOOL}` object, so nothing in it is {TOOL}'s. It is left as it is")),
        Ok(None) => return file.done("unreadable", Why::Unreadable, "not taken: it is not there".to_string()),
        Ok(Some(m)) => m,
    };
    // the name of the timeline the file is of, to put this one's in its place where a part names it
    let was = object.get("timeline").and_then(|t| t.as_str()).map(|t| t.to_lowercase());
    let now = timeline.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut left: Vec<(Why, String)> = Vec::new();
    let mut pairs: Vec<(String, Value)> = Vec::new();
    for (k, v) in object.into_iter().filter(|(k, v)| !NAMING_KEYS.contains(&k.as_str()) && !v.is_null()) {
        if sf::TABLE_KEYS.contains(&k.as_str()) {
            match table_fits(&k, &v, timeline) {
                Ok(record) => pairs.push((k, record)),
                Err(why) => left.push(why),
            }
            continue;
        }
        let mut v = v;
        // the row picked is named with the file name of its timeline: this timeline's now
        if k == remember::WINDOW
            && let Some(named) = v.get_mut("row").and_then(|r| r.get_mut("file"))
            && named.as_str().is_some_and(|f| Some(f.to_lowercase()) == was)
        {
            *named = json!(now);
        }
        pairs.push((k, v));
    }
    let note = left.iter().map(|(_, why)| format!("; {why}")).collect::<String>();
    if pairs.is_empty() {
        return match left.first() {
            Some((Why::Stale, _)) => file.done("stale", Why::Stale, format!("not taken{note}. It is left as it is")),
            Some((why, _)) => file.done("unreadable", *why, format!("not taken{note}. It is left as it is")),
            None => file.done("empty", Why::Empty, "nothing in it to take (no key besides the ones that name its timeline)".to_string()),
        };
    }
    let unread = remember::unread(&pairs.iter().cloned().collect());
    Plan::Take(File { unread, note, ..file }, pairs)
}

/// The same file, whatever the way it is named (a link, a folder mapped twice).
fn whole(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).or_else(|_| std::path::absolute(p)).unwrap_or_else(|_| p.to_path_buf())
}

/// Take the files given into what is kept for `timeline` (see the module). Nothing is
/// written when nothing is to be taken, and the files given are only read.
pub fn adopt(timeline: &Path, files: &[String]) -> Report {
    let mut fit = Fit::default();
    let plans: Vec<Plan> = files.iter().map(|f| look(f, timeline, &mut fit)).collect();
    let wanted = plans.iter().any(|p| matches!(p, Plan::Take(..)));
    // a file given that is one of this timeline's own places of before is copied like the
    // others: `settle` would move it, and remove it
    let own_places: Vec<PathBuf> = [Some(sf::own_path(timeline)), sf::doubled_path(timeline), Some(sf::old_agent_path(timeline))].into_iter().flatten().map(|p| whole(&p)).collect();
    let one_is_own = files.iter().any(|f| own_places.contains(&whole(Path::new(f))));
    let mut error: Option<sf::Error> = None;
    let home = if wanted && !one_is_own {
        sf::settle(timeline).unwrap_or_else(|e| {
            error = Some(e);
            sf::home_of(timeline)
        })
    } else {
        sf::home_of(timeline)
    };
    // (outside a case a file under this timeline's name can be another timeline's)
    if error.is_none() && wanted && !home.in_case() {
        if let Ok(Some(there)) = sf::read_at(&home) {
            if !sf::is_of(&there, timeline) {
                error = Some(sf::Error { kind: Kind::Other, text: format!("{} is the file of another timeline: nothing of {} is written to it. Rename one of the two timelines", home, timeline.display()) });
            }
        }
    }
    // every key of every file, in one writing
    let all: Vec<(String, Value)> = plans.iter().flat_map(|p| if let Plan::Take(_, pairs) = p { pairs.clone() } else { Vec::new() }).collect();
    let mut did: Vec<Took> = vec![Took::Failed; all.len()];
    if wanted && error.is_none() {
        (did, error) = sf::take(timeline, &home, &all);
    }
    let changed = did.contains(&Took::Taken);
    let place = home.to_string();
    let mut out = Vec::new();
    let mut at = 0;
    for plan in plans {
        let (mut file, pairs) = match plan {
            Plan::Done(file) => {
                out.push(file);
                continue;
            }
            Plan::Take(file, pairs) => (file, pairs),
        };
        let mine = &did[at..at + pairs.len()];
        at += pairs.len();
        let keys = |v: &[String]| v.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ");
        let mut same = true;
        let mut failed = Vec::new();
        for ((k, _), took) in pairs.iter().zip(mine) {
            match took {
                Took::Taken => file.keys_taken.push(k.clone()),
                Took::Kept(s) => {
                    same &= *s;
                    file.keys_kept.push(k.clone());
                }
                Took::Failed => failed.push(k.clone()),
            }
        }
        let unread = if file.unread.is_empty() { String::new() } else { format!(". This {TOOL} does not read {} of it: taken as found with the rest, and said with {} when the timeline is opened", keys(&file.unread), sf::code(Kind::Unread)) };
        // (the tables of a timeline of a case are in the cache of the case)
        let where_to = |ks: &[String]| match (home.in_case(), ks.iter().all(|k| sf::TABLE_KEYS.contains(&k.as_str())), ks.iter().any(|k| sf::TABLE_KEYS.contains(&k.as_str()))) {
            (true, true, _) => format!("{} (the cache of the case, where its tables are kept)", sf::tables_place(timeline)),
            (true, false, true) => format!("{} (the tables: {}, the cache of the case)", place, sf::tables_place(timeline)),
            _ => place.clone(),
        };
        if !failed.is_empty() {
            let e = error.as_ref().map(|e| e.to_string()).unwrap_or_default();
            file.outcome = "not_written";
            file.code = Some(error.as_ref().map_or(sf::code(Kind::Write), |e| sf::code(e.kind)));
            file.detail = format!("not taken: what is kept for the timeline could not be written ({e}). The file is as it was");
        } else if !file.keys_taken.is_empty() {
            file.outcome = "taken";
            file.code = None;
            let kept = if file.keys_kept.is_empty() { String::new() } else { format!("; {} already kept for the timeline, left as kept", keys(&file.keys_kept)) };
            file.detail = format!("read into {} as {}{}{}{}. The file is as it was", where_to(&file.keys_taken), keys(&file.keys_taken), kept, file.note, unread);
        } else {
            file.outcome = "kept_existing";
            file.code = Some(code(Why::Kept));
            file.detail = format!("not taken: {} already holds {} for this timeline{}, and a key that is kept is never written over{}. The file is as it was", where_to(&file.keys_kept), keys(&file.keys_kept), if same { " (the same as the file's)" } else { " (not the same as the file's)" }, file.note);
        }
        out.push(file);
    }
    Report { timeline: whole(timeline).to_string_lossy().to_string(), kept_in: home.file.to_string_lossy().to_string(), slot: home.slot.clone(), changed, error, files: out }
}
