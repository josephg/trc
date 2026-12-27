//! A question whose answer is known on some of the ways to it is not asked there: the way goes on at once where it would lead. That is
//! what is left of an `Option` or `Result` that one part of a body makes and the next one takes apart.
use crate::map::HashMap;
use crate::{
    copy::Copier,
    entity::Table,
    func::*,
    graph::Graph,
    ranges::Ranges,
    values::{make, simplify},
};

/// So many steps in front of the question may be there several times.
const STEPS: usize = 6;
/// How often this is done again: what became shorter may lead further.
const ROUNDS: usize = 4;

pub fn shorten(old: &Func) -> Func {
    let mut f = old.clone();
    for _ in 0..ROUNDS {
        match once(&f) {
            Some(new) => f = simplify(&new),
            None => break,
        }
    }
    f
}
/// `v` as it is in block `b` for whoever passes it `given`.
fn with(f: &mut Func, v: Value, b: Block, given: &[Value], known: &mut HashMap<Value, Value>) -> Value {
    if let Some(&n) = known.get(&v) {
        return n;
    }
    let n = match f.values[v].def {
        Def::Parameter(x) if x == b => {
            let n = f.blocks[b].parameters.iter().position(|p| *p == v);
            n.map_or(v, |n| given[n])
        }
        Def::Pure(p) if p.operands().next().is_some() => {
            let p = p.map(|o| with(f, o, b, given, known));
            make(f, p)
        }
        _ => v,
    };
    known.insert(v, n);
    n
}
fn once(old: &Func) -> Option<Func> {
    let g = Graph::of(old);
    let mut f = old.clone();
    // The questions as each way brings them.
    let mut asked: Vec<(Block, Block, Value)> = vec![];
    for &b in &g.order {
        let data = &old.blocks[b];
        let End::Branch(c, ..) = data.end else { continue };
        let is_short = data.steps.len() <= STEPS && !data.steps.iter().any(|s| matches!(s.effect, Effect::Call { .. }));
        let before = &g.before[b];
        let mut from = before.clone();
        from.sort();
        from.dedup();
        // Not where a loop begins: that would become one with two beginnings.
        let is_head = before.iter().any(|x| g.dominates(b, *x));
        if b == old.entry() || !is_short || before.len() < 2 || from.len() != before.len() || is_head {
            continue;
        }
        for x in from {
            let given = old.blocks[x].end.edges().find(|e| e.to == b)?.arguments.clone();
            let c = with(&mut f, c, b, &given, &mut HashMap::default());
            asked.push((x, b, c));
        }
    }
    let mut answers: HashMap<(Block, Block), bool> = HashMap::default();
    let ranges = Ranges::of(&f);
    for (from, b, c) in asked {
        if let Some(is) = ranges.answer_on(c, from, b) {
            answers.insert((from, b), is);
        }
    }
    if answers.is_empty() {
        return None;
    }
    let mut is_copied: Table<Block, bool> = Table::filled(old.blocks.len(), false);
    let mut blocks: Vec<Block> = vec![];
    for &b in &g.order {
        if g.before[b].iter().any(|x| answers.contains_key(&(*x, b))) {
            is_copied[b] = true;
            blocks.push(b);
        }
    }
    let mut c = Copier::new(old, &g, is_copied);
    // One for those who still have to ask, and one for each answer.
    let copies: HashMap<(Block, Option<bool>), Block> = blocks
        .iter()
        .flat_map(|b| [None, Some(true), Some(false)].map(|a| ((*b, a), c.block())))
        .collect();
    let go = |from: Block, to: Block| copies[&(to, answers.get(&(from, to)).copied())];
    c.rest(go);
    for &b in &blocks {
        for answer in [None, Some(true), Some(false)] {
            c.write_decided(b, copies[&(b, answer)], &go, answer);
        }
    }
    Some(c.finish())
}
