//! The hunt's own table (`--hunt-out`: every record the hunt tested, with its p-value and
//! its evidence), kept with the timeline it was worked out from.
//!
//! It can be worked out again from the evidence, so it is not a file of its own next to
//! the timeline: a run that writes a timeline with the hunt (`--investigation-from` and
//! `-o`) keeps it under the key `hunt` of the one file (`sheet::statefile`): inside
//! `BASE.allymacb` outside a case, in `cache/allymacb/` of the case inside one. It is kept
//! packed (`sheet::kepttable`), with the mark of the content of the timeline it is of.
//! `--hunt-out FILE` still writes it as a CSV, for whoever wants the file.
//!
//! The window reads the table named with `--ui-hunt`, or else the one kept, when it is of
//! the content read now. No other file is looked at: a `NAME.hunt.csv` next to `NAME.csv`
//! is a file like any other until it is named with `--ui-hunt`.

use std::path::{Path, PathBuf};

use super::kepttable::{self, Print, Unused};
use super::statefile;
use super::summary::{self, Finding};
use crate::error::{AllyError, ErrorCode, Result};

/// The key the table is kept under.
pub const KEY: &str = "hunt";

/// Keeps the table of the run that just wrote `timeline`. The content mark is read from
/// the timeline as it is on disk.
pub fn keep(timeline: &Path, csv: &str) -> Result<()> {
    let print = Print::of_file(timeline).map_err(|e| AllyError::state(ErrorCode::StateWrite, format!("{} cannot be read back to keep the hunt's table with it: {}", timeline.display(), e)))?;
    let record = kepttable::record(&print, timeline, csv).map_err(|e| AllyError::state(ErrorCode::StateWrite, format!("the hunt's table could not be packed: {e}")))?;
    statefile::set(timeline, KEY, record)?;
    Ok(())
}

/// Takes the table kept out: the run that wrote the timeline again had no hunt, so the one
/// kept is of another content.
pub fn forget(timeline: &Path) -> Result<()> {
    Ok(statefile::forget(timeline, &[KEY])?)
}

/// Where the table the window used came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum From {
    /// The file named with `--ui-hunt`.
    Named,
    /// The one kept with the timeline.
    Kept,
}

/// What reading the hunt's table for the window gave.
#[derive(Default)]
pub struct Read {
    /// How many findings the table spoke of, or why the one named could not be read. `None`
    /// when there is no table.
    pub spoken: Option<(From, Result<usize>)>,
    /// What to tell the analyst without stopping: a table kept that is of another content,
    /// one that does not read back.
    pub notes: Vec<AllyError>,
}

/// Reads the hunt's table for the window onto `findings`: the one named, or else the one
/// kept with the timeline. Nothing is written.
pub fn read_for(timeline: &Path, named: Option<&Path>, findings: &mut [Finding]) -> Read {
    let mut out = Read::default();
    if let Some(h) = named {
        out.spoken = Some((From::Named, summary::read_hunt_table(h, findings)));
        return out;
    }
    // the one kept, when it is of the content the timeline has now
    if let Some(record) = statefile::get(timeline, KEY) {
        let place = PathBuf::from(statefile::tables_place(timeline));
        match Print::of_file(timeline).map_err(|e| Unused::Unreadable(format!("the timeline cannot be read to check the hunt's table kept ({e})"))).and_then(|print| kepttable::text_for(&record, KEY, &print)) {
            Ok(text) => {
                out.spoken = Some((From::Kept, summary::read_hunt_from(&place, text.as_bytes(), findings)));
                return out;
            }
            Err(Unused::Stale(why)) => out.notes.push(AllyError::state(ErrorCode::StateStale, format!("{} ({}). Run the evidence again with --investigation-from to have it for this content", why, place.display()))),
            Err(Unused::Unreadable(why)) => out.notes.push(AllyError::state(ErrorCode::StateTable, format!("{} ({})", why, place.display()))),
        }
    }
    out
}

/// The text of the table kept for a timeline, as `--hunt-out` wrote it, for `--state-part
/// hunt-table`. An error when none is kept, or it is of another content.
pub fn text(timeline: &Path) -> Result<String> {
    let Some(record) = statefile::get(timeline, KEY) else {
        return Err(AllyError::state(ErrorCode::StatePart, format!("no hunt table is kept of {}: a run with --investigation-from and -o keeps one", timeline.display())));
    };
    let print = Print::of_file(timeline).map_err(|e| AllyError::state(ErrorCode::StateTable, format!("{} cannot be read: {}", timeline.display(), e)))?;
    kepttable::text_for(&record, KEY, &print).map_err(|e| match e {
        Unused::Stale(why) => AllyError::state(ErrorCode::StateStale, why),
        Unused::Unreadable(why) => AllyError::state(ErrorCode::StateTable, why),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::table::testing::{body, dir, read, write};

    /// A hunt table that speaks of the flagged records of `body(n)`: rows 3, 13, ... are
    /// `significant` and 7, 17, ... `candidate`.
    fn hunt_csv(n: usize) -> String {
        let mut s = format!("{}\n", crate::hunt::HUNT_HEADER);
        let mut rank = 0;
        for i in (0..n).filter(|i| i % 10 == 3 || i % 10 == 7) {
            rank += 1;
            s.push_str(&format!("{rank},{},0.0001,0.002,2026-11-03,2026-11-03T00:00:00Z,2026-11-03T00:00:00Z,C,file{i:04},,future,1,0,timestomp,why,\"evidence, of {i}\",,,meta={}-128-1,0.0001,87\n", if i % 10 == 3 { "yes" } else { "no" }, 1000 + i));
        }
        s
    }

    fn findings_of(p: &Path) -> Vec<Finding> {
        let t = read(&[p.to_path_buf()]);
        summary::findings(&t, &t.flagged)
    }

    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn a_run_keeps_the_table_and_the_window_reads_it_back() {
        let d = dir("hunt_keep");
        let p = write(&d, "WS01.csv", &body(40, "\n"));
        let mut f = findings_of(&p);
        assert_eq!(f.len(), 8);
        // nothing kept, nothing beside: no table
        let r = read_for(&p, None, &mut f);
        assert!(r.spoken.is_none() && r.notes.is_empty());
        assert_eq!(names(&d), ["WS01.csv"], "reading makes no file");
        keep(&p, &hunt_csv(40)).unwrap();
        assert_eq!(names(&d), ["WS01.allymacb", "WS01.csv"]);
        let r = read_for(&p, None, &mut f);
        assert!(matches!(r.spoken, Some((From::Kept, Ok(8)))), "{:?}", r.spoken.map(|s| s.1.map_err(|e| e.to_string())));
        assert!(f.iter().all(|x| x.tested.as_ref().is_some_and(|t| t.p == "0.0001" && t.evidence.starts_with("evidence, of "))));
        assert_eq!(text(&p).unwrap(), hunt_csv(40));
        // a mark written into the timeline leaves the table usable
        let (record, key) = {
            let t = read(std::slice::from_ref(&p));
            (t.rows[3].record, t.rows[3].key)
        };
        crate::sheet::marks::write_marks(&p, &[crate::sheet::marks::Patch { record, key, verdict: Some("confirmed".into()), notes: Some("seen".into()) }]).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("confirmed"));
        assert!(matches!(read_for(&p, None, &mut findings_of(&p)).spoken, Some((From::Kept, Ok(8)))));
        // the timeline written again with other rows: the table is of another content
        std::fs::write(&p, body(50, "\n")).unwrap();
        let mut f = findings_of(&p);
        let r = read_for(&p, None, &mut f);
        assert!(r.spoken.is_none());
        assert_eq!(r.notes.len(), 1);
        assert!(r.notes[0].code() == ErrorCode::StateStale && r.notes[0].to_string().contains("40 rows then, 50 now"), "{}", r.notes[0]);
        assert_eq!(text(&p).unwrap_err().code(), ErrorCode::StateStale);
        // a run without the hunt forgets it
        forget(&p).unwrap();
        assert!(read_for(&p, None, &mut f).notes.is_empty());
        assert_eq!(text(&p).unwrap_err().code(), ErrorCode::StatePart);
        // a table that was cut says so and is not used
        keep(&p, &hunt_csv(50)).unwrap();
        let home = statefile::home_of(&p).file;
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&home).unwrap()).unwrap();
        v["hunt"]["table"] = serde_json::json!("AAAA");
        std::fs::write(&home, v.to_string()).unwrap();
        let r = read_for(&p, None, &mut f);
        assert!(r.spoken.is_none() && r.notes[0].code() == ErrorCode::StateTable, "{}", r.notes[0]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_table_named_is_the_one_read_whatever_is_kept() {
        let d = dir("hunt_named");
        let p = write(&d, "WS01.csv", &body(40, "\n"));
        keep(&p, &hunt_csv(40)).unwrap();
        let named = write(&d, "mine.csv", &hunt_csv(10));
        let mut f = findings_of(&p);
        assert!(matches!(read_for(&p, Some(&named), &mut f).spoken, Some((From::Named, Ok(2)))));
        let bad = write(&d, "bad.csv", "not,a,hunt\n");
        let r = read_for(&p, Some(&bad), &mut f);
        assert!(matches!(&r.spoken, Some((From::Named, Err(e))) if e.code() == ErrorCode::HuntTableInvalid));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_table_beside_the_timeline_is_not_looked_at_until_it_is_named() {
        let d = dir("hunt_beside");
        let p = write(&d, "WS01.csv", &body(40, "\n"));
        let beside = write(&d, "WS01.hunt.csv", &hunt_csv(40));
        let mut f = findings_of(&p);
        let r = read_for(&p, None, &mut f);
        assert!(r.spoken.is_none() && r.notes.is_empty());
        assert!(f.iter().all(|x| x.tested.is_none()));
        assert_eq!(text(&p).unwrap_err().code(), ErrorCode::StatePart);
        assert_eq!(names(&d), ["WS01.csv", "WS01.hunt.csv"], "nothing made, nothing removed");
        assert_eq!(std::fs::read_to_string(&beside).unwrap(), hunt_csv(40));
        // named, it is the table read: an output the analyst names is theirs to give back
        assert!(matches!(read_for(&p, Some(&beside), &mut f).spoken, Some((From::Named, Ok(8)))));
        assert_eq!(names(&d), ["WS01.csv", "WS01.hunt.csv"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn inside_a_case_the_table_goes_to_the_cache_of_the_case() {
        let d = dir("hunt_case");
        std::fs::write(d.join("case.json"), "{}").unwrap();
        let tool = d.join("processed").join("WS01").join("allymacb");
        std::fs::create_dir_all(&tool).unwrap();
        let p = write(&tool, "WS01.csv", &body(40, "\n"));
        let beside = write(&tool, "WS01.hunt.csv", &hunt_csv(40));
        let mut f = findings_of(&p);
        let r = read_for(&p, None, &mut f);
        assert!(r.spoken.is_none() && r.notes.is_empty(), "a table next to the timeline is not looked at");
        assert!(!d.join("cache").exists() && !d.join("case.agentc00pr").exists());
        keep(&p, &hunt_csv(40)).unwrap();
        assert_eq!(names(&tool), ["WS01.csv", "WS01.hunt.csv"], "next to the timeline: nothing made");
        assert_eq!(std::fs::read_to_string(&beside).unwrap(), hunt_csv(40));
        let cache = d.join("cache").join("allymacb").join("processed").join("WS01").join("allymacb").join("WS01.csv.json");
        assert!(cache.is_file());
        // only a table is kept of this timeline: the file of the case has nothing to hold
        assert!(!d.join("case.agentc00pr").exists() || !std::fs::read_to_string(d.join("case.agentc00pr")).unwrap().contains("\"table\""));
        assert!(matches!(read_for(&p, None, &mut f).spoken, Some((From::Kept, Ok(8)))));
        // the cache deleted: no table, and no complaint
        std::fs::remove_dir_all(d.join("cache")).unwrap();
        let r = read_for(&p, None, &mut f);
        assert!(r.spoken.is_none() && r.notes.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
