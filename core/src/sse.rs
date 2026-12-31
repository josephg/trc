//! x86-64: calls of `simd_*` intrinsics and of LLVM's names in core_arch that are one instruction or a few, as neon.rs
//! has them for arm64.
use crate::{
    cg::*,
    glob::*,
    ir::*,
    neon::{by_name, bytes, constant, lanes, splat, types},
    x64::{Map, Opcode, Operands, Prefix, X64},
};
use std::sync::LazyLock;

/// Made by tools/simdtab_x86.py, which says what is in it.
static TABLE: LazyLock<crate::neon::Names> = LazyLock::new(|| by_name(include_str!("sse.txt")));
/// Made by tools/simdtab_avx512.py. Apart, as few programs ask for any of these and a table is read as a whole.
static AVX512: LazyLock<crate::neon::Names> = LazyLock::new(|| by_name(include_str!("avx512.txt")));
fn table(name: &str) -> &'static crate::neon::Names {
    if name.starts_with("x86.avx512") {
        &AVX512
    } else {
        &TABLE
    }
}
/// Has a call of LLVM's `n` code here?
pub fn knows(n: &str) -> bool {
    let n = n.strip_prefix("llvm.").unwrap_or(n);
    let n = by_lanes(n).unwrap_or(n);
    matches!(n, "asm_" | "simd_shuffle" | "simd_extract" | "simd_extract_dyn" | "simd_insert" | "simd_insert_dyn")
        || table(n).contains_key(n)
}
/// Of an instruction of AVX-512 that does the same with each 16 bytes: the name of the one for 16.
fn by_lanes(n: &str) -> Option<&str> {
    match n {
        "x86.vgf2p8mulb.512" => Some("x86.vgf2p8mulb.128"),
        "x86.vgf2p8affineqb.512" => Some("x86.vgf2p8affineqb.128"),
        "x86.vgf2p8affineinvqb.512" => Some("x86.vgf2p8affineinvqb.128"),
        _ => n
            .strip_suffix(".512")
            .filter(|n| n.starts_with("x86.pclmulqdq") || n.starts_with("x86.aesni.")),
    }
}
/// Has a fn with the features `level`, see `Fx::level`, what a line of a table needs? 6 stands there for FMA, 7 for
/// AVX512F, 8 for AVX512BW and 9 for AVX512FP16.
fn enough(level: u32, need: u32) -> bool {
    match need {
        6 => level & 8 != 0,
        9 => level & 16 != 0,
        // Who has FMA has AVX.
        4 => level & 7 >= 4 || level & 8 != 0,
        7 | 8 => level & 7 >= need - 1,
        _ => level & 7 >= need,
    }
}
/// Kinds of operands and result, level, bytes: all that `name` has for `types` in `table`.
fn rows<'a>(
    table: &'static crate::neon::Names,
    name: &'a str,
    types: &'a str,
) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> + 'a {
    table.get(name).into_iter().flatten().flat_map(move |l| {
        let mut w = l.split(' ');
        let kinds = w.nth(1).unwrap_or("");
        std::iter::from_fn(move || loop {
            let (t, level, code) = (w.next()?, w.next()?, w.next()?);
            if t == types {
                return Some((kinds, level, code));
            }
        })
    })
}
const SP: u32 = 4;
const CX: u32 = 1;

/// The numbers that a call gives as constants, in their order: two shifts, or up to three tiles.
#[derive(Clone, Copy, Default)]
struct Numbers {
    list: [i64; 3],
    known: usize,
}
impl Numbers {
    fn push(&mut self, n: i64) -> Option<()> {
        *self.list.get_mut(self.known)? = n;
        self.known += 1;
        Some(())
    }
}

/// The code of a line of a table that is one instruction of AVX, taken apart, so that it can have other registers than
/// the first ones.
struct Avx {
    /// The second and third byte of the long prefix, but for what says which registers.
    map: u8,
    how: u8,
    op: u8,
    /// Which operand, the first or the second, is the one in the prefix and which that at the end.
    n: usize,
    m: usize,
    /// It ends with the number.
    num: bool,
}
impl Avx {
    /// `two`: it reads two vectors and makes one. Else it makes a number of one.
    fn of(code: &str, two: bool) -> Option<Avx> {
        let (code, num) = code.strip_suffix("ii").map_or((code, false), |c| (c, true));
        let bytes = |c: &str| -> Option<Vec<u8>> {
            (0..c.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(c.get(i..i + 2)?, 16).ok())
                .collect()
        };
        // `vmovdqa` of the second register to the first at the end.
        let (code, to) = match code.strip_suffix("c5fd6fc1").or(code.strip_suffix("c5f96fc1")) {
            Some(c) if two && !c.is_empty() => (c, 1),
            _ => (code, 0),
        };
        let b = bytes(code)?;
        let (map, how, op, end) = match b[..] {
            [0xc5, how, op, end] if how & 0x80 != 0 => (1, how & 0x7f, op, end),
            [0xc4, map, how, op, end] if map & 0xe0 == 0xe0 => (map & 31, how, op, end),
            _ => return None,
        };
        // `vsha512msg1` and `vsha512msg2` write to what they read first, and have no third register.
        if map & 31 == 2 && matches!(op, 0xcc | 0xcd) {
            return None;
        }
        let (n, m) = ((!how >> 3 & 15) as usize, (end & 7) as usize);
        let fits = if two {
            // Each of them once; what is there only once may be something that the instruction does not read.
            end >= 0xc0 && end >> 3 & 7 == to && n + m == 1
        } else {
            end == 0xc0 && n == 0 && map == 1 && matches!(op, 0xd7 | 0x50)
        };
        fits.then_some(Avx { map, how: how & 0x87, op, n, m, num })
    }
}

/// Is the comparison `i`, `x < 0` for each lane, only there for a `simd_bitmask` right behind it? That takes the
/// highest bit of each lane, which of `x` is the same. So core_arch writes `_mm_movemask_epi8`. Not with 64 bytes:
/// AVX-512 asks whether a lane is 0. Returns the call that is behind it.
fn only_signs(g: &G, b: &Ir, i: usize, args: &[(Ref, u8)], ps: &[Ty], sret: Ref, ret: Ty) -> Option<usize> {
    const LONG: usize = 1 << 14;
    let of = types(g, *ps.first()?)?;
    if !of.contains('i')
        || g.layout(ps[0]).size > 32
        || types(g, ret)? != of
        || rk(sret) != ADDR
        || rk(args[0].0) != ADDR
        || args[0].0 == sret
    {
        return None;
    }
    let next = (i + 1..b.insts.len()).find(|j| b.insts[*j].op() != op::NOP)?;
    let c = b.insts[next];
    let takes = matches!(c.op(), op::CALL | op::CALLG)
        && b.extra[c.b as usize] & SIMDC != 0
        && crate::vecs::callee_name(g, b, &c) == "simd_bitmask"
        && b.extra[c.b as usize + 2] == sret;
    let lane = g.layout(g.vector(ps[0])?.0).size as usize;
    if !takes || b.insts.len() > LONG || crate::neon::lanes(g, b, args[1].0, i, lane) != Some(0) {
        return None;
    }
    // Nobody else looks at it: it is there where it is made and where it is taken.
    let mut places = 0;
    for ins in b.insts {
        places += (matches!(ins.op(), op::SET | op::SETVAR) && ins.a == ri(sret) as u32) as usize * 3;
        places += ins
            .refs(b.extra)
            .filter(|r| matches!(rk(*r), ADDR | LOC) && ri(*r) == ri(sret))
            .count();
    }
    (places == 2).then_some(next)
}

/// That of the byte `p`, which is 0 for none.
fn prefix(p: u32) -> Prefix {
    match p {
        0x66 => Prefix::P66,
        0xf3 => Prefix::F3,
        0xf2 => Prefix::F2,
        _ => Prefix::No,
    }
}

/// The number behind the registers of an instruction in a table.
enum Number {
    None,
    /// `ii`: that of the call.
    Given,
    Is(u8),
}
/// An instruction of SSE between registers, as a table has it.
struct OldForm {
    opcode: Opcode,
    operands: Operands,
    number: Number,
}
impl OldForm {
    /// The one that `code` begins with, and what is behind it.
    fn first(code: &str) -> Option<(OldForm, &str)> {
        let mut rest = code;
        let mut next = || {
            let (byte, behind) = rest.split_at_checked(2)?;
            rest = behind;
            Some(byte)
        };
        let number = |byte: &str| u8::from_str_radix(byte, 16).ok();
        let mut byte = number(next()?)?;
        let first = prefix(byte as u32);
        if first != Prefix::No {
            byte = number(next()?)?;
        }
        let mut rex = 0;
        if (0x40..0x50).contains(&byte) {
            rex = byte as u32;
            byte = number(next()?)?;
        }
        if byte != 0x0f {
            return None;
        }
        let mut op = number(next()?)?;
        let map = match op {
            0x38 => Map::M38,
            0x3a => Map::M3a,
            _ => Map::Plain,
        };
        if map != Map::Plain {
            op = number(next()?)?;
        }
        let registers = number(next()?).filter(|m| *m >= 0xc0)? as u32;
        let has_number = map == Map::M3a || map == Map::Plain && matches!(op, 0x70..=0x73 | 0xc2 | 0xc4..=0xc6);
        let number = if !has_number {
            Number::None
        } else {
            match next()? {
                "ii" => Number::Given,
                n => Number::Is(number(n)?),
            }
        };
        let opcode = Opcode { prefix: first, map, op, wide: rex & 8 != 0 };
        let operands = Operands::registers(registers >> 3 & 7 | (rex & 4) << 1, registers & 7 | (rex & 1) << 3);
        Some((OldForm { opcode, operands, number }, rest))
    }
}

impl Cg<X64> {
    pub fn simd1(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        let done = self.simd2(g, b, i);
        if done {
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
        let fun = &g.fns[f];
        let name = g.name(fun.name);
        if name == "asm_" {
            return self.asm(g, b, i);
        }
        if fun.has_body() && !name.starts_with("simd_") {
            return false;
        }
        let (ps, ret, ..) = crate::cabi::callee(g, b, ins.a);
        if ps.len() != n {
            return false;
        }
        let mut level = b.extra[x] >> LEVEL & 31;
        // A small fn between, as `Simd::splat`, need not say what its caller has. Without this 32 bytes are written in
        // two halves, and the processor waits long for both if they are then read as one.
        if level & 7 < 4 && (self.vecs.safe(i) || self.can(crate::features::isa::AVX)) {
            level = level & 24 | 4;
        }
        // Reference, and the kind of a number that is in memory there.
        let mut args: Vec<(Ref, u8)> = (0..n)
            .map(|j| {
                let t = if ins.op() == op::CALLG {
                    b.extra[x + 2 + n + j]
                } else {
                    NONE
                };
                (
                    b.extra[x + 2 + j],
                    if t == NONE {
                        0
                    } else {
                        let t = g.inner(res(g, b.ltres, Ty::of_bits(t)));
                        g.layout(t).kind
                    },
                )
            })
            .collect();
        let sret = b.extra[x + 1];
        if name == "simd_lt" {
            if let Some(taker) = only_signs(g, b, i, &args, &ps, sret, ret) {
                self.signs = Some(Signs { taker, of: args[0].0 });
                self.simd_end(g, b, i, ret, sret);
                return true;
            }
        } else if let Some(s) = self.signs.take_if(|s| s.taker == i) {
            args[0].0 = s.of;
        }
        let number = |t: Ty| g.layout(g.inner(t)).kind;
        let operands = |c: &Self| args.iter().fold(0, |s, a| s | c.vec_set(a.0));
        if matches!(name, "simd_shuffle" | "simd_extract" | "simd_extract_dyn" | "simd_insert" | "simd_insert_dyn") {
            self.vec_sync(true, operands(self));
        }
        if name == "simd_splat" && self.same(g, b, i, &ps, ret, args[0], sret, level & 7) {
            self.simd_end(g, b, i, ret, sret);
            return true;
        }
        let special = match name {
            "simd_shuffle" => Some(self.shuffle(g, b, i, &ps, ret, &args, sret, level & 7)),
            "simd_extract" | "simd_extract_dyn" => Some(self.extract(g, b, &ps, ret, &args)),
            "simd_insert" | "simd_insert_dyn" => Some(self.insert(g, b, &ps, &args, sret, level & 7)),
            _ => None,
        };
        if let Some(done) = special {
            if done {
                self.vec_sync(false, self.vec_set(sret));
                self.simd_end(g, b, i, ret, sret);
            }
            return done;
        }
        let llvm = g.llvm_name(fun);
        let key = if llvm.is_some() {
            ".".to_string()
        } else {
            let t = match name {
                "simd_splat" => types(g, ret),
                "simd_cast" | "simd_as" => types(g, ret).and_then(|r| Some(r + &types(g, *ps.first()?)?)),
                "simd_select_bitmask" => types(g, ret),
                "simd_select" => ps
                    .first()
                    .filter(|p| g.layout(**p).size == g.layout(ret).size)
                    .and_then(|_| types(g, ret)),
                _ => ps.first().and_then(|p| types(g, *p)),
            };
            let Some(t) = t else { return false };
            t
        };
        let name = llvm.map_or(name, |n| n.strip_prefix("llvm.").unwrap_or(n));
        // LLVM has one name for the instruction of AVX-512 and for the same without it.
        let without = name
            .strip_prefix("x86.avx512.")
            .filter(|_| level & 7 < 6)
            .map(|n| format!("x86.vex.{n}"));
        let without = without.filter(|n| TABLE.contains_key(&**n));
        let name = without.as_deref().unwrap_or(name);
        // The first row whose numbers are there.
        let look = |table, name: &str, key: &str| {
            rows(table, name, key).find_map(|(kinds, need, code)| {
                let y = need.ends_with('y');
                let need: u32 = need.trim_end_matches('y').parse().unwrap();
                if llvm.is_none() && !enough(level, need) {
                    return None;
                }
                let mut num = Numbers::default();
                let k = kinds.split_once('>').unwrap().0;
                if k.len() != n {
                    return None;
                }
                for (j, c) in k.bytes().enumerate() {
                    match c {
                        b'v' | b'x' | b'_' => {}
                        b'u' => {
                            splat(b, g, args[j].0, i)?;
                        }
                        b'k' => {
                            let l = g.layout(g.vector(ps[j])?.0).size;
                            num.push(lanes(g, b, args[j].0, i, l as usize).filter(|v| (0..l as i64 * 8).contains(v))?)?;
                        }
                        b'i' => num.push(constant(g, b, args[j].0)?)?,
                        b'j' => num.push(constant(g, b, args[j].0).filter(|v| (0..8).contains(v))?)?,
                        c => {
                            constant(g, b, args[j].0).filter(|v| *v == (c - b'0') as i64)?;
                        }
                    }
                }
                Some((kinds, code, y, num))
            })
        };
        // One that is too large for the features, or for any we know, in pieces of 16 bytes: lane by lane it is the
        // same.
        let mut parts = 1;
        let most = ps.iter().map(|p| g.layout(*p).size).max().unwrap_or(0).max(g.layout(ret).size);
        let first = if llvm.is_none() && (most == 64 && enough(level, 7) || enough(level, 9) && key.contains("h16")) {
            &AVX512
        } else {
            table(name)
        };
        let found = look(first, name, &key).or_else(|| {
            let lanes = llvm.and(by_lanes(name));
            if llvm.is_some() && lanes.is_none() || !matches!(most, 32 | 64) || number(ret) != 0 || sret == NOREF {
                return None;
            }
            parts = most / 16;
            let mut small = if lanes.is_some() { key.clone() } else { String::new() };
            for t in key.split(".v").skip(1) {
                let at = t.find(|c: char| !c.is_ascii_digit())?;
                let m: u32 = t[..at].parse().ok()?;
                if m % parts != 0 {
                    return None;
                }
                small += &format!(".v{}{}", m / parts, &t[at..]);
            }
            look(&TABLE, lanes.unwrap_or(name), &small).filter(|r| {
                // A pointer in a register would be the same for each piece.
                let from_memory = r.0.contains('v') && r.0.contains('x') && !r.0.starts_with("x>");
                r.0.ends_with(">v")
                    && !from_memory
                    && r.0.bytes().filter(|c| *c == b'v').count() < 5
                    && (rk(sret) == ADDR || r.0.bytes().filter(|c| matches!(c, b'v' | b'u' | b'x')).count() < 4)
            })
        });
        let Some((kinds, code, y, num)) = found else {
            return false;
        };
        let (kinds, to) = kinds.split_once('>').unwrap();
        // A number where a vector should come out, or the other way around.
        if to == "x" && number(ret) == 0
            || to == "v" && number(ret) == 0 && sret == NOREF
            || matches!(to, "t" | "k") && sret == NOREF
        {
            return false;
        }
        if parts > 1 {
            self.vec_sync(true, operands(self));
            let mut scratch = [Self::A, Self::B, CX].into_iter();
            let mut at = vec![];
            let one = |j: usize| g.layout(g.vector(ps[j]).unwrap().0).size;
            let once = !kinds.contains('v') || n == 1 && args[0].1 | number(ps[0]) != 0;
            for (j, c) in kinds.bytes().enumerate() {
                let (a, k) = args[j];
                if c == b'u' {
                    let s = scratch.next().unwrap();
                    let (r, o) = self.base(b, a, s);
                    at.push((r, o, one(j), 0));
                } else if c == b'v' && k | number(ps[j]) == 0 {
                    let s = scratch.next().unwrap();
                    let (r, o) = self.base(b, a, s);
                    let z = g.layout(ps[j]).size / parts;
                    at.push((r, o, z, z));
                } else if c == b'v' || c == b'x' {
                    // One number for all.
                    if k != 0 {
                        let (r, o) = self.base(b, a, Self::A);
                        if c == b'v' {
                            self.vmem(false, 1 << (k & 3), 0, r, o);
                        } else {
                            self.mem(false, k, Self::A, r, o);
                        }
                    } else {
                        let r = self.reg(b, a, Self::A);
                        self.mov(if c == b'v' { 32 } else { Self::A }, r);
                    }
                } else {
                    self.drop1(b, a);
                }
            }
            if once {
                self.bytes_of(code, &num);
            }
            let (r, o) = self.base(b, sret, CX);
            let z = g.layout(ret).size / parts;
            for j in 0..parts {
                if !once {
                    for (v, a) in at.iter().enumerate() {
                        self.vmem(false, a.2, v as u32, a.0, a.1 + (a.3 * j) as i32);
                    }
                    self.bytes_of(code, &num);
                }
                self.vmem(true, z, 0, r, o + (z * j) as i32);
            }
            self.vec_sync(false, self.vec_set(sret));
            self.simd_end(g, b, i, ret, sret);
            return true;
        }
        // One instruction may take vectors from where they live, and leave its own where that is to live.
        let home = |c: &Self, a: Ref, t: Ty| c.vecs.at(a).filter(|r| r.1 == g.layout(t).size).map(|r| r.0);
        let short = match (kinds, to) {
            ("vv" | "vvi" | "vvj", "v") => Avx::of(code, true),
            ("v", "x") => Avx::of(code, false),
            _ => None,
        }
        .filter(|_| {
            (0..n.min(2)).all(|j| !kinds[j..].starts_with('v') || args[j].1 | number(ps[j]) == 0)
                && (number(ret) != 0) == (to == "x")
        });
        let lives = |c: &Self, j: usize| short.as_ref().and_then(|_| home(c, args[j].0, ps[j]));
        let mut v = 0;
        // What the last one made is in v0 still.
        let mut had = [false; 2];
        if kinds.starts_with('v') {
            for j in (0..2.min(n)).rev() {
                if (j == 0 || kinds.starts_with("vv"))
                    && args[j].1 | number(ps[j]) == 0
                    && lives(self, j).is_none()
                    && self.just(g, b, i, args[j].0, ps[j])
                {
                    had[j] = true;
                    if j == 1 {
                        self.vv0(0, 0x28, 1, 0);
                    }
                }
            }
        }
        for (j, c) in kinds.bytes().enumerate().filter(|c| matches!(c.1, b'v' | b'u')) {
            let (a, k) = args[j];
            if c == b'u' {
                self.vec_sync(true, self.vec_set(a));
                let (n, o) = self.base(b, a, Self::A);
                self.vmem(false, g.layout(g.vector(ps[j]).unwrap().0).size, v, n, o);
                v += 1;
                continue;
            }
            if v < 2 && j < 2 && (had[j] || lives(self, j).is_some()) {
                v += 1;
                continue;
            }
            if k != 0 {
                let (n, o) = self.base(b, a, Self::A);
                self.vmem(false, 1 << (k & 3), v, n, o);
            } else if number(ps[j]) != 0 {
                let r = self.reg(b, a, Self::A);
                self.mov(32 + v, r);
            } else if let Some(r) = self.vecs.at(a).filter(|r| r.1 == g.layout(ps[j]).size) {
                self.vec_mov(v, r.0, r.1);
            } else {
                let (n, o) = self.base(b, a, Self::A);
                self.vmem(false, g.layout(ps[j]).size, v, n, o);
            }
            v += 1;
        }
        let mut to_ = [Self::A, Self::B, CX].into_iter();
        for (j, c) in kinds.bytes().enumerate() {
            let (a, k) = args[j];
            match c {
                b'v' | b'u' => {}
                b'x' => {
                    let r = to_.next().unwrap();
                    if k != 0 {
                        let (n, o) = self.base(b, a, r);
                        self.mem(false, k, r, n, o);
                    } else {
                        let s = self.reg(b, a, r);
                        self.mov(r, s);
                    }
                }
                _ => self.drop1(b, a),
            }
        }
        // Where the result lives, if it is there already.
        let mut there = None;
        if let Some(x) = &short {
            let at = [0, 1].map(|j: usize| if j < n { lives(self, j).unwrap_or(j as u32) } else { 0 });
            there = home(self, sret, ret).filter(|_| to == "v");
            self.avx(x, there.unwrap_or(0), at);
            if x.num {
                self.e(num.list[0] as u8 as u64, 1);
            }
        } else {
            self.bytes_of(code, &num);
        }
        match to {
            "-" | "x" => {}
            _ if there.is_some() => {}
            "t" => {
                let (r, o) = self.base(b, sret, CX);
                for (i, s) in [Self::A, Self::B].into_iter().enumerate() {
                    let t = g.tuple_of(ret)[i];
                    self.mem(true, g.layout(t).kind, s, r, o + g.field_off(ret, i as u32) as i32);
                }
                self.vec_sync(false, self.vec_set(sret));
            }
            "k" => {
                let (r, o) = self.base(b, sret, CX);
                let made = g.adt(ret).expect("LLVM's names with such a result give a struct of core_arch");
                for (i, f) in made.f0.run(made.nf).enumerate() {
                    let (at, l) = (o + g.field_off(ret, f.bits()) as i32, g.layout(g.fields[f].ty));
                    match i.checked_sub(1) {
                        None => self.mem(true, l.kind, Self::A, r, at),
                        Some(v) => self.vmem(true, l.size, v as u32, r, at),
                    }
                }
                self.vec_sync(false, self.vec_set(sret));
            }
            _ => {
                let k = number(ret);
                if k != 0 {
                    self.mov(Self::A, 32);
                } else if let Some(r) = self.vecs.at(sret).filter(|r| r.1 == g.layout(ret).size) {
                    self.vec_mov(r.0, 0, r.1);
                    self.vlast = (i, self.code.n, sret);
                } else {
                    let (r, o) = self.base(b, sret, Self::A);
                    self.vmem(true, g.layout(ret).size, 0, r, o);
                    self.vlast = (i, self.code.n, sret);
                }
            }
        }
        if y && !self.vecs.avx {
            self.e(0x77f8c5, 3);
        }
        self.simd_end(g, b, i, ret, sret);
        true
    }
    /// Of the instructions in `code`, from the start on, those of SSE in the form of AVX. Returns what is left: from
    /// the first one on that is something else.
    fn old_forms<'a>(&mut self, mut code: &'a str, num: &Numbers) -> &'a str {
        while let Some((old, rest)) = OldForm::first(code) {
            if !self.as_vex(old.opcode, old.operands) {
                break;
            }
            match old.number {
                Number::None => {}
                Number::Given => self.e(num.list[0] as u8 as u64, 1),
                Number::Is(n) => self.e(n as u64, 1),
            }
            code = rest;
        }
        code
    }
    /// `x` with the result in `d` and its operands in `at`.
    fn avx(&mut self, x: &Avx, d: u32, at: [u32; 2]) {
        let two = x.n != x.m;
        let (n, m) = (if two { at[x.n] } else { 0 }, at[x.m]);
        let how = (x.how as u32 | (!n & 15) << 3) as u64;
        let end = (0xc0 | (d & 7) << 3 | m & 7) as u64;
        let far = if d < 8 { 0x80 } else { 0 };
        if x.map == 1 && x.how & 0x80 == 0 && m < 8 {
            self.e(0xc5 | (far | how) << 8 | (x.op as u64) << 16 | end << 24, 4);
        } else {
            let map = far | 0x40 | if m < 8 { 0x20 } else { 0 } | x.map as u64;
            self.e(0xc4 | map << 8 | how << 16 | (x.op as u64) << 24 | end << 32, 5);
        }
    }
    fn bytes_of(&mut self, code: &str, num: &Numbers) {
        let code = if self.vex { self.old_forms(code, num) } else { code };
        let mut chunks = code.as_bytes().chunks(2).peekable();
        while let Some(chunk) = chunks.next() {
            let mut byte = match chunk {
                b"ii" => num.list[0] as u8,
                b"jj" => num.list[1] as u8,
                [b'i', n @ b'1'..=b'3'] => (num.list[0] >> (8 * (n - b'0'))) as u8,
                _ => {
                    let digits = std::str::from_utf8(chunk).expect("a table is text");
                    u8::from_str_radix(digits, 16).expect("a table has bytes")
                }
            };
            // Numbers of tiles are three bits of it, turned around where all of them are 1.
            while let Some([which @ (b'r' | b'm'), n]) = chunks.peek() {
                let tile = num.list[(n - b'0') as usize] as u8 & 7;
                byte ^= if *which == b'r' { tile << 3 } else { tile };
                chunks.next();
            }
            self.e(byte as u64, 1);
        }
    }
    /// Moves `size` bytes, a power of two up to 64, between `v` and memory.
    pub fn vmem(&mut self, store: bool, size: u32, v: u32, n: u32, off: i32) {
        match size {
            // vmovups of a whole zmm, with the prefix of AVX-512.
            64 => {
                let high = if v < 8 { 0x80 } else { 0 } | if n < 8 { 0x20 } else { 0 };
                self.e(0x62 | (0x51 | high) << 8 | 0x7c << 16 | 0x48 << 24, 4);
                self.e(if store { 0x11 } else { 0x10 }, 1);
                self.e((0x80 | (v & 7) << 3 | n & 7) as u64, 1);
                if n & 7 == SP {
                    self.e(0x24, 1);
                }
                self.e(off as u32 as u64, 4);
            }
            32 => {
                self.e(
                    (0xc4
                        | (if v < 8 { 0xc1 } else { 0x41 } | if n < 8 { 0x20 } else { 0 }) << 8
                        | 0x7c << 16
                        | if store { 0x11 } else { 0x10 } << 24) as u32 as u64,
                    4,
                );
                self.e((0x80 | (v & 7) << 3 | n & 7) as u64, 1);
                if n & 7 == SP {
                    self.e(0x24, 1);
                }
                self.e(off as u32 as u64, 4);
            }
            16 => self.xm(0, if store { 0x110f } else { 0x100f }, v, n, off),
            4 | 8 => self.mem(store, size.trailing_zeros() as u8, 32 + v, n, off),
            _ => {
                if store {
                    self.vv0(0x66, 0x7e, v, Self::B);
                    self.mem(true, size.trailing_zeros() as u8, Self::B, n, off);
                } else {
                    self.mem(false, size.trailing_zeros() as u8, CX, n, off);
                    self.vv0(0x66, 0x6e, v, CX);
                }
            }
        }
    }
    /// `kmovw`, or `kmovq` with `all`, between the mask `k` and memory.
    fn kmov(&mut self, store: bool, all: bool, k: u32, n: u32, off: i32) {
        let base = if n < 8 { 0xe1 } else { 0xc1 };
        self.e(0xc4 | base << 8 | if all { 0xf8 } else { 0x78 } << 16, 3);
        self.e(if store { 0x91 } else { 0x90 }, 1);
        self.e((0x80 | k << 3 | n & 7) as u64, 1);
        if n & 7 == SP {
            self.e(0x24, 1);
        }
        self.e(off as u32 as u64, 4);
    }
    /// An instruction with the prefix `p`, 0x0f `op`, and two registers.
    fn vv0(&mut self, p: u32, op: u32, r: u32, m: u32) {
        if self.vex {
            let map = match op >> 8 & 0xff {
                0 => Map::Plain,
                0x3a => Map::M3a,
                _ => Map::M38,
            };
            if self.as_vex(Opcode { prefix: prefix(p), map, op: op as u8, wide: false }, Operands::registers(r, m)) {
                return;
            }
        }
        if p != 0 {
            self.e(p as u64, 1);
        }
        let rex = (r >> 3) << 2 | m >> 3;
        if rex != 0 {
            self.e((0x40 | rex) as u64, 1);
        }
        if op > 0xff {
            self.e(0x0f | ((op >> 8 & 0xff) as u64) << 8 | ((op & 0xff) as u64) << 16, 3);
        } else {
            self.e(0x0f | (op as u64) << 8, 2);
        }
        self.e((0xc0 | (r & 7) << 3 | m & 7) as u64, 1);
    }
    /// A number is in rax now, everything else where it belongs.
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
                self.mem(true, k & 7, Self::A, SP, h);
            }
            return;
        }
        if k != 0 && ins.uses != 0 {
            self.result(b, i);
        }
    }
    /// The first vector register goes to `sret`, which is 32 bytes, and AVX is there.
    fn vec_out(&mut self, g: &G, b: &Ir, ret: Ty, sret: Ref) {
        if let Some(r) = self.vecs.at(sret).filter(|r| r.1 == g.layout(ret).size) {
            self.vec_mov(r.0, 0, r.1);
        } else {
            let (r, o) = self.base(b, sret, CX);
            self.vmem(true, 32, 0, r, o);
            self.vec_sync(false, self.vec_set(sret));
        }
        if !self.vecs.avx {
            self.vec_end();
        }
    }
    /// A vector of 16 or 32 bytes whose lanes are all the same constant is read from memory.
    fn same(&mut self, g: &G, b: &Ir, i: usize, ps: &[Ty], ret: Ty, arg: (Ref, u8), sret: Ref, level: u32) -> bool {
        let size = g.layout(ret).size;
        let lane = g.layout(g.inner(ps[0]));
        if !matches!(size, 16 | 32) || size == 32 && level < 4 || lane.kind == 0 || lane.size > 8 || rk(sret) != ADDR {
            return false;
        }
        let value = if arg.1 == 0 {
            constant(g, b, arg.0).filter(|_| lane.kind & FL == 0)
        } else if rk(arg.0) == ADDR {
            // It was written to memory just before, for the call.
            let same_kind = |x: &Inst| g.layout(g.inner(res(g, b.ltres, x.ty))).kind & 3 == lane.kind & 3;
            writer_before(&b.insts[..i], b.extra, arg.0)
                .filter(|x| x.op() == op::STORE && x.offset() == 0 && same_kind(x))
                .and_then(|x| b.cval(x.b))
        } else {
            None
        };
        let Some(v) = value else { return false };
        self.drop1(b, arg.0);
        let bytes = v.to_le_bytes()[..lane.size as usize].repeat((size / lane.size) as usize);
        let o = g.obj(Obj {
            unset: vec![],
            bytes,
            relocs: vec![],
            align: 16,
            cst: true,
            own: None,
            var: false,
            val: false,
        });
        self.objaddr(Self::A, o);
        if size == 32 {
            self.vmem(false, 32, 0, Self::A, 0);
            self.vec_out(g, b, ret, sret);
        } else {
            self.vmem(false, 16, 0, Self::A, 0);
            if let Some(r) = self.vecs.at(sret).filter(|r| r.1 == 16) {
                self.vec_mov(r.0, 0, 16);
            } else {
                let (r, o) = self.base(b, sret, CX);
                self.vmem(true, 16, 0, r, o);
                self.vec_sync(false, self.vec_set(sret));
            }
        }
        true
    }
    fn extract(&mut self, g: &G, b: &Ir, ps: &[Ty], ret: Ty, args: &[(Ref, u8)]) -> bool {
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
            self.mem(false, k, Self::A, n, o + ((c as i32) << z));
            return true;
        }
        self.addi(Self::A, n, o as i64);
        self.index(b, args[1], z as u32);
        self.mem(false, k, Self::A, Self::A, 0);
        true
    }
    /// rax += a << z
    fn index(&mut self, b: &Ir, a: (Ref, u8), z: u32) {
        let r = if a.1 != 0 {
            let (n, o) = self.base(b, a.0, Self::B);
            self.mem(false, a.1, Self::B, n, o);
            Self::B
        } else {
            self.reg(b, a.0, Self::B)
        };
        // lea rax, [rax + r << z], of 32 bits of `r`
        self.mov(CX, r);
        self.e(0xc989, 2);
        self.e(0x048d48 | ((z << 6 | CX << 3) as u64) << 24, 4);
    }
    fn insert(&mut self, g: &G, b: &Ir, ps: &[Ty], args: &[(Ref, u8)], sret: Ref, level: u32) -> bool {
        let (z, k) = (g.layout(ps[0]).size, g.layout(g.inner(ps[2])).kind);
        if k == 0
            || !matches!(z, 8 | 16 | 32)
            || z == 32 && level < 4
            || g.layout(g.inner(ps[0])).kind != 0
            || sret == NOREF
        {
            return false;
        }
        let lg = (k & 3) as u32;
        let idx = constant(g, b, args[1].0);
        let (n, o) = self.base(b, args[0].0, Self::A);
        self.vmem(false, z, 0, n, o);
        // The number in rcx.
        let (a, m) = args[2];
        if m != 0 {
            let (n, o) = self.base(b, a, Self::A);
            self.mem(false, m & 3, CX, n, o);
        } else {
            let r = self.reg(b, a, Self::A);
            self.mov(CX, r);
        }
        if let Some(c) = idx.filter(|_| z < 32 && (lg == 1 || level > 1)) {
            self.drop1(b, args[1].0);
            if lg == 1 {
                self.vv0(0x66, 0xc4, 0, CX);
            } else {
                self.e(0x66, 1);
                if lg == 3 {
                    self.e(0x48, 1);
                }
                self.e(if lg == 0 { 0xc1203a0f } else { 0xc1223a0f }, 4);
            }
            self.e(c as u8 as u64, 1);
            let (n, o) = self.base(b, sret, Self::A);
            self.vmem(true, z, 0, n, o);
            return true;
        }
        let (n, o) = self.base(b, sret, Self::A);
        self.vmem(true, z, 0, n, o);
        if z == 32 && !self.vecs.avx {
            self.e(0x77f8c5, 3);
        }
        if let Some(c) = idx {
            self.drop1(b, args[1].0);
            self.mem(true, lg as u8, CX, n, o + ((c as i32) << lg));
            return true;
        }
        self.addi(Self::A, n, o as i64);
        // The number out of the way of the index.
        self.mov(33, CX);
        self.index(b, args[1], lg);
        self.mov(CX, 33);
        self.mem(true, lg as u8, CX, Self::A, 0);
        true
    }
    /// The lanes are a constant.
    #[allow(clippy::too_many_arguments)]
    fn shuffle(
        &mut self,
        g: &G,
        b: &Ir,
        i: usize,
        ps: &[Ty],
        ret: Ty,
        args: &[(Ref, u8)],
        sret: Ref,
        level: u32,
    ) -> bool {
        let (Some((e, n)), Some((_, m)), Some(idx)) = (g.vector(ps[0]), g.vector(ret), bytes(g, b, args[2].0, i))
        else {
            return false;
        };
        let (z, sx, sr) = (g.layout(e).size, g.layout(ps[0]).size, g.layout(ret).size);
        if sx < 4 || sr < 2 || g.layout(g.inner(ps[0])).kind != 0 || g.layout(g.inner(ret)).kind != 0 || sret == NOREF {
            return false;
        }
        // Another count of numbers than of elements is an error, which the plain fn has.
        if idx.len() < 4 * m as usize {
            return false;
        }
        // Where each byte is: in the first or in the second.
        let from: Vec<(u32, u32)> = (0..m * z)
            .map(|i| {
                let j = u32::from_le_bytes(idx[(i / z * 4) as usize..][..4].try_into().unwrap());
                (j / n, j % n * z + i % z)
            })
            .collect();
        if from.iter().any(|f| f.0 > 1) || from.chunks(16).any(|l| plan(l, sx, level).is_none()) {
            return false;
        }
        if sr > 32 && !self.vecs.of.is_empty() {
            return false;
        }
        self.drop1(b, args[2].0);
        // One may be named twice, so both are read here.
        let at = [self.base(b, args[0].0, Self::A), self.base(b, args[1].0, Self::B)];
        let k = from.chunks(16).len() as u32;
        // Where the pieces of the result wait. From 8 on may be vectors of `vecs.rs`.
        let apart = if k > 2 { 8 } else { 6 };
        for (j, l) in from.chunks(16).enumerate() {
            for s in plan(l, sx, level).unwrap() {
                match s {
                    Step::Load(v, z, p) => {
                        let a = at[(p.0 & 1) as usize];
                        self.vmem(false, z, v, a.0, a.1 + p.1 as i32);
                    }
                    Step::High(v, p) => {
                        let a = at[p.0 as usize];
                        self.xm(0, 0x160f, v, a.0, a.1 + p.1 as i32);
                    }
                    Step::Op(p, op, r, m) => self.vv0(p, op, r, m),
                    Step::Num(p, op, r, m, n) => {
                        self.vv0(p, op, r, m);
                        self.e(n as u64, 1);
                    }
                    Step::Mask(v, l) => {
                        let o = g.obj(Obj {
                            unset: vec![],
                            bytes: l,
                            relocs: vec![],
                            align: 16,
                            cst: true,
                            own: None,
                            var: false,
                            val: false,
                        });
                        self.objaddr(CX, o);
                        self.vmem(false, 16, 5, CX, 0);
                        self.vv0(0x66, 0x3800, v, 5);
                    }
                }
            }
            if k > 1 {
                self.vv0(0, 0x28, apart + j as u32, 0);
            }
        }
        let (r, o) = self.base(b, sret, Self::A);
        if k == 1 {
            self.vmem(true, sr, 0, r, o);
        } else if sr == 32 && level > 3 {
            // vinsertf128 ymm6, ymm6, xmm7, 1
            self.e(0x184de3c4, 4);
            self.e(0x01f7, 2);
            self.vmem(true, 32, 6, r, o);
            if !self.vecs.avx {
                self.e(0x77f8c5, 3);
            }
        } else {
            for j in 0..k {
                self.vmem(true, 16, apart + j, r, o + 16 * j as i32);
            }
        }
        true
    }
    /// `asm_(block, code)`: see lowering/assembly.rs.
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
        let pad = if align > 1 {
            self.nudge.align(self.code.n as u32, align)
        } else {
            0
        };
        for _ in 0..pad {
            self.e(0x90, 1); // nop
        }
        let n0 = self.code.n as u32;
        for c in if tk != 0 { &late } else { text } {
            self.e(*c as u64, 1);
        }
        self.relocs
            .to_mut()
            .extend(rel.iter().map(|r| Reloc { at: n0 + r.at, target: r.target }));
        n0 as usize
    }
    fn asm(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        let x = b.insts[i].b as usize;
        let (block, code) = (b.extra[x + 2], b.extra[x + 3]);
        if rk(block) != ADDR || rk(code) != OBJ {
            crate::fail::unsupported(g.fns[FnId::at(b.insts[i].a)].sig, "unsupported: `asm!` in a coroutine");
        }
        let l = &g.ob(ri(code)).bytes;
        let w = |i: usize| u32::from_le_bytes(l[4 * i..][..4].try_into().unwrap());
        let n = [w(0) as usize, w(1) as usize, w(2) as usize];
        let o = self.base(b, block, Self::A).1;
        // Register, class, place.
        let go = |s: &mut Self, store: bool, w: u32| {
            let (r, at) = (w & 255, o + (w >> 16) as i32);
            // See `narrow` in lowering/assembly.rs.
            let narrow = w >> 12 & 15;
            match w >> 8 & 15 {
                0 => s.mem(store, narrow.checked_sub(1).unwrap_or(3) as u8, r, Self::SP, at),
                4 => s.kmov(store, !matches!(narrow, 1 | 2), r, SP, at),
                // movss, movsd
                _ if narrow > 2 => s.rm(crate::x64::fp(narrow as u8 - 1), 0x100f, r, Self::SP, at),
                1 => s.rm(0, if store { 0x110f } else { 0x100f }, r, Self::SP, at),
                2 => s.vmem(store, 32, r, SP, at),
                _ => s.vmem(store, 64, r, SP, at),
            }
        };
        let (ins, outs, saves) = (5..5 + n[0], 5 + n[0]..5 + n[0] + n[1], 5 + n[0] + n[1]..5 + n[0] + n[1] + n[2]);
        for r in &b.extra[x + 4..x + 2 + (b.extra[x] & NARGS) as usize] {
            self.drop1(b, *r);
        }
        for j in saves.clone() {
            go(self, true, w(j));
        }
        for j in ins {
            go(self, false, w(j));
        }
        self.blob1(g, b, x);
        for j in outs {
            go(self, true, w(j));
        }
        for j in saves {
            go(self, false, w(j));
        }
        self.free |= Self::ARGS;
        true
    }
}
/// A part of a shuffle, whose result is in xmm0.
enum Step {
    /// Register, bytes, which operand and where.
    Load(u32, u32, (u32, u32)),
    /// Eight bytes into the upper half.
    High(u32, (u32, u32)),
    /// Prefix, opcode, registers; the same with a number.
    Op(u32, u32, u32, u32),
    Num(u32, u32, u32, u32, u8),
    /// `pshufb` of a register with these bytes.
    Mask(u32, Vec<u8>),
}
/// How to get the bytes `l`, at most 16, together: each from an operand of `sx` bytes and from where in it.
fn plan(l: &[(u32, u32)], sx: u32, level: u32) -> Option<Vec<Step>> {
    use Step::*;
    let row = |l: &[(u32, u32)]| l.windows(2).all(|w| w[0].0 == w[1].0 && w[0].1 + 1 == w[1].1);
    let n = l.len();
    if row(l) {
        return Some(vec![Load(0, n as u32, l[0])]);
    }
    if n == 16 && row(&l[..8]) && row(&l[8..]) {
        return Some(vec![Load(0, 8, l[0]), High(0, l[8])]);
    }
    // The pieces of 16 bytes that they are in.
    let mut parts: Vec<(u32, u32)> = l.iter().map(|f| (f.0, f.1 / 16)).collect();
    parts.sort();
    parts.dedup();
    let load = |v: u32, p: (u32, u32)| Load(v, (sx - p.1 * 16).min(16), (p.0, p.1 * 16));
    // Two that are mixed, the lower halves or the upper ones: byte by byte, or 2, 4 bytes at a time.
    if parts.len() < 3 && n > 4 {
        for (a, b) in [(parts[0], *parts.last().unwrap()), (*parts.last().unwrap(), parts[0])] {
            for lg in 0..3u32 {
                for up in [0, 8] {
                    let w = 1 << lg;
                    if up + n as u32 / 2 > sx {
                        continue;
                    }
                    if (0..n as u32).all(|i| {
                        let p = if i / w & 1 == 0 { a } else { b };
                        l[i as usize] == (p.0, p.1 * 16 + up + i / (2 * w) * w + i % w)
                    }) {
                        return Some(vec![
                            load(0, a),
                            load(1, b),
                            Op(0x66, 0x60 + if up != 0 { 8 } else { 0 } + lg, 0, 1),
                        ]);
                    }
                }
            }
        }
    }
    // 4 bytes at a time.
    if l.chunks(4).all(|c| row(c) && c.len() == 4) {
        let d: Vec<(u32, u32)> = l.chunks(4).map(|c| c[0]).collect();
        if parts.len() == 1 && d.iter().all(|d| d.1 & 3 == 0) {
            return Some(vec![
                load(0, parts[0]),
                Num(0x66, 0x70, 0, 0, d.iter().enumerate().fold(0, |r, (i, d)| r | ((d.1 / 4 % 4) as u8) << (2 * i))),
            ]);
        }
        if d.len() == 2 {
            return Some(vec![Load(0, 4, d[0]), Load(1, 4, d[1]), Op(0, 0x14, 0, 1)]);
        }
        if level == 0 || parts.len() > 2 {
            return Some(vec![
                Load(0, 4, d[0]),
                Load(1, 4, d[1]),
                Op(0, 0x14, 0, 1),
                Load(1, 4, d[2]),
                Load(2, 4, d[3]),
                Op(0, 0x14, 1, 2),
                Op(0, 0x16, 0, 1),
            ]);
        }
    }
    // The end of one and the start of another.
    if let Some(k) = (1..n)
        .find(|k| row(&l[..*k]) && row(&l[*k..]))
        .filter(|k| n == 16 && l[0].1 as usize % 16 == 16 - k && l[*k].1 % 16 == 0)
    {
        return Some(vec![
            load(0, (l[0].0, l[0].1 / 16)),
            load(1, (l[k].0, l[k].1 / 16)),
            Num(0x66, 0x73, 3, 0, 16 - k as u8),
            Num(0x66, 0x73, 7, 1, k as u8),
            Op(0x66, 0xeb, 0, 1),
        ]);
    }
    // 2 bytes at a time in one half, the other as it is.
    if parts.len() == 1 && n == 16 {
        for (h, p) in [(0, 0xf2), (8, 0xf3)] {
            let o = 8 - h;
            if l[o..o + 8].iter().enumerate().all(|(i, f)| f.1 as usize % 16 == o + i)
                && l[h..h + 8]
                    .chunks(2)
                    .all(|c| row(c) && c[0].1 & 1 == 0 && c[0].1 as usize % 16 / 8 == h / 8)
            {
                return Some(vec![
                    load(0, parts[0]),
                    Num(p, 0x70, 0, 0, (0..4).fold(0, |r, i| r | ((l[h + 2 * i].1 / 2 % 4) as u8) << (2 * i))),
                ]);
            }
        }
    }
    // One lane everywhere.
    if parts.len() == 1
        && l.iter().enumerate().all(|(i, f)| f.1 == l[i % 2].1)
        && l[0].1 & 1 == 0
        && l[1].1 == l[0].1 + 1
        && level == 0
    {
        return Some(vec![Load(0, 2, l[0]), Num(0xf2, 0x70, 0, 0, 0), Op(0x66, 0x6c, 0, 0)]);
    }
    if level == 0 {
        return None;
    }
    let mut o = vec![];
    for (v, p) in parts.iter().enumerate() {
        let v = (v != 0) as u32;
        let mut mask = vec![128u8; 16];
        for (i, f) in l.iter().enumerate() {
            if (f.0, f.1 / 16) == *p {
                mask[i] = (f.1 % 16) as u8;
            }
        }
        o.push(load(v, *p));
        o.push(Mask(v, mask));
        if v != 0 {
            o.push(Op(0x66, 0xeb, 0, 1));
        }
    }
    Some(o)
}

#[test]
fn one_instruction() {
    let is = |code, two| Avx::of(code, two).map(|x| (x.map, x.how, x.op, x.n, x.m, x.num));
    // vpaddb ymm0, ymm0, ymm1; vpcmpgtb ymm1, ymm1, ymm0 and a copy; vcmpps with a number; vpmovmskb eax, ymm0
    assert_eq!(is("c5fdfcc1", true), Some((1, 5, 0xfc, 0, 1, false)));
    assert_eq!(is("c5f564c8c5fd6fc1", true), Some((1, 5, 0x64, 1, 0, false)));
    assert_eq!(is("c5f8c2c1ii", true), Some((1, 0, 0xc2, 0, 1, true)));
    assert_eq!(is("c5fdd7c0", false), Some((1, 5, 0xd7, 0, 0, false)));
    // SSE; two of them; one that reads the same twice
    for code in ["660ffcc1", "c5f5efc9c5f5f8c8", "c5fdefc0"] {
        assert_eq!(is(code, true), None);
    }
}
