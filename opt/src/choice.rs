//! Two ways that only compute and meet at once become one that computes both and picks: a jump that goes now here, now there costs more
//! than some instructions.
use crate::{
    func::*,
    graph::Graph,
    place::is_free,
    values::{make, simplify},
};

/// What both ways together may compute for nothing.
const SPARE: usize = 3;
/// How many values may be picked.
const PICKS: usize = 2;

pub fn choose(old: &Func) -> Func {
    let mut f = old.clone();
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
/// The way from `b` over `e` to where it goes on, if there is nothing to do on it: its target, and what is passed there.
fn way<'a>(f: &'a Func, g: &Graph, e: &'a Edge) -> Option<&'a Edge> {
    let on_it = &f.blocks[e.to];
    match &on_it.end {
        End::Jump(next) if on_it.steps.is_empty() && on_it.parameters.is_empty() && g.before[e.to].len() == 1 => {
            Some(next)
        }
        _ => None,
    }
}
fn one(f: &mut Func, g: &Graph, b: Block) -> bool {
    let End::Branch(c, yes, no) = &f.blocks[b].end else {
        return false;
    };
    let c = *c;
    let ways = [yes, no].map(|e| [Some(e), way(f, g, e)]);
    // Both to the same block, each at once or over one that does nothing.
    let pairs = ways[0]
        .iter()
        .flatten()
        .flat_map(|x| ways[1].iter().flatten().map(move |y| (*x, *y)));
    let Some((x, y)) = pairs.clone().find(|(x, y)| x.to == y.to) else {
        return false;
    };
    // A loop goes on or not: that is no choice of values.
    if g.dominates(x.to, b) {
        return false;
    }
    let (to, pairs) = (x.to, x.arguments.iter().copied().zip(y.arguments.iter().copied()).collect::<Vec<_>>());
    let differ = pairs.iter().filter(|(x, y)| x != y);
    if differ.clone().count() > PICKS || differ.clone().any(|(x, _)| !f.type_of(*x).is_general()) {
        return false;
    }
    let made = differ.flat_map(|(x, y)| [*x, *y]).map(|v| cost(f, v, SPARE + 1)).sum::<usize>();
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
/// How many instructions it takes to have `v`. It may be that some of them are needed in any case; that is not asked here.
fn cost(f: &Func, v: Value, most: usize) -> usize {
    let Def::Pure(p) = f.values[v].def else { return 0 };
    if is_free(&p) || most == 0 {
        return 0;
    }
    let own = match p {
        Pure::Binary(Binary::FloatDiv, ..) | Pure::Unary(Unary::Sqrt, _) => SPARE,
        Pure::Binary(Binary::Mul | Binary::MulHighUnsigned, ..) => 2,
        _ => 1,
    };
    // Once it is too much, nobody asks how much more.
    p.operands()
        .fold(own, |sum, o| if sum >= most { sum } else { sum + cost(f, o, most - sum) })
}
