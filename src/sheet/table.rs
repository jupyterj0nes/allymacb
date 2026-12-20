//! A timeline written before, read into memory as a table: what the window shows and what
//! `--filter-out`, `--mark` and the other table operations work on.
//!
//! A filesystem timeline has millions of rows, so a row is small and owns nothing: the
//! texts that repeat (host, action, type, source, volume, the hunt's words) are held once
//! and a row has their number; the path and the `meta` of each row lie one after another
//! in one block of bytes. The analyst's verdict and note are the one part that changes
//! after the read, and are kept apart from the rows.

use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::RwLock;

use super::records::{split, text, Records};
use crate::error::{AllyError, ErrorCode, Result};
use crate::hunt::HUNT_HEADER;
use crate::timeline::{CSV_COLUMNS, CSV_HEADER};

/// The time of a row whose `time_created` could not be read.
pub const NO_TIME: i64 = i64::MIN;

/// The score of a row with none.
pub const NO_SCORE: u8 = u8::MAX;

/// The verdicts an analyst gives, as the tools of the family write them.
pub const VERDICTS: [&str; 3] = ["confirmed", "suspicious", "benign"];

/// The longest note, in characters.
pub const NOTE_MAX: usize = 4000;

/// The columns of the timeline, in the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Col {
    Time,
    Host,
    Action,
    Type,
    Source,
    Uid,
    Gid,
    Volume,
    Size,
    Mode,
    Deleted,
    Meta,
    FileName,
    Evidence,
    Hunt,
    Score,
    Why,
    Verdict,
    Notes,
}

impl Col {
    pub const ALL: [Col; CSV_COLUMNS] = [
        Col::Time,
        Col::Host,
        Col::Action,
        Col::Type,
        Col::Source,
        Col::Uid,
        Col::Gid,
        Col::Volume,
        Col::Size,
        Col::Mode,
        Col::Deleted,
        Col::Meta,
        Col::FileName,
        Col::Evidence,
        Col::Hunt,
        Col::Score,
        Col::Why,
        Col::Verdict,
        Col::Notes,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// The name the CSV header gives the column.
    pub fn name(self) -> &'static str {
        CSV_HEADER.split(',').nth(self.index()).unwrap_or("")
    }

    /// A column by its name in the header, or by the shorter names a filter may use
    /// (`path`, `name` and `file` for `file_name`; `macb` for `type`; `score` for
    /// `hunt_score`; `why` for `hunt_why`; `time` for `time_created`; `note` for `notes`).
    pub fn parse(name: &str) -> Option<Col> {
        let n = name.trim().to_ascii_lowercase();
        if let Some(c) = Col::ALL.iter().find(|c| c.name() == n) {
            return Some(*c);
        }
        Some(match n.as_str() {
            "time" => Col::Time,
            "path" | "name" | "file" => Col::FileName,
            "macb" => Col::Type,
            "score" => Col::Score,
            "why" => Col::Why,
            "note" => Col::Notes,
            "vol" => Col::Volume,
            _ => return None,
        })
    }

    /// The place of the column among the texts held once, when it is one of them.
    fn sym(self) -> Option<usize> {
        Some(match self {
            Col::Host => 0,
            Col::Action => 1,
            Col::Type => 2,
            Col::Source => 3,
            Col::Uid => 4,
            Col::Gid => 5,
            Col::Volume => 6,
            Col::Mode => 7,
            Col::Deleted => 8,
            Col::Evidence => 9,
            Col::Hunt => 10,
            Col::Why => 11,
            _ => return None,
        })
    }

    pub fn is_sym(self) -> bool {
        self.sym().is_some()
    }
}

/// How many columns are texts held once.
const SYM_COLS: usize = 12;

/// The number of a text held once; 0 is the empty text.
pub type Sym = u32;

/// The texts that repeat, each held once.
#[derive(Default)]
pub struct Symbols {
    texts: Vec<Box<str>>,
    map: HashMap<Box<str>, Sym>,
}

impl Symbols {
    fn new() -> Symbols {
        let mut s = Symbols::default();
        s.get("");
        s
    }

    fn get(&mut self, s: &str) -> Sym {
        if let Some(&n) = self.map.get(s) {
            return n;
        }
        let n = self.texts.len() as Sym;
        self.texts.push(s.into());
        self.map.insert(s.into(), n);
        n
    }

    pub fn text(&self, n: Sym) -> &str {
        self.texts.get(n as usize).map_or("", |s| s)
    }

    /// The number of a text, when some row has it.
    pub fn find(&self, s: &str) -> Option<Sym> {
        self.map.get(s).copied()
    }

    pub fn len(&self) -> usize {
        self.texts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (Sym, &str)> {
        self.texts.iter().enumerate().map(|(i, s)| (i as Sym, &**s))
    }
}

/// The letters of the `type` column as bits: m 1, a 2, c 4, b 8.
pub fn macb_bits(typ: &str) -> u8 {
    typ.bytes().fold(0, |bits, c| {
        bits | match c.to_ascii_lowercase() {
            b'm' => 1,
            b'a' => 2,
            b'c' => 4,
            b'b' => 8,
            _ => 0,
        }
    })
}

/// One row of a timeline. It owns nothing: every text is found through the table.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Seconds since 1970 of `time_created`, [`NO_TIME`] when it could not be read.
    pub secs: i64,
    pub nanos: u32,
    /// Which of the table's files the row is of.
    pub file: u16,
    /// The letters of `type` as bits (see [`macb_bits`]).
    pub macb: u8,
    /// `hunt_score`, [`NO_SCORE`] when the row has none.
    pub score: u8,
    pub size: u64,
    /// The number the row is known by: its event columns, as the file has them.
    pub key: u64,
    /// The place of the record in its file: the header is 0, blank lines are not counted.
    pub record: u32,
    name: u64,
    meta: u64,
    syms: [Sym; SYM_COLS],
}

impl Row {
    pub fn sym(&self, col: Col) -> Sym {
        col.sym().map_or(0, |i| self.syms[i])
    }

    pub fn has_time(&self) -> bool {
        self.secs != NO_TIME
    }
}

/// What the analyst wrote on a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub verdict: String,
    pub notes: String,
}

impl Mark {
    pub fn is_empty(&self) -> bool {
        self.verdict.is_empty() && self.notes.is_empty()
    }
}

/// One of the files a table was read from.
#[derive(Clone, Debug)]
pub struct FileInfo {
    pub path: PathBuf,
    pub rows: u64,
    /// Records without the 19 columns: not in the table.
    pub skipped: u64,
    /// Rows whose time could not be read: in the table, outside any time range.
    pub no_time: u64,
    /// The file as it was when read: its length and when it was last written.
    pub stamp: Option<(u64, std::time::SystemTime)>,
}

/// The length of a file and when it was last written: what tells that another program
/// wrote it since.
pub fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Something worth saying about a read that still gave a table.
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    pub code: ErrorCode,
    pub path: PathBuf,
    pub count: u64,
    pub message: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] Timeline '{}': {}", self.code, self.path.display(), self.message)
    }
}

/// How far a read has gone, for whoever watches it from another thread.
#[derive(Default)]
pub struct Progress {
    pub bytes: AtomicU64,
    pub total: AtomicU64,
    pub rows: AtomicU64,
    /// Set from outside to stop the read.
    pub cancel: AtomicBool,
}

impl Progress {
    /// The part read, 0 to 1.
    pub fn share(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.bytes.load(Ordering::Relaxed) as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

pub struct LoadOptions {
    /// The most rows a table may have.
    pub max_rows: u64,
}

/// A row is numbered in 32 bits; one number is kept for "no row".
pub const MAX_ROWS: u64 = u32::MAX as u64 - 1;

impl Default for LoadOptions {
    fn default() -> Self {
        LoadOptions { max_rows: MAX_ROWS }
    }
}

/// The distinct values of a column and how many rows have each, most rows first.
pub type Facet = Vec<(Sym, u64)>;

#[derive(Default)]
pub struct Table {
    pub rows: Vec<Row>,
    /// The paths and metas of the rows, one after another.
    bytes: Vec<u8>,
    pub syms: Symbols,
    pub files: Vec<FileInfo>,
    /// The first and the last time of the rows, when any has one.
    pub span: Option<(i64, i64)>,
    /// The rows the hunt flagged (`significant` or `candidate`), in row order.
    pub flagged: Vec<u32>,
    /// How many of them are `significant`.
    pub significant: u64,
    /// Whether the files gave their rows already in time order, one file after another:
    /// the table is then in the order of the files.
    pub in_order: bool,
    /// The distinct values of host, action, type, source, volume and deleted.
    facets: [Facet; 6],
    marks: RwLock<HashMap<u32, Mark>>,
}

impl std::fmt::Debug for Table {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Table of {} row(s) from {} file(s)", self.rows.len(), self.files.len())
    }
}

const FACETS: [Col; 6] = [Col::Host, Col::Action, Col::Type, Col::Source, Col::Volume, Col::Deleted];

/// Where a text lies in the block: its start in the high bits, its length in the low 20.
const LEN_BITS: u32 = 20;
const LEN_MAX: usize = (1 << LEN_BITS) - 1;

impl Table {
    fn put(&mut self, s: &str) -> u64 {
        // a text longer than a megabyte is no path: what fits is kept, cut at a character
        let mut len = s.len().min(LEN_MAX);
        while !s.is_char_boundary(len) {
            len -= 1;
        }
        let at = self.bytes.len() as u64;
        self.bytes.extend_from_slice(&s.as_bytes()[..len]);
        at << LEN_BITS | len as u64
    }

    fn at(&self, place: u64) -> &[u8] {
        let (start, len) = ((place >> LEN_BITS) as usize, (place & LEN_MAX as u64) as usize);
        self.bytes.get(start..start + len).unwrap_or(&[])
    }

    /// The path of a row (`file_name`), as bytes.
    pub fn name_bytes(&self, r: &Row) -> &[u8] {
        self.at(r.name)
    }

    pub fn name(&self, r: &Row) -> &str {
        std::str::from_utf8(self.at(r.name)).unwrap_or("")
    }

    pub fn meta_bytes(&self, r: &Row) -> &[u8] {
        self.at(r.meta)
    }

    pub fn meta(&self, r: &Row) -> &str {
        std::str::from_utf8(self.at(r.meta)).unwrap_or("")
    }

    /// A column of a row that is one of the texts held once.
    pub fn sym_text(&self, r: &Row, col: Col) -> &str {
        self.syms.text(r.sym(col))
    }

    /// Any column of a row, as text. The time as `YYYY-MM-DDTHH:MM:SS[.f]Z`, the way the
    /// file writes it.
    pub fn cell(&self, row: u32, col: Col) -> Cow<'_, str> {
        let Some(r) = self.rows.get(row as usize) else { return Cow::Borrowed("") };
        match col {
            Col::Time => Cow::Owned(if r.has_time() { crate::timefmt::format_unix_timestamp(r.secs, r.nanos).unwrap_or_default() } else { String::new() }),
            Col::Size => Cow::Owned(r.size.to_string()),
            Col::Meta => Cow::Borrowed(self.meta(r)),
            Col::FileName => Cow::Borrowed(self.name(r)),
            Col::Score => Cow::Owned(if r.score == NO_SCORE { String::new() } else { r.score.to_string() }),
            Col::Verdict => Cow::Owned(self.mark(row).verdict),
            Col::Notes => Cow::Owned(self.mark(row).notes),
            c => Cow::Borrowed(self.sym_text(r, c)),
        }
    }

    /// The hunt's word on a row: `significant`, `candidate`, another state, or nothing.
    pub fn hunt(&self, r: &Row) -> &str {
        self.sym_text(r, Col::Hunt)
    }

    pub fn is_flagged(&self, r: &Row) -> bool {
        matches!(self.hunt(r), "significant" | "candidate")
    }

    /// The distinct values of host, action, type, source, volume or deleted; empty for
    /// any other column.
    pub fn facet(&self, col: Col) -> &[(Sym, u64)] {
        FACETS.iter().position(|c| *c == col).map_or(&[], |i| &self.facets[i])
    }

    pub fn mark(&self, row: u32) -> Mark {
        self.marks.read().map(|m| m.get(&row).cloned().unwrap_or_default()).unwrap_or_default()
    }

    /// Sets what the analyst wrote on a row; an empty mark takes it off.
    pub fn set_mark(&self, row: u32, mark: Mark) {
        if let Ok(mut m) = self.marks.write() {
            if mark.is_empty() {
                m.remove(&row);
            } else {
                m.insert(row, mark);
            }
        }
    }

    /// Every mark, by row: a copy, for a thread that filters while the analyst writes.
    pub fn marks(&self) -> HashMap<u32, Mark> {
        self.marks.read().map(|m| m.clone()).unwrap_or_default()
    }

    pub fn marked(&self) -> usize {
        self.marks.read().map(|m| m.len()).unwrap_or(0)
    }

    /// The rows from `from` to `to` (seconds, both in), as a range of the table: the rows
    /// lie in time order, the ones without a time first.
    pub fn time_range(&self, from: Option<i64>, to: Option<i64>) -> std::ops::Range<usize> {
        if from.is_none() && to.is_none() {
            return 0..self.rows.len();
        }
        let lo = from.unwrap_or(i64::MIN + 1).max(i64::MIN + 1);
        let start = self.rows.partition_point(|r| r.secs < lo);
        let end = match to {
            Some(t) => self.rows.partition_point(|r| r.secs <= t),
            None => self.rows.len(),
        };
        start..end.max(start)
    }

    /// The row that was record `record` of file `file` with key `key`, when it is there.
    pub fn find_record(&self, file: u16, record: u32, key: u64) -> Option<u32> {
        self.rows.iter().position(|r| r.file == file && r.record == record && r.key == key).map(|i| i as u32)
    }
}

/// The path of a row without what allymacb adds after it to tell rows of one file apart
/// (`($FILE_NAME: ...)`, `(carved @0x...)`, `($I30)`, `(USN: ...)`).
pub fn bare_path(file_name: &str) -> &str {
    let mut s = file_name;
    for tag in [" ($FILE_NAME", " (carved @0x", " ($I30)", " (USN: "] {
        if let Some(i) = s.find(tag) {
            s = &s[..i];
        }
    }
    s
}

/// The folder of a path: everything before its last `\` or `/`; the path itself when it
/// has neither. `depth` above 0 keeps only that many folders from the root.
pub fn folder_of(path: &str, depth: usize) -> &str {
    let path = bare_path(path);
    let dir = match path.rfind(['\\', '/']) {
        // the root itself (`/etc` is in `/`, `C:\x` is in `C:\`)
        Some(i) if i == 0 || path.as_bytes()[i - 1] == b':' => &path[..=i],
        Some(i) => &path[..i],
        None => return "",
    };
    if depth == 0 {
        return dir;
    }
    // so many folders from the root: `C:\Users\alice\AppData` at depth 2 is `C:\Users\alice`
    let mut seen = 0;
    for (i, c) in dir.char_indices() {
        if (c == '\\' || c == '/') && i > 0 && dir.as_bytes()[i - 1] != b':' {
            seen += 1;
            if seen == depth {
                return &dir[..i];
            }
        }
    }
    dir
}

/// Days since 1970-01-01 of a date of the Gregorian calendar.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DDTHH:MM:SS[.fffffffff][Z]` as seconds since 1970 and nanoseconds; a space may
/// stand where the `T` does. `None` for anything else.
pub fn parse_iso(s: &[u8]) -> Option<(i64, u32)> {
    fn num(s: &[u8]) -> Option<i64> {
        if s.is_empty() || !s.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(s.iter().fold(0i64, |n, c| n * 10 + (c - b'0') as i64))
    }
    if s.len() < 19 || s[4] != b'-' || s[7] != b'-' || !matches!(s[10], b'T' | b' ') || s[13] != b':' || s[16] != b':' {
        return None;
    }
    let (y, mo, d) = (num(&s[0..4])?, num(&s[5..7])?, num(&s[8..10])?);
    let (h, mi, sec) = (num(&s[11..13])?, num(&s[14..16])?, num(&s[17..19])?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let mut rest = &s[19..];
    let mut nanos = 0u32;
    if let Some(frac) = rest.strip_prefix(b".") {
        let digits = frac.iter().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        for (i, c) in frac[..digits].iter().enumerate().take(9) {
            nanos += (c - b'0') as u32 * 10u32.pow(8 - i as u32);
        }
        rest = &frac[digits..];
    }
    if !(rest.is_empty() || rest == b"Z") {
        return None;
    }
    Some((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec, nanos))
}

/// A time as the window and the tables say it: `2026-11-03 09:14:31.250` with as many
/// digits after the second as `digits` (0 to 9). Empty for a row without a time.
pub fn fmt_time(secs: i64, nanos: u32, digits: usize) -> String {
    if secs == NO_TIME {
        return String::new();
    }
    match chrono::DateTime::from_timestamp(secs, 0) {
        Some(t) => {
            let mut s = t.format("%Y-%m-%d %H:%M:%S").to_string();
            if digits > 0 {
                let frac = format!("{:09}", nanos.min(999_999_999));
                s.push('.');
                s.push_str(&frac[..digits.min(9)]);
            }
            s
        }
        None => String::new(),
    }
}

/// The time of a row with every digit it has and no more.
pub fn fmt_time_full(secs: i64, nanos: u32) -> String {
    let s = fmt_time(secs, nanos, 9);
    if nanos == 0 { s[..s.len().saturating_sub(10)].to_string() } else { s.trim_end_matches('0').to_string() }
}

/// A size in words: `0 B`, `1.5 KB`, `3.2 GB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{} B", bytes) } else { format!("{:.1} {}", v, UNITS[u]) }
}

/// A count with its thousands apart: `1,234,567`.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The number a row is known by: its event columns, as the file has them.
pub fn key_of(event_columns: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    h.write(event_columns);
    h.finish()
}

/// The event columns of a record: up to the comma that ends the fourteenth field.
pub fn event_columns<'a>(rec: &'a [u8], fields: &[(usize, usize)]) -> &'a [u8] {
    &rec[..fields.get(13).map_or(rec.len(), |f| f.1)]
}

/// Opens a timeline for reading, with the reason in the family's codes when it cannot be.
pub fn open(path: &Path) -> Result<(std::fs::File, u64)> {
    let meta = std::fs::metadata(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => AllyError::table(ErrorCode::TableNotFound, path, "no such file"),
        _ => AllyError::table(ErrorCode::TableUnreadable, path, format!("cannot be opened ({e})")),
    })?;
    if meta.is_dir() {
        return Err(AllyError::table(ErrorCode::TableIsDirectory, path, "is a folder; name the timeline CSV allymacb wrote (-o)"));
    }
    let file = std::fs::File::open(path).map_err(|e| AllyError::table(ErrorCode::TableUnreadable, path, format!("cannot be opened ({e})")))?;
    if meta.len() == 0 {
        return Err(AllyError::table(ErrorCode::TableEmpty, path, "the file is empty"));
    }
    Ok((file, meta.len()))
}

/// Says whether a header line is allymacb's timeline header, and what it is when it is not.
pub fn check_header(path: &Path, header: &[u8]) -> Result<()> {
    let header = header.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(header);
    if header.contains(&0) || std::str::from_utf8(header).is_err() {
        return Err(AllyError::table(ErrorCode::TableBinary, path, "its first line is not text: this is not a CSV"));
    }
    let mut fields = Vec::new();
    split(header, &mut fields);
    let names: Vec<String> = fields.iter().map(|&(a, b)| text(&header[a..b]).trim().to_string()).collect();
    if names.iter().map(String::as_str).eq(CSV_HEADER.split(',')) {
        return Ok(());
    }
    let joined = names.join(",");
    if joined == HUNT_HEADER || joined.starts_with("rank,significant,p_value,q_value") {
        return Err(AllyError::table(ErrorCode::TableIsHuntTable, path, "this is a findings table (--hunt-out), not a timeline: give the timeline with --ui-timeline and this file with --ui-hunt"));
    }
    if joined.starts_with("time_created,size,type,mode,uid,gid") {
        return Err(AllyError::table(ErrorCode::TableOldLayout, path, "written by an earlier allymacb, with other columns: write the timeline again with this version"));
    }
    if names.len() != CSV_COLUMNS {
        return Err(AllyError::table(ErrorCode::TableColumnCount, path, format!("its header has {} column(s), a timeline of allymacb has {}", names.len(), CSV_COLUMNS)));
    }
    let other = names.iter().zip(CSV_HEADER.split(',')).find(|(a, b)| a.as_str() != *b).map(|(a, b)| format!("`{}` where `{}` goes", a, b)).unwrap_or_default();
    Err(AllyError::table(ErrorCode::TableNotAllymacb, path, format!("its header is not allymacb's ({other}): the timeline of another tool")))
}

/// Checks that a file is a timeline of allymacb by its header alone, without reading its rows.
pub fn check_file(path: &Path) -> Result<()> {
    let (file, _) = open(path)?;
    let mut recs = Records::with_room(file, 1 << 12);
    loop {
        match recs.next() {
            Ok(Some((header, _))) if header.is_empty() => continue,
            Ok(Some((header, _))) => return check_header(path, header),
            Ok(None) => return Err(AllyError::table(ErrorCode::TableEmpty, path, "the file has no header line")),
            Err(e) => return Err(AllyError::table(ErrorCode::TableReadFailed, path, format!("reading failed ({e})"))),
        }
    }
}

/// Reads timelines into one table, in time order. Rows without the 19 columns are left
/// out and rows without a readable time are kept apart, both counted in the warnings.
pub fn load(paths: &[PathBuf], progress: &Progress, opts: &LoadOptions) -> Result<(Table, Vec<Warning>)> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut opened = Vec::new();
    let mut total = 0;
    for p in paths {
        let whole = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        if seen.contains(&whole) {
            return Err(AllyError::table(ErrorCode::TableGivenTwice, p, "the same timeline is named twice"));
        }
        seen.push(whole);
        let (file, len) = open(p)?;
        total += len;
        opened.push((p.clone(), file));
    }
    if opened.len() > u16::MAX as usize {
        return Err(AllyError::table(ErrorCode::TableTooLarge, &paths[0], format!("{} timelines at once; one table holds {}", opened.len(), u16::MAX)));
    }
    progress.total.store(total, Ordering::Relaxed);
    progress.bytes.store(0, Ordering::Relaxed);
    progress.rows.store(0, Ordering::Relaxed);

    let mut t = Table { syms: Symbols::new(), ..Default::default() };
    let mut warnings = Vec::new();
    let mut fields: Vec<(usize, usize)> = Vec::new();
    let mut sorted = true;
    let mut last = (i64::MIN, 0u32);
    let mut done_bytes = 0u64;
    // the last text of each column is tried first: rows that follow each other mostly say
    // the same host, source and volume
    let mut recent: [(Sym, String); SYM_COLS] = std::array::from_fn(|_| (0, String::new()));
    const SYM_FIELDS: [usize; SYM_COLS] = [1, 2, 3, 4, 5, 6, 7, 9, 10, 13, 14, 16];

    for (file_ix, (path, file)) in opened.into_iter().enumerate() {
        let before = stamp(&path);
        let mut recs = Records::new(file);
        let read_err = |e: std::io::Error| AllyError::table(ErrorCode::TableReadFailed, &path, format!("reading failed ({e})"));
        // the header is the first line that is not blank
        loop {
            match recs.next().map_err(read_err)? {
                Some((header, _)) if header.is_empty() => continue,
                Some((header, _)) => break check_header(&path, header)?,
                None => return Err(AllyError::table(ErrorCode::TableEmpty, &path, "the file has no header line")),
            }
        }
        let mut info = FileInfo { path: path.clone(), rows: 0, skipped: 0, no_time: 0, stamp: before };
        let mut record = 0u64;
        let mut n = 0u32;
        loop {
            let consumed = recs.consumed();
            let Some((rec, _)) = recs.next().map_err(read_err)? else { break };
            if rec.is_empty() {
                continue;
            }
            record += 1;
            n = n.wrapping_add(1);
            if n % 4096 == 0 {
                progress.bytes.store(done_bytes + consumed, Ordering::Relaxed);
                progress.rows.store(t.rows.len() as u64, Ordering::Relaxed);
                if progress.cancel.load(Ordering::Relaxed) {
                    return Err(AllyError::table(ErrorCode::TableLoadCancelled, &path, "the reading was stopped"));
                }
            }
            split(rec, &mut fields);
            if fields.len() < CSV_COLUMNS {
                info.skipped += 1;
                continue;
            }
            if t.rows.len() as u64 >= opts.max_rows {
                return Err(AllyError::table(ErrorCode::TableTooLarge, &path, format!("more than {} rows: one table does not hold them. Narrow the timeline first (--filter-out with --ui-from and --ui-to writes a part of it)", thousands(opts.max_rows))));
            }
            let f = |i: usize| text(&rec[fields[i].0..fields[i].1]);
            let (secs, nanos) = match parse_iso(f(0).trim().as_bytes()) {
                Some(t) => t,
                None => {
                    info.no_time += 1;
                    (NO_TIME, 0)
                }
            };
            if (secs, nanos) < last {
                sorted = false;
            }
            last = (secs, nanos);
            let mut syms = [0 as Sym; SYM_COLS];
            for (k, &i) in SYM_FIELDS.iter().enumerate() {
                let s = f(i);
                syms[k] = if s.is_empty() {
                    0
                } else if recent[k].1 == *s {
                    recent[k].0
                } else {
                    let n = t.syms.get(&s);
                    recent[k] = (n, s.into_owned());
                    n
                };
            }
            let name = t.put(&f(12));
            let meta = t.put(&f(11));
            let row = Row {
                secs,
                nanos,
                file: file_ix as u16,
                macb: macb_bits(&f(3)),
                score: f(15).trim().parse::<u8>().unwrap_or(NO_SCORE),
                size: f(8).trim().parse().unwrap_or(0),
                key: key_of(event_columns(rec, &fields)),
                record: record as u32,
                name,
                meta,
                syms,
            };
            let (verdict, notes) = (f(17), f(18));
            if !verdict.is_empty() || !notes.is_empty() {
                // by the place the row has now; the places are set right after the sort
                t.marks.get_mut().unwrap().insert(t.rows.len() as u32, Mark { verdict: verdict.trim().to_string(), notes: notes.into_owned() });
            }
            t.rows.push(row);
            info.rows += 1;
        }
        done_bytes += recs.consumed();
        progress.bytes.store(done_bytes, Ordering::Relaxed);
        if info.rows == 0 && info.skipped > 0 {
            return Err(AllyError::table(ErrorCode::TableRowColumns, &path, format!("none of its {} row(s) has the {} columns of the header: the file is damaged or was cut", info.skipped, CSV_COLUMNS)));
        }
        if info.skipped > 0 {
            warnings.push(Warning { code: ErrorCode::TableRowColumns, path: path.clone(), count: info.skipped, message: format!("{} row(s) without the {} columns were left out", thousands(info.skipped), CSV_COLUMNS) });
        }
        if info.no_time > 0 {
            warnings.push(Warning { code: ErrorCode::TableRowTime, path: path.clone(), count: info.no_time, message: format!("{} row(s) have no readable time: they are shown, and left out of any time range", thousands(info.no_time)) });
        }
        t.files.push(info);
    }

    t.in_order = sorted;
    if !sorted {
        // a stable sort: rows of the same instant keep the order of the files
        use rayon::prelude::*;
        let marks = std::mem::take(t.marks.get_mut().unwrap());
        let mut order: Vec<u32> = (0..t.rows.len() as u32).collect();
        let rows = &t.rows;
        order.par_sort_by_key(|&i| (rows[i as usize].secs, rows[i as usize].nanos));
        if !marks.is_empty() {
            let mut now = HashMap::with_capacity(marks.len());
            for (place, &was) in order.iter().enumerate() {
                if let Some(m) = marks.get(&was) {
                    now.insert(place as u32, m.clone());
                }
            }
            *t.marks.get_mut().unwrap() = now;
        }
        t.rows = order.iter().map(|&i| rows[i as usize]).collect();
    }
    let first = t.rows.iter().find(|r| r.has_time()).map(|r| r.secs);
    t.span = first.zip(t.rows.last().filter(|r| r.has_time()).map(|r| r.secs));
    let (sig, cand) = (t.syms.find("significant"), t.syms.find("candidate"));
    let mut counts: [Vec<u64>; 6] = std::array::from_fn(|_| vec![0; t.syms.len()]);
    for (i, r) in t.rows.iter().enumerate() {
        let h = r.sym(Col::Hunt);
        if h != 0 && (Some(h) == sig || Some(h) == cand) {
            t.flagged.push(i as u32);
            t.significant += u64::from(Some(h) == sig);
        }
        for (k, c) in FACETS.iter().enumerate() {
            counts[k][r.sym(*c) as usize] += 1;
        }
    }
    for (k, c) in counts.into_iter().enumerate() {
        let mut f: Facet = c.into_iter().enumerate().filter(|(_, n)| *n > 0).map(|(s, n)| (s as Sym, n)).collect();
        f.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| t.syms.text(a.0).cmp(t.syms.text(b.0))));
        t.facets[k] = f;
    }
    progress.rows.store(t.rows.len() as u64, Ordering::Relaxed);
    Ok((t, warnings))
}

/// A record of a timeline file as the file has it, when it is still the row it was.
pub fn record_text(path: &Path, record: u32, key: u64) -> Result<String> {
    let (file, _) = open(path)?;
    let mut recs = Records::new(file);
    let mut fields = Vec::new();
    let mut n = 0u64;
    loop {
        match recs.next() {
            Ok(Some((rec, _))) => {
                if rec.is_empty() {
                    continue;
                }
                if n == record as u64 {
                    split(rec, &mut fields);
                    if key_of(event_columns(rec, &fields)) != key {
                        break;
                    }
                    return Ok(String::from_utf8_lossy(rec).into_owned());
                }
                n += 1;
            }
            Ok(None) => break,
            Err(e) => return Err(AllyError::table(ErrorCode::TableReadFailed, path, format!("reading failed ({e})"))),
        }
    }
    Err(AllyError::table(ErrorCode::TableChangedOnDisk, path, "the file is not as it was when it was opened (another program wrote it): open it again"))
}

/// Timelines written into a folder for tests of this crate.
#[cfg(test)]
pub mod testing {
    use super::*;

    pub fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("allymacb_sheet_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// One row of a timeline, without its line break.
    #[allow(clippy::too_many_arguments)]
    pub fn row(time: &str, host: &str, action: &str, typ: &str, source: &str, size: u64, deleted: &str, meta: &str, name: &str, hunt: &str, score: &str, why: &str) -> String {
        use crate::sheet::records::field;
        format!("{time},{host},{action},{typ},{source},0,0,C,{size},-rw-r--r--,{deleted},{},{},disk.E01:p2,{hunt},{score},{},,", field(meta), field(name), field(why))
    }

    /// A timeline of `n` rows a minute apart on two hosts; every tenth row is flagged.
    pub fn body(n: usize, breaks: &str) -> String {
        let mut s = String::from(CSV_HEADER);
        s.push_str(breaks);
        for i in 0..n {
            let host = if i % 2 == 0 { "WS01" } else { "SRV01" };
            let (hunt, score, why) = match i % 10 {
                3 => ("significant", "87", "rule future (high): a timestamp more than a day after the timeline was built"),
                7 => ("candidate", "41", "created at a whole second, modified earlier"),
                _ => ("", "", ""),
            };
            let typ = ["m...", ".a..", "..c.", "...b", "macb"][i % 5];
            let name = format!("C:\\Users\\alice\\AppData\\Local\\Temp\\file{:04}.{}", i, if i % 3 == 0 { "exe" } else { "txt" });
            let time = format!("2026-11-03T{:02}:{:02}:00Z", i / 60 % 24, i % 60);
            s.push_str(&row(&time, host, "", typ, "mft", 100 + i as u64, if i % 4 == 1 { "unallocated" } else { "" }, &format!("{}-128-1", 1000 + i), &name, hunt, score, why));
            s.push_str(breaks);
        }
        s
    }

    pub fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, body).unwrap();
        p
    }

    pub fn read(paths: &[PathBuf]) -> Table {
        load(paths, &Progress::default(), &LoadOptions::default()).unwrap().0
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn code(e: Result<(Table, Vec<Warning>)>) -> ErrorCode {
        match e {
            Err(e) => e.code(),
            Ok(_) => panic!("the read was expected to fail"),
        }
    }

    fn try_load(p: &Path) -> Result<(Table, Vec<Warning>)> {
        load(&[p.to_path_buf()], &Progress::default(), &LoadOptions::default())
    }

    #[test]
    fn the_columns_are_the_nineteen_of_the_header_in_its_order() {
        let names: Vec<&str> = Col::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names.join(","), CSV_HEADER);
        for c in Col::ALL {
            assert_eq!(Col::parse(c.name()), Some(c));
            assert_eq!(Col::ALL[c.index()], c);
        }
        assert_eq!(Col::parse("PATH"), Some(Col::FileName));
        assert_eq!(Col::parse("macb"), Some(Col::Type));
        assert_eq!(Col::parse("score"), Some(Col::Score));
        assert_eq!(Col::parse("command"), None);
    }

    #[test]
    fn a_timeline_is_read_row_for_row() {
        let d = dir("read");
        for breaks in ["\n", "\r\n"] {
            let p = write(&d, "t.csv", &body(50, breaks));
            let (t, warnings) = try_load(&p).unwrap();
            assert!(warnings.is_empty());
            assert_eq!(t.rows.len(), 50);
            assert_eq!(t.files[0].rows, 50);
            assert_eq!(t.cell(0, Col::Time), "2026-11-03T00:00:00Z");
            assert_eq!(t.cell(1, Col::Host), "SRV01");
            assert_eq!(t.cell(3, Col::Hunt), "significant");
            assert_eq!(t.cell(3, Col::Score), "87");
            assert_eq!(t.cell(3, Col::Why), "rule future (high): a timestamp more than a day after the timeline was built");
            assert_eq!(t.cell(4, Col::FileName), "C:\\Users\\alice\\AppData\\Local\\Temp\\file0004.txt");
            assert_eq!(t.cell(4, Col::Meta), "1004-128-1");
            assert_eq!(t.cell(4, Col::Size), "104");
            assert_eq!(t.cell(4, Col::Type), "macb");
            assert_eq!(t.rows[4].macb, 15);
            assert_eq!(t.cell(5, Col::Deleted), "unallocated");
            assert_eq!(t.cell(5, Col::Evidence), "disk.E01:p2");
            assert_eq!(t.rows[0].record, 1, "the header is record 0");
            assert_eq!(t.flagged, [3, 7, 13, 17, 23, 27, 33, 37, 43, 47]);
            assert_eq!(t.significant, 5);
            let t0 = parse_iso(b"2026-11-03T00:00:00Z").unwrap().0;
            assert_eq!(t.span, Some((t0, t0 + 49 * 60)));
            let hosts: Vec<(&str, u64)> = t.facet(Col::Host).iter().map(|&(s, n)| (t.syms.text(s), n)).collect();
            assert_eq!(hosts, [("SRV01", 25), ("WS01", 25)]);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn times_are_read_to_the_nanosecond() {
        assert_eq!(parse_iso(b"1970-01-01T00:00:00Z"), Some((0, 0)));
        assert_eq!(parse_iso(b"2024-02-29T12:35:00Z"), Some((1_709_210_100, 0)));
        assert_eq!(parse_iso(b"2025-01-24T13:56:57.745546Z"), Some((1_737_727_017, 745_546_000)));
        assert_eq!(parse_iso(b"2025-01-24 13:56:57.123456789"), Some((1_737_727_017, 123_456_789)));
        assert_eq!(parse_iso(b"1601-01-01T00:00:00Z"), Some((-11_644_473_600, 0)));
        for bad in ["", "2025-01-24", "2025-13-01T00:00:00Z", "2025-01-24T25:00:00Z", "2025-01-24T13:56:57.Z", "2025-01-24T13:56:57+01:00", "yesterday at nine o'clock"] {
            assert_eq!(parse_iso(bad.as_bytes()), None, "{bad}");
        }
        // what chrono says of the same instants
        for s in ["2000-03-01T00:00:00Z", "1999-12-31T23:59:59Z", "2100-02-28T06:07:08Z", "1900-03-01T00:00:00Z"] {
            let want = chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp();
            assert_eq!(parse_iso(s.as_bytes()), Some((want, 0)), "{s}");
        }
        assert_eq!(fmt_time(1_737_727_017, 745_546_000, 3), "2025-01-24 13:56:57.745");
        assert_eq!(fmt_time_full(1_737_727_017, 745_546_000), "2025-01-24 13:56:57.745546");
        assert_eq!(fmt_time_full(1_737_727_017, 0), "2025-01-24 13:56:57");
        assert_eq!(fmt_time(NO_TIME, 0, 3), "");
    }

    #[test]
    fn a_file_that_is_not_there_is_err_table_not_found() {
        assert_eq!(code(try_load(Path::new("/no/such/folder/timeline.csv"))), ErrorCode::TableNotFound);
    }

    #[test]
    fn a_folder_is_err_table_is_directory() {
        let d = dir("isdir");
        let e = try_load(&d).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableIsDirectory);
        assert!(e.to_string().contains("ERR_TABLE_IS_DIRECTORY_11003"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_opened_is_err_table_unreadable() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("unreadable");
        let p = write(&d, "t.csv", &body(3, "\n"));
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
        // root reads anything: the test says nothing there
        if std::fs::File::open(&p).is_err() {
            assert_eq!(code(try_load(&p)), ErrorCode::TableUnreadable);
        }
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_empty_file_is_err_table_empty() {
        let d = dir("empty");
        assert_eq!(code(try_load(&write(&d, "t.csv", ""))), ErrorCode::TableEmpty);
        assert_eq!(code(try_load(&write(&d, "blank.csv", "\n\n\n"))), ErrorCode::TableEmpty, "only blank lines: no header");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_timeline_of_another_tool_is_err_table_not_allymacb() {
        let d = dir("other");
        let masstin = "time_created,dst_computer,event_type,event_id,logon_type,target_user_name,target_domain_name,src_computer,src_ip,subject_user_name,subject_domain_name,logon_id,detail,log_filename,hunt,hunt_score,hunt_why,verdict,notes\n";
        let e = try_load(&write(&d, "m.csv", masstin)).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableNotAllymacb);
        assert!(e.to_string().contains("`dst_computer` where `host` goes"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_header_of_another_length_is_err_table_column_count() {
        let d = dir("count");
        let e = try_load(&write(&d, "t.csv", "time,host,what\n1,2,3\n")).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableColumnCount);
        assert!(e.to_string().contains("3 column(s)"), "{e}");
        let more = format!("{},extra\n", CSV_HEADER);
        assert_eq!(code(try_load(&write(&d, "more.csv", &more))), ErrorCode::TableColumnCount);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_findings_table_given_as_a_timeline_is_err_table_is_hunt_table() {
        let d = dir("hunt");
        let e = try_load(&write(&d, "h.csv", &format!("{}\n", HUNT_HEADER))).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableIsHuntTable);
        assert!(e.to_string().contains("--ui-hunt"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_timeline_of_an_earlier_version_is_err_table_old_layout() {
        let d = dir("old");
        let p = write(&d, "t.csv", "time_created,size,type,mode,uid,gid,meta,file_name,source,flags\n2024-01-01T00:00:00Z,1,m...,-rw,0,0,5,/etc/passwd,ext4,\n");
        assert_eq!(code(try_load(&p)), ErrorCode::TableOldLayout);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_binary_file_is_err_table_binary() {
        let d = dir("binary");
        let p = d.join("t.csv");
        std::fs::write(&p, b"FILE0\x00\x03\x00\x00\xff\xfe\x00\n").unwrap();
        assert_eq!(code(try_load(&p)), ErrorCode::TableBinary);
        std::fs::write(&p, b"time_created,\xff\xfe\n").unwrap();
        assert_eq!(code(try_load(&p)), ErrorCode::TableBinary, "not UTF-8");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_without_the_columns_are_left_out_and_counted_as_err_table_row_columns() {
        let d = dir("rows");
        let mut b = body(4, "\n");
        b.push_str("2026-11-03T05:00:00Z,WS01,cut short\n");
        b.push_str("another line that is no row\n");
        let (t, warnings) = try_load(&write(&d, "t.csv", &b)).unwrap();
        assert_eq!(t.rows.len(), 4);
        assert_eq!(t.files[0].skipped, 2);
        assert_eq!(warnings.len(), 1);
        assert_eq!((warnings[0].code, warnings[0].count), (ErrorCode::TableRowColumns, 2));
        assert!(warnings[0].to_string().contains("ERR_TABLE_ROW_COLUMNS_11008"));
        // none good: the file is not a timeline any more
        let none = format!("{}\nno,row,here\nnor,here\n", CSV_HEADER);
        assert_eq!(code(try_load(&write(&d, "none.csv", &none))), ErrorCode::TableRowColumns);
        // a header alone is a timeline with no rows, and no error
        let (t, w) = try_load(&write(&d, "header.csv", &format!("{}\n", CSV_HEADER))).unwrap();
        assert!(t.rows.is_empty() && w.is_empty() && t.span.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_row_without_a_readable_time_is_kept_and_counted_as_err_table_row_time() {
        let d = dir("notime");
        let mut b = body(3, "\n");
        b.push_str(&row("not a time", "WS01", "", "m...", "mft", 1, "", "9", "C:\\x", "", "", ""));
        b.push('\n');
        let (t, warnings) = try_load(&write(&d, "t.csv", &b)).unwrap();
        assert_eq!(t.rows.len(), 4);
        assert_eq!((warnings[0].code, warnings[0].count), (ErrorCode::TableRowTime, 1));
        // without a time it sorts before every other row and is in no time range
        assert!(!t.rows[0].has_time());
        assert_eq!(t.cell(0, Col::FileName), "C:\\x");
        assert_eq!(t.cell(0, Col::Time), "");
        assert_eq!(t.time_range(Some(0), None), 1..4);
        assert_eq!(t.time_range(None, None), 0..4);
        assert!(t.span.is_some(), "the span is of the rows that have a time");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn more_rows_than_a_table_holds_is_err_table_too_large() {
        let d = dir("large");
        let p = write(&d, "t.csv", &body(10, "\n"));
        let e = load(&[p], &Progress::default(), &LoadOptions { max_rows: 3 }).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableTooLarge);
        assert!(e.to_string().contains("--filter-out"), "it says what to do: {e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_same_timeline_twice_is_err_table_given_twice() {
        let d = dir("twice");
        let p = write(&d, "t.csv", &body(3, "\n"));
        let other_way = d.join(".").join("t.csv");
        let e = load(&[p, other_way], &Progress::default(), &LoadOptions::default()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::TableGivenTwice);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_read_stopped_from_outside_is_err_table_load_cancelled() {
        let d = dir("cancel");
        let p = write(&d, "t.csv", &body(10_000, "\n"));
        let progress = Progress::default();
        progress.cancel.store(true, Ordering::Relaxed);
        assert_eq!(load(&[p], &progress, &LoadOptions::default()).unwrap_err().code(), ErrorCode::TableLoadCancelled);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_timelines_become_one_table_in_time_order_and_marks_follow_their_rows() {
        let d = dir("two");
        let mut a = format!("{}\n", CSV_HEADER);
        let mut b = a.clone();
        for (body, host, minutes) in [(&mut a, "WS01", [1, 3, 5]), (&mut b, "SRV01", [0, 2, 4])] {
            for m in minutes {
                let mut r = row(&format!("2026-11-03T10:{:02}:00Z", m), host, "", "m...", "mft", 1, "", "7", &format!("C:\\f{m}"), "", "", "");
                if m == 4 || m == 1 {
                    r.push_str("with a note");
                    r = r.replacen(",,with a note", ",suspicious,with a note", 1);
                }
                body.push_str(&r);
                body.push('\n');
            }
        }
        let t = read(&[write(&d, "a.csv", &a), write(&d, "b.csv", &b)]);
        let names: Vec<String> = (0..6).map(|i| t.cell(i, Col::FileName).into_owned()).collect();
        assert_eq!(names, ["C:\\f0", "C:\\f1", "C:\\f2", "C:\\f3", "C:\\f4", "C:\\f5"]);
        assert_eq!(t.rows.iter().map(|r| r.file).collect::<Vec<_>>(), [1, 0, 1, 0, 1, 0]);
        assert_eq!(t.mark(1), Mark { verdict: "suspicious".into(), notes: "with a note".into() });
        assert_eq!(t.mark(4), Mark { verdict: "suspicious".into(), notes: "with a note".into() });
        assert!(t.mark(0).is_empty() && t.mark(2).is_empty());
        assert_eq!(t.marked(), 2);
        // each row still knows where it was in its own file
        assert_eq!((t.rows[4].file, t.rows[4].record), (1, 3));
        assert_eq!(t.find_record(1, 3, t.rows[4].key), Some(4));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn progress_reaches_the_end_of_the_file() {
        let d = dir("progress");
        let p = write(&d, "t.csv", &body(9000, "\r\n"));
        let progress = Progress::default();
        let (t, _) = load(std::slice::from_ref(&p), &progress, &LoadOptions::default()).unwrap();
        assert_eq!(progress.bytes.load(Ordering::Relaxed), std::fs::metadata(&p).unwrap().len());
        assert_eq!(progress.rows.load(Ordering::Relaxed), 9000);
        assert_eq!(progress.share(), 1.0);
        assert_eq!(t.rows.len(), 9000);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_header_a_spreadsheet_rewrote_is_still_the_header() {
        let d = dir("bom");
        let quoted: Vec<String> = CSV_HEADER.split(',').map(|c| format!("\"{c}\"")).collect();
        let b = format!("\u{feff}{}\r\n{}\r\n", quoted.join(","), row("2026-11-03T10:00:00Z", "WS01", "", "m...", "mft", 1, "", "7", "C:\\f", "", "", ""));
        let t = read(&[write(&d, "t.csv", &b)]);
        assert_eq!(t.rows.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_path_is_told_from_its_tags_and_put_in_its_folder() {
        assert_eq!(bare_path("C:\\Windows\\cmd.exe ($FILE_NAME: 0x30)"), "C:\\Windows\\cmd.exe");
        assert_eq!(bare_path("C:\\a\\b.txt (USN: FILE_CREATE)"), "C:\\a\\b.txt");
        assert_eq!(bare_path("C:\\a\\b.txt (carved @0x1f000)"), "C:\\a\\b.txt");
        assert_eq!(folder_of("C:\\Users\\alice\\AppData\\x.exe ($FILE_NAME: 0x30)", 0), "C:\\Users\\alice\\AppData");
        assert_eq!(folder_of("C:\\Users\\alice\\AppData\\x.exe", 1), "C:\\Users");
        assert_eq!(folder_of("C:\\Users\\alice\\AppData\\x.exe", 2), "C:\\Users\\alice");
        assert_eq!(folder_of("C:\\Users\\alice\\AppData\\x.exe", 9), "C:\\Users\\alice\\AppData");
        assert_eq!(folder_of("C:\\pagefile.sys", 0), "C:\\");
        assert_eq!(folder_of("/etc/ssh/sshd_config", 0), "/etc/ssh");
        assert_eq!(folder_of("/etc/ssh/sshd_config", 1), "/etc");
        assert_eq!(folder_of("/vmlinuz", 0), "/");
        assert_eq!(folder_of("orphan", 0), "");
    }

    #[test]
    fn sizes_and_counts_are_said_in_words() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(1023), "1023 B");
        assert_eq!(human_size(1536), "1.5 KB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn a_record_is_read_again_as_the_file_has_it_or_err_table_changed_on_disk() {
        let d = dir("record");
        let p = write(&d, "t.csv", &body(5, "\r\n"));
        let t = read(std::slice::from_ref(&p));
        let line = record_text(&p, t.rows[2].record, t.rows[2].key).unwrap();
        assert!(line.starts_with("2026-11-03T00:02:00Z,WS01,"), "{line}");
        // another program wrote the file: the record at that place is another row
        write(&d, "t.csv", &body(5, "\r\n").replace("file0002", "other"));
        assert_eq!(record_text(&p, t.rows[2].record, t.rows[2].key).unwrap_err().code(), ErrorCode::TableChangedOnDisk);
        assert_eq!(record_text(&p, 99, 1).unwrap_err().code(), ErrorCode::TableChangedOnDisk);
        let _ = std::fs::remove_dir_all(&d);
    }
}
