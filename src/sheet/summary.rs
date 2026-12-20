//! What a table sums up to: activity over time (a filesystem timeline is read by its
//! bursts), activity by folder, and the records the hunt flagged, one line each. The window
//! draws these; `--density-out`, `--folders-out` and `--findings-out` write them.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::records::{split, text, Records};
use super::table::{bare_path, folder_of, Col, Row, Sym, Table, NO_SCORE, NO_TIME};
use crate::error::{AllyError, ErrorCode, Result};

/// Rows over time, in slices of equal length.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Density {
    /// The first second of the first slice and the last second of the last.
    pub from: i64,
    pub to: i64,
    /// Rows in each slice, and how many of them the hunt flagged.
    pub bins: Vec<u32>,
    pub flagged: Vec<u32>,
    /// Rows before the first slice and after the last; rows without a time.
    pub before: u64,
    pub after: u64,
    pub no_time: u64,
}

impl Density {
    pub fn most(&self) -> u32 {
        self.bins.iter().copied().max().unwrap_or(0)
    }

    /// The seconds one slice covers.
    pub fn step(&self) -> f64 {
        (self.to - self.from + 1) as f64 / self.bins.len().max(1) as f64
    }

    /// The slice a second falls in.
    pub fn bin_of(&self, secs: i64) -> usize {
        (((secs - self.from) as f64 / self.step()) as usize).min(self.bins.len().saturating_sub(1))
    }
}

/// The span where nearly all of the rows lie: a filesystem timeline has a few times far
/// from the rest (1601, 1970, a clock set wrong) that would squeeze everything else into
/// one slice. One row in 200 is left out at each end; with few rows, none is.
pub fn usual_span(t: &Table, rows: &[u32]) -> Option<(i64, i64)> {
    let first = rows.partition_point(|&i| !t.rows[i as usize].has_time());
    let timed = &rows[first..];
    if timed.is_empty() {
        return None;
    }
    let secs = |k: usize| t.rows[timed[k] as usize].secs;
    let n = timed.len();
    let cut = if n >= 400 { n / 200 } else { 0 };
    Some((secs(cut), secs(n - 1 - cut)))
}

/// Counts rows (in time order) in `bins` slices from `from` to `to`, both in.
pub fn density(t: &Table, rows: &[u32], from: i64, to: i64, bins: usize) -> Density {
    let bins = bins.max(1);
    let to = to.max(from);
    let mut d = Density { from, to, bins: vec![0; bins], flagged: vec![0; bins], ..Default::default() };
    let step = d.step();
    for &i in rows {
        let r = &t.rows[i as usize];
        if r.secs == NO_TIME {
            d.no_time += 1;
        } else if r.secs < from {
            d.before += 1;
        } else if r.secs > to {
            d.after += 1;
        } else {
            let b = (((r.secs - from) as f64 / step) as usize).min(bins - 1);
            d.bins[b] += 1;
            if t.is_flagged(r) {
                d.flagged[b] += 1;
            }
        }
    }
    d
}

/// The lengths a bucket of `--density-out auto` may have, in seconds.
const BUCKETS: [i64; 12] = [1, 10, 60, 300, 900, 3600, 21_600, 86_400, 604_800, 2_592_000, 31_536_000, 315_360_000];

/// A span of time as typed: `auto`, or a number with s, m, h or d (`90s`, `15m`, `1h`, `1d`).
/// `None` is `auto`.
pub fn parse_bucket(text: &str) -> Result<Option<i64>> {
    let t = text.trim().to_ascii_lowercase();
    if t == "auto" {
        return Ok(None);
    }
    let bad = || AllyError::export(ErrorCode::ExportBadBucket, Path::new(text), "not a span of time: auto, or a number with s, m, h or d (90s, 15m, 1h, 1d)");
    let (digits, unit) = t.split_at(t.len().saturating_sub(1));
    let mult = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3600,
        "d" => 86_400,
        _ => return Err(bad()),
    };
    match digits.parse::<i64>() {
        Ok(n) if n > 0 => n.checked_mul(mult).map(Some).ok_or_else(bad),
        _ => Err(bad()),
    }
}

/// One bucket of activity: when it starts, how many rows, how many of each letter of macb,
/// how many of deleted files and how many flagged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bucket {
    pub start: i64,
    pub rows: u64,
    pub macb: [u64; 4],
    pub deleted: u64,
    pub flagged: u64,
}

/// The rows (in time order) in buckets of `bucket` seconds, or of a length chosen so there
/// are at most 400 of them. Buckets with no row are not listed. The length used comes back.
pub fn buckets(t: &Table, rows: &[u32], bucket: Option<i64>) -> (i64, Vec<Bucket>) {
    let timed: Vec<&Row> = rows.iter().map(|&i| &t.rows[i as usize]).filter(|r| r.has_time()).collect();
    let (Some(first), Some(last)) = (timed.first(), timed.last()) else { return (bucket.unwrap_or(3600), Vec::new()) };
    let len = bucket.unwrap_or_else(|| {
        let span = last.secs - first.secs + 1;
        BUCKETS.iter().copied().find(|b| span / b <= 400).unwrap_or(BUCKETS[BUCKETS.len() - 1])
    });
    let mut out: Vec<Bucket> = Vec::new();
    for r in timed {
        let start = r.secs.div_euclid(len) * len;
        if out.last().is_none_or(|b| b.start != start) {
            out.push(Bucket { start, ..Default::default() });
        }
        let b = out.last_mut().unwrap();
        b.rows += 1;
        for (k, n) in b.macb.iter_mut().enumerate() {
            *n += u64::from(r.macb & (1 << k) != 0);
        }
        b.deleted += u64::from(r.sym(Col::Deleted) != 0);
        b.flagged += u64::from(t.is_flagged(r));
    }
    (len, out)
}

/// The header of `--density-out`.
pub const DENSITY_HEADER: &str = "bucket_start_utc,bucket_seconds,rows,m,a,c,b,deleted,flagged";

pub fn density_csv(len: i64, buckets: &[Bucket]) -> String {
    let mut s = format!("{}\n", DENSITY_HEADER);
    for b in buckets {
        let start = crate::timefmt::format_unix_timestamp(b.start, 0).unwrap_or_default();
        s.push_str(&format!("{},{},{},{},{},{},{},{},{}\n", start, len, b.rows, b.macb[0], b.macb[1], b.macb[2], b.macb[3], b.deleted, b.flagged));
    }
    s
}

/// The activity of one folder of one host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Folder {
    pub host: String,
    pub path: String,
    pub rows: u64,
    pub macb: [u64; 4],
    pub deleted: u64,
    pub flagged: u64,
    /// The first and the last time of its rows; [`NO_TIME`] when none has one.
    pub first: i64,
    pub last: i64,
}

/// The rows by the folder their file is in, the folder with most rows first. `depth` above
/// 0 sums every folder into its ancestor that many levels from the root (`C:\Users\alice`
/// is depth 2). `cancel` set from outside ends it early.
pub fn folders(t: &Table, rows: &[u32], depth: usize, cancel: &AtomicBool) -> Vec<Folder> {
    let mut by: HashMap<(Sym, &str), Folder> = HashMap::new();
    for (n, &i) in rows.iter().enumerate() {
        if n % 8192 == 0 && cancel.load(Ordering::Relaxed) {
            return Vec::new();
        }
        let r = &t.rows[i as usize];
        let host = r.sym(Col::Host);
        let f = by.entry((host, folder_of(t.name(r), depth))).or_insert_with(|| Folder { first: NO_TIME, last: NO_TIME, ..Default::default() });
        f.rows += 1;
        for (k, n) in f.macb.iter_mut().enumerate() {
            *n += u64::from(r.macb & (1 << k) != 0);
        }
        f.deleted += u64::from(r.sym(Col::Deleted) != 0);
        f.flagged += u64::from(t.is_flagged(r));
        if r.has_time() {
            if f.first == NO_TIME || r.secs < f.first {
                f.first = r.secs;
            }
            if f.last == NO_TIME || r.secs > f.last {
                f.last = r.secs;
            }
        }
    }
    let mut out: Vec<Folder> = by
        .into_iter()
        .map(|((host, path), mut f)| {
            f.host = t.syms.text(host).to_string();
            f.path = path.to_string();
            f
        })
        .collect();
    out.sort_by(|a, b| b.rows.cmp(&a.rows).then_with(|| a.host.cmp(&b.host)).then_with(|| a.path.cmp(&b.path)));
    out
}

/// The header of `--folders-out`.
pub const FOLDERS_HEADER: &str = "host,folder,rows,m,a,c,b,deleted,flagged,first_seen_utc,last_seen_utc";

pub fn folders_csv(folders: &[Folder]) -> String {
    use crate::timeline::escape_csv_text as esc;
    let time = |s: i64| if s == NO_TIME { String::new() } else { crate::timefmt::format_unix_timestamp(s, 0).unwrap_or_default() };
    let mut s = format!("{}\n", FOLDERS_HEADER);
    for f in folders {
        s.push_str(&format!("{},{},{},{},{},{},{},{},{},{},{}\n", esc(&f.host), esc(&f.path), f.rows, f.macb[0], f.macb[1], f.macb[2], f.macb[3], f.deleted, f.flagged, time(f.first), time(f.last)));
    }
    s
}

/// What the findings table of the hunt (`--hunt-out`) says of a record, beyond what the
/// timeline carries.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tested {
    pub rank: u32,
    pub p: String,
    pub q: String,
    pub signature: String,
    pub evidence: String,
}

/// A record the hunt flagged: the rows of one file that carry `significant` or `candidate`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Finding {
    /// `significant` or `candidate`.
    pub state: String,
    /// 0 to 100, [`NO_SCORE`] when the rows carry none.
    pub score: u8,
    pub host: String,
    pub volume: String,
    pub meta: String,
    /// The path of the record, without what tells its rows apart.
    pub name: String,
    pub why: String,
    pub first: i64,
    pub last: i64,
    /// How many flagged rows the record has, and the first of them in the table.
    pub rows: u32,
    pub first_row: u32,
    /// The rules that fired, as `hunt_why` names them (`rule <id> (<level>)`).
    pub rules: Vec<String>,
    /// The record in the hunt's own table, when one was given and has it.
    pub tested: Option<Tested>,
}

impl Finding {
    /// The term that narrows a table to the rows of this record.
    pub fn filter(&self) -> String {
        let quote = |s: &str| if s.contains(char::is_whitespace) { format!("\"{s}\"") } else { s.to_string() };
        let mut terms = vec![format!("meta={}", quote(&self.meta))];
        if !self.volume.is_empty() {
            terms.push(format!("volume={}", quote(&self.volume)));
        }
        if !self.host.is_empty() {
            terms.push(format!("host={}", quote(&self.host)));
        }
        terms.join(" ")
    }
}

/// The ids of the rules a `hunt_why` names: `rule future (high): ...; rule pre_1980 ...`.
pub fn rules_of(why: &str) -> Vec<String> {
    why.split("; ").filter_map(|c| c.trim().strip_prefix("rule ")).filter_map(|c| c.split([' ', ':']).next()).filter(|id| !id.is_empty()).map(str::to_string).collect()
}

/// The records the hunt flagged among `rows` (every row of the table: `t.flagged`), from
/// what the timeline says of them: `significant` before
/// `candidate`, the highest score first, then the earliest.
pub fn findings(t: &Table, rows: &[u32]) -> Vec<Finding> {
    let mut by: HashMap<(u16, Sym, Sym, &str), usize> = HashMap::new();
    let mut out: Vec<Finding> = Vec::new();
    for &i in rows {
        let r = &t.rows[i as usize];
        if !t.is_flagged(r) {
            continue;
        }
        let key = (r.file, r.sym(Col::Host), r.sym(Col::Volume), t.meta(r));
        let name = bare_path(t.name(r));
        let state = t.hunt(r);
        match by.get(&key) {
            Some(&k) => {
                let f = &mut out[k];
                f.rows += 1;
                if r.has_time() {
                    f.first = if f.first == NO_TIME { r.secs } else { f.first.min(r.secs) };
                    f.last = if f.last == NO_TIME { r.secs } else { f.last.max(r.secs) };
                }
                // the name of the file, not of one of its streams
                if name.len() < f.name.len() {
                    f.name = name.to_string();
                }
                if state == "significant" {
                    f.state = state.to_string();
                }
                if r.score != NO_SCORE && (f.score == NO_SCORE || r.score > f.score) {
                    f.score = r.score;
                }
            }
            None => {
                by.insert(key, out.len());
                let why = t.sym_text(r, Col::Why);
                let secs = if r.has_time() { r.secs } else { NO_TIME };
                out.push(Finding {
                    state: state.to_string(),
                    score: r.score,
                    host: t.sym_text(r, Col::Host).to_string(),
                    volume: t.sym_text(r, Col::Volume).to_string(),
                    meta: t.meta(r).to_string(),
                    name: name.to_string(),
                    why: why.to_string(),
                    first: secs,
                    last: secs,
                    rows: 1,
                    first_row: i,
                    rules: rules_of(why),
                    tested: None,
                });
            }
        }
    }
    let score = |f: &Finding| if f.score == NO_SCORE { -1 } else { f.score as i32 };
    out.sort_by(|a, b| (b.state == "significant").cmp(&(a.state == "significant")).then_with(|| score(b).cmp(&score(a))).then_with(|| a.first.cmp(&b.first)).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Reads the hunt's own table (`--hunt-out`) and puts what it says on the findings it has
/// a record of (same volume, same `meta`). How many findings it spoke of comes back.
pub fn read_hunt_table(path: &Path, findings: &mut [Finding]) -> Result<usize> {
    let file = std::fs::File::open(path).map_err(|e| AllyError::table(ErrorCode::HuntTableInvalid, path, format!("cannot be opened ({e})")))?;
    read_hunt_from(path, file, findings)
}

/// [`read_hunt_table`] from the text of the table, wherever it was kept (`path` names the
/// place in what is said of it).
pub fn read_hunt_from(path: &Path, src: impl std::io::Read, findings: &mut [Finding]) -> Result<usize> {
    let invalid = |why: String| AllyError::table(ErrorCode::HuntTableInvalid, path, why);
    let mut recs = Records::new(src);
    let io = |e: std::io::Error| AllyError::table(ErrorCode::TableReadFailed, path, format!("reading failed ({e})"));
    let mut fields = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut by: HashMap<(String, String), Tested> = HashMap::new();
    while let Some((rec, _)) = recs.next().map_err(io)? {
        if rec.is_empty() {
            continue;
        }
        let rec = if names.is_empty() { rec.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(rec) } else { rec };
        split(rec, &mut fields);
        let cell = |i: usize| fields.get(i).map(|&(a, b)| text(&rec[a..b]).into_owned()).unwrap_or_default();
        if names.is_empty() {
            names = fields.iter().map(|&(a, b)| text(&rec[a..b]).trim().to_string()).collect();
            if !names.join(",").starts_with("rank,significant,p_value,q_value") {
                return Err(invalid("its header is not the one of a findings table (--hunt-out): rank,significant,p_value,q_value,...".to_string()));
            }
            continue;
        }
        let col = |name: &str| names.iter().position(|n| n == name).map(cell).unwrap_or_default();
        let meta = col("lookup").strip_prefix("meta=").unwrap_or("").to_string();
        by.insert((col("volume"), meta), Tested { rank: col("rank").parse().unwrap_or(0), p: col("p_value"), q: col("q_value"), signature: col("signature"), evidence: col("evidence") });
    }
    if names.is_empty() {
        return Err(invalid("the file is empty".to_string()));
    }
    let mut spoken = 0;
    for f in findings.iter_mut() {
        // the hunt's table names a volume as the place of its records: the volume column,
        // or with the evidence before it
        let found = by.get(&(f.volume.clone(), f.meta.clone())).or_else(|| by.iter().find(|((v, m), _)| *m == f.meta && (v.ends_with(&f.volume) || v.starts_with(&f.volume))).map(|(_, t)| t));
        if let Some(tested) = found {
            f.tested = Some(tested.clone());
            spoken += 1;
        }
    }
    Ok(spoken)
}

/// The header of `--findings-out`.
pub const FINDINGS_HEADER: &str = "rank,hunt,hunt_score,host,volume,meta,file_name,rules,first_seen_utc,last_seen_utc,rows,hunt_why,p_value,q_value,signature";

pub fn findings_csv(findings: &[Finding]) -> String {
    use crate::timeline::escape_csv_text as esc;
    let time = |s: i64| if s == NO_TIME { String::new() } else { crate::timefmt::format_unix_timestamp(s, 0).unwrap_or_default() };
    let mut s = format!("{}\n", FINDINGS_HEADER);
    for (i, f) in findings.iter().enumerate() {
        let score = if f.score == NO_SCORE { String::new() } else { f.score.to_string() };
        let t = f.tested.clone().unwrap_or_default();
        s.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            i + 1,
            f.state,
            score,
            esc(&f.host),
            esc(&f.volume),
            esc(&f.meta),
            esc(&f.name),
            esc(&f.rules.join("+")),
            time(f.first),
            time(f.last),
            f.rows,
            esc(&f.why),
            t.p,
            t.q,
            t.signature
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::*;
    use super::*;
    use crate::timeline::CSV_HEADER;

    #[test]
    fn rows_are_counted_in_slices_of_time() {
        let d = dir("density");
        let t = read(&[write(&d, "t.csv", &body(120, "\n"))]);
        let all: Vec<u32> = (0..120).collect();
        let t0 = t.rows[0].secs;
        // two hours, a minute a row, in four slices of half an hour
        let dn = density(&t, &all, t0, t0 + 7199, 4);
        assert_eq!(dn.bins, [30, 30, 30, 30]);
        assert_eq!(dn.flagged, [6, 6, 6, 6]);
        assert_eq!((dn.before, dn.after, dn.no_time), (0, 0, 0));
        assert_eq!(dn.step(), 1800.0);
        assert_eq!(dn.bin_of(t0 + 1799), 0);
        assert_eq!(dn.bin_of(t0 + 1800), 1);
        assert_eq!(dn.bin_of(t0 + 99_999), 3);
        assert_eq!(dn.most(), 30);
        // a part of the span: the rest is counted at its sides
        let dn = density(&t, &all, t0 + 600, t0 + 1199, 2);
        assert_eq!(dn.bins, [5, 5]);
        assert_eq!((dn.before, dn.after), (10, 100));
        let none = density(&t, &[], 0, 10, 3);
        assert_eq!(none.most(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_usual_span_leaves_out_the_few_times_far_from_the_rest() {
        let d = dir("usual");
        let mut b = format!("{}\n", CSV_HEADER);
        b.push_str(&row("1601-01-01T00:00:00Z", "WS01", "", "m...", "mft", 1, "", "1", "C:\\old", "", "", ""));
        b.push('\n');
        b.push_str(&body(1000, "\n").split_once('\n').unwrap().1);
        b.push_str(&row("2099-01-01T00:00:00Z", "WS01", "", "m...", "mft", 1, "", "2", "C:\\future", "", "", ""));
        b.push('\n');
        let t = read(&[write(&d, "t.csv", &b)]);
        let all: Vec<u32> = (0..t.rows.len() as u32).collect();
        let (from, to) = usual_span(&t, &all).unwrap();
        assert!(from >= t.rows[1].secs && to <= t.rows[1000].secs, "1601 and 2099 are not in it");
        assert_eq!(t.span.unwrap().0, -11_644_473_600, "the whole span still has them");
        // with few rows nothing is left out
        assert_eq!(usual_span(&t, &all[..50]), Some((t.rows[0].secs, t.rows[49].secs)));
        assert_eq!(usual_span(&t, &[]), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn activity_is_written_in_buckets() {
        let d = dir("buckets");
        let t = read(&[write(&d, "t.csv", &body(120, "\n"))]);
        let all: Vec<u32> = (0..120).collect();
        let (len, b) = buckets(&t, &all, Some(3600));
        assert_eq!(len, 3600);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].rows, 60);
        assert_eq!(b[0].macb, [24, 24, 24, 24]);
        assert_eq!(b[0].deleted, 15);
        assert_eq!(b[0].flagged, 12);
        assert_eq!(b[1].start - b[0].start, 3600);
        let csv = density_csv(len, &b);
        assert_eq!(csv.lines().next().unwrap(), DENSITY_HEADER);
        assert_eq!(csv.lines().nth(1).unwrap(), "2026-11-03T00:00:00Z,3600,60,24,24,24,24,15,12");
        // auto: at most 400 buckets; two hours fit in minutes
        let (len, b) = buckets(&t, &all, None);
        assert_eq!((len, b.len()), (60, 120));
        assert!(buckets(&t, &[], None).1.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bucket_that_is_no_span_of_time_is_err_export_bad_bucket() {
        assert_eq!(parse_bucket("auto").unwrap(), None);
        assert_eq!(parse_bucket("90s").unwrap(), Some(90));
        assert_eq!(parse_bucket("15m").unwrap(), Some(900));
        assert_eq!(parse_bucket("1H").unwrap(), Some(3600));
        assert_eq!(parse_bucket("2d").unwrap(), Some(172_800));
        for bad in ["", "hour", "0s", "-5m", "10", "1w", "99999999999999999999d"] {
            let e = parse_bucket(bad).unwrap_err();
            assert_eq!(e.code(), ErrorCode::ExportBadBucket, "{bad}");
        }
    }

    #[test]
    fn rows_are_summed_by_folder() {
        let d = dir("folders");
        let mut b = format!("{}\n", CSV_HEADER);
        for (i, name) in ["C:\\Users\\alice\\Desktop\\a.txt", "C:\\Users\\alice\\Desktop\\b.txt ($FILE_NAME: b.txt)", "C:\\Users\\alice\\AppData\\Local\\Temp\\x.exe", "C:\\Windows\\System32\\cmd.exe", "C:\\pagefile.sys", "orphan.tmp"].iter().enumerate() {
            b.push_str(&row(&format!("2026-11-03T10:0{i}:00Z"), "WS01", "", "m..b", "mft", 1, if i == 2 { "unallocated" } else { "" }, &i.to_string(), name, if i == 2 { "significant" } else { "" }, "", ""));
            b.push('\n');
        }
        let t = read(&[write(&d, "t.csv", &b)]);
        let all: Vec<u32> = (0..6).collect();
        let f = folders(&t, &all, 0, &AtomicBool::new(false));
        let got: Vec<(&str, u64)> = f.iter().map(|f| (f.path.as_str(), f.rows)).collect();
        assert_eq!(got, [("C:\\Users\\alice\\Desktop", 2), ("", 1), ("C:\\", 1), ("C:\\Users\\alice\\AppData\\Local\\Temp", 1), ("C:\\Windows\\System32", 1)]);
        assert_eq!(f[0].macb, [2, 0, 0, 2]);
        assert_eq!(f[0].last - f[0].first, 60);
        let temp = f.iter().find(|f| f.path.ends_with("Temp")).unwrap();
        assert_eq!((temp.deleted, temp.flagged, temp.host.as_str()), (1, 1, "WS01"));
        // two levels from the root: everything of alice is one folder
        let f = folders(&t, &all, 2, &AtomicBool::new(false));
        assert_eq!((f[0].path.as_str(), f[0].rows), ("C:\\Users\\alice", 3));
        let csv = folders_csv(&f);
        assert_eq!(csv.lines().next().unwrap(), FOLDERS_HEADER);
        assert_eq!(csv.lines().nth(1).unwrap(), "WS01,C:\\Users\\alice,3,3,0,0,3,1,1,2026-11-03T10:00:00Z,2026-11-03T10:02:00Z");
        assert!(folders(&t, &all, 0, &AtomicBool::new(true)).is_empty(), "stopped from outside");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn flagged_table(d: &Path) -> Table {
        let mut b = format!("{}\n", CSV_HEADER);
        let why = "rule si_before_fn (high): $SI creation before the $FILE_NAME creation; rule b_after_c (medium): $SI creation after the record change time; modification before creation";
        for (time, typ, meta, name, hunt, score, why) in [
            ("2026-11-03T10:00:00Z", "m...", "500", "C:\\Users\\alice\\evil.exe:Zone.Identifier", "candidate", "21", why),
            ("2026-11-03T10:00:05Z", "...b", "500", "C:\\Users\\alice\\evil.exe", "candidate", "21", why),
            ("2026-11-03T10:00:09Z", ".a..", "500", "C:\\Users\\alice\\evil.exe ($FILE_NAME: evil.exe)", "candidate", "21", why),
            ("2026-11-03T09:00:00Z", "m...", "900", "C:\\Windows\\Temp\\stomped.dll", "significant", "100", "rule future (high): a timestamp more than a day after the timeline was built"),
            ("2026-11-03T11:00:00Z", "m...", "901", "C:\\Windows\\Temp\\plain.txt", "habitual", "0", ""),
            ("2026-11-03T12:00:00Z", "m...", "902", "C:\\Windows\\Temp\\weak.txt", "candidate", "", "created at a whole second"),
        ] {
            b.push_str(&row(time, "WS01", "", typ, "mft", 1, "", meta, name, hunt, score, why));
            b.push('\n');
        }
        read(&[write(d, "t.csv", &b)])
    }

    #[test]
    fn the_rows_the_hunt_flagged_become_one_finding_a_record() {
        let d = dir("findings");
        let t = flagged_table(&d);
        let f = findings(&t, &t.flagged);
        assert_eq!(f.len(), 3);
        // significant first, then by score, a finding with no score last
        assert_eq!(f.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["C:\\Windows\\Temp\\stomped.dll", "C:\\Users\\alice\\evil.exe", "C:\\Windows\\Temp\\weak.txt"]);
        assert_eq!((f[0].state.as_str(), f[0].score, f[0].rules.clone()), ("significant", 100, vec!["future".to_string()]));
        let evil = &f[1];
        assert_eq!((evil.rows, evil.meta.as_str(), evil.score), (3, "500", 21));
        assert_eq!(evil.last - evil.first, 9);
        assert_eq!(evil.rules, ["si_before_fn", "b_after_c"]);
        assert_eq!(evil.name, "C:\\Users\\alice\\evil.exe", "the file, not its stream nor a tag of its rows");
        assert_eq!(evil.filter(), "meta=500 volume=C host=WS01");
        assert_eq!(f[2].score, NO_SCORE);
        // the term of a finding narrows the table to the rows of its record
        let rows = super::super::filter::apply(&t, &super::super::filter::Filter { clauses: super::super::filter::parse_expr(&evil.filter()).unwrap(), ..Default::default() }, &t.marks(), &AtomicBool::new(false));
        assert_eq!(rows.shown().len(), 3);
        let csv = findings_csv(&f);
        assert_eq!(csv.lines().next().unwrap(), FINDINGS_HEADER);
        assert!(csv.lines().nth(2).unwrap().starts_with("2,candidate,21,WS01,C,500,C:\\Users\\alice\\evil.exe,si_before_fn+b_after_c,2026-11-03T10:00:00Z,2026-11-03T10:00:09Z,3,"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_hunts_own_table_adds_what_it_measured_and_another_file_is_err_hunt_table_invalid() {
        let d = dir("hunttable");
        let t = flagged_table(&d);
        let mut f = findings(&t, &t.flagged);
        let hunt = format!("{}\n1,no,1.807e-3,1.513e-1,2026-11-03,2026-11-03T10:00:00Z,2026-11-03T10:00:09Z,C,C:\\Users\\alice\\evil.exe,,b_after_c (medium),3,mft,contradiction,why,\"creation after the metadata change time by 564 days, twice\",,,meta=500,1.271e-3,29\n", crate::hunt::HUNT_HEADER);
        let p = write(&d, "t.hunt.csv", &hunt);
        assert_eq!(read_hunt_table(&p, &mut f).unwrap(), 1);
        let tested = f[1].tested.clone().unwrap();
        assert_eq!((tested.rank, tested.p.as_str(), tested.q.as_str(), tested.signature.as_str()), (1, "1.807e-3", "1.513e-1", "contradiction"));
        assert!(tested.evidence.contains("564 days, twice"));
        assert!(f[0].tested.is_none());
        assert!(findings_csv(&f).lines().nth(2).unwrap().ends_with(",1.807e-3,1.513e-1,contradiction"));
        // a timeline is not a findings table; nor is an empty file, nor one that is not there
        let timeline = d.join("t.csv");
        assert_eq!(read_hunt_table(&timeline, &mut f).unwrap_err().code(), ErrorCode::HuntTableInvalid);
        assert_eq!(read_hunt_table(&write(&d, "empty.csv", ""), &mut f).unwrap_err().code(), ErrorCode::HuntTableInvalid);
        assert_eq!(read_hunt_table(&d.join("none.csv"), &mut f).unwrap_err().code(), ErrorCode::HuntTableInvalid);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_rules_of_a_why_are_named() {
        assert_eq!(rules_of("rule future (high): a timestamp; rule pre_1980 (high): x; then words"), ["future", "pre_1980"]);
        assert!(rules_of("created at a whole second, modified earlier").is_empty());
        assert!(rules_of("").is_empty());
    }
}
