//! Checks of indexes move out of loops: if all that a loop asks is sure to be fine in each round, which one question before it can tell, a
//! copy runs that does not ask. Else the loop runs as it was, and panics where it has to.
use crate::{
    copy::Copier,
    func::*,
    graph::{Graph, Loop},
    known::reuse,
    map::HashMap,
    values::{make, simplify},
};

/// No longer loops are there twice.
const LARGE: usize = 160;
/// So many checks are asked for in one question.
const CHECKS: usize = 6;
/// Without one check, what the next one needs may be known before the loop.
const ROUNDS: usize = 4;

pub fn ahead(old: &Func) -> Func {
    let mut f = old.clone();
    for _ in 0..ROUNDS {
        let mut is_changed = false;
        // A loop gives two, and the slow one is known by the question before it.
        for _ in 0..Graph::of(&f).loops().len() {
            let Some(new) = change(&f) else { break };
            f = new;
            is_changed = true;
        }
        if !is_changed {
            break;
        }
        // A load at the beginning of the loop may go before it now.
        f = reuse(&f);
    }
    f
}
fn change(f: &Func) -> Option<Func> {
    let g = Graph::of(f);
    let loops = g.loops();
    let is_inner = |l: &&Loop| loops.iter().all(|o| o.head == l.head || !l.inside[o.head]);
    loops.iter().filter(is_inner).find_map(|l| without(f, &g, l))
}
/// `v` is made in the loop, or of what is.
fn depends(f: &Func, l: &Loop, v: Value) -> bool {
    match f.values[v].def {
        Def::Parameter(b) | Def::Result(b) => l.inside[b],
        Def::Pure(p) => p.operands().any(|o| depends(f, l, o)),
    }
}
/// The parameter of the loop that `v` is, and what is added to it that is always the same.
fn index(f: &Func, l: &Loop, v: Value) -> Option<(Value, Option<Value>)> {
    match f.values[v].def {
        Def::Parameter(b) if b == l.head => Some((v, None)),
        Def::Pure(Pure::Binary(Binary::Add, a, b)) => {
            let (a, b) = if depends(f, l, b) { (b, a) } else { (a, b) };
            // One thing only, so that one question tells whether the sum is too large for a number.
            (!depends(f, l, b)).then_some(())?;
            match index(f, l, a)? {
                (i, None) => Some((i, Some(b))),
                _ => None,
            }
        }
        _ => None,
    }
}
/// A block that asks whether an index is too large, whether it goes on if that is so, and the index and the length.
struct Check {
    block: Block,
    goes_on_if: bool,
    parameter: Value,
    more: Option<Value>,
    length: Value,
}
fn check(f: &Func, l: &Loop, block: Block) -> Option<Check> {
    let End::Branch(c, yes, no) = &f.blocks[block].end else {
        return None;
    };
    let is_panic = |e: &Edge| !l.inside[e.to] && matches!(f.blocks[e.to].end, End::Trap(_) | End::Unreachable);
    let goes_on_if = match (is_panic(yes), is_panic(no)) {
        (true, false) if l.inside[no.to] => false,
        (false, true) if l.inside[yes.to] => true,
        _ => return None,
    };
    let (length, i) = match (f.values[*c].def, goes_on_if) {
        (Def::Pure(Pure::Compare(Compare::LessEqualUnsigned, length, i)), false) => (length, i),
        (Def::Pure(Pure::Compare(Compare::LessUnsigned, i, length)), true) => (length, i),
        _ => return None,
    };
    if f.type_of(i) != Type::I64 || depends(f, l, length) {
        return None;
    }
    let (parameter, more) = index(f, l, i)?;
    Some(Check { block, goes_on_if, parameter, more, length })
}
/// How the loop counts: the largest number that the parameter ever is, and a truth without which that is not so.
fn largest(f: &mut Func, back: Block, l: &Loop, parameter: Value, start: Value) -> Option<(Value, Option<Value>)> {
    let n = f.blocks[l.head].parameters.iter().position(|p| *p == parameter)?;
    let End::Branch(c, yes, no) = f.blocks[back].end.clone() else {
        return None;
    };
    let (again, goes_on_if) = if yes.to == l.head { (yes, true) } else { (no, false) };
    let next = *again.arguments.get(n)?;
    let Def::Pure(Pure::Binary(Binary::Add, p, by)) = f.values[next].def else {
        return None;
    };
    if p != parameter {
        return None;
    }
    let Def::Pure(Pure::Compare(o, x, end)) = f.values[c].def else {
        return None;
    };
    // Whether two are the same may be asked either way round.
    let is_turned = end == next && matches!(o, Compare::Equal | Compare::NotEqual);
    let (x, end) = if is_turned { (end, x) } else { (x, end) };
    if x != next || depends(f, l, end) {
        return None;
    }
    let one = f.number(Type::I64, 1);
    let last = make(f, Pure::Binary(Binary::Sub, end, one));
    match (o, goes_on_if) {
        // It goes back only with a number below the end, so it is that or the first.
        (Compare::LessUnsigned, true) => {
            let is_first = make(f, Pure::Compare(Compare::LessEqualUnsigned, end, start));
            Some((make(f, Pure::Select(is_first, start, last)), None))
        }
        (Compare::NotEqual, true) | (Compare::Equal, false) if f.constant(by) == Some(1) => {
            Some((last, Some(make(f, Pure::Compare(Compare::LessUnsigned, start, end)))))
        }
        _ => None,
    }
}
fn without(old: &Func, g: &Graph, l: &Loop) -> Option<Func> {
    let (backs, before): (Vec<Block>, Vec<Block>) = g.before[l.head].iter().partition(|b| l.inside[**b]);
    let ([back], [from]) = (&backs[..], &before[..]) else {
        return None;
    };
    let inside: Vec<Block> = g.order.iter().copied().filter(|b| l.inside[*b]).collect();
    let steps: usize = inside.iter().map(|b| 2 + 2 * old.blocks[*b].steps.len()).sum();
    if steps > LARGE {
        return None;
    }
    let checks: Vec<Check> = inside.iter().filter_map(|b| check(old, l, *b)).take(CHECKS).collect();
    let mut f = old.clone();
    let mut edges = old.blocks[*from].end.edges().filter(|e| e.to == l.head);
    let (start, None) = (edges.next()?.arguments.clone(), edges.next()) else {
        return None;
    };
    // All questions as one, and which checks are answered by it.
    let mut good: Vec<Value> = vec![];
    let mut answered: HashMap<Block, bool> = HashMap::default();
    for c in &checks {
        let Some(n) = f.blocks[l.head].parameters.iter().position(|p| *p == c.parameter) else {
            continue;
        };
        let Some((mut last, only_if)) = largest(&mut f, *back, l, c.parameter, start[n]) else {
            continue;
        };
        good.extend(only_if);
        if let Some(more) = c.more {
            last = make(&mut f, Pure::Binary(Binary::Add, last, more));
            // Not over the largest number, where it would begin at 0 again.
            good.push(make(&mut f, Pure::Compare(Compare::LessEqualUnsigned, more, last)));
        }
        good.push(make(&mut f, Pure::Compare(Compare::LessUnsigned, last, c.length)));
        answered.insert(c.block, c.goes_on_if);
    }
    if answered.is_empty() {
        return None;
    }
    let all = good.into_iter().reduce(|a, b| make(&mut f, Pure::Binary(Binary::And, a, b)))?;
    if f.constant(all) == Some(0) || is_asked(old, g, *from, all) {
        return None;
    }
    let [ask, fast, slow] = [(); 3].map(|_| f.block());
    let to = |to: Block, arguments: &[Value]| Edge { to, arguments: arguments.to_vec() };
    f.blocks[ask].end = End::Branch(all, to(fast, &[]), to(slow, &[]));
    f.blocks[fast].end = End::Jump(to(l.head, &start));
    f.blocks[slow].end = End::Jump(to(l.head, &start));
    let way = f.blocks[*from].end.edges_mut().find(|e| e.to == l.head)?;
    *way = to(ask, &[]);
    let g = Graph::of(&f);
    let mut is_copied = crate::entity::Table::filled(f.blocks.len(), false);
    inside.iter().for_each(|b| is_copied[*b] = true);
    let mut c = Copier::new(&f, &g, is_copied);
    let [quick, as_it_was]: [HashMap<Block, Block>; 2] =
        [(); 2].map(|_| inside.iter().map(|b| (*b, c.block())).collect());
    c.rest(|from, to| if from == fast { quick[&to] } else { as_it_was[&to] });
    for &b in &inside {
        c.write_decided(b, quick[&b], &|_, to| quick[&to], answered.get(&b).copied());
        c.write(b, as_it_was[&b], &|_, to| as_it_was[&to]);
    }
    Some(simplify(&c.finish()))
}
/// Is this asked before the loop already? Then it is the one that runs if it is not so.
fn is_asked(f: &Func, g: &Graph, mut from: Block, asked: Value) -> bool {
    for _ in 0..8 {
        match &f.blocks[from].end {
            End::Branch(c, ..) if *c == asked => return true,
            _ => {}
        }
        match g.before[from][..] {
            [b] => from = b,
            _ => return false,
        }
    }
    false
}
