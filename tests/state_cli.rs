//! What allymacb remembers of a timeline, through the binary: the one file next to a
//! timeline, the one file of an agentc00pr case, the hunt's table kept in them, the saved
//! filters, and several processes writing at once.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const HEADER: &str = "time_created,host,action,type,source,uid,gid,volume,size,mode,deleted,meta,file_name,evidence,hunt,hunt_score,hunt_why,verdict,notes";

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("allymacb_statecli_{}_{}", tag, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    v.sort();
    v
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn ally(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_allymacb")).args(args).env_remove("AGENTC00PR_EXE").env_remove("AGENTC00PR_CASE").output().expect("allymacb runs")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).to_string()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).to_string()
}

/// Runs and expects exit code 0.
fn done(args: &[&str]) -> Output {
    let o = ally(args);
    assert!(o.status.success(), "{args:?}\n{}{}", out(&o), err(&o));
    o
}

/// Runs and expects this exit code and this code in what is said.
fn refused(args: &[&str], exit: i32, code: &str) -> String {
    let o = ally(args);
    let said = format!("{}{}", out(&o), err(&o));
    assert_eq!(o.status.code(), Some(exit), "{args:?}\n{said}");
    assert!(said.contains(code), "{args:?} should say {code}:\n{said}");
    said
}

/// A timeline of `rows` rows, a minute apart, on two hosts.
fn timeline(dir: &Path, name: &str, rows: usize) -> PathBuf {
    let mut text = String::from(HEADER);
    text.push('\n');
    for i in 0..rows {
        let host = if i % 2 == 0 { "WS01" } else { "SRV01" };
        let folder = if i % 4 == 0 { "C:\\Windows\\Tasks" } else { "C:\\Users\\alice\\AppData\\Local\\Temp" };
        let ext = if i % 3 == 0 { "exe" } else { "txt" };
        text.push_str(&format!("2026-11-03T{:02}:{:02}:00Z,{host},,m...,mft,0,0,C:,{},-rw-r--r--,,{}-128-1,{folder}\\file{i:04}.{ext},disk.E01:p2,,,,,\n", i / 60, i % 60, 100 + i, 1000 + i));
    }
    let p = dir.join(name);
    std::fs::write(&p, text).unwrap();
    p
}

/// A bodyfile the hunt has something to say about: sixty records of before the day asked
/// about, two inside it, one of them with a modification time of the day after.
fn bodyfile(dir: &Path) -> PathBuf {
    const BASE: i64 = 1_700_000_000;
    const DAY: i64 = 86_400;
    let cutoff = BASE + 10 * DAY;
    let mut body = String::new();
    for i in 0..60i64 {
        let t = BASE + i * 3_600;
        body.push_str(&format!("0|/srv/base{}|{}|-rw-r--r--|0|0|9|{}|{}|{}|{}\n", i, 100 + i, t, t - 30 * DAY, t, t));
    }
    let t = cutoff + 100;
    body.push_str(&format!("0|/srv/touched|900|-rw-r--r--|0|0|9|{}|{}|{}|{}\n", t, t + DAY, t, t));
    body.push_str(&format!("0|/srv/copied|901|-rw-r--r--|0|0|9|{}|{}|{}|{}\n", t, t - 30 * DAY, t, t));
    let p = dir.join("bodyfile.txt");
    std::fs::write(&p, body).unwrap();
    p
}

const FROM: &str = "2023-11-24 22:13:20";

#[test]
fn a_run_with_the_hunt_leaves_the_timeline_and_one_file_and_the_table_comes_out_on_request() {
    let evidence = folder("run_evidence");
    let body = bodyfile(&evidence);
    let d = folder("run");
    let csv = d.join("SRV01.csv");
    // the table as --hunt-out writes it, to compare with what is kept
    let table = evidence.join("table.csv");
    let o = done(&["-f", s(&body), "--investigation-from", FROM, "-o", s(&csv), "--hunt-out", s(&table)]);
    assert!(err(&o).contains("Hunt table kept with the timeline"), "{}", err(&o));
    assert_eq!(names(&d), ["SRV01.allymacb", "SRV01.csv"], "the timeline and one file");
    let table = std::fs::read_to_string(&table).unwrap();
    assert!(table.lines().count() > 1 && table.contains("/srv/touched"), "{table}");
    let lines = std::fs::read_to_string(&csv).unwrap();
    assert!(lines.starts_with(HEADER), "the 19 columns, as ever");

    // where it is kept, why there, and what is in it
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.starts_with(&format!("Kept in: {}", d.join("SRV01.allymacb").display())), "{said}");
    assert!(said.contains("in no agentc00pr case") && said.contains("no folder above it holds a case.json"), "the reason: {said}");
    assert!(said.lines().any(|l| l.trim_start().starts_with("hunt ")), "{said}");
    assert!(said.contains("Size: "), "{said}");

    // the parts: the table as the CSV it was, the packed part, everything
    assert_eq!(out(&done(&["--state", s(&csv), "--state-part", "hunt-table"])), table, "byte for byte what --hunt-out wrote");
    let part: serde_json::Value = serde_json::from_str(&out(&done(&["--state", s(&csv), "--state-part", "hunt"]))).unwrap();
    assert_eq!(part["packing"], "csv.deflate.base64");
    assert_eq!(part["of"]["timeline"], "SRV01.csv");
    let all: serde_json::Value = serde_json::from_str(&out(&done(&["--state", s(&csv), "--state-part", "all"]))).unwrap();
    assert_eq!(all["timeline"], "SRV01.csv");
    assert_eq!(all["hunt"], part);
    // to a file: a new one is written, one that exists is not written over
    let to = d.join("table-again.csv");
    let o = done(&["--state", s(&csv), "--state-part", "hunt-table", "--state-out", s(&to)]);
    assert!(err(&o).contains("written to"), "{}", err(&o));
    assert_eq!(std::fs::read_to_string(&to).unwrap(), table);
    let said = refused(&["--state", s(&csv), "--state-part", "all", "--state-out", s(&to)], 1, "ERR_STATE_OPTIONS_17010");
    assert!(said.contains("is not written over"), "{said}");
    assert_eq!(std::fs::read_to_string(&to).unwrap(), table);
    std::fs::remove_file(&to).unwrap();
    // a part that is not there
    let said = refused(&["--state", s(&csv), "--state-part", "views"], 1, "ERR_STATE_PART_17005");
    assert!(said.contains("hunt") && said.contains("`all`"), "it names the parts there are: {said}");

    // the findings table reads the kept table by itself: rank, p and q are in it
    let with_table = out(&done(&["-q", "--ui-timeline", s(&csv), "--findings-out", "-"]));
    let named = out(&done(&["-q", "--ui-timeline", s(&csv), "--ui-hunt", s(&evidence.join("table.csv")), "--findings-out", "-"]));
    assert_eq!(with_table, named, "the same as with the table named");
    assert!(with_table.contains("/srv/touched"));

    // the timeline written again without the hunt: the table of before is not kept on
    done(&["-q", "-f", s(&body), "-o", s(&csv)]);
    let said = refused(&["--state", s(&csv), "--state-part", "hunt-table"], 1, "ERR_STATE_PART_17005");
    assert!(said.contains("no hunt table"), "{said}");
    assert_eq!(names(&d), ["SRV01.allymacb", "SRV01.csv"]);
    assert!(json(&d.join("SRV01.allymacb")).get("hunt").is_none());

    // a timeline changed after its table was kept: the table is not handed out as if it were of it
    done(&["-q", "-f", s(&body), "--investigation-from", FROM, "-o", s(&csv)]);
    let mut text = std::fs::read_to_string(&csv).unwrap();
    let last = text.lines().last().unwrap().to_string();
    text.push_str(&last);
    text.push('\n');
    std::fs::write(&csv, text).unwrap();
    refused(&["--state", s(&csv), "--state-part", "hunt-table"], 2, "ERR_STATE_STALE_17006");
    for dir in [d, evidence] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_run_to_standard_output_or_without_the_hunt_keeps_nothing() {
    let d = folder("run_nothing");
    let body = bodyfile(&d);
    let o = done(&["-q", "-f", s(&body), "--investigation-from", FROM]);
    assert!(out(&o).starts_with(HEADER));
    assert_eq!(names(&d), ["bodyfile.txt"]);
    let csv = d.join("t.csv");
    done(&["-q", "-f", s(&body), "-o", s(&csv)]);
    assert_eq!(names(&d), ["bodyfile.txt", "t.csv"], "no hunt, nothing to remember, no file");
    // asking what is kept writes nothing either
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.contains("Nothing is kept yet"), "{said}");
    assert!(out(&done(&["--state", s(&csv), "--list-filters"])).is_empty());
    assert_eq!(names(&d), ["bodyfile.txt", "t.csv"]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn inside_a_case_of_agentc00pr_everything_goes_to_the_file_of_the_case_and_its_cache() {
    let evidence = folder("case_evidence");
    let body = bodyfile(&evidence);
    let d = folder("case");
    std::fs::write(d.join("case.json"), r#"{"name": "example"}"#).unwrap();
    // three folders below the case, as agentc00pr lays a case out
    let tool = d.join("processed").join("SRV01").join("allymacb");
    std::fs::create_dir_all(&tool).unwrap();
    let csv = tool.join("SRV01.csv");
    done(&["-q", "-f", s(&body), "--investigation-from", FROM, "-o", s(&csv)]);
    assert_eq!(names(&tool), ["SRV01.csv"], "next to the timeline: the CSV and nothing else");
    // (the table is all there is to keep so far: the file of the case is not made for it)
    assert_eq!(names(&d), ["cache", "case.json", "processed"]);
    assert_eq!(std::fs::read_to_string(d.join("case.json")).unwrap(), r#"{"name": "example"}"#, "case.json is not allymacb's to write");
    let cache = d.join("cache").join("allymacb").join("processed").join("SRV01").join("allymacb").join("SRV01.csv.json");
    assert!(cache.is_file(), "the table is in the cache of the case: {:?}", names(&d.join("cache").join("allymacb")));
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.starts_with(&format!("Kept in: {}", d.join("case.agentc00pr").display())), "{said}");
    assert!(said.contains("case.json") && said.contains("processed/SRV01/allymacb/SRV01.csv"), "which case, and under which path: {said}");
    assert!(said.contains(&cache.display().to_string()), "and where the table is: {said}");
    let table = out(&done(&["--state", s(&csv), "--state-part", "hunt-table"]));
    assert!(table.contains("/srv/touched"));
    assert_eq!(names(&d), ["cache", "case.json", "processed"], "asking writes nothing");

    // the file of the case as agentc00pr and another tool left it
    std::fs::write(d.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "timelines": {}}"#).unwrap();

    // a saved filter goes to the same file; another tool's part of the timeline stays
    let mut v = json(&d.join("case.agentc00pr"));
    v["timelines"]["processed/SRV01/allymacb/SRV01.csv"]["caarea"] = serde_json::json!({"views": [1]});
    v["later"] = serde_json::json!({"a": 1});
    std::fs::write(d.join("case.agentc00pr"), v.to_string()).unwrap();
    done(&["--state", s(&csv), "--save-filter", "touched", "--ui-filter", "touched"]);
    let v = json(&d.join("case.agentc00pr"));
    let slot = &v["timelines"]["processed/SRV01/allymacb/SRV01.csv"];
    assert_eq!(slot["allymacb"]["timeline"], "SRV01.csv");
    assert!(slot["allymacb"].get("hunt").is_none(), "the table is not in the file every tool reads");
    assert!(std::fs::metadata(d.join("case.agentc00pr")).unwrap().len() < 1000);
    assert_eq!(slot["caarea"], serde_json::json!({"views": [1]}));
    assert_eq!(v["later"], serde_json::json!({"a": 1}));
    assert_eq!(slot["allymacb"]["filters"][0]["name"], "touched");
    assert_eq!(names(&tool), ["SRV01.csv"]);
    // and it is used from there
    let rows = out(&done(&["-q", "--ui-timeline", s(&csv), "--use-filter", "TOUCHED", "--filter-out", "-"]));
    assert!(rows.lines().count() > 1 && rows.lines().skip(1).all(|l| l.contains("/srv/touched")), "{rows}");

    // the nearest case wins: a case inside the case keeps its own file
    let inner = d.join("processed").join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    std::fs::write(inner.join("case.json"), "{}").unwrap();
    let t = timeline(&inner, "WS01.csv", 10);
    done(&["--state", s(&t), "--save-filter", "exe", "--ui-filter", ".exe"]);
    assert_eq!(names(&inner), ["WS01.csv", "case.agentc00pr", "case.json"]);
    assert_eq!(json(&inner.join("case.agentc00pr"))["timelines"]["WS01.csv"]["allymacb"]["filters"][0]["name"], "exe");
    assert!(json(&d.join("case.agentc00pr"))["timelines"].get("processed/inner/WS01.csv").is_none());
    for dir in [d, evidence] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_timeline_outside_every_case_never_makes_the_file_of_a_case() {
    let d = folder("no_case");
    let deep = d.join("processed").join("WS01").join("allymacb");
    std::fs::create_dir_all(&deep).unwrap();
    let t = timeline(&deep, "WS01.csv", 20);
    done(&["--state", s(&t), "--save-filter", "exe", "--ui-filter", ".exe"]);
    assert_eq!(names(&deep), ["WS01.allymacb", "WS01.csv"]);
    assert_eq!(names(&d), ["processed"], "no case.agentc00pr anywhere above");
    assert_eq!(names(&d.join("processed")), ["WS01"]);
    assert_eq!(names(&d.join("processed").join("WS01")), ["allymacb"]);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_filter_is_saved_listed_used_renamed_and_deleted_from_the_command_line() {
    let d = folder("filters");
    let t = timeline(&d, "WS01.csv", 240);
    let o = done(&["--state", s(&t), "--save-filter", "Executables in Temp", "--ui-filter", "temp .exe", "--ui-from", "2026-11-03 01:00", "--ui-to", "2026-11-03 02:59"]);
    assert!(err(&o).contains("filter `Executables in Temp` saved") && err(&o).contains("kept in"), "{}", err(&o));
    done(&["--state", s(&t), "--save-filter", "tasks", "--ui-filter", "path:Tasks"]);
    assert_eq!(names(&d), ["WS01.allymacb", "WS01.csv"]);
    let listed = out(&done(&["--state", s(&t), "--list-filters"]));
    let lines: Vec<Vec<&str>> = listed.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), 2, "{listed}");
    assert_eq!(lines[0][0], "Executables in Temp");
    assert!(lines[0][1].contains("temp") && lines[0][1].contains(".exe"), "{listed}");
    assert_eq!((lines[0][2], lines[0][3]), ("2026-11-03 01:00", "2026-11-03 02:59"));
    assert_eq!(lines[1], ["tasks", "path:Tasks", "", ""]);
    let part: serde_json::Value = serde_json::from_str(&out(&done(&["--state", s(&t), "--state-part", "filters"]))).unwrap();
    assert_eq!(part.as_array().unwrap().len(), 2);

    // used: the same rows as the filter typed out; capital letters in the name do not matter
    let typed = out(&done(&["-q", "--ui-timeline", s(&t), "--ui-filter", "temp .exe", "--ui-from", "2026-11-03 01:00", "--ui-to", "2026-11-03 02:59", "--filter-out", "-"]));
    let saved = out(&done(&["-q", "--ui-timeline", s(&t), "--use-filter", "executables in temp", "--filter-out", "-"]));
    assert!(typed.lines().count() > 3 && typed.lines().count() < 100);
    assert_eq!(saved, typed);
    // a range given by hand wins over the saved one, and more filter text narrows further
    let narrowed = out(&done(&["-q", "--ui-timeline", s(&t), "--use-filter", "executables in temp", "--ui-to", "2026-11-03 01:59", "--ui-filter", "host=WS01", "--filter-out", "-"]));
    assert!(narrowed.lines().count() > 1 && narrowed.lines().count() < typed.lines().count());
    assert!(narrowed.lines().skip(1).all(|l| l.starts_with("2026-11-03T01:") && l.contains(",WS01,")), "{narrowed}");

    // saved again under the same name: written over, not doubled
    done(&["--state", s(&t), "--save-filter", "TASKS", "--ui-filter", "path:Tasks .exe"]);
    let listed = out(&done(&["--state", s(&t), "--list-filters"]));
    assert_eq!(listed.lines().count(), 2, "{listed}");
    assert!(listed.contains("TASKS\tpath:Tasks path:.exe\t"), "{listed}");

    // renamed, deleted
    let o = done(&["--state", s(&t), "--rename-filter", "tasks=scheduled tasks"]);
    assert!(err(&o).contains("is now `scheduled tasks`"), "{}", err(&o));
    let said = refused(&["--state", s(&t), "--rename-filter", "scheduled tasks=Executables in Temp"], 1, "ERR_STATE_FILTER_NAME_17011");
    assert!(said.contains("already saved"), "{said}");
    refused(&["--state", s(&t), "--rename-filter", "gone=there"], 1, "ERR_STATE_FILTER_NOT_FOUND_17012");
    refused(&["--state", s(&t), "--rename-filter", "no equals sign"], 1, "ERR_STATE_OPTIONS_17010");
    done(&["--state", s(&t), "--delete-filter", "scheduled tasks"]);
    let said = refused(&["--state", s(&t), "--delete-filter", "scheduled tasks"], 1, "ERR_STATE_FILTER_NOT_FOUND_17012");
    assert!(said.contains("Executables in Temp"), "it names the ones there are: {said}");
    let said = refused(&["-q", "--ui-timeline", s(&t), "--use-filter", "scheduled tasks", "--filter-out", "-"], 1, "ERR_STATE_FILTER_NOT_FOUND_17012");
    assert!(said.contains("Executables in Temp"), "{said}");

    // names that are none, and a filter that asks nothing
    refused(&["--state", s(&t), "--save-filter", "  ", "--ui-filter", "x"], 1, "ERR_STATE_FILTER_NAME_17011");
    refused(&["--state", s(&t), "--save-filter", &"n".repeat(81), "--ui-filter", "x"], 1, "ERR_STATE_FILTER_NAME_17011");
    refused(&["--state", s(&t), "--save-filter", "everything"], 1, "ERR_STATE_FILTER_EMPTY_17013");
    // a filter that does not read is said with the code of the filter, and not saved
    refused(&["--state", s(&t), "--save-filter", "bad", "--ui-filter", "size>many"], 1, "ERR_FILTER_");
    assert_eq!(out(&done(&["--state", s(&t), "--list-filters"])).lines().count(), 1);
    done(&["--state", s(&t), "--delete-filter", "executables in temp"]);
    assert!(json(&d.join("WS01.allymacb")).get("filters").is_none(), "the last one gone, the key goes");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn options_of_what_is_remembered_that_do_not_go_together_are_err_state_options() {
    let d = folder("options");
    let t = timeline(&d, "WS01.csv", 10);
    let t = s(&t);
    for args in [
        vec!["--state-part", "all"],
        vec!["--list-filters"],
        vec!["--save-filter", "x", "--ui-filter", "y"],
        vec!["--rename-filter", "a=b"],
        vec!["--delete-filter", "a"],
        vec!["--state", t, "--state-out", "x.json"],
        vec!["--state", t, "--list-filters", "--delete-filter", "a"],
        vec!["--state", t, "--state-part", "all", "--list-filters"],
        vec!["--state", t, "--ui-filter", "temp"],
        vec!["--state", t, "--list-filters", "--ui-from", "2026-11-03"],
        vec!["--state", t, "--ui"],
        vec!["--state", t, "--ui-timeline", t],
        vec!["--state", t, "--filter-out", "-"],
        vec!["--state", t, "-f", "disk.E01"],
        vec!["--state", t, "--mark", "benign"],
    ] {
        let said = refused(&args, 1, "ERR_STATE_OPTIONS_17010");
        assert!(said.contains("--"), "it names the options: {args:?}: {said}");
    }
    // --use-filter is an option of the window and the tables
    refused(&["--use-filter", "x"], 1, "ERR_");
    // a timeline that is not there yet: where its file would be is said, and nothing is made
    let said = out(&done(&["--state", s(&d.join("none.csv"))]));
    assert!(said.contains("none.allymacb") && said.contains("Nothing is kept yet"), "{said}");
    assert_eq!(names(&d), ["WS01.csv"], "nothing was written by any of them");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_file_that_does_not_read_is_said_and_left_as_it_is() {
    let d = folder("corrupt");
    let t = timeline(&d, "WS01.csv", 10);
    let file = d.join("WS01.allymacb");
    std::fs::write(&file, "{\"filters\": [").unwrap();
    let said = refused(&["--state", s(&t)], 2, "ERR_STATE_CORRUPT_17001");
    assert!(said.contains("WS01.allymacb"), "{said}");
    refused(&["--state", s(&t), "--save-filter", "x", "--ui-filter", "temp"], 2, "ERR_STATE_CORRUPT_17001");
    refused(&["--state", s(&t), "--list-filters"], 2, "ERR_STATE_CORRUPT_17001");
    refused(&["--state", s(&t), "--state-part", "all"], 2, "ERR_STATE_CORRUPT_17001");
    refused(&["-q", "--ui-timeline", s(&t), "--use-filter", "x", "--filter-out", "-"], 2, "ERR_STATE_CORRUPT_17001");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"filters\": [", "not a byte of it changed");
    assert_eq!(names(&d), ["WS01.allymacb", "WS01.csv"]);
    // the tables of the timeline do not need it: they are written all the same
    let rows = out(&done(&["-q", "--ui-timeline", s(&t), "--filter-out", "-"]));
    assert_eq!(rows.lines().count(), 11);

    // the file of a case that does not read: the same, and the evidence run says it
    let case = folder("corrupt_case");
    std::fs::write(case.join("case.json"), "{}").unwrap();
    std::fs::write(case.join("case.agentc00pr"), "not json at all").unwrap();
    let body = bodyfile(&d);
    let csv = case.join("SRV01.csv");
    let o = ally(&["-f", s(&body), "--investigation-from", FROM, "-o", s(&csv)]);
    assert!(csv.is_file(), "the timeline is written whatever happens to the notes about it");
    assert!(err(&o).contains("ERR_STATE_CORRUPT_17001"), "{}", err(&o));
    assert_eq!(std::fs::read_to_string(case.join("case.agentc00pr")).unwrap(), "not json at all");
    for dir in [d, case] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written_is_err_state_write_and_nothing_is_left_behind() {
    use std::os::unix::fs::PermissionsExt;
    let d = folder("readonly");
    let t = timeline(&d, "WS01.csv", 10);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
    let o = ally(&["--state", s(&t), "--save-filter", "x", "--ui-filter", "temp"]);
    let said = out(&done(&["--state", s(&t)]));
    let left = names(&d);
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
    // (root writes anywhere: nothing to check then)
    if !o.status.success() {
        assert_eq!(o.status.code(), Some(2), "{}", err(&o));
        assert!(err(&o).contains("ERR_STATE_WRITE_17002") && err(&o).contains("WS01.allymacb"), "{}", err(&o));
        assert_eq!(left, ["WS01.csv"], "no temporary file, no lock file");
        assert!(said.contains("Nothing is kept yet"), "reading what is kept needs no writing: {said}");
    }
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn two_timelines_of_one_name_keep_each_its_own_file() {
    // WS01.csv and WS01.allymacb.csv both ask for WS01.allymacb: the file says whose it is
    // in its "timeline" key, and the other one takes the name with the extension twice
    let d = folder("doubled");
    let plain = timeline(&d, "WS01.csv", 10);
    let suffixed = timeline(&d, "WS01.allymacb.csv", 10);
    done(&["--state", s(&plain), "--save-filter", "of the plain one", "--ui-filter", "temp"]);
    done(&["--state", s(&suffixed), "--save-filter", "of the suffixed one", "--ui-filter", "tasks"]);
    assert_eq!(names(&d), ["WS01.allymacb", "WS01.allymacb.allymacb", "WS01.allymacb.csv", "WS01.csv"]);
    assert_eq!(json(&d.join("WS01.allymacb"))["timeline"], "WS01.csv");
    assert_eq!(json(&d.join("WS01.allymacb.allymacb"))["timeline"], "WS01.allymacb.csv");
    assert!(out(&done(&["--state", s(&plain), "--list-filters"])).starts_with("of the plain one\t"));
    assert!(out(&done(&["--state", s(&suffixed), "--list-filters"])).starts_with("of the suffixed one\t"));
    let said = out(&done(&["--state", s(&suffixed)]));
    assert!(said.contains("WS01.allymacb.allymacb"), "{said}");

    // alone in its folder, WS01.allymacb.csv has WS01.allymacb (never the doubled name)
    let alone = folder("doubled_alone");
    let t = timeline(&alone, "WS01.allymacb.csv", 10);
    done(&["--state", s(&t), "--save-filter", "x", "--ui-filter", "temp"]);
    assert_eq!(names(&alone), ["WS01.allymacb", "WS01.allymacb.csv"]);
    // a file left under the doubled name by an older layout is read, and put right by the next writing
    std::fs::rename(alone.join("WS01.allymacb"), alone.join("WS01.allymacb.allymacb")).unwrap();
    assert!(out(&done(&["--state", s(&t), "--list-filters"])).starts_with("x\t"), "read under its old name");
    done(&["--state", s(&t), "--save-filter", "y", "--ui-filter", "tasks"]);
    assert_eq!(names(&alone), ["WS01.allymacb", "WS01.allymacb.csv"]);
    assert_eq!(out(&done(&["--state", s(&t), "--list-filters"])).lines().count(), 2);

    // a file that is of a timeline with no other name to go to is never written over
    let taken = folder("doubled_taken");
    let csv = timeline(&taken, "WS01.csv", 10);
    let tsv = timeline(&taken, "WS01.tsv", 10);
    done(&["--state", s(&csv), "--save-filter", "of the csv", "--ui-filter", "temp"]);
    let before = std::fs::read(taken.join("WS01.allymacb")).unwrap();
    let said = refused(&["--state", s(&tsv), "--save-filter", "of the tsv", "--ui-filter", "tasks"], 2, "ERR_STATE_OTHER_17007");
    assert!(said.contains("Rename one of the two timelines"), "{said}");
    refused(&["--state", s(&tsv)], 2, "ERR_STATE_OTHER_17007");
    assert_eq!(std::fs::read(taken.join("WS01.allymacb")).unwrap(), before);
    assert_eq!(names(&taken), ["WS01.allymacb", "WS01.csv", "WS01.tsv"]);
    for dir in [d, alone, taken] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_hunt_table_of_before_next_to_the_timeline_is_read_and_stays_until_the_window_takes_it_in() {
    let d = folder("old_table");
    let body = bodyfile(&d);
    let csv = d.join("SRV01.csv");
    // as a run of an older allymacb left things: the timeline and NAME.hunt.csv beside it
    done(&["-q", "-f", s(&body), "--investigation-from", FROM, "-o", s(&csv), "--hunt-out", s(&d.join("SRV01.hunt.csv"))]);
    std::fs::remove_file(d.join("SRV01.allymacb")).unwrap();
    assert_eq!(names(&d), ["SRV01.csv", "SRV01.hunt.csv", "bodyfile.txt"]);
    let table = std::fs::read_to_string(d.join("SRV01.hunt.csv")).unwrap();
    // the tables with no window read it where it is and move nothing
    let findings = out(&done(&["-q", "--ui-timeline", s(&csv), "--findings-out", "-"]));
    assert!(findings.contains("/srv/touched"));
    assert_eq!(names(&d), ["SRV01.csv", "SRV01.hunt.csv", "bodyfile.txt"]);
    // it is not kept by allymacb yet, and --state says what is: nothing
    refused(&["--state", s(&csv), "--state-part", "hunt-table"], 1, "ERR_STATE_PART_17005");
    assert_eq!(names(&d), ["SRV01.csv", "SRV01.hunt.csv", "bodyfile.txt"]);
    assert_eq!(std::fs::read_to_string(d.join("SRV01.hunt.csv")).unwrap(), table);
    let _ = std::fs::remove_dir_all(d);
}

/// Held by the tests that start many processes writing one file: one of them at a time, so
/// that the processor they share does not make one wait for the file longer than the five
/// seconds a writer waits.
static MANY_PROCESSES: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Several processes at once on one file, each adding one to a number hundreds of times,
/// each addition a whole run of the routine (lock, read, change, write beside, rename): a
/// writing lost would leave the sum short.
#[test]
fn several_processes_writing_the_file_of_a_case_at_once_lose_no_writing() {
    const PROCESSES: u64 = 6;
    const TIMES: u64 = 300;
    let _one_at_a_time = MANY_PROCESSES.lock().unwrap_or_else(|e| e.into_inner());
    let d = folder("lossless");
    std::fs::write(d.join("case.json"), "{}").unwrap();
    let host = d.join("processed").join("WS01").join("allymacb");
    std::fs::create_dir_all(&host).unwrap();
    let timelines = [host.join("WS01.csv"), host.join("SRV01.csv")];
    std::fs::write(d.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "unknown": {"deep": [1, {"x": 2}]}, "timelines": {"other.csv": {"faramir": {"k": [1]}}}}"#).unwrap();
    let exe = env!("CARGO_BIN_EXE_allymacb");
    let children: Vec<std::process::Child> = (0..PROCESSES)
        .map(|i| {
            // three processes a timeline; two of the three as allymacb, one as another tool
            let tool = if i % 3 == 2 { "masstin" } else { "allymacb" };
            let timeline = &timelines[(i % 2) as usize];
            Command::new(exe).args(["--state", s(timeline), "--state-add", &format!("{}:n:{}", tool, TIMES)]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
        })
        .collect();
    for child in children {
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success(), "{}{}", out(&o), err(&o));
        assert!(err(&o).contains(&format!("{} addition(s)", TIMES)), "{}", err(&o));
    }
    let v = json(&d.join("case.agentc00pr"));
    let mut sum = 0;
    for (slot, timeline) in [("processed/WS01/allymacb/WS01.csv", 0u64), ("processed/WS01/allymacb/SRV01.csv", 1)] {
        for tool in ["allymacb", "masstin"] {
            let writers = (0..PROCESSES).filter(|i| i % 2 == timeline && (i % 3 == 2) == (tool == "masstin")).count() as u64;
            assert_eq!(v["timelines"][slot][tool]["n"].as_u64().unwrap_or(0), writers * TIMES, "{slot} {tool}: {v}");
            sum += writers * TIMES;
        }
    }
    assert_eq!(sum, PROCESSES * TIMES, "every process counted");
    assert_eq!(v["rev"], PROCESSES * TIMES, "and the file counted every writing");
    assert_eq!(v["unknown"], serde_json::json!({"deep": [1, {"x": 2}]}));
    assert_eq!(v["timelines"]["other.csv"], serde_json::json!({"faramir": {"k": [1]}}));
    assert_eq!(names(&d), ["case.agentc00pr", "case.json", "processed"], "no lock file and no temporary file is left");
    assert_eq!(names(&host), Vec::<String>::new(), "and nothing next to the timelines");

    // one after the other, two tools and two timelines: the same sums on top
    for (tool, timeline) in [("allymacb", 0), ("masstin", 0), ("allymacb", 1), ("masstin", 1)] {
        done(&["--state", s(&timelines[timeline]), "--state-add", &format!("{tool}:n:5")]);
    }
    let after = json(&d.join("case.agentc00pr"));
    assert_eq!(after["rev"], PROCESSES * TIMES + 20);
    assert_eq!(after["timelines"]["processed/WS01/allymacb/WS01.csv"]["masstin"]["n"].as_u64().unwrap(), v["timelines"]["processed/WS01/allymacb/WS01.csv"]["masstin"]["n"].as_u64().unwrap() + 5);

    // outside a case the same routine writes allymacb's own file: four processes, one number
    let plain = folder("lossless_own");
    let timeline = plain.join("WS01.csv");
    let children: Vec<std::process::Child> = (0..4).map(|_| Command::new(exe).args(["--state", s(&timeline), "--state-add", &format!("allymacb:n:{}", TIMES)]).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()).collect();
    for mut child in children {
        assert!(child.wait().unwrap().success());
    }
    assert_eq!(json(&plain.join("WS01.allymacb"))["n"], 4 * TIMES);
    assert_eq!(names(&plain), ["WS01.allymacb"]);
    // what --state-add is given wrong
    refused(&["--state", s(&timeline), "--state-add", "allymacb:n"], 1, "ERR_STATE_OPTIONS_17010");
    refused(&["--state", s(&timeline), "--state-add", "allymacb:n:many"], 1, "ERR_STATE_OPTIONS_17010");
    for dir in [d, plain] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

// ------------------------------------------------------------------ --state-adopt

/// Every file under a folder with its bytes, to say that nothing in it changed.
fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// `--state CSV --state-adopt FILE... --state-json`: the exit code and the object, which is
/// all there is on standard output.
fn adopt(csv: &Path, files: &[&Path]) -> (i32, serde_json::Value) {
    let mut args = vec!["--state", s(csv), "--state-adopt"];
    args.extend(files.iter().map(|f| s(f)));
    args.push("--state-json");
    let o = ally(&args);
    let text = out(&o);
    let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("standard output is not one JSON object ({e}):\n{text}\n{}", err(&o)));
    assert!(text.starts_with('{') && text.ends_with("}\n"), "{text}");
    assert_eq!(v["allymacb_adopt"], 1);
    assert_eq!(v["files"].as_array().unwrap().len(), files.len(), "one object a file given");
    for (f, given) in v["files"].as_array().unwrap().iter().zip(files) {
        assert_eq!(f["path"], s(given), "the path as it was given, in the order given");
        for k in ["kind", "outcome", "code", "key", "keys_taken", "keys_kept", "unread", "detail"] {
            assert!(f.get(k).is_some(), "{k} is in every file: {f}");
        }
        assert!(["taken", "kept_existing", "empty", "unreadable", "not_mine", "document", "stale", "not_written"].contains(&f["outcome"].as_str().unwrap()), "{f}");
        assert_eq!(f["code"].is_null(), f["outcome"] == "taken", "a code for every file that was not taken, none for one that was: {f}");
    }
    assert!(err(&o).contains("Kept in: "), "the lines for a person are on standard error: {}", err(&o));
    (o.status.code().unwrap(), v)
}

fn outcomes(v: &serde_json::Value) -> Vec<(String, String)> {
    v["files"].as_array().unwrap().iter().map(|f| (f["outcome"].as_str().unwrap().to_string(), f["code"].as_str().unwrap_or("").to_string())).collect()
}

fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

/// What an older allymacb left in a results folder for `SRV01.csv`: the timeline, the
/// hunt's table beside it (`SRV01.hunt.csv`) and allymacb's own file with the same table
/// packed, a saved filter and how the window was left. The folder and the text of the table.
fn origin(tag: &str) -> (PathBuf, String) {
    let d = folder(tag);
    let body = bodyfile(&d);
    let csv = d.join("SRV01.csv");
    done(&["-q", "-f", s(&body), "--investigation-from", FROM, "-o", s(&csv), "--hunt-out", s(&d.join("SRV01.hunt.csv"))]);
    std::fs::remove_file(&body).unwrap();
    done(&["-q", "--state", s(&csv), "--save-filter", "touched", "--ui-filter", "touched"]);
    let own = d.join("SRV01.allymacb");
    let mut v = json(&own);
    v["window"] = serde_json::json!({"view": "hunt", "filter": "srv", "row": {"file": "SRV01.csv", "record": 3, "key": 77}, "later": {"deep": [1, {"x": 2}]}});
    v["agentc00pr"] = serde_json::json!({"case": "/cases/of-the-original"});
    v["theirs"] = serde_json::json!([1, 2, 3]);
    std::fs::write(&own, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let table = std::fs::read_to_string(d.join("SRV01.hunt.csv")).unwrap();
    assert!(table.lines().count() > 1);
    (d, table)
}

/// A case of agentc00pr with the timeline of `origin` copied into it as agentc00pr copies
/// it: `processed/SRV01/allymacb/SRV01.allymacb.csv`, and nothing else.
fn case_with_copy(tag: &str, from: &Path) -> (PathBuf, PathBuf) {
    let case = folder(tag);
    std::fs::write(case.join("case.json"), r#"{"name": "example"}"#).unwrap();
    let tool = case.join("processed").join("SRV01").join("allymacb");
    std::fs::create_dir_all(&tool).unwrap();
    let csv = tool.join("SRV01.allymacb.csv");
    std::fs::copy(from.join("SRV01.csv"), &csv).unwrap();
    (case, csv)
}

const SLOT: &str = "processed/SRV01/allymacb/SRV01.allymacb.csv";

#[test]
fn adopt_takes_every_kind_into_the_case_from_another_folder_and_name_and_leaves_the_files_given_as_they_were() {
    let (old, table) = origin("adopt_origin");
    // more of what a results folder can hold: a per-timeline file of agentc00pr's of before,
    // a summary of --resident-report, the file of another tool, the file of a whole case
    std::fs::write(old.join("SRV01.agentc00pr"), r#"{"agentc00pr_file": 1, "allymacb": {"timeline": "SRV01.csv", "filters": [{"name": "of the agent file", "filter": "x"}], "pinned": {"a": 1}}, "masstin": {"views": [1]}}"#).unwrap();
    std::fs::write(old.join("resident.txt"), "=== Resident Files Extraction Summary ===\nDestination: out\nTotal resident files extracted: 3\n").unwrap();
    std::fs::write(old.join("SRV01.masstin"), r#"{"views": [1]}"#).unwrap();
    std::fs::write(old.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "timelines": {}}"#).unwrap();
    let (case, csv) = case_with_copy("adopt_case", &old);
    let tool = csv.parent().unwrap().to_path_buf();
    // the file of the case as agentc00pr and another tool left it
    std::fs::write(case.join("case.agentc00pr"), format!(r#"{{"agentc00pr_file": 2, "rev": 7, "agentc00pr": {{"opened": 3}}, "timelines": {{"{SLOT}": {{"caarea": {{"window": {{"view": "tree"}}}}}}, "other.csv": {{"masstin": {{"notes": [1]}}}}}}}}"#)).unwrap();
    let before = snapshot(&old);
    let given = [old.join("SRV01.hunt.csv"), old.join("SRV01.allymacb"), old.join("SRV01.agentc00pr"), old.join("resident.txt"), old.join("SRV01.masstin"), old.join("case.agentc00pr")];
    let given: Vec<&Path> = given.iter().map(|p| p.as_path()).collect();

    let (exit, report) = adopt(&csv, &given);
    assert_eq!(exit, 0, "{report}");
    assert_eq!(report["timeline"], s(&std::fs::canonicalize(&csv).unwrap()));
    assert_eq!(report["kept_in"], s(&case.join("case.agentc00pr")));
    assert_eq!(report["slot"], SLOT);
    assert_eq!((report["changed"].clone(), report["rev"].clone(), report["error"].clone()), (serde_json::json!(true), serde_json::json!(8), serde_json::Value::Null), "one writing for all the files");
    let kinds: Vec<&str> = report["files"].as_array().unwrap().iter().map(|f| f["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["hunt_table", "state", "agentc00pr_state", "resident_report", "other", "agentc00pr_state"]);
    assert_eq!(outcomes(&report), [("taken", ""), ("taken", ""), ("taken", ""), ("document", "ERR_STATE_ADOPT_DOCUMENT_17018"), ("not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017"), ("not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017")].map(|(a, b)| (a.to_string(), b.to_string())));
    let files = report["files"].as_array().unwrap();
    // the table: under its key, in the cache of the case
    assert_eq!((files[0]["key"].clone(), strings(&files[0]["keys_taken"])), (serde_json::json!("hunt"), vec!["hunt".to_string()]));
    assert!(files[0]["detail"].as_str().unwrap().contains("cache"), "{}", files[0]["detail"]);
    // allymacb's own file: its keys but for the ones that name the other timeline; the table in it is the one just taken
    assert_eq!(files[1]["key"], serde_json::Value::Null);
    assert_eq!(strings(&files[1]["keys_taken"]), ["filters", "theirs", "window"]);
    assert_eq!(strings(&files[1]["keys_kept"]), ["hunt"]);
    // the per-timeline file of agentc00pr's: allymacb's object alone, and not over what was just taken
    assert_eq!(strings(&files[2]["keys_taken"]), ["pinned"]);
    assert_eq!(strings(&files[2]["keys_kept"]), ["filters"]);

    // the files given are as they were, byte for byte, and nothing is next to the timeline
    assert_eq!(snapshot(&old), before);
    assert_eq!(names(&tool), ["SRV01.allymacb.csv"]);
    assert_eq!(names(&case), ["cache", "case.agentc00pr", "case.json", "processed"]);
    assert_eq!(std::fs::read_to_string(case.join("case.json")).unwrap(), r#"{"name": "example"}"#);
    // what is in the file of the case: allymacb's object of this timeline, the rest as found
    let whole = json(&case.join("case.agentc00pr"));
    assert_eq!((whole["agentc00pr"].clone(), whole["agentc00pr_file"].clone(), whole["rev"].clone()), (serde_json::json!({"opened": 3}), serde_json::json!(2), serde_json::json!(8)));
    assert_eq!(whole["timelines"]["other.csv"], serde_json::json!({"masstin": {"notes": [1]}}));
    assert_eq!(whole["timelines"][SLOT]["caarea"], serde_json::json!({"window": {"view": "tree"}}));
    let mine = &whole["timelines"][SLOT]["allymacb"];
    assert_eq!(mine["timeline"], "SRV01.allymacb.csv", "it names this timeline, not the one the files were of");
    assert!(mine.get("agentc00pr").is_none(), "the case the other timeline was taken to is not this one's");
    assert!(mine.get("hunt").is_none(), "the table is not in the file every tool reads");
    assert_eq!(mine["filters"], serde_json::json!([{"name": "touched", "filter": "path:touched"}]));
    assert_eq!(mine["theirs"], serde_json::json!([1, 2, 3]));
    assert_eq!(mine["pinned"], serde_json::json!({"a": 1}));
    assert_eq!(mine["window"], serde_json::json!({"view": "hunt", "filter": "srv", "row": {"file": "SRV01.allymacb.csv", "record": 3, "key": 77}, "later": {"deep": [1, {"x": 2}]}}), "as found, the row picked named with this timeline's file");
    // and it is used from there: the table byte for byte, the findings with their rank and p, the saved filter
    assert_eq!(out(&done(&["--state", s(&csv), "--state-part", "hunt-table"])), table);
    let with_kept = out(&done(&["-q", "--ui-timeline", s(&csv), "--findings-out", "-"]));
    let with_named = out(&done(&["-q", "--ui-timeline", s(&csv), "--ui-hunt", s(&old.join("SRV01.hunt.csv")), "--findings-out", "-"]));
    assert_eq!(with_kept, with_named);
    assert!(out(&done(&["--state", s(&csv), "--list-filters"])).starts_with("touched\t"));

    // a second run changes nothing: the same bytes, the same rev
    let kept = snapshot(&case);
    let (exit, report) = adopt(&csv, &given);
    assert_eq!(exit, 0);
    assert_eq!((report["changed"].clone(), report["rev"].clone()), (serde_json::json!(false), serde_json::json!(8)));
    let kept_code = "ERR_STATE_ADOPT_KEPT_17015";
    assert_eq!(outcomes(&report)[..3], [("kept_existing", kept_code), ("kept_existing", kept_code), ("kept_existing", kept_code)].map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(report["files"][0]["detail"].as_str().unwrap().contains("the same as the file's"), "{}", report["files"][0]["detail"]);
    assert_eq!(strings(&report["files"][1]["keys_kept"]), ["filters", "hunt", "theirs", "window"]);
    assert_eq!(snapshot(&case), kept);
    assert_eq!(snapshot(&old), before);
    for dir in [old, case] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_outside_a_case_writes_the_own_file_and_says_it_to_a_person() {
    let (old, table) = origin("adopt_plain_origin");
    let d = folder("adopt_plain");
    let csv = d.join("copy of srv.csv");
    std::fs::copy(old.join("SRV01.csv"), &csv).unwrap();
    let before = snapshot(&old);
    // for a person: lines on standard output, nothing of JSON
    let o = done(&["--state", s(&csv), "--state-adopt", s(&old.join("SRV01.allymacb"))]);
    let said = out(&o);
    assert!(said.contains(&format!("Kept in: {}", d.join("copy of srv.allymacb").display())), "{said}");
    assert!(said.contains("SRV01.allymacb: taken: read into") && said.contains("`filters`, `hunt`, `theirs`, `window`") && said.contains("1 of 1 file(s) taken; the files given are as they were"), "{said}");
    assert!(!said.contains("allymacb_adopt"));
    assert_eq!(names(&d), ["copy of srv.allymacb", "copy of srv.csv"], "the timeline and one file");
    let own = json(&d.join("copy of srv.allymacb"));
    assert_eq!(own["timeline"], "copy of srv.csv");
    assert!(own.get("agentc00pr").is_none());
    assert_eq!(own["hunt"]["of"]["timeline"], "copy of srv.csv", "the table packed in the file is taken as the table of this timeline");
    assert_eq!(out(&done(&["--state", s(&csv), "--state-part", "hunt-table"])), table);
    assert_eq!(snapshot(&old), before);
    // the table beside the original, after it: the timeline has one, which stays
    let bytes = std::fs::read(d.join("copy of srv.allymacb")).unwrap();
    let (exit, report) = adopt(&csv, &[&old.join("SRV01.hunt.csv")]);
    assert_eq!((exit, outcomes(&report)), (0, vec![("kept_existing".to_string(), "ERR_STATE_ADOPT_KEPT_17015".to_string())]));
    assert_eq!((report["slot"].clone(), report["changed"].clone(), report["rev"].clone()), (serde_json::Value::Null, serde_json::json!(false), serde_json::json!(0)), "no slot outside a case, and a file of allymacb's own counts no writings");
    assert_eq!(std::fs::read(d.join("copy of srv.allymacb")).unwrap(), bytes);
    // the table alone, for a timeline nothing is kept of yet: the own file is made for it
    let d2 = folder("adopt_plain_table");
    let csv2 = d2.join("WS01.csv");
    std::fs::copy(old.join("SRV01.csv"), &csv2).unwrap();
    let (exit, report) = adopt(&csv2, &[&old.join("SRV01.hunt.csv")]);
    assert_eq!((exit, outcomes(&report)), (0, vec![("taken".to_string(), String::new())]));
    assert_eq!(report["kept_in"], s(&d2.join("WS01.allymacb")));
    assert_eq!(names(&d2), ["WS01.allymacb", "WS01.csv"]);
    assert_eq!(out(&done(&["--state", s(&csv2), "--state-part", "hunt-table"])), table);
    assert_eq!(snapshot(&old), before);
    for dir in [old, d, d2] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_leaves_alone_what_is_absent_empty_corrupt_or_of_another_timeline_and_still_takes_the_rest() {
    let (old, table) = origin("adopt_bad_origin");
    let (case, csv) = case_with_copy("adopt_bad_case", &old);
    let bad = folder("adopt_bad");
    let w = |name: &str, bytes: &[u8]| {
        let p = bad.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    };
    let header = table.lines().next().unwrap().to_string();
    let kept_table = json(&old.join("SRV01.allymacb"))["hunt"].clone();
    let mut cut = kept_table.clone();
    cut["table"] = serde_json::json!("AAAA");
    let mut other_content = kept_table.clone();
    other_content["of"]["rows"] = serde_json::json!(3);
    std::fs::create_dir_all(bad.join("folder.allymacb")).unwrap();
    let cases: Vec<(PathBuf, &str, &str, &str)> = vec![
        (bad.join("none.hunt.csv"), "hunt_table", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("zero.hunt.csv", b""), "hunt_table", "empty", "ERR_STATE_ADOPT_EMPTY_17016"),
        (w("blank.hunt.csv", b"\n\n  \n"), "hunt_table", "empty", "ERR_STATE_ADOPT_EMPTY_17016"),
        (w("header.hunt.csv", format!("{header}\n").as_bytes()), "hunt_table", "empty", "ERR_STATE_ADOPT_EMPTY_17016"),
        (w("another.hunt.csv", b"a,b\n1,2\n"), "hunt_table", "not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017"),
        (w("bytes.hunt.csv", &[0xff, 0xfe, 0x00, 0x9f, 0x92]), "hunt_table", "unreadable", "ERR_STATE_ADOPT_17003"),
        // the table of another timeline: its records are not among the ones flagged here
        (w("WS09.hunt.csv", table.replace("meta=9", "meta=5559").as_bytes()), "hunt_table", "stale", "ERR_STATE_STALE_17006"),
        (bad.join("none.allymacb"), "state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (bad.join("folder.allymacb"), "state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("zero.allymacb", b""), "state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("cut.allymacb", b"{\"window\": "), "state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("list.allymacb", b"[1, 2]"), "state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("nothing.allymacb", b"{}"), "state", "empty", "ERR_STATE_ADOPT_EMPTY_17016"),
        (w("name.allymacb", br#"{"timeline": "WS09.csv", "agentc00pr": {"case": "/cases/x"}, "window": null}"#), "state", "empty", "ERR_STATE_ADOPT_EMPTY_17016"),
        // a table packed in a state file, of another content of the timeline, and one that does not unpack
        (w("content.allymacb", serde_json::json!({"timeline": "WS09.csv", "hunt": other_content}).to_string().as_bytes()), "state", "stale", "ERR_STATE_STALE_17006"),
        (w("packed.allymacb", serde_json::json!({"timeline": "WS09.csv", "hunt": cut}).to_string().as_bytes()), "state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("masstin.agentc00pr", br#"{"agentc00pr_file": 1, "masstin": {"views": [1]}}"#), "agentc00pr_state", "not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017"),
        (w("odd.agentc00pr", br#"{"agentc00pr_file": 1, "allymacb": [1, 2]}"#), "agentc00pr_state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("words.agentc00pr", b"not json at all"), "agentc00pr_state", "unreadable", "ERR_STATE_ADOPT_17003"),
        (w("WS09.views.json", br#"{"views": []}"#), "other", "not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017"),
        (bad.join("no such file.txt"), "other", "not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017"),
        (w("timeline.csv", std::fs::read(&csv).unwrap().as_slice()), "other", "not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017"),
        // and among them one that is good, with a table of another content beside a filter
        (w("good.allymacb", serde_json::json!({"timeline": "WS09.csv", "filters": [{"name": "exe", "filter": ".exe"}], "hunt": json(&bad.join("content.allymacb"))["hunt"].clone()}).to_string().as_bytes()), "state", "taken", ""),
    ];
    let before = snapshot(&bad);
    let given: Vec<&Path> = cases.iter().map(|c| c.0.as_path()).collect();
    let (exit, report) = adopt(&csv, &given);
    assert_eq!(exit, 0, "every file was taken or left for a reason that is said: {report}");
    for (f, (path, kind, outcome, code)) in report["files"].as_array().unwrap().iter().zip(&cases) {
        assert_eq!((f["kind"].as_str().unwrap(), f["outcome"].as_str().unwrap(), f["code"].as_str().unwrap_or("")), (*kind, *outcome, *code), "{}: {f}", path.display());
        assert!(f["detail"].as_str().unwrap().len() > 20, "{f}");
    }
    let good = report["files"].as_array().unwrap().last().unwrap();
    assert_eq!(strings(&good["keys_taken"]), ["filters"]);
    assert!(good["detail"].as_str().unwrap().contains("another content"), "the table left out is said: {good}");
    assert_eq!((report["changed"].clone(), report["error"].clone(), report["rev"].clone()), (serde_json::json!(true), serde_json::Value::Null, serde_json::json!(1)));
    assert_eq!(snapshot(&bad), before, "not a byte of any of them changed");
    assert_eq!(names(&case), ["case.agentc00pr", "case.json", "processed"], "no table was taken: no cache");
    assert_eq!(json(&case.join("case.agentc00pr"))["timelines"][SLOT]["allymacb"], serde_json::json!({"timeline": "SRV01.allymacb.csv", "filters": [{"name": "exe", "filter": ".exe"}]}));
    // with nothing to take, nothing is made
    let (case2, csv2) = case_with_copy("adopt_bad_case2", &old);
    let (exit, report) = adopt(&csv2, &given[..given.len() - 1]);
    assert_eq!(exit, 0);
    assert_eq!((report["changed"].clone(), report["error"].clone(), report["rev"].clone()), (serde_json::json!(false), serde_json::Value::Null, serde_json::Value::Null));
    assert_eq!(names(&case2), ["case.json", "processed"]);
    for dir in [old, case, case2, bad] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_never_writes_over_what_is_kept() {
    let (old, _) = origin("adopt_kept_origin");
    // inside a case: a filter saved in the case, and a table kept of another content
    let (case, csv) = case_with_copy("adopt_kept_case", &old);
    done(&["-q", "--state", s(&csv), "--save-filter", "of the case", "--ui-filter", "base"]);
    let cache = case.join("cache").join("allymacb").join("processed").join("SRV01").join("allymacb").join("SRV01.allymacb.csv.json");
    std::fs::create_dir_all(cache.parent().unwrap()).unwrap();
    std::fs::write(&cache, r#"{"cache_format": 1, "tool": "allymacb", "hunt": {"format": 1, "of": {"rows": 3, "mark": "00"}, "count": 0, "packing": "csv.deflate.base64", "table": "AAAA"}}"#).unwrap();
    let kept = snapshot(&case);
    let (exit, report) = adopt(&csv, &[&old.join("SRV01.hunt.csv"), &old.join("SRV01.allymacb")]);
    assert_eq!(exit, 0);
    assert_eq!(report["files"][0]["outcome"], "kept_existing");
    assert!(report["files"][0]["detail"].as_str().unwrap().contains("not the same as the file's"), "{}", report["files"][0]["detail"]);
    // the keys the timeline has not are taken; the ones it has stay
    assert_eq!(report["files"][1]["outcome"], "taken");
    assert_eq!(strings(&report["files"][1]["keys_taken"]), ["theirs", "window"]);
    assert_eq!(strings(&report["files"][1]["keys_kept"]), ["filters", "hunt"]);
    assert_eq!(std::fs::read(&cache).unwrap(), kept.iter().find(|(p, _)| *p == cache).unwrap().1, "the table kept is as it was");
    assert_eq!(json(&case.join("case.agentc00pr"))["timelines"][SLOT]["allymacb"]["filters"], serde_json::json!([{"name": "of the case", "filter": "path:base"}]));
    for dir in [old, case] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_ends_with_2_when_what_is_kept_cannot_be_written() {
    let (old, _) = origin("adopt_fail_origin");
    let before = snapshot(&old);
    // the file of the case does not read: it is never written over
    let (case, csv) = case_with_copy("adopt_fail_case", &old);
    std::fs::write(case.join("case.agentc00pr"), "not json at all").unwrap();
    let (exit, report) = adopt(&csv, &[&old.join("SRV01.allymacb"), &old.join("SRV01.masstin")]);
    assert_eq!(exit, 2, "{report}");
    assert_eq!(outcomes(&report), [("not_written", "ERR_STATE_CORRUPT_17001"), ("not_mine", "ERR_STATE_ADOPT_NOT_MINE_17017")].map(|(a, b)| (a.to_string(), b.to_string())));
    assert!(report["error"].as_str().unwrap().starts_with("[ERR_STATE_CORRUPT_17001]"), "{report}");
    assert_eq!((report["changed"].clone(), report["rev"].clone()), (serde_json::json!(false), serde_json::Value::Null));
    assert_eq!(std::fs::read_to_string(case.join("case.agentc00pr")).unwrap(), "not json at all");
    // without --state-json the same exit code, and the code on standard error
    let said = refused(&["--state", s(&csv), "--state-adopt", s(&old.join("SRV01.allymacb"))], 2, "ERR_STATE_CORRUPT_17001");
    assert!(said.contains("not_written") && said.contains("Not written: "), "{said}");

    // the name this timeline would use is the file of another timeline
    let taken = folder("adopt_fail_other");
    let (a, b) = (taken.join("WS01.csv"), taken.join("WS01.tsv"));
    std::fs::copy(old.join("SRV01.csv"), &a).unwrap();
    std::fs::copy(old.join("SRV01.csv"), &b).unwrap();
    done(&["-q", "--state", s(&a), "--save-filter", "of the csv", "--ui-filter", "temp"]);
    let bytes = std::fs::read(taken.join("WS01.allymacb")).unwrap();
    let (exit, report) = adopt(&b, &[&old.join("SRV01.allymacb")]);
    assert_eq!((exit, outcomes(&report)), (2, vec![("not_written".to_string(), "ERR_STATE_OTHER_17007".to_string())]));
    assert_eq!(std::fs::read(taken.join("WS01.allymacb")).unwrap(), bytes);

    // a folder that cannot be written
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = folder("adopt_fail_readonly");
        let csv = locked.join("WS01.csv");
        std::fs::copy(old.join("SRV01.csv"), &csv).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
        let (exit, report) = adopt(&csv, &[&old.join("SRV01.allymacb"), &old.join("SRV01.hunt.csv")]);
        let left = names(&locked);
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        // (root writes anywhere: nothing to check then)
        if exit != 0 {
            assert_eq!(exit, 2);
            assert_eq!(outcomes(&report), [("not_written", "ERR_STATE_WRITE_17002"), ("not_written", "ERR_STATE_WRITE_17002")].map(|(a, b)| (a.to_string(), b.to_string())));
            assert!(report["error"].as_str().unwrap().contains("ERR_STATE_WRITE_17002"));
            assert_eq!(left, ["WS01.csv"], "no temporary file is left");
        }
        let _ = std::fs::remove_dir_all(locked);
    }
    assert_eq!(snapshot(&old), before);
    for dir in [old, case, taken] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_takes_a_part_this_allymacb_does_not_read_as_found_and_every_later_writing_keeps_it() {
    let (old, _) = origin("adopt_unread_origin");
    // as a later allymacb could leave it: a span and a saved filter of a kind this one does not know
    let newer = old.join("WS09.allymacb");
    std::fs::write(&newer, r#"{"timeline": "WS09.csv", "window": {"filter": "srv", "span": "decade", "widths": {"size": "wide", "file_name": 400}}, "filters": [{"name": "new kind", "filter": {"all": ["x"]}}, {"name": "exe", "filter": ".exe"}]}"#).unwrap();
    for inside in [true, false] {
        let (d, csv) = if inside {
            case_with_copy("adopt_unread_case", &old)
        } else {
            let d = folder("adopt_unread_plain");
            std::fs::copy(old.join("SRV01.csv"), d.join("SRV01.csv")).unwrap();
            (d.clone(), d.join("SRV01.csv"))
        };
        let (exit, report) = adopt(&csv, &[&newer]);
        assert_eq!((exit, outcomes(&report)), (0, vec![("taken".to_string(), String::new())]));
        assert_eq!(strings(&report["files"][0]["unread"]), ["window.span", "window.widths.size", "filters[0]"]);
        assert!(report["files"][0]["detail"].as_str().unwrap().contains("ERR_STATE_UNREAD_17014"), "{report}");
        let home = PathBuf::from(report["kept_in"].as_str().unwrap());
        let mine = |v: &serde_json::Value| if inside { v["timelines"][SLOT]["allymacb"].clone() } else { v.clone() };
        let taken = mine(&json(&home));
        assert_eq!(taken["window"], serde_json::json!({"filter": "srv", "span": "decade", "widths": {"size": "wide", "file_name": 400}}), "as found");
        // --state says which parts, with the code, and still ends with 0: the rest is in use
        let o = done(&["--state", s(&csv)]);
        let said = out(&o);
        assert!(said.contains("[ERR_STATE_UNREAD_17014] 3 parts") && said.contains("`window.span`, `window.widths.size`, `filters[0]`") && said.contains("written back as found"), "{said}");
        assert_eq!(out(&done(&["--state", s(&csv), "--list-filters"])), "exe\t.exe\t\t\n", "the filter that reads is listed");
        let rows = out(&done(&["-q", "--ui-timeline", s(&csv), "--use-filter", "exe", "--filter-out", "-"]));
        assert_eq!(rows.lines().count(), 1, "and used (no row of this timeline is an .exe)");
        // later writings of this allymacb leave the parts it does not read exactly as found
        done(&["-q", "--state", s(&csv), "--save-filter", "touched", "--ui-filter", "touched"]);
        done(&["-q", "--state", s(&csv), "--rename-filter", "exe=executables"]);
        done(&["-q", "--state", s(&csv), "--delete-filter", "touched"]);
        let said = refused(&["--state", s(&csv), "--save-filter", "New Kind", "--ui-filter", "x"], 2, "ERR_STATE_UNREAD_17014");
        assert!(said.contains("not written over"), "{said}");
        refused(&["--state", s(&csv), "--rename-filter", "new kind=mine"], 2, "ERR_STATE_UNREAD_17014");
        let after = mine(&json(&home));
        assert_eq!(after["window"], taken["window"]);
        assert_eq!(after["filters"], serde_json::json!([{"name": "new kind", "filter": {"all": ["x"]}}, {"name": "executables", "filter": ".exe"}]));
        // a picture of the window opens on it and writes nothing
        let bytes = std::fs::read(&home).unwrap();
        let shot = old.join(format!("shot{inside}.png"));
        let o = ally(&["--ui", "--ui-timeline", s(&csv), "--ui-renderer", "picture", "--ui-shot", s(&shot), "--ui-shot-after", "0"]);
        if allymacb::desk::has_window() {
            assert!(o.status.success() && shot.is_file(), "{}", err(&o));
            assert_eq!(std::fs::read(&home).unwrap(), bytes);
        }
        let _ = std::fs::remove_dir_all(d);
    }
    // what is kept under `filters` is not a list at all: nothing is saved into it, not a byte changes
    let d = folder("adopt_unread_whole");
    let csv = timeline(&d, "WS01.csv", 10);
    std::fs::write(d.join("WS01.allymacb"), r#"{"timeline": "WS01.csv", "filters": {"by_name": {}}, "window": "compact"}"#).unwrap();
    let bytes = std::fs::read(d.join("WS01.allymacb")).unwrap();
    refused(&["--state", s(&csv), "--save-filter", "x", "--ui-filter", "temp"], 2, "ERR_STATE_UNREAD_17014");
    let said = out(&done(&["--state", s(&csv)]));
    assert!(said.contains("`window`, `filters`"), "{said}");
    assert_eq!(std::fs::read(d.join("WS01.allymacb")).unwrap(), bytes);
    for dir in [old, d] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_only_reads_a_file_given_that_is_the_timelines_own_file_of_before() {
    let (old, _) = origin("adopt_own_origin");
    // inside a case, the own file of before is next to the timeline and is the one given:
    // a window would move it into the file of the case and remove it; --state-adopt copies
    let (case, csv) = case_with_copy("adopt_own_case", &old);
    let tool = csv.parent().unwrap().to_path_buf();
    let beside = tool.join("SRV01.allymacb");
    std::fs::write(&beside, r#"{"timeline": "SRV01.allymacb.csv", "filters": [{"name": "exe", "filter": ".exe"}]}"#).unwrap();
    let bytes = std::fs::read(&beside).unwrap();
    let (exit, report) = adopt(&csv, &[&beside]);
    assert_eq!((exit, outcomes(&report)), (0, vec![("taken".to_string(), String::new())]));
    assert_eq!(std::fs::read(&beside).unwrap(), bytes, "still there, as it was");
    assert_eq!(names(&tool), ["SRV01.allymacb", "SRV01.allymacb.csv"]);
    assert_eq!(json(&case.join("case.agentc00pr"))["timelines"][SLOT]["allymacb"]["filters"][0]["name"], "exe");
    // outside a case, the file under the doubled name given for its own timeline
    let d = folder("adopt_own_plain");
    let csv = d.join("WS01.allymacb.csv");
    std::fs::copy(old.join("SRV01.csv"), &csv).unwrap();
    let doubled = d.join("WS01.allymacb.allymacb");
    std::fs::write(&doubled, r#"{"timeline": "WS01.allymacb.csv", "filters": [{"name": "exe", "filter": ".exe"}]}"#).unwrap();
    let (exit, report) = adopt(&csv, &[&doubled]);
    assert_eq!(exit, 0, "{report}");
    assert_eq!(std::fs::read_to_string(&doubled).unwrap(), r#"{"timeline": "WS01.allymacb.csv", "filters": [{"name": "exe", "filter": ".exe"}]}"#);
    assert!(out(&done(&["--state", s(&csv), "--list-filters"])).starts_with("exe\t"));
    for dir in [old, case, d] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn adopt_is_asked_for_one_timeline_that_is_there_with_files_to_take() {
    let d = folder("adopt_options");
    let t = timeline(&d, "WS01.csv", 10);
    let said = refused(&["--state", s(&d.join("none.csv")), "--state-adopt", s(&d.join("x.allymacb"))], 1, "ERR_STATE_OPTIONS_17010");
    assert!(said.contains("is not a file"), "{said}");
    refused(&["--state", s(&t), "--state-json"], 1, "ERR_STATE_OPTIONS_17010");
    refused(&["--state", s(&t), "--state-part", "all", "--state-json"], 1, "ERR_STATE_OPTIONS_17010");
    refused(&["--state-adopt", s(&d.join("x.allymacb"))], 1, "ERR_STATE_OPTIONS_17010");
    refused(&["--state", s(&t), "--state-adopt", s(&d.join("x.allymacb")), "--list-filters"], 1, "ERR_STATE_OPTIONS_17010");
    refused(&["--state", s(&t), "--state-adopt", s(&d.join("x.allymacb")), "--ui-timeline", s(&t)], 1, "ERR_STATE_OPTIONS_17010");
    // no file after the option is a mistake of the command line itself
    assert!(!ally(&["--state", s(&t), "--state-adopt"]).status.success());
    // the option given twice is the same as its files given after one
    let (a, b) = (d.join("a.allymacb"), d.join("b.allymacb"));
    std::fs::write(&a, r#"{"filters": [{"name": "exe", "filter": ".exe"}]}"#).unwrap();
    std::fs::write(&b, r#"{"window": {"view": "hunt"}}"#).unwrap();
    let o = done(&["--state", s(&t), "--state-adopt", s(&a), "--state-adopt", s(&b), "--state-json"]);
    let v: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
    assert_eq!(outcomes(&v), [("taken", ""), ("taken", "")].map(|(a, b)| (a.to_string(), b.to_string())));
    assert_eq!(json(&d.join("WS01.allymacb")), serde_json::json!({"timeline": "WS01.csv", "filters": [{"name": "exe", "filter": ".exe"}], "window": {"view": "hunt"}}));
    assert_eq!(names(&d), ["WS01.allymacb", "WS01.csv", "a.allymacb", "b.allymacb"]);
    let _ = std::fs::remove_dir_all(d);
}

/// Several adopters of the same files and other writers of the same file of a case, all at
/// once: no addition of the writers is lost, and each key is taken by exactly one adopter.
#[test]
fn adopt_at_the_same_time_as_other_writers_loses_nothing_and_takes_each_key_once() {
    const ADOPTERS: usize = 5;
    const WRITERS: u64 = 4;
    const TIMES: u64 = 150;
    let _one_at_a_time = MANY_PROCESSES.lock().unwrap_or_else(|e| e.into_inner());
    let (old, table) = origin("adopt_race_origin");
    let (case, csv) = case_with_copy("adopt_race_case", &old);
    std::fs::write(case.join("case.agentc00pr"), r#"{"agentc00pr_file": 2, "unknown": {"deep": [1, {"x": 2}]}, "timelines": {"other.csv": {"faramir": {"k": [1]}}}}"#).unwrap();
    let before = snapshot(&old);
    let exe = env!("CARGO_BIN_EXE_allymacb");
    let writers: Vec<std::process::Child> = (0..WRITERS)
        .map(|i| {
            // two as allymacb on the timeline being adopted for, two as another tool
            let tool = if i % 2 == 0 { "allymacb" } else { "masstin" };
            Command::new(exe).args(["--state", s(&csv), "--state-add", &format!("{}:n:{}", tool, TIMES)]).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().unwrap()
        })
        .collect();
    let adopters: Vec<std::process::Child> = (0..ADOPTERS).map(|_| Command::new(exe).args(["--state", s(&csv), "--state-adopt", s(&old.join("SRV01.allymacb")), s(&old.join("SRV01.hunt.csv")), "--state-json"]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()).collect();
    let mut took_keys = 0;
    let mut took_table = 0;
    for child in adopters {
        let o = child.wait_with_output().unwrap();
        assert_eq!(o.status.code(), Some(0), "{}{}", out(&o), err(&o));
        let v: serde_json::Value = serde_json::from_str(&out(&o)).unwrap();
        assert!(v["error"].is_null());
        let state = &v["files"][0];
        let (taken, kept) = (strings(&state["keys_taken"]), strings(&state["keys_kept"]));
        // the keys of the object go in one writing: all of them to one adopter
        let object_keys: Vec<&String> = taken.iter().filter(|k| *k != "hunt").collect();
        assert!(object_keys.is_empty() || object_keys.len() == 3, "all or none: {v}");
        took_keys += usize::from(object_keys.len() == 3);
        assert_eq!(taken.len() + kept.len(), 4, "{v}");
        took_table += usize::from(taken.iter().any(|k| k == "hunt") || strings(&v["files"][1]["keys_taken"]).iter().any(|k| k == "hunt"));
    }
    for child in writers {
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success(), "{}", err(&o));
    }
    assert_eq!(took_keys, 1, "`filters`, `theirs` and `window` were taken by exactly one adopter");
    assert!(took_table >= 1, "the table was taken");
    let whole = json(&case.join("case.agentc00pr"));
    let slot = &whole["timelines"][SLOT];
    assert_eq!(slot["allymacb"]["n"], 2 * TIMES, "no addition of allymacb's writers was lost: {whole}");
    assert_eq!(slot["masstin"]["n"], 2 * TIMES, "nor of the other tool's");
    assert_eq!(slot["allymacb"]["filters"], serde_json::json!([{"name": "touched", "filter": "path:touched"}]));
    assert_eq!(slot["allymacb"]["theirs"], serde_json::json!([1, 2, 3]));
    assert_eq!(slot["allymacb"]["window"]["view"], "hunt");
    assert_eq!(whole["rev"], WRITERS * TIMES + 1, "every addition a writing, and the three keys in one");
    assert_eq!(whole["unknown"], serde_json::json!({"deep": [1, {"x": 2}]}));
    assert_eq!(whole["timelines"]["other.csv"], serde_json::json!({"faramir": {"k": [1]}}));
    assert_eq!(out(&done(&["--state", s(&csv), "--state-part", "hunt-table"])), table, "the table reads back whole");
    assert_eq!(names(&case), ["cache", "case.agentc00pr", "case.json", "processed"], "no lock file and no temporary file is left");
    assert_eq!(names(csv.parent().unwrap()), ["SRV01.allymacb.csv"]);
    assert_eq!(snapshot(&old), before);
    for dir in [old, case] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The hunt's own table cannot be worked out from a timeline alone: its rank, p, q and
/// evidence come from the evidence of a run. With none kept, or one kept of another
/// content, the tables written from the command line are made from the rows, nothing is
/// written in the place of the table, and the one that is stale is said and left.
#[test]
fn with_no_hunt_table_or_a_stale_one_the_findings_are_made_from_the_rows_and_nothing_is_written() {
    let (old, _) = origin("lazy_origin");
    let d = folder("lazy");
    let csv = d.join("SRV01.csv");
    std::fs::copy(old.join("SRV01.csv"), &csv).unwrap();
    let with_table = out(&done(&["-q", "--ui-timeline", s(&old.join("SRV01.csv")), "--findings-out", "-"]));
    let o = done(&["-q", "--ui-timeline", s(&csv), "--findings-out", "-"]);
    let without = out(&o);
    assert!(!err(&o).contains("ERR_"), "{}", err(&o));
    assert_eq!(without.lines().count(), with_table.lines().count(), "the same records, from the rows");
    assert!(without.contains("/srv/touched") && without != with_table, "without what only the table has (rank, p, q)");
    assert_eq!(names(&d), ["SRV01.csv"], "nothing is made in the place of the table");
    // one kept of another content
    std::fs::copy(old.join("SRV01.allymacb"), d.join("SRV01.allymacb")).unwrap();
    let mut text = std::fs::read_to_string(&csv).unwrap();
    let last = text.lines().last().unwrap().to_string();
    text.push_str(&last);
    text.push('\n');
    std::fs::write(&csv, text).unwrap();
    let kept = std::fs::read(d.join("SRV01.allymacb")).unwrap();
    let o = done(&["-q", "--ui-timeline", s(&csv), "--findings-out", "-"]);
    assert!(err(&o).contains("ERR_STATE_STALE_17006"), "{}", err(&o));
    assert!(out(&o).contains("/srv/touched"));
    if allymacb::desk::has_window() {
        let shot = old.join("shot.png");
        let o = ally(&["--ui", "--ui-timeline", s(&csv), "--ui-view", "hunt", "--ui-renderer", "picture", "--ui-shot", s(&shot), "--ui-shot-after", "0"]);
        assert!(o.status.success() && shot.is_file(), "{}", err(&o));
    }
    assert_eq!(std::fs::read(d.join("SRV01.allymacb")).unwrap(), kept, "the stale table is left as it is");
    assert_eq!(names(&d), ["SRV01.allymacb", "SRV01.csv"]);
    for dir in [old, d] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn the_help_explains_every_option_of_what_is_remembered() {
    let help = out(&done(&["--help"]));
    assert!(help.contains("What is remembered of a timeline (no window):"), "{help}");
    assert!(!help.contains("--state-add"), "the option of the tests is not shown");
    for option in ["--state <CSV>", "--state-part <NAME>", "--state-out <FILE>", "--state-adopt <FILE>...", "--state-json", "--list-filters", "--save-filter <NAME>", "--rename-filter <OLD=NEW>", "--delete-filter <NAME>", "--use-filter <NAME>", "--ui-motion", "--ui-fresh"] {
        let at = help.find(&format!("      {option}")).unwrap_or_else(|| panic!("--help does not have {option}"));
        // its text: the lines up to the next option
        let text = help[at..].lines().next().unwrap().trim_start().strip_prefix(option).unwrap();
        assert!(text.split_whitespace().count() >= 8, "{option} is explained in a few words only: {text}");
    }
    // the short help names them too
    let short = out(&done(&["-h"]));
    // every outcome and every code of --state-adopt is in its help, and the fields of the JSON
    for word in ["taken", "kept_existing", "empty", "unreadable", "not_mine", "document", "stale", "not_written", "ERR_STATE_ADOPT_17003", "ERR_STATE_ADOPT_KEPT_17015", "ERR_STATE_ADOPT_EMPTY_17016", "ERR_STATE_ADOPT_NOT_MINE_17017", "ERR_STATE_ADOPT_DOCUMENT_17018", "ERR_STATE_STALE_17006", "ERR_STATE_UNREAD_17014", "allymacb_adopt", "kept_in", "keys_taken", "keys_kept", "hunt_table", "agentc00pr_state", "resident_report", "Exit code 0"] {
        assert!(help.contains(word), "--help does not say {word}");
    }
    for option in ["--state", "--state-adopt", "--state-json", "--save-filter", "--use-filter", "--ui-fresh", "--ui-motion"] {
        assert!(short.contains(option), "-h does not name {option}");
    }
}
