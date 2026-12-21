//! The window and the tables of a timeline, through the binary: what a person or an agent
//! types, what comes back on standard output and standard error, and the exit code.
//! agentc00pr is a shell script that records what it was called with.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use allymacb::error::{ErrorCode, TABLE_CODES};

const HEADER: &str = "time_created,host,action,type,source,uid,gid,volume,size,mode,deleted,meta,file_name,evidence,hunt,hunt_score,hunt_why,verdict,notes";

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("allymacb_window_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The row `i` of the timelines of these tests: a minute after the one before, on two
/// hosts; rows 3, 13, 23... are `significant`, 7, 17... `candidate`.
fn line(i: usize) -> String {
    let host = if i % 2 == 0 { "WS01" } else { "SRV01" };
    let (hunt, score, why) = match i % 10 {
        3 => ("significant", "87", "rule future (high): a timestamp more than a day after the timeline was built"),
        7 => ("candidate", "41", "\"created at a whole second, modified earlier\""),
        _ => ("", "", ""),
    };
    let typ = ["m...", ".a..", "..c.", "...b", "macb"][i % 5];
    let folder = if i % 4 == 0 { "C:\\Windows\\Tasks" } else { "C:\\Users\\alice\\AppData\\Local\\Temp" };
    let ext = if i % 3 == 0 { "exe" } else { "txt" };
    let deleted = if i % 4 == 1 { "unallocated" } else { "" };
    format!("2026-11-03T{:02}:{:02}:00Z,{host},,{typ},mft,0,0,C:,{},-rw-r--r--,{deleted},{}-128-1,{folder}\\file{i:04}.{ext},disk.E01:p2,{hunt},{score},{why},,", i / 60, i % 60, 100 + i, 1000 + i)
}

fn timeline(dir: &Path, name: &str, rows: usize) -> PathBuf {
    let mut s = String::from(HEADER);
    s.push('\n');
    for i in 0..rows {
        s.push_str(&line(i));
        s.push('\n');
    }
    let p = dir.join(name);
    std::fs::write(&p, s).unwrap();
    p
}

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_allymacb"));
    // nothing of the machine the tests run on decides where agentc00pr is
    c.env_remove("AGENTC00PR_EXE").env_remove("AGENTC00PR_CASE");
    c
}

fn run(args: &[&str]) -> Output {
    bin().args(args).output().expect("allymacb runs")
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

/// A run that must be refused: its exit code and the code it says.
fn refused(args: &[&str], exit: i32, code: ErrorCode) -> String {
    let o = run(args);
    let said = err(&o);
    assert_eq!(o.status.code(), Some(exit), "{args:?}\n{said}");
    assert!(said.contains(&format!("[{}]", code.as_str())), "{args:?}: expected {} in\n{said}", code.as_str());
    assert!(out(&o).is_empty(), "{args:?}: nothing on standard output when refused");
    said
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// The verdict and note of each row of a timeline of these tests (no field of theirs
/// before the last two holds a quote but the `why` of the candidates).
fn marks(p: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| {
            // the last two fields: a note has no comma in these tests
            let mut parts = l.rsplitn(3, ',');
            let note = parts.next().unwrap().trim_matches('"').to_string();
            let verdict = parts.next().unwrap().trim_matches('"').to_string();
            (verdict, note)
        })
        .collect()
}

// ------------------------------------------------------------------ the help

#[test]
fn the_help_explains_every_option_of_the_window_and_of_the_tables() {
    let o = run(&["--help"]);
    assert!(o.status.success());
    let help = out(&o);
    for option in [
        "--ui", "--ui-timeline", "--ui-hunt", "--ui-view", "--ui-from", "--ui-to", "--ui-filter", "--ui-event", "--ui-events-file", "--ui-row", "--ui-columns", "--ui-newest-first", "--ui-agentc00pr", "--ui-keys", "--ui-renderer", "--ui-shot", "--ui-shot-after", "--ui-shot-scale", "--ui-shot-size",
        "--ui-max-rows", "--filter-out", "--density-out", "--density-bucket", "--folders-out", "--folders-depth", "--findings-out", "--mark", "--note", "--mark-all", "--mark-limit", "--to-agentc00pr", "--agentc00pr-name",
    ] {
        let at = help.find(&format!("      {option} ")).or_else(|| help.find(&format!("      {option}\n"))).unwrap_or_else(|| panic!("--help does not list {option}"));
        // what follows the option, up to the next one, says what it does in words
        let rest = &help[at + option.len() + 6..];
        let end = rest.find("\n      --").unwrap_or(rest.len());
        let words = rest[..end].split_whitespace().count();
        assert!(words >= 8, "--help says too little of {option}: {:?}", &rest[..end]);
    }
    // what an agent needs to write a filter without reading anything else
    for said in ["column:text", "column=text", "size>10k", "macb:mb", "hunt=flagged", "deleted=yes|no", "verdict=marked", "TIME,UID,VOLUME,HOST,ACTION,FILE_NAME", "confirmed", "suspicious", "benign", "glow", "software", "picture", "AGENTC00PR_EXE", "docs/window.md"] {
        assert!(help.contains(said), "--help does not say `{said}`");
    }
    assert!(help.contains("Window:") && help.contains("Tables of a timeline (no window):"), "the options are under their headings");
    // the options allymacb always had are still there
    for option in ["--file", "--dir", "--usn", "--output", "--carve", "--investigation-from", "--hunt-out", "--threads"] {
        assert!(help.contains(option), "{option}");
    }
}

#[test]
fn the_short_help_lists_them_too() {
    let o = run(&["-h"]);
    assert!(o.status.success());
    let help = out(&o);
    for option in ["--ui", "--ui-timeline", "--filter-out", "--mark", "--to-agentc00pr"] {
        assert!(help.contains(option), "{option}");
    }
}

// ------------------------------------------------------------------ rows out

#[test]
fn filter_out_writes_the_rows_that_pass_byte_for_byte() {
    let d = dir("filter_out");
    let t = timeline(&d, "t.csv", 120);
    let o = run(&["--ui-timeline", s(&t), "--ui-filter", "hunt=flagged .txt", "--filter-out", s(&d.join("out.csv"))]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).is_empty());
    let expected: Vec<String> = (0..120).filter(|i| matches!(i % 10, 3 | 7) && i % 3 != 0).map(line).collect();
    let got = std::fs::read_to_string(d.join("out.csv")).unwrap();
    assert_eq!(got, format!("{HEADER}\n{}\n", expected.join("\n")));
    assert!(err(&o).contains(&format!("{} of 120 row(s) pass", expected.len())), "{}", err(&o));
    // the timeline itself was not touched
    assert_eq!(std::fs::read_to_string(&t).unwrap().lines().count(), 121);
}

#[test]
fn filter_out_to_standard_output_is_the_csv_and_nothing_else() {
    let d = dir("filter_stdout");
    let t = timeline(&d, "t.csv", 60);
    let o = run(&["--ui-timeline", s(&t), "--ui-from", "2026-11-03 00:10", "--ui-to", "2026-11-03 00:14", "--filter-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), format!("{HEADER}\n{}\n", (10..15).map(line).collect::<Vec<_>>().join("\n")));
    // quiet: nothing on standard error either
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "file0007", "--filter-out", "-"]);
    assert!(o.status.success());
    assert_eq!(out(&o), format!("{HEADER}\n{}\n", line(7)));
    assert!(err(&o).is_empty(), "{}", err(&o));
}

#[test]
fn every_kind_of_term_narrows_the_rows_as_the_help_says() {
    let d = dir("terms");
    let t = timeline(&d, "t.csv", 200);
    let count = |filter: &[&str]| {
        let mut args = vec!["-q", "--ui-timeline", s(&t), "--filter-out", "-"];
        for f in filter {
            args.push("--ui-filter");
            args.push(f);
        }
        let o = run(&args);
        assert!(o.status.success(), "{filter:?}: {}", err(&o));
        out(&o).lines().count() - 1
    };
    let rows = |keep: &dyn Fn(usize) -> bool| (0..200).filter(|i| keep(*i)).count();
    assert_eq!(count(&[]), 200);
    assert_eq!(count(&["tasks"]), rows(&|i| i % 4 == 0));
    assert_eq!(count(&["host=SRV01"]), 100);
    assert_eq!(count(&["host:srv"]), 100);
    assert_eq!(count(&["host!=SRV01"]), 100);
    assert_eq!(count(&["-host=SRV01"]), 100);
    assert_eq!(count(&["host=WS01|SRV01"]), 200);
    assert_eq!(count(&["-path:temp"]), rows(&|i| i % 4 == 0));
    assert_eq!(count(&["path:\"\\Local\\Temp\""]), rows(&|i| i % 4 != 0));
    assert_eq!(count(&["size>=250"]), 50);
    assert_eq!(count(&["size<110"]), 10);
    assert_eq!(count(&["size=100"]), 1);
    assert_eq!(count(&["hunt_score>=50"]), 20);
    assert_eq!(count(&["score<50"]), 20);
    assert_eq!(count(&["macb:b"]), 80);
    assert_eq!(count(&["macb:ma"]), 120);
    assert_eq!(count(&["type=macb"]), 40);
    assert_eq!(count(&["hunt=flagged"]), 40);
    assert_eq!(count(&["hunt=significant"]), 20);
    assert_eq!(count(&["hunt=none"]), 160);
    assert_eq!(count(&["deleted=yes"]), 50);
    assert_eq!(count(&["deleted=no"]), 150);
    assert_eq!(count(&["deleted=unallocated"]), 50);
    assert_eq!(count(&["verdict=marked"]), 0);
    assert_eq!(count(&["verdict=unmarked"]), 200);
    assert_eq!(count(&["why:\"rule future\""]), 20);
    assert_eq!(count(&["meta=1042-128-1"]), 1);
    assert_eq!(count(&["volume=C:"]), 200);
    assert_eq!(count(&["evidence:e01"]), 200);
    // several terms and several filters are all asked
    assert_eq!(count(&["host=SRV01 hunt=flagged"]), 40);
    assert_eq!(count(&["host=SRV01", "hunt=significant", ".exe"]), rows(&|i| i % 10 == 3 && i % 3 == 0));
}

#[test]
fn rows_named_as_agentc00pr_names_them_are_the_ones_written() {
    let d = dir("events");
    let t = timeline(&d, "t.csv", 60);
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-event", "2026-11-03 00:07:00,0,C:,SRV01,,C:\\Users\\alice\\AppData\\Local\\Temp\\file0007.txt", "--ui-event", "2026-11-03 00:20:00,,,,,", "--filter-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), format!("{HEADER}\n{}\n{}\n", line(7), line(20)));
    // the same from a file, with a comment and an empty line
    let f = d.join("rows.txt");
    std::fs::write(&f, "# rows picked in agentc00pr\n\n2026-11-03 00:07:00,0,C:,SRV01,,\n,,,,,C:\\Windows\\Tasks\\file0020.txt\n").unwrap();
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-events-file", s(&f), "--filter-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), format!("{HEADER}\n{}\n{}\n", line(7), line(20)));
}

#[test]
fn two_timelines_are_written_as_one_in_time_order() {
    let d = dir("two");
    let a = timeline(&d, "a.csv", 10);
    let later = format!("{HEADER}\n2026-11-03T00:04:30Z,WS02,,m...,mft,0,0,C:,5,-rw-r--r--,,77-128-1,C:\\between.txt,disk.E01:p2,,,,,\n");
    let b = d.join("b.csv");
    std::fs::write(&b, later).unwrap();
    let o = run(&["-q", "--ui-timeline", s(&a), "--ui-timeline", s(&b), "--filter-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    let got = out(&o);
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines.len(), 12);
    assert!(lines[6].contains("C:\\between.txt"), "{}", lines[6]);
}

// ------------------------------------------------------------------ the three summaries

#[test]
fn density_out_counts_the_rows_over_time() {
    let d = dir("density");
    let t = timeline(&d, "t.csv", 120);
    let o = run(&["-q", "--ui-timeline", s(&t), "--density-out", "-", "--density-bucket", "30m"]);
    assert!(o.status.success(), "{}", err(&o));
    let got = out(&o);
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines[0], "bucket_start_utc,bucket_seconds,rows,m,a,c,b,deleted,flagged");
    assert_eq!(lines.len(), 5, "{got}");
    assert!(lines[1].starts_with("2026-11-03T00:00:00Z,1800,30,"), "{}", lines[1]);
    let total: u64 = lines[1..].iter().map(|l| l.split(',').nth(2).unwrap().parse::<u64>().unwrap()).sum();
    assert_eq!(total, 120);
    let flagged: u64 = lines[1..].iter().map(|l| l.split(',').nth(8).unwrap().parse::<u64>().unwrap()).sum();
    assert_eq!(flagged, 24);
    // narrowed by a filter, and by itself when no bucket is given
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "hunt=flagged", "--density-out", s(&d.join("density.csv"))]);
    assert!(o.status.success(), "{}", err(&o));
    let got = std::fs::read_to_string(d.join("density.csv")).unwrap();
    let total: u64 = got.lines().skip(1).map(|l| l.split(',').nth(2).unwrap().parse::<u64>().unwrap()).sum();
    assert_eq!(total, 24);
}

#[test]
fn folders_out_sums_the_rows_by_folder() {
    let d = dir("folders");
    let t = timeline(&d, "t.csv", 120);
    let o = run(&["-q", "--ui-timeline", s(&t), "--folders-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    let got = out(&o);
    let lines: Vec<&str> = got.lines().collect();
    assert_eq!(lines[0], "host,folder,rows,m,a,c,b,deleted,flagged,first_seen_utc,last_seen_utc");
    // Tasks is only on WS01 (rows 0, 4, 8...), Temp on both
    assert_eq!(lines.len(), 4, "{got}");
    assert!(lines[1].starts_with("SRV01,C:\\Users\\alice\\AppData\\Local\\Temp,60,"), "{}", lines[1]);
    assert!(got.contains("WS01,C:\\Windows\\Tasks,30,"), "{got}");
    assert!(got.contains("WS01,C:\\Users\\alice\\AppData\\Local\\Temp,30,"), "{got}");
    // summed two folders deep
    let o = run(&["-q", "--ui-timeline", s(&t), "--folders-out", "-", "--folders-depth", "2"]);
    assert!(out(&o).contains("SRV01,C:\\Users\\alice,60,"), "{}", out(&o));
    assert!(out(&o).contains("WS01,C:\\Windows\\Tasks,30,"), "{}", out(&o));
}

#[test]
fn findings_out_lists_the_records_the_hunt_flagged() {
    let d = dir("findings");
    let t = timeline(&d, "t.csv", 60);
    let o = run(&["-q", "--ui-timeline", s(&t), "--findings-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    let got = out(&o);
    assert_eq!(got.lines().count(), 13, "{got}");
    let first = got.lines().nth(1).unwrap();
    assert!(first.contains("significant") && first.contains("87"), "the strongest first: {first}");
    // narrowed
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "hunt=candidate", "--findings-out", "-"]);
    assert_eq!(out(&o).lines().count(), 7);
}

#[test]
fn the_tables_can_be_written_in_one_run() {
    let d = dir("all_tables");
    let t = timeline(&d, "t.csv", 60);
    let o = run(&["--ui-timeline", s(&t), "--ui-filter", "hunt=flagged", "--filter-out", s(&d.join("rows.csv")), "--density-out", s(&d.join("density.csv")), "--folders-out", s(&d.join("folders.csv")), "--findings-out", s(&d.join("findings.csv"))]);
    assert!(o.status.success(), "{}", err(&o));
    for f in ["rows.csv", "density.csv", "folders.csv", "findings.csv"] {
        assert!(std::fs::metadata(d.join(f)).unwrap().len() > 20, "{f}");
    }
    assert_eq!(std::fs::read_to_string(d.join("rows.csv")).unwrap().lines().count(), 13);
}

// ------------------------------------------------------------------ marks

#[test]
fn mark_and_note_write_on_the_rows_that_pass_and_on_no_other() {
    let d = dir("mark");
    let t = timeline(&d, "t.csv", 60);
    let before = std::fs::read_to_string(&t).unwrap();
    let o = run(&["--ui-timeline", s(&t), "--ui-filter", "hunt=significant", "--mark", "suspicious", "--note", "to review"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("6 row(s) marked"), "{}", err(&o));
    let m = marks(&t);
    for (i, (verdict, note)) in m.iter().enumerate() {
        if i % 10 == 3 {
            assert_eq!((verdict.as_str(), note.as_str()), ("suspicious", "to review"), "row {i}");
        } else {
            assert_eq!((verdict.as_str(), note.as_str()), ("", ""), "row {i}");
        }
    }
    // every other byte of the file is as it was
    let after = std::fs::read_to_string(&t).unwrap();
    for (i, (a, b)) in before.lines().zip(after.lines()).enumerate() {
        if i == 0 || (i - 1) % 10 != 3 {
            assert_eq!(a, b, "line {i}");
        } else {
            assert_eq!(&b[..b.len() - "\"suspicious\",\"to review\"".len()], &a[..a.len() - 1], "line {i}: only its last two fields changed");
        }
    }
    // the marks are then something to filter by
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "verdict=suspicious", "--filter-out", "-"]);
    assert_eq!(out(&o).lines().count(), 7);
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "note:review", "--ui-filter", "file0013", "--filter-out", "-"]);
    assert_eq!(out(&o).lines().count(), 2);
    // a note may start with a hyphen
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "file0033", "--note", "- seen twice"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(marks(&t)[33].1, "- seen twice");
    // none takes the verdict off and leaves the note; an empty note takes the note off
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "file0013", "--mark", "none"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(marks(&t)[13], (String::new(), "to review".to_string()));
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-filter", "file0013", "--note", ""]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(marks(&t)[13], (String::new(), String::new()));
    assert_eq!(marks(&t)[23].0, "suspicious");
}

#[test]
fn marking_every_row_is_refused_without_mark_all() {
    let d = dir("mark_all");
    let t = timeline(&d, "t.csv", 30);
    let before = std::fs::read_to_string(&t).unwrap();
    let said = refused(&["--ui-timeline", s(&t), "--mark", "benign"], 1, ErrorCode::MarksNoFilter);
    assert!(said.contains("--mark-all"), "{said}");
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before);
    let o = run(&["-q", "--ui-timeline", s(&t), "--mark", "benign", "--mark-all"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(marks(&t).iter().all(|m| m.0 == "benign"));
}

#[test]
fn what_is_wrong_with_a_mark_is_said_with_its_code_and_nothing_is_written() {
    let d = dir("mark_bad");
    let t = timeline(&d, "t.csv", 30);
    let before = std::fs::read_to_string(&t).unwrap();
    let long = "x".repeat(4001);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "exe", "--mark", "guilty"], 1, ErrorCode::MarksBadVerdict);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "exe", "--note", &long], 1, ErrorCode::MarksNoteTooLong);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "exe", "--note", "two\nlines"], 1, ErrorCode::MarksNoteLineBreak);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "nothing-has-this-name", "--mark", "benign"], 2, ErrorCode::MarksNoRows);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "exe", "--mark", "benign", "--mark-limit", "3"], 2, ErrorCode::MarksTooMany);
    refused(&["--ui-timeline", s(&t), "--ui-filter", "exe", "--mark-all"], 1, ErrorCode::MarksNothingAsked);
    refused(&["--ui-timeline", s(&t), "--mark-limit", "3", "--filter-out", "-"], 1, ErrorCode::MarksNothingAsked);
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before, "not one byte of the timeline changed");
}

#[cfg(unix)]
#[test]
fn a_timeline_that_cannot_be_written_is_said_and_left_as_it_was() {
    use std::os::unix::fs::PermissionsExt;
    let d = dir("mark_readonly");
    let folder = d.join("locked");
    std::fs::create_dir_all(&folder).unwrap();
    let t = timeline(&folder, "t.csv", 30);
    let before = std::fs::read_to_string(&t).unwrap();
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let o = run(&["--ui-timeline", s(&t), "--ui-filter", "exe", "--mark", "benign"]);
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains("[ERR_MARKS_READ_ONLY_13006]") || err(&o).contains("[ERR_MARKS_SAVE_FAILED_13005]"), "{}", err(&o));
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before);
}

// ------------------------------------------------------------------ what is refused

#[test]
fn a_timeline_that_cannot_be_read_is_said_with_its_code() {
    let d = dir("bad_timelines");
    let good = timeline(&d, "good.csv", 5);
    let write = |name: &str, text: &[u8]| {
        let p = d.join(name);
        std::fs::write(&p, text).unwrap();
        p
    };
    let other_tool: Vec<String> = (0..19).map(|i| format!("column{i}")).collect();
    let cases: Vec<(PathBuf, ErrorCode)> = vec![
        (d.join("nothing.csv"), ErrorCode::TableNotFound),
        (d.clone(), ErrorCode::TableIsDirectory),
        (write("empty.csv", b""), ErrorCode::TableEmpty),
        (write("blank.csv", b"\n\n\n"), ErrorCode::TableEmpty),
        (write("other.csv", format!("{}\nx\n", other_tool.join(",")).as_bytes()), ErrorCode::TableNotAllymacb),
        (write("few.csv", b"time,host\n1,2\n"), ErrorCode::TableColumnCount),
        (write("binary.csv", &[0x4d, 0x5a, 0x00, 0x00, 0xff, 0xfe, 0x0a, 0x00]), ErrorCode::TableBinary),
        (write("norows.csv", format!("{HEADER}\nonly,three,fields\n").as_bytes()), ErrorCode::TableRowColumns),
    ];
    for (path, code) in &cases {
        refused(&["--ui-timeline", s(path), "--filter-out", "-"], 2, *code);
        // the window refuses it the same way, before it opens (rows are read once it is
        // open: a file with a good header and no good row is said in the window itself)
        if *code != ErrorCode::TableRowColumns {
            refused(&["--ui", "--ui-timeline", s(path), "--ui-renderer", "picture", "--ui-shot", s(&d.join("x.png"))], 2, *code);
            assert!(!d.join("x.png").exists());
        }
    }
    refused(&["--ui-timeline", s(&good), "--ui-timeline", s(&good), "--filter-out", "-"], 1, ErrorCode::TableGivenTwice);
    refused(&["--ui", "--ui-timeline", s(&good), "--ui-timeline", s(&good), "--ui-renderer", "picture", "--ui-shot", s(&d.join("x.png"))], 1, ErrorCode::TableGivenTwice);
    refused(&["--filter-out", "-"], 1, ErrorCode::TableNoneGiven);
    refused(&["--mark", "benign", "--mark-all"], 1, ErrorCode::TableNoneGiven);
    refused(&["--ui", "--ui-filter", "exe", "--ui-renderer", "picture", "--ui-shot", s(&d.join("x.png"))], 1, ErrorCode::TableNoneGiven);
    refused(&["--ui-timeline", s(&good), "--ui-max-rows", "3", "--filter-out", "-"], 2, ErrorCode::TableTooLarge);
}

#[test]
fn the_hunt_table_given_as_a_timeline_and_the_other_way_round() {
    let d = dir("hunt_table");
    let t = timeline(&d, "t.csv", 20);
    // what --hunt-out writes: its own header
    let hunt = d.join("t.hunt.csv");
    std::fs::write(&hunt, format!("{}\n", allymacb::hunt::HUNT_HEADER)).unwrap();
    refused(&["--ui-timeline", s(&hunt), "--filter-out", "-"], 2, ErrorCode::TableIsHuntTable);
    refused(&["--ui-timeline", s(&t), "--ui-hunt", s(&t), "--findings-out", "-"], 2, ErrorCode::HuntTableInvalid);
    refused(&["--ui", "--ui-timeline", s(&t), "--ui-hunt", s(&d.join("no-such.csv")), "--ui-renderer", "picture", "--ui-shot", s(&d.join("x.png"))], 2, ErrorCode::HuntTableInvalid);
    // given where it goes, it is read
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-hunt", s(&hunt), "--findings-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    // a folder opens and then cannot be read: the reading failed
    #[cfg(unix)]
    refused(&["--ui-timeline", s(&t), "--ui-hunt", s(&d), "--findings-out", "-"], 2, ErrorCode::TableReadFailed);
}

#[test]
fn a_filter_that_cannot_be_read_is_exit_1_with_its_code() {
    let d = dir("bad_filters");
    let t = timeline(&d, "t.csv", 20);
    let long = "a ".repeat(70);
    let events = d.join("no-such-rows.txt");
    for (args, code) in [
        (vec!["--ui-filter", "colour:red"], ErrorCode::FilterUnknownColumn),
        (vec!["--ui-filter", "path:\"never closed"], ErrorCode::FilterUnterminatedQuote),
        (vec!["--ui-filter", "size>big"], ErrorCode::FilterBadNumber),
        (vec!["--ui-filter", "hunt_score>=200"], ErrorCode::FilterBadNumber),
        (vec!["--ui-filter", "host:"], ErrorCode::FilterEmptyValue),
        (vec!["--ui-filter", "host>WS"], ErrorCode::FilterBadOperator),
        (vec!["--ui-from", "yesterday"], ErrorCode::FilterBadTime),
        (vec!["--ui-to", "2026-13-45"], ErrorCode::FilterBadTime),
        (vec!["--ui-from", "2026-11-04", "--ui-to", "2026-11-03"], ErrorCode::FilterTimeOrder),
        (vec!["--ui-event", ",,,,,"], ErrorCode::FilterBadEvent),
        (vec!["--ui-event", "not a time,,,,,C:\\x"], ErrorCode::FilterBadEvent),
        (vec!["--ui-events-file", s(&events)], ErrorCode::FilterEventsFile),
        (vec!["--ui-filter", "macb:xyz"], ErrorCode::FilterBadMacb),
        (vec!["--ui-filter", "hunt=odd"], ErrorCode::FilterBadHunt),
        (vec!["--ui-filter", "verdict=maybe"], ErrorCode::FilterBadVerdict),
        (vec!["--ui-filter", "deleted=perhaps"], ErrorCode::FilterBadDeleted),
        (vec!["--ui-filter", long.as_str()], ErrorCode::FilterTooLong),
        (vec!["--ui-filter", "time_created>2026"], ErrorCode::FilterTimeColumn),
    ] {
        let mut table = vec!["--ui-timeline", s(&t), "--filter-out", "-"];
        table.extend(&args);
        refused(&table, 1, code);
        // and the window says the same, on the command line, before it opens
        let png = d.join("x.png");
        let mut window = vec!["--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png)];
        window.extend(&args);
        refused(&window, 1, code);
        assert!(!png.exists());
    }
}

#[test]
fn an_output_that_cannot_be_is_said_with_its_code() {
    let d = dir("bad_outputs");
    let t = timeline(&d, "t.csv", 20);
    let before = std::fs::read_to_string(&t).unwrap();
    refused(&["--ui-timeline", s(&t), "--filter-out", s(&t)], 1, ErrorCode::ExportOverInput);
    refused(&["--ui-timeline", s(&t), "--folders-out", s(&t)], 1, ErrorCode::ExportOverInput);
    assert_eq!(std::fs::read_to_string(&t).unwrap(), before, "the timeline was not overwritten");
    refused(&["--ui-timeline", s(&t), "--density-out", "-", "--density-bucket", "soon"], 1, ErrorCode::ExportBadBucket);
    refused(&["--ui-timeline", s(&t), "--folders-out", "-", "--folders-depth", "99"], 1, ErrorCode::ExportBadDepth);
    refused(&["--ui-timeline", s(&t), "--folders-out", "-", "--folders-depth", "deep"], 1, ErrorCode::ExportBadDepth);
    // a folder where the file goes
    refused(&["--ui-timeline", s(&t), "--filter-out", s(&d)], 2, ErrorCode::ExportWriteFailed);
}

#[test]
fn options_that_do_not_go_together_are_exit_1_with_their_code() {
    let d = dir("conflicts");
    let t = timeline(&d, "t.csv", 5);
    for args in [
        vec!["--ui", "-f", "disk.E01"],
        vec!["--ui", "--ui-timeline", s(&t), "-d", "triage"],
        vec!["--ui", "--ui-timeline", s(&t), "-o", "out.csv"],
        vec!["--ui", "--ui-timeline", s(&t), "--investigation-from", "2026-11-01"],
        vec!["--ui", "--ui-timeline", s(&t), "--filter-out", "-"],
        vec!["--ui", "--ui-timeline", s(&t), "--mark", "benign"],
        vec!["--ui", "--ui-timeline", s(&t), "--to-agentc00pr", "case"],
        vec!["--ui-timeline", s(&t), "--filter-out", "-", "-f", "disk.E01"],
        vec!["--ui-timeline", s(&t), "--to-agentc00pr", "case", "--ui-filter", "exe"],
        vec!["--ui-timeline", s(&t), "--to-agentc00pr", "case", "--filter-out", "-"],
    ] {
        refused(&args, 1, ErrorCode::WindowConflict);
    }
    for args in [
        vec!["--ui-view", "hunt"],
        vec!["--ui-timeline", s(&t)],
        vec!["--ui-timeline", s(&t), "--ui-row", "3", "--filter-out", "-"],
        vec!["--ui-timeline", s(&t), "--ui-shot", "x.png", "--filter-out", "-"],
        vec!["--ui-timeline", s(&t), "--ui-newest-first", "--filter-out", "-"],
        vec!["--ui-columns", "all", "-f", "disk.E01"],
        vec!["--agentc00pr-name", "x"],
        vec!["--ui", "--ui-timeline", s(&t), "--ui-shot-size", "1280x720"],
        vec!["--ui", "--ui-timeline", s(&t), "--ui-shot-after", "2"],
    ] {
        refused(&args, 1, ErrorCode::WindowOptionNeedsUi);
    }
}

#[test]
fn what_is_wrong_with_an_option_of_the_window_is_said_before_it_opens() {
    let d = dir("window_options");
    let t = timeline(&d, "t.csv", 30);
    let png = d.join("x.png");
    let base = |extra: &[&str]| {
        let mut a: Vec<String> = ["--ui", "--ui-timeline", s(&t)].iter().map(|x| x.to_string()).collect();
        a.extend(extra.iter().map(|x| x.to_string()));
        a
    };
    let check = |extra: &[&str], exit: i32, code: ErrorCode| {
        let args = base(extra);
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        refused(&refs, exit, code)
    };
    check(&["--ui-renderer", "picture"], 1, ErrorCode::WindowPictureNeedsShot);
    check(&["--ui-renderer", "vulkan"], 1, ErrorCode::WindowBadRenderer);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-view", "graph"], 1, ErrorCode::WindowBadView);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-columns", "time,colour"], 1, ErrorCode::WindowBadColumns);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-size", "100x100"], 1, ErrorCode::WindowBadShotSize);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-size", "big"], 1, ErrorCode::WindowBadShotSize);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-scale", "9"], 1, ErrorCode::WindowBadShotSize);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "601"], 1, ErrorCode::WindowBadShotSize);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--folders-depth", "99"], 1, ErrorCode::ExportBadDepth);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-row", "0"], 2, ErrorCode::WindowRowNotFound);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&d.join("no-such-folder").join("x.png"))], 2, ErrorCode::WindowShotWrite);
    check(&["--ui-renderer", "picture", "--ui-shot", s(&d)], 2, ErrorCode::WindowShotWrite);
    assert!(!png.exists(), "no picture was taken by a run that was refused");
}

// ------------------------------------------------------------------ pictures

/// The width and height a PNG says it has.
fn png_size(p: &Path) -> (u32, u32) {
    let b = std::fs::read(p).unwrap();
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n", "{} is a PNG", p.display());
    (u32::from_be_bytes([b[16], b[17], b[18], b[19]]), u32::from_be_bytes([b[20], b[21], b[22], b[23]]))
}

#[test]
fn the_window_is_drawn_into_a_picture_with_no_screen_view_by_view() {
    let d = dir("pictures");
    let t = timeline(&d, "t.csv", 300);
    for (name, extra) in [
        ("timeline", vec!["--ui-row", "5"]),
        ("hunt", vec!["--ui-view", "hunt"]),
        ("folders", vec!["--ui-view", "folders", "--folders-depth", "2"]),
        ("filtered", vec!["--ui-filter", "hunt=flagged", "--ui-from", "2026-11-03 01:00", "--ui-newest-first", "--ui-columns", "all"]),
        ("keys", vec!["--ui-keys"]),
    ] {
        let png = d.join(format!("{name}.png"));
        let mut args = vec!["-q", "--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1"];
        args.extend(&extra);
        let o = run(&args);
        assert!(o.status.success(), "{name}: {}", err(&o));
        assert_eq!(png_size(&png), (1500, 940), "{name}");
        assert!(std::fs::metadata(&png).unwrap().len() > 20_000, "{name}: a picture with something drawn in it");
    }
    // with no timeline: the window that says how to open one
    let png = d.join("empty.png");
    let o = run(&["-q", "--ui", "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(png_size(&png), (1500, 940));
    // the sizes asked for
    let png = d.join("small.png");
    let o = run(&["-q", "--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1", "--ui-shot-size", "1280x720"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(png_size(&png), (1280, 720));
    let png = d.join("big.png");
    let o = run(&["-q", "--ui", "--ui-timeline", s(&t), "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1", "--ui-shot-size", "1920x1080", "--ui-shot-scale", "2"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(png_size(&png), (3840, 2160));
}

#[test]
fn the_window_opens_on_the_rows_agentc00pr_names() {
    // what agentc00pr runs: --ui --ui-timeline <CSV> --ui-events-file <FILE>
    let d = dir("from_agent");
    let t = timeline(&d, "t.csv", 60);
    let rows = d.join("agentc00pr-allymacb-events-1-1.txt");
    std::fs::write(&rows, "2026-11-03 00:07:00,0,C:,SRV01,,C:\\Users\\alice\\AppData\\Local\\Temp\\file0007.txt\n2026-11-03 00:13:00.000000,0,C:,SRV01,,C:\\Users\\alice\\AppData\\Local\\Temp\\file0013.txt\n").unwrap();
    let png = d.join("named.png");
    let o = bin().args(["--ui", "--ui-timeline", s(&t), "--ui-events-file", s(&rows), "--ui-renderer", "picture", "--ui-shot", s(&png), "--ui-shot-after", "0.1"]).env("AGENTC00PR_CASE", s(&d)).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(png_size(&png), (1500, 940));
    // the same rows, with no window, are those two
    let o = run(&["-q", "--ui-timeline", s(&t), "--ui-events-file", s(&rows), "--filter-out", "-"]);
    assert_eq!(out(&o), format!("{HEADER}\n{}\n{}\n", line(7), line(13)));
    // a file of rows that names nothing readable stops it before it opens, on its first line of standard error
    std::fs::write(&rows, "not a time,,,,,x\n").unwrap();
    let o = run(&["--ui", "--ui-timeline", s(&t), "--ui-events-file", s(&rows), "--ui-renderer", "picture", "--ui-shot", s(&png)]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).lines().find(|l| !l.trim().is_empty()).unwrap().starts_with("[!] [ERR_FILTER_BAD_EVENT_12008]"), "{}", err(&o));
}

// ------------------------------------------------------------------ agentc00pr

/// A program that stands in for agentc00pr: it records its arguments, a line a call, and
/// then does what `script` says.
#[cfg(unix)]
fn stand_in(dir: &Path, script: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let bin_dir = dir.join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();
    let exe = bin_dir.join("agentc00pr");
    let log = dir.join("calls.log");
    std::fs::write(&exe, format!("#!/bin/sh\necho \"$@\" >> '{}'\n{script}\n", log.display())).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    (exe, log)
}

#[cfg(unix)]
fn wait_for_lines(log: &Path, n: usize) -> Vec<String> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let lines: Vec<String> = std::fs::read_to_string(log).unwrap_or_default().lines().map(str::to_string).collect();
        if lines.len() >= n {
            return lines;
        }
        assert!(std::time::Instant::now() < end, "agentc00pr was called {} time(s), not {n}: {lines:?}", lines.len());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[cfg(unix)]
#[test]
fn a_timeline_is_taken_to_agentc00pr_from_the_command_line() {
    let d = dir("to_agent");
    let t = timeline(&d, "t.csv", 20);
    let whole = std::fs::canonicalize(&t).unwrap();
    let (exe, log) = stand_in(&d, "exit 0");
    let case = d.join("cases").join("intrusion");
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&case), "--agentc00pr-name", "intrusion-2026"]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("case \"intrusion-2026\" made in"), "{}", err(&o));
    assert!(out(&o).is_empty());
    let calls = wait_for_lines(&log, 2);
    assert_eq!(calls[0], format!("--case {} --new-case intrusion-2026 --add {} --scan", case.display(), whole.display()));
    assert_eq!(calls[1], format!("--case {} --panel investigate --load-all", case.display()));
    // the folder is a case by then: the timeline is added to it, and no case is made
    std::fs::create_dir_all(&case).unwrap();
    std::fs::write(case.join("case.json"), "{}").unwrap();
    let o = bin().args(["-q", "--ui-timeline", s(&t), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).is_empty(), "quiet: {}", err(&o));
    let calls = wait_for_lines(&log, 4);
    assert_eq!(calls[2], format!("--case {} --add {} --scan", case.display(), whole.display()));
    // a timeline that lies in the case already is not added again
    let inside = timeline(&case, "inside.csv", 5);
    let o = bin().args(["--ui-timeline", s(&inside), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(err(&o).contains("already has the timeline"), "{}", err(&o));
    let calls = wait_for_lines(&log, 5);
    assert_eq!(calls.len(), 5, "only the call that opens it: {calls:?}");
    assert_eq!(calls[4], format!("--case {} --panel investigate --load-all", case.display()));
}

#[cfg(unix)]
#[test]
fn agentc00pr_is_found_beside_the_path_when_no_variable_names_it() {
    let d = dir("agent_path");
    let t = timeline(&d, "t.csv", 5);
    let (exe, log) = stand_in(&d, "exit 0");
    let o = bin().args(["-q", "--ui-timeline", s(&t), "--to-agentc00pr", s(&d.join("case"))]).env("PATH", exe.parent().unwrap()).output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    wait_for_lines(&log, 2);
}

#[test]
fn an_agentc00pr_that_is_nowhere_is_err_agent_not_found() {
    let d = dir("agent_nowhere");
    let t = timeline(&d, "t.csv", 5);
    let empty = d.join("empty-path");
    std::fs::create_dir_all(&empty).unwrap();
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&d.join("case"))]).env("PATH", &empty).output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains("[ERR_AGENT_NOT_FOUND_14001]") && err(&o).contains("AGENTC00PR_EXE"), "{}", err(&o));
    // a variable that names something that is not there is no better
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&d.join("case"))]).env("PATH", &empty).env("AGENTC00PR_EXE", d.join("no-such")).output().unwrap();
    assert!(err(&o).contains("[ERR_AGENT_NOT_FOUND_14001]"), "{}", err(&o));
}

#[cfg(unix)]
#[test]
fn what_agentc00pr_answers_is_said_with_its_code() {
    let d = dir("agent_answers");
    let t = timeline(&d, "t.csv", 5);
    let case = d.join("case");
    let with = |script: &str, tag: &str| {
        let sub = d.join(tag);
        std::fs::create_dir_all(&sub).unwrap();
        let (exe, _) = stand_in(&sub, script);
        bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &exe).output().unwrap()
    };
    let o = with("echo 'error: the case was made by a newer agentc00pr' >&2\nexit 2", "refused");
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("[ERR_AGENT_REFUSED_14003]") && err(&o).contains("the case was made by a newer agentc00pr"), "{}", err(&o));
    let o = with("echo 'the case is being processed by the window: add it from there'\nexit 1", "elsewhere");
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("[ERR_AGENT_CASE_OPEN_ELSEWHERE_14004]"), "{}", err(&o));
    // a file that is no program
    let not_a_program = d.join("agentc00pr-data");
    std::fs::write(&not_a_program, "not a program").unwrap();
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", s(&case)]).env("AGENTC00PR_EXE", &not_a_program).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("[ERR_AGENT_START_FAILED_14002]"), "{}", err(&o));
}

#[test]
fn what_is_wrong_with_a_hand_over_is_said_before_agentc00pr_is_looked_for() {
    let d = dir("agent_wrong");
    let t = timeline(&d, "t.csv", 5);
    let a_file = d.join("a-file");
    std::fs::write(&a_file, "x").unwrap();
    refused(&["--ui-timeline", s(&t), "--to-agentc00pr", s(&a_file)], 1, ErrorCode::AgentFolderIsFile);
    refused(&["--ui-timeline", s(&d.join("nothing.csv")), "--to-agentc00pr", s(&d.join("case"))], 2, ErrorCode::AgentTimelineMissing);
    refused(&["--to-agentc00pr", s(&d.join("case"))], 1, ErrorCode::TableNoneGiven);
    // a file that is no timeline of allymacb does not go into a case
    let other = d.join("other.csv");
    std::fs::write(&other, "name,value\nx,1\n").unwrap();
    refused(&["--ui-timeline", s(&other), "--to-agentc00pr", s(&d.join("case"))], 2, ErrorCode::TableColumnCount);
}

#[cfg(unix)]
#[test]
fn a_new_case_in_a_folder_with_no_name_is_err_agent_case_name() {
    let d = dir("agent_name");
    let t = timeline(&d, "t.csv", 5);
    let (exe, log) = stand_in(&d, "exit 0");
    // the root has no name to give a case, and none was given
    let o = bin().args(["--ui-timeline", s(&t), "--to-agentc00pr", "/"]).env("AGENTC00PR_EXE", &exe).output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(err(&o).contains("[ERR_AGENT_CASE_NAME_14006]") && err(&o).contains("--agentc00pr-name"), "{}", err(&o));
    assert!(!log.exists(), "agentc00pr was not called");
}

// ------------------------------------------------------------------ the codes

/// The text of the tests of this crate: this file, the tests of the window, and what
/// follows `#[cfg(test)]` in each source file.
fn test_sources() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut text = String::new();
    let mut stack = vec![root.join("src"), root.join("tests")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "rs") {
                let s = std::fs::read_to_string(&p).unwrap();
                let in_tests = p.starts_with(root.join("tests")) || p.file_name().is_some_and(|n| n == "tests.rs");
                // error.rs lists every code by name: only its tests count
                text.push_str(if in_tests { &s } else { s.split_once("#[cfg(test)]").map_or("", |(_, t)| t) });
            }
        }
    }
    text
}

#[test]
fn every_code_of_the_window_and_the_tables_is_documented_and_has_a_test() {
    assert_eq!(TABLE_CODES.len(), 92);
    let doc = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs").join("output.md")).unwrap();
    let tests = test_sources();
    let mut seen = std::collections::HashSet::new();
    let mut untested = Vec::new();
    for (code, meaning) in TABLE_CODES {
        let id = code.as_str();
        let number: u32 = id.rsplit('_').next().unwrap().parse().expect("the identifier ends in its number");
        assert!((11001..=17999).contains(&number), "{id}");
        assert!(seen.insert(number), "{id}: the number is used twice");
        assert_eq!(code.short(), format!("E{number}"));
        assert!(id.starts_with("ERR_") && id == id.to_ascii_uppercase(), "{id}");
        assert!(meaning.len() > 20 && !meaning.ends_with('.'), "{id}: {meaning}");
        let row = format!("| E{number} | `{id}` | {meaning} |");
        assert!(doc.contains(&row), "docs/output.md does not have the row:\n{row}");
        if !tests.contains(&format!("ErrorCode::{code:?}")) && !tests.contains(id) {
            untested.push(id);
        }
    }
    assert!(untested.is_empty(), "no test provokes: {untested:?}");
    // the families keep to their thousands
    for (family, thousand) in [("ERR_TABLE_", 11), ("ERR_FILTER_", 12), ("ERR_MARKS_", 13), ("ERR_AGENT_", 14), ("ERR_WINDOW_", 15), ("ERR_EXPORT_", 16), ("ERR_STATE_", 17)] {
        for (code, _) in TABLE_CODES.iter().filter(|(c, _)| c.as_str().starts_with(family)) {
            let number: u32 = code.as_str().rsplit('_').next().unwrap().parse().unwrap();
            assert_eq!(number / 1000, thousand, "{}", code.as_str());
        }
    }
}

#[test]
fn the_page_of_the_window_names_every_option_and_the_readme_points_to_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = std::fs::read_to_string(root.join("docs").join("window.md")).unwrap();
    let help = out(&run(&["--help"]));
    for line in help.lines() {
        let Some(option) = line.trim_start().strip_prefix("--").map(|l| l.split([' ', '\n']).next().unwrap()) else { continue };
        let is_ours = option.starts_with("ui") || ["filter-out", "density-out", "density-bucket", "folders-out", "folders-depth", "findings-out", "mark", "note", "mark-all", "mark-limit", "to-agentc00pr", "agentc00pr-name", "use-filter", "state", "state-part", "state-out", "state-adopt", "state-json", "list-filters", "save-filter", "rename-filter", "delete-filter"].contains(&option);
        if is_ours && line.starts_with("      --") {
            assert!(page.contains(&format!("--{option}")), "docs/window.md does not name --{option}");
        }
    }
    let readme = std::fs::read_to_string(root.join("README.md")).unwrap();
    assert!(readme.contains("docs/window.md") && readme.contains("allymacb --ui --ui-timeline"));
    assert!(std::fs::read_to_string(root.join("CHANGELOG.md")).unwrap().contains("allymacb --ui"));
}

#[test]
fn reading_evidence_is_what_it_always_was() {
    // a bodyfile in, a timeline out, and that timeline opens as a table
    let d = dir("evidence_still");
    let body = d.join("body.txt");
    std::fs::write(&body, "0|/home/alice/notes.txt|12|-rw-r--r--|1000|1000|42|1793700000|1793700100|1793700200|1793700300\n").unwrap();
    let csv = d.join("t.csv");
    let o = run(&["-q", "-f", s(&body), "-o", s(&csv)]);
    assert!(o.status.success(), "{}", err(&o));
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.starts_with(HEADER), "{text}");
    let o = run(&["-q", "--ui-timeline", s(&csv), "--ui-filter", "notes.txt", "--filter-out", "-"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), text, "every row of it passes, byte for byte");
}
