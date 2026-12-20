//! A CSV read record by record, from a file of any size, with what is read kept only as long
//! as the record it is part of. A record is a line; a line break inside quotes is part of its
//! field. The bytes of a record come back as the file has them, so a file can be copied
//! through this reader without a byte of it changing.

use std::borrow::Cow;
use std::io::Read;

pub struct Records<R> {
    src: R,
    buf: Vec<u8>,
    /// Where the next record starts in `buf`, and how much of `buf` is filled.
    at: usize,
    filled: usize,
    eof: bool,
    /// Bytes handed out so far: the records and the line breaks after them.
    consumed: u64,
}

impl<R: Read> Records<R> {
    pub fn new(src: R) -> Self {
        Self::with_room(src, 1 << 20)
    }

    pub fn with_room(src: R, room: usize) -> Self {
        Records { src, buf: vec![0; room.max(1)], at: 0, filled: 0, eof: false, consumed: 0 }
    }

    /// How many bytes of the file the records given so far took.
    pub fn consumed(&self) -> u64 {
        self.consumed
    }

    /// Reads more of the file; false at its end.
    fn more(&mut self) -> std::io::Result<bool> {
        if self.eof {
            return Ok(false);
        }
        if self.at > 0 {
            self.buf.copy_within(self.at..self.filled, 0);
            self.filled -= self.at;
            self.at = 0;
        }
        if self.filled == self.buf.len() {
            let room = self.buf.len() * 2;
            self.buf.resize(room, 0);
        }
        loop {
            match self.src.read(&mut self.buf[self.filled..]) {
                Ok(0) => {
                    self.eof = true;
                    return Ok(false);
                }
                Ok(n) => {
                    self.filled += n;
                    return Ok(true);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// The next record: its bytes, and the line breaks that follow it, both as the file has
    /// them. A blank line is a record with no bytes. `None` at the end of the file.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> std::io::Result<Option<(&[u8], &[u8])>> {
        // where the record ends, from `at`
        let mut seen = 0;
        let mut quoted = false;
        let end = loop {
            let hay = &self.buf[self.at + seen..self.filled];
            match memchr::memchr3(b'"', b'\n', b'\r', hay) {
                Some(i) => {
                    seen += i;
                    if hay[i] == b'"' {
                        quoted = !quoted;
                        seen += 1;
                    } else if quoted {
                        seen += 1;
                    } else {
                        break seen;
                    }
                }
                None => {
                    seen = self.filled - self.at;
                    if !self.more()? {
                        if seen == 0 {
                            return Ok(None);
                        }
                        break seen;
                    }
                }
            }
        };
        // the line breaks after it: every \n and \r that follows
        let mut next = end;
        loop {
            while self.at + next < self.filled && matches!(self.buf[self.at + next], b'\n' | b'\r') {
                next += 1;
            }
            if self.at + next < self.filled || !self.more()? {
                break;
            }
        }
        let start = self.at;
        self.at += next;
        self.consumed += next as u64;
        Ok(Some((&self.buf[start..start + end], &self.buf[start + end..start + next])))
    }
}

/// Where the fields of a record lie in it, each with its quotes.
pub fn split(rec: &[u8], out: &mut Vec<(usize, usize)>) {
    out.clear();
    let (mut start, mut quoted, mut i) = (0, false, 0);
    while let Some(k) = memchr::memchr2(b'"', b',', &rec[i..]) {
        let at = i + k;
        if rec[at] == b'"' {
            quoted = !quoted;
        } else if !quoted {
            out.push((start, at));
            start = at + 1;
        }
        i = at + 1;
    }
    out.push((start, rec.len()));
}

/// The text of a field: without its quotes, a doubled quote as one. A field that needs no
/// change is not copied.
pub fn text(raw: &[u8]) -> Cow<'_, str> {
    if memchr::memchr(b'"', raw).is_none() {
        return String::from_utf8_lossy(raw);
    }
    let n = raw.len();
    if n >= 2 && raw[0] == b'"' && raw[n - 1] == b'"' && memchr::memchr(b'"', &raw[1..n - 1]).is_none() {
        return String::from_utf8_lossy(&raw[1..n - 1]);
    }
    let mut out = Vec::with_capacity(n);
    let (mut quoted, mut i) = (false, 0);
    while i < n {
        let c = raw[i];
        if c == b'"' {
            if quoted && raw.get(i + 1) == Some(&b'"') {
                out.push(b'"');
                i += 1;
            } else {
                quoted = !quoted;
            }
        } else {
            out.push(c);
        }
        i += 1;
    }
    Cow::Owned(String::from_utf8_lossy(&out).into_owned())
}

/// A text as a CSV field: in quotes when it has a comma, a quote or a line break.
pub fn field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &[u8], room: usize) -> Vec<(Vec<u8>, Vec<u8>)> {
        let mut r = Records::with_room(text, room);
        let mut out = Vec::new();
        while let Some((rec, br)) = r.next().unwrap() {
            out.push((rec.to_vec(), br.to_vec()));
        }
        assert_eq!(r.consumed(), text.len() as u64, "every byte is accounted for");
        out
    }

    #[test]
    fn records_come_back_byte_for_byte_whatever_the_room() {
        let text = b"a,b\r\n\"x\ny\",2\n\n\nlast";
        for room in [1, 2, 3, 7, 64, 1 << 20] {
            let recs = all(text, room);
            let joined: Vec<u8> = recs.iter().flat_map(|(r, b)| [r.clone(), b.clone()].concat()).collect();
            assert_eq!(joined, text, "room {room}");
            assert_eq!(recs.len(), 3, "room {room}: a line break inside quotes does not end a record");
            assert_eq!(recs[1].0, b"\"x\ny\",2");
            assert_eq!(recs[1].1, b"\n\n\n", "blank lines are the breaks of the record before them");
            assert_eq!(recs[2], (b"last".to_vec(), Vec::new()), "the last record needs no line break");
        }
        assert!(all(b"", 8).is_empty());
    }

    #[test]
    fn fields_are_split_at_commas_outside_quotes_and_read_without_them() {
        let rec = br#"1,"a,b","say ""hi""",,end"#;
        let mut f = Vec::new();
        split(rec, &mut f);
        let got: Vec<String> = f.iter().map(|&(a, b)| text(&rec[a..b]).into_owned()).collect();
        assert_eq!(got, ["1", "a,b", "say \"hi\"", "", "end"]);
        split(b"", &mut f);
        assert_eq!(f, [(0, 0)], "an empty record is one empty field");
    }

    #[test]
    fn a_field_written_is_read_back_the_same() {
        for s in ["plain", "a,b", "say \"hi\"", "two\nlines", ""] {
            let w = field(s);
            let mut f = Vec::new();
            split(w.as_bytes(), &mut f);
            assert_eq!(f.len(), 1, "{s:?} stays one field");
            assert_eq!(text(w.as_bytes()), s);
        }
    }
}
