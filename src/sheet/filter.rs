//! Narrowing the rows of a table: a time range, the rows agentc00pr named, and terms, all
//! of which a row must pass. The window and the command line build the same filter, so
//! what is seen in one is what the other writes.
//!
//! A term is `column:text` (the column contains the text, letters in any case),
//! `column=text` (it is that text), `column!=text`, or for `size` and `hunt_score` a
//! comparison (`size>10k`, `hunt_score>=50`). A `-` before a term leaves out the rows that
//! pass it. `a|b` after the operator is either of the two. A word alone is looked for in
//! the path (`file_name`). Quotes keep spaces together: `path:"Program Files"`.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};

use super::agentlink::Named;
use super::table::{Col, Mark, Row, Table, NO_SCORE, VERDICTS};
use crate::error::{AllyError, ErrorCode, Result};

/// The states of the hunt, as the `hunt` column says them.
pub const HUNT_STATES: [&str; 5] = ["significant", "candidate", "not_evaluated", "habitual", "baseline"];

/// The ways of being deleted, as the `deleted` column says them.
pub const DELETED_KINDS: [&str; 3] = ["unallocated", "dtime", "usn"];

/// The most terms and the most characters of a filter.
pub const MOST_TERMS: usize = 64;
pub const MOST_CHARS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `:` the column contains the text.
    Has,
    /// `=` the column is the text.
    Is,
    Gt,
    Ge,
    Lt,
    Le,
}

impl Op {
    fn text(self) -> &'static str {
        match self {
            Op::Has => ":",
            Op::Is => "=",
            Op::Gt => ">",
            Op::Ge => ">=",
            Op::Lt => "<",
            Op::Le => "<=",
        }
    }
}

/// One term of a filter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub col: Col,
    pub op: Op,
    /// Any of these passes.
    pub values: Vec<String>,
    /// Leaves out the rows that pass.
    pub not: bool,
}

impl Clause {
    pub fn new(col: Col, op: Op, value: &str) -> Clause {
        Clause { col, op, values: vec![value.to_string()], not: false }
    }

    /// The term as it is typed: what parses back to this clause.
    pub fn text(&self) -> String {
        let quote = |v: &String| if v.is_empty() || v.contains(char::is_whitespace) || v.contains('"') { format!("\"{}\"", v.replace('"', "")) } else { v.clone() };
        let values = self.values.iter().map(quote).collect::<Vec<_>>().join("|");
        // a bare word is looked for in the path, and says so only when it must
        let col = match self.col {
            Col::FileName => "path",
            Col::Type if self.op == Op::Has => "macb",
            c => c.name(),
        };
        format!("{}{}{}{}", if self.not { "-" } else { "" }, col, self.op.text(), values)
    }
}

fn bad(code: ErrorCode, term: &str, message: impl Into<String>) -> AllyError {
    AllyError::filter(code, term, message)
}

/// A size with its unit: `1000`, `10k`, `5M`, `2g` (powers of 1024).
fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (digits, mult) = match s.as_bytes().last()?.to_ascii_lowercase() {
        b'k' => (&s[..s.len() - 1], 1u64 << 10),
        b'm' => (&s[..s.len() - 1], 1 << 20),
        b'g' => (&s[..s.len() - 1], 1 << 30),
        b't' => (&s[..s.len() - 1], 1 << 40),
        _ => (s, 1),
    };
    digits.parse::<u64>().ok()?.checked_mul(mult)
}

/// One term as typed, checked against what its column can be asked.
fn parse_term(raw: &str) -> Result<Clause> {
    let (not, body) = match raw.strip_prefix('-') {
        // a lone `-`, or `-` before a quote or a column: the term is left out
        Some(rest) if !rest.is_empty() => (true, rest),
        _ => (false, raw),
    };
    let unquote = |s: &str| s.replace('"', "");
    // the column: letters and `_` right before an operator
    let name_len = body.bytes().take_while(|c| c.is_ascii_alphabetic() || *c == b'_').count();
    let after = &body[name_len..];
    let op = [("!=", Op::Is, true), (">=", Op::Ge, false), ("<=", Op::Le, false), (":", Op::Has, false), ("=", Op::Is, false), (">", Op::Gt, false), ("<", Op::Lt, false)].into_iter().find(|(text, _, _)| after.starts_with(text));
    let (name, op) = (&body[..name_len], op);
    // no column before an operator, or a single letter (the drive of `C:\Windows`): a word
    // looked for in the path
    let Some((op_text, op, negates)) = op.filter(|_| name_len >= 2) else {
        let word = unquote(if not { body } else { raw });
        if word.is_empty() {
            return Err(bad(ErrorCode::FilterEmptyValue, raw, "nothing to look for"));
        }
        return Ok(Clause { col: Col::FileName, op: Op::Has, values: vec![word], not });
    };
    let not = not != negates;
    let col = Col::parse(name).ok_or_else(|| {
        let names: Vec<&str> = Col::ALL.iter().map(|c| c.name()).collect();
        bad(ErrorCode::FilterUnknownColumn, raw, format!("`{name}` is not a column. The columns: {} (and path, macb, score, why for file_name, type, hunt_score, hunt_why). A text with `:` or `=` in it goes in quotes", names.join(", ")))
    })?;
    if col == Col::Time {
        return Err(bad(ErrorCode::FilterTimeColumn, raw, "a time range is not a term of the filter: it goes in --ui-from and --ui-to (in the window, the two boxes of the time range or a drag over the strip)"));
    }
    let value = &after[op_text.len()..];
    let values: Vec<String> = value.split('|').map(unquote).collect();
    if values.iter().any(|v| v.is_empty()) {
        return Err(bad(ErrorCode::FilterEmptyValue, raw, format!("nothing after `{name}{op_text}`; a column that is empty is asked for with `{name}=none`")));
    }
    let numeric = matches!(col, Col::Size | Col::Score);
    if matches!(op, Op::Gt | Op::Ge | Op::Lt | Op::Le) && !numeric {
        return Err(bad(ErrorCode::FilterBadOperator, raw, format!("`{}` compares numbers, and `{}` is text: only size and hunt_score are numbers", op.text(), col.name())));
    }
    let lower = |v: &String| v.to_ascii_lowercase();
    match col {
        Col::Size => {
            if let Some(v) = values.iter().find(|v| parse_size(v).is_none()) {
                return Err(bad(ErrorCode::FilterBadNumber, raw, format!("`{v}` is not a size: a number of bytes, or one with k, m, g (size>10k)")));
            }
        }
        Col::Score => {
            if let Some(v) = values.iter().find(|v| v.parse::<u8>().map_or(true, |n| n > 100) && lower(v) != "none") {
                return Err(bad(ErrorCode::FilterBadNumber, raw, format!("`{v}` is not a score: a number from 0 to 100, or none")));
            }
        }
        Col::Type if op == Op::Has => {
            if let Some(v) = values.iter().find(|v| !v.bytes().all(|c| b"macbMACB".contains(&c))) {
                return Err(bad(ErrorCode::FilterBadMacb, raw, format!("`{v}`: the letters of macb are m (modified), a (accessed), c (changed) and b (born); `type=m.c.` asks for the column as written")));
            }
        }
        Col::Hunt if op == Op::Is => {
            if let Some(v) = values.iter().find(|v| !HUNT_STATES.contains(&lower(v).as_str()) && !["flagged", "none"].contains(&lower(v).as_str())) {
                return Err(bad(ErrorCode::FilterBadHunt, raw, format!("`{v}` is not a state of the hunt: {}, flagged (significant or candidate) or none", HUNT_STATES.join(", "))));
            }
        }
        Col::Verdict if op == Op::Is => {
            if let Some(v) = values.iter().find(|v| !VERDICTS.contains(&lower(v).as_str()) && !["marked", "unmarked", "none"].contains(&lower(v).as_str())) {
                return Err(bad(ErrorCode::FilterBadVerdict, raw, format!("`{v}` is not a verdict: {}, marked (any of them) or none", VERDICTS.join(", "))));
            }
        }
        Col::Deleted if op == Op::Is => {
            if let Some(v) = values.iter().find(|v| !DELETED_KINDS.contains(&lower(v).as_str()) && !["yes", "no", "none"].contains(&lower(v).as_str())) {
                return Err(bad(ErrorCode::FilterBadDeleted, raw, format!("`{v}`: deleted is yes, no, or how it is known ({})", DELETED_KINDS.join(", "))));
            }
        }
        _ => {}
    }
    Ok(Clause { col, op: if numeric && op == Op::Has { Op::Is } else { op }, values, not })
}

/// The terms of a filter as typed.
pub fn parse_expr(text: &str) -> Result<Vec<Clause>> {
    if text.chars().count() > MOST_CHARS {
        return Err(bad(ErrorCode::FilterTooLong, &text.chars().take(40).collect::<String>(), format!("a filter of more than {MOST_CHARS} characters")));
    }
    let mut terms: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                cur.push(c);
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    terms.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if quoted {
        return Err(bad(ErrorCode::FilterUnterminatedQuote, text, "a quote is opened and never closed"));
    }
    if !cur.is_empty() {
        terms.push(cur);
    }
    if terms.len() > MOST_TERMS {
        return Err(bad(ErrorCode::FilterTooLong, &text.chars().take(40).collect::<String>(), format!("{} terms; a filter has {MOST_TERMS} at most", terms.len())));
    }
    terms.iter().map(|t| parse_term(t)).collect()
}

/// A UTC time as typed: `2026-11-03`, `2026-11-03 14:00`, `2026-11-03 14:00:05`, with a `T`
/// and a `Z` allowed. As the end of a range (`end`), what was not said is its last second:
/// a day ends at 23:59:59, a minute at its second 59.
pub fn parse_time(text: &str, end: bool) -> Result<i64> {
    let t = text.trim().trim_end_matches('Z').replace('T', " ");
    let day = |d: chrono::NaiveDate, h, m, s| d.and_hms_opt(h, m, s).map(|d| d.and_utc().timestamp());
    let got = if let Ok(d) = chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M:%S%.f") {
        Some(d.and_utc().timestamp())
    } else if let Ok(d) = chrono::NaiveDateTime::parse_from_str(&t, "%Y-%m-%d %H:%M") {
        Some(d.and_utc().timestamp() + if end { 59 } else { 0 })
    } else if let Ok(d) = chrono::NaiveDate::parse_from_str(&t, "%Y-%m-%d") {
        if end { day(d, 23, 59, 59) } else { day(d, 0, 0, 0) }
    } else {
        None
    };
    got.ok_or_else(|| bad(ErrorCode::FilterBadTime, text, "not a UTC time: YYYY-MM-DD, YYYY-MM-DD HH:MM or YYYY-MM-DD HH:MM:SS"))
}

/// What the rows are narrowed by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Seconds since 1970, both in.
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub clauses: Vec<Clause>,
    /// Only the rows that answer to one of these, when any is given.
    pub events: Vec<Named>,
}

impl Filter {
    /// A filter from what the command line gives: `--ui-from`, `--ui-to`, every
    /// `--ui-filter`, and the rows named.
    pub fn from_args(from: Option<&str>, to: Option<&str>, exprs: &[String], events: Vec<Named>) -> Result<Filter> {
        let from = from.map(|s| parse_time(s, false)).transpose()?;
        let to = to.map(|s| parse_time(s, true)).transpose()?;
        if let (Some(a), Some(b)) = (from, to)
            && a > b
        {
            return Err(bad(ErrorCode::FilterTimeOrder, &format!("{} .. {}", super::table::fmt_time(a, 0, 0), super::table::fmt_time(b, 0, 0)), "the range starts after it ends"));
        }
        let mut clauses = Vec::new();
        for e in exprs {
            clauses.extend(parse_expr(e)?);
        }
        if clauses.len() > MOST_TERMS {
            return Err(bad(ErrorCode::FilterTooLong, "", format!("{} terms; a filter has {MOST_TERMS} at most", clauses.len())));
        }
        Ok(Filter { from, to, clauses, events })
    }

    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.to.is_none() && self.clauses.is_empty() && self.events.is_empty()
    }

    /// The terms as one text, as `--ui-filter` takes them.
    pub fn expr(&self) -> String {
        self.clauses.iter().map(Clause::text).collect::<Vec<_>>().join(" ")
    }

    /// The same filter as options of the command line (the rows named apart: they go in a
    /// file).
    pub fn args(&self) -> Vec<String> {
        let mut a = Vec::new();
        if let Some(t) = self.from {
            a.extend(["--ui-from".to_string(), super::table::fmt_time(t, 0, 0)]);
        }
        if let Some(t) = self.to {
            a.extend(["--ui-to".to_string(), super::table::fmt_time(t, 0, 0)]);
        }
        if !self.clauses.is_empty() {
            a.extend(["--ui-filter".to_string(), self.expr()]);
        }
        a
    }
}

/// The fast filters of the window: what its buttons and menus hold, turned into the terms
/// the command line would be given.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quick {
    pub hosts: BTreeSet<String>,
    /// Letters of macb as bits (m 1, a 2, c 4, b 8); 0 asks nothing.
    pub macb: u8,
    pub actions: BTreeSet<String>,
    pub sources: BTreeSet<String>,
    pub deleted: Option<bool>,
    /// `flagged`, `significant` or `candidate`; empty asks nothing.
    pub hunt: String,
    /// `marked`, `none` or a verdict; empty asks nothing.
    pub verdict: String,
}

impl Quick {
    pub fn is_empty(&self) -> bool {
        *self == Quick::default()
    }

    pub fn clauses(&self) -> Vec<Clause> {
        let mut out = Vec::new();
        let set = |col, values: &BTreeSet<String>| Clause { col, op: Op::Is, values: values.iter().map(|v| if v.is_empty() { "none".to_string() } else { v.clone() }).collect(), not: false };
        if !self.hosts.is_empty() {
            out.push(set(Col::Host, &self.hosts));
        }
        if self.macb != 0 {
            let letters: String = [(1, 'm'), (2, 'a'), (4, 'c'), (8, 'b')].iter().filter(|(bit, _)| self.macb & bit != 0).map(|(_, c)| *c).collect();
            out.push(Clause::new(Col::Type, Op::Has, &letters));
        }
        if !self.actions.is_empty() {
            out.push(set(Col::Action, &self.actions));
        }
        if !self.sources.is_empty() {
            out.push(set(Col::Source, &self.sources));
        }
        if let Some(d) = self.deleted {
            out.push(Clause::new(Col::Deleted, Op::Is, if d { "yes" } else { "no" }));
        }
        if !self.hunt.is_empty() {
            out.push(Clause::new(Col::Hunt, Op::Is, &self.hunt));
        }
        if !self.verdict.is_empty() {
            out.push(Clause::new(Col::Verdict, Op::Is, &self.verdict));
        }
        out
    }
}

/// Whether `hay` has `needle` in it, letters of ASCII in any case. `needle` in lower case.
pub fn contains_ci(hay: &[u8], needle: &[u8]) -> bool {
    let Some(&first) = needle.first() else { return true };
    if hay.len() < needle.len() {
        return false;
    }
    let last = hay.len() - needle.len();
    let mut from = 0;
    while from <= last {
        match memchr::memchr2(first, first.to_ascii_uppercase(), &hay[from..=last]) {
            Some(i) => {
                let at = from + i;
                if hay[at..at + needle.len()].eq_ignore_ascii_case(needle) {
                    return true;
                }
                from = at + 1;
            }
            None => return false,
        }
    }
    false
}

enum Test {
    /// A column of texts held once: whether each of them passes, worked out once.
    Syms(Col, Vec<bool>),
    Macb(u8),
    NameHas(Vec<Vec<u8>>),
    NameIs(Vec<String>),
    MetaHas(Vec<Vec<u8>>),
    MetaIs(Vec<String>),
    Size(Op, Vec<u64>),
    /// `None` asks for a row with no score.
    Score(Op, Vec<Option<u8>>),
    Verdict(Op, Vec<String>),
    Notes(Op, Vec<String>),
}

fn compare<T: PartialOrd>(op: Op, have: T, want: T) -> bool {
    match op {
        Op::Gt => have > want,
        Op::Ge => have >= want,
        Op::Lt => have < want,
        Op::Le => have <= want,
        Op::Has | Op::Is => have == want,
    }
}

/// A filter made ready for one table.
pub struct Compiled<'a> {
    t: &'a Table,
    tests: Vec<(Test, bool)>,
    events: &'a [Named],
    marks: &'a HashMap<u32, Mark>,
}

impl<'a> Compiled<'a> {
    pub fn new(t: &'a Table, f: &'a Filter, marks: &'a HashMap<u32, Mark>) -> Compiled<'a> {
        let lower = |c: &Clause| -> Vec<String> { c.values.iter().map(|v| v.to_ascii_lowercase()).collect() };
        let bytes = |c: &Clause| -> Vec<Vec<u8>> { lower(c).into_iter().map(String::into_bytes).collect() };
        let tests = f
            .clauses
            .iter()
            .map(|c| {
                let test = match c.col {
                    Col::Type if c.op == Op::Has => Test::Macb(c.values.iter().fold(0, |b, v| b | super::table::macb_bits(v))),
                    Col::FileName if c.op == Op::Has => Test::NameHas(bytes(c)),
                    Col::FileName => Test::NameIs(c.values.clone()),
                    Col::Meta if c.op == Op::Has => Test::MetaHas(bytes(c)),
                    Col::Meta => Test::MetaIs(c.values.clone()),
                    Col::Size => Test::Size(c.op, c.values.iter().filter_map(|v| parse_size(v)).collect()),
                    Col::Score => Test::Score(c.op, c.values.iter().map(|v| v.parse().ok()).collect()),
                    Col::Verdict => Test::Verdict(c.op, lower(c)),
                    Col::Notes => Test::Notes(c.op, lower(c)),
                    // the time is not a term: a clause on it passes every row
                    Col::Time => Test::Macb(0),
                    col => {
                        let wants = lower(c);
                        let passes = |text: &str| -> bool {
                            let text_l = text.to_ascii_lowercase();
                            wants.iter().any(|w| match (c.op, col, w.as_str()) {
                                (Op::Has, _, w) => contains_ci(text.as_bytes(), w.as_bytes()),
                                (_, _, "none") => text.is_empty(),
                                (_, Col::Hunt, "flagged") => matches!(text, "significant" | "candidate"),
                                (_, Col::Deleted, "yes") => !text.is_empty(),
                                (_, Col::Deleted, "no") => text.is_empty(),
                                (_, _, w) => text_l == w,
                            })
                        };
                        Test::Syms(col, t.syms.iter().map(|(_, s)| passes(s)).collect())
                    }
                };
                (test, c.not)
            })
            .collect();
        Compiled { t, tests, events: &f.events, marks }
    }

    /// Whether a row passes everything but the time range.
    pub fn passes(&self, row: u32, r: &Row) -> bool {
        for (test, not) in &self.tests {
            let ok = match test {
                Test::Syms(col, allowed) => allowed.get(r.sym(*col) as usize).copied().unwrap_or(false),
                Test::Macb(bits) => *bits == 0 || r.macb & bits != 0,
                Test::NameHas(needles) => {
                    let hay = self.t.name_bytes(r);
                    needles.iter().any(|n| contains_ci(hay, n))
                }
                Test::NameIs(wants) => {
                    let name = self.t.name(r);
                    wants.iter().any(|w| name.eq_ignore_ascii_case(w))
                }
                Test::MetaHas(needles) => {
                    let hay = self.t.meta_bytes(r);
                    needles.iter().any(|n| contains_ci(hay, n))
                }
                Test::MetaIs(wants) => {
                    let meta = self.t.meta(r);
                    wants.iter().any(|w| meta.eq_ignore_ascii_case(w))
                }
                Test::Size(op, wants) => wants.iter().any(|w| compare(*op, r.size, *w)),
                Test::Score(op, wants) => wants.iter().any(|w| match w {
                    None => r.score == NO_SCORE,
                    Some(w) => r.score != NO_SCORE && compare(*op, r.score, *w),
                }),
                Test::Verdict(op, wants) => {
                    let v = self.marks.get(&row).map_or("", |m| m.verdict.as_str());
                    wants.iter().any(|w| match (op, w.as_str()) {
                        (Op::Has, w) => contains_ci(v.as_bytes(), w.as_bytes()),
                        (_, "marked") => !v.is_empty(),
                        (_, "unmarked" | "none") => v.is_empty(),
                        (_, w) => v.eq_ignore_ascii_case(w),
                    })
                }
                Test::Notes(op, wants) => {
                    let n = self.marks.get(&row).map_or("", |m| m.notes.as_str());
                    wants.iter().any(|w| match (op, w.as_str()) {
                        (Op::Has, w) => contains_ci(n.as_bytes(), w.as_bytes()),
                        (_, "none") => n.is_empty(),
                        (_, w) => n.eq_ignore_ascii_case(w),
                    })
                }
            };
            if ok == *not {
                return false;
            }
        }
        self.events.is_empty() || self.events.iter().any(|e| e.matches(self.t, r))
    }
}

/// The rows a filter leaves.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Applied {
    /// The rows that pass everything but the time range, in time order: what the strip of
    /// activity over time is drawn from, so the range chosen shows among the rest.
    pub base: Vec<u32>,
    /// The part of `base` inside the time range: the rows shown.
    pub lo: usize,
    pub hi: usize,
}

impl Applied {
    pub fn shown(&self) -> &[u32] {
        &self.base[self.lo..self.hi]
    }
}

/// The part of `base` (rows in time order) from `from` to `to`, both in.
pub fn range_of(t: &Table, base: &[u32], from: Option<i64>, to: Option<i64>) -> (usize, usize) {
    if from.is_none() && to.is_none() {
        return (0, base.len());
    }
    let secs = |i: &u32| t.rows[*i as usize].secs;
    // a row without a time is in no range
    let lo = base.partition_point(|i| secs(i) < from.unwrap_or(i64::MIN + 1).max(i64::MIN + 1));
    let hi = match to {
        Some(to) => base.partition_point(|i| secs(i) <= to),
        None => base.len(),
    };
    (lo, hi.max(lo))
}

/// Narrows a table. Every processor works on it; `cancel` set from outside ends it early,
/// and what comes back then is not to be used.
pub fn apply(t: &Table, f: &Filter, marks: &HashMap<u32, Mark>, cancel: &AtomicBool) -> Applied {
    use rayon::prelude::*;
    let c = Compiled::new(t, f, marks);
    let base: Vec<u32> = if c.tests.is_empty() && c.events.is_empty() {
        (0..t.rows.len() as u32).collect()
    } else {
        (0..t.rows.len() as u32).into_par_iter().with_min_len(4096).filter(|&i| !cancel.load(Ordering::Relaxed) && c.passes(i, &t.rows[i as usize])).collect()
    };
    let (lo, hi) = range_of(t, &base, f.from, f.to);
    Applied { base, lo, hi }
}

#[cfg(test)]
mod tests {
    use super::super::table::testing::*;
    use super::*;

    fn code(text: &str) -> ErrorCode {
        parse_expr(text).unwrap_err().code()
    }

    fn rows(t: &Table, expr: &str) -> Vec<u32> {
        let f = Filter { clauses: parse_expr(expr).unwrap(), ..Default::default() };
        apply(t, &f, &t.marks(), &AtomicBool::new(false)).shown().to_vec()
    }

    #[test]
    fn terms_are_read_as_typed_and_written_back_the_same() {
        let c = parse_expr(r#"host=WS01|SRV01 -path:"Program Files" macb:mb size>10k hunt_score>=50 temp "C:\Windows\x y" deleted=yes notes!=none"#).unwrap();
        assert_eq!(c.len(), 9);
        assert_eq!(c[0], Clause { col: Col::Host, op: Op::Is, values: vec!["WS01".into(), "SRV01".into()], not: false });
        assert_eq!(c[1], Clause { col: Col::FileName, op: Op::Has, values: vec!["Program Files".into()], not: true });
        assert_eq!(c[2], Clause::new(Col::Type, Op::Has, "mb"));
        assert_eq!(c[3], Clause::new(Col::Size, Op::Gt, "10k"));
        assert_eq!(c[4], Clause::new(Col::Score, Op::Ge, "50"));
        assert_eq!(c[5], Clause::new(Col::FileName, Op::Has, "temp"), "a word alone is looked for in the path");
        assert_eq!(c[6], Clause::new(Col::FileName, Op::Has, "C:\\Windows\\x y"), "a drive letter is not a column");
        assert_eq!(c[8], Clause { col: Col::Notes, op: Op::Is, values: vec!["none".into()], not: true });
        // what a clause says of itself parses back to it
        for clause in &c {
            assert_eq!(parse_expr(&clause.text()).unwrap(), [clause.clone()], "{}", clause.text());
        }
        assert_eq!(parse_expr("  ").unwrap(), []);
        assert_eq!(parse_expr("C:\\Windows").unwrap()[0].values, ["C:\\Windows"]);
        assert_eq!(parse_expr("size:100").unwrap()[0].op, Op::Is, "a number is not contained: it is");
    }

    #[test]
    fn a_column_that_is_not_one_is_err_filter_unknown_column() {
        assert_eq!(code("hots=WS01"), ErrorCode::FilterUnknownColumn);
        assert_eq!(code("command:whoami"), ErrorCode::FilterUnknownColumn);
        let e = parse_expr("hots=WS01").unwrap_err().to_string();
        assert!(e.contains("ERR_FILTER_UNKNOWN_COLUMN_12001") && e.contains("file_name"), "{e}");
        // in quotes it is a text to look for
        assert_eq!(parse_expr("\"hots=WS01\"").unwrap()[0].values, ["hots=WS01"]);
    }

    #[test]
    fn a_quote_never_closed_is_err_filter_unterminated_quote() {
        assert_eq!(code("path:\"Program Files"), ErrorCode::FilterUnterminatedQuote);
    }

    #[test]
    fn a_comparison_with_no_number_is_err_filter_bad_number() {
        assert_eq!(code("size>big"), ErrorCode::FilterBadNumber);
        assert_eq!(code("size=12kb"), ErrorCode::FilterBadNumber);
        assert_eq!(code("hunt_score>=101"), ErrorCode::FilterBadNumber);
        assert_eq!(code("score<x"), ErrorCode::FilterBadNumber);
    }

    #[test]
    fn a_column_with_nothing_after_it_is_err_filter_empty_value() {
        assert_eq!(code("host="), ErrorCode::FilterEmptyValue);
        assert_eq!(code("path:"), ErrorCode::FilterEmptyValue);
        assert_eq!(code("host=WS01|"), ErrorCode::FilterEmptyValue);
        assert_eq!(code("\"\""), ErrorCode::FilterEmptyValue);
    }

    #[test]
    fn a_comparison_on_a_text_column_is_err_filter_bad_operator() {
        assert_eq!(code("host>WS01"), ErrorCode::FilterBadOperator);
        assert_eq!(code("path<=x"), ErrorCode::FilterBadOperator);
    }

    #[test]
    fn a_time_that_is_not_one_is_err_filter_bad_time() {
        for bad in ["yesterday", "03/11/2026", "2026-13-01", "2026-11-03 25:00", ""] {
            assert_eq!(parse_time(bad, false).unwrap_err().code(), ErrorCode::FilterBadTime, "{bad}");
        }
        let day = parse_time("2026-11-03", false).unwrap();
        assert_eq!(parse_time("2026-11-03", true).unwrap(), day + 86_399, "a day given as the end of a range is its last second");
        assert_eq!(parse_time("2026-11-03 14:05", false).unwrap(), day + 14 * 3600 + 300);
        assert_eq!(parse_time("2026-11-03 14:05", true).unwrap(), day + 14 * 3600 + 359);
        assert_eq!(parse_time("2026-11-03T14:05:07Z", true).unwrap(), day + 14 * 3600 + 307);
        assert_eq!(parse_time("2026-11-03 14:05:07.250", false).unwrap(), day + 14 * 3600 + 307);
    }

    #[test]
    fn a_range_that_starts_after_it_ends_is_err_filter_time_order() {
        let e = Filter::from_args(Some("2026-11-04"), Some("2026-11-03"), &[], Vec::new()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::FilterTimeOrder);
        assert!(Filter::from_args(Some("2026-11-03"), Some("2026-11-03"), &[], Vec::new()).is_ok(), "one day is a range");
    }

    #[test]
    fn a_letter_that_is_not_of_macb_is_err_filter_bad_macb() {
        assert_eq!(code("macb:x"), ErrorCode::FilterBadMacb);
        assert_eq!(code("type:m.c."), ErrorCode::FilterBadMacb);
        assert!(parse_expr("type=m.c.").is_ok(), "the column as written is asked for with =");
        assert!(parse_expr("macb:MB").is_ok());
    }

    #[test]
    fn a_word_that_is_no_state_of_the_hunt_is_err_filter_bad_hunt() {
        assert_eq!(code("hunt=suspicious"), ErrorCode::FilterBadHunt);
        for ok in ["significant", "candidate", "flagged", "none", "habitual", "baseline", "not_evaluated", "Significant"] {
            assert!(parse_expr(&format!("hunt={ok}")).is_ok(), "{ok}");
        }
    }

    #[test]
    fn a_word_that_is_no_verdict_is_err_filter_bad_verdict() {
        assert_eq!(code("verdict=guilty"), ErrorCode::FilterBadVerdict);
        for ok in ["confirmed", "suspicious", "benign", "marked", "unmarked", "none"] {
            assert!(parse_expr(&format!("verdict={ok}")).is_ok(), "{ok}");
        }
    }

    #[test]
    fn a_word_that_is_no_way_of_being_deleted_is_err_filter_bad_deleted() {
        assert_eq!(code("deleted=maybe"), ErrorCode::FilterBadDeleted);
        for ok in ["yes", "no", "unallocated", "dtime", "usn"] {
            assert!(parse_expr(&format!("deleted={ok}")).is_ok(), "{ok}");
        }
    }

    #[test]
    fn a_filter_too_long_is_err_filter_too_long() {
        assert_eq!(code(&"a ".repeat(MOST_TERMS + 1)), ErrorCode::FilterTooLong);
        assert_eq!(code(&"x".repeat(MOST_CHARS + 1)), ErrorCode::FilterTooLong);
        assert!(parse_expr(&"ab ".repeat(MOST_TERMS)).is_ok());
        let many = vec!["ab ".repeat(40); 2];
        assert_eq!(Filter::from_args(None, None, &many, Vec::new()).unwrap_err().code(), ErrorCode::FilterTooLong, "over several --ui-filter too");
    }

    #[test]
    fn the_time_as_a_term_is_err_filter_time_column() {
        assert_eq!(code("time_created>2026-11-03"), ErrorCode::FilterTimeColumn);
        let e = parse_expr("time=2026").unwrap_err().to_string();
        assert!(e.contains("--ui-from"), "{e}");
    }

    #[test]
    fn rows_are_narrowed_by_every_kind_of_term() {
        let d = dir("filter");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        assert_eq!(rows(&t, "").len(), 100);
        assert_eq!(rows(&t, "host=WS01").len(), 50);
        assert_eq!(rows(&t, "host=ws01"), rows(&t, "host=WS01"), "letters in any case");
        assert_eq!(rows(&t, "host=WS01|SRV01").len(), 100);
        assert_eq!(rows(&t, "-host=WS01").len(), 50);
        assert_eq!(rows(&t, "host!=WS01"), rows(&t, "-host=WS01"));
        assert_eq!(rows(&t, "host:srv").len(), 50);
        assert_eq!(rows(&t, "host=WS").len(), 0, "= is the whole text");
        // m... .a.. ..c. ...b macb, in turn
        assert_eq!(rows(&t, "macb:m").len(), 40);
        assert_eq!(rows(&t, "macb:mb").len(), 60);
        assert_eq!(rows(&t, "type=macb").len(), 20);
        assert_eq!(rows(&t, "-macb:macb").len(), 0);
        assert_eq!(rows(&t, "deleted=yes").len(), 25);
        assert_eq!(rows(&t, "deleted=no").len(), 75);
        assert_eq!(rows(&t, "deleted=unallocated").len(), 25);
        assert_eq!(rows(&t, "deleted=usn").len(), 0);
        assert_eq!(rows(&t, "hunt=flagged").len(), 20);
        assert_eq!(rows(&t, "hunt=significant").len(), 10);
        assert_eq!(rows(&t, "hunt=none").len(), 80);
        assert_eq!(rows(&t, "hunt_score>=50").len(), 10);
        assert_eq!(rows(&t, "score<50").len(), 10, "a row with no score is in no comparison");
        assert_eq!(rows(&t, "score=none").len(), 80);
        assert_eq!(rows(&t, "score=41|87").len(), 20);
        assert_eq!(rows(&t, "why:\"whole second\"").len(), 10);
        assert_eq!(rows(&t, "size>=190").len(), 10);
        assert_eq!(rows(&t, "size=100"), [0]);
        assert_eq!(rows(&t, "size<1k").len(), 100);
        assert_eq!(rows(&t, ".EXE").len(), 34, "the path, letters in any case");
        assert_eq!(rows(&t, "file0042"), [42]);
        assert_eq!(rows(&t, "path=C:\\Users\\alice\\AppData\\Local\\Temp\\file0042.exe"), [42]);
        assert_eq!(rows(&t, "meta=1042-128-1"), [42]);
        assert_eq!(rows(&t, "meta:104").len(), 10, "1040 to 1049");
        assert_eq!(rows(&t, "action=none").len(), 100);
        assert_eq!(rows(&t, "source=mft evidence:E01 volume=c uid=0 mode:rw").len(), 100);
        assert_eq!(rows(&t, "host=WS01 macb:m .exe -deleted=yes hunt=none").len(), rows(&t, "host=WS01").iter().filter(|r| rows(&t, "macb:m").contains(r) && rows(&t, ".exe").contains(r) && rows(&t, "deleted=no").contains(r) && rows(&t, "hunt=none").contains(r)).count());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rows_are_narrowed_by_what_the_analyst_wrote() {
        let d = dir("marksfilter");
        let t = read(&[write(&d, "t.csv", &body(20, "\n"))]);
        t.set_mark(3, Mark { verdict: "confirmed".into(), notes: "Dropper of the first stage".into() });
        t.set_mark(9, Mark { verdict: "benign".into(), notes: String::new() });
        t.set_mark(12, Mark { verdict: String::new(), notes: "ask the owner".into() });
        assert_eq!(rows(&t, "verdict=marked"), [3, 9]);
        assert_eq!(rows(&t, "verdict=confirmed"), [3]);
        assert_eq!(rows(&t, "verdict=confirmed|benign"), [3, 9]);
        assert_eq!(rows(&t, "verdict=none").len(), 18);
        assert_eq!(rows(&t, "-verdict=marked").len(), 18);
        assert_eq!(rows(&t, "notes:dropper"), [3]);
        assert_eq!(rows(&t, "notes!=none"), [3, 12]);
        assert_eq!(rows(&t, "notes=none").len(), 18);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_time_range_takes_both_its_ends_and_the_base_keeps_the_rest() {
        let d = dir("range");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        let f = Filter::from_args(Some("2026-11-03 00:10"), Some("2026-11-03 00:19"), &["host=WS01".to_string()], Vec::new()).unwrap();
        let a = apply(&t, &f, &t.marks(), &AtomicBool::new(false));
        assert_eq!(a.base.len(), 50, "the base ignores the time range");
        assert_eq!(a.shown(), [10, 12, 14, 16, 18]);
        let only_from = Filter::from_args(Some("2026-11-03 01:00"), None, &[], Vec::new()).unwrap();
        assert_eq!(apply(&t, &only_from, &t.marks(), &AtomicBool::new(false)).shown().len(), 40);
        let only_to = Filter::from_args(None, Some("2026-11-03 00:00:00"), &[], Vec::new()).unwrap();
        assert_eq!(apply(&t, &only_to, &t.marks(), &AtomicBool::new(false)).shown(), [0]);
        let none = Filter::from_args(Some("2030-01-01"), None, &[], Vec::new()).unwrap();
        assert!(apply(&t, &none, &t.marks(), &AtomicBool::new(false)).shown().is_empty());
        assert_eq!(f.args(), ["--ui-from", "2026-11-03 00:10:00", "--ui-to", "2026-11-03 00:19:59", "--ui-filter", "host=WS01"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_rows_agentc00pr_named_are_the_only_ones_left() {
        let d = dir("eventsfilter");
        let t = read(&[write(&d, "t.csv", &body(30, "\n"))]);
        let events = vec![Named::parse("2026-11-03 00:07:00,,,SRV01").unwrap().unwrap(), Named::parse(",,,,,C:\\Users\\alice\\AppData\\Local\\Temp\\file0012.exe").unwrap().unwrap()];
        let f = Filter { events, ..Default::default() };
        assert_eq!(apply(&t, &f, &t.marks(), &AtomicBool::new(false)).shown(), [7, 12]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_fast_filters_of_the_window_are_terms_of_the_command_line() {
        let d = dir("quick");
        let t = read(&[write(&d, "t.csv", &body(100, "\n"))]);
        let q = Quick { hosts: ["SRV01".to_string()].into(), macb: 1 | 8, actions: ["".to_string()].into(), sources: ["mft".to_string()].into(), deleted: Some(false), hunt: "flagged".into(), verdict: "none".into() };
        let f = Filter { clauses: q.clauses(), ..Default::default() };
        assert_eq!(f.expr(), "host=SRV01 macb:mb action=none source=mft deleted=no hunt=flagged verdict=none");
        let typed = Filter { clauses: parse_expr(&f.expr()).unwrap(), ..Default::default() };
        assert_eq!(typed, f, "typed on the command line, it is the same filter");
        let got = apply(&t, &f, &t.marks(), &AtomicBool::new(false));
        assert!(!got.shown().is_empty());
        assert!(got.shown().iter().all(|&r| t.cell(r, Col::Host) == "SRV01" && t.rows[r as usize].macb & 9 != 0 && t.is_flagged(&t.rows[r as usize]) && t.cell(r, Col::Deleted).is_empty()));
        assert!(Quick::default().clauses().is_empty() && Quick::default().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_text_is_found_whatever_the_case_of_its_letters() {
        assert!(contains_ci(b"C:\\Windows\\System32\\CMD.EXE", b"cmd.exe"));
        assert!(contains_ci(b"cmd.exe", b"cmd.exe"));
        assert!(contains_ci(b"xxcmd", b"cmd"));
        assert!(!contains_ci(b"cm", b"cmd"));
        assert!(!contains_ci(b"c-m-d", b"cmd"));
        assert!(contains_ci(b"anything", b""));
        assert!(contains_ci("C:\\Año\\ñandú.txt".as_bytes(), "ñandú".as_bytes()));
        assert!(contains_ci(b"aab", b"ab"), "a first letter that repeats");
    }

    #[test]
    fn a_narrowing_stopped_from_outside_ends() {
        let d = dir("stop");
        let t = read(&[write(&d, "t.csv", &body(5000, "\n"))]);
        let f = Filter { clauses: parse_expr("host=WS01").unwrap(), ..Default::default() };
        assert!(apply(&t, &f, &t.marks(), &AtomicBool::new(true)).base.is_empty(), "nothing is to be used of it");
        let _ = std::fs::remove_dir_all(&d);
    }
}
