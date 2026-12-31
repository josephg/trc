//! Where tokens are in the text: byte offset, line and column. The lexer does not keep that, so the stretch of text
//! around a token is lexed once more when somebody asks.
use crate::{
    glob::*,
    lex::*,
    load::{Cut, PAD},
};
use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::sync::atomic::Ordering::*;

/// A part of the source that the lexer can begin with, and its tokens, which count from the first one of the file.
#[derive(Clone, Copy, Debug)]
struct Region {
    first: u32,
    from: usize,
    /// The token behind the last one.
    behind: u32,
    to: usize,
}

/// The tokens of the region that was asked for last.
struct Known {
    /// `G::id`
    of: usize,
    first: u32,
    offsets: Vec<u32>,
}

/// A place that was asked for.
#[derive(Clone, Copy)]
struct Placed {
    token: u32,
    offset: usize,
    /// The line, and where it begins.
    line: (u32, usize),
    column: usize,
}

thread_local! {
    /// The word where `G::last_block` was last.
    static NEAR: Cell<usize> = const { Cell::new(0) };
    static KNOWN: RefCell<Known> = const { RefCell::new(Known { of: 0, first: 0, offsets: vec![] }) };
    /// The last two that were asked for, and whose (`G::id`): the next is mostly close behind one of them.
    static PLACED: Cell<(usize, [Placed; 2])> = const {
        Cell::new((0, [Placed { token: 0, offset: 0, line: (0, 0), column: 0 }; 2]))
    };
}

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
        let Some(c) = self.cut(q) else { return 0 };
        if let Some(offset) = self.kept_offset(q) {
            return offset;
        }
        let of = |offsets: &[u32], first: u32| offsets.get((q - first) as usize).map_or(c.e, |at| *at as usize);
        if let Some(all) = c.offs.get() {
            return of(all, c.base);
        }
        let region = NEAR.with(|near| self.region(c, q - c.base, near));
        KNOWN.with_borrow_mut(|known| {
            if known.of != self.id || q < known.first || q - known.first >= known.offsets.len() as u32 {
                (known.of, known.first) = (self.id, c.base + region.first);
                known.offsets.clear();
                self.positions(c, region.from, region.to, &mut known.offsets);
                // A documentation comment in the arguments of a macro is an attribute there, which only shows from
                // their start.
                if known.offsets.len() as u32 != region.behind - region.first {
                    known.offsets.clear();
                    return of(self.offsets_in(c), c.base);
                }
            }
            of(&known.offsets, known.first)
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
                    self.region(c, i, &Default::default())
                );
            }
        }
    }
    /// A small region of `c` with its token number `k`, between two blocks of the lexer (see `Lexer::note_block`).
    /// `near`: the word that was the right one last time.
    fn region(&self, c: &Cut, k: u32, near: &Cell<usize>) -> Region {
        if c.n >> 26 != 0 {
            return Region { first: 0, from: c.s, behind: c.n, to: c.e };
        }
        let words = Self::words(c);
        let last = self.last_block(&words, k, near);
        // The block of word `i`, whose place within it is that of the block at `c.s`: its first token and where that
        // is.
        let block = |i: usize| {
            let word = self.syms.blocks[i].load(Relaxed);
            (word != 0).then(|| (word << 6 >> 6, (i << 6) + (c.s & 63) + (word >> 26) as usize))
        };
        // What comes there may belong to the name before it: `r"`, or a letter that is not ASCII. Only the text tells,
        // so it is not asked by `last_block`.
        let may_begin = |(_, at): &(u32, usize)| {
            !(crate::lex::word(self.src[at - 1]) && matches!(self.src[*at], b'"' | b'\'' | b'#' | 128..))
        };
        let before = (words.start + 1..=last).rev().filter_map(block).find(may_begin);
        let after = (last + 1..words.end).filter_map(block).find(may_begin);
        let (first, from) = before.unwrap_or((0, c.s));
        let (behind, to) = after.unwrap_or((c.n, c.e));
        Region { first, from, behind, to }
    }
    /// The words of the lexer that `c` is in.
    fn words(c: &Cut) -> Range<usize> {
        c.s >> 6..((c.e.max(c.s + 1) - 1) >> 6) + 1
    }
    /// The last of `words` whose block begins with token `k` or one before it.
    fn last_block(&self, words: &Range<usize>, k: u32, near: &Cell<usize>) -> usize {
        let first_token = |i: usize| self.syms.blocks[i].load(Relaxed) << 6 >> 6;
        let has_block = |i: &usize| self.syms.blocks[*i].load(Relaxed) != 0;
        // It is `low` or behind it, and before `high`.
        let Range { start: mut low, end: mut high } = words.clone();
        // From one place to the next it is mostly not far, in either direction. With a step of 0 it goes by halves.
        let (last, mut step, mut is_up) = (near.get(), 0, false);
        if last > low && last < high && has_block(&last) {
            (step, is_up) = (1, first_token(last) <= k);
            *(if is_up { &mut low } else { &mut high }) = last;
        }
        while high - low > 1 {
            let middle = if step == 0 {
                (low + high) / 2
            } else if is_up {
                (low + step).min(high - 1)
            } else {
                high.saturating_sub(step).max(low + 1)
            };
            step *= 2;
            let found = (low + 1..=middle).rev().find(has_block);
            // Once it has gone too far, the rest goes by halves.
            if let Some(behind) = found.filter(|i| first_token(*i) > k) {
                high = behind;
                if is_up {
                    step = 0;
                }
            } else {
                low = middle;
                if !is_up {
                    step = 0;
                }
            }
        }
        near.set(low);
        low
    }
    /// Where all tokens of `c` begin, which need not be known to anybody else yet.
    pub fn offsets_in(&self, c: &'static Cut) -> &'static [u32] {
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
            self.offsets_in(c);
        }
    }
    /// Byte offsets of the tokens that start in `s..e` of the file of `c`, where one starts at `s`. May start within
    /// brackets.
    fn positions(&self, c: &Cut, mut s: usize, e: usize, pos: &mut Vec<u32>) {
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
            if m != crate::lex::Fault::Unmatched {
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
    pub fn place_in(&self, c: &'static Cut, q: u32) -> (usize, usize) {
        let (of, last) = PLACED.get();
        let is_ours = of == self.id;
        let offset = self.kept_offset(q).unwrap_or_else(|| self.offset(q));
        let near = last
            .iter()
            .find(|x| is_ours && x.token >= c.base && offset.wrapping_sub(x.offset) < 64);
        let line = match near {
            Some(x) => match crate::lex::newlines(&self.src, x.offset) & !(!0 << (offset - x.offset)) {
                0 => x.line,
                ends => (x.line.0 + ends.count_ones(), x.offset + 64 - ends.leading_zeros() as usize),
            },
            None => self.line_in(c, offset),
        };
        let column = match near {
            Some(x) if x.line == line => x.column + self.chars(x.offset, offset),
            _ => 1 + self.chars(line.1, offset),
        };
        let new = Placed { token: q, offset, line, column };
        // Those of another one must not stay: from now on they would count as ours.
        let last = if !is_ours {
            [new; 2]
        } else if offset < last[0].offset {
            [last[0], new]
        } else {
            [new, last[0]]
        };
        PLACED.set((self.id, last));
        (line.0 as usize, column)
    }
    /// Where the lexer has put the token at `q`, if it was told to keep that.
    #[inline]
    fn kept_offset(&self, q: u32) -> Option<usize> {
        let at = self.syms.places.1.get(q as usize)?.load(Relaxed);
        (at != 0).then_some(at as usize)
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
