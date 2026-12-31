//! What pointers lead to: memory of the interpreter, in which bytes may be not set or belong to a pointer, and objects
//! of the program, which it only reads.
use super::{
    value::{Leads, Pointer},
    *,
};
use std::ops::Range;

/// A value of more bytes than this is copied in one piece, if it can be.
const LARGE: u32 = 256;

/// A local, or an allocation.
#[derive(Default)]
pub struct Block {
    pub bytes: Vec<u8>,
    /// Of each byte.
    pub unset: Vec<bool>,
    /// The pointers in it, in the order of their places.
    pointers: Vec<(u32, Pointer)>,
    /// The bytes of pointers that are no longer whole, in that order too, each with its number in the pointer.
    pieces: Vec<(u32, (Pointer, u8))>,
    pub align: u32,
    pub allocated: Allocated,
    /// The object that was made of it.
    pub published: Option<u32>,
}
/// Has `const_allocate` made it?
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Allocated {
    #[default]
    No,
    Yes,
    /// And `const_make_global` was called for it.
    Global,
    /// It was, but is given back; or it was a local, and an allocation outlives it.
    Gone,
}
impl Block {
    /// So many bytes, none of which is set.
    pub fn new(size: usize, align: u32) -> Block {
        Block { bytes: vec![0; size], unset: vec![true; size], align, ..Block::default() }
    }
    pub fn gone() -> Block {
        Block { allocated: Allocated::Gone, ..Block::default() }
    }
    pub fn has_pieces(&self) -> bool {
        !self.pieces.is_empty()
    }
    /// Takes all pointers out of it, with their places.
    pub fn take_pointers(&mut self) -> Vec<(u32, Pointer)> {
        std::mem::take(&mut self.pointers)
    }
    fn pointer_at(&self, at: usize) -> Option<Pointer> {
        // Mostly somebody reads what is behind the last one, or there are none.
        self.pointers.last().filter(|p| p.0 as usize >= at)?;
        let i = self.pointers.binary_search_by_key(&at, |p| p.0 as usize).ok()?;
        Some(self.pointers[i].1)
    }
    /// Which pointers, of `word` bytes, have a byte among the `n` from `at` on.
    fn pointers_in(&self, at: usize, n: usize, word: usize) -> Range<usize> {
        if self.pointers.last().is_none_or(|p| p.0 as usize + word <= at) {
            return self.pointers.len()..self.pointers.len();
        }
        let first = self.pointers.partition_point(|p| p.0 as usize + word <= at);
        first..self.pointers.partition_point(|p| (p.0 as usize) < at + n)
    }
    /// Which pieces are among the `n` bytes from `at` on.
    fn pieces_in(&self, at: usize, n: usize) -> Range<usize> {
        self.pieces.partition_point(|p| (p.0 as usize) < at)..self.pieces.partition_point(|p| (p.0 as usize) < at + n)
    }
    /// The byte at `at`, if it is one of a pointer.
    #[cold]
    fn piece(&self, at: usize, word: usize) -> Option<(Pointer, u8)> {
        let whole = self.pointers.get(self.pointers_in(at, 1, word).start);
        if let Some((from, p)) = whole.filter(|p| p.0 as usize <= at) {
            return Some((*p, (at - *from as usize) as u8));
        }
        let piece = self.pieces.get(self.pieces_in(at, 1).start);
        piece.filter(|p| p.0 as usize == at).map(|p| p.1)
    }
    /// The `n` bytes from `at` on are no part of a pointer any more: what is left of those that were there stays as
    /// pieces.
    #[cold]
    fn split(&mut self, at: usize, n: usize, word: usize) {
        let gone = self.pieces_in(at, n);
        self.pieces.drain(gone);
        let split = self.pointers_in(at, n, word);
        for (from, p) in self.pointers.drain(split).collect::<Vec<_>>() {
            for i in (0..word).filter(|i| !(at..at + n).contains(&(from as usize + i))) {
                self.add_piece(from as usize + i, p, i as u8);
            }
        }
    }
    fn add_piece(&mut self, at: usize, p: Pointer, number: u8) {
        let i = self.pieces_in(at, 0).start;
        self.pieces.insert(i, (at as u32, (p, number)));
    }
    /// Where no pointer is and no piece.
    fn add_pointer(&mut self, at: usize, p: Pointer) {
        let i = self.pointers_in(at, 0, 0).start;
        self.pointers.insert(i, (at as u32, p));
    }
    /// Writes `n` bytes of a pointer, from its byte `first` on. The last one that was missing makes it whole again.
    #[cold]
    fn put_piece(&mut self, at: usize, n: usize, p: Pointer, first: u8, word: usize) {
        self.bytes[at..at + n].copy_from_slice(&p.at.to_le_bytes()[first as usize..][..n]);
        self.unset[at..at + n].fill(false);
        for i in 0..n {
            self.add_piece(at + i, p, first + i as u8);
        }
        let Some(from) = at.checked_sub(first as usize) else {
            return;
        };
        let all = self.pieces_in(from, word);
        let is_next = |(i, x): (usize, &(u32, (Pointer, u8)))| x.1 .0.is_same(p) && x.1 .1 as usize == i;
        if all.len() == word && self.pieces[all.clone()].iter().enumerate().all(is_next) {
            self.pieces.drain(all);
            self.add_pointer(from, p);
        }
    }
}

/// What `Machine::load` finds.
struct Found<'a> {
    bytes: &'a [u8],
    /// Which of them are not set, a bit for each.
    unset: u8,
    /// The pointer that begins there.
    pointer: Option<Pointer>,
    /// Does some byte belong to a pointer?
    has_pointer: bool,
}
impl Machine<'_> {
    pub fn word(&self) -> usize {
        self.g.pw as usize
    }
    /// The memory `to` leads to, if it is of the interpreter and still there.
    fn block(&self, to: Target) -> Option<&Block> {
        match to.get() {
            Leads::Own(i) => self.memory.get(i),
            Leads::Object(_) => None,
        }
    }
    /// The global object `o`, to be read. A static gets its value now.
    fn object(&self, o: u32) -> &Obj {
        let g = self.g;
        if let Some(c) = g.ob(o as usize).own {
            let of = &g.consts[c];
            if of.import.is_some() {
                fail(self.tok(), format!("cannot access extern static `{}`", g.name(of.name)));
            }
            if of.kind == ConstKind::StaticMut && !matches!(self.start.into, Destination::Static(_)) {
                fail(self.tok(), "constant accesses mutable global memory");
            }
            need(g, c);
        }
        g.ob(o as usize)
    }

    fn find(&self, to: Target, at: usize, n: usize) -> Found<'_> {
        let word = self.word();
        match to.get() {
            Leads::Object(o) => {
                let o = self.object(o);
                let mut unset = 0;
                for &(from, end) in &o.unset[o.unset.partition_point(|r| r.1 as usize <= at)..] {
                    if from as usize >= at + n {
                        break;
                    }
                    for i in (from as usize).max(at)..(end as usize).min(at + n) {
                        unset |= 1 << (i - at);
                    }
                }
                let next = o.relocs.get(o.relocs.partition_point(|r| r.0 as usize + word <= at));
                Found {
                    bytes: &o.bytes,
                    unset,
                    pointer: o.reloc(at).map(to_object),
                    has_pointer: next.is_some_and(|r| (r.0 as usize) < at + n),
                }
            }
            Leads::Own(i) => {
                let Some(m) = self.memory.get(i) else {
                    self.bad("a dangling pointer is used in a constant")
                };
                let mut unset = 0;
                for (i, is_unset) in m.unset.iter().skip(at).take(n).enumerate() {
                    unset |= (*is_unset as u8) << i;
                }
                let has_pieces = m.has_pieces() && !m.pieces_in(at, n).is_empty();
                Found {
                    bytes: &m.bytes,
                    unset,
                    pointer: m.pointer_at(at),
                    has_pointer: has_pieces || !m.pointers_in(at, n, word).is_empty(),
                }
            }
        }
    }
    /// The `n` bytes, up to 8, at `p + off`.
    pub fn load(&self, p: Value, off: u32, n: u32, signed: bool) -> Value {
        let p = match p {
            Value::Pointer(p) => p,
            p if p.is_whole() => self.bad_for_us("invalid constant expression"),
            p => self.not_whole(p),
        };
        let (at, n) = ((p.at as usize).wrapping_add(off as usize), n as usize);
        let found = self.find(p.to, at, n);
        if let Some(pointer) = found.pointer.filter(|_| n == self.word()) {
            return Value::Pointer(pointer);
        }
        if at.checked_add(n).is_none_or(|end| end > found.bytes.len()) {
            self.bad("memory access is out of bounds in a constant");
        }
        if found.has_pointer {
            return self.load_piece(p.to, at, n, found.unset);
        }
        let mut word = [0; 8];
        word[..n].copy_from_slice(&found.bytes[at..at + n]);
        let kind = n.trailing_zeros() as u8 | (signed as u8) << 2;
        Value::Number { v: wrap(i64::from_le_bytes(word), kind), unset: found.unset }
    }
    /// The word at `p + off`.
    pub fn load_word(&self, p: Value, off: u32) -> Value {
        self.load(p, off, self.g.pw, false)
    }
    /// The scalar of type `ty` and kind `kind` at `p + off`. A `MaybeUninit` may be a piece of a pointer, a number not.
    #[inline]
    pub fn load_scalar(&self, p: Value, off: u32, ty: Ty, kind: u8) -> Value {
        let v = self.load(p, off, 1 << (kind & 3), kind & 4 != 0);
        if matches!(v, Value::Piece(..)) && ty.is_prim() {
            self.not_whole(v);
        }
        v
    }
    /// The two words of an `i128` or the like at `p`.
    pub fn load_wide(&self, p: Value) -> u128 {
        let word = |off| self.load(p, off, 8, false).bits() as u64 as u128;
        word(0) | word(8) << 64
    }
    /// The `n` bytes at `at`, some of which belong to a pointer: all of them have to, to the same one, and in order.
    #[cold]
    fn load_piece(&self, to: Target, at: usize, n: usize, unset: u8) -> Value {
        let word = self.word();
        let byte = |at: usize| match to.get() {
            Leads::Object(o) => {
                let relocs = &self.g.ob(o as usize).relocs;
                let r = relocs.get(relocs.partition_point(|r| r.0 as usize + word <= at))?;
                let number = at.checked_sub(r.0 as usize)?;
                Some((to_object(r), number as u8))
            }
            Leads::Own(i) => self.memory[i].piece(at, word),
        };
        let first = byte(at).filter(|(p, first)| {
            let is_next = |x: (Pointer, u8), i: usize| x.0.is_same(*p) && x.1 == first + i as u8;
            unset == 0 && (1..n).all(|i| byte(at + i).is_some_and(|x| is_next(x, i)))
        });
        match first {
            Some((p, first)) => Value::Piece(p, first),
            None => self.bad("unable to read parts of a pointer from memory"),
        }
    }
    /// The variant of the enum of type `ty` at `p`.
    pub fn variant(&self, p: Value, ty: Ty) -> VariantId {
        let is = self.g.variant_of(ty, |off, kind| {
            let tag = self.load(p, off, 1 << (kind & 3), kind & 4 != 0);
            if !tag.is_whole() {
                self.not_whole(tag);
            }
            tag.as_number()
        });
        is.unwrap_or_else(|| self.bad("an enum without a valid variant is used in a constant"))
    }

    /// The memory at `p + off` to write `n` bytes to, and where in it. What is there is no pointer any more.
    fn room(&mut self, p: Value, off: u32, n: usize) -> (&mut Block, usize) {
        let p = match p {
            Value::Pointer(p) => p,
            p if p.is_whole() => self.bad_for_us("invalid constant expression"),
            p => self.not_whole(p),
        };
        if p.is_fixed {
            self.bad("writing through a pointer that was derived from a shared (immutable) reference");
        }
        let Leads::Own(i) = p.to.get() else {
            self.bad("modifying a static's initial value from another static's initializer")
        };
        if i >= self.memory.len() {
            self.bad("a dangling pointer is used in a constant");
        }
        let at = (p.at as usize).wrapping_add(off as usize);
        if at.checked_add(n).is_none_or(|end| end > self.memory[i].bytes.len()) {
            self.bad("memory access is out of bounds in a constant");
        }
        let word = self.word();
        let m = &mut self.memory[i];
        if m.has_pieces() || !m.pointers_in(at, n, word).is_empty() {
            m.split(at, n, word);
        }
        (m, at)
    }
    pub fn store(&mut self, p: Value, off: u32, n: u32, v: Value) {
        let (word, n) = (self.word(), n as usize);
        let (m, at) = self.room(p, off, n);
        let unset = match v {
            Value::Piece(p, first) => return m.put_piece(at, n, p, first, word),
            Value::Pointer(_) => 0,
            Value::Number { unset, .. } => unset,
        };
        m.bytes[at..at + n].copy_from_slice(&v.bits().to_le_bytes()[..n]);
        for i in 0..n {
            m.unset[at + i] = unset >> i & 1 != 0;
        }
        if let Value::Pointer(p) = v {
            m.add_pointer(at, p);
        }
    }
    pub fn store_wide(&mut self, p: Value, v: u128) {
        for (off, v) in [(0, v), (8, v >> 64)] {
            self.store(p, off, 8, Value::number(v as i64));
        }
    }
    pub fn zero(&mut self, p: Value, n: usize) {
        let (m, at) = self.room(p, 0, n);
        m.bytes[at..at + n].fill(0);
        m.unset[at..at + n].fill(false);
    }
    /// Copies a value of type `ty` to `n` places, one after the other.
    pub fn copy(&mut self, mut to: Value, from: Value, ty: Ty, n: u32) {
        let layout = self.g.layout(ty);
        let (size, word) = (layout.size, self.g.pw);
        let whole = (size > LARGE && n != 0).then(|| self.without_pointers(from, size as usize));
        if let Some((bytes, unset)) = whole.flatten() {
            for _ in 0..n {
                let (block, at) = self.room(to, 0, bytes.len());
                block.bytes[at..at + bytes.len()].copy_from_slice(&bytes);
                block.unset[at..at + bytes.len()].copy_from_slice(&unset);
                to = to.moved(size as i64);
            }
            return;
        }
        let mut parts = vec![];
        let mut off = 0;
        while off < size {
            let is_word = size - off >= word
                && (layout.align() >= word && !self.has_part(from, off) || self.has_pointer(from, off));
            let n = if is_word { word } else { 1 };
            parts.push((off, n, self.load(from, off, n, false)));
            off += n;
        }
        for _ in 0..n {
            for &(off, n, v) in &parts {
                self.store(to, off, n, v);
            }
            to = to.moved(size as i64);
        }
    }
    /// `n` bytes from `p` on, and which of them nobody has set, if there is no pointer among them.
    fn without_pointers(&mut self, p: Value, n: usize) -> Option<(Vec<u8>, Vec<bool>)> {
        // The ends tell whether it may be read at all.
        for end in [0, n as u32 - 1] {
            self.load(p, end, 1, false);
        }
        let Value::Pointer(p) = p else { return None };
        let (range, word) = (p.at as usize..p.at as usize + n, self.word());
        match p.to.get() {
            Leads::Object(o) => {
                let of = self.object(o);
                let first = of.relocs.partition_point(|r| r.0 as usize + word <= range.start);
                let has_pointer = of.relocs.get(first).is_some_and(|r| (r.0 as usize) < range.end);
                let is_plain = !has_pointer && of.unset.is_empty();
                is_plain.then(|| Some((of.bytes.get(range)?.to_vec(), vec![false; n])))?
            }
            Leads::Own(i) => {
                let of = self.memory.get(i)?;
                let has_pointer = !of.pointers_in(range.start, n, word).is_empty();
                let has_piece = of.has_pieces() && !of.pieces_in(range.start, n).is_empty();
                let is_plain = !has_pointer && !has_piece;
                is_plain.then(|| Some((of.bytes.get(range.clone())?.to_vec(), of.unset.get(range)?.to_vec())))?
            }
        }
    }
    /// Is there a pointer in the word at `p + off` of which only some bytes are in it?
    fn has_part(&self, p: Value, off: u32) -> bool {
        let (Value::Pointer(p) | Value::Piece(p, _)) = p else {
            return false;
        };
        let (at, word) = (p.at as usize + off as usize, self.word());
        match p.to.get() {
            Leads::Object(o) => {
                let relocs = &self.g.ob(o as usize).relocs;
                let all = &relocs[relocs.partition_point(|r| r.0 as usize + word <= at)..];
                let mut all = all.iter().take_while(|r| (r.0 as usize) < at + word);
                all.any(|r| r.0 as usize != at)
            }
            Leads::Own(i) => self.memory.get(i).is_some_and(|m| {
                m.has_pieces() && !m.pieces_in(at, word).is_empty()
                    || m.pointers[m.pointers_in(at, word, word)].iter().any(|r| r.0 as usize != at)
            }),
        }
    }
    /// Is there a pointer at `p + off`? Of a type with less alignment than that.
    fn has_pointer(&self, p: Value, off: u32) -> bool {
        let (Value::Pointer(p) | Value::Piece(p, _)) = p else {
            return false;
        };
        let at = p.at as usize + off as usize;
        match p.to.get() {
            Leads::Object(o) => self.object(o).reloc(at).is_some(),
            Leads::Own(i) => self.memory.get(i).is_some_and(|m| m.pointer_at(at).is_some()),
        }
    }

    /// How many bytes there are; `None` if that is not known.
    #[cold]
    fn extent(&self, to: Target) -> Option<u64> {
        let Leads::Object(o) = to.get() else {
            let m = self.block(to)?;
            return (m.allocated != Allocated::Gone).then_some(m.bytes.len() as u64);
        };
        let ob = self.g.ob(o as usize);
        // A static may not have its value yet.
        let Some(own) = ob.own else {
            return Some(ob.bytes.len() as u64);
        };
        let c = &self.g.consts[own];
        (c.import.is_none()).then(|| self.g.layout(c.ty.peek()).size as u64)
    }
    pub fn align_of(&self, to: Target) -> u32 {
        match to.get() {
            Leads::Object(o) => self.g.ob(o as usize).align,
            Leads::Own(_) => self.block(to).map_or(0, |m| m.align),
        }
    }
    /// `p` is compared with the number `n`: fails unless it is certain that they differ, whatever the address of the
    /// target is.
    #[cold]
    pub fn not_at(&self, p: Pointer, n: i64) {
        let at = p.at.wrapping_sub(n);
        let align = self.align_of(p.to).max(1) as i64;
        if at & (align - 1) != 0 || self.extent(p.to).is_none_or(|size| at >= 0 && at as u64 <= size) {
            return;
        }
        self.bad("null-ness of this pointer cannot be determined in const context");
    }
    /// `p.offset(n)`, for elements of this size, must stay within the target, or just behind it.
    #[cold]
    pub fn check_offset(&self, p: Value, n: i64, size: i64) {
        let Some(by) = n.checked_mul(size).filter(|by| self.g.pw == 8 || *by as i32 as i64 == *by) else {
            self.offset_overflows()
        };
        if by == 0 {
            return;
        }
        let no = |why: String| -> ! {
            self.bad(format!(
                "in-bounds pointer arithmetic failed: attempting to offset pointer by {by} bytes, but got {why}"
            ))
        };
        let Value::Pointer(p) = p else {
            no(format!("{:#x}, which is a dangling pointer (it has no provenance)", p.bits()))
        };
        let Some(size) = self.extent(p.to) else { return };
        let is_in = |at: i64| at >= 0 && at as u64 <= size;
        if !is_in(p.at) || !p.at.checked_add(by).is_some_and(is_in) {
            no(format!("a pointer to byte {} of an allocation of {size}", p.at));
        }
    }
    pub fn offset_overflows(&self) -> ! {
        self.bad("overflowing pointer arithmetic: the total offset in bytes does not fit in an `isize`")
    }
}
/// The pointer that an address in an object is.
fn to_object(r: &(u32, u32, u32)) -> Pointer {
    Pointer { at: r.2 as i64, ..Pointer::start_of(Target::object(r.1)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORD: usize = 8;

    fn block_with(p: Pointer, at: usize) -> Block {
        let mut block = Block::new(24, 8);
        block.add_pointer(at, p);
        block
    }
    #[test]
    fn a_pointer_whose_bytes_are_copied_is_whole_again() {
        let p = Pointer { at: 5, ..Pointer::start_of(Target::object(3)) };
        let mut block = Block::new(24, 8);
        for i in (0..WORD).rev() {
            assert!(block.pointer_at(8).is_none());
            block.put_piece(8 + i, 1, p, i as u8, WORD);
        }
        assert!(block.pointer_at(8).is_some_and(|q| q.is_same(p)) && !block.has_pieces());
        assert!(block.pointer_at(9).is_none() && !block.unset[8..16].contains(&true));
    }
    #[test]
    fn what_is_written_into_a_pointer_leaves_pieces_of_it() {
        let p = Pointer::start_of(Target::own(0));
        let mut block = block_with(p, 8);
        assert!(block.pointers_in(0, 8, WORD).is_empty() && block.pointers_in(16, 8, WORD).is_empty());
        assert_eq!(block.pointers_in(15, 1, WORD), 0..1);
        block.split(10, 2, WORD);
        assert!(block.pointer_at(8).is_none() && block.piece(10, WORD).is_none());
        assert!(block.piece(12, WORD).is_some_and(|(q, number)| q.is_same(p) && number == 4));
        assert_eq!(block.pieces_in(8, 8).len(), 6);
    }
    #[test]
    fn targets_are_packed_and_read_again() {
        assert_eq!(Target::own(0).get(), Leads::Own(0));
        assert_eq!(Target::object(0).get(), Leads::Object(0));
        assert!(Target::own(7).rank() < Target::object(0).rank());
    }
}
