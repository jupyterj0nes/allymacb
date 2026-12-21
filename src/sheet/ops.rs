//! The table operations of the command line: everything the window does to a timeline
//! written before, without the window. The timelines are read (`--ui-timeline`), narrowed
//! (`--ui-from`, `--ui-to`, `--ui-filter`, `--ui-event`), and then the rows left are
//! written out (`--filter-out`), summed up (`--density-out`, `--folders-out`,
//! `--findings-out`) or marked (`--mark`, `--note`).

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use super::filter::{apply, Filter};
use super::marks::{self, Patch};
use super::records::{split, Records};
use super::summary;
use super::table::{event_columns, key_of, load, thousands, LoadOptions, Progress, Table, Warning, MAX_ROWS};
use crate::error::{AllyError, ErrorCode, Result};
use crate::timeline::CSV_HEADER;

/// The most rows `--mark` and `--note` write in one go unless `--mark-limit` says another.
pub const MARK_LIMIT: u64 = 100_000;

/// The deepest `--folders-depth`.
pub const DEPTH_MAX: usize = 32;

/// What was asked of the table operations.
#[derive(Clone, Debug, Default)]
pub struct Ask {
    pub timelines: Vec<PathBuf>,
    pub hunt: Option<PathBuf>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub filters: Vec<String>,
    pub events: Vec<String>,
    pub events_file: Option<PathBuf>,
    pub filter_out: Option<PathBuf>,
    pub density_out: Option<PathBuf>,
    pub density_bucket: Option<String>,
    pub folders_out: Option<PathBuf>,
    pub folders_depth: Option<String>,
    pub findings_out: Option<PathBuf>,
    pub mark: Option<String>,
    pub note: Option<String>,
    pub mark_all: bool,
    pub mark_limit: Option<u64>,
    pub max_rows: Option<u64>,
    /// A filter saved for the first timeline, asked for by its name (`--use-filter`).
    pub use_filter: Option<String>,
}

impl Ask {
    /// Whether any table operation was asked for.
    pub fn any(&self) -> bool {
        self.filter_out.is_some() || self.density_out.is_some() || self.folders_out.is_some() || self.findings_out.is_some() || self.mark.is_some() || self.note.is_some()
    }
}

/// What the operations did.
#[derive(Debug, Default, PartialEq)]
pub struct Done {
    pub rows: u64,
    pub passed: u64,
    pub marked: u64,
    pub warnings: Vec<Warning>,
    /// Warnings that are not about a row of the timeline (the hunt's table kept is of
    /// another content), each with its code.
    pub warnings_said: Vec<String>,
    /// What to say of it, a line each.
    pub said: Vec<String>,
}

fn is_stdout(p: &Path) -> bool {
    p.as_os_str() == "-"
}

/// Writes a table to a file, or to `out` when the file is `-`.
fn put(path: &Path, text: &[u8], out: &mut dyn Write) -> Result<()> {
    let failed = |e: std::io::Error| AllyError::export(ErrorCode::ExportWriteFailed, path, format!("could not be written ({e})"));
    if is_stdout(path) {
        return out.write_all(text).and_then(|_| out.flush()).map_err(failed);
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    std::fs::write(path, text).map_err(failed)
}

/// The depth of `--folders-depth`: 0 (each folder by itself) to [`DEPTH_MAX`].
pub fn parse_depth(text: &str) -> Result<usize> {
    match text.trim().parse::<usize>() {
        Ok(n) if n <= DEPTH_MAX => Ok(n),
        _ => Err(AllyError::export(ErrorCode::ExportBadDepth, Path::new(text), format!("not a depth: a number from 0 (each folder by itself) to {DEPTH_MAX} (so many folders from the root)"))),
    }
}

/// The rows left, as the files have them, byte for byte: the header, then every record
/// that passes, in the order of the table.
fn filtered(t: &Table, shown: &[u32], out: &mut dyn Write, path: &Path) -> Result<()> {
    let failed = |e: std::io::Error| AllyError::export(ErrorCode::ExportWriteFailed, path, format!("could not be written ({e})"));
    // of each file, the records wanted and the row each is, in the order of the file
    let mut wanted: Vec<Vec<(u32, u32)>> = vec![Vec::new(); t.files.len()];
    for &row in shown {
        let r = &t.rows[row as usize];
        wanted[r.file as usize].push((r.record, row));
    }
    out.write_all(CSV_HEADER.as_bytes()).and_then(|_| out.write_all(b"\n")).map_err(failed)?;
    // files read out of time order, or several that overlap: the records are put in the
    // order of the table before they are written
    let mut held: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut fields = Vec::new();
    for (file, want) in wanted.iter_mut().enumerate() {
        if want.is_empty() {
            continue;
        }
        want.sort_unstable();
        let src = &t.files[file].path;
        let changed = || AllyError::table(ErrorCode::TableChangedOnDisk, src, "the file is not as it was when it was read (another program wrote it): nothing more is written; run it again");
        let (f, _) = super::table::open(src)?;
        let mut recs = Records::new(f);
        let (mut record, mut next) = (0u32, 0usize);
        while next < want.len() {
            let rec = match recs.next() {
                Ok(Some((rec, _))) => rec,
                Ok(None) => return Err(changed()),
                Err(e) => return Err(AllyError::table(ErrorCode::TableReadFailed, src, format!("reading failed ({e})"))),
            };
            if rec.is_empty() {
                continue;
            }
            if want[next].0 == record {
                let row = want[next].1;
                split(rec, &mut fields);
                if key_of(event_columns(rec, &fields)) != t.rows[row as usize].key {
                    return Err(changed());
                }
                if t.in_order {
                    out.write_all(rec).and_then(|_| out.write_all(b"\n")).map_err(failed)?;
                } else {
                    held.push((row, rec.to_vec()));
                }
                next += 1;
            }
            record += 1;
        }
    }
    held.sort_unstable_by_key(|(row, _)| *row);
    for (_, rec) in &held {
        out.write_all(rec).and_then(|_| out.write_all(b"\n")).map_err(failed)?;
    }
    out.flush().map_err(failed)
}

/// The filter saved under `name` for the first of the timelines (`--use-filter`).
pub fn saved_filter(timelines: &[PathBuf], name: &str) -> Result<super::remember::Saved> {
    use super::remember::{self, Problem};
    let Some(first) = timelines.first() else {
        return Err(AllyError::table(ErrorCode::TableNoneGiven, Path::new(""), "--use-filter names a filter saved for a timeline, and no timeline was given: add --ui-timeline <CSV>"));
    };
    let kept = super::statefile::read_all(first)?;
    remember::find(kept.as_ref().and_then(|m| m.get(remember::FILTERS)), name).map_err(|p| match p {
        Problem::NotFound(t) => AllyError::state(ErrorCode::SavedFilterNotFound, format!("--use-filter: {} ({})", t, first.display())),
        other => AllyError::state(ErrorCode::SavedFilterName, other.text().to_string()),
    })
}

/// Adds a saved filter to the ones given: its text is one more filter, and its range is
/// used at each end the command line gave none for.
pub fn add_saved(saved: &super::remember::Saved, from: &mut Option<String>, to: &mut Option<String>, filters: &mut Vec<String>) {
    if !saved.filter.trim().is_empty() {
        filters.push(saved.filter.clone());
    }
    if from.is_none() && !saved.from.trim().is_empty() {
        *from = Some(saved.from.clone());
    }
    if to.is_none() && !saved.to.trim().is_empty() {
        *to = Some(saved.to.clone());
    }
}

/// Remembers, with a timeline, the case of agentc00pr it was taken to. A timeline inside
/// that case needs no such note: where it is says it. A failure is said and stops nothing.
pub fn remember_case(timeline: &Path, folder: &str) {
    use super::remember;
    let inside = super::statefile::case_of(timeline).is_some_and(|(dir, _)| std::fs::canonicalize(&dir).ok() == std::fs::canonicalize(folder).ok());
    if inside {
        return;
    }
    let folder = folder.to_string();
    // a note of before that this version does not read stays as it is: nothing is written over it
    if super::statefile::read_all(timeline).ok().flatten().is_some_and(|m| !remember::agent_reads(m.get(remember::AGENT))) {
        eprintln!("[!] [{}] the case {} was taken to is not noted with it: what is kept under `{}` is not of the kind this version reads, and is left as it is", super::statefile::code(super::statefile::Kind::Unread), timeline.display(), remember::AGENT);
        return;
    }
    if let Err(e) = super::statefile::change(timeline, &|m| {
        let v = remember::agent_case(m.get(remember::AGENT), &folder);
        m.insert(remember::AGENT.to_string(), v);
    }) {
        eprintln!("[!] {e}");
    }
}

/// Does what was asked. Tables given `-` as their file are written to `out`.
pub fn run(ask: &Ask, out: &mut dyn Write) -> Result<Done> {
    // what was asked is checked whole before a byte is read
    if ask.timelines.is_empty() {
        return Err(AllyError::table(ErrorCode::TableNoneGiven, Path::new(""), "the timelines to work on are given with --ui-timeline, and none was"));
    }
    let verdict = ask.mark.as_deref().map(marks::verdict).transpose()?;
    let note = ask.note.as_deref().map(marks::note).transpose()?;
    let marking = verdict.is_some() || note.is_some();
    if !marking && (ask.mark_all || ask.mark_limit.is_some()) {
        return Err(AllyError::marks(ErrorCode::MarksNothingAsked, Path::new(""), "--mark-all and --mark-limit go with --mark or --note, and neither was given"));
    }
    let bucket = ask.density_bucket.as_deref().map(summary::parse_bucket).transpose()?.flatten();
    let depth = ask.folders_depth.as_deref().map(parse_depth).transpose()?.unwrap_or(0);
    let events = super::agentlink::named(&ask.events, ask.events_file.as_deref())?;
    let (mut from, mut to, mut filters) = (ask.from.clone(), ask.to.clone(), ask.filters.clone());
    if let Some(name) = &ask.use_filter {
        add_saved(&saved_filter(&ask.timelines, name)?, &mut from, &mut to, &mut filters);
    }
    let filter = Filter::from_args(from.as_deref(), to.as_deref(), &filters, events)?;
    if marking && filter.is_empty() && !ask.mark_all {
        return Err(AllyError::marks(ErrorCode::MarksNoFilter, &ask.timelines[0], "no filter was given, so every row would be marked: narrow the rows (--ui-filter, --ui-from, --ui-to, --ui-event), or say --mark-all"));
    }
    let outputs: Vec<&PathBuf> = [&ask.filter_out, &ask.density_out, &ask.folders_out, &ask.findings_out].into_iter().flatten().collect();
    let whole = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    for o in &outputs {
        if !is_stdout(o) && ask.timelines.iter().chain(ask.hunt.iter()).any(|t| whole(t) == whole(o)) {
            return Err(AllyError::export(ErrorCode::ExportOverInput, o, "this is one of the files being read: it would be overwritten while it is read. Name another file"));
        }
    }

    // a table that would not fit in the memory that is free is not started
    super::machine::check(&ask.timelines).map_err(|e| AllyError::table(ErrorCode::TableMemory, &ask.timelines[0], e.text()))?;
    let (t, warnings) = load(&ask.timelines, &Progress::default(), &LoadOptions { max_rows: ask.max_rows.unwrap_or(MAX_ROWS) })?;
    let applied = apply(&t, &filter, &t.marks(), &AtomicBool::new(false));
    let shown = applied.shown();
    let mut done = Done { rows: t.rows.len() as u64, passed: shown.len() as u64, warnings, ..Default::default() };
    done.said.push(format!("{} of {} row(s) pass{}", thousands(done.passed), thousands(done.rows), if filter.is_empty() { " (no filter)" } else { "" }));

    if let Some(path) = &ask.filter_out {
        if is_stdout(path) {
            filtered(&t, shown, out, path)?;
        } else {
            let failed = |e: std::io::Error| AllyError::export(ErrorCode::ExportWriteFailed, path, format!("could not be written ({e})"));
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                std::fs::create_dir_all(parent).map_err(failed)?;
            }
            let mut w = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(path).map_err(failed)?);
            filtered(&t, shown, &mut w, path)?;
        }
        done.said.push(format!("{} row(s) written to {}", thousands(done.passed), path.display()));
    }
    if let Some(path) = &ask.density_out {
        let (len, buckets) = summary::buckets(&t, shown, bucket);
        put(path, summary::density_csv(len, &buckets).as_bytes(), out)?;
        done.said.push(format!("{} bucket(s) of {} s written to {}", buckets.len(), len, path.display()));
    }
    if let Some(path) = &ask.folders_out {
        let folders = summary::folders(&t, shown, depth, &AtomicBool::new(false));
        put(path, summary::folders_csv(&folders).as_bytes(), out)?;
        done.said.push(format!("{} folder(s) written to {}", thousands(folders.len() as u64), path.display()));
    }
    if let Some(path) = &ask.findings_out {
        let mut findings = summary::findings(&t, shown);
        // the hunt's own table: the one named, or the one kept with the first timeline
        // (read, never taken in or changed, by a table written from the command line)
        let read = super::hunttable::read_for(&ask.timelines[0], ask.hunt.as_deref(), &mut findings, false);
        if let Some((_, Err(e))) = read.spoken {
            return Err(e);
        }
        done.warnings_said.extend(read.notes.iter().map(|e| e.to_string()));
        put(path, summary::findings_csv(&findings).as_bytes(), out)?;
        done.said.push(format!("{} finding(s) written to {}", thousands(findings.len() as u64), path.display()));
    }

    if marking {
        if shown.is_empty() {
            return Err(AllyError::marks(ErrorCode::MarksNoRows, &ask.timelines[0], "no row passes the filters: nothing was marked"));
        }
        let limit = ask.mark_limit.unwrap_or(MARK_LIMIT);
        if shown.len() as u64 > limit {
            return Err(AllyError::marks(ErrorCode::MarksTooMany, &ask.timelines[0], format!("{} rows pass the filters and at most {} are marked in one go: narrow them, or raise --mark-limit. Nothing was marked", thousands(shown.len() as u64), thousands(limit))));
        }
        let mut by_file: HashMap<u16, Vec<Patch>> = HashMap::new();
        for &row in shown {
            let r = &t.rows[row as usize];
            by_file.entry(r.file).or_default().push(Patch { record: r.record, key: r.key, verdict: verdict.clone(), notes: note.clone() });
        }
        let mut files: Vec<_> = by_file.into_iter().collect();
        files.sort_by_key(|(f, _)| *f);
        for (file, patches) in files {
            let path = &t.files[file as usize].path;
            marks::write_marks(path, &patches)?;
            done.marked += patches.len() as u64;
            done.said.push(format!("{} row(s) marked in {}", thousands(patches.len() as u64), path.display()));
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::*;
    use super::*;

    fn ask(timeline: &Path) -> Ask {
        Ask { timelines: vec![timeline.to_path_buf()], ..Default::default() }
    }

    fn code(a: &Ask) -> ErrorCode {
        run(a, &mut Vec::new()).unwrap_err().code()
    }

    #[test]
    fn the_rows_that_pass_are_written_as_the_file_has_them() {
        let d = dir("filterout");
        for breaks in ["\n", "\r\n"] {
            let b = body(60, breaks);
            let p = write(&d, "t.csv", &b);
            let o = d.join("out").join("part.csv");
            let done = run(&Ask { filters: vec!["host=WS01 hunt=none".into()], from: Some("2026-11-03 00:10".into()), filter_out: Some(o.clone()), ..ask(&p) }, &mut Vec::new()).unwrap();
            assert_eq!((done.rows, done.passed), (60, 25));
            let got = std::fs::read_to_string(&o).unwrap();
            let want: Vec<&str> = b.split(breaks).enumerate().filter(|(i, _)| *i == 0 || (*i > 10 && (*i - 1) % 2 == 0)).map(|(_, l)| l).filter(|l| !l.is_empty()).collect();
            assert_eq!(got.lines().collect::<Vec<_>>(), want, "byte for byte the lines of the file, with \\n after each");
            // what was written is itself a timeline: read again it gives the same rows
            assert_eq!(read(std::slice::from_ref(&o)).rows.len(), 25);
        }
        // to the standard output
        let p = write(&d, "t.csv", &body(10, "\n"));
        let mut out = Vec::new();
        run(&Ask { filters: vec!["file0003".into()], filter_out: Some("-".into()), ..ask(&p) }, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.starts_with(CSV_HEADER) && text.contains("file0003"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_of_two_timelines_are_written_in_time_order() {
        let d = dir("filterout2");
        let mut a = format!("{}\n", CSV_HEADER);
        let mut b = a.clone();
        for m in [1, 3, 5] {
            a.push_str(&format!("{}\n", row(&format!("2026-11-03T10:0{m}:00Z"), "WS01", "", "m...", "mft", 1, "", "7", &format!("C:\\f{m}"), "", "", "")));
        }
        for m in [0, 2, 4] {
            b.push_str(&format!("{}\n", row(&format!("2026-11-03T10:0{m}:00Z"), "SRV01", "", "m...", "mft", 1, "", "7", &format!("C:\\f{m}"), "", "", "")));
        }
        let (pa, pb) = (write(&d, "a.csv", &a), write(&d, "b.csv", &b));
        let mut out = Vec::new();
        run(&Ask { timelines: vec![pa, pb], filters: vec!["-f5".into()], filter_out: Some("-".into()), ..Default::default() }, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let names: Vec<&str> = text.lines().skip(1).map(|l| l.split(',').nth(12).unwrap()).collect();
        assert_eq!(names, ["C:\\f0", "C:\\f1", "C:\\f2", "C:\\f3", "C:\\f4"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_are_marked_from_the_command_line() {
        let d = dir("markcli");
        let before = body(40, "\n");
        let p = write(&d, "t.csv", &before);
        let done = run(&Ask { filters: vec!["hunt=significant".into()], mark: Some("Confirmed".into()), note: Some("timestomped, see ticket 4".into()), ..ask(&p) }, &mut Vec::new()).unwrap();
        assert_eq!(done.marked, 4);
        let t = read(std::slice::from_ref(&p));
        for row in 0..40u32 {
            let m = t.mark(row);
            if row % 10 == 3 {
                assert_eq!((m.verdict.as_str(), m.notes.as_str()), ("confirmed", "timestomped, see ticket 4"), "row {row}");
            } else {
                assert!(m.is_empty(), "row {row} was not to be marked");
            }
        }
        // the verdict alone, on what is marked: the notes stay
        run(&Ask { filters: vec!["verdict=confirmed".into()], mark: Some("suspicious".into()), ..ask(&p) }, &mut Vec::new()).unwrap();
        let t = read(std::slice::from_ref(&p));
        assert_eq!(t.mark(3).verdict, "suspicious");
        assert_eq!(t.mark(3).notes, "timestomped, see ticket 4");
        // none takes the verdict off, an empty note the note: the file is as it was written
        run(&Ask { filters: vec!["verdict=marked".into()], mark: Some("none".into()), note: Some(String::new()), ..ask(&p) }, &mut Vec::new()).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn marking_with_no_filter_is_err_marks_no_filter_unless_mark_all() {
        let d = dir("nofilter");
        let p = write(&d, "t.csv", &body(5, "\n"));
        let a = Ask { mark: Some("benign".into()), ..ask(&p) };
        assert_eq!(code(&a), ErrorCode::MarksNoFilter);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), body(5, "\n"), "nothing was written");
        let done = run(&Ask { mark_all: true, ..a }, &mut Vec::new()).unwrap();
        assert_eq!(done.marked, 5);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn marking_rows_that_are_not_there_is_err_marks_no_rows() {
        let d = dir("norows");
        let p = write(&d, "t.csv", &body(5, "\n"));
        assert_eq!(code(&Ask { filters: vec!["host=NOBODY".into()], mark: Some("benign".into()), ..ask(&p) }), ErrorCode::MarksNoRows);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn marking_more_rows_than_the_limit_is_err_marks_too_many() {
        let d = dir("toomany");
        let p = write(&d, "t.csv", &body(50, "\n"));
        let a = Ask { filters: vec!["host=WS01".into()], note: Some("x".into()), mark_limit: Some(10), ..ask(&p) };
        assert_eq!(code(&a), ErrorCode::MarksTooMany);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), body(50, "\n"), "nothing was written");
        assert_eq!(run(&Ask { mark_limit: Some(25), ..a }, &mut Vec::new()).unwrap().marked, 25);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_limit_with_nothing_to_mark_is_err_marks_nothing_asked() {
        let d = dir("nothingasked");
        let p = write(&d, "t.csv", &body(5, "\n"));
        assert_eq!(code(&Ask { mark_all: true, ..ask(&p) }), ErrorCode::MarksNothingAsked);
        assert_eq!(code(&Ask { mark_limit: Some(5), ..ask(&p) }), ErrorCode::MarksNothingAsked);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_was_asked_is_checked_before_anything_is_read() {
        // the timeline does not exist, and the mistake in what was asked is said first
        let none = Path::new("/no/such/timeline.csv");
        assert_eq!(code(&Ask { mark: Some("guilty".into()), ..ask(none) }), ErrorCode::MarksBadVerdict);
        assert_eq!(code(&Ask { note: Some("a\nb".into()), ..ask(none) }), ErrorCode::MarksNoteLineBreak);
        assert_eq!(code(&Ask { filters: vec!["hots=x".into()], filter_out: Some("-".into()), ..ask(none) }), ErrorCode::FilterUnknownColumn);
        assert_eq!(code(&Ask { from: Some("soon".into()), ..ask(none) }), ErrorCode::FilterBadTime);
        assert_eq!(code(&Ask { density_out: Some("-".into()), density_bucket: Some("fortnight".into()), ..ask(none) }), ErrorCode::ExportBadBucket);
        assert_eq!(code(&Ask { folders_out: Some("-".into()), folders_depth: Some("deep".into()), ..ask(none) }), ErrorCode::ExportBadDepth);
        assert_eq!(code(&Ask { folders_out: Some("-".into()), folders_depth: Some("33".into()), ..ask(none) }), ErrorCode::ExportBadDepth);
        assert_eq!(code(&Ask { events: vec![",,,".into()], ..ask(none) }), ErrorCode::FilterBadEvent);
        assert_eq!(code(&ask(none)), ErrorCode::TableNotFound);
        assert_eq!(code(&Ask::default()), ErrorCode::TableNoneGiven);
    }

    #[test]
    fn an_output_that_is_one_of_the_inputs_is_err_export_over_input() {
        let d = dir("overinput");
        let p = write(&d, "t.csv", &body(5, "\n"));
        let same = d.join(".").join("t.csv");
        assert_eq!(code(&Ask { filter_out: Some(same.clone()), ..ask(&p) }), ErrorCode::ExportOverInput);
        assert_eq!(code(&Ask { folders_out: Some(same), ..ask(&p) }), ErrorCode::ExportOverInput);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), body(5, "\n"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_output_that_cannot_be_written_is_err_export_write() {
        let d = dir("exportwrite");
        let p = write(&d, "t.csv", &body(5, "\n"));
        // a folder where the file would go
        std::fs::create_dir(d.join("taken")).unwrap();
        for a in [Ask { filter_out: Some(d.join("taken")), ..ask(&p) }, Ask { density_out: Some(d.join("taken")), ..ask(&p) }, Ask { folders_out: Some(d.join("taken")), ..ask(&p) }, Ask { findings_out: Some(d.join("taken")), ..ask(&p) }] {
            let e = run(&a, &mut Vec::new()).unwrap_err();
            assert_eq!(e.code(), ErrorCode::ExportWriteFailed);
            assert!(e.to_string().contains("ERR_EXPORT_WRITE_16001"));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_summaries_are_written_of_the_rows_that_pass() {
        let d = dir("summaries");
        let p = write(&d, "t.csv", &body(120, "\n"));
        let a = Ask { filters: vec!["host=SRV01".into()], density_out: Some(d.join("density.csv")), density_bucket: Some("1h".into()), folders_out: Some(d.join("folders.csv")), folders_depth: Some("2".into()), findings_out: Some(d.join("findings.csv")), ..ask(&p) };
        let done = run(&a, &mut Vec::new()).unwrap();
        assert_eq!(done.passed, 60);
        let density = std::fs::read_to_string(d.join("density.csv")).unwrap();
        assert_eq!(density.lines().collect::<Vec<_>>(), [summary::DENSITY_HEADER, "2026-11-03T00:00:00Z,3600,30,12,12,12,12,15,12", "2026-11-03T01:00:00Z,3600,30,12,12,12,12,15,12"]);
        let folders = std::fs::read_to_string(d.join("folders.csv")).unwrap();
        assert_eq!(folders.lines().collect::<Vec<_>>(), [summary::FOLDERS_HEADER, "SRV01,C:\\Users\\alice,60,24,24,24,24,30,24,2026-11-03T00:01:00Z,2026-11-03T01:59:00Z"]);
        let findings = std::fs::read_to_string(d.join("findings.csv")).unwrap();
        assert_eq!(findings.lines().count(), 1 + 24, "one finding a flagged record of the rows that pass");
        assert!(findings.lines().nth(1).unwrap().starts_with("1,significant,87,SRV01,C,1003-128-1,"));
        assert_eq!(done.said.len(), 4);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_timeline_another_program_wrote_meanwhile_is_err_table_changed_on_disk() {
        let d = dir("changedexport");
        let p = write(&d, "t.csv", &body(20, "\n"));
        let t = read(std::slice::from_ref(&p));
        std::fs::write(&p, body(20, "\n").replace("file0004", "other")).unwrap();
        let e = filtered(&t, &[2, 4, 6], &mut Vec::new(), Path::new("-")).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableChangedOnDisk);
        std::fs::write(&p, body(3, "\n")).unwrap();
        assert_eq!(filtered(&t, &[2, 4, 6], &mut Vec::new(), Path::new("-")).unwrap_err().code(), ErrorCode::TableChangedOnDisk, "shorter than it was");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn warnings_of_the_read_come_back_with_what_was_done() {
        let d = dir("opswarn");
        let mut b = body(4, "\n");
        b.push_str("cut,short\n");
        let p = write(&d, "t.csv", &b);
        let done = run(&Ask { filter_out: Some("-".into()), ..ask(&p) }, &mut Vec::new()).unwrap();
        assert_eq!(done.warnings.len(), 1);
        assert_eq!(done.warnings[0].code, ErrorCode::TableRowColumns);
        assert_eq!(code(&Ask { filter_out: Some("-".into()), max_rows: Some(2), ..ask(&p) }), ErrorCode::TableTooLarge);
        let _ = std::fs::remove_dir_all(&d);
    }
}
