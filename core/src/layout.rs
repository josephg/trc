//! Layouts of `repr(Rust)` types as rustc 1.100 has them (`compiler/rustc_abi/src/layout.rs`), see
//! docs/design/layout.md.
use crate::{attr, glob::*};

/// A scalar in a type with bit patterns that no value has: at `off`, of `1 << lg` bytes, valid from `lo` up to `hi`,
/// which may wrap around.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Niche {
    pub off: u32,
    pub lg: u32, // no padding, which would be different in each image
    pub lo: u64,
    pub hi: u64,
}
/// How an enum says which variant it is, all by number in it. The scalar of `kind` at `off` is `start + (v - from)` for
/// variant `v`, one of the `n` from `from` on; anything else there means `big`. If `big` is `NONE` it is the
/// discriminant. `wide`: 16 bytes are written, of which 8 tell. `one`: there is no tag, it is always this variant.
#[derive(Clone, Copy, Debug)]
pub struct Enc {
    pub off: u32,
    pub kind: u8,
    pub wide: bool,
    pub big: u32,
    pub from: u32,
    pub n: u32,
    pub start: i64,
    pub one: u32,
    // 0, as there is no padding
    pub z: [u8; 2],
}
/// What is known of a type besides its `Layout`. `un`: it has no values.
#[derive(Clone, Copy, Debug)]
pub struct Lx {
    pub niche: Option<Niche>,
    pub un: bool,
    pub enc: Enc,
}
/// An `Lx` in `G::lxs`: every byte has a value, so that images are the same each time. `niche` counts if `some` is not
/// 0.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LxKept {
    some: u32,
    un: u32,
    niche: Niche,
    pub enc: Enc,
}
crate::zeroed! {
    Niche { off lg lo hi }
    Enc { off kind wide big from n start one z }
    LxKept { some un niche enc }
}
const _: () = assert!(
    std::mem::size_of::<Niche>() == 4 + 4 + 8 + 8
        && std::mem::size_of::<Enc>() == 5 * 4 + 1 + 1 + 8 + 2
        && std::mem::size_of::<LxKept>() == 8 + 24 + 32
);
impl Lx {
    pub fn keep(&self) -> LxKept {
        LxKept {
            some: self.niche.is_some() as u32,
            un: self.un as u32,
            niche: self.niche.unwrap_or(Niche { off: 0, lg: 0, lo: 0, hi: 0 }),
            enc: self.enc,
        }
    }
}
impl LxKept {
    pub fn lx(&self) -> Lx {
        Lx { niche: (self.some != 0).then_some(self.niche), un: self.un != 0, enc: self.enc }
    }
}
pub const NOENC: Enc = Enc {
    off: 0,
    kind: 0,
    wide: false,
    big: NONE,
    from: 0,
    n: 0,
    start: 0,
    one: NONE,
    z: [0; 2],
};
pub const PLAIN: Lx = Lx { niche: None, un: false, enc: NOENC };

fn mask(lg: u32) -> u128 {
    u128::MAX >> (128 - (8u32 << lg))
}
impl Niche {
    fn new(off: u32, lg: u32, lo: u128, hi: u128) -> Option<Niche> {
        let n = Niche { off, lg, lo: lo as u64, hi: hi as u64 };
        if n.spare() == 0 {
            None
        } else {
            Some(n)
        }
    }
    /// Of a number of which all values from `lo` to `hi` are allowed, around zero if `hi` is less.
    pub fn within(lg: u32, lo: u128, hi: u128) -> Option<Niche> {
        let m = mask(lg);
        let n = Niche::new(0, lg, lo & m, hi & m)?;
        if (n.wide(n.lo) & m, n.wide(n.hi) & m) == (lo & m, hi & m) {
            Some(n).filter(|_| lg < 4 || (lo & m, hi & m) == (1, m))
        } else {
            None
        }
    }
    /// Of 16 bytes only the lower half is kept: they are tags, whose values are small, or anything but 0.
    fn wide(self, x: u64) -> u128 {
        if self.lg == 4 {
            x as i64 as i128 as u128
        } else {
            x as u128
        }
    }
    /// How many values are free.
    fn spare(self) -> u128 {
        self.wide(self.lo).wrapping_sub(self.wide(self.hi)).wrapping_sub(1) & mask(self.lg)
    }
    /// Takes `n` of the free values: the first one, and what is left. As near to zero as can be, without passing it.
    fn take(self, n: u128) -> Option<(u128, Option<Niche>)> {
        if n > self.spare() {
            return None;
        }
        let (m, lo, hi) = (mask(self.lg), self.wide(self.lo), self.wide(self.hi));
        let down = || {
            let s = lo.wrapping_sub(n) & m;
            Some((s, Niche::new(self.off, self.lg, s, hi)))
        };
        let up = || Some((hi.wrapping_add(1) & m, Niche::new(self.off, self.lg, lo, hi.wrapping_add(n) & m)));
        let dist = |x: u128| {
            let sh = 128 - (8u32 << self.lg);
            (((x & m) << sh) as i128 >> sh).unsigned_abs()
        };
        if n == 1 && (lo, hi) != (0, 1) {
            if dist(lo.wrapping_sub(1)) <= dist(hi.wrapping_add(1)) {
                down()
            } else {
                up()
            }
        } else if lo > hi {
            up()
        } else if lo <= m - hi {
            if n <= lo {
                down()
            } else {
                up()
            }
        } else if (1..=hi).contains(&(hi.wrapping_add(n) & m)) {
            down()
        } else {
            up()
        }
    }
}
/// A field, as far as it matters for the layout around it. Alignments are logarithms: `lg`.
#[derive(Clone, Copy)]
pub struct Part {
    pub size: u64,
    pub lg: u8,
    pub un: bool,
    pub niche: Option<Niche>,
    spare: u128,
}
impl Part {
    pub fn new(size: u64, lg: u8, un: bool, niche: Option<Niche>) -> Part {
        Part { size, lg, un, niche, spare: niche.map_or(0, |n| n.spare()) }
    }
    fn nothing(&self) -> bool {
        self.size == 0 && self.lg == 0
    }
}
/// `Tail`: the last field may be unsized in another instance, so it stays there. Behind a tag of that size and
/// alignment.
#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Sized,
    Tail,
    After(u64, u8),
}
pub struct Laid {
    pub size: u64,
    pub lg: u8,
    pub niche: Option<Niche>,
}

/// Fields in the order of a struct with `repr`: offsets go to `of`.
pub fn fields(l: &[Part], repr: u32, shape: Shape, of: &mut Vec<u32>) -> Laid {
    // Most have none, or one.
    if let ([], Shape::Sized, 0) = (l, shape, repr) {
        return Laid { size: 0, lg: 0, niche: None };
    }
    if let ([f], Shape::Sized, 0) = (l, shape, repr) {
        of.push(0);
        return Laid { size: up(f.size, f.lg), lg: f.lg, niche: f.niche };
    }
    let at = of.len();
    let r = biased(l, repr, shape, false, of);
    if let Some(n) = r.niche.filter(|_| l.len() > 1 && shape != Shape::Tail) {
        let tail = |r: &Laid, n: Niche| r.size - n.off as u64 - (1 << n.lg);
        if n.off != 0 && tail(&r, n) > 0 {
            // It is neither first nor last. Can it be last?
            let mut o = vec![];
            let x = biased(l, repr, shape, true, &mut o);
            let m = x.niche.unwrap();
            if m.off > n.off && m.off as u64 > tail(&r, n) && m.off as u64 > tail(&x, m) {
                of.truncate(at);
                of.extend(o);
                return x;
            }
        }
    }
    r
}
/// A union: any bytes may be in it, so it has no niche, and there is always some value.
pub fn overlaid(l: &[Part], repr: u32, of: &mut Vec<u32>) -> Laid {
    of.resize(of.len() + l.len(), 0);
    let pack = if repr & attr::PACKED != 0 {
        (repr & attr::LOG) as u8
    } else {
        u8::MAX
    };
    let al = l
        .iter()
        .map(|f| f.lg.min(pack))
        .max()
        .unwrap_or(0)
        .max(if repr & attr::ALIGNED != 0 {
            (repr & attr::LOG) as u8
        } else {
            0
        });
    Laid { size: up(l.iter().map(|f| f.size).max().unwrap_or(0), al), lg: al, niche: None }
}
/// Sorts a few numbers by a key, equal ones as they are.
fn arrange<K: Ord + Copy>(l: &mut [u32], key: impl Fn(u32) -> K) {
    if l.len() > 16 {
        return l.sort_by_key(|i| key(*i));
    }
    let Some(mut last) = l.first().map(|i| key(*i)) else {
        return;
    };
    for i in 1..l.len() {
        let (x, k) = (l[i], key(l[i]));
        if last <= k {
            last = k;
            continue;
        }
        let mut j = i;
        while j > 0 && key(l[j - 1]) > k {
            l[j] = l[j - 1];
            j -= 1;
        }
        l[j] = x;
    }
}
/// `end`: rather put the largest niche last than first.
fn biased(l: &[Part], repr: u32, shape: Shape, end: bool, of: &mut Vec<u32>) -> Laid {
    let pack = if repr & attr::PACKED != 0 {
        (repr & attr::LOG) as u8
    } else {
        u8::MAX
    };
    let (mut few, mut many) = ([0; 16], vec![]);
    let order = if l.len() <= few.len() {
        &mut few[..l.len()]
    } else {
        many.resize(l.len(), 0);
        &mut many[..]
    };
    for (i, x) in order.iter_mut().enumerate() {
        *x = i as u32;
    }
    if l.len() > 1 && repr & attr::C == 0 && repr >> attr::INT == 0 {
        let s = &l[..l.len() - (shape == Shape::Tail) as usize];
        let (top, most) =
            (s.iter().map(|f| f.lg).max().unwrap_or(0) as u32, s.iter().map(|f| f.spare).max().unwrap_or(0));
        let group = |f: &Part| {
            if pack != u8::MAX {
                return f.lg.min(pack) as u32;
            }
            let z = (f.size.max(1 << f.lg)).trailing_zeros();
            if most == 0 {
                z
            } else if !end {
                z.min(top)
            } else if f.spare == most {
                f.lg as u32
            } else {
                z
            }
        };
        if let Shape::After(..) = shape {
            arrange(&mut order[..s.len()], |i| {
                let f = &l[i as usize];
                (group(f), f.spare)
            });
        } else {
            arrange(&mut order[..s.len()], |i| {
                let f = &l[i as usize];
                let at = f.niche.map_or(0, |n| {
                    if end {
                        !(f.size - (1 << n.lg) - n.off as u64)
                    } else {
                        n.off as u64
                    }
                });
                (!group(f), if end { f.spare } else { !f.spare }, at)
            });
        }
    }
    let (mut o, mut al) = if let Shape::After(z, a) = shape {
        let a = a.min(pack);
        (up(z, a), a)
    } else {
        (0, 0)
    };
    let (mut niche, mut most) = (None, 0);
    let at = of.len();
    of.resize(at + l.len(), 0);
    for &i in order.iter() {
        let f = &l[i as usize];
        let a = f.lg.min(pack);
        o = up(o, a);
        al = al.max(a);
        of[at + i as usize] = o as u32;
        if let Some(n) = f.niche {
            let k = f.spare;
            if k > most || end && k == most {
                most = k;
                niche = Some(Niche { off: n.off + o as u32, ..n });
            }
        }
        o += f.size;
        if o >= 1 << 32 {
            return Laid { size: o, lg: al, niche: None };
        }
    }
    if repr & attr::ALIGNED != 0 {
        al = al.max((repr & attr::LOG) as u8);
    }
    Laid { size: up(o, al), lg: al, niche }
}
/// The smallest range with all the values of `1 << lg` bytes in it.
fn range(mut l: Vec<u128>, lg: u8) -> (u128, u128) {
    let (Some(&a), Some(&b)) = (l.iter().min(), l.iter().max()) else {
        return (0, 0);
    };
    if b - a <= 1 << ((8u32 << lg) - 1) {
        return (a, b);
    }
    l.sort_unstable();
    // The widest gap is left out.
    let size = |(s, e): (u128, u128)| e.wrapping_sub(s) & mask(lg as u32);
    l.windows(2)
        .filter(|w| w[0] != w[1])
        .map(|w| (w[1], w[0]))
        .fold((a, b), |r, x| if size(x) < size(r) { x } else { r })
}
/// An enum: `vs` are its variants, `discs` their discriminants. `int`: kind of the tag that `repr` asks for, or 0.
pub fn variants(vs: &[&[Part]], discs: &[i64], repr: u32, int: u8, of: &mut Vec<u32>) -> (Laid, Lx) {
    let free = repr & attr::C == 0 && int == 0;
    let un = |v: &[Part]| v.iter().any(|f| f.un);
    let absent = |v: &[Part]| un(v) && v.iter().all(|f| f.nothing());
    if free {
        let mut l = (0..vs.len()).filter(|i| !absent(vs[*i]));
        let (a, b) = (l.next(), l.next());
        if a.is_none() || b.is_none() {
            let mut r = Laid { size: 0, lg: 0, niche: None };
            for (i, v) in vs.iter().enumerate() {
                if a == Some(i) {
                    r = fields(v, repr, Shape::Sized, of);
                } else {
                    of.resize(of.len() + v.len(), 0);
                }
            }
            let x = Lx {
                niche: r.niche,
                un: a.is_none_or(|a| un(vs[a])),
                enc: Enc { one: a.unwrap_or(0) as u32, ..NOENC },
            };
            return (r, x);
        }
    }
    let at = of.len();
    let (r, x) = tagged(vs, discs, repr, int, of);
    if free {
        let mut o = vec![];
        if let Some((nr, nx)) = around(vs, repr, &mut o) {
            let k = |l: &Laid| l.niche.map_or(0, |n| n.spare());
            if nr.size < r.size || nr.size == r.size && k(&nr) > k(&r) {
                of.truncate(at);
                of.extend(o);
                return (nr, nx);
            }
        }
    }
    (r, x)
}
fn tagged(vs: &[&[Part]], discs: &[i64], repr: u32, int: u8, of: &mut Vec<u32>) -> (Laid, Lx) {
    let c = repr & attr::C != 0;
    let un = |v: &[Part]| v.iter().any(|f| f.un);
    let ds: Vec<i64> = vs.iter().zip(discs).filter(|(v, _)| c || !un(v)).map(|(_, d)| *d).collect();
    let (lo, hi) = ds.iter().fold((0, 0), |(l, h), v| (*v.min(&l), *v.max(&h)));
    let kind = if int != 0 {
        int
    } else {
        let k = smallest(lo, hi);
        if c {
            k.max(10 | k & 4)
        } else {
            k
        }
    };
    let lg = if int & MIXW != 0 { 4 } else { kind & 3 };
    let ta = if c {
        vs.iter().flat_map(|v| v.iter()).map(|f| f.lg).fold(lg, u8::max)
    } else {
        lg
    };
    let at = of.len();
    let (mut size, mut align, mut first) = (0, 0, u8::MAX);
    for v in vs {
        if v.is_empty() && !c && repr & attr::ALIGNED == 0 {
            size = size.max(1 << lg);
            align = align.max(lg);
            continue;
        }
        let o = of.len();
        let r = fields(v, repr, Shape::After(1 << lg, ta), of);
        size = size.max(r.size);
        align = align.max(r.lg);
        if let Some(f) = (0..v.len())
            .filter(|i| !v[*i].nothing())
            .min_by_key(|i| (of[o + i], v[*i].size != 0, v[*i].lg))
        {
            first = first.min(v[f].lg);
        }
    }
    let size = up(size, align);
    // As wide as there is room in front of the fields, if an integer can be.
    let to = if c || int != 0 || first > 4 { lg } else { first.max(lg) };
    if to > lg {
        for o in &mut of[at..] {
            if *o <= 1 << lg {
                *o = 1 << to;
            }
        }
    }
    // Mostly the smallest and the largest will do.
    let least = ds.iter().min().copied().unwrap_or(0);
    let (a, b) = if least >= 0 && (hi - least) as u128 <= 1 << ((8u32 << to) - 1) {
        (least as u128, if ds.is_empty() { 0 } else { hi as u128 })
    } else {
        range(ds.iter().map(|d| *d as i128 as u128 & mask(to as u32)).collect(), to)
    };
    // Of large numbers no niche could tell.
    let niche = if int == MIXW {
        None
    } else {
        Niche::new(0, to as u32, a, b)
    };
    let enc = Enc {
        kind: if int & MIXW != 0 {
            MIXW | KPTR
        } else {
            8 | kind & 4 | to.min(3)
        },
        wide: to == 4,
        ..NOENC
    };
    (Laid { size, lg: align, niche }, Lx { niche, un: vs.iter().all(|v| un(v)), enc })
}
/// Kind of the smallest integer with all from `lo` to `hi`, of which one is 0.
pub fn smallest(lo: i64, hi: i64) -> u8 {
    let lg = if lo >= -128 && hi <= 127 || lo >= 0 && hi <= 255 {
        0
    } else if lo >= -32768 && hi <= 32767 || lo >= 0 && hi <= 65535 {
        1
    } else if lo >= i32::MIN as i64 && hi <= i32::MAX as i64 || lo >= 0 && hi <= u32::MAX as i64 {
        2
    } else {
        3
    };
    8 | lg | ((lo < 0) as u8) << 2
}
/// The largest variant keeps its place, all others go before or behind its niche, which says which one it is.
fn around(vs: &[&[Part]], repr: u32, of: &mut Vec<u32>) -> Option<(Laid, Lx)> {
    if vs.iter().all(|v| v.iter().all(|f| f.spare == 0)) {
        return None;
    }
    let mut l = Vec::with_capacity(vs.len());
    let mut align = 0;
    for v in vs {
        let o = of.len();
        let r = fields(v, repr, Shape::Sized, of);
        align = align.max(r.lg);
        l.push((o, r));
    }
    let big = (0..vs.len()).max_by_key(|i| l[*i].1.size)?;
    let un = |v: &[Part]| v.iter().any(|f| f.un);
    let needs = |i: &usize| *i != big && !(un(vs[*i]) && vs[*i].iter().all(|f| f.nothing()));
    let (from, to) = ((0..vs.len()).find(needs)?, (0..vs.len()).rev().find(needs)?);
    let n = l[big].1.niche?;
    let (start, left) = n.take((to - from) as u128 + 1)?;
    let size = up(l[big].1.size, align);
    for (i, (o, r)) in l.iter().enumerate() {
        if i == big || r.size <= n.off as u64 {
            continue;
        }
        let by = up(n.off as u64 + (1 << n.lg), r.lg);
        if by + r.size > size {
            return None;
        }
        for x in &mut of[*o..*o + vs[i].len()] {
            *x += by as u32;
        }
    }
    let enc = Enc {
        off: n.off,
        kind: 8 | n.lg.min(3) as u8 | if (n.lg, start, to) == (4, 0, from) { BOTHW } else { 0 },
        wide: n.lg == 4,
        big: big as u32,
        from: from as u32,
        n: (to - from) as u32 + 1,
        start: start as i64,
        one: NONE,
        z: [0; 2],
    };
    Some((Laid { size, lg: align, niche: left }, Lx { niche: left, un: vs.iter().all(|v| un(v)), enc }))
}
