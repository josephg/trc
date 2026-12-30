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
}
