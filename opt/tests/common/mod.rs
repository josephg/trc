//! Random bodies.
use derust_opt::{
    build::{Builder, Variable},
    func::*,
};

pub struct Random(pub u64);
impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() >> 33) as usize % n
    }
    pub fn of<T: Copy>(&mut self, l: &[T]) -> T {
        l[self.below(l.len())]
    }
}
pub const INTS: [Type; 4] = [Type::I8, Type::I16, Type::I32, Type::I64];
const FLOATS: [Type; 2] = [Type::F32, Type::F64];
const ODD_FLOATS: [f64; 12] =
    [0.0, -0.0, 1.0, -1.5, 255.0, -129.0, 2147483648.0, 9.3e18, 1.9e19, -1e30, f64::INFINITY, f64::NAN];
pub struct Maker {
    r: Random,
    b: Builder,
    at: Block,
    variables: Vec<(Variable, Type)>,
    slots: Vec<Slot>,
    memory: Variable,
    symbols: Vec<Symbol>,
    traps: Vec<Trap>,
}
/// Slots have three parts of these types; now and then one is touched as something else.
pub const PARTS: [(i32, Type); 4] = [(0, Type::I64), (8, Type::I32), (12, Type::I16), (16, Type::I64)];
impl Maker {
    fn any(&mut self, t: Type) -> Value {
        let l: Vec<Variable> = self.variables.iter().filter(|v| v.1 == t).map(|v| v.0).collect();
        match self.r.below(5) {
            0 if t.is_float() => {
                let x = self.r.of(&ODD_FLOATS);
                let bits = if t == Type::F32 {
                    (x as f32).to_bits() as u64
                } else {
                    x.to_bits()
                };
                self.b.pure(Pure::Const(t, bits))
            }
            0 => {
                let n = self
                    .r
                    .of(&[0, 1, 2, 3, 5, 7, 8, 9, 10, 48, 57, 255, -1, 1 << 31, 12345678912345]);
                self.b.f.number(t, n)
            }
            _ => {
                let x = self.r.of(&l);
                self.b.read(self.at, x)
            }
        }
    }
    fn set(&mut self, v: Value) {
        let t = self.b.f.type_of(v);
        let l: Vec<Variable> = self.variables.iter().filter(|v| v.1 == t).map(|v| v.0).collect();
        let x = self.r.of(&l);
        self.b.write(self.at, x, v);
    }
    /// Which of the many that are no number comes out is nobody's business: it becomes one of them.
    fn known(&mut self, v: Value) -> Value {
        let t = self.b.f.type_of(v);
        let bits = if t == Type::F32 {
            f32::NAN.to_bits() as u64
        } else {
            f64::NAN.to_bits()
        };
        let one = self.b.pure(Pure::Const(t, bits));
        let is_number = self.b.pure(Pure::Compare(Compare::FloatEqual, v, v));
        self.b.pure(Pure::Select(is_number, v, one))
    }
    fn float(&mut self) -> Value {
        use Binary::*;
        let t = self.r.of(&FLOATS);
        let (x, y) = (self.any(t), self.any(t));
        let p = match self.r.below(9) {
            0..=2 => Pure::Binary(self.r.of(&[FloatAdd, FloatSub, FloatMul, FloatDiv]), x, y),
            3 => Pure::Unary(
                self.r.of(&[
                    Unary::FloatNeg,
                    Unary::FloatAbs,
                    Unary::Sqrt,
                    Unary::Floor,
                    Unary::Ceil,
                    Unary::CutOff,
                    Unary::Nearest,
                ]),
                x,
            ),
            4 => {
                let i = self.r.of(&INTS);
                let v = self.any(i);
                Pure::Convert(self.r.of(&[Convert::SignedToFloat, Convert::UnsignedToFloat]), t, v)
            }
            5 | 6 => {
                let i = self.r.of(&INTS);
                Pure::Convert(self.r.of(&[Convert::FloatToSigned, Convert::FloatToUnsigned]), i, x)
            }
            7 => {
                let (from, to) = self.r.of(&[(Type::F32, Type::F64), (Type::F64, Type::F32)]);
                let v = self.any(from);
                Pure::Convert(Convert::FloatToFloat, to, v)
            }
            _ => {
                let q = self.truth();
                Pure::Select(q, x, y)
            }
        };
        let v = self.b.pure(p);
        if self.b.f.type_of(v).is_float() {
            self.known(v)
        } else {
            v
        }
    }
    fn compute(&mut self) -> Value {
        use Binary::*;
        if self.r.below(4) == 0 {
            return self.float();
        }
        let t = self.r.of(&INTS);
        let (x, y) = (self.any(t), self.any(t));
        let p = match self.r.below(8) {
            0..=3 => Pure::Binary(
                self.r
                    .of(&[Add, Sub, Mul, And, Or, Xor, Shl, ShrUnsigned, ShrSigned, RotateRight, MulHighUnsigned]),
                x,
                y,
            ),
            4 => {
                let q = self.truth();
                Pure::Select(q, x, y)
            }
            5 => Pure::Unary(
                self.r
                    .of(&[Unary::LeadingZeros, Unary::TrailingZeros, Unary::CountOnes, Unary::SwapBytes]),
                x,
            ),
            _ => {
                let to = self.r.of(&INTS);
                let o = if to.bits() < t.bits() {
                    Convert::Truncate
                } else {
                    self.r.of(&[Convert::ZeroExtend, Convert::SignExtend])
                };
                if to == t {
                    return x;
                }
                Pure::Convert(o, to, x)
            }
        };
        self.b.pure(p)
    }
    fn truth(&mut self) -> Value {
        use Compare::*;
        if self.r.below(6) == 0 {
            let t = self.r.of(&FLOATS);
            let (x, y) = (self.any(t), self.any(t));
            return self.b.pure(Pure::Compare(
                self.r.of(&[FloatEqual, FloatNotEqual, FloatLess, FloatLessEqual]),
                x,
                y,
            ));
        }
        let t = self.r.of(&INTS);
        let (x, y) = (self.any(t), self.any(t));
        let o = self
            .r
            .of(&[Equal, NotEqual, LessUnsigned, LessEqualUnsigned, LessSigned, LessEqualSigned]);
        let v = self.b.pure(Pure::Compare(o, x, y));
        if self.r.below(4) == 0 {
            let zero = self.b.f.number(Type::BOOL, 0);
            return self.b.pure(Pure::Compare(self.r.of(&[Equal, NotEqual]), v, zero));
        }
        v
    }
    fn part(&mut self) -> (Place, Type) {
        let s = self.r.of(&self.slots);
        let (at, t) = self.r.of(&PARTS);
        let base = self.b.pure(Pure::SlotAddress(s, 0));
        match self.r.below(60) {
            0 => (Place { base, offset: at + 1 }, Type::I8),
            1..=20 => {
                let by = self.b.f.number(Type::I64, at as i64);
                (Place { base: self.b.pure(Pure::Binary(Binary::Add, base, by)), offset: 0 }, t)
            }
            _ => (Place { base, offset: at }, t),
        }
    }
    fn outside(&mut self) -> Place {
        let base = self.b.read(self.at, self.memory);
        Place { base, offset: self.r.below(8) as i32 * 8 }
    }
    fn goes_on(&mut self, b: Block) {
        self.b.f.blocks[self.at].end = End::Jump(Edge { to: b, arguments: vec![] });
    }
    fn branch(&mut self, v: Value) -> (Block, Block) {
        let (x, y) = (self.b.f.block(), self.b.f.block());
        let edge = |to| Edge { to, arguments: vec![] };
        self.b.f.blocks[self.at].end = End::Branch(v, edge(x), edge(y));
        (x, y)
    }
    fn statements(&mut self, n: usize, depth: usize) {
        for _ in 0..n {
            match self.r.below(if depth == 0 { 9 } else { 13 }) {
                0..=2 => {
                    let v = self.compute();
                    self.set(v);
                }
                3 | 4 => {
                    let (p, t) = self.part();
                    let v = self.any(t);
                    self.b.f.step(self.at, Effect::Store(p, v));
                }
                5 | 6 => {
                    let (p, t) = self.part();
                    let v = self.b.f.step(self.at, Effect::Load(t, p))[0];
                    self.set(v);
                }
                7 => {
                    let slots = [self.r.of(&self.slots), self.r.of(&self.slots)];
                    let [to, from] = slots.map(|s| Place { base: self.b.pure(Pure::SlotAddress(s, 0)), offset: 0 });
                    let e = match self.r.below(6) {
                        0 => Effect::Copy { to: self.outside(), from, bytes: 24 },
                        1 => Effect::Copy { to: Place { offset: 16, ..to }, from, bytes: 8 },
                        _ => Effect::Copy { to, from, bytes: 24 },
                    };
                    if !matches!(e, Effect::Copy { bytes: 8, .. }) || slots[0] != slots[1] {
                        self.b.f.step(self.at, e);
                    }
                }
                8 => match self.r.below(3) {
                    0 => {
                        let (p, v) = (self.outside(), self.any(Type::I64));
                        self.b.f.step(self.at, Effect::Store(p, v));
                    }
                    1 => {
                        let p = self.outside();
                        let t = self.r.of(&INTS);
                        let (x, y) = (self.any(t), self.any(t));
                        let e = match self.r.below(8) {
                            0 => Effect::Atomic(t, p, Atomic::Load),
                            1 => Effect::Atomic(t, p, Atomic::Store(x)),
                            2 => Effect::Atomic(t, p, Atomic::Swap(x)),
                            3 => Effect::Atomic(t, p, Atomic::Add(x)),
                            4 => Effect::Atomic(t, p, Atomic::Exchange(x, y)),
                            _ => Effect::Load(t, p),
                        };
                        if let [v] = self.b.f.step(self.at, e)[..] {
                            self.set(v);
                        }
                    }
                    _ => {
                        let mut arguments = vec![self.any(Type::I32), self.any(Type::I64)];
                        if self.r.below(3) == 0 {
                            // More than there are registers for.
                            arguments.extend((0..7).map(|_| self.any(Type::I64)));
                        }
                        // An address that somebody else gets, now and then.
                        if arguments.len() == 2 && self.r.below(12) == 0 {
                            let s = self.r.of(&self.slots);
                            arguments.push(self.b.pure(Pure::SlotAddress(s, 0)));
                        }
                        let seen = if self.r.below(3) == 0 {
                            vec![self.r.of(&self.slots)]
                        } else {
                            vec![]
                        };
                        // The fourth takes nine.
                        let callee = Callee::Symbol(if arguments.len() > 3 {
                            derust_opt::entity::Key::new(3)
                        } else {
                            self.r.of(&self.symbols)
                        });
                        // Nobody who is called here writes anywhere.
                        let is_quiet = self.r.below(3) == 0;
                        let v = self.b.f.step(
                            self.at,
                            Effect::Call {
                                callee,
                                arguments,
                                room: None,
                                results: vec![Type::I32],
                                note: None,
                                seen,
                                is_quiet,
                            },
                        )[0];
                        self.set(v);
                    }
                },
                9 | 10 => {
                    let q = self.truth();
                    let (x, y) = self.branch(q);
                    let end = self.b.f.block();
                    for b in [x, y] {
                        self.at = b;
                        let n = self.r.below(4);
                        self.statements(n, depth - 1);
                        self.goes_on(end);
                    }
                    self.at = end;
                }
                11 if self.r.below(3) == 0 => {
                    // Which of some numbers is it?
                    let t = self.r.of(&INTS);
                    let x = self.any(t);
                    let few = self.b.f.number(t, 15);
                    let x = if self.r.below(3) == 0 {
                        x
                    } else {
                        self.b.pure(Pure::Binary(Binary::And, x, few))
                    };
                    let end = self.b.f.block();
                    for _ in 0..4 + self.r.below(6) {
                        let n = self.r.below(12) as i64 - 1;
                        let n = self.b.f.number(t, n);
                        let q = self.b.pure(Pure::Compare(Compare::Equal, x, n));
                        let (yes, no) = self.branch(q);
                        self.at = yes;
                        let n = self.r.below(3);
                        self.statements(n, 0);
                        self.goes_on(end);
                        self.at = no;
                    }
                    self.goes_on(end);
                    self.at = end;
                }
                11 => {
                    let i = self.b.variable(Type::I32);
                    let start = self.b.f.number(Type::I32, 0);
                    self.b.write(self.at, i, start);
                    let head = self.b.f.block();
                    self.goes_on(head);
                    self.at = head;
                    let (n, times) = (self.b.read(head, i), self.r.below(5) as i64);
                    let most = self.b.f.number(Type::I32, times);
                    let q = self.b.pure(Pure::Compare(Compare::LessUnsigned, n, most));
                    let (inside, end) = self.branch(q);
                    self.at = inside;
                    let k = 1 + self.r.below(4);
                    self.statements(k, depth - 1);
                    let (n, one) = (self.b.read(self.at, i), self.b.f.number(Type::I32, 1));
                    let more = self.b.pure(Pure::Binary(Binary::Add, n, one));
                    self.b.write(self.at, i, more);
                    self.goes_on(head);
                    self.at = end;
                }
                _ => {
                    // A division behind its check, or only the check.
                    let t = self.r.of(&INTS);
                    let (x, y) = (self.any(t), self.any(t));
                    let zero = self.b.f.number(t, 0);
                    let q = self.b.pure(Pure::Compare(Compare::Equal, y, zero));
                    let (bad, good) = self.branch(q);
                    self.b.f.blocks[bad].end = End::Trap(self.r.of(&self.traps));
                    self.at = good;
                    if self.r.below(2) == 0 {
                        let o = self.r.of(&[
                            Division::Unsigned,
                            Division::RemUnsigned,
                            Division::Signed,
                            Division::RemSigned,
                        ]);
                        // The smallest number has no positive one of its size: with that bit away there is none.
                        let most = self.b.f.number(t, (t.mask() >> 1) as i64);
                        let x = self.b.pure(Pure::Binary(Binary::And, x, most));
                        let v = self.b.f.step(good, Effect::Divide(o, x, y))[0];
                        self.set(v);
                    }
                }
            }
        }
    }
}
pub fn body(seed: u64) -> Func {
    use derust_opt::entity::Key;
    let mut b = Builder::default();
    let entry = b.f.block();
    let mut variables = vec![];
    for t in INTS.into_iter().chain(FLOATS) {
        for _ in 0..3 {
            let x = b.variable(t);
            let v = b.f.parameter(entry, t);
            b.write(entry, x, v);
            variables.push((x, t));
        }
    }
    let memory = b.variable(Type::PTR);
    let v = b.f.parameter(entry, Type::PTR);
    b.write(entry, memory, v);
    let slots = (0..4).map(|_| b.f.slots.push(SlotData::new(24, 8))).collect();
    let mut m = Maker {
        r: Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1),
        b,
        at: entry,
        variables,
        slots,
        memory,
        symbols: (0..3).map(Symbol::new).collect(),
        traps: (0..5).map(Trap::new).collect(),
    };
    let n = 4 + m.r.below(16);
    m.statements(n, 3);
    let l = m.variables.clone().into_iter().map(|(x, _)| m.b.read(m.at, x)).collect();
    m.b.f.blocks[m.at].end = End::Return(l);
    if seed % 3 == 0 {
        // All that is outside is found by the last parameter.
        m.b.f.promises = vec![Promise::None; 18];
        m.b.f.promises.push(Promise::Alone);
    }
    m.b.finish()
}
