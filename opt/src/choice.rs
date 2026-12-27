//! Two ways that only compute and meet at once become one that computes both and picks: a jump that goes now here, now there costs more
//! than some instructions.
use crate::map::{HashMap, HashSet};
use crate::{
    func::*,
    graph::Graph,
    place::is_free,
    values::{make, simplify, simplify_with},
};

/// What both ways together may compute for nothing.
const SPARE: usize = 3;
/// How many values may be picked.
const PICKS: usize = 2;

pub fn choose(old: &Func) -> Func {
    let mut f = both_load(old).unwrap_or_else(|| old.clone());
    // Inner ones first: what they become may be part of an outer one.
    loop {
        let g = Graph::of(&f);
        let mut changed = false;
        for &b in g.order.iter().rev() {
            changed |= one(&mut f, &g, b);
        }
        if !changed {
            return f;
        }
        f = simplify(&f);
    }
}
/// So many blocks in a row that do nothing are looked through.
const EMPTY: usize = 4;
/// `e`, and where the way goes on from there as long as there is nothing to do on it: the targets, and what is passed there.
fn ways(f: &Func, e: &Edge) -> Vec<Edge> {
    let mut l = vec![e.clone()];
    while l.len() <= EMPTY {
        let on_it = &f.blocks[l[l.len() - 1].to];
        match &on_it.end {
            // What it passes was there before it: it has nothing of its own.
            End::Jump(next) if on_it.steps.is_empty() && on_it.parameters.is_empty() => l.push(next.clone()),
            _ => break,
        }
    }
    l
}
/// If both ways begin with the same load, it is done before them.
fn both_load(old: &Func) -> Option<Func> {
    let g = Graph::of(old);
    let mut f = old.clone();
    let mut known: HashMap<Value, Value> = HashMap::default();
    for &b in g.order.iter().rev() {
        let End::Branch(_, yes, no) = &old.blocks[b].end else {
            continue;
        };
        let [yes, no] = [yes.to, no.to];
        if yes == no || g.before[yes].len() != 1 || g.before[no].len() != 1 {
            continue;
        }
        // Their own loads stay where they are, and are known: a load that goes up may go up once more.
        for n in 0.. {
            let [Some(x), Some(y)] = [yes, no].map(|b| f.blocks[b].steps.get(n)) else {
                break;
            };
            let (Effect::Load(t, p), Effect::Load(u, q)) = (&x.effect, &y.effect) else {
                break;
            };
            if (t, p) != (u, q) {
                break;
            }
            let (t, p, from) = (*t, *p, [x.results[0], y.results[0]]);
            let v = f.step(b, Effect::Load(t, p))[0];
            known.extend(from.map(|x| (x, v)));
        }
    }
    (!known.is_empty()).then(|| simplify_with(&f, &known, &HashSet::default()))
}
fn one(f: &mut Func, g: &Graph, b: Block) -> bool {
    let End::Branch(c, yes, no) = &f.blocks[b].end else {
        return false;
    };
    let c = *c;
    let [yes, no] = [yes, no].map(|e| ways(f, e));
    // Both to the same block, each at once or over some that do nothing.
    let mut pairs = yes.iter().flat_map(|x| no.iter().map(move |y| (x, y)));
    let Some((x, y)) = pairs.find(|(x, y)| x.to == y.to) else {
        return false;
    };
    // A loop goes on or not: that is no choice of values.
    if g.dominates(x.to, b) {
        return false;
    }
    let to = x.to;
    let pairs: Vec<(Value, Value)> = x.arguments.iter().copied().zip(y.arguments.iter().copied()).collect();
    let differ = pairs.iter().filter(|(x, y)| x != y);
    if differ.clone().count() > PICKS || differ.clone().any(|(x, _)| !f.type_of(*x).is_general()) {
        return false;
    }
    let there = needed(f, b);
    let made = differ
        .flat_map(|(x, y)| [*x, *y])
        .map(|v| cost(f, v, SPARE + 1, &there))
        .sum::<usize>();
    if made > SPARE {
        return false;
    }
    let arguments = pairs
        .into_iter()
        .map(|(x, y)| if x == y { x } else { make(f, Pure::Select(c, x, y)) })
        .collect();
    f.blocks[b].end = End::Jump(Edge { to, arguments });
    true
}
/// What `b` computes in any case, for its question and its steps.
fn needed(f: &Func, b: Block) -> HashSet<Value> {
    let mut all = HashSet::default();
    let data = &f.blocks[b];
    let mut todo: Vec<Value> = data
        .steps
        .iter()
        .flat_map(|s| s.effect.operands())
        .chain(data.end.operands())
        .collect();
    while let Some(v) = todo.pop() {
        if let (true, Def::Pure(p)) = (all.insert(v), f.values[v].def) {
            todo.extend(p.operands());
        }
    }
    all
}
/// How many instructions it takes to have `v`, if those in `there` are done anyway.
fn cost(f: &Func, v: Value, most: usize, there: &HashSet<Value>) -> usize {
    let Def::Pure(p) = f.values[v].def else { return 0 };
    if is_free(&p) || most == 0 || there.contains(&v) {
        return 0;
    }
    let own = match p {
        Pure::Binary(Binary::FloatDiv, ..) | Pure::Unary(Unary::Sqrt, _) => SPARE,
        Pure::Binary(Binary::Mul | Binary::MulHighUnsigned, ..) => 2,
        _ => 1,
    };
    // Once it is too much, nobody asks how much more.
    p.operands().fold(own, |sum, o| {
        if sum >= most {
            sum
        } else {
            sum + cost(f, o, most - sum, there)
        }
    })
}
