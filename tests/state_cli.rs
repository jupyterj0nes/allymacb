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

/// Several processes at once on one file, each adding one to a number hundreds of times,
/// each addition a whole run of the routine (lock, read, change, write beside, rename): a
/// writing lost would leave the sum short.
#[test]
fn several_processes_writing_the_file_of_a_case_at_once_lose_no_writing() {
    const PROCESSES: u64 = 6;
    const TIMES: u64 = 300;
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

#[test]
fn the_help_explains_every_option_of_what_is_remembered() {
    let help = out(&done(&["--help"]));
    assert!(help.contains("What is remembered of a timeline (no window):"), "{help}");
    assert!(!help.contains("--state-add"), "the option of the tests is not shown");
    for option in ["--state <CSV>", "--state-part <NAME>", "--state-out <FILE>", "--list-filters", "--save-filter <NAME>", "--rename-filter <OLD=NEW>", "--delete-filter <NAME>", "--use-filter <NAME>", "--ui-motion", "--ui-fresh"] {
        let at = help.find(&format!("      {option}")).unwrap_or_else(|| panic!("--help does not have {option}"));
        // its text: the lines up to the next option
        let text = help[at..].lines().next().unwrap().trim_start().strip_prefix(option).unwrap();
        assert!(text.split_whitespace().count() >= 8, "{option} is explained in a few words only: {text}");
    }
    // the short help names them too
    let short = out(&done(&["-h"]));
    for option in ["--state", "--save-filter", "--use-filter", "--ui-fresh", "--ui-motion"] {
        assert!(short.contains(option), "-h does not name {option}");
    }
}
