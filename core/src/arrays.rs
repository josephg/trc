//! Arrays of constants: `[1, 2, 3, 4]` in a body stores each element. Once all types are known, they become data that
//! is copied as a whole, and if nobody writes to the copy or knows where it is, it is read where the data is.
use crate::{glob::*, ir::*};

/// An array literal of a body: its instructions `a..b`, the first local that is made for it, and where it is built.
#[derive(Clone, Copy)]
pub struct Arr {
    pub a: u32,
    pub b: u32,
    pub l0: u32,
    pub to: Ref,
    pub off: u32,
    pub ty: Ty,
}
/// Arrays of fewer stores stay as they are.
pub const FEW: u32 = 4;

/// Something in memory that a literal is made in: which bytes were set, and the addresses in it.
struct Mem {
    bytes: Vec<u8>,
    set: Vec<bool>,
    relocs: Vec<(u32, u32, u32)>,
}
impl Mem {
    fn new(n: usize) -> Mem {
        Mem { bytes: vec![0; n], set: vec![false; n], relocs: vec![] }
    }
    fn put(&mut self, at: usize, v: &[u8], pw: usize) -> Option<()> {
        self.bytes.get_mut(at..at + v.len())?.copy_from_slice(v);
        let set = &mut self.set[at..at + v.len()];
        // Only what is written twice can be an address already: a long table has thousands of them.
        let again = set.contains(&true);
        set.fill(true);
        if again && !self.relocs.is_empty() {
            self.relocs.retain(|r| r.0 as usize >= at + v.len() || r.0 as usize + pw <= at);
        }
        Some(())
    }
}

/// Is the layout of `t` known while bodies are still checked? Not if there is a closure in it, which may hold an opaque
/// type, or an opaque type itself.
fn sure(g: &G, t: Ty) -> bool {
    if mods(t) != 0 {
        return true;
    }
    match g.tys[t] {
        Tk::Prim | Tk::FnDef(..) | Tk::FnPtr(..) => true,
        Tk::Array(e, _) => sure(g, e),
        Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) | Tk::Tuple(..) => g.parts(t, |t| !sure(g, t)).is_empty(),
        _ => false,
    }
}

/// Reads instructions `x.a..x.b`: the data of the literal, if there is nothing else in them.
fn data(g: &G, b: &Body, x: &Arr, size: usize) -> Option<Mem> {
    let (lt, pw) = (&b.ltres[..], g.pw as usize);
    // The literal itself is the first; the others are locals made for parts of it.
    let mut mems: Vec<(Ref, Mem)> = vec![(x.to, Mem::new(size))];
    let mut at: Vec<(usize, u32)> = vec![(usize::MAX, 0); (x.b - x.a) as usize];
    let known = |t: Ty| {
        let t = res(g, lt, t);
        (!t.is_local() && !g.hasp(t) && sure(g, t)).then_some(t)
    };
    for n in x.a..x.b {
        let i = b.insts[n as usize];
        // The place that `r` + `o` is.
        let place = |mems: &mut Vec<(Ref, Mem)>, r: Ref, o: u32| -> Option<(usize, u32)> {
            if r == x.to {
                return Some((0, o.wrapping_sub(x.off)));
            }
            if rk(r) == TMP {
                let (m, p) = *at.get(ri(r).wrapping_sub(x.a as usize))?;
                return (m != usize::MAX).then_some((m, p.wrapping_add(o)));
            }
            if rk(r) != ADDR || (ri(r) as u32) < x.l0 {
                return None;
            }
            if let Some(m) = mems.iter().position(|m| m.0 == r) {
                return Some((m, o));
            }
            let l = b.locals[ri(r)];
            if l.ty == Ty::NONE || l.flags & (PAIR | DFLAG) != 0 || mems.len() > 8 {
                return None;
            }
            let n = g.layout(known(l.ty)?).size;
            if n as usize > size {
                return None;
            }
            mems.push((r, Mem::new(n as usize)));
            Some((mems.len() - 1, o))
        };
        match i.op {
            op::NOP if i.x != DEADB => {}
            op::FCONST => {}
            op::FIELD => {
                let t = known(i.ty)?;
                at[(n - x.a) as usize] = place(&mut mems, i.a, g.field_off(t, i.b) as u32)?;
            }
            op::PADD => at[(n - x.a) as usize] = place(&mut mems, i.a, i.b)?,
            op::ELEM => {
                let k = b.cval(i.b)? as u32;
                let s = g.layout(known(i.ty)?).size;
                at[(n - x.a) as usize] = place(&mut mems, i.a, s.wrapping_mul(k))?;
            }
            op::STORE => {
                let l = g.layout(known(i.ty)?);
                if l.kind == 0 {
                    return None;
                }
                let (m, o) = place(&mut mems, i.a, i.x as u32)?;
                if rk(i.b) == OBJ {
                    if l.size as usize != pw {
                        return None;
                    }
                    mems[m].1.put(o as usize, &[0; 8][..pw], pw)?;
                    mems[m].1.relocs.push((o, ri(i.b) as u32, 0));
                    continue;
                }
                let v = match rk(i.b) {
                    TMP => {
                        let f = b.insts[ri(i.b)];
                        if f.op != op::FCONST {
                            return None;
                        }
                        b.cval(if l.kind == KF32 { f.b } else { f.a })?
                    }
                    _ => b.cval(i.b)?,
                };
                if l.size > 8 {
                    return None;
                }
                mems[m].1.put(o as usize, &v.to_le_bytes()[..l.size as usize], pw)?;
            }
            op::COPY => {
                let e = &b.extra[i.a as usize..i.a as usize + 4];
                let n = g.layout(known(i.ty)?).size as usize;
                let (s, so) = place(&mut mems, e[2], e[3])?;
                let (d, o) = place(&mut mems, e[0], e[1])?;
                let (so, o) = (so as usize, o as usize);
                if s == d || so + n > mems[s].1.bytes.len() || o + n > mems[d].1.bytes.len() {
                    return None;
                }
                let v = mems[s].1.bytes[so..so + n].to_vec();
                let r: Vec<_> = mems[s]
                    .1
                    .relocs
                    .iter()
                    .filter(|r| r.0 as usize >= so && (r.0 as usize) < so + n)
                    .map(|r| ((r.0 as usize - so + o) as u32, r.1, r.2))
                    .collect();
                mems[d].1.put(o, &v, pw)?;
                mems[d].1.relocs.extend(r);
            }
            _ => return None,
        }
    }
    let mut m = mems.swap_remove(0).1;
    m.relocs.sort_unstable();
    // What was not set is a gap between fields, or nothing at all was seen.
    if !m.set.iter().any(|s| *s) {
        return None;
    }
    Some(m)
}

/// `read_there` has a byte for the number of the array.
const MOST: usize = 250;

/// Works on the literals that `Fx` noted in `b`, whose types are all known by now.
#[cold]
#[inline(never)]
pub fn arrays(g: &G, b: &mut Body) {
    let l = std::mem::take(&mut b.arrs);
    let mut whole: Vec<(u32, u32)> = vec![]; // a local that is such an array, and its data
                                             // The outer ones first.
    for x in l.iter().rev() {
        let i = b.insts[x.a as usize];
        if i.op == op::NOP {
            continue;
        }
        let t = res(g, &b.ltres, x.ty);
        if t.is_local() || g.hasp(t) || !sure(g, t) {
            continue;
        }
        let lay = g.layout(t);
        let Some(m) = data(g, b, x, lay.size as usize) else {
            continue;
        };
        let o = g.obj(Obj {
            unset: vec![],
            bytes: m.bytes,
            relocs: m.relocs,
            align: lay.align(),
            cst: true,
            own: None,
            var: false,
            val: true,
        });
        let e = b.extra.len() as u32;
        b.extra.extend([x.to, x.off, mk(OBJ, o), 0]);
        for i in &mut b.insts[x.a as usize..x.b as usize] {
            *i = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };
        }
        b.insts[x.a as usize] = Inst { op: op::COPY, uses: 0, x: 0, ty: t, a: e, b: 0 };
        // `read_there` does nothing for so many, and then each one need not be looked for among all of them.
        if rk(x.to) == ADDR && x.off == 0 && whole.len() <= MOST && !whole.iter().any(|w| w.0 == ri(x.to) as u32) {
            let y = b.locals[ri(x.to)];
            if y.ty != Ty::NONE
                && y.flags & (PAIR | DFLAG) == 0
                && res(g, &b.ltres, y.ty) == t
                && !b.params.iter().any(|p| p & 0x1fff_ffff == ri(x.to) as u32)
            {
                whole.push((ri(x.to) as u32, x.a));
            }
        }
    }
    if !whole.is_empty() {
        read_there(b, &whole);
    }
}
/// Uses the data in place of each local of `whole` that is only read.
fn read_there(b: &mut Body, whole: &[(u32, u32)]) {
    let first = whole.iter().map(|w| w.1).min().unwrap() as usize;
    let mut bad = vec![false; whole.len()];
    // Which local an address is in, + 1.
    let mut from = vec![0u8; b.insts.len()];
    let of = |from: &[u8], r: Ref| match rk(r) {
        _ if r == NOREF => 0,
        TMP => from.get(ri(r)).map_or(0, |x| *x as usize),
        ADDR | LOC => whole.iter().position(|w| w.0 == ri(r) as u32).map_or(0, |i| i + 1),
        _ => 0,
    };
    if whole.len() > MOST {
        return;
    }
    for n in 0..b.insts.len() {
        let i = b.insts[n];
        let mut no = |k: usize| {
            if k != 0 {
                bad[k - 1] = true;
            }
        };
        match i.op {
            op::NOP
            | op::LABEL
            | op::JMP
            | op::INITP
            | op::MOVEP
            | op::VARP
            | op::TRAP
            | op::FENCE
            | op::SIZEOF
            | op::ACONST
            | op::ACADDR
            | op::FNADDR
            | op::THREAD
            | op::FCONST => {}
            op::LOAD | op::ISVAR | op::DISC => {
                if rk(i.a) == LOC {
                    no(of(&from, i.a));
                }
            }
            op::PADD | op::FIELD => {
                let k = of(&from, i.a);
                if rk(i.a) == LOC {
                    no(k);
                }
                from[n] = k as u8;
            }
            op::ELEM => {
                let k = of(&from, i.a);
                if rk(i.a) == LOC {
                    no(k);
                }
                from[n] = k as u8;
                no(of(&from, i.b));
            }
            op::COPY => {
                let e = &b.extra[i.a as usize..];
                if !whole.iter().any(|w| w.1 == n as u32) {
                    no(of(&from, e[0]));
                }
                if rk(e[2]) == LOC {
                    no(of(&from, e[2]));
                }
            }
            op::FILL => {
                let e = &b.extra[i.a as usize..];
                no(of(&from, e[0]));
                no(of(&from, e[2]));
            }
            op::CALL | op::CALLG => {
                let e = &b.extra[i.b as usize..];
                for r in &e[1..2 + (e[0] & NARGS) as usize] {
                    no(of(&from, *r));
                }
            }
            op::SET => {
                no(of(&from, mk(LOC, i.a)));
                no(of(&from, i.b));
            }
            op::BRT | op::BRF => no(of(&from, i.a)),
            op::ACAS => {
                no(of(&from, i.a));
                let e = &b.extra[i.b as usize..];
                no(of(&from, e[0]));
                no(of(&from, e[1]));
            }
            _ => {
                no(of(&from, i.a));
                no(of(&from, i.b));
            }
        }
    }
    // What a panic would drop, or put in its place, has to be in the frame.
    for n in &b.nodes {
        let k = of(&from, n.p);
        if k != 0 {
            bad[k - 1] = true;
        }
    }
    let data: Vec<Ref> = whole.iter().map(|w| b.extra[b.insts[w.1 as usize].a as usize + 2]).collect();
    let new = |r: Ref| {
        if rk(r) == ADDR {
            whole
                .iter()
                .position(|w| w.0 == ri(r) as u32)
                .filter(|k| !bad[*k])
                .map(|k| data[k])
        } else {
            None
        }
    };
    for (k, w) in whole.iter().enumerate() {
        if bad[k] {
            continue;
        }
        b.insts[w.1 as usize] = Inst { op: op::NOP, uses: 0, x: 0, ty: t::UNIT, a: 0, b: 0 };
    }
    for n in first..b.insts.len() {
        let i = b.insts[n];
        match i.op {
            op::LOAD | op::ISVAR | op::DISC | op::PADD | op::FIELD | op::ELEM => {
                if let Some(r) = new(i.a) {
                    b.insts[n].a = r;
                }
            }
            op::COPY => {
                if let Some(r) = new(b.extra[i.a as usize + 2]) {
                    b.extra[i.a as usize + 2] = r;
                }
            }
            _ => {}
        }
    }
    for (k, w) in whole.iter().enumerate() {
        if !bad[k] {
            let l = &mut b.locals[w.0 as usize];
            (l.end, l.weight, l.flags) = (0, 0, 0);
        }
    }
}
