//! The code of a body: locals, loads and stores, branches, and where a value lies. What types these have is decided
//! elsewhere.
use super::*;

impl<'g> Fx<'g> {

    // ------------------------------------------------------------ IR building
    #[inline]
    pub fn pos(&self) -> u32 {
        self.b.insts.len() as u32
    }
    pub fn imm(&mut self, v: i64) -> Ref {
        if (-(1 << 28)..1 << 28).contains(&v) {
            mk(IMM, v as u32 & 0x1fff_ffff)
        } else {
            self.b.bigs.push(v);
            mk(BIG, self.b.bigs.len() as u32 - 1)
        }
    }
    pub(super) fn newlocal(&mut self, ty: Ty, flags: u8) -> u32 {
        let l = self.b.locals.len() as u32;
        let p = self.pos();
        self.room.b.locals.push(Local {
            ty,
            start: p,
            end: 0,
            weight: 0,
            call_s: self.room.b.ncalls,
            call_e: self.room.b.ncalls,
            last_mod: 0,
            loopid: 0,
            depth: self.room.loopstack.len() as u8,
            flags,
            starts: Starts::UNASKED,
            gap: [0],
        });
        l
    }

    // ------------------------------------------------------------ values

    // ------------------------------------------------------------ operators
}
