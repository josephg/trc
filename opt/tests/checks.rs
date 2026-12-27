//! Loops that ask before each access whether it is inside do the same, and stop at the same place, when that is asked before them.
use derust_opt::{
    checks::ahead,
    entity::Key,
    func::*,
    interp::{run, Outcome, World, MEMORY},
    values::simplify,
    verify::verify,
};
#[allow(dead_code)]
mod common;
use common::Random;

fn edge(to: Block, arguments: Vec<Value>) -> Edge {
    Edge { to, arguments }
}
/// `for i in start..end` in one of the forms in which such a loop comes, with some accesses that are checked.
fn body(r: &mut Random) -> Func {
    use Type::I64;
    let mut f = Func::default();
    let (entry, first, head, last) = (f.block(), f.block(), f.block(), f.block());
    let given: Vec<Value> = (0..6).map(|_| f.parameter(entry, I64)).collect();
    let memory = f.parameter(entry, Type::PTR);
    let (start, end) = (if r.below(2) == 0 { f.number(I64, 0) } else { given[0] }, given[1]);
    let enter = f.pure(Pure::Compare(Compare::LessUnsigned, start, end));
    // Now and then nobody asks whether there is a first round.
    f.blocks[entry].end = if r.below(5) == 0 {
        End::Jump(edge(first, vec![]))
    } else {
        End::Branch(enter, edge(first, vec![]), edge(last, vec![]))
    };
    let zero = f.number(I64, 0);
    f.blocks[first].end = End::Jump(edge(head, vec![start, zero]));
    let (i, sum) = (f.parameter(head, I64), f.parameter(head, I64));
    let mut at = head;
    let mut now = sum;
    let (three, few) = (f.number(I64, 3), f.number(I64, 7));
    for n in 0..1 + r.below(4) {
        // The length may be in memory, where the loop writes, too.
        let length = match r.below(4) {
            0 => {
                let at_length = Place { base: memory, offset: 8 * r.below(3) as i32 };
                f.step(at, Effect::Load(I64, at_length))[0]
            }
            _ => given[2 + r.below(2)],
        };
        let index = match r.below(5) {
            0 | 1 => i,
            2 | 3 => f.pure(Pure::Binary(Binary::Add, i, given[4 + r.below(2)])),
            _ => {
                let more = r.of(&[1, 2, -1]);
                let more = f.number(I64, more);
                f.pure(Pure::Binary(Binary::Add, i, more))
            }
        };
        let (bad, good) = (f.block(), f.block());
        f.blocks[at].end = if r.below(2) == 0 {
            End::Branch(
                f.pure(Pure::Compare(Compare::LessEqualUnsigned, length, index)),
                edge(bad, vec![]),
                edge(good, vec![]),
            )
        } else {
            End::Branch(
                f.pure(Pure::Compare(Compare::LessUnsigned, index, length)),
                edge(good, vec![]),
                edge(bad, vec![]),
            )
        };
        let told = Effect::Call {
            callee: Callee::Symbol(Symbol::new(0)),
            arguments: vec![index, length],
            room: None,
            results: vec![],
            note: None,
            seen: vec![],
            is_quiet: false,
        };
        f.step(bad, told);
        f.blocks[bad].end = End::Trap(Trap::new(n));
        at = good;
        // What is too far away all the same, no element is: the memory of the test ends.
        let low = f.pure(Pure::Binary(Binary::And, index, few));
        let by = f.pure(Pure::Binary(Binary::Shl, low, three));
        let base = f.pure(Pure::Binary(Binary::Add, memory, by));
        let place = Place { base, offset: 16 };
        if r.below(3) == 0 {
            f.step(at, Effect::Store(place, now));
        } else {
            let v = f.step(at, Effect::Load(I64, place))[0];
            now = f.pure(Pure::Binary(Binary::Add, now, v));
        }
        if r.below(12) == 0 {
            // A way out in the middle.
            let q = f.pure(Pure::Compare(Compare::LessUnsigned, now, given[3]));
            let on = f.block();
            f.blocks[at].end = End::Branch(q, edge(last, vec![]), edge(on, vec![]));
            at = on;
        }
    }
    let by = r.of(&[1, 1, 1, 2, 3]);
    let by = f.number(I64, by);
    let next = f.pure(Pure::Binary(Binary::Add, i, by));
    let back = edge(head, vec![next, now]);
    f.blocks[at].end = match r.below(3) {
        0 => End::Branch(f.pure(Pure::Compare(Compare::NotEqual, next, end)), back, edge(last, vec![])),
        1 => End::Branch(f.pure(Pure::Compare(Compare::Equal, next, end)), edge(last, vec![]), back),
        _ => End::Branch(f.pure(Pure::Compare(Compare::LessUnsigned, next, end)), back, edge(last, vec![])),
    };
    f.blocks[last].end = End::Return(vec![]);
    f
}
#[test]
fn checks_before_the_loop_change_nothing() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (first, n) = (number("START", 1), number("SEEDS", 20_000));
    let (mut changed, mut stopped, mut ended) = (0, 0, 0);
    for seed in first..first + n {
        let mut r = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let f = simplify(&body(&mut r));
        assert!(verify(&f).is_empty(), "seed {seed}: {:?}\n{f}", verify(&f));
        let new = ahead(&f);
        assert!(verify(&new).is_empty(), "seed {seed}: {:?}\n{new}", verify(&new));
        changed += (new.blocks.len() > f.blocks.len()) as usize;
        for _ in 0..12 {
            let small = [0, 1, 2, 3, 5, 8, 9, 20];
            let large = [u64::MAX, u64::MAX - 1, u64::MAX - 6, 1 << 63, 0u64.wrapping_sub(3)];
            let mut l: Vec<u64> = (0..6)
                .map(|_| if r.below(6) == 0 { r.of(&large) } else { r.of(&small) })
                .collect();
            l.push(MEMORY);
            let mut memory: Vec<u8> = (0..3).flat_map(|_| r.of(&small).to_le_bytes()).collect();
            memory.extend((0..104).map(|_| r.next() as u8));
            let [a, b] = [&f, &new].map(|f| {
                let mut w = World { memory: memory.clone(), calls: vec![], seen: vec![] };
                (run(f, &l, &mut w, 2000), w)
            });
            match a.0 {
                Outcome::Endless => continue,
                Outcome::Trapped(_) => stopped += 1,
                _ => ended += 1,
            }
            assert!(a == b, "seed {seed}, given {l:x?}:\n{f}\n{new}\n{a:?}\n{b:?}");
        }
    }
    println!("{changed} of {n} loops changed, {stopped} runs stopped at a check, {ended} ended");
    assert!(changed as u64 * 3 > n && stopped > 1000 && ended > 1000);
}
