//! Blocks, statements and `let`, and which names are there until where.
use super::*;

impl<'g> Fx<'g> {
    pub fn pop_scope(&mut self, mark: usize) {
        while self.undo.len() > mark {
            let (s, o) = self.undo.pop().unwrap();
            self.scope[s as usize] = o;
        }
    }

    // ---- blocks and statements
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
