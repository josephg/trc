//! `Dst: TransmuteFrom<Src, ASSUME>`, which the compiler answers itself: may each value of `Src` be read as one of
//! `Dst`? As rustc's `rustc_transmute`.
use crate::glob::*;

/// What a byte of a value may be.
#[derive(Clone, Copy, PartialEq)]
enum B {
    /// These, or if `.1` not set.
    Set([u64; 4], bool),
    /// Byte `.1` of a reference of this type.
    Ref(Ty, u32),
}
const ALL: [u64; 4] = [u64::MAX; 4];
const UNSET: B = B::Set(ALL, true);
/// More ways than this to fill a value are not looked at.
const MOST: usize = 4096;
#[derive(Clone, Copy)]
struct Assume {
    align: bool,
    safe: bool,
    valid: bool,
}

fn one(b: u8) -> [u64; 4] {
    let mut s = [0; 4];
    s[b as usize >> 6] = 1 << (b & 63);
    s
}
fn range(a: u8, b: u8) -> [u64; 4] {
    let mut s = [0; 4];
    for i in a..=b {
        s[i as usize >> 6] |= 1 << (i & 63);
    }
    s
}

impl G {
    /// `args`: `Dst`, `Src`, `ASSUME`, all known.
    #[cold]
    pub fn transmutes(&self, args: Ty) -> bool {
        let l = self.tuple_of(args);
        let [dst, src, how] = l[..] else { return false };
        let Some(Tk::Val(_, l)) = self.itself(how) else {
            return false;
        };
        let l = self.tuple_of(Ty::of_bits(l as u32));
        // The constant may be of a type other than `Assume`, which is an error of its own.
        if l.len() != 4 {
            return false;
        }
        let is = |i: usize| self.num(l[i]) != 0;
        self.reads_as(src, dst, Assume { align: is(0), safe: is(2), valid: is(3) }, &mut vec![])
    }
    fn reads_as(&self, src: Ty, dst: Ty, how: Assume, seen: &mut Vec<(Ty, Ty)>) -> bool {
        if seen.contains(&(src, dst)) {
            return true;
        }
        seen.push((src, dst));
        if !how.safe && self.invariants(dst) {
            return false;
        }
        let (Some(s), Some(d)) = (self.ways(src), self.ways(dst)) else {
            return false;
        };
        // A type without values can be anything.
        let on: Vec<usize> = (0..d.len()).collect();
        if how.valid {
            s.is_empty() || s.iter().any(|w| self.covers(w, 0, &d, on.clone(), how, seen))
        } else {
            s.iter().all(|w| self.covers(w, 0, &d, on.clone(), how, seen))
        }
    }
    /// Is each value (if validity is assumed: one) that `w` describes, from byte `i` on, described by one of the `on`
    /// of `d`, which fit so far?
    fn covers(&self, w: &[B], i: usize, d: &[Vec<B>], on: Vec<usize>, how: Assume, seen: &mut Vec<(Ty, Ty)>) -> bool {
        if on.is_empty() {
            return false;
        }
        if on.iter().any(|&k| d[k].len() == i) {
            return true;
        }
        let next = |fits: &dyn Fn(B) -> bool| on.iter().copied().filter(|&k| fits(d[k][i])).collect::<Vec<_>>();
        // What lies behind the source is not set, whatever is assumed.
        let Some(&b) = w.get(i) else {
            return self.covers(w, i + 1, d, next(&|b| matches!(b, B::Set(_, true))), how, seen);
        };
        match b {
            B::Set(s, un) => {
                if un {
                    let r = self.covers(w, i + 1, d, next(&|b| matches!(b, B::Set(_, true))), how, seen);
                    if r == how.valid {
                        return r;
                    }
                }
                let (mut done, mut some) = (vec![], false);
                for v in 0..=255u8 {
                    if s[v as usize >> 6] >> (v & 63) & 1 == 0 {
                        continue;
                    }
                    let l = next(&|b| matches!(b, B::Set(s, _) if s[v as usize >> 6] >> (v & 63) & 1 != 0));
                    if done.contains(&l) {
                        continue;
                    }
                    let r = self.covers(w, i + 1, d, l.clone(), how, seen);
                    if r == how.valid {
                        return r;
                    }
                    some = true;
                    done.push(l);
                }
                (un || some) && !how.valid
            }
            B::Ref(t, 0) => {
                let l: Vec<usize> = on
                    .iter()
                    .copied()
                    .filter(|&k| matches!(d[k][i], B::Ref(u, 0) if self.ref_as(t, u, how, seen)))
                    .collect();
                self.covers(w, i + self.pw as usize, d, l, how, seen)
            }
            B::Ref(..) => false,
        }
    }
    fn ref_as(&self, t: Ty, u: Ty, how: Assume, seen: &mut Vec<(Ty, Ty)>) -> bool {
        let ((a, s), (b, d)) = (self.deref(t), self.deref(u));
        if a == REF && b == MUTREF {
            return false;
        }
        let (x, y) = (self.layout(s), self.layout(d));
        // Behind `&` nothing may change.
        if b == REF && self.cells(d) {
            return false;
        }
        (how.align || x.lg >= y.lg)
            && x.size >= y.size
            && self.reads_as(s, d, how, seen)
            && (b == REF || self.reads_as(d, s, how, seen))
    }
    /// May the library that made the type rely on more than what the compiler knows of its values? That is so of all
    /// structs, enums and unions.
    fn invariants(&self, t: Ty) -> bool {
        if mods(t) != 0 {
            return false;
        }
        match self.look(t) {
            Tk::Array(e, _) => self.invariants(e),
            Tk::Tuple(..) => self.all_fields(t).iter().any(|f| self.invariants(f.2)),
            _ => self.adt(t).is_some(),
        }
    }
    /// Each way to fill the bytes of a value of type `t`; none if that cannot be said.
    fn ways(&self, t: Ty) -> Option<Vec<Vec<B>>> {
        if mods(t) != 0 {
            let (k, to) = self.deref(t);
            return if k > MUTREF || self.is_fat(t) || self.no_size(to) {
                None
            } else {
                Some(vec![(0..self.pw).map(|i| B::Ref(t, i)).collect()])
            };
        }
        let any = B::Set(ALL, false);
        match t {
            t::UNIT => return Some(vec![vec![]]),
            t::NEVER => return Some(vec![]),
            t::BOOL => return Some(vec![vec![B::Set(range(0, 1), false)]]),
            t::CHAR => {
                let (z, b) = (B::Set(one(0), false), |a, b| B::Set(range(a, b), false));
                return Some(vec![
                    vec![any, b(0, 0xD7), z, z],
                    vec![any, b(0xE0, 0xFF), z, z],
                    vec![any, any, b(1, 0x10), z],
                ]);
            }
            t::STR => return None,
            _ if t.is_prim() => return Some(vec![vec![any; self.layout(t).size as usize]]),
            _ => {}
        }
        let (size, blank) = (self.layout(t).size as usize, |n: usize| vec![vec![UNSET; n]]);
        // Puts each way to fill a part at its place in each way so far.
        let put = |l: Vec<Vec<B>>, t: Ty, at: usize| -> Option<Vec<Vec<B>>> {
            let w = self.ways(t)?;
            if l.len() * w.len() > MOST {
                return None;
            }
            Some(
                l.iter()
                    .flat_map(|x| {
                        w.iter().map(move |y| {
                            let mut x = x.clone();
                            x[at..at + y.len()].copy_from_slice(y);
                            x
                        })
                    })
                    .collect(),
            )
        };
        if size > 1 << 16 {
            return None;
        }
        match self.look(t) {
            Tk::Array(e, n) => {
                let z = self.layout(e).size as usize;
                let mut l = blank(size);
                for i in 0..n.or_many() as usize {
                    l = put(l, e, i * z)?;
                }
                return Some(l);
            }
            Tk::Tuple(..) | Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) => {}
            _ => return None,
        }
        let fields = self.all_fields(t);
        if self.is_union(t) {
            let mut l = vec![];
            for f in fields {
                l.extend(put(blank(size), f.2, self.field_off(t, f.1) as usize)?);
            }
            return Some(l);
        }
        let vs: Vec<Option<VariantId>> = match self.adt(t) {
            Some(a) if a.is_enum() => a.variants.run(a.nvariants).map(Some).collect(),
            _ => vec![None],
        };
        let mut all = vec![];
        for v in vs {
            let mut l = blank(size);
            for f in fields.iter().filter(|f| f.0 == v) {
                l = put(l, f.2, self.field_off(t, f.1) as usize)?;
            }
            if let Some(v) = v {
                if let Some((o, k, x, wide)) = self.says(t, v) {
                    let n = if wide.is_some() { 16 } else { 1usize << (k & 3) };
                    for w in &mut l {
                        for i in 0..n {
                            w[o as usize + i] =
                                B::Set(one((if i < 8 { x } else { wide.unwrap() } >> (i % 8 * 8)) as u8), false);
                        }
                    }
                }
            }
            all.extend(l);
            if all.len() > MOST {
                return None;
            }
        }
        Some(all)
    }
}
