//! Runs a body, slowly and exactly. It is the measure for all stages: before and after one a body has to do the same.
use crate::map::HashMap;
use crate::{entity::Table, func::*};
use std::cell::RefCell;

/// How a run ended.
#[derive(Clone, PartialEq, Debug)]
pub enum Outcome {
    Returned(Vec<u64>),
    Trapped(Trap),
    /// It did something that no valid program does, as reading where nothing is.
    Wrong(String),
    /// More steps than allowed.
    Endless,
}
/// The memory outside of the body, and what was called: together with the outcome all that a body can do.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct World {
    pub memory: Vec<u8>,
    pub calls: Vec<(Callee, Vec<u64>)>,
    /// What each call would have found in the places that it names, had it panicked.
    pub seen: Vec<Vec<u8>>,
}
/// Where `World::memory` begins, and where the frame does.
pub const MEMORY: u64 = 0x1000;
const FRAME: u64 = 0x1_0000_0000;
/// Symbols are this far apart.
const SYMBOL: u64 = 0x100_0000_0000;

struct Run<'a> {
    f: &'a Func,
    world: &'a mut World,
    frame: Vec<u8>,
    slots: Table<Slot, u64>,
    /// Parameters and results; what only computes is computed when asked for.
    held: HashMap<Value, u64>,
    /// What was computed from `held` since that changed.
    computed: RefCell<HashMap<Value, u64>>,
}
/// Runs `f` with `arguments` for `steps` blocks and steps at most.
pub fn run(f: &Func, arguments: &[u64], world: &mut World, mut steps: usize) -> Outcome {
    let mut slots = Table::default();
    let mut size = 0u64;
    for (_, s) in f.slots.iter() {
        size = size.next_multiple_of(s.align.max(1) as u64);
        let _: Slot = slots.push(FRAME + size);
        size += s.bytes as u64;
    }
    for (s, d) in f.slots.iter() {
        let (mut d, mut home, mut at) = (d, s, 0);
        while let Some((into, more)) = d.lies {
            (home, d, at) = (into, &f.slots[into], at + more as u64);
        }
        slots[s] = slots[home] + at;
    }
    let mut r = Run {
        f,
        world,
        frame: vec![0; size as usize],
        slots,
        held: HashMap::default(),
        computed: RefCell::default(),
    };
    let mut block = f.entry();
    let mut passed = arguments.to_vec();
    loop {
        let data = &f.blocks[block];
        if passed.len() != data.parameters.len() {
            return Outcome::Wrong(format!("{block:?} takes another number of values"));
        }
        for (&p, &v) in data.parameters.iter().zip(&passed) {
            r.hold(p, v & f.type_of(p).mask());
        }
        for step in &data.steps {
            steps = match steps.checked_sub(1) {
                Some(n) => n,
                None => return Outcome::Endless,
            };
            if let Err(why) = r.step(step) {
                return Outcome::Wrong(why);
            }
        }
        steps = match steps.checked_sub(1) {
            Some(n) => n,
            None => return Outcome::Endless,
        };
        let edge = match &data.end {
            End::Jump(e) => e,
            End::Branch(v, yes, no) => {
                if r.value(*v) != 0 {
                    yes
                } else {
                    no
                }
            }
            End::Switch(v, l, rest) => usize::try_from(r.value(*v)).ok().and_then(|n| l.get(n)).unwrap_or(rest),
            End::Return(l) => return Outcome::Returned(l.iter().map(|v| r.value(*v)).collect()),
            End::Trap(t) => return Outcome::Trapped(*t),
            End::Unreachable => return Outcome::Wrong("came where nobody gets".into()),
        };
        passed = edge.arguments.iter().map(|v| r.value(*v)).collect();
        block = edge.to;
    }
}
impl Run<'_> {
    fn value(&self, v: Value) -> u64 {
        if let Some(&n) = self.computed.borrow().get(&v) {
            return n;
        }
        let n = self.value_of(v);
        self.computed.borrow_mut().insert(v, n);
        n
    }
    fn hold(&mut self, v: Value, n: u64) {
        self.held.insert(v, n);
        self.computed.get_mut().clear();
    }
    fn value_of(&self, v: Value) -> u64 {
        match self.f.values[v].def {
            Def::Pure(p) => {
                let t = p.operands().next().map_or(Type::I64, |a| self.f.type_of(a));
                match p {
                    Pure::SlotAddress(s, o) => self.slots[s].wrapping_add(o as i64 as u64),
                    Pure::SymbolAddress(s, o) => {
                        use crate::entity::Key;
                        (SYMBOL * (s.index() as u64 + 1)).wrapping_add(o as i64 as u64)
                    }
                    Pure::Select(c, a, b) => self.value(if self.value(c) != 0 { a } else { b }),
                    p => {
                        let l: Vec<u64> = p.operands().map(|o| self.value(o)).collect();
                        compute(&p, t, &l)
                    }
                }
            }
            _ => self.held[&v],
        }
    }
    fn place(&self, p: Place) -> u64 {
        self.value(p.base).wrapping_add(p.offset as i64 as u64)
    }
    fn bytes(&mut self, at: u64, n: u32) -> Result<&mut [u8], String> {
        let (memory, start) = if at >= FRAME {
            (&mut self.frame, FRAME)
        } else {
            (&mut self.world.memory, MEMORY)
        };
        let from = at.checked_sub(start).map(|x| x as usize);
        from.and_then(|x| memory.get_mut(x..x.checked_add(n as usize)?))
            .ok_or(format!("nothing is at {at:#x}"))
    }
    fn step(&mut self, step: &Step) -> Result<(), String> {
        let mut results = vec![];
        match &step.effect {
            Effect::Load(t, _) if t.is_vector() => return Err("vectors are not run here".into()),
            Effect::Load(t, p) => {
                let mut b = [0; 8];
                let n = t.bytes();
                b[..n as usize].copy_from_slice(self.bytes(self.place(*p), n)?);
                results.push(u64::from_le_bytes(b));
            }
            Effect::Store(p, v) => {
                let (n, b) = (self.f.type_of(*v).bytes(), self.value(*v).to_le_bytes());
                self.bytes(self.place(*p), n)?.copy_from_slice(&b[..n as usize]);
            }
            Effect::Copy { to, from, bytes } => {
                let b = self.bytes(self.place(*from), *bytes)?.to_vec();
                self.bytes(self.place(*to), *bytes)?.copy_from_slice(&b);
            }
            Effect::Hide(_) => {}
            Effect::Atomic(t, p, o) => {
                let (at, n) = (self.place(*p), t.bytes() as usize);
                let mut b = [0; 8];
                b[..n].copy_from_slice(self.bytes(at, n as u32)?);
                let old = u64::from_le_bytes(b);
                let new = match o {
                    Atomic::Load => None,
                    Atomic::Store(v) | Atomic::Swap(v) => Some(self.value(*v)),
                    Atomic::Add(v) => Some(old.wrapping_add(self.value(*v))),
                    Atomic::Exchange(a, b) => (old == self.value(*a)).then(|| self.value(*b)),
                };
                if let Some(new) = new {
                    self.bytes(at, n as u32)?.copy_from_slice(&new.to_le_bytes()[..n]);
                }
                if !matches!(o, Atomic::Store(_)) {
                    results.push(old);
                }
            }
            Effect::Divide(o, a, b) => {
                let t = self.f.type_of(*a);
                results.push(divide(*o, t, self.value(*a), self.value(*b)).ok_or("a division that fails")?);
            }
            Effect::Call { callee, arguments, room, results: types, seen, .. } => {
                let mut l: Vec<u64> = arguments.iter().map(|v| self.value(*v)).collect();
                for s in seen {
                    let b = self.bytes(self.slots[*s], self.f.slots[*s].bytes)?.to_vec();
                    self.world.seen.push(b);
                }
                // Whoever is called may read all that is outside.
                self.world.seen.push(self.world.memory.clone());
                l.extend(room.map(|v| self.value(v)));
                if let Callee::Address(v) = callee {
                    l.insert(0, self.value(*v));
                }
                // Something that depends on all that it was given, and on how often it was called.
                let mix = l.iter().fold(self.world.calls.len() as u64 + 1, |h, x| {
                    (h ^ x).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29)
                });
                results.extend(types.iter().enumerate().map(|(i, t)| mix.rotate_left(7 * i as u32) & t.mask()));
                let name = match callee {
                    Callee::Symbol(s) => Callee::Symbol(*s),
                    // Its number may be another one after a stage; its address is in the list.
                    Callee::Address(_) => Callee::Symbol(crate::entity::Key::new(0)),
                };
                self.world.calls.push((name, l));
            }
        }
        for (&r, v) in step.results.iter().zip(results) {
            self.hold(r, v);
        }
        Ok(())
    }
}
fn signed(t: Type, x: u64) -> i64 {
    let n = 64 - t.bits();
    (x << n) as i64 >> n
}
/// `None` if it fails: by 0, or the smallest by -1.
pub fn divide(o: Division, t: Type, a: u64, b: u64) -> Option<u64> {
    let (sa, sb) = (signed(t, a), signed(t, b));
    let too_large = sb == -1 && sa == signed(t, 1 << (t.bits() - 1));
    Some(
        match o {
            Division::Unsigned => a.checked_div(b)?,
            Division::RemUnsigned => a.checked_rem(b)?,
            Division::Signed if !too_large => sa.checked_div(sb)? as u64,
            Division::RemSigned if !too_large => sa.checked_rem(sb)? as u64,
            _ => return None,
        } & t.mask(),
    )
}
/// What `p` gives for operands of type `t` with the bits `l`. Stages use it for folding, so both agree.
pub fn compute(p: &Pure, t: Type, l: &[u64]) -> u64 {
    let real = |x: u64| {
        if t == Type::F32 {
            f32::from_bits(x as u32) as f64
        } else {
            f64::from_bits(x)
        }
    };
    match *p {
        Pure::Const(_, bits) => bits,
        Pure::Unary(o, _) => {
            let a = l[0];
            match o {
                Unary::LeadingZeros => (a.leading_zeros() - (64 - t.bits())) as u64,
                Unary::TrailingZeros => a.trailing_zeros().min(t.bits()) as u64,
                Unary::CountOnes => a.count_ones() as u64,
                Unary::SwapBytes => a.swap_bytes() >> (64 - t.bits()),
                Unary::FloatNeg => a ^ 1 << (t.bits() - 1),
                Unary::FloatAbs => a & !(1 << (t.bits() - 1)),
                Unary::Sqrt if t == Type::F32 => f32::from_bits(a as u32).sqrt().to_bits() as u64,
                Unary::Sqrt => f64::from_bits(a).sqrt().to_bits(),
                Unary::Floor | Unary::Ceil | Unary::CutOff | Unary::Nearest => {
                    let x = real(a);
                    let x = match o {
                        Unary::Floor => x.floor(),
                        Unary::Ceil => x.ceil(),
                        Unary::CutOff => x.trunc(),
                        _ => x.round_ties_even(),
                    };
                    if t == Type::F32 {
                        (x as f32).to_bits() as u64
                    } else {
                        x.to_bits()
                    }
                }
            }
        }
        Pure::Binary(o, ..) => binary(o, t, l[0], l[1]),
        Pure::Compare(o, ..) => {
            let (a, b, sa, sb) = (l[0], l[1], signed(t, l[0]), signed(t, l[1]));
            (match o {
                Compare::Equal => a == b,
                Compare::NotEqual => a != b,
                Compare::LessUnsigned => a < b,
                Compare::LessEqualUnsigned => a <= b,
                Compare::LessSigned => sa < sb,
                Compare::LessEqualSigned => sa <= sb,
                Compare::FloatEqual => real(a) == real(b),
                Compare::FloatNotEqual => real(a) != real(b),
                Compare::FloatLess => real(a) < real(b),
                Compare::FloatLessEqual => real(a) <= real(b),
            }) as u64
        }
        Pure::Convert(o, to, _) => {
            let a = l[0];
            let float = |x64: f64, x32: f32| {
                if to == Type::F32 {
                    x32.to_bits() as u64
                } else {
                    x64.to_bits()
                }
            };
            (match o {
                Convert::Truncate | Convert::ZeroExtend | Convert::Bits => a,
                Convert::SignExtend => signed(t, a) as u64,
                Convert::SignedToFloat => float(signed(t, a) as f64, signed(t, a) as f32),
                Convert::UnsignedToFloat => float(a as f64, a as f32),
                Convert::FloatToFloat if t == Type::F32 => (f32::from_bits(a as u32) as f64).to_bits(),
                Convert::FloatToFloat => (f64::from_bits(a) as f32).to_bits() as u64,
                Convert::FloatToSigned => {
                    let most = (1i128 << (to.bits() - 1)) - 1;
                    (real(a) as i128).clamp(-most - 1, most) as u64
                }
                Convert::Low | Convert::Widen => unreachable!("vectors are not run here"),
                Convert::FloatToUnsigned => (real(a) as u128).min(to.mask() as u128) as u64,
            }) & to.mask()
        }
        Pure::Select(..)
        | Pure::SlotAddress(..)
        | Pure::SymbolAddress(..)
        | Pure::ThreadAddress(_)
        | Pure::Vector(..) => {
            unreachable!("not made of numbers alone")
        }
    }
}
fn binary(o: Binary, t: Type, a: u64, b: u64) -> u64 {
    let n = (b % t.bits() as u64) as u32;
    let float = |f32s: fn(f32, f32) -> f32, f64s: fn(f64, f64) -> f64| match t {
        Type::F32 => f32s(f32::from_bits(a as u32), f32::from_bits(b as u32)).to_bits() as u64,
        _ => f64s(f64::from_bits(a), f64::from_bits(b)).to_bits(),
    };
    (match o {
        Binary::Add => a.wrapping_add(b),
        Binary::Sub => a.wrapping_sub(b),
        Binary::Mul => a.wrapping_mul(b),
        Binary::And => a & b,
        Binary::Or => a | b,
        Binary::Xor => a ^ b,
        Binary::Shl => a << n,
        Binary::ShrUnsigned => a >> n,
        Binary::ShrSigned => (signed(t, a) >> n) as u64,
        Binary::RotateRight if n == 0 => a,
        Binary::RotateRight => a >> n | a << (t.bits() - n),
        Binary::MulHighUnsigned => (a as u128 * b as u128 >> t.bits()) as u64,
        Binary::FloatAdd => float(|a, b| a + b, |a, b| a + b),
        Binary::FloatSub => float(|a, b| a - b, |a, b| a - b),
        Binary::FloatMul => float(|a, b| a * b, |a, b| a * b),
        Binary::FloatDiv => float(|a, b| a / b, |a, b| a / b),
    }) & t.mask()
}
