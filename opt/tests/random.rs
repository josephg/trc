//! Random bodies with branches, loops, places in the frame, copies, calls and traps do the same before and after each stage.
use derust_opt::{
    allocate::{allocate, Machine},
    allocated::check as check_allocation,
    checks::ahead,
    choice::choose,
    copies::forward,
    func::*,
    graph::Graph,
    interp::{run, Outcome, World, MEMORY},
    known::reuse,
    loops::shape,
    memory::promote,
    place::place,
    ranges::decide,
    slots::unite,
    switch::tables,
    values::simplify,
    verify::verify,
    ways::shorten,
    x64::{compile, select::select},
};

mod common;
use common::{body, Random};

fn result(f: &Func, seed: u64) -> (Outcome, World) {
    let mut r = Random(seed | 1);
    let mut world = World { memory: (0..128).map(|_| r.next() as u8).collect(), calls: vec![], seen: vec![] };
    let odd = [0, 1, 2, 255, 1 << 31, u64::MAX];
    let mut l: Vec<u64> = (0..18).map(|_| if r.below(3) == 0 { r.of(&odd) } else { r.next() }).collect();
    l.push(MEMORY);
    let end = run(f, &l, &mut world, 200_000);
    (end, world)
}
/// Calls are given addresses in the frame, which are others after a stage has taken slots away.
fn without_addresses((end, mut world): (Outcome, World)) -> (Outcome, World) {
    for (_, l) in &mut world.calls {
        if l.len() == 3 {
            l.truncate(2);
        }
    }
    (end, world)
}
fn check(name: &str, seed: u64, before: &Func, after: &Func) {
    let wrong = verify(after);
    assert!(wrong.is_empty(), "seed {seed}, {name}: {wrong:#?}\n{before}\n{after}");
    // The body passes an address on: then what a call gives depends on it, and only what comes before can be compared.
    let has_address = |f: &Func| {
        f.blocks.iter().any(|b| {
            b.1.steps
                .iter()
                .any(|s| matches!(&s.effect, Effect::Call { arguments, .. } if arguments.len() == 3))
        })
    };
    if has_address(before) {
        return;
    }
    for run in 0..4 {
        let (a, b) =
            (without_addresses(result(before, seed * 8 + run)), without_addresses(result(after, seed * 8 + run)));
        assert!(!matches!(a.0, Outcome::Wrong(_)), "seed {seed}: the test itself is wrong: {:?}", a.0);
        assert!(a == b, "seed {seed}, {name}: {:?} became {:?}\n{before}\n{after}", a.0, b.0);
    }
}
fn allocates(seed: u64, f: &Func) {
    let code = select(f, &place(f));
    let a = allocate(&code);
    let wrong = check_allocation(&code, &a);
    if !wrong.is_empty() {
        for (n, b) in code.blocks.iter().enumerate() {
            println!("block {n} -> {:?}", b.next);
            for i in b.from..b.to {
                let l = code.operands(i);
                let l: Vec<String> = l
                    .iter()
                    .enumerate()
                    .map(|(k, o)| format!("{:?}={:?}", o.value, a.places[&(i, k)]))
                    .collect();
                println!(
                    "{i}: {:?}  {}\n      before {:?} into {:?}",
                    code.instructions[i],
                    l.join(", "),
                    a.before.get(&i),
                    a.into.get(&i)
                );
            }
        }
        println!("between {:#?}", a.between);
        panic!("seed {seed}: {wrong:#?}");
    }
}
/// The same body with 0 in all its places from the beginning.
fn written_first(mut f: Func) -> Func {
    let entry = f.entry();
    let steps = f.blocks[entry].steps.len();
    let zero = f.number(Type::I64, 0);
    for s in f.slots.keys().collect::<Vec<_>>() {
        let base = f.pure(Pure::SlotAddress(s, 0));
        for n in 0..f.slots[s].bytes / 8 {
            f.step(entry, Effect::Store(Place { base, offset: 8 * n as i32 }, zero));
        }
    }
    f.blocks[entry].steps.rotate_left(steps);
    f
}
fn sizes(f: &Func) -> (usize, usize, usize) {
    let g = Graph::of(f);
    let steps = || g.order.iter().flat_map(|b| &f.blocks[*b].steps);
    let frame = |v: Value| matches!(f.values[v].def, Def::Pure(Pure::SlotAddress(..)));
    let in_frame = steps().filter(|s| match &s.effect {
        Effect::Load(_, p) | Effect::Store(p, _) => frame(p.base),
        Effect::Copy { to, from, .. } => frame(to.base) || frame(from.base),
        _ => false,
    });
    (g.order.len(), steps().count(), in_frame.count())
}
/// Maps in another order make the same code of a body.
#[test]
fn order_of_maps_changes_nothing() {
    let n: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(1500);
    let mut different = vec![];
    for seed in 1..=n {
        let f = body(seed);
        type Stage = fn(&Func) -> Func;
        let all: [(&str, Stage); 10] = [
            ("simplify", simplify),
            ("forward", forward),
            ("promote", promote),
            ("decide", decide),
            ("shorten", shorten),
            ("shape", shape),
            ("choose", choose),
            ("reuse", reuse),
            ("unite", |f| unite(f.clone())),
            ("tables", |f| tables(f.clone())),
        ];
        let mut f = f;
        for (name, stage) in all {
            let l: Vec<String> = [0, 1, 2, 3]
                .map(|order| {
                    derust_opt::map::other_order(order * 0x1234_5678_9abc_def1);
                    stage(&f).to_string()
                })
                .into();
            derust_opt::map::other_order(0);
            if l.iter().any(|x| *x != l[0]) {
                different.push((seed, name));
            }
            f = stage(&f);
        }
        let l = [0, 1, 2].map(|order| {
            derust_opt::map::other_order(order * 0x1234_5678_9abc_def1);
            compile(&f).bytes
        });
        derust_opt::map::other_order(0);
        if l.iter().any(|x| *x != l[0]) {
            different.push((seed, "machine code"));
        }
    }
    assert!(different.is_empty(), "{} bodies: {:?}", different.len(), &different[..different.len().min(20)]);
}
#[test]
fn stages_change_nothing() {
    let n: u64 = std::env::var("SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(1500);
    let start: u64 = std::env::var("START").ok().and_then(|n| n.parse().ok()).unwrap_or(1);
    let mut all = [(0, 0, 0); 3];
    let mut slots_gone = 0;
    for seed in start..start + n {
        let f = body(seed);
        assert!(verify(&f).is_empty(), "seed {seed}: {:?}\n{f}", verify(&f));
        let simple = simplify(&f);
        check("simplify", seed, &f, &simple);
        let copied = forward(&simple);
        check("forward", seed, &simple, &copied);
        let values = promote(&copied);
        check("promote", seed, &copied, &values);
        let end = simplify(&values);
        check("simplify again", seed, &values, &end);
        let decided = decide(&end);
        check("decide", seed, &end, &decided);
        let short = shorten(&decided);
        check("shorten", seed, &decided, &short);
        let shaped = shape(&short);
        check("shape", seed, &short, &shaped);
        let moved = ahead(&reuse(&shaped));
        check("ahead", seed, &shaped, &moved);
        let chosen = choose(&moved);
        check("choose", seed, &moved, &chosen);
        let once = reuse(&chosen);
        check("reuse", seed, &chosen, &once);
        let end = reuse(&once);
        check("reuse again", seed, &once, &end);
        let fewer = forward(&end);
        check("forward again", seed, &end, &fewer);
        // What a body reads that nobody has written is another thing once two places are one; no valid program does that.
        let fewer = written_first(fewer);
        let united = unite(fewer.clone());
        check("unite", seed, &fewer, &united);
        slots_gone += united.slots.iter().filter(|s| s.1.lies.is_some()).count();
        let end = tables(united);
        check("tables", seed, &fewer, &end);
        for f in [&f, &end] {
            allocates(seed, f);
        }
        for (sum, f) in all.iter_mut().zip([&f, &simple, &end]) {
            let s = sizes(f);
            *sum = (sum.0 + s.0, sum.1 + s.1, sum.2 + s.2);
        }
    }
    println!("{slots_gone} slots lie in others");
    println!(
        "blocks, steps, of these in the frame: at first {:?}, simplified {:?}, with values {:?}",
        all[0], all[1], all[2]
    );
    assert!(all[2].2 * 2 < all[1].2, "hardly anything has left the frame");
}
