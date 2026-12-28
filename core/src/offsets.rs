//! Where tokens are in the text: byte offset, line and column. The lexer does not keep that, so the stretch of text
//! around a token is lexed once more when somebody asks.
use crate::{glob::*, lex::*, load::PAD};
use std::sync::atomic::Ordering::*;

// The word where `G::around` was last.
thread_local! { static NEAR: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

impl G {
    /// Where character `n` of the value of the string literal `q` is in the source.
    #[cold]
    pub fn within_string(&self, q: u32, n: usize) -> Option<(&'static crate::load::File, usize)> {
        let cut = self.cut(q)?;
        let start = self.offset(q);
        let text = std::str::from_utf8(&self.src[start..cut.e]).ok()?;
        let quote = text.find('"')?;
        let raw = text.starts_with('r');
        if !raw && quote != 0 || raw && text[1..quote].contains(|c| c != '#') {
            return None;
        }
        let mut chars = text[quote + 1..].char_indices().peekable();
        let mut left = n;
        while let Some((at, c)) = chars.next() {
            if !raw && c == '\\' && chars.peek().is_some_and(|x| x.1 == '\n' || x.1 == '\r') {
                while chars.next_if(|x| x.1.is_ascii_whitespace()).is_some() {}
                continue;
            }
            if left == 0 {
                return Some((cut.file, start + quote + 1 + at));
            }
            left -= 1;
            if raw || c != '\\' {
                continue;
            }
            match chars.next()?.1 {
                'x' => {
                    chars.nth(1)?;
                }
                'u' => while chars.next()?.1 != '}' {},
                _ => {}
            }
        }
        None
    }
    /// Byte offset of the token at `q` in the source.
    pub fn offset(&self, q: u32) -> usize {
        // The stretch of source that was looked at last: its word; whose, its first token, and where those in it are.
        thread_local! {
            static LAST: std::cell::RefCell<(usize, u32, Vec<u32>)> = const { std::cell::RefCell::new((0, 0, vec![])) };
        }
        let Some(c) = self.cut(q) else { return 0 };
        match self.put(q) {
            0 => {}
            p => return p,
        }
        if let Some(v) = c.offs.get() {
            return v.get((q - c.base) as usize).map_or(c.e, |p| *p as usize);
        }
        let (n, s, m, e) = NEAR.with(|near| self.around(c, q - c.base, near));
        LAST.with_borrow_mut(|(of, first, l)| {
            if *of != self.id || q < *first || q - *first >= l.len() as u32 {
                (*of, *first) = (self.id, c.base + n);
                l.clear();
                self.positions(c, s, e, l);
                // A documentation comment in the arguments of a macro is an attribute there, which only shows from
                // their start.
                if l.len() as u32 != m - n {
                    l.clear();
                    return c
                        .offs
                        .get_or_init(|| {
                            let mut l = vec![];
                            self.positions(c, c.s, c.e, &mut l);
                            l
                        })
                        .get((q - c.base) as usize)
                        .map_or(c.e, |p| *p as usize);
                }
            }
            l.get((q - *first) as usize).map_or(c.e, |p| *p as usize)
        })
    }
    /// The value of the call at `call` depends on where it is.
    pub fn note_lined(&self, call: u32) {
        if self.win.no != 0 {
            self.lined.lock().unwrap().push(self.srcpos(call));
        }
    }
    /// Is `offset` right for all tokens? For those of the library in the image only with `DERUST_PLACES`: they are the
    /// same for every program, and there are thousands of times as many.
    #[cfg(debug_assertions)]
    pub fn check_places(&self) {
        let all = std::env::var_os("DERUST_PLACES").is_some();
        for c in self.files.all() {
            if c.base < self.base.tok && !all {
                continue;
            }
            let mut l = vec![];
            self.positions(c, c.s, c.e, &mut l);
            // `line` begins at the start of the line each time, which takes a minute if there is 1 MB of numbers on ten
            // of them. So it is asked now and then, and in between each goes on from the one before.
            let mut right: Vec<(usize, usize)> = vec![];
            for (i, p) in l.iter().map(|p| *p as usize).enumerate() {
                let next = match right.last() {
                    Some((line, col)) if i % 1000 != 0 && p + 1 < c.file.e => {
                        let text = &self.src[l[i - 1] as usize..p];
                        let chars = |t: &[u8]| t.iter().filter(|b| **b as i8 >= -64).count();
                        match text.iter().rposition(|b| *b == b'\n') {
                            Some(at) => {
                                (line + text.iter().filter(|b| **b == b'\n').count(), 1 + chars(&text[at + 1..]))
                            }
                            None => (*line, col + chars(text)),
                        }
                    }
                    _ => self.line(c.file, p),
                };
                right.push(next);
            }
            for i in (0..c.n).step_by(7).chain(0..c.n) {
                let place = self.place(c.base + i);
                assert_eq!(place, right[i as usize], "line of token {i} of {}", c.file.path);
            }
            for i in 0..c.n {
                assert_eq!(
                    self.offset(c.base + i),
                    l[i as usize] as usize,
                    "place of token {i} of {}: {:?}",
                    c.file.path,
                    self.around(c, i, &Default::default())
                );
            }
        }
    }
    /// A small stretch of `c` with its token number `k`: how many are before it and its end, and its bounds, see
    /// `lex1`. `near`: the word that was the right one last time.
    fn around(&self, c: &crate::load::Cut, k: u32, near: &std::cell::Cell<usize>) -> (u32, usize, u32, usize) {
        let (lo, hi) = (c.s >> 6, (c.e.max(c.s + 1) - 1) >> 6);
        if c.n >> 26 != 0 {
            return (0, c.s, c.n, c.e);
        }
        // The block of word `i`, whose place within it is that of the block at `c.s`.
        let at = |i: usize| {
            let m = self.syms.blocks[i].load(Relaxed);
            let b = (i << 6) + (c.s & 63);
            (m, m << 6 >> 6, b + (m >> 26) as usize)
        };
        // Can a token not start there? What comes may belong to the name before it: `r"`, or a letter that is not
        // ASCII.
        let bad = |p: usize| crate::lex::word(self.src[p - 1]) && matches!(self.src[p], b'"' | b'\'' | b'#' | 128..);
        // Those count too, but are no place to begin: only the text tells, so it is asked at the end and not at each
        // step.
        let n = |i: usize| self.syms.blocks[i].load(Relaxed) << 6 >> 6;
        let is = |i: &usize| self.syms.blocks[*i].load(Relaxed) != 0;
        let (mut a, mut b) = (lo, hi + 1);
        // From one place to the next it is mostly not far, in either direction.
        let (m, mut step, mut up) = (near.get(), 0, false);
        if m > lo && m < b && is(&m) {
            (step, up) = (1, n(m) <= k);
            if up {
                a = m;
            } else {
                b = m;
            }
        }
        while b - a > 1 {
            let m = if step == 0 {
                (a + b) / 2
            } else if up {
                (a + step).min(b - 1)
            } else {
                b.saturating_sub(step).max(a + 1)
            };
            step *= 2;
            let found = (a + 1..=m).rev().find(is);
            let Some(i) = found.filter(|i| n(*i) > k) else {
                a = m;
                if !up {
                    step = 0;
                }
                continue;
            };
            b = i;
            if up {
                step = 0;
            }
        }
        near.set(a);
        let end = (b..=hi)
            .filter(is)
            .map(at)
            .find(|x| !bad(x.2))
            .map_or((c.n, c.e), |x| (x.1, x.2));
        (lo + 1..=a)
            .rev()
            .filter(is)
            .map(at)
            .find(|x| !bad(x.2))
            .map_or((0, c.s, end.0, end.1), |x| (x.1, x.2, end.0, end.1))
    }
    /// Where all tokens of `c` begin, which need not be known to anybody else yet.
    pub fn offsets_in(&self, c: &'static crate::load::Cut) -> &'static [u32] {
        c.offs.get_or_init(|| {
            let mut pos = vec![];
            self.positions(c, c.s, c.e, &mut pos);
            pos
        })
    }
    /// Finds those of all tokens of the file that `q` is in: for whoever asks for many.
    #[cold]
    pub fn offsets(&self, q: u32) {
        if let Some(c) = self.cut(q) {
            c.offs.get_or_init(|| {
                let mut pos = vec![];
                self.positions(c, c.s, c.e, &mut pos);
                pos
            });
        }
    }
    /// Byte offsets of the tokens that start in `s..e` of the file of `c`, where one starts at `s`. May start within
    /// brackets.
    fn positions(&self, c: &crate::load::Cut, mut s: usize, e: usize, pos: &mut Vec<u32>) {
        // As its own edition has it.
        let strict = Some(self.crate_at(c.base).edition.as_str() >= "2021");
        let buf = crate::lex::buffer(e - s + 130);
        while let Err(LexErr(at, m)) = lex(
            &self.src[..c.file.e + PAD],
            s,
            e,
            &buf,
            &self.syms,
            Some(pos),
            Some(&mut Loose { strict, ..Default::default() }),
        ) {
            if m != UNMATCHED {
                break;
            }
            pos.push(at as u32);
            s = at + 1;
        }
    }
    /// Line and column of the token at `q`.
    pub fn place(&self, q: u32) -> (usize, usize) {
        let q = self.newest(q);
        if let Some(x) = self.old_spot(q) {
            return x;
        }
        let Some(c) = self.cut(q) else { return (0, 1) };
        self.place_in(c, q)
    }
    /// The same for one that is in `c`.
    pub fn place_in(&self, c: &'static crate::load::Cut, q: u32) -> (usize, usize) {
        // A token, where it is, its line, where that begins, and its column. Of whom, and the last two asked for: the
        // next is mostly close behind one of them.
        type At = (u32, usize, (u32, usize), usize);
        thread_local! {
            static LAST: std::cell::Cell<(usize, [At; 2])> = const {
                std::cell::Cell::new((0, [(0, 0, (0, 0), 0); 2]))
            };
        }
        let (of, last) = LAST.get();
        let same = of == self.id;
        let p = match self.put(q) {
            0 => self.offset(q),
            p => p,
        };
        let near = last.iter().find(|x| same && x.0 >= c.base && p.wrapping_sub(x.1) < 64);
        let l = match near {
            Some(x) => match crate::lex::newlines(&self.src, x.1) & !(!0 << (p - x.1)) {
                0 => x.2,
                m => (x.2 .0 + m.count_ones(), x.1 + 64 - m.leading_zeros() as usize),
            },
            None => self.line_in(c, p),
        };
        let col = match near {
            Some(x) if x.2 == l => x.3 + self.chars(x.1, p),
            _ => 1 + self.chars(l.1, p),
        };
        let new = (q, p, l, col);
        // Those of another one must not stay: from now on they would count as ours.
        LAST.set((
            self.id,
            if !same {
                [new; 2]
            } else if p < last[0].1 {
                [last[0], new]
            } else {
                [new, last[0]]
            },
        ));
        (l.0 as usize, col)
    }
    /// Where the lexer has put the token at `q`, if it was told to keep that, or 0.
    #[inline]
    fn put(&self, q: u32) -> usize {
        self.syms.places.1.get(q as usize).map_or(0, |at| at.load(Relaxed) as usize)
    }
    /// How many characters are in this part of the text.
    fn chars(&self, a: usize, b: usize) -> usize {
        let t = &self.src[a..b];
        let (words, rest) = t.as_chunks::<8>();
        let high = words.iter().fold(0, |a, w| a | u64::from_ne_bytes(*w)) & 0x8080_8080_8080_8080 != 0
            || rest.iter().any(|c| *c > 127);
        if high {
            t.iter().filter(|c| **c as i8 >= -64).count()
        } else {
            t.len()
        }
    }
}
