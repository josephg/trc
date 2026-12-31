//! arm64: calls of `simd_*` intrinsics and of LLVM's names in core_arch that are one instruction or a few. For
//! everything else they are calls like others: the operands are values that go into argument registers and addresses of
//! vectors, and all registers that a call may change are free here. See docs/design/simd.md.
use crate::{arm64::*, cg::*, glob::*, ir::*, op::Does};
use std::{collections::HashMap, sync::LazyLock};

/// Made by tools/simdtab.py, which says what is in it.
static TABLE: LazyLock<Names> = LazyLock::new(|| by_name(include_str!("neon.txt")));
/// The lines of such a table by the name that each begins with. A program with vectors asks for thousands of calls.
pub type Names = HashMap<&'static str, Vec<&'static str>>;
pub fn by_name(table: &'static str) -> Names {
    let mut names = Names::new();
    for l in table.lines() {
        names.entry(l.split(' ').next().unwrap()).or_default().push(l);
    }
    names
}
type Row = Option<(&'static str, &'static str)>;
/// What was found for a fn, its first operand and its result.
pub type Rows = HashMap<(u32, Ty, Ty), Row>;

/// The kinds of operands and the words of `name` for `types`.
fn row(name: &str, types: &str) -> Row {
    for l in TABLE.get(name)? {
        let mut w = l.split(' ');
        let kinds = w.nth(1)?;
        while let Some(t) = w.next() {
            let words = w.next()?;
            if t == types {
                return Some((kinds, words));
            }
        }
    }
    None
}
/// The same for a name of LLVM's: its types are at the end.
fn llvm(n: &str) -> Row {
    let n = n.strip_prefix("llvm.")?;
    let is = |s: &str| {
        let s = s
            .strip_prefix('v')
            .map_or(s, |s| s.trim_start_matches(|c: char| c.is_ascii_digit()));
        s.len() > 1 && s.starts_with(['i', 'f', 'p', 'u']) && s[1..].bytes().all(|c| c.is_ascii_digit())
    };
    let mut at = n.len();
    while let Some(d) = n[..at].rfind('.') {
        if !is(&n[d + 1..at]) {
            break;
        }
        at = d;
    }
    row(&n[..at], if at == n.len() { "." } else { &n[at..] })
}
/// Has a call of LLVM's `n` code here?
pub fn knows(n: &str) -> bool {
    llvm(n).is_some()
}
/// `.v16u8`
pub fn types(g: &G, t: Ty) -> Option<String> {
    let (e, n) = g.vector(t)?;
    let k = g.layout(e).kind;
    if n as u64 * (8 << (k & 3)) != g.layout(t).size as u64 * 8 {
        return None;
    }
    Some(format!(
        ".v{n}{}{}",
        if e == t::F16 {
            'h'
        } else if k & FL != 0 {
            'f'
        } else if k & 4 != 0 {
            'i'
        } else {
            'u'
        },
        8 << (k & 3)
    ))
}
const LQ: u32 = 0x3cc0_0000;
const SQ: u32 = 0x3c80_0000;

/// The number that is operand `r`, if it is constant in this instance.
pub fn constant(g: &G, b: &Ir, r: Ref) -> Option<i64> {
    if let Some(v) = b.cval(r) {
        return Some(v);
    }
    if rk(r) != TMP {
        return None;
    }
    let k = b.insts[ri(r)];
    if k.op() == op::CAST {
        return constant(g, b, k.a);
    }
    // `SIGN << 2 | NORM`, of constants that are parameters.
    let of_two: Option<fn(i64, i64) -> Option<i64>> = match k.op() {
        op::OR => Some(|a, b| Some(a | b)),
        op::AND => Some(|a, b| Some(a & b)),
        op::ADD => Some(i64::checked_add),
        op::SUB => Some(i64::checked_sub),
        op::SHL => Some(|a, b| (0..32).contains(&b).then(|| a << b)),
        _ => None,
    };
    if let Some(of_two) = of_two {
        return of_two(constant(g, b, k.a)?, constant(g, b, k.b)?);
    }
    // `const { N as i8 }`
    if k.op() == op::LOAD {
        if rk(k.a) != TMP {
            return None;
        }
        let s = g.layout(res(g, b.ltres, k.ty)).kind;
        let (z, o) = (1 << (s & 3), k.b as usize);
        let v = bytes(g, b, k.a, ri(r)).filter(|_| s & FL == 0)?.get(o..o + z)?;
        let v = v.iter().rev().fold(0i64, |r, b| r << 8 | *b as i64);
        let n = 64 - 8 * z;
        return Some(if s & 4 != 0 { v << n >> n } else { v });
    }
    if k.op() != op::ACONST {
        return None;
    }
    Some(g.kinsts[crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b)))].val)
}
/// Does the call `x` of a fn for vectors get `r` as a pointer, as one that stores does? Else it gets what is there.
fn gets_pointer(g: &G, b: &Ir, x: &Inst, r: Ref) -> bool {
    let e = &b.extra[x.b as usize..];
    let args = &e[2..2 + (e[0] & NARGS) as usize];
    // Of a fat one the length is an argument, too, and which is which is not asked.
    args.contains(&r) && {
        let types = crate::cabi::callee(g, b, x.a).0;
        types.len() != args.len() || args.iter().zip(types).any(|(a, t)| *a == r && mods(t) != 0)
    }
}
/// May `x` write to the local in memory at `r`, or tell its address to somebody who does? Who loads or copies from it
/// only reads, and so does a call of a fn for vectors, unless it is one that `gets_pointer`.
fn writes_to(b: &Ir, x: &Inst, r: Ref, gets_pointer: &dyn Fn(&Inst) -> bool) -> bool {
    match x.op() {
        op::LOAD => false,
        op::COPY => b.extra[x.a as usize] == r,
        op::CALL | op::CALLG if b.extra[x.b as usize] & SIMDC != 0 => b.extra[x.b as usize + 1] == r || gets_pointer(x),
        _ => x.refs(b.extra).any(|y| y == r),
    }
}
/// The same, and does it lead on to the next instruction only, and nobody else here?
fn leaves_alone(b: &Ir, x: &Inst, r: Ref, gets_pointer: &dyn Fn(&Inst) -> bool) -> bool {
    !matches!(x.op().row().does, Does::Leads | Does::Returns | Does::Stops) && !writes_to(b, x, r, gets_pointer)
}
/// The bytes of the constant at address `r`.
pub fn bytes<'a>(g: &'a G, b: &Ir, r: Ref, i: usize) -> Option<&'a [u8]> {
    let o = match rk(r) {
        // An argument is a copy.
        ADDR => {
            let j = (0..i).rev().find(|j| {
                let x = b.insts[*j];
                matches!(x.op(), op::COPY | op::FILL) && b.extra[x.a as usize] == r
            })?;
            let x = b.insts[j];
            let e = &b.extra[x.a as usize..];
            // Nothing in between can have changed it, or nothing at all does.
            let pointer = |x: &Inst| gets_pointer(g, b, x, r);
            if !b.insts[j + 1..i].iter().all(|x| leaves_alone(b, x, r, &pointer))
                && !(0..b.insts.len()).all(|k| k == j || !writes_to(b, &b.insts[k], r, &pointer))
            {
                return None;
            }
            return if x.op() == op::COPY && (e[1], e[3]) == (0, 0) && rk(e[2]) != ADDR {
                bytes(g, b, e[2], j)
            } else {
                None
            };
        }
        OBJ => ri(r) as u32,
        TMP if b.insts[ri(r)].op() == op::PICK => return bytes(g, b, b.insts[ri(r)].a, i),
        TMP if b.insts[ri(r)].op() == op::ACADDR => {
            let k = b.insts[ri(r)];
            crate::ceval::obj(g, crate::ceval::inst(g, ConstId::at(k.a), res(g, b.ltres, Ty::of_bits(k.b))))
        }
        _ => return None,
    };
    let o = g.ob(o as usize);
    (o.unset.is_empty() && !o.var).then_some(&o.bytes[..])
}
/// The number that all lanes of `z` bytes of the vector at `r` are.
pub fn lanes(g: &G, b: &Ir, r: Ref, i: usize, z: usize) -> Option<i64> {
    if let Some(l) = bytes(g, b, r, i) {
        let n = |c: &[u8]| c.iter().rev().fold(0i64, |r, b| r << 8 | *b as i64);
        let v = n(&l[..z]);
        return l.chunks(z).all(|c| n(c) == v).then_some(v);
    }
    let v = splat(b, g, r, i)?;
    constant(g, b, v)
}
/// The number that a vector at `r` is made of, if all lanes are the same: a value from before.
pub fn splat(b: &Ir, g: &G, r: Ref, i: usize) -> Option<Ref> {
    // Back to where it was made, if there is no way around.
    let mut r = r;
    for j in (0..i).rev() {
        let x = b.insts[j];
        match x.op() {
            op::LABEL | op::JMP | op::BRT | op::BRF | op::TRAP | op::RET | op::RETG => return None,
            op::COPY => {
                let e = &b.extra[x.a as usize..];
                if e[0] == r {
                    if (e[1], e[3]) != (0, 0) || rk(e[2]) != ADDR {
                        return None;
                    }
                    r = e[2];
                } else if rk(e[0]) != ADDR {
                    return None;
                }
            }
            op::FILL => {
                let e = &b.extra[x.a as usize..];
                if e[0] == r || rk(e[0]) != ADDR {
                    return None;
                }
            }
            op::STORE | op::PADD => {
                if x.a == r || x.op() == op::STORE && rk(x.a) != ADDR {
                    return None;
                }
            }
            op::CALL | op::CALLG => {
                let e = &b.extra[x.b as usize..];
                if e[1] != r {
                    if e[0] & SIMDC == 0 || gets_pointer(g, b, &x, r) {
                        return None;
                    }
                    continue;
                }
                let f = &g.fns[if x.a & GENF == 0 {
                    FnId::at(x.a)
                } else {
                    b.gcalls[(x.a & !GENF) as usize].0.expect_fn()
                }];
                // `Simd::splat` in core is just that.
                return if e[0] & NARGS == 1
                    && (g.name(f.name) == "simd_splat" && e[0] & SIMDC != 0
                        || g.name(f.name) == "splat" && g.in_core(f.module))
                {
                    Some(e[2])
                } else {
                    None
                };
            }
            _ => {}
        }
    }
    None
}
impl Cg<Arm64> {
    /// Moves `size` bytes, a power of two up to 16, between `v` and memory.
    pub fn vmem(&mut self, store: bool, size: u32, v: u32, n: u32, off: i32) {
        if size < 16 {
            return self.mem(store, size.trailing_zeros() as u8, 32 + v, n, off);
        }
        let op = if store { SQ } else { LQ } | v;
        if off >= 0 && off & 15 == 0 && off < 65536 {
            return self.code.w(op | 1 << 24 | n << 5 | (off as u32 >> 4) << 10 & 0x003f_fc00);
        }
        if (-256..256).contains(&off) {
            return self.code.w(op | n << 5 | (off as u32 & 511) << 12);
        }
        self.addi(Self::SRET, n, off as i64);
        self.code.w(op | 1 << 24 | Self::SRET << 5);
    }
    /// The call at `i`, if it is one of those; else nothing has been done.
    #[cold]
    #[inline(never)]
    pub fn simd1(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        if self.simd2(g, b, i) {
            return true;
        }
        let c = b.insts[i].a;
        let fun = &g.fns[if c & GENF == 0 {
            FnId::at(c)
        } else {
            b.gcalls[(c & !GENF) as usize].0.expect_fn()
        }];
        if *crate::instances::DUMP && g.name(fun.name).starts_with("simd_") {
            eprintln!(
                "in Rust: {} {:?}",
                g.name(fun.name),
                crate::cabi::callee(g, b, c).0.iter().map(|t| g.tyname(*t)).collect::<Vec<_>>()
            );
        }
        if !fun.has_body() {
            crate::fail::unsupported(
                fun.sig,
                format!(
                    "unsupported: intrinsic `{}` with these operands",
                    g.llvm_name(fun).unwrap_or(g.name(fun.name))
                ),
            );
        }
        false
    }
    fn simd2(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        let ins = b.insts[i];
        let x = ins.b as usize;
        let n = (b.extra[x] & NARGS) as usize;
        let f = if ins.a & GENF == 0 {
            FnId::at(ins.a)
        } else {
            b.gcalls[(ins.a & !GENF) as usize].0.expect_fn()
        };
        let (ps, ret, ..) = crate::cabi::callee(g, b, ins.a);
        let fun = &g.fns[f];
        let name = g.name(fun.name);
        if name == "asm_" {
            return self.asm(g, b, i);
        }
        if ps.len() != n {
            return false;
        }
        if fun.has_body() && !name.starts_with("simd_") {
            return false;
        }
        // Reference, offset, and the kind of a number that is in memory there.
        let mut args = vec![];
        for j in 0..n {
            let (a, t) = (
                b.extra[x + 2 + j],
                if ins.op() == op::CALLG {
                    b.extra[x + 2 + n + j]
                } else {
                    NONE
                },
            );
            let k = if t == NONE {
                0
            } else {
                let t = g.inner(res(g, b.ltres, Ty::of_bits(t)));
                g.layout(t).kind
            };
            args.push((a, 0i32, k));
        }
        let sret = b.extra[x + 1];
        // In a register or in memory?
        let number = |t: Ty| g.layout(g.inner(t)).kind;
        if matches!(name, "simd_shuffle" | "simd_extract" | "simd_extract_dyn" | "simd_insert" | "simd_insert_dyn") {
            self.vec_sync(true, args.iter().fold(0, |s, a| s | self.vec_set(a.0)));
        }
        let special = match name {
            "simd_shuffle" => Some(self.shuffle(g, b, i, &ps, ret, &args, sret)),
            "simd_extract" | "simd_extract_dyn" => Some(self.extract(g, b, &ps, ret, &args)),
            "simd_insert" | "simd_insert_dyn" => Some(self.insert(g, b, &ps, &args, sret)),
            _ => None,
        };
        if let Some(done) = special {
            if done {
                self.vec_sync(false, self.vec_set(sret));
                self.simd_end(g, b, i, ret, sret);
            }
            return done;
        }
        let find = || {
            if let Some(n) = g.llvm_name(fun) {
                return llvm(n);
            }
            if ps.is_empty() {
                return None;
            }
            let t = match name {
                "simd_splat" => types(g, ret)?,
                "simd_cast" | "simd_as" => types(g, ret)? + &types(g, ps[0])?,
                "simd_select" => {
                    if g.layout(ps[0]).size != g.layout(ret).size {
                        return None;
                    }
                    types(g, ret)?
                }
                _ => types(g, ps[0])?,
            };
            row(name, &t)
        };
        let row = *self
            .insts
            .entry((f.bits(), ps.first().copied().unwrap_or(t::UNIT), ret))
            .or_insert_with(find);
        let Some((kinds, words)) = row else { return false };
        let (kinds, to) = kinds.split_once('>').unwrap();
        // First the numbers that are a part of the instruction.
        let mut patch = 0;
        let at_ = i;
        let mut words: Vec<u32> = words.split('+').map(|w| u32::from_str_radix(w, 16).unwrap()).collect();
        let mut ks = vec![];
        {
            let mut l = kinds.chars().peekable();
            while let Some(c) = l.next() {
                let mut at = 0;
                while let Some(d) = l.peek().and_then(|d| d.to_digit(10)) {
                    at = at * 10 + d;
                    l.next();
                }
                ks.push((c, at));
            }
        }
        if ks.len() != n {
            return false;
        }
        let e = words[0] >> 16 & 0x7f;
        for (j, &(c, at)) in ks.iter().enumerate() {
            if matches!(c, 'v' | 'x' | 'p' | '_') {
                continue;
            }
            let v = if c == 'L' {
                let Some(l) = bytes(g, b, args[j].0, i) else {
                    return false;
                };
                let k = g.vector(ps[j]).map_or(0, |(e, _)| g.layout(e).kind & 3);
                l[..1 << k].iter().rev().fold(0i64, |r, b| r << 8 | *b as i64)
            } else {
                let Some(v) = constant(g, b, args[j].0) else {
                    return false;
                };
                v
            };
            let v = v as u32;
            match c {
                'n' if v != 0 => return false,
                'n' => {}
                'r' => patch = (2 * e - v) << 16 ^ e << 16,
                'l' | 'L' => patch = (e + v) << 16 ^ e << 16,
                'i' => patch = v << at,
                _ => {
                    let v = v
                        << match c {
                            'B' => 0,
                            'H' => 1,
                            'S' => 2,
                            _ => 3,
                        };
                    patch = (v >> 3) << 30 | (v >> 2 & 1) << 12 | (v & 3) << 10;
                }
            }
        }
        words[0] ^= patch;
        let mut v = 0;
        // What the last one made is in v0 still.
        let mut had = [false; 2];
        if ks.first().is_some_and(|k| k.0 == 'v') {
            for j in (0..2.min(n)).rev() {
                if ks[j].0 == 'v'
                    && args[j].2 | number(ps[j]) == 0
                    && args[j].1 == 0
                    && self.just(g, b, i, args[j].0, ps[j])
                {
                    had[j] = true;
                    if j == 1 {
                        self.code.w(0x4ea0_1c01);
                    }
                }
            }
        }
        for (j, &(c, _)) in ks.iter().enumerate() {
            let (a, off, k) = args[j];
            if c != 'v' {
                continue;
            }
            if v < 2 && j < 2 && had[j] {
                v += 1;
                continue;
            }
            if k != 0 {
                let (n, o) = self.base(b, a, Self::A);
                self.vmem(false, 1 << (k & 3), v, n, o + off);
            } else if number(ps[j]) != 0 {
                let r = self.reg(b, a, Self::A);
                self.mov(32 + v, r);
            } else if let Some(r) = self.vecs.at(a).filter(|r| off == 0 && r.1 == g.layout(ps[j]).size) {
                self.vec_mov(v, r.0, r.1);
            } else {
                let (n, o) = self.base(b, a, Self::A);
                self.vmem(false, g.layout(ps[j]).size, v, n, o + off);
            }
            v += 1;
        }
        let mut r = Self::A;
        for (j, &(c, _)) in ks.iter().enumerate() {
            let (a, off, k) = args[j];
            match c {
                'v' => {}
                'x' | 'p' => {
                    if k != 0 {
                        let (n, o) = self.base(b, a, r);
                        self.mem(false, k, r, n, o + off);
                    } else {
                        let s = self.reg(b, a, r);
                        self.mov(r, s);
                    }
                    r = Self::B;
                }
                _ => self.drop1(b, a),
            }
        }
        for w in words {
            self.code.w(w);
        }
        let k = number(ret);
        match to {
            "-" => {}
            "x" => self.mov(0, Self::A),
            "v" if k != 0 => self.number(k),
            "k" => {
                let (r, o) = self.base(b, sret, Self::A);
                let made = g.adt(ret).expect("LLVM's names with such a result give a struct of core_arch");
                for (v, f) in made.f0.run(made.nf).enumerate() {
                    let at = o + g.field_off(ret, f.bits()) as i32;
                    self.vmem(true, g.layout(g.fields[f].ty).size, v as u32, r, at);
                }
                self.vec_sync(false, self.vec_set(sret));
            }
            _ => {
                let n = to.parse().unwrap_or(1);
                let z = g.layout(ret).size / n;
                if let Some(r) = self.vecs.at(sret).filter(|r| n == 1 && r.1 == z) {
                    self.vec_mov(r.0, 0, z);
                } else {
                    let (r, o) = self.base(b, sret, Self::A);
                    for i in 0..n {
                        self.vmem(true, z, i, r, o + (i * z) as i32);
                    }
                    self.vec_sync(false, self.vec_set(sret));
                }
                if n == 1 {
                    self.vlast = (at_, self.code.n, sret);
                }
            }
        }
        self.simd_end(g, b, i, ret, sret);
        true
    }
    /// The number of kind `k` in v0 to x0.
    fn number(&mut self, k: u8) {
        let i = 1 << (k & 3);
        self.code.w(if k & FL != 0 || k & 3 > 1 {
            if k & 3 == 3 {
                0x9e66_0000
            } else {
                0x1e26_0000
            }
        } else if k & 4 != 0 {
            0x0e00_2c00 | i << 16
        } else {
            0x0e00_3c00 | i << 16
        });
    }
    /// A number is in x0 now, everything else where it belongs.
    fn simd_end(&mut self, g: &G, b: &Ir, i: usize, ret: Ty, sret: Ref) {
        let ins = b.insts[i];
        self.free |= Self::ARGS;
        if g.is_unit(ret) {
            return;
        }
        let k = g.layout(g.inner(ret)).kind;
        if b.extra[ins.b as usize] & GRET != 0 {
            if k != 0 && sret != NOREF {
                let h = self.home[ri(sret)].in_frame();
                self.mem(true, k & 7, 0, Self::SP, h);
            }
            return;
        }
        if k != 0 && ins.uses != 0 {
            self.result(b, i);
        }
    }
    /// Returns where the text begins.
    pub fn blob1(&mut self, g: &G, b: &Ir, x: usize) -> usize {
        let l = &g.ob(ri(b.extra[x + 3])).bytes;
        let w = |i: usize| u32::from_le_bytes(l[4 * i..][..4].try_into().unwrap());
        let (text, tk) = (&l[4 * (5 + w(0) + w(1) + w(2)) as usize..], w(3));
        let (late, rel, align) = if tk != 0 {
            crate::asm::operands(g, b, x, tk, text, &|r| constant(g, b, r), self.depth + 1)
        } else {
            (vec![], vec![], w(4))
        };
        let pad = if align > 4 {
            self.nudge.align(self.code.n as u32, align)
        } else {
            0
        };
        for _ in 0..pad / 4 {
            self.code.w(0xd503_201f); // nop
        }
        let n0 = self.code.n as u32;
        for w in (if tk != 0 { &late } else { text }).as_chunks::<4>().0 {
            self.code.w(u32::from_le_bytes(*w));
        }
        self.relocs
            .to_mut()
            .extend(rel.iter().map(|r| Reloc { at: n0 + r.at, target: r.target }));
        n0 as usize
    }
    /// `asm_(block, code)`: see lowering/assembly.rs.
    fn asm(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        let x = b.insts[i].b as usize;
        let (block, code) = (b.extra[x + 2], b.extra[x + 3]);
        if rk(block) != ADDR || rk(code) != OBJ {
            crate::fail::unsupported(g.fns[FnId::at(b.insts[i].a)].sig, "unsupported: `asm!` in a coroutine");
        }
        let o = g.ob(ri(code));
        let w: Vec<u32> = o.bytes.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        let (n, o) = self.base(b, block, Self::A);
        let (ins, r) = w[5..].split_at(w[0] as usize);
        let (outs, r) = r.split_at(w[1] as usize);
        let (saves, _) = r.split_at(w[2] as usize);
        for r in &b.extra[x + 4..x + 2 + (b.extra[x] & NARGS) as usize] {
            self.drop1(b, *r);
        }
        if o + (w[5..].len() as i32) * 16 > 32000 {
            crate::fail::unsupported(g.fns[FnId::at(b.insts[i].a)].sig, "unsupported: `asm!` in a fn with that many variables");
        }
        // Register, class, place.
        let go = |s: &mut Self, store: bool, w: u32| {
            let (r, at) = (w & 255, o + (w >> 16) as i32);
            // See `narrow` in lowering/assembly.rs.
            let narrow = (w >> 12 & 15).checked_sub(1);
            if w >> 8 & 15 == 0 {
                s.mem(store, narrow.unwrap_or(3) as u8, r, n, at);
            } else {
                s.vmem(store, narrow.map_or(16, |log| 1 << log), r, n, at);
            }
        };
        for w in saves {
            go(self, true, *w);
        }
        for w in ins {
            go(self, false, *w);
        }
        self.blob1(g, b, x);
        for w in outs {
            go(self, true, *w);
        }
        for w in saves {
            go(self, false, *w);
        }
        self.free |= Self::ARGS;
        true
    }
    fn extract(&mut self, g: &G, b: &Ir, ps: &[Ty], ret: Ty, args: &[(Ref, i32, u8)]) -> bool {
        let k = g.layout(g.inner(ret)).kind;
        if k == 0 || g.layout(g.inner(ps[0])).kind != 0 {
            return false;
        }
        // As bits, if it has a point.
        let (z, k) = ((k & 3) as i32, if k & FL != 0 { k & 3 } else { k & 7 });
        let idx = constant(g, b, args[1].0);
        let (n, o) = self.base(b, args[0].0, Self::A);
        if let Some(c) = idx {
            self.drop1(b, args[1].0);
            self.mem(false, k, 0, n, o + ((c as i32) << z));
            return true;
        }
        self.addi(Self::A, n, o as i64);
        self.index(b, args[1], z as u32);
        self.mem(false, k, 0, Self::A, 0);
        true
    }
    /// x16 += a << z
    fn index(&mut self, b: &Ir, a: (Ref, i32, u8), z: u32) {
        let r = if a.2 != 0 {
            let (n, o) = self.base(b, a.0, Self::B);
            self.mem(false, a.2, Self::B, n, o);
            Self::B
        } else {
            self.reg(b, a.0, Self::B)
        };
        self.code.w(0x8b20_4000 | Self::A | Self::A << 5 | r << 16 | z << 10);
    }
    fn insert(&mut self, g: &G, b: &Ir, ps: &[Ty], args: &[(Ref, i32, u8)], sret: Ref) -> bool {
        let (z, k) = (g.layout(ps[0]).size, g.layout(g.inner(ps[2])).kind);
        if k == 0 || !matches!(z, 8 | 16) || g.layout(g.inner(ps[0])).kind != 0 || sret == NOREF {
            return false;
        }
        let lg = (k & 3) as u32;
        let idx = constant(g, b, args[1].0);
        let (n, o) = self.base(b, args[0].0, Self::A);
        self.vmem(false, z, 0, n, o);
        if let Some(c) = idx {
            self.drop1(b, args[1].0);
            let (a, _, m) = args[2];
            let r = if m != 0 {
                let (n, o) = self.base(b, a, Self::A);
                self.mem(false, m & 3, Self::A, n, o);
                Self::A
            } else {
                self.ireg(b, a, Self::A)
            };
            self.code.w(0x4e00_1c00 | (((c as u32) << 1 | 1) << lg) << 16 | r << 5);
            let (n, o) = self.base(b, sret, Self::A);
            self.vmem(true, z, 0, n, o);
            return true;
        }
        // The number first: the address takes both scratch registers.
        let (a, _, m) = args[2];
        if m != 0 {
            let (n, o) = self.base(b, a, Self::A);
            self.vmem(false, 1 << lg, 1, n, o);
        } else {
            let r = self.reg(b, a, Self::A);
            self.mov(33, r);
        }
        let (n, o) = self.base(b, sret, Self::A);
        self.vmem(true, z, 0, n, o);
        self.addi(Self::A, n, o as i64);
        self.index(b, args[1], lg);
        self.vmem(true, 1 << lg, 1, Self::A, 0);
        true
    }
    /// The lanes are a constant.
    fn shuffle(&mut self, g: &G, b: &Ir, i: usize, ps: &[Ty], ret: Ty, args: &[(Ref, i32, u8)], sret: Ref) -> bool {
        let (Some((e, n)), Some((_, m)), Some(idx)) = (g.vector(ps[0]), g.vector(ret), bytes(g, b, args[2].0, i))
        else {
            return false;
        };
        let (z, sx, sr) = (g.layout(e).size, g.layout(ps[0]).size, g.layout(ret).size);
        if sx < 4 || g.layout(g.inner(ps[0])).kind != 0 || g.layout(g.inner(ret)).kind != 0 || sret == NOREF {
            return false;
        }
        // Where each byte is: in the first or in the second.
        let from: Vec<(u32, u32)> = (0..m * z)
            .map(|i| {
                let j = u32::from_le_bytes(idx[(i / z * 4) as usize..][..4].try_into().unwrap());
                (j / n, j % n * z + i % z)
            })
            .collect();
        if from.iter().any(|f| f.0 > 1) {
            return false;
        }
        self.drop1(b, args[2].0);
        // One may be named twice, so both are read here.
        let at = [self.base(b, args[0].0, Self::A), self.base(b, args[1].0, Self::B)];
        let to = self.base(b, sret, Self::SRET);
        let mut keep = to.0;
        if keep == Self::SRET {
            self.vmovd(6, keep);
            keep = NONE;
        }
        let row = |l: &[(u32, u32)]| l.windows(2).all(|w| w[0].0 == w[1].0 && w[0].1 + 1 == w[1].1);
        for (k, l) in from.chunks(16).enumerate() {
            let size = (sr - k as u32 * 16).min(16);
            let out = k as u32;
            if l.len() == size as usize && row(l) {
                self.vmem(false, size, 0, at[l[0].0 as usize].0, at[l[0].0 as usize].1 + l[0].1 as i32);
            } else if l.len() == 16 && row(&l[..8]) && row(&l[8..]) {
                for (v, l) in [&l[..8], &l[8..]].into_iter().enumerate() {
                    let a = at[l[0].0 as usize];
                    self.vmem(false, 8, v as u32, a.0, a.1 + l[0].1 as i32);
                }
                self.code.w(0x6e18_0420); // mov v0.d[1], v1.d[0]
            } else {
                let mut parts: Vec<(u32, u32)> = l.iter().map(|f| (f.0, f.1 / 16)).collect();
                parts.sort();
                parts.dedup();
                for (r, p) in parts.chunks(4).enumerate() {
                    let mut mask = vec![255u8; 16];
                    for (i, f) in l.iter().enumerate() {
                        if let Some(j) = p.iter().position(|p| *p == (f.0, f.1 / 16)) {
                            mask[i] = (j as u32 * 16 + f.1 % 16) as u8;
                        }
                    }
                    for (v, p) in p.iter().enumerate() {
                        let a = at[p.0 as usize];
                        self.vmem(false, (sx - p.1 * 16).min(16), v as u32, a.0, a.1 + (p.1 * 16) as i32);
                    }
                    let o = g.obj(Obj {
                        unset: vec![],
                        bytes: mask,
                        relocs: vec![],
                        align: 16,
                        cst: true,
                        own: None,
                        var: false,
                        val: false,
                    });
                    self.objaddr(Self::SRET, o);
                    self.vmem(false, 16, 4, Self::SRET, 0);
                    self.code.w(0x4e04_0005 | (p.len() as u32 - 1) << 13 | ((r != 0) as u32) << 12);
                }
                self.code.w(0x4ea5_1ca0); // mov v0, v5
            }
            if keep == NONE {
                self.code.w(0x9e66_00c0 | Self::SRET);
                self.vmem(true, size, 0, Self::SRET, to.1 + out as i32 * 16);
            } else {
                self.vmem(true, size, 0, keep, to.1 + out as i32 * 16);
            }
        }
        true
    }
    /// v = x
    fn vmovd(&mut self, v: u32, x: u32) {
        self.code.w(0x9e67_0000 | v | x << 5);
    }
}

#[test]
fn a_constant_is_only_what_nobody_changes() {
    let mut b = Body::default();
    b.clear();
    let (r, other) = (mk(ADDR, 0), mk(ADDR, 1));
    b.extra = vec![r, 0, mk(OBJ, 1), 0, other, 0, r, 0, SIMDC | 1, other, r, 1, r, other];
    let new = |o: Op, a: u32, b: u32| Inst::new(o, t::USIZE, a, b);
    let (into, from) = (new(op::COPY, 0, 0), new(op::COPY, 4, 0));
    let (vector, call) = (new(op::CALL, 0, 8), new(op::CALL, 0, 11));
    let ir = b.ir();
    for reads in [from, vector, new(op::LOAD, r, 0), new(op::STORE, other, mk(IMM, 1)), new(op::JMP, 0, 0)] {
        assert!(!writes_to(&ir, &reads, r, &|_| false), "{:?} only reads", reads.op());
    }
    for writes in [into, call, new(op::STORE, r, mk(IMM, 1)), new(op::PADD, r, 8), new(op::STORE, other, r)] {
        assert!(writes_to(&ir, &writes, r, &|_| false), "{:?} may write", writes.op());
    }
    assert!(writes_to(&ir, &vector, r, &|_| true), "one that stores through a pointer");
    let label = new(op::LABEL, 1, 0);
    assert!(leaves_alone(&ir, &from, r, &|_| false) && !leaves_alone(&ir, &label, r, &|_| false));
}
