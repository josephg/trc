//! The buffer that machine code is made in.
use crate::memory::Stretch;

/// Growable raw code buffer in reserved memory. Positions are in bytes.
pub struct Code {
    /// All of it, with the room for a header in front, and that behind this.
    all: Stretch,
    code: Stretch,
    pub n: usize,
    // bytes before this may be nonzero
    hi: usize,
    /// Is `all` lent, see `settle`?
    lent: bool,
}
impl Code {
    /// Room for the header in front lets the linker build the image around the code (see `macho::link`).
    /// `sure`: bytes of code to expect at least.
    pub fn new(cap: usize, sure: usize) -> Self {
        let n = crate::macho::HEADER_ROOM + cap;
        let lent = crate::project::on();
        let all = if lent {
            crate::memory::lend(n)
        } else {
            crate::memory::reserve_sure(n, sure)
        };
        Code { all, code: all.cut(crate::macho::HEADER_ROOM, cap), n: 0, hi: 0, lent }
    }
    /// That of an image: nobody adds to it.
    pub fn old(b: &'static [u8]) -> Self {
        Code { all: Stretch::NOTHING, code: Stretch::over(b), n: b.len(), hi: 0, lent: false }
    }
    /// For how much there is room.
    pub fn bytes(&self) -> usize {
        self.code.len()
    }
    /// Nothing is added any more: it goes where it takes no more room than it needs, for good.
    pub fn settle(&mut self) {
        if self.lent {
            let kept = crate::shared::keep_code(self.part(0, self.n));
            self.leave();
            (self.all, self.code) = (Stretch::NOTHING, kept);
        }
    }
    fn leave(&mut self) {
        if std::mem::take(&mut self.lent) {
            crate::memory::hand_back(self.all);
        }
    }
    /// Gives what is behind the first `at` bytes, and erases it there, as well as what abandoned attempts left after
    /// the end. The linker calls this before it looks at any code.
    pub fn cut_tail(&self, at: usize) -> Vec<u8> {
        let tail = self.part(at, self.n).to_vec();
        self.code.clear(at, self.hi.max(self.n) - at);
        tail
    }
    /// What is behind the first `at` bytes was an attempt that is abandoned.
    pub fn take_back(&mut self, at: usize) {
        self.hi = self.hi.max(self.n);
        self.n = at;
    }
    /// What there is from one place to another.
    pub fn part(&self, from: usize, to: usize) -> &[u8] {
        assert!(from <= to && to <= self.n);
        self.code.part(from, to - from)
    }
    /// Writes these at a place, within the code or behind it.
    #[inline(always)]
    pub fn put_at<const N: usize>(&mut self, at: usize, b: [u8; N]) {
        self.code.put(at, &b);
    }
    /// Adds the first `n` of these. The others may be written behind them, where there is nothing yet.
    #[inline(always)]
    pub fn put<const N: usize>(&mut self, b: [u8; N], n: usize) {
        self.put_at(self.n, b);
        self.n += n;
    }
    pub fn extend(&mut self, b: &[u8]) {
        self.code.put(self.n, b);
        self.n += b.len();
    }
    /// Moves `n` bytes within it.
    pub fn shift(&mut self, from: usize, to: usize, n: usize) {
        self.code.shift(from, to, n);
    }
    /// The byte at `i`, which is there.
    #[inline(always)]
    pub fn byte(&self, i: usize) -> u8 {
        self.part(i, i + 1)[0]
    }
    /// The memory from the room for the header on, for the linker, which builds the image around the code. There is
    /// none in front of code that has settled.
    pub fn whole(&self) -> Stretch {
        self.all
    }
    /// It will soon be written behind `at`, up to `end`.
    pub fn soon_used(&self, at: usize, end: usize) {
        self.code.soon_used(at, end - at);
    }
    #[inline(always)]
    pub fn w(&mut self, x: u32) {
        self.put(x.to_le_bytes(), 4);
    }
    /// The step at `i`, on machines where each has 4 bytes.
    #[inline(always)]
    pub fn word(&self, i: usize) -> u32 {
        u32::from_le_bytes(*self.part(i, i + 4).first_chunk().unwrap())
    }
}
impl Drop for Code {
    fn drop(&mut self) {
        self.leave();
    }
}
