//! The space for expansions. An `X` has a piece of it for itself, and goes on in another one when that is full.
use super::*;

pub(super) const BLOCK: usize = 8;

/// Where an `X` went on in another piece.
pub(super) struct Jump {
    /// The start of the expansion that did not fit.
    at: u32,
    /// The pieces before and after it, as `X::base` and `X::end`.
    from: (u32, u32),
    to: (u32, u32),
}

impl Drop for X<'_> {
    /// Gives back what is left of the last piece, if nobody has taken one behind it. A program may stand on hundreds of
    /// crates that make a few tokens each.
    ///  Who has a piece: this `X`, or `Shared::spare`. Tokens in front of `pos` stay: the image, messages and other
    /// threads name them. Nobody names one behind it: it was never written, or `reset` has said that it may be written
    /// again.
    fn drop(&mut self) {
        if self.end != 0 {
            self.note_kept();
            self.g.mac.hands_over((self.base, self.end), None, self.g.watched);
            // In a project whole pieces, also of the library, which makes some while crates are compiled: else those
            // behind them begin within one, and their last tokens are taken for tokens of whoever comes next.
            let to = if crate::project::on() {
                (self.pos as usize).next_multiple_of(1 << crate::shared::PIECE)
            } else {
                self.pos as usize
            };
            // `Release`, and `Acquire` where it is taken: what this thread has written behind `pos` must not come after
            // what the next one writes there.
            let last = self.g.mac.xnext.0.compare_exchange(self.end as usize, to, Release, Relaxed);
            if last.is_err() && self.of_evaluator {
                self.g.mac.spare.lock().unwrap().push((self.pos, self.end));
            }
        }
    }
}

impl Shared {
    /// The expansions that stay, in the order of their places. Those of an `X` that is still in use are missing.
    pub fn kept(&self) -> Vec<(u32, u32)> {
        let mut all = self.kept.lock().unwrap().clone();
        all.sort_unstable();
        all
    }
    /// The end of the token space that is taken. What this crate makes from now on is behind it.
    pub fn mark(&self) -> u32 {
        let end = self.xnext.0.load(Relaxed);
        self.mark.store(end, Relaxed);
        end as u32
    }
    /// Only with `DERUST_STRICT`: a piece, from its first place to its end, is no longer written to, or is from now on.
    /// Two that have the same places overwrite each other's tokens.
    pub(super) fn hands_over(&self, old: (u32, u32), new: Option<(u32, u32)>, strict: bool) {
        if !strict {
            return;
        }
        let mut held = self.held.lock().unwrap();
        if old.1 != 0 {
            // Known by its end: an `X` that keeps what it made has moved its `base` on.
            let at = held.iter().position(|piece| piece.1 == old.1);
            held.swap_remove(at.expect("a piece of the places for tokens was given back twice"));
        }
        if let Some(new) = new {
            let free = held.iter().all(|piece| piece.1 <= new.0 || new.1 <= piece.0);
            assert!(free, "two have the same places for tokens: {new:?} and one of {held:?}");
            held.push(new);
        }
    }
}

impl<'g> X<'g> {
    /// Lints look at the expansions in bodies of the program once all are read.
    #[cold]
    #[inline(never)]
    pub(super) fn keep(&mut self) {
        // not the last call, which may be in a macro of a library

        if self.module >= self.g.root.peek() {
            self.note_kept();
            self.base = self.pos;
        }
    }
    /// What was made since `base` stays: also what is in the pieces before this one.
    pub(super) fn note_kept(&self) {
        let before = self.jumps[..self.jumped].iter().map(|jump| (jump.from.0, jump.at));
        let all = before.chain([(self.base, self.pos)]).filter(|x| x.0 < x.1);
        self.g.mac.kept.lock().unwrap().extend(all);
    }
    /// The same body is read again: what is known of it is by the places of tokens, so that its expansions must come to
    /// where they were, in all pieces. When one is full depends on what other threads make.
    #[inline]
    pub fn again(&mut self) {
        self.go_back();
        if !self.jumps.is_empty() {
            self.first_piece();
        }
    }
    #[cold]
    #[inline(never)]
    fn first_piece(&mut self) {
        for x in &self.jumps {
            crate::pm::forget_editions(x.from.0, x.at);
        }
        let first = self.jumps[0].from;
        self.g.mac.hands_over((self.base, self.end), Some(first), self.g.watched);
        (self.base, self.end, self.pos) = (first.0, first.1, first.0);
        self.jumped = 0;
    }
    /// What comes next is written over the expansions since `base`.
    #[inline]
    pub(super) fn go_back(&mut self) {
        if self.pos != self.base {
            crate::pm::forget_editions(self.base, self.pos);
            self.pos = self.base;
        }
    }
    #[inline]
    pub(super) fn set(&self, q: u32, t: u32, side: Side) {
        if self.lines {
            self.came(q, 0, 1);
        }
        self.g.toks.set(q as usize, t);
        self.g.side.set(q as usize, side.pack());
    }
    /// The `n` tokens from `q` on are those from `s` on, or if that is 0 come from nowhere.
    #[cold]
    #[inline(never)]
    pub(super) fn came(&self, q: u32, s: u32, n: u32) {
        for i in 0..n {
            let source = if s == 0 { 0 } else { self.g.source_of(s + i) };
            self.g.sources.set((q - X0 + i) as usize, source);
        }
    }
    /// Writes the `n` tokens from `s` on, which stay as they are; `side` says what is beside the `i`th. There must
    /// be room.
    #[inline(always)]
    pub(super) fn set_all(&mut self, s: u32, n: u32, side: impl Fn(u32) -> Side) {
        if self.lines {
            self.came(self.pos, s, n);
        }
        for i in 0..n {
            self.g.toks.set((self.pos + i) as usize, self.g.tok(s + i));
            self.g.side.set((self.pos + i) as usize, side(i).pack());
        }
        self.pos += n;
    }
    /// Makes room for `n` more tokens. A piece that is full is left for a larger one, along with the expansion in the
    /// making.
    #[inline]
    pub(super) fn need(&mut self, n: u32) {
        if self.end - self.pos < n + BLOCK as u32 {
            self.grow(n);
        }
    }
    #[cold]
    #[inline(never)]
    fn grow(&mut self, n: u32) {
        let old = self.pos - self.start;
        let known = self.jumps.get(self.jumped).filter(|x| x.at == self.start).map(|x| x.to);
        let (new, end) = match known {
            Some(piece) if piece.1 - piece.0 >= old + n + BLOCK as u32 => piece,
            _ => {
                self.room.jumps.truncate(self.room.jumped);
                self.new_piece(old, n)
            }
        };
        // `sources` as it is: 0 stands for what `side` says, and beside a context is a `BodyOf`, which
        // `source_of` must not follow.
        for i in 0..old {
            let q = self.start + i;
            let word = self.g.side.get(q as usize);
            let word = match Side::read(word) {
                // The new piece may lie in front of the old one.
                Side { origin: Origin::Body(c), is_raw } if (self.start..self.pos).contains(&c.0) => {
                    Side { origin: Origin::Body(Context(c.0 - self.start + new)), is_raw }.pack()
                }
                _ => word,
            };
            // A `BodyOf` stays as it is.
            self.set(new + i, self.g.tok(q), Side::place(0));
            self.g.side.set((new + i) as usize, word);
            if self.lines {
                self.g
                    .sources
                    .set((new - X0 + i) as usize, self.g.sources.get((q - X0) as usize));
            }
        }
        let start = self.start;
        if let Some(unfit) = self.unfit.as_mut().filter(|unfit| unfit.first == start) {
            unfit.first = new;
        }
        debug_assert!(new >= self.end, "a piece of the space for expansions lies in front of the one before");
        self.g.mac.hands_over((self.base, self.end), Some((new, end)), self.g.watched);
        if self.jumped == self.jumps.len() {
            self.room
                .jumps
                .push(Jump { at: self.room.start, from: (self.room.base, self.room.end), to: (new, end) });
        }
        self.jumped += 1;
        (self.base, self.start, self.pos, self.end) = (new, new, new + old, end);
    }
    /// A piece that has room for `n` tokens behind `old` others: where it begins and ends.
    fn new_piece(&self, old: u32, n: u32) -> (u32, u32) {
        // Within a body, and among items, what is made later lies behind what was made before. So a piece in front of
        // the one that is full is not for this one.
        let fits = |x: &(u32, u32)| {
            x.0 >= self.end
                && x.0 as usize >= self.g.mac.mark.load(Relaxed)
                && (x.1 - x.0) as usize >= (old + n) as usize + BLOCK
        };
        if self.of_evaluator {
            let mut spare = self.g.mac.spare.lock().unwrap();
            if let Some(i) = spare.iter().rposition(fits) {
                return spare.swap_remove(i);
            }
        }
        // Larger ones where much is made: the end of each is lost, up to the size of the next expansion.
        let made = self.g.mac.taken.load(Relaxed);
        let least = 4 * (old as usize + n as usize);
        let size = if self.g.watched {
            // Small ones, for more ends of pieces to show what goes wrong there.
            (least + BLOCK).max(1 << 8)
        } else {
            least.max(1 << 16).max(made / 128)
        };
        let no = self.g.win.no;
        let shared = crate::project::on();
        let size = if shared {
            size.next_multiple_of(1 << crate::shared::PIECE)
        } else {
            size
        };
        let mut new = self.g.mac.xnext.0.fetch_add(size, Acquire);
        while new < self.g.mac.mark.load(Relaxed) {
            // It stays unused, with whoever had it.
            new = self.g.mac.xnext.0.fetch_add(size, Acquire);
        }
        self.g.mac.taken.fetch_add(size, Relaxed);
        let end = limits::end(limits::Shared::Expansions);
        if shared && new + size <= end {
            debug_assert!(new % (1 << crate::shared::PIECE) == 0, "a piece of the space for expansions has two owners");
            // Those of the library too: somebody else may have had them, and given them back.
            crate::shared::note_pieces(no, new, size);
        }
        let (at, much) = (if old > 0 { self.g.tok(self.start) } else { 0 }, "macro expansions take too much space");
        if new + size > end {
            limits::is_full_at(at, much);
        }
        if size > 1 << 27 {
            fail(at, much);
        }
        (new as u32, (new + size) as u32)
    }
    /// What is beside the token at `s` of the arguments when it is copied.
    #[inline]
    pub(super) fn from(&self, s: u32) -> Side {
        if s < X0 || self.marks {
            Side::place(s)
        } else {
            self.g.side_of(s)
        }
    }
    /// Writes a token that belongs to the first context of this expansion.
    #[inline]
    pub(super) fn own1(&mut self, t: u32) {
        self.need(1);
        self.set(self.pos, t, Side::body(Context(self.start)));
        self.pos += 1;
    }
    #[inline]
    pub(super) fn push(&mut self, t: u32, side: Side) {
        self.need(1);
        self.set(self.pos, t, side);
        self.pos += 1;
    }
}
