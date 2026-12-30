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
    #[inline]
    pub(super) fn use_local(&mut self, l: usize) {
        let p = self.pos();
        let depth = self.loopstack.len();
        let nc = self.b.ncalls;
        let x = &mut self.room.b.locals[l];
        x.end = p;
        x.call_e = nc;
        x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
        if depth > x.depth as usize {
            x.loopid = self.room.loopstack[x.depth as usize];
        }
    }
    fn cross_local(&self, i: u32) -> u32 {
        let l = self.b.insts[i as usize].crossing_local(i as usize, &self.b.bigcross);
        l.expect("a value that lives in a local")
    }
    /// A panic here reads local `l`.
    pub(crate) fn stays(&mut self, l: u32) {
        self.use_local(l as usize);
        self.b.locals[l as usize].call_s = u32::MAX;
    }

    // ------------------------------------------------------------ values

    // ------------------------------------------------------------ operators
}
