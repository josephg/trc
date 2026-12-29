//! The instructions of `core/lower` as those of the compiler: the same bits, so no list is made a second time.
use super::*;

/// Instructions and locals as the compiler has them.
pub(super) struct InToday;
impl li::Shape for InToday {
    type Inst = Inst;
    type Local = Local;
}
impl From<li::Inst> for Inst {
    #[inline]
    fn from(i: li::Inst) -> Inst {
        Inst {
            op: OpByte::from_bits(i.op.0 as u32),
            uses: i.uses,
            x: Mode::of_bits(i.x),
            ty: back(i.ty),
            a: i.a,
            b: i.b,
        }
    }
}
impl From<Inst> for li::Inst {
    #[inline]
    fn from(i: Inst) -> li::Inst {
        li::Inst {
            op: li::OpByte(i.op.bits()),
            uses: i.uses,
            x: i.x.bits(),
            ty: out(i.ty),
            a: i.a,
            b: i.b,
        }
    }
}
impl From<li::Local> for Local {
    #[inline]
    fn from(l: li::Local) -> Local {
        Local {
            ty: back(l.ty),
            start: l.start,
            end: l.end,
            weight: l.weight,
            call_s: l.call_s,
            call_e: l.call_e,
            last_mod: l.last_mod,
            loopid: l.loopid,
            depth: l.depth,
            flags: l.flags,
            starts: Starts::of_bits(l.starts),
            // Taken away again by `taken`.
            gap: [l.held],
        }
    }
}
impl From<Local> for li::Local {
    #[inline]
    fn from(l: Local) -> li::Local {
        li::Local {
            ty: out(l.ty),
            start: l.start,
            end: l.end,
            weight: l.weight,
            call_s: l.call_s,
            call_e: l.call_e,
            last_mod: l.last_mod,
            loopid: l.loopid,
            depth: l.depth,
            flags: l.flags,
            starts: l.starts.bits(),
            held: l.gap[0],
        }
    }
}
/// What `core/lower` has written goes into today's body. Lists change hands; those of `b` serve for the next one.
pub(super) fn taken(g: &G, b: &mut Body, x: &mut li::Body<InToday>) {
    use std::mem::swap;
    let ty = back;
    swap(&mut b.insts, &mut x.insts);
    swap(&mut b.extra, &mut x.extra);
    swap(&mut b.locals, &mut x.locals);
    b.locals.iter_mut().for_each(|l| l.gap = [0]);
    b.labels.clear();
    b.labels.extend(x.labels.iter().map(|refs| Lab { refs: *refs, alias: 0 }));
    b.loops.clear();
    b.loops
        .extend(x.loops.iter().map(|l| LoopRange { start: l.start, end: l.end, calls: l.calls }));
    swap(&mut b.bigs, &mut x.bigs);
    swap(&mut b.params, &mut x.params);
    swap(&mut b.bigcross, &mut x.far);
    b.gcalls = x.gcalls.iter().map(|c| (CallableBits::of_bits(c.0), c.1, c.2)).collect();
    b.gargs = x.gargs.iter().map(|t| ty(*t)).collect();
    // A fn with `#[track_caller]` that is called as a parameter sees the method of the trait, see `tell_method`.
    let (insts, gcalls, gargs) = (&b.insts, &b.gcalls, &b.gargs);
    let as_method = |i: u32| {
        let i = &insts[i as usize];
        let (what, first, count) = gcalls[(i.a & GENF != 0).then_some((i.a & !GENF) as usize)?];
        let args = &gargs[first as usize..][..count as usize];
        (what == FCALL).then_some(())?;
        Some(g.place_of_method(*args.first()?, CallBy::of_tag(*args.get(2)?)?))
    };
    // Only of a call does the first operand say what is called.
    let told = x
        .told
        .iter()
        .map(|at| match (at.kind == pn::MAY).then(|| as_method(at.inst)).flatten() {
            Some(tok) => At { i: at.inst, tok, kind: pn::MAY | crate::places::HERE },
            // Tokens of macros are only there while the body is read, but instances are made later.
            None => At { i: at.inst, tok: g.callpos(at.token), kind: at.kind },
        });
    b.at = told.collect();
    b.notes.lines.clear();
    for (inst, token) in &x.lines {
        if let Some(spot) = g.spot(*token) {
            crate::lines::note(&mut b.notes.lines, *inst as usize, spot, 0);
        }
    }
    swap(&mut b.due, &mut x.due);
    b.nodes = x
        .nodes
        .iter()
        .map(|n| Node { ty: ty(n.ty), p: n.at.0, off: n.offset, x: n.x, b: n.b, up: n.up })
        .collect();
    b.paths = x
        .paths
        .iter()
        .map(|p| Path { par: p.parent, fld: p.field, ty: ty(p.ty) })
        .collect();
    b.sret = x.result_at.map_or(NOREF, |r| r.0);
    b.ret = ty(x.ret);
    (b.ncalls, b.ndrops, b.max_args, b.unsorted) = (x.calls, x.drops, x.most_args, x.unsorted);
}
