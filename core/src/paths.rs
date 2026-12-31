//! Which parameters of a type its text lets lack a size.
use super::*;

impl G {
    /// What the bounds in `at` (from, to: 0 for the end of the list in `<>`, `u32::MAX` for a body) say of the
    /// parameters `l`: which are `?Sized`, which `Sized`.
    pub fn relaxed_in(&self, l: &[u32], at: &[(u32, u32)], r: &mut u64, szd: &mut u64) {
        let g = self;
        for (mut q, end) in at.iter().copied() {
            if q == 0 {
                continue;
            }
            let (q0, end) = (q, if end == 0 { g.skip_angles(q) } else { end });
            let mut on = None;
            while q < end {
                let t = g.tok(q);
                match t.kind() {
                    k::LC | k::SEMI | k::EOF if end == u32::MAX => break,
                    k::IDENT | k::KW if g.tok(q + 1) == k::COLON => on = l.iter().position(|n| *n == t.payload()),
                    k::COMMA => on = None,
                    k::LT | k::SHL if q > q0 => {
                        q = g.skip_angles(q);
                        continue;
                    }
                    k::LP | k::LB | k::LC => q += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(q) => {
                        if t == odd::QUEST {
                            q = unasked(g, q);
                        }
                        if let Some(i) = on {
                            if i < 64 {
                                *r |= 1 << i;
                            }
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => {
                        if let Some(i) = on {
                            if i < 64 {
                                *szd |= 1 << i;
                            }
                        }
                    }
                    _ => {}
                }
                q += 1;
            }
        }
    }
}
