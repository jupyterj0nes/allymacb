//! The analyst's verdict and note, written into the timeline they are about: the last two
//! of its 19 columns. The file is copied record by record as it is, byte for byte, and only
//! the two cells of the records named change. It is written beside the timeline first and
//! then put in its place, so a write that fails leaves the timeline as it was; and a record
//! is only written when it is still the row it was when the timeline was read, so a mark
//! never lands on another row.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::records::{split, Records};
use super::table::{event_columns, key_of, NOTE_MAX, VERDICTS};
use crate::error::{AllyError, ErrorCode, Result};
use crate::timeline::CSV_COLUMNS;

/// A mark to write into a timeline file: on which record, and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    /// The place of the record in the file: the header is 0, blank lines are not counted.
    pub record: u32,
    /// The number the row is known by; the record must still have it.
    pub key: u64,
    /// The verdict to write; `None` leaves the one the file has.
    pub verdict: Option<String>,
    /// The note to write; `None` leaves the one the file has.
    pub notes: Option<String>,
}

/// A verdict as given (`--mark`, a key of the window): one of the three, in any case, or
/// `none` (or nothing) to take it off.
pub fn verdict(word: &str) -> Result<String> {
    let w = word.trim().to_ascii_lowercase();
    if w.is_empty() || w == "none" {
        return Ok(String::new());
    }
    if VERDICTS.contains(&w.as_str()) {
        return Ok(w);
    }
    Err(AllyError::marks(ErrorCode::MarksBadVerdict, Path::new(word), format!("`{word}` is not a verdict: {}, or none to take it off", VERDICTS.join(", "))))
}

/// A note as given on the command line: one line, of [`NOTE_MAX`] characters at most.
pub fn note(text: &str) -> Result<String> {
    let short: String = text.chars().take(40).collect();
    if text.contains(['\n', '\r']) {
        return Err(AllyError::marks(ErrorCode::MarksNoteLineBreak, Path::new(&short), "a note is one line of the CSV: it cannot have a line break"));
    }
    let n = text.chars().count();
    if n > NOTE_MAX {
        return Err(AllyError::marks(ErrorCode::MarksNoteTooLong, Path::new(&short), format!("a note of {n} characters; the longest is {NOTE_MAX}")));
    }
    Ok(text.trim().to_string())
}

/// A note as typed in the window: its line breaks become spaces and what is past
/// [`NOTE_MAX`] characters is left out, so nothing typed makes the save fail.
pub fn note_typed(text: &str) -> String {
    // a line break is one space, whichever way it was written
    let one_line: String = text.replace("\r\n", "\n").chars().map(|c| if c == '\n' || c == '\r' { ' ' } else { c }).take(NOTE_MAX).collect();
    one_line.trim().to_string()
}

/// A name beside `path` for a file written first and then put in its place. No two
/// programs, and no two writes of one, make the same name.
pub fn temp_beside(path: &Path, what: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    path.with_file_name(format!("{}.{}-{}-{}-{:x}", name, what, std::process::id(), n, nanos))
}

/// A record with its verdict and its note set: every other byte as it was.
fn patched(rec: &[u8], fields: &[(usize, usize)], p: &Patch, out: &mut Vec<u8>) {
    fn quoted(s: &str, out: &mut Vec<u8>) {
        if s.is_empty() {
            return;
        }
        out.push(b'"');
        for b in s.bytes() {
            if b == b'"' {
                out.push(b'"');
            }
            out.push(b);
        }
        out.push(b'"');
    }
    out.clear();
    let (v, n) = (CSV_COLUMNS - 2, CSV_COLUMNS - 1);
    out.extend_from_slice(&rec[..fields[v].0]);
    match &p.verdict {
        Some(verdict) => quoted(verdict, out),
        None => out.extend_from_slice(&rec[fields[v].0..fields[v].1]),
    }
    out.push(b',');
    match &p.notes {
        Some(notes) => quoted(notes, out),
        None => out.extend_from_slice(&rec[fields[n].0..fields[n].1]),
    }
    // what follows the nineteenth column is not allymacb's: it stays
    out.extend_from_slice(&rec[fields[n].1..]);
}

const CHANGED: &str = "the file is not as it was when it was read (another program wrote it): nothing was written. Open it again; the marks made here are kept and written then";

/// Writes marks into a timeline file. Nothing is written when any record named is no longer
/// the row it was.
pub fn write_marks(path: &Path, patches: &[Patch]) -> Result<()> {
    if patches.is_empty() {
        return Ok(());
    }
    let mut todo: Vec<&Patch> = patches.iter().collect();
    // the last word on a record is the one written
    todo.reverse();
    todo.sort_by_key(|p| p.record);
    todo.dedup_by_key(|p| p.record);
    let tmp = temp_beside(path, "saving");
    let failed = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => AllyError::marks(ErrorCode::MarksReadOnly, path, format!("the timeline or its folder cannot be written to ({e}): the marks are not saved")),
        _ => AllyError::marks(ErrorCode::MarksSaveFailed, path, format!("the marks could not be written ({e}); the timeline is as it was")),
    };
    let changed = || AllyError::marks(ErrorCode::MarksFileChanged, path, CHANGED);
    let write = || -> Result<()> {
        let src = std::fs::File::open(path).map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { changed() } else { failed(e) })?;
        let mut recs = Records::new(src);
        let mut w = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp).map_err(failed)?);
        let mut fields = Vec::new();
        let mut out = Vec::new();
        let (mut record, mut next) = (0u64, 0usize);
        while let Some((rec, breaks)) = recs.next().map_err(failed)? {
            if !rec.is_empty() {
                if todo.get(next).is_some_and(|p| p.record as u64 == record) {
                    split(rec, &mut fields);
                    if fields.len() < CSV_COLUMNS || key_of(event_columns(rec, &fields)) != todo[next].key {
                        return Err(changed());
                    }
                    patched(rec, &fields, todo[next], &mut out);
                    w.write_all(&out).map_err(failed)?;
                    next += 1;
                } else {
                    w.write_all(rec).map_err(failed)?;
                }
                record += 1;
            }
            w.write_all(breaks).map_err(failed)?;
        }
        if next < todo.len() {
            return Err(changed());
        }
        w.into_inner().map_err(|e| failed(e.into_error()))?.sync_data().map_err(failed)?;
        drop(recs);
        // the timeline keeps who may read it
        if let Ok(meta) = std::fs::metadata(path) {
            let _ = std::fs::set_permissions(&tmp, meta.permissions());
        }
        std::fs::rename(&tmp, path).map_err(failed)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::*;
    use super::super::table::{Col, Mark};
    use super::*;

    fn patch(t: &super::super::table::Table, row: u32, verdict: Option<&str>, notes: Option<&str>) -> Patch {
        let r = &t.rows[row as usize];
        Patch { record: r.record, key: r.key, verdict: verdict.map(str::to_string), notes: notes.map(str::to_string) }
    }

    #[test]
    fn marks_land_on_their_rows_and_every_other_byte_stays() {
        let d = dir("marks");
        for breaks in ["\n", "\r\n"] {
            let before = body(30, breaks);
            let p = write(&d, "t.csv", &before);
            let t = read(std::slice::from_ref(&p));
            write_marks(&p, &[patch(&t, 4, Some("confirmed"), Some("the dropper, see \"stage 1\", twice")), patch(&t, 17, Some("benign"), None), patch(&t, 29, None, Some("=cmd|x"))]).unwrap();
            let after = std::fs::read_to_string(&p).unwrap();
            let (b, a): (Vec<&str>, Vec<&str>) = (before.split(breaks).collect(), after.split(breaks).collect());
            assert_eq!(b.len(), a.len());
            for (i, (x, y)) in b.iter().zip(&a).enumerate() {
                match i {
                    5 => assert_eq!(*y, format!("{},\"confirmed\",\"the dropper, see \"\"stage 1\"\", twice\"", x.strip_suffix(",,").unwrap())),
                    18 => assert_eq!(*y, format!("{},\"benign\",", x.strip_suffix(",,").unwrap())),
                    30 => assert_eq!(*y, format!("{},,\"=cmd|x\"", x.strip_suffix(",,").unwrap())),
                    _ => assert_eq!(x, y, "line {i} is not to change"),
                }
            }
            // read again, the marks are on the same rows and the rows are the same rows
            let again = read(std::slice::from_ref(&p));
            assert_eq!(again.mark(4), Mark { verdict: "confirmed".into(), notes: "the dropper, see \"stage 1\", twice".into() });
            assert_eq!(again.mark(17), Mark { verdict: "benign".into(), notes: String::new() });
            assert_eq!(again.mark(29), Mark { verdict: String::new(), notes: "=cmd|x".into() });
            assert_eq!(again.marked(), 3);
            for i in 0..30 {
                assert_eq!(again.rows[i].key, t.rows[i].key, "a mark is no part of what a row is known by");
            }
            // the verdict alone changes: the note stays; then both are taken off
            write_marks(&p, &[patch(&again, 4, Some("suspicious"), None)]).unwrap();
            assert_eq!(read(std::slice::from_ref(&p)).mark(4), Mark { verdict: "suspicious".into(), notes: "the dropper, see \"stage 1\", twice".into() });
            write_marks(&p, &[patch(&again, 4, Some(""), Some("")), patch(&again, 17, Some(""), None), patch(&again, 29, None, Some(""))]).unwrap();
            assert_eq!(std::fs::read_to_string(&p).unwrap(), before, "with the marks off the file is byte for byte the one written");
        }
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing is left beside the timeline");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_last_word_on_a_row_is_the_one_written() {
        let d = dir("lastword");
        let p = write(&d, "t.csv", &body(5, "\n"));
        let t = read(std::slice::from_ref(&p));
        write_marks(&p, &[patch(&t, 2, Some("benign"), Some("first")), patch(&t, 2, Some("confirmed"), Some("second"))]).unwrap();
        assert_eq!(read(std::slice::from_ref(&p)).mark(2), Mark { verdict: "confirmed".into(), notes: "second".into() });
        write_marks(&p, &[]).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_another_program_wrote_is_err_marks_file_changed_and_is_left_alone() {
        let d = dir("changed");
        let p = write(&d, "t.csv", &body(10, "\n"));
        let t = read(std::slice::from_ref(&p));
        // a row was put before the one to mark: the record at its place is another row
        let other = body(10, "\n").replacen("file0000", "inserted", 1);
        std::fs::write(&p, &other).unwrap();
        let e = write_marks(&p, &[patch(&t, 0, Some("confirmed"), None)]).unwrap_err();
        assert_eq!(e.code(), ErrorCode::MarksFileChanged);
        assert!(e.to_string().contains("ERR_MARKS_FILE_CHANGED_13004"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), other, "nothing was written");
        // the file is shorter than it was: the record is not there at all
        std::fs::write(&p, body(3, "\n")).unwrap();
        assert_eq!(write_marks(&p, &[patch(&t, 8, Some("confirmed"), None)]).unwrap_err().code(), ErrorCode::MarksFileChanged);
        // one good and one bad: neither is written
        let e = write_marks(&p, &[patch(&t, 1, Some("benign"), None), patch(&t, 8, Some("confirmed"), None)]).unwrap_err();
        assert_eq!(e.code(), ErrorCode::MarksFileChanged);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), body(3, "\n"));
        // the file is gone
        std::fs::remove_file(&p).unwrap();
        assert_eq!(write_marks(&p, &[patch(&t, 1, Some("benign"), None)]).unwrap_err().code(), ErrorCode::MarksFileChanged);
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "no half-written file is left");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_written_is_err_marks_read_only() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("readonly");
        let p = write(&d, "t.csv", &body(5, "\n"));
        let t = read(std::slice::from_ref(&p));
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        // root writes anywhere: the test says nothing there
        if std::fs::File::create(d.join("probe")).is_err() {
            let e = write_marks(&p, &[patch(&t, 1, Some("benign"), None)]).unwrap_err();
            assert_eq!(e.code(), ErrorCode::MarksReadOnly);
            assert_eq!(std::fs::read_to_string(&p).unwrap(), body(5, "\n"));
        }
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_write_that_fails_is_err_marks_save_failed() {
        let d = dir("savefailed");
        let p = write(&d, "t.csv", &body(5, "\n"));
        let t = read(std::slice::from_ref(&p));
        // where the timeline was there is now a folder: it cannot be read as a file
        std::fs::remove_file(&p).unwrap();
        std::fs::create_dir(&p).unwrap();
        let e = write_marks(&p, &[patch(&t, 1, Some("benign"), None)]).unwrap_err();
        assert_eq!(e.code(), ErrorCode::MarksSaveFailed, "{e}");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "the file written beside it is removed");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_word_that_is_no_verdict_is_err_marks_bad_verdict() {
        assert_eq!(verdict("confirmed").unwrap(), "confirmed");
        assert_eq!(verdict(" Suspicious ").unwrap(), "suspicious");
        assert_eq!(verdict("none").unwrap(), "");
        assert_eq!(verdict("").unwrap(), "");
        let e = verdict("guilty").unwrap_err();
        assert_eq!(e.code(), ErrorCode::MarksBadVerdict);
        assert!(e.to_string().contains("confirmed, suspicious, benign"));
    }

    #[test]
    fn a_note_too_long_is_err_marks_note_too_long_and_one_with_a_line_break_err_marks_note_line_break() {
        assert_eq!(note("  seen in the proxy logs too ").unwrap(), "seen in the proxy logs too");
        assert_eq!(note(&"x".repeat(NOTE_MAX)).unwrap().len(), NOTE_MAX);
        assert_eq!(note(&"x".repeat(NOTE_MAX + 1)).unwrap_err().code(), ErrorCode::MarksNoteTooLong);
        assert_eq!(note("two\nlines").unwrap_err().code(), ErrorCode::MarksNoteLineBreak);
        assert_eq!(note("a\rb").unwrap_err().code(), ErrorCode::MarksNoteLineBreak);
        // typed in the window nothing fails: it is made to fit
        assert_eq!(note_typed(" two\nlines\r\n"), "two lines");
        assert_eq!(note_typed(&"ñ".repeat(NOTE_MAX + 50)).chars().count(), NOTE_MAX);
    }

    #[test]
    fn rows_alike_in_everything_are_told_apart_by_their_place() {
        let d = dir("twins");
        let line = row("2026-11-03T10:00:00Z", "WS01", "", "m...", "mft", 1, "", "7", "C:\\twin", "", "", "");
        let p = write(&d, "t.csv", &format!("{}\n{line}\n{line}\n{line}\n", crate::timeline::CSV_HEADER));
        let t = read(std::slice::from_ref(&p));
        assert_eq!(t.rows[0].key, t.rows[2].key);
        write_marks(&p, &[patch(&t, 1, Some("confirmed"), Some("the middle one"))]).unwrap();
        let again = read(std::slice::from_ref(&p));
        assert!(again.mark(0).is_empty() && again.mark(2).is_empty());
        assert_eq!(again.cell(1, Col::Verdict), "confirmed");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn columns_another_program_added_after_the_nineteenth_stay() {
        let d = dir("extra");
        let line = row("2026-11-03T10:00:00Z", "WS01", "", "m...", "mft", 1, "", "7", "C:\\x", "", "", "");
        let p = write(&d, "t.csv", &format!("{}\n{line},kept,\"also, kept\"\n", crate::timeline::CSV_HEADER));
        let t = read(std::slice::from_ref(&p));
        write_marks(&p, &[patch(&t, 0, Some("benign"), Some("n"))]).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().ends_with(",\"benign\",\"n\",kept,\"also, kept\"\n"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn the_timeline_keeps_who_may_read_it() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("perms");
        let p = write(&d, "t.csv", &body(3, "\n"));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).unwrap();
        let t = read(std::slice::from_ref(&p));
        write_marks(&p, &[patch(&t, 1, Some("benign"), None)]).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_dir_all(&d);
    }
}
