//! What `core/lower` has written, as a body of the compiler: the lists change hands.
use super::*;

/// What `core/lower` has written goes into today's body. Lists change hands; those of `b` serve for the next one.
pub(super) fn taken(g: &G, b: &mut Body, x: &mut li::Body) {
    use std::mem::swap;
        swap(&mut b.insts, &mut x.insts);
    swap(&mut b.extra, &mut x.extra);
    swap(&mut b.locals, &mut x.locals);
    b.locals.iter_mut().for_each(|l| l.held = 0);
    swap(&mut b.labels, &mut x.labels);
    swap(&mut b.loops, &mut x.loops);
    swap(&mut b.bigs, &mut x.bigs);
    swap(&mut b.params, &mut x.params);
    swap(&mut b.bigcross, &mut x.far);
    b.gcalls = x.gcalls.iter().map(|c| (CallableBits::of_bits(c.0), c.1, c.2)).collect();
    swap(&mut b.gargs, &mut x.gargs);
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
    for at in &mut x.told {
        match (at.kind == pn::MAY).then(|| as_method(at.i)).flatten() {
            Some(tok) => (at.tok, at.kind) = (tok, pn::MAY | HERE),
            // Tokens of macros are only there while the body is read, but instances are made later.
            None => at.tok = g.callpos(at.tok),
        }
    }
    swap(&mut b.at, &mut x.told);
    b.notes.lines.clear();
    for (inst, token) in &x.lines {
        if let Some(spot) = g.spot(*token) {
            crate::lines::note(&mut b.notes.lines, *inst as usize, spot, 0);
        }
    }
    swap(&mut b.due, &mut x.due);
    swap(&mut b.nodes, &mut x.nodes);
    swap(&mut b.paths, &mut x.paths);
    b.sret = x.result_at.map_or(NOREF, |r| r.0);
    b.ret = x.ret;
    (b.ncalls, b.ndrops, b.max_args, b.unsorted) = (x.calls, x.drops, x.most_args, x.unsorted);
}
