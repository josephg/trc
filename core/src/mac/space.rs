//! The space for expansions. An `X` has a piece of it for itself, and goes on in another one when that is full.
use super::*;

/// So many tokens stay free at the end of a piece.
const SPARE: u32 = 8;

/// A piece of the token space, or a part of one: from its first place to behind its last one.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Area {
    pub from: u32,
    pub to: u32,
}

impl Area {
    fn len(self) -> u32 {
        self.to - self.from
    }
}

/// What all threads that compile a crate know of the space for expansions.
pub struct SharedSpace {
    /// The end of what is taken.
    pub next: One<Alone<AtomicUsize>>,
    /// Where `begin_crate` was called last: this crate gets nothing below that. In a project others give back what they
    /// have taken before, at any time.
    begin: AtomicUsize,
    /// How much of it this crate has taken.
    pub taken: AtomicUsize,
    /// Pieces, or what is left of them, that evaluators of this crate have had and no `X` writes to.
    spare: std::sync::Mutex<Vec<Area>>,
    /// Only with `DERUST_STRICT`: the pieces that an `X` may still write to.
    held: std::sync::Mutex<Vec<Area>>,
    /// Where expansions lie that nobody writes over any more.
    kept: std::sync::Mutex<Vec<Area>>,
}

impl SharedSpace {
    pub(super) fn new() -> Self {
        SharedSpace {
            next: One::new(Alone(AtomicUsize::new(X0 as usize))),
            begin: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
            spare: Default::default(),
            held: Default::default(),
            kept: Default::default(),
        }
    }
    /// The expansions that stay, in the order of their places. Those of an `X` that is still in use are missing.
    pub fn kept(&self) -> Vec<(u32, u32)> {
        let kept = self.kept.lock().unwrap();
        let mut all: Vec<_> = kept.iter().map(|made| (made.from, made.to)).collect();
        all.sort_unstable();
        all
    }
    /// The end of the token space that is taken. What this crate makes from now on is behind it.
    pub fn mark(&self) -> u32 {
        let end = self.next.0.load(Relaxed);
        self.begin.store(end, Relaxed);
        end as u32
    }
    /// Only with `DERUST_STRICT`: a piece is no longer written to, or is from now on. Two that have the same places
    /// overwrite each other's tokens.
    fn hands_over(&self, old: Option<Area>, new: Option<Area>, strict: bool) {
        if !strict {
            return;
        }
        let mut held = self.held.lock().unwrap();
        if let Some(old) = old {
            // Known by its end: an `X` that keeps what it made has moved the beginning on.
            let at = held.iter().position(|piece| piece.to == old.to);
            held.swap_remove(at.expect("a piece of the places for tokens was given back twice"));
        }
        if let Some(new) = new {
            let free = held.iter().all(|piece| piece.to <= new.from || new.to <= piece.from);
            assert!(free, "two have the same places for tokens: {new:?} and one of {held:?}");
            held.push(new);
        }
    }
}

/// Where an `X` went on in another piece.
struct Jump {
    /// The start of the expansion that did not fit.
    at: u32,
    from: Area,
    to: Area,
}

/// The place of an `X` in the token space.
#[derive(Default)]
pub(super) struct Space {
    /// See `X::of_evaluator`.
    pub of_evaluator: bool,
    /// Without what is kept, see `X::keep`. Empty, and at 0, until something is expanded.
    piece: Area,
    /// The next free place.
    pub pos: u32,
    /// Where the expansion begins that is being made.
    pub start: u32,
    /// The changes to another piece since `reset`, and how many of them were made since the last `again`.
    jumps: Vec<Jump>,
    jumped: usize,
}

impl Space {
    /// What it may write to, if it has some.
    fn held(&self) -> Option<Area> {
        (self.piece.to != 0).then_some(self.piece)
    }
    /// The rest of the piece.
    fn rest(&self) -> Area {
        Area { from: self.pos, to: self.piece.to }
    }
    /// Has something been expanded since the last `reset`?
    pub fn is_used(&self) -> bool {
        self.pos != self.piece.from
    }
    pub fn forget_jumps(&mut self) {
        // Straight behind `again` the same body is read once more, and is to come to the same pieces.
        if self.is_used() || self.jumped != 0 {
            self.jumps.clear();
            self.jumped = 0;
        }
    }
}

impl Drop for X<'_> {
    /// Gives back what is left of the last piece, if nobody has taken one behind it. A program may stand on hundreds of
    /// crates that make a few tokens each.
    ///
    /// Who has a piece: this `X`, or `SharedSpace::spare`. Tokens in front of `pos` stay: the image, messages and other
    /// threads name them. Nobody names one behind it: it was never written, or `reset` has said that it may be written
    /// again.
    fn drop(&mut self) {
        let Some(piece) = self.space.held() else { return };
        let shared = &self.g.mac.space;
        self.note_kept();
        shared.hands_over(Some(piece), None, self.g.watched);
        let pos = self.space.pos as usize;
        // In a project whole pieces, also of the library, which makes some while crates are compiled: else those behind
        // them begin within one, and their last tokens are taken for tokens of whoever comes next.
        let to = if crate::project::on() {
            pos.next_multiple_of(1 << crate::shared::PIECE)
        } else {
            pos
        };
        // `Release`, and `Acquire` where it is taken: what this thread has written behind `pos` must not come after
        // what the next one writes there.
        let last = shared.next.0.compare_exchange(piece.to as usize, to, Release, Relaxed);
        if last.is_ok() {
            // Else each of many short texts would get a larger piece than the one before.
            shared.taken.fetch_sub((piece.to as usize).saturating_sub(to), Relaxed);
        } else if self.space.of_evaluator {
            shared.spare.lock().unwrap().push(self.space.rest());
        }
    }
}

impl<'g> X<'g> {
    /// Gives all of its piece back to the crate, for other evaluators.
    pub(super) fn give_back(&mut self) {
        let Some(piece) = self.space.held() else { return };
        let shared = &self.g.mac.space;
        self.note_kept();
        shared.hands_over(Some(piece), None, self.g.watched);
        shared.spare.lock().unwrap().push(self.space.rest());
        (self.space.piece, self.space.pos, self.space.start) = (Area::default(), 0, 0);
    }
    /// Lints look at the expansions in bodies of the program once all are read.
    #[cold]
    #[inline(never)]
    pub(super) fn keep(&mut self) {
        // Not by the last call, which may be in a macro of a library.
        if self.module >= self.g.root.peek() {
            self.note_kept();
            self.space.piece.from = self.space.pos;
        }
    }
    /// What was made since the piece begins stays: also what is in those before this one.
    fn note_kept(&self) {
        let space = &self.space;
        let before = space.jumps[..space.jumped]
            .iter()
            .map(|jump| Area { from: jump.from.from, to: jump.at });
        let all = before
            .chain([Area { to: space.pos, ..space.piece }])
            .filter(|made| made.from < made.to);
        self.g.mac.space.kept.lock().unwrap().extend(all);
    }
    /// The same body is read again: what is known of it is by the places of tokens, so that its expansions must come to
    /// where they were, in all pieces. When one is full depends on what other threads make.
    #[inline]
    pub fn again(&mut self) {
        self.go_back();
        if !self.space.jumps.is_empty() {
            self.first_piece();
        }
    }
    #[cold]
    #[inline(never)]
    fn first_piece(&mut self) {
        for jump in &self.space.jumps {
            crate::pm::forget_editions(jump.from.from, jump.at);
        }
        let first = self.space.jumps[0].from;
        let shared = &self.g.mac.space;
        shared.hands_over(self.space.held(), Some(first), self.g.watched);
        (self.space.piece, self.space.pos, self.space.jumped) = (first, first.from, 0);
    }
    /// What comes next is written over the expansions in this piece.
    #[inline]
    pub(super) fn go_back(&mut self) {
        if self.space.is_used() {
            crate::pm::forget_editions(self.space.piece.from, self.space.pos);
            self.space.pos = self.space.piece.from;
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
            self.came(self.space.pos, s, n);
        }
        for i in 0..n {
            self.g.toks.set((self.space.pos + i) as usize, self.g.tok(s + i));
            self.g.side.set((self.space.pos + i) as usize, side(i).pack());
        }
        self.space.pos += n;
    }
    /// Makes room for `n` more tokens. A piece that is full is left for a larger one, along with the expansion in the
    /// making.
    #[inline]
    pub(super) fn need(&mut self, n: u32) {
        if self.space.rest().len() < n + SPARE {
            self.grow(n);
        }
    }
    #[cold]
    #[inline(never)]
    fn grow(&mut self, n: u32) {
        let g = self.g;
        let Space { start, pos, jumped, .. } = self.space;
        let old = pos - start;
        let known = self.space.jumps.get(jumped).filter(|jump| jump.at == start).map(|jump| jump.to);
        let new = known.filter(|piece| piece.len() >= old + n + SPARE).unwrap_or_else(|| {
            self.space.jumps.truncate(jumped);
            self.new_piece(old, n)
        });
        for i in 0..old {
            let q = start + i;
            // A `BodyOf` stays as it is.
            let word = g.side.get(q as usize);
            let word = match Side::read(word) {
                // The new piece may lie in front of the old one.
                Side { origin: Origin::Body(c), is_raw } if (start..pos).contains(&c.0) => {
                    Side { origin: Origin::Body(Context(c.0 - start + new.from)), is_raw }.pack()
                }
                _ => word,
            };
            let to = new.from + i;
            g.toks.set(to as usize, g.tok(q));
            g.side.set(to as usize, word);
            if self.lines {
                // As it is: 0 stands for what `side` says, and beside a context is a `BodyOf`, which `source_of` must
                // not follow.
                g.sources.set((to - X0) as usize, g.sources.get((q - X0) as usize));
            }
        }
        if let Some(unfit) = self.unfit.as_mut().filter(|unfit| unfit.first == start) {
            unfit.first = new.from;
        }
        let from = self.space.piece;
        debug_assert!(new.from >= from.to, "a piece of the space for expansions lies in front of the one before");
        g.mac.space.hands_over(self.space.held(), Some(new), g.watched);
        if jumped == self.space.jumps.len() {
            self.space.jumps.push(Jump { at: start, from, to: new });
        }
        self.space.jumped += 1;
        (self.space.piece, self.space.start, self.space.pos) = (new, new.from, new.from + old);
    }
    /// A piece that has room for `n` tokens behind `old` others.
    fn new_piece(&self, old: u32, n: u32) -> Area {
        let shared = &self.g.mac.space;
        // Within a body, and among items, what is made later lies behind what was made before. So a piece in front of
        // the one that is full is not for this one.
        let fits = |piece: &Area| {
            piece.from >= self.space.piece.to
                && piece.from as usize >= shared.begin.load(Relaxed)
                && piece.len() >= old + n + SPARE
        };
        if self.space.of_evaluator {
            let mut spare = shared.spare.lock().unwrap();
            if let Some(i) = spare.iter().rposition(fits) {
                return spare.swap_remove(i);
            }
        }
        // Larger ones where much is made: the end of each is lost, up to the size of the next expansion.
        let least = 4 * (old as usize + n as usize);
        let mut size = if self.g.watched {
            // Small ones, for more ends of pieces to show what goes wrong there.
            (least + SPARE as usize).max(1 << 8)
        } else {
            least.max(1 << 16).max(shared.taken.load(Relaxed) / 128)
        };
        let in_project = crate::project::on();
        if in_project {
            size = size.next_multiple_of(1 << crate::shared::PIECE);
        }
        let mut new = shared.next.0.fetch_add(size, Acquire);
        while new < shared.begin.load(Relaxed) {
            // It stays unused, with whoever had it.
            new = shared.next.0.fetch_add(size, Acquire);
        }
        shared.taken.fetch_add(size, Relaxed);
        let end = limits::end(limits::Shared::Expansions);
        if in_project && new + size <= end {
            debug_assert!(new % (1 << crate::shared::PIECE) == 0, "a piece of the space for expansions has two owners");
            // Those of the library too: somebody else may have had them, and given them back.
            crate::shared::note_pieces(self.g.win.no, new, size);
        }
        let call = if old > 0 { self.g.tok(self.space.start) } else { 0 };
        let error = "macro expansions take too much space";
        if new + size > end {
            limits::is_full_at(call, error);
        }
        if size > 1 << 27 {
            fail(call, error);
        }
        Area { from: new as u32, to: (new + size) as u32 }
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
        self.set(self.space.pos, t, Side::body(Context(self.space.start)));
        self.space.pos += 1;
    }
    #[inline]
    pub(super) fn push(&mut self, t: u32, side: Side) {
        self.need(1);
        self.set(self.space.pos, t, side);
        self.space.pos += 1;
    }
}
