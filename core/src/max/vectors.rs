//! Calls of intrinsics for vectors. The tables of sse.rs have the code of each for certain registers; here it is taken
//! apart, and each instruction of it becomes a value. What has no line there is done lane by lane in memory, or handed
//! back.
use super::{
    translate::{behind, holds, there, Held, Res, Translator},
    NotYet,
};
use crate::{
    cg::*,
    features::isa,
    glob::*,
    ir::*,
    neon::{bytes, constant},
    sse::{find, Found, Number, OldForm},
    x64::{vexed, Map, Opcode, Prefix, Vexed},
};
use derust_opt::func::{Binary, Convert, Effect, Place, Pure, Type, Value, VectorOp};

const PART: NotYet = NotYet("an instruction for vectors, in a table");
/// Registers by their numbers.
const RAX: u8 = 0;
const RCX: u8 = 1;
const R11: u8 = 11;

/// What the registers of the table hold.
#[derive(Default)]
struct Registers {
    vectors: [Option<Value>; 16],
    general: [Option<Value>; 16],
}
/// An instruction between registers.
struct Taken {
    op: Opcode,
    is_long: bool,
    reg: u8,
    /// Of the form with VEX.
    second: Option<u8>,
    rm: u8,
    number: Option<u8>,
}
/// Where the general register is in an instruction that has one.
#[derive(PartialEq)]
enum General {
    None,
    /// The result, in the place of the first register.
    Made,
    /// The last operand.
    Read,
    /// The result, in the place of the last operand.
    MadeLast,
}
fn plain(map: u8, prefix: u8, op: u8) -> VectorOp {
    let gives = Type::V128;
    VectorOp {
        map,
        prefix,
        op,
        wide: false,
        long: false,
        number: None,
        digit: None,
        reversed: false,
        keeps: false,
        gives,
    }
}
fn general(map: u8, prefix: u8, op: u8) -> General {
    match (map, prefix, op) {
        (1, 0 | 1, 0x50) | (1, 1, 0xd7 | 0xc5) | (1, 2 | 3, 0x2c | 0x2d) => General::Made,
        (1, 1, 0x6e | 0xc4) | (1, 2 | 3, 0x2a) | (3, 1, 0x20 | 0x22) => General::Read,
        (1, 1, 0x7e) | (3, 1, 0x14..=0x17) => General::MadeLast,
        _ => General::None,
    }
}
/// How many registers an instruction reads, for those of AVX2 and FMA that `x64::vexed` does not know.
fn of_avx2(map: u8, op: u8) -> Option<Vexed> {
    match (map, op) {
        (2, 0x18 | 0x19 | 0x58 | 0x59 | 0x78 | 0x79) | (3, 0x00 | 0x01 | 0x04 | 0x05) => Some(Vexed::Two),
        (2, 0x0c | 0x0d | 0x16 | 0x36 | 0x45..=0x47 | 0x96..=0x9f | 0xa6..=0xaf | 0xb6..=0xbf) => Some(Vexed::Three),
        (3, 0x02 | 0x06 | 0x18 | 0x38 | 0x46 | 0x4a..=0x4c) => Some(Vexed::Three),
        _ => None,
    }
}
fn take(code: &str) -> Option<(Taken, &str)> {
    let byte = |n: usize| u8::from_str_radix(code.get(2 * n..2 * n + 2)?, 16).ok();
    let (map, how, wide, far, at) = match byte(0)? {
        0xc5 => (1, byte(1)?, false, !byte(1)? >> 7 << 3, 2),
        0xc4 => {
            let m = byte(1)?;
            (m & 31, byte(2)?, byte(2)? & 0x80 != 0, (!m >> 7) << 3 | (!m >> 5 & 1) << 4, 3)
        }
        _ => {
            let (o, rest) = OldForm::first(code)?;
            let number = match o.number {
                Number::None => None,
                // 0 here, and put in by the caller.
                Number::Given => return Some((old(o, None)?, rest)),
                Number::Is(n) => Some(n),
            };
            return Some((old(o, number)?, rest));
        }
    };
    let (op, mode) = (byte(at)?, byte(at + 1)?);
    if mode < 0xc0 {
        return None;
    }
    let map = match map {
        1 => Map::Plain,
        2 => Map::M38,
        3 => Map::M3a,
        _ => return None,
    };
    let prefix = [Prefix::No, Prefix::P66, Prefix::F3, Prefix::F2][(how & 3) as usize];
    let has_number = map == Map::M3a || map == Map::Plain && matches!(op, 0x70..=0x73 | 0xc2 | 0xc4..=0xc6);
    let end = at + 2;
    let number = if has_number { byte(end) } else { None };
    let taken = Taken {
        op: Opcode { prefix, map, op, wide },
        is_long: how & 4 != 0,
        reg: mode >> 3 & 7 | far & 8,
        second: Some(!how >> 3 & 15),
        rm: mode & 7 | far >> 1 & 8,
        number,
    };
    Some((taken, &code[2 * (end + has_number as usize)..]))
}
fn old(o: OldForm, number: Option<u8>) -> Option<Taken> {
    Some(Taken {
        op: o.opcode,
        is_long: false,
        reg: o.operands.reg as u8,
        second: None,
        rm: o.operands.base as u8,
        number,
    })
}

impl<I: Send + Sync> Translator<'_, I>
where
    Cg<I>: Emit,
{
    fn vector(&mut self, op: VectorOp, a: Option<Value>, b: Value) -> Value {
        self.pure(Pure::Vector(op, [a, Some(b), None]))
    }
    /// `v`, a float, a number or a vector, as the first bytes of one.
    fn widen_to(&mut self, v: Value, to: Type) -> Value {
        let t = self.type_of(v);
        if t == to {
            return v;
        }
        if t.is_general() {
            let float = if t == Type::I64 { Type::F64 } else { Type::F32 };
            let v = self.turn(v, float);
            return self.convert(Convert::Widen, to, v);
        }
        self.convert(
            if t.bytes() < to.bytes() {
                Convert::Widen
            } else {
                Convert::Low
            },
            to,
            v,
        )
    }
    fn load_vector(&mut self, p: Place, size: u32) -> Res<Value> {
        let t = match size {
            32 => Type::V256,
            16 => Type::V128,
            8 => Type::F64,
            4 => Type::F32,
            _ => return Err(NotYet("a vector of another size")),
        };
        let v = self.step(Effect::Load(t, p))[0];
        Ok(if size < 16 {
            self.convert(Convert::Widen, Type::V128, v)
        } else {
            v
        })
    }
    fn store_vector(&mut self, v: Value, p: Place, size: u32) -> Res<()> {
        let t = match size {
            32 => Type::V256,
            16 => Type::V128,
            8 => Type::F64,
            4 => Type::F32,
            _ => return Err(NotYet("a vector of another size")),
        };
        let v = self.widen_to(v, t);
        self.step(Effect::Store(p, v));
        Ok(())
    }

    /// Calls `i` of an intrinsic for vectors. `false`: it has a body in Rust, which is called as any other.
    pub fn vector_call(&mut self, i: usize) -> Res<bool> {
        let (g, b) = (self.g, self.b);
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
            return Err(NotYet("`asm!`"));
        }
        if fun.has_body() && !name.starts_with("simd_") {
            return Ok(false);
        }
        let (ps, ret, ..) = crate::cabi::callee(g, b, ins.a);
        if ps.len() != n {
            return Err(PART);
        }
        let mut level = b.extra[x] >> LEVEL & 15;
        if g.isa & isa::AVX != 0 && g.isa & isa::BMI2 != 0 {
            // x86-64-v3: AVX2 and FMA.
            level = level & 7 | 8;
            level = 8 | (level & 7).max(5);
        }
        let kind_at = |j: usize| {
            let t = if ins.op == op::CALLG {
                b.extra[x + 2 + n + j]
            } else {
                NONE
            };
            if t == NONE {
                0
            } else {
                g.layout(g.inner(res(g, b.ltres, Ty::of_bits(t)))).kind
            }
        };
        let args: Vec<(Ref, u8)> = (0..n).map(|j| (b.extra[x + 2 + j], kind_at(j))).collect();
        let sret = b.extra[x + 1];
        let done = match name {
            "simd_shuffle" => self.shuffle(i, &ps, ret, &args, sret)?,
            "simd_extract" | "simd_extract_dyn" => Some(self.extract(&ps, ret, &args)?),
            "simd_insert" | "simd_insert_dyn" => Some(self.insert(&ps, &args, sret)?),
            _ => None,
        };
        let value = match done {
            Some(v) => v,
            None => {
                let has_body = fun.has_body();
                match find(g, b, i, fun, &args, &ps, ret, sret, level) {
                    Some(l) if l.parts == 1 => self.from_table(&l, &ps, ret, &args, sret)?,
                    Some(_) if !has_body => return Err(NotYet("a vector in several pieces")),
                    None if !has_body => return Err(NotYet("an intrinsic for vectors")),
                    _ => return Ok(false),
                }
            }
        };
        if let Some(v) = value {
            let k = g.layout(g.inner(ret)).kind;
            let v = if k & FL == 0 && k & 3 < 2 {
                self.extend(v, k)
            } else {
                self.turn(v, holds(k))
            };
            if b.extra[x] & GRET == 0 {
                self.set(i, Held::Value(v));
            } else if sret != NOREF {
                let p = self.place(sret);
                self.store(k, v, p);
            }
        }
        Ok(true)
    }
    /// Gives the number that comes out, if it is one.
    fn from_table(&mut self, l: &Found, ps: &[Ty], ret: Ty, args: &[(Ref, u8)], sret: Ref) -> Res<Option<Value>> {
        let g = self.g;
        let number = |t: Ty| g.layout(g.inner(t)).kind;
        let (kinds, to) = l.kinds.split_once('>').ok_or(PART)?;
        if to == "x" && number(ret) == 0 || matches!(to, "v" | "t") && number(ret) == 0 && sret == NOREF {
            return Err(PART);
        }
        let mut r = Registers::default();
        let (mut vectors, mut numbers) = (0, [RAX, R11, RCX].into_iter());
        for (j, c) in kinds.bytes().enumerate() {
            let (a, k) = args[j];
            let v = match c {
                b'v' | b'u' if c == b'u' || k | number(ps[j]) == 0 => {
                    let size = if c == b'u' {
                        g.layout(g.vector(ps[j]).ok_or(PART)?.0).size
                    } else {
                        g.layout(ps[j]).size
                    };
                    let p = self.place(a);
                    if size < 4 {
                        let v = self.load(8 | size.trailing_zeros() as u8, p);
                        self.widen_to(v, Type::V128)
                    } else {
                        self.load_vector(p, size)?
                    }
                }
                b'v' | b'x' => {
                    let v = if k != 0 {
                        let p = self.place(a);
                        self.load(k, p)
                    } else {
                        let k = number(ps[j]);
                        self.value(a, if k == 0 { Type::I64 } else { holds(k) })
                    };
                    if c == b'x' {
                        r.general[numbers.next().ok_or(PART)? as usize] = Some(v);
                        continue;
                    }
                    self.widen_to(v, Type::V128)
                }
                _ => continue,
            };
            r.vectors[vectors] = Some(v);
            vectors += 1;
        }
        // The number of the call takes the place of the letters.
        let code = l.code.replace("ii", &format!("{:02x}", l.num.unwrap_or(0) as u8));
        let mut rest = &code[..];
        while !rest.is_empty() {
            let (t, next) = take(rest).ok_or(PART)?;
            self.instruction_of(&t, &mut r)?;
            rest = next;
        }
        match to {
            "-" => Ok(None),
            "x" => Ok(Some(r.general[RAX as usize].ok_or(PART)?)),
            "v" => {
                let v = r.vectors[0].ok_or(PART)?;
                let k = number(ret);
                if k != 0 {
                    return Ok(Some(self.widen_to(v, if k & 3 == 3 { Type::F64 } else { Type::F32 })));
                }
                let p = self.place(sret);
                self.store_vector(v, p, g.layout(ret).size)?;
                Ok(None)
            }
            "t" => {
                let p = self.place(sret);
                for (n, from) in [RAX, R11].into_iter().enumerate() {
                    let k = g.layout(g.tuple_of(ret)[n]).kind;
                    let v = r.general[from as usize].ok_or(PART)?;
                    self.store(k, v, behind(p, g.field_off(ret, n as u32) as i32));
                }
                Ok(None)
            }
            _ => Err(PART),
        }
    }
    fn instruction_of(&mut self, t: &Taken, r: &mut Registers) -> Res<()> {
        let map = match t.op.map {
            Map::Plain => 1,
            Map::M38 => 2,
            Map::M3a => 3,
        };
        let prefix = match t.op.prefix {
            Prefix::No => 0,
            Prefix::P66 => 1,
            Prefix::F3 => 2,
            Prefix::F2 => 3,
        };
        let op = t.op.op;
        let (reg, rm) = (t.reg as usize, t.rm as usize);
        // A copy.
        if map == 1 && matches!((prefix, op), (0 | 1, 0x10 | 0x28) | (1 | 2, 0x6f)) {
            r.vectors[reg] = r.vectors[rm];
            return Ok(());
        }
        let gives = if t.is_long { Type::V256 } else { Type::V128 };
        let mut o = VectorOp {
            wide: t.op.wide,
            long: t.is_long,
            number: t.number,
            gives,
            ..plain(map, prefix, op)
        };
        let form = if (map, prefix) == (3, 1) && matches!(op, 0x19 | 0x39) {
            o.reversed = true;
            o.gives = Type::V128;
            Vexed::Two
        } else {
            of_avx2(map, op)
                .filter(|_| prefix == 1)
                .or_else(|| vexed(t.op, false))
                .ok_or(PART)?
        };
        // What nobody has written may be anything.
        let zero = self.number(Type::V128, 0);
        let vector = |r: &Registers, n: usize| r.vectors[n].unwrap_or(zero);
        let second = t.second.map_or(reg, |s| s as usize);
        if map == 1 && matches!(op, 0x57 | 0xef) && second == rm {
            r.vectors[reg] = Some(self.number(gives, 0));
            return Ok(());
        }
        let general = general(map, prefix, op);
        let a = (form == Vexed::Three && general != General::Made).then(|| vector(r, second));
        let word = if t.op.wide { Type::I64 } else { Type::I32 };
        let b = if general == General::Read {
            let v = r.general[rm].ok_or(PART)?;
            self.turn(v, word)
        } else if general == General::MadeLast || o.reversed {
            vector(r, reg)
        } else {
            vector(r, rm)
        };
        match general {
            General::Made => {
                o.gives = word;
                r.general[reg] = Some(self.vector(o, None, b));
                return Ok(());
            }
            General::MadeLast => {
                (o.gives, o.reversed) = (word, true);
                r.general[rm] = Some(self.vector(o, None, b));
                return Ok(());
            }
            _ => {}
        }
        if o.reversed {
            r.vectors[rm] = Some(self.vector(o, None, b));
            return Ok(());
        }
        if map == 1 && matches!(op, 0x71..=0x73) {
            // The place of the first register says which shift it is.
            o.digit = Some(t.reg);
            let to = t.second.map_or(rm, |s| s as usize);
            r.vectors[to] = Some(self.vector(o, None, b));
            return Ok(());
        }
        if form == Vexed::End {
            return Err(PART);
        }
        let mut c = None;
        if map == 2 && op >= 0x96 && !matches!(op, 0xdb..=0xdf) {
            o.keeps = true;
            c = Some(vector(r, reg));
        } else if map == 3 && matches!(op, 0x4a..=0x4c) {
            c = Some(vector(r, (t.number.ok_or(PART)? >> 4) as usize));
            o.number = None;
        } else if map == 2 && t.second.is_none() && matches!(op, 0x10 | 0x14 | 0x15) {
            return Err(PART); // the third operand is always xmm0
        }
        r.vectors[reg] = Some(self.pure(Pure::Vector(o, [a, Some(b), c])));
        Ok(())
    }

    // ---- lanes
    fn high_half(&mut self, v: Value) -> Value {
        let o = VectorOp { reversed: true, long: true, number: Some(1), ..plain(3, 1, 0x39) };
        self.vector(o, None, v)
    }
    fn two_halves(&mut self, low: Value, high: Value) -> Value {
        let low = self.widen_to(low, Type::V256);
        let o = VectorOp { long: true, number: Some(1), gives: Type::V256, ..plain(3, 1, 0x38) };
        self.vector(o, Some(low), high)
    }
    /// A vector of these 16 bytes.
    fn bytes_16(&mut self, l: &[u8; 16]) -> Value {
        let [low, high] = [0, 8].map(|n| i64::from_le_bytes(std::array::from_fn(|i| l[n + i])));
        if (low, high) == (0, 0) {
            return self.number(Type::V128, 0);
        }
        let v = self.number(Type::I64, low);
        let first = self.widen_to(v, Type::V128);
        if low == high {
            return self.vector(plain(1, 1, 0x6c), Some(first), first); // vpunpcklqdq
        }
        let high = self.number(Type::I64, high);
        let second = self.widen_to(high, Type::V128);
        self.vector(plain(1, 1, 0x6c), Some(first), second)
    }
    /// 16 bytes, each from one of `pieces` or 0: number of the piece, and place in it.
    fn gather(&mut self, pieces: &mut dyn FnMut(&mut Self, u32) -> Value, l: &[(u32, u8)]) -> Value {
        let mut used: Vec<u32> = l.iter().map(|x| x.0).collect();
        used.sort();
        used.dedup();
        let mut all: Option<Value> = None;
        for &p in &used {
            let v = pieces(self, p);
            let mask: [u8; 16] = std::array::from_fn(|i| l.get(i).filter(|x| x.0 == p).map_or(0x80, |x| x.1));
            let is_whole = l.iter().enumerate().all(|(i, x)| *x == (p, i as u8));
            let words = |i: usize| l.get(4 * i).map_or(0, |x| x.1 / 4);
            let by_words = used.len() == 1
                && l.iter()
                    .enumerate()
                    .all(|(i, x)| x.1 % 4 == (i % 4) as u8 && x.1 / 4 == l[i & !3].1 / 4);
            let v = if is_whole {
                v
            } else if by_words {
                let number = (0..4).fold(0, |n, i| n | words(i) << (2 * i));
                self.vector(VectorOp { number: Some(number), ..plain(1, 1, 0x70) }, None, v)
            } else {
                let mask = self.bytes_16(&mask);
                self.vector(plain(2, 1, 0x00), Some(v), mask)
            };
            all = Some(match all {
                None => v,
                Some(x) => self.vector(plain(1, 1, 0xeb), Some(x), v),
            });
        }
        match all {
            Some(v) => v,
            None => self.number(Type::V128, 0),
        }
    }
    fn shuffle(&mut self, i: usize, ps: &[Ty], ret: Ty, args: &[(Ref, u8)], sret: Ref) -> Res<Option<Option<Value>>> {
        let (g, b) = (self.g, self.b);
        let no = NotYet("a shuffle of vectors");
        let (Some((e, n)), Some((_, m)), Some(which)) = (g.vector(ps[0]), g.vector(ret), bytes(g, b, args[2].0, i))
        else {
            return Err(no);
        };
        let (z, from, to) = (g.layout(e).size, g.layout(ps[0]).size, g.layout(ret).size);
        if g.layout(g.inner(ps[0])).kind != 0 || g.layout(g.inner(ret)).kind != 0 || sret == NOREF {
            return Err(no);
        }
        if !matches!(from, 4 | 8 | 16 | 32) || !matches!(to, 4 | 8 | 16 | 32) {
            return Err(no);
        }
        // Pieces of 16 bytes: two of each operand.
        let per_operand = from.div_ceil(16);
        let mut all: Vec<(u32, u8)> = vec![];
        for lane in 0..m {
            let word = which.get(4 * lane as usize..4 * lane as usize + 4).ok_or(no)?;
            let j = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
            if j >= 2 * n {
                return Err(no);
            }
            for k in 0..z {
                let at = j % n * z + k;
                all.push((j / n * per_operand + at / 16, (at % 16) as u8));
            }
        }
        let places = [self.place(args[0].0), self.place(args[1].0)];
        let whole = [self.load_vector(places[0], from)?, self.load_vector(places[1], from)?];
        let mut piece = |s: &mut Self, p: u32| {
            let v = whole[(p / per_operand) as usize];
            if per_operand == 1 {
                v
            } else if p % 2 == 1 {
                s.high_half(v)
            } else {
                s.widen_to(v, Type::V128)
            }
        };
        let mut halves: Vec<Value> = vec![];
        for l in all.chunks(16) {
            halves.push(self.gather(&mut piece, l));
        }
        let v = match halves[..] {
            [v] => v,
            [low, high] => self.two_halves(low, high),
            _ => return Err(no),
        };
        let p = self.place(sret);
        self.store_vector(v, p, to)?;
        Ok(Some(None))
    }
    /// A lane, by its number.
    fn extract(&mut self, ps: &[Ty], ret: Ty, args: &[(Ref, u8)]) -> Res<Option<Value>> {
        let (g, b) = (self.g, self.b);
        let k = g.layout(g.inner(ret)).kind;
        let size = g.layout(ps[0]).size;
        if k == 0 || k == KF16 || g.layout(g.inner(ps[0])).kind != 0 {
            return Err(NotYet("a lane of something else"));
        }
        let lg = (k & 3) as u32;
        let p = self.place(args[0].0);
        let Some(c) = constant(g, b, args[1].0) else {
            let index = if args[1].1 != 0 {
                let p = self.place(args[1].0);
                self.load(args[1].1, p)
            } else {
                self.value(args[1].0, Type::I32)
            };
            let index = self.turn(index, Type::I32);
            let index = self.turn(index, Type::I64);
            let by = self.number(Type::I64, lg as i64);
            let at = self.binary(Binary::Shl, index, by);
            let base = self.address(p);
            let at = self.binary(Binary::Add, base, at);
            return Ok(Some(self.load(k, there(at))));
        };
        let mut c = c as u32;
        if !matches!(size, 16 | 32) {
            return Ok(Some(self.load(k, behind(p, (c << lg) as i32))));
        }
        let mut v = self.load_vector(p, size)?;
        if size == 32 {
            let in_half = 16 >> lg;
            v = if c >= in_half {
                self.high_half(v)
            } else {
                self.widen_to(v, Type::V128)
            };
            c %= in_half;
        }
        if k & FL != 0 {
            if c != 0 {
                let l: Vec<(u32, u8)> = (0..16).map(|i| (0, (((c << lg) + i) & 15) as u8)).collect();
                v = self.gather(&mut |_, _| v, &l);
            }
            return Ok(Some(self.widen_to(v, holds(k))));
        }
        let c = Some(c as u8);
        let o = |op, wide, gives| VectorOp { reversed: true, number: c, wide, gives, ..plain(3, 1, op) };
        let v = match lg {
            0 => self.vector(o(0x14, false, Type::I32), None, v),
            1 => self.vector(o(0x15, false, Type::I32), None, v),
            2 => self.vector(o(0x16, false, Type::I32), None, v),
            _ => self.vector(o(0x16, true, Type::I64), None, v),
        };
        Ok(Some(v))
    }
    fn insert(&mut self, ps: &[Ty], args: &[(Ref, u8)], sret: Ref) -> Res<Option<Value>> {
        let (g, b) = (self.g, self.b);
        let (size, k) = (g.layout(ps[0]).size, g.layout(g.inner(ps[2])).kind);
        if k == 0 || k == KF16 || !matches!(size, 8 | 16 | 32) || g.layout(g.inner(ps[0])).kind != 0 || sret == NOREF {
            return Err(NotYet("a lane of something else"));
        }
        let lg = (k & 3) as u32;
        let Some(c) = constant(g, b, args[1].0) else {
            return Err(NotYet("a lane that is set by a number"));
        };
        let mut c = c as u32;
        let p = self.place(args[0].0);
        let old = self.load_vector(p, size)?;
        let new = if args[2].1 != 0 {
            let p = self.place(args[2].0);
            self.load(args[2].1, p)
        } else {
            self.value(args[2].0, holds(k))
        };
        let new = self.turn(new, if lg == 3 { Type::I64 } else { Type::I32 });
        let in_half = 16 >> lg;
        let is_high = c >= in_half;
        let half = match (size, is_high) {
            (32, true) => self.high_half(old),
            _ => self.widen_to(old, Type::V128),
        };
        c %= in_half;
        let (map, op) = [(3, 0x20), (1, 0xc4), (3, 0x22), (3, 0x22)][lg as usize];
        let o = VectorOp { number: Some(c as u8), wide: lg == 3, ..plain(map, 1, op) };
        let mut v = self.vector(o, Some(half), new);
        if size == 32 {
            v = if is_high {
                self.two_halves(old, v)
            } else {
                let high = self.high_half(old);
                self.two_halves(v, high)
            };
        }
        let p = self.place(sret);
        self.store_vector(v, p, size)?;
        Ok(None)
    }
}
