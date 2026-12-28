//! What a file says of its crate in its first attributes: whether it is a library must be known before it is read.
use std::io::Read;

/// The value of an attribute, and where it stands.
pub(super) struct Told {
    pub value: String,
    pub line: usize,
    pub column: usize,
}

/// `#![crate_type]` and `#![crate_name]`; of several the last.
#[derive(Default)]
pub(super) struct Head {
    pub crate_type: Option<Told>,
    pub name: Option<Told>,
    /// Is it of several types, and one of them for macros?
    pub mixed: bool,
}

impl Head {
    /// Of a file that cannot be read, nothing: that is told later.
    pub fn of_file(path: &str) -> Head {
        let (mut text, mut head) = (vec![], Head::default());
        let Ok(mut file) = std::fs::File::open(path) else {
            return head;
        };
        // Mostly the first piece is enough.
        while (&mut file).take(1 << 14).read_to_end(&mut text).unwrap_or(0) != 0 {
            head = Head::default();
            if head.read(&text).is_some() {
                break;
            }
        }
        head
    }
    /// `None` if there may be more of these attributes behind the end of `text`.
    fn read(&mut self, text: &[u8]) -> Option<()> {
        let mut cursor = Cursor { text, at: 0 };
        if text.starts_with(b"\xef\xbb\xbf") {
            cursor.at = 3;
        }
        cursor.skip_script_line()?;
        while cursor.enter_attribute()? {
            self.note(&cursor);
            cursor.skip_group()?;
        }
        Some(())
    }
    /// `cursor` is at the `[` of an attribute.
    fn note(&mut self, cursor: &Cursor) {
        if let Some(told) = cursor.value_of(b"crate_type") {
            let for_macros = |t: &Told| t.value == "proc-macro";
            self.mixed |= self.crate_type.as_ref().is_some_and(|o| for_macros(o) != for_macros(&told));
            self.crate_type = Some(told);
        }
        if let Some(told) = cursor.value_of(b"crate_name") {
            self.name = Some(told);
        }
    }
}

/// A place in a text that is not cut into tokens yet. What gives `None` has come to the end of the text.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    text: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn rest(&self) -> &[u8] {
        self.text.get(self.at..).unwrap_or_default()
    }
    /// Goes behind blanks and comments, and gives what is there.
    fn next(&mut self) -> Option<u8> {
        loop {
            let c = *self.rest().first()?;
            if c.is_ascii_whitespace() {
                self.at += 1;
            } else if self.rest().starts_with(b"//") {
                self.skip_line();
            } else if self.rest().starts_with(b"/*") {
                self.skip_comment();
            } else {
                return Some(c);
            }
        }
    }
    fn skip_line(&mut self) {
        self.at += self.rest().iter().position(|c| *c == b'\n').unwrap_or(self.rest().len());
    }
    /// There may be comments in a comment.
    fn skip_comment(&mut self) {
        let mut depth = 0;
        loop {
            match self.rest().get(..2) {
                None => self.at = self.text.len(),
                Some(b"/*") => {
                    depth += 1;
                    self.at += 2;
                }
                Some(b"*/") => {
                    depth -= 1;
                    self.at += 2;
                }
                _ => self.at += 1,
            }
            if depth == 0 || self.at == self.text.len() {
                return;
            }
        }
    }
    /// `#!/usr/bin/..`, which is no attribute.
    fn skip_script_line(&mut self) -> Option<()> {
        if self.rest().starts_with(b"#!") {
            let mut behind = Cursor { at: self.at + 2, ..*self };
            if behind.next()? != b'[' {
                self.skip_line();
            }
        }
        Some(())
    }
    /// Goes to the `[` of a `#![..]`; `false` if something else is next.
    fn enter_attribute(&mut self) -> Option<bool> {
        for expected in *b"#!" {
            if self.next()? != expected {
                return Some(false);
            }
            self.at += 1;
        }
        Some(self.next()? == b'[')
    }
    /// Goes behind the bracket that belongs to the one here.
    fn skip_group(&mut self) -> Option<()> {
        let mut depth = 0;
        loop {
            match self.next()? {
                b'[' | b'(' | b'{' => depth += 1,
                b']' | b')' | b'}' => depth -= 1,
                b'"' => self.skip_string(),
                _ => {}
            }
            self.at += 1;
            if depth == 0 {
                return Some(());
            }
        }
    }
    /// To the quote at its end.
    fn skip_string(&mut self) {
        self.at += 1;
        while let Some(c) = self.rest().first().filter(|c| **c != b'"') {
            self.at += 1 + usize::from(*c == b'\\');
        }
    }
    /// Of `[name = ".."]`, at whose `[` this is.
    fn value_of(mut self, name: &[u8]) -> Option<Told> {
        self.at += 1;
        self.next()?;
        let before = &self.text[..self.at];
        if !self.rest().starts_with(name) {
            return None;
        }
        self.at += name.len();
        for expected in *b"=\"" {
            if self.next()? != expected {
                return None;
            }
            self.at += 1;
        }
        let value = &self.rest()[..self.rest().iter().position(|c| *c == b'"')?];
        let line_start = before.iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
        Some(Told {
            value: String::from_utf8_lossy(value).into_owned(),
            line: before.iter().filter(|c| **c == b'\n').count() + 1,
            column: before.len() - line_start + 1,
        })
    }
}
