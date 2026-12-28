//! Text that no file has: of the literals and names that macros make. It lies behind the text of all files.
use crate::{glob::*, lex::*, limits};
use std::sync::atomic::Ordering::*;

/// Room for the text of literals made by macros, behind the source text.
pub const TEXT: usize = 1 << 28;

impl G {
    /// A place for `n` bytes of text that no file has; behind it is room for whoever reads more than it wants.
    pub fn room_for_text(&self, n: usize) -> usize {
        let at = self.mac.text.0.fetch_add(n, Relaxed);
        if at + n + 128 > self.src.len().min(limits::end(limits::Shared::MadeText)) {
            limits::is_full("macros make too much text");
        }
        at
    }
    /// A symbol for the text of a new literal.
    pub fn new_text(&self, b: &[u8]) -> u32 {
        let o = self.room_for_text(b.len() + 1);
        self.put_text(o, b);
        self.syms
            .fresh(o as u32)
            .unwrap_or_else(|| limits::is_full("macros make too many literals"))
    }
    /// The symbol of a name, which may be a new one. From `nsym` on `Fx::scope` has no place for it, nor needs one: it
    /// always comes with a context.
    pub fn new_name(&self, s: &str) -> Option<u32> {
        let nfc = crate::unicode::nfc(s);
        let s = nfc.as_deref().unwrap_or(s);
        if s == "_"
            || !crate::unicode::first(s.as_bytes()).is_some_and(|c| crate::unicode::starts(c.0))
            || crate::unicode::more(s.as_bytes()) != s.len()
        {
            return None;
        }
        let o = self.room_for_text(s.len() + 1);
        self.put_text(o, s.as_bytes());
        let sym = self
            .syms
            .intern(key_of(format!("{s}\0\0\0\0\0\0\0\0").as_bytes(), 0, s.len()), o as u32);
        Some(sym)
    }
    /// The same for a string with this value.
    pub fn new_str(&self, b: &[u8]) -> u32 {
        let mut v = vec![b'"'];
        for c in b {
            if *c == b'\r' {
                v.extend(b"\\r");
                continue;
            }
            if matches!(c, b'"' | b'\\') {
                v.push(b'\\');
            }
            v.push(*c);
        }
        v.push(b'"');
        self.new_text(&v)
    }
    /// The same for a byte string.
    pub fn new_bytes(&self, b: &[u8]) -> u32 {
        // Files of megabytes come here: no branches. Each byte as it is written, and in the last place how long that
        // is.
        const WRITTEN: [[u8; 5]; 256] = {
            let (mut l, mut c, hex) = ([[0; 5]; 256], 0, b"0123456789abcdef");
            while c < 256 {
                let b = c as u8;
                l[c] = match b {
                    b'"' | b'\\' => [b'\\', b, 0, 0, 2],
                    b'\r' => [b'\\', b'r', 0, 0, 2],
                    128.. => [b'\\', b'x', hex[c >> 4], hex[c & 15], 4],
                    _ => [b, 0, 0, 0, 1],
                };
                c += 1;
            }
            l
        };
        let mut v = vec![0; b.len() * 4 + 3];
        v[..2].copy_from_slice(b"b\"");
        let mut n = 2;
        for &c in b {
            let w = &WRITTEN[c as usize];
            v[n..n + 4].copy_from_slice(&w[..4]);
            n += w[4] as usize;
        }
        v.truncate(n);
        v.push(b'"');
        self.new_text(&v)
    }
    /// Puts a text where macros put theirs, with nothing close behind it.
    pub fn new_room(&self, t: &str) -> usize {
        let o = self.room_for_text(t.len() + 64);
        self.put_text(o, t.as_bytes());
        o
    }
}
