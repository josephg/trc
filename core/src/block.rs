//! Blocks, statements and `let`, and which names are there until where.
use super::*;

impl<'g> Fx<'g> {
    pub fn pop_scope(&mut self, mark: usize) {
        if self.coro.out != Ty::NONE {
            self.scope_ends(mark);
        }
        while self.undo.len() > mark {
            let (s, o) = self.undo.pop().unwrap();
            self.scope[s as usize] = o;
        }
    }
    /// The place `p` is a temporary for the value of the expression that ends before the cursor.
    #[cold]
    pub(crate) fn name_temp(&mut self, p: Ref) {
        if matches!(rk(p), LOC | ADDR) && self.p < crate::X0 {
            let start = crate::attr::start_of(self.g, self.p);
            let is_base = self.g.tok(start) == k::DOT2;
            self.temps.push((ri(p) as u32, start + is_base as u32));
        }
    }
    /// Where the local that is at `r` got its name, or else `or`.
    #[cold]
    pub(super) fn named_at(&self, r: Ref, or: u32) -> u32 {
        if matches!(rk(r), LOC | ADDR) {
            self.named.iter().rev().find(|n| n.0 as usize == ri(r)).map_or(or, |n| n.1)
        } else {
            or
        }
    }
    /// Where the name of local `i` is.
    pub(crate) fn name_of_local(&self, i: usize) -> Option<u32> {
        self.named.iter().rev().find(|n| n.0 as usize == i).map(|n| n.1)
    }

    // ---- blocks and statements
    #[inline]
    pub(crate) fn block(&mut self, _want: Ty, _dst: Dst) -> E {
        unreachable!()
    }
    /// Is the cursor in a fragment of a macro that begins a statement?
    #[cold]
    /// Before the brackets of a macro's arguments that begin at the cursor.
    pub(crate) fn unwrapped(&self) -> u32 {
        let mut q = self.p;
        while self.g.tok(q - 1).kind() == k::NTO {
            q -= 1;
        }
        q
    }
    /// Is the static just read all that `&raw` takes the address of, also as a fragment? Then it is not used.
    #[cold]
    pub(super) fn raw_static(&self) -> bool {
        let mut q = self.p;
        while self.g.tok(q).kind() == k::NTC {
            q += 1;
        }
        self.rawp < self.p
            && !matches!(self.g.tok(q).kind(), k::DOT | k::LB)
            && !(self.rawp..self.p)
                .any(|q| !matches!(self.g.tok(q).kind(), k::IDENT | k::PATH | k::KW | k::NTO | k::NTC))
    }
}
