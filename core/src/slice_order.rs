//! TRIAL: puts the instructions of the new reader in an order that `verify.rs` allows: each jump back goes to the
//! beginning of a loop around it. Loops stay in one piece; else what stood first comes first.
use super::slice::*;
use derust_run_world::body::code::{self as lc, Op as LOp};

pub struct Order {
    pub ex: Vec<u32>,
    /// By place in `ex`: behind it, this instruction would run, which does not stand there.
    pub go: Vec<(usize, u32)>,
    /// First instruction of a loop, its place, and the place behind the last one.
    pub loops: Vec<Loop>,
    /// Did it have to be changed?
    pub moved: bool,
}
struct Block {
    from: usize,
    to: usize,
    next: Vec<usize>,
    /// The one of `next` that is reached without a jump.
    on: Option<usize>,
}
fn targets(code: &lc::Code, fun: &lc::FnCode, x: lc::Inst) -> Vec<u32> {
    let l: Vec<u32> = match x.op {
        LOp::Jump => vec![x.a],
        LOp::Unless | LOp::Exit => vec![x.b],
        LOp::Switch => code.cases[x.b as usize..][..x.n as usize].iter().map(|c| c.1.0).collect(),
        _ => vec![],
    };
    l.into_iter().map(|l| fun.labels[l as usize].at).collect()
}
pub fn order(code: &lc::Code, fun: &lc::FnCode, ex: &[u32]) -> Res<Order> {
    let n = fun.insts.len();
    let mut pos = vec![usize::MAX; n];
    ex.iter().enumerate().for_each(|(p, i)| pos[*i as usize] = p);
    let mut heads = vec![false; ex.len() + 1];
    heads[0] = true;
    for (p, i) in ex.iter().enumerate() {
        let x = fun.insts[*i as usize];
        for t in targets(code, fun, x) {
            heads[pos[t as usize]] = true;
        }
        if matches!(x.op, LOp::Jump | LOp::Exit | LOp::Return | LOp::Unreachable | LOp::Unless | LOp::Switch) {
            heads[p + 1] = true;
        }
    }
    let from: Vec<usize> = (0..ex.len()).filter(|p| heads[*p]).collect();
    let block_at = |p: usize| from.partition_point(|f| *f <= p) - 1;
    let mut b: Vec<Block> = vec![];
    for (k, f) in from.iter().enumerate() {
        let to = from.get(k + 1).copied().unwrap_or(ex.len());
        let x = fun.insts[ex[to - 1] as usize];
        let ends = matches!(x.op, LOp::Jump | LOp::Exit | LOp::Return | LOp::Unreachable);
        let on = (!ends && to < ex.len()).then_some(k + 1);
        let mut next: Vec<usize> = on.into_iter().collect();
        next.extend(targets(code, fun, x).into_iter().map(|t| block_at(pos[t as usize])));
        b.push(Block { from: *f, to, next, on });
    }
    // Which blocks are reached, and which jumps lead back to one that is being looked at.
    let (mut state, mut back, mut stack) = (vec![0u8; b.len()], vec![], vec![(0usize, 0usize)]);
    state[0] = 1;
    while let Some((k, i)) = stack.pop() {
        if let Some(&t) = b[k].next.get(i) {
            stack.push((k, i + 1));
            match state[t] {
                0 => {
                    state[t] = 1;
                    stack.push((t, 0));
                }
                1 => back.push((k, t)),
                _ => {}
            }
        } else {
            state[k] = 2;
        }
    }
    let mut before = vec![vec![]; b.len()];
    for k in (0..b.len()).filter(|k| state[*k] != 0) {
        b[k].next.iter().for_each(|t| before[*t].push(k));
    }
    // The loop of each head: all from where one gets back to it.
    let mut heads: Vec<usize> = back.iter().map(|x| x.1).collect();
    heads.sort();
    heads.dedup();
    let mut within: Vec<(usize, Vec<bool>, usize)> = vec![];
    for h in heads {
        let mut is = vec![false; b.len()];
        is[h] = true;
        let mut todo: Vec<usize> = back.iter().filter(|x| x.1 == h).map(|x| x.0).collect();
        while let Some(k) = todo.pop() {
            if !std::mem::replace(&mut is[k], true) {
                if k == 0 {
                    return no("a loop with two ways in");
                }
                todo.extend(&before[k]);
            }
        }
        if (0..b.len()).any(|k| is[k] && k != h && before[k].iter().any(|p| !is[*p])) {
            return no("a loop with two ways in");
        }
        let size = is.iter().filter(|x| **x).count();
        within.push((h, is, size));
    }
    within.sort_by_key(|l| std::cmp::Reverse(l.2));
    // By block the loops around it, the outermost first.
    let around: Vec<Vec<usize>> =
        (0..b.len()).map(|k| (0..within.len()).filter(|l| within[*l].1[k]).collect()).collect();
    let mut wait: Vec<usize> = vec![0; b.len()];
    for k in (0..b.len()).filter(|k| state[*k] != 0) {
        for t in &b[k].next {
            if !back.contains(&(k, *t)) {
                wait[*t] += 1;
            }
        }
    }
    let (mut ready, mut out, mut open) = (vec![0usize], vec![], Vec::<usize>::new());
    let mut left: Vec<usize> = within.iter().map(|l| l.2).collect();
    while !ready.is_empty() {
        while open.last().is_some_and(|l| left[*l] == 0) {
            open.pop();
        }
        // The first that lies in all loops that are open.
        let Some(i) = (0..ready.len()).filter(|i| around[ready[*i]].starts_with(&open)).min_by_key(|i| ready[*i]) else {
            return no("loops that cross");
        };
        let k = ready.swap_remove(i);
        for l in &around[k] {
            left[*l] -= 1;
        }
        open = around[k].clone();
        out.push(k);
        for t in b[k].next.clone() {
            if !back.contains(&(k, t)) {
                wait[t] -= 1;
                if wait[t] == 0 {
                    ready.push(t);
                }
            }
        }
    }
    let (mut new, mut go, mut place) = (vec![], vec![], vec![(0, 0); b.len()]);
    for (i, k) in out.iter().enumerate() {
        place[*k] = (new.len(), new.len() + b[*k].to - b[*k].from);
        new.extend(&ex[b[*k].from..b[*k].to]);
        if let Some(on) = b[*k].on.filter(|on| out.get(i + 1) != Some(on)) {
            go.push((new.len() - 1, ex[b[on].from]));
        }
    }
    let loops = within
        .iter()
        .map(|(h, is, _)| Loop {
            head: ex[b[*h].from],
            from: place[*h].0,
            to: (0..b.len()).filter(|k| is[*k]).map(|k| place[k].1).max().unwrap(),
        })
        .collect();
    Ok(Order { moved: !out.is_sorted(), ex: new, go, loops })
}
