//! Bodies that put things together in one place of the frame and copy them into others, with branches and loops between: they do the same
//! when places are one.
use derust_opt::{
    entity::Key,
    func::*,
    interp::{run, World},
    slots::unite,
    verify::verify,
};
#[allow(dead_code)]
mod common;
use common::Random;

const SMALL: u32 = 16;
const LARGE: u32 = 40;

struct Maker {
    r: Random,
    f: Func,
    at: Block,
    given: Vec<Value>,
    /// With what is surely written there, a bit for each 8 bytes.
    slots: Vec<(Slot, u32)>,
}
fn to(b: Block) -> Edge {
    Edge { to: b, arguments: vec![] }
}
impl Maker {
    fn place(&mut self, s: usize, word: u32) -> Place {
        let base = self.f.pure(Pure::SlotAddress(self.slots[s].0, 0));
        Place { base, offset: 8 * word as i32 }
    }
    fn words(&self, s: usize) -> u32 {
        self.f.slots[self.slots[s].0].bytes / 8
    }
    fn store(&mut self, s: usize, word: u32) {
        let (p, v) = (self.place(s, word), self.r.of(&self.given.clone()));
        self.f.step(self.at, Effect::Store(p, v));
        self.slots[s].1 |= 1 << word;
    }
    /// Somebody hears of what is there.
    fn show(&mut self, s: usize) {
        for w in 0..self.words(s) {
            if self.slots[s].1 >> w & 1 != 0 && self.r.below(2) == 0 {
                let p = self.place(s, w);
                let v = self.f.step(self.at, Effect::Load(Type::I64, p))[0];
                self.call(vec![v], vec![]);
            }
        }
    }
    fn call(&mut self, arguments: Vec<Value>, seen: Vec<Slot>) -> Value {
        let callee = Callee::Symbol(Key::new(0));
        let e = Effect::Call {
            callee,
            arguments,
            room: None,
            results: vec![Type::I64],
            note: None,
            seen,
            is_quiet: false,
        };
        self.f.step(self.at, e)[0]
    }
    /// One of two ways, as a call says.
    fn branch(&mut self) -> (Block, Block) {
        let v = self.call(vec![], vec![]);
        let some = self.f.number(Type::I64, 1 << 62);
        let q = self.f.pure(Pure::Compare(Compare::LessUnsigned, v, some));
        let (x, y) = (self.f.block(), self.f.block());
        self.f.blocks[self.at].end = End::Branch(q, to(x), to(y));
        (x, y)
    }
    fn statements(&mut self, n: usize, depth: usize) {
        for _ in 0..n {
            let s = self.r.below(self.slots.len());
            match self.r.below(if depth == 0 { 10 } else { 14 }) {
                0 | 1 => {
                    let w = self.r.below(self.words(s) as usize) as u32;
                    self.store(s, w);
                }
                2 => self.show(s),
                3 if self.slots[s].1 == (1 << self.words(s)) - 1 => {
                    self.call(vec![], vec![self.slots[s].0]);
                }
                3..=9 => {
                    // Put together, now and then with something between, and copied.
                    for w in 0..self.words(s) {
                        self.store(s, w);
                        if self.r.below(5) == 0 {
                            self.statements(1, depth.saturating_sub(1));
                        }
                    }
                    let other = self.r.below(self.slots.len());
                    let (n, all) = (self.words(s), self.words(other));
                    if other != s && all >= n {
                        let w = self.r.below((all - n + 1) as usize) as u32;
                        let (from, to) = (self.place(s, 0), self.place(other, w));
                        self.f.step(self.at, Effect::Copy { to, from, bytes: 8 * n });
                        self.slots[other].1 |= ((1 << n) - 1) << w;
                    }
                }
                10..=12 => {
                    let (x, y) = self.branch();
                    let end = self.f.block();
                    let before = self.slots.clone();
                    let mut after = vec![];
                    for b in [x, y] {
                        self.at = b;
                        self.slots = before.clone();
                        let n = self.r.below(3);
                        self.statements(n, depth - 1);
                        self.f.blocks[self.at].end = End::Jump(to(end));
                        after.push(std::mem::take(&mut self.slots));
                    }
                    self.slots = after[0].iter().zip(&after[1]).map(|(a, b)| (a.0, a.1 & b.1)).collect();
                    self.at = end;
                }
                _ => {
                    let head = self.f.block();
                    self.f.blocks[self.at].end = End::Jump(to(head));
                    self.at = head;
                    let (end, inside) = self.branch();
                    let before = self.slots.clone();
                    self.at = inside;
                    let n = 1 + self.r.below(3);
                    self.statements(n, depth - 1);
                    self.f.blocks[self.at].end = End::Jump(to(head));
                    self.slots = before;
                    self.at = end;
                }
            }
        }
    }
}
fn body(seed: u64) -> Func {
    let mut f = Func::default();
    let at = f.block();
    let given = (0..6).map(|_| f.parameter(at, Type::I64)).collect();
    let sizes = [SMALL, SMALL, SMALL, LARGE, LARGE];
    let slots = sizes.map(|n| (f.slots.push(SlotData::new(n, 8)), 0)).to_vec();
    let mut m = Maker { r: Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1), f, at, given, slots };
    for s in 0..m.slots.len() {
        if m.r.below(2) == 0 {
            (0..m.words(s)).for_each(|w| m.store(s, w));
        }
    }
    let n = 1 + m.r.below(5);
    m.statements(n, 2);
    (0..m.slots.len()).for_each(|s| m.show(s));
    m.f.blocks[m.at].end = End::Return(vec![]);
    m.f
}
fn gone(f: &Func) -> usize {
    f.slots.iter().filter(|s| s.1.lies.is_some()).count()
}
#[test]
fn places_that_are_one_hold_the_same() {
    let n: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(20_000);
    let start: u64 = std::env::var("START").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let (mut united, mut slots, mut ended) = (0, 0, 0);
    for seed in start..start + n {
        let f = body(seed);
        assert!(verify(&f).is_empty(), "seed {seed}: {:?}\n{f}", verify(&f));
        let new = unite(f.clone());
        assert!(verify(&new).is_empty(), "seed {seed}: {:?}\n{new}", verify(&new));
        united += (gone(&new) > 0) as usize;
        slots += gone(&new);
        for k in 0..6 {
            // What calls give depends on what they are given, so other numbers take other ways.
            let mut r = Random((seed * 8 + k) | 1);
            let given: Vec<u64> = (0..6).map(|_| r.next()).collect();
            let [a, b] = [&f, &new].map(|f| {
                let mut w = World { memory: vec![0; 128], calls: vec![], seen: vec![] };
                w.calls.push((Callee::Symbol(Key::new(1)), vec![k]));
                let end = run(f, &given, &mut w, 3000);
                (end, w)
            });
            // One that did not end has made another number of steps.
            if [&a, &b].iter().all(|x| x.0 == derust_opt::interp::Outcome::Returned(vec![])) {
                ended += 1;
                assert!(a == b, "seed {seed}, run {k}:\n{f}\n{new}\n{a:?}\n{b:?}");
            }
        }
    }
    println!("{united} of {n} bodies, {slots} slots lie in others, {ended} runs ended");
    assert!(united as u64 * 10 > n && ended as u64 * 2 > n * 6);
}
/// A callee that has kept an address may look there at any later call.
#[test]
fn what_somebody_knows_stays_apart() {
    for is_known in [false, true] {
        let mut f = Func::default();
        let b = f.block();
        let x = f.parameter(b, Type::I64);
        let [part, whole] = [(); 2].map(|_| f.slots.push(SlotData::new(16, 8)));
        let [p, w] = [part, whole].map(|s| f.pure(Pure::SlotAddress(s, 0)));
        let call = |f: &mut Func, arguments| {
            let callee = Callee::Symbol(Key::new(0));
            f.step(
                b,
                Effect::Call {
                    callee,
                    arguments,
                    room: None,
                    results: vec![],
                    note: None,
                    seen: vec![],
                    is_quiet: false,
                },
            );
        };
        let at = |base, offset| Place { base, offset };
        if is_known {
            call(&mut f, vec![w]);
        }
        f.step(b, Effect::Store(at(p, 0), x));
        call(&mut f, vec![]);
        f.step(b, Effect::Store(at(p, 8), x));
        f.step(b, Effect::Copy { to: at(w, 0), from: at(p, 0), bytes: 16 });
        call(&mut f, vec![w]);
        f.blocks[b].end = End::Return(vec![]);
        assert_eq!(gone(&unite(f)), !is_known as usize);
    }
}
