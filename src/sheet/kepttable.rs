//! A table kept inside the one file of a timeline (`sheet::statefile`): its CSV text,
//! deflated, in base64, with the mark of the content of the timeline it was worked out
//! from, so that a table of another content is never used.
//!
//! The same in every tool but for [`MARK_FIELDS`] and [`MIN_FIELDS`]. It needs `flate2`,
//! `serde_json` and `sheet::records`.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::Path;

use super::records::{split, Records};

/// The fields of a row that say which content of the timeline a table is of, by their place
/// in the record: the time, the record number (`meta`) and the path. The verdict and the
/// note are not among them: a mark written into the CSV leaves the content as it was.
pub const MARK_FIELDS: [usize; 3] = [0, 11, 12];

/// A record with fewer fields than this is not a row (the table of the window leaves it out
/// too).
pub const MIN_FIELDS: usize = crate::timeline::CSV_COLUMNS;

/// How a table is packed in its record: its CSV text, deflated, in base64.
pub const PACKING: &str = "csv.deflate.base64";

/// Why a table kept is not used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unused {
    /// It was worked out from another content of the timeline than the one read now.
    Stale(String),
    /// It does not read back (cut, or packed in a way this version does not know).
    Unreadable(String),
}

impl Unused {
    pub fn text(&self) -> &str {
        match self {
            Unused::Stale(t) | Unused::Unreadable(t) => t,
        }
    }
}

/// Which content of a timeline a table was worked out from: how many rows it has, and a
/// number made of the [`MARK_FIELDS`] of each, in order, as the file has them. A run that
/// writes the timeline again changes it; a verdict or a note written into it does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Print {
    pub rows: u64,
    hash: u64,
}

impl Print {
    fn mix(&mut self, bytes: &[u8]) {
        const K: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            let w = u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]);
            self.hash = (self.hash ^ w).wrapping_mul(K);
            self.hash ^= self.hash >> 32;
        }
        let rest = chunks.remainder();
        let mut last = [0u8; 8];
        last[..rest.len()].copy_from_slice(rest);
        // (the length with the last bytes: `ab` + `c` is not `a` + `bc`)
        last[7] = bytes.len() as u8;
        self.hash = (self.hash ^ u64::from_le_bytes(last)).wrapping_mul(K);
        self.hash ^= self.hash >> 29;
    }

    /// One row: its fields of [`MARK_FIELDS`], each as the bytes of the file.
    pub fn row(&mut self, fields: [&[u8]; 3]) {
        self.rows += 1;
        for f in fields {
            self.mix(f);
        }
    }

    /// As a record carries it: `{"timeline": "WS01.csv", "rows": 1200, "mark": "9f3a..."}`.
    pub fn json(&self, timeline: &Path) -> Value {
        json!({"timeline": timeline.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), "rows": self.rows, "mark": format!("{:016x}", self.hash)})
    }

    /// Whether a record's `of` says this content.
    pub fn is(&self, of: Option<&Value>) -> bool {
        of.is_some_and(|of| of.get("rows").and_then(|r| r.as_u64()) == Some(self.rows) && of.get("mark").and_then(|m| m.as_str()) == Some(format!("{:016x}", self.hash).as_str()))
    }

    /// Of a timeline file: read once, from start to end, without keeping it.
    pub fn of_file(path: &Path) -> std::io::Result<Print> {
        Print::of_reader(std::fs::File::open(path)?)
    }

    /// Of the bytes of a timeline. The header is not a row; neither is a blank line, nor a
    /// record with fewer than [`MIN_FIELDS`] fields.
    pub fn of_reader(src: impl Read) -> std::io::Result<Print> {
        let mut recs = Records::new(src);
        let mut print = Print::default();
        let mut fields: Vec<(usize, usize)> = Vec::new();
        let mut header = true;
        while let Some((rec, _)) = recs.next()? {
            if rec.is_empty() {
                continue;
            }
            if std::mem::take(&mut header) {
                continue;
            }
            split(rec, &mut fields);
            if fields.len() >= MIN_FIELDS {
                let f = |i: usize| &rec[fields[i].0..fields[i].1];
                print.row([f(MARK_FIELDS[0]), f(MARK_FIELDS[1]), f(MARK_FIELDS[2])]);
            }
        }
        Ok(print)
    }
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = Vec::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(B64[(n >> 18) as usize & 63]);
        out.push(B64[(n >> 12) as usize & 63]);
        out.push(if c.len() > 1 { B64[(n >> 6) as usize & 63] } else { b'=' });
        out.push(if c.len() > 2 { B64[n as usize & 63] } else { b'=' });
    }
    // (only letters of the alphabet above)
    String::from_utf8(out).unwrap_or_default()
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// A table as a record of the one file: which content of the timeline it was worked out
/// from (`of`), how many lines it has under its header (`count`), and the table itself,
/// its CSV text deflated and written in base64 (`table`, packed as `packing` says).
pub fn record(of: &Print, timeline: &Path, csv: &str) -> std::io::Result<Value> {
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::new(6));
    z.write_all(csv.as_bytes())?;
    let packed = z.finish()?;
    Ok(json!({"format": 1, "of": of.json(timeline), "count": csv.lines().count().saturating_sub(1), "packing": PACKING, "table": base64(&packed)}))
}

/// The CSV text of a table kept in a record.
pub fn text(record: &Value) -> Result<String, Unused> {
    let bad = |why: &str| Unused::Unreadable(format!("the table kept {}: it is not used. Write the timeline again to have it back", why));
    match record.get("packing").and_then(|p| p.as_str()) {
        Some(PACKING) => {}
        Some(other) => return Err(bad(&format!("is packed as `{}`, which this version does not read (it reads `{}`)", other, PACKING))),
        None => return Err(bad("does not say how it is packed")),
    }
    let packed = record.get("table").and_then(|t| t.as_str()).and_then(unbase64).ok_or_else(|| bad("is not base64"))?;
    let mut text = String::new();
    flate2::read::DeflateDecoder::new(packed.as_slice()).read_to_string(&mut text).map_err(|e| bad(&format!("does not unpack ({})", e)))?;
    let lines = text.lines().count().saturating_sub(1) as u64;
    match record.get("count").and_then(|c| c.as_u64()) {
        Some(n) if n != lines => Err(bad(&format!("says {} lines and holds {}", n, lines))),
        _ => Ok(text),
    }
}

/// The text of a table kept, when it was worked out from this content of the timeline.
pub fn text_for(record: &Value, key: &str, print: &Print) -> Result<String, Unused> {
    if !print.is(record.get("of")) {
        let rows = record.get("of").and_then(|o| o.get("rows")).and_then(|r| r.as_u64()).map(|r| r.to_string()).unwrap_or_else(|| "?".to_string());
        return Err(Unused::Stale(format!("the `{}` table kept was worked out from another content of the timeline ({} rows then, {} now: it was written again since): it is not used", key, rows, print.rows)));
    }
    text(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A timeline of the tool's own tests, by the number of rows.
    fn csv(rows: usize) -> String {
        crate::sheet::table::testing::body(rows, "\n")
    }

    #[test]
    fn the_print_of_a_timeline_changes_with_its_rows_and_not_with_its_marks() {
        let body = csv(6);
        let a = Print::of_reader(body.as_bytes()).unwrap();
        assert_eq!(a.rows, 6);
        // a verdict and a note written into the last two cells of a row: the same content
        let lines: Vec<&str> = body.lines().collect();
        let marked: String = lines.iter().enumerate().map(|(i, l)| if i == 2 { format!("{}\"confirmed\",\"seen, twice\"\n", l.strip_suffix(",").unwrap()) } else { format!("{l}\n") }).collect();
        assert_ne!(marked, body);
        assert_eq!(Print::of_reader(marked.as_bytes()).unwrap(), a);
        // other line breaks, a blank line, a record that is no row: the same rows
        let crlf = body.replace('\n', "\r\n") + "\r\n\r\nnot,a,row\r\n";
        assert_eq!(Print::of_reader(crlf.as_bytes()).unwrap(), a);
        // a row more or less, another order, another path: another content
        assert_ne!(Print::of_reader(csv(5).as_bytes()).unwrap(), a);
        assert_ne!(Print::of_reader(csv(7).as_bytes()).unwrap(), a);
        let swapped: String = [lines[0], lines[2], lines[1], lines[3], lines[4], lines[5], lines[6]].iter().map(|l| format!("{l}\n")).collect();
        assert_ne!(Print::of_reader(swapped.as_bytes()).unwrap(), a);
        assert_ne!(Print::of_reader(body.replacen("file0003", "file0009", 1).as_bytes()).unwrap(), a);
        // fields that run into each other are not one field
        let (mut x, mut y) = (Print::default(), Print::default());
        x.row([b"ab", b"c", b""]);
        y.row([b"a", b"bc", b""]);
        assert_ne!(x, y);
        assert_eq!(Print::of_reader("".as_bytes()).unwrap().rows, 0);
        assert!(a.is(Some(&a.json(Path::new("/c/WS01.csv")))) && !a.is(None) && !a.is(Some(&json!({"rows": 6, "mark": "0"}))));
        assert_eq!(a.json(Path::new("/c/WS01.csv"))["timeline"], "WS01.csv");
    }

    #[test]
    fn a_table_goes_into_a_record_packed_and_comes_back_as_it_was() {
        let print = Print::of_reader(csv(4).as_bytes()).unwrap();
        let table: String = std::iter::once("rank,significant,p_value\n".to_string()).chain((0..5000).map(|i| format!("{},no,0.{:05}\n", i + 1, i * 7))).collect();
        let rec = record(&print, Path::new("WS01.csv"), &table).unwrap();
        assert_eq!(rec["count"], 5000);
        assert_eq!(rec["of"]["rows"], 4);
        assert!(rec["table"].as_str().unwrap().len() * 2 < table.len(), "packed {} of {}", rec["table"].as_str().unwrap().len(), table.len());
        assert_eq!(text(&rec).unwrap(), table);
        assert_eq!(text_for(&rec, "hunt", &print).unwrap(), table);
        // the timeline written again: the table is of another content, and is not used
        let now = Print::of_reader(csv(9).as_bytes()).unwrap();
        let e = text_for(&rec, "hunt", &now).unwrap_err();
        assert!(matches!(&e, Unused::Stale(t) if t.contains("4 rows then, 9 now")), "{e:?}");
        // a table that was cut, or packed otherwise, says so
        let mut cut = rec.clone();
        let whole = cut["table"].as_str().unwrap().to_string();
        cut["table"] = json!(&whole[..whole.len() / 2]);
        assert!(matches!(text(&cut), Err(Unused::Unreadable(_))));
        cut["table"] = json!("***");
        assert!(matches!(text(&cut), Err(Unused::Unreadable(_))));
        cut["packing"] = json!("zstd");
        assert!(text(&cut).unwrap_err().text().contains("zstd"));
        cut.as_object_mut().unwrap().remove("packing");
        assert!(text(&cut).unwrap_err().text().contains("does not say how"));
    }

    #[test]
    fn base64_goes_and_comes_back() {
        for n in 0..70usize {
            let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + n) as u8).collect();
            assert_eq!(unbase64(&base64(&bytes)).unwrap(), bytes);
        }
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(unbase64("Zm9v\nYmFy").unwrap(), b"foobar");
        assert_eq!(unbase64("Y2*h"), None);
    }
}
