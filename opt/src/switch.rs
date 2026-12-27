//! Questions one after the other about the same number become a table of where to go. The last stage before the machine.
use crate::{func::*, graph::Graph, values::make};

/// From so many questions on. A table takes a load and a jump that is harder to foresee.
const CASES: usize = 5;
/// The table may be so many times as long as there are cases.
const SPARSE: u64 = 4;

/// If `b` asks whether something is a certain number: what, which, and where it goes if so, and if not.
fn question(f: &Func, b: Block) -> Option<(Value, u64, &Edge, &Edge)> {
    let End::Branch(c, yes, no) = &f.blocks[b].end else {
        return None;
    };
    let Def::Pure(Pure::Compare(o, x, n)) = f.values[*c].def else {
        return None;
    };
    let n = f.constant(n)?;
    match o {
        Compare::Equal => Some((x, n, yes, no)),
        Compare::NotEqual => Some((x, n, no, yes)),
        _ => None,
    }
}
pub fn tables(mut f: Func) -> Func {
    let g = Graph::of(&f);
    // Does this block only ask, for the one before it?
    let only_asks = |f: &Func, b: Block| {
        let d = &f.blocks[b];
        d.steps.is_empty() && d.parameters.is_empty() && g.before[b].len() == 1
    };
    let mut is_done = crate::entity::Table::filled(f.blocks.len(), false);
    for &b in &g.order {
        if is_done[b] {
            continue;
        }
        let Some((x, ..)) = question(&f, b) else { continue };
        let mut cases: Vec<(u64, Edge)> = vec![];
        let mut inside = vec![];
        let mut at = b;
        let mut rest = None;
        while let Some((_, n, yes, no)) = question(&f, at).filter(|q| q.0 == x) {
            if cases.iter().all(|c| c.0 != n) {
                cases.push((n, yes.clone()));
            }
            inside.push(at);
            rest = Some(no.clone());
            if !no.arguments.is_empty() || !only_asks(&f, no.to) {
                break;
            }
            at = no.to;
        }
        let Some(rest) = rest.filter(|_| cases.len() >= CASES) else {
            continue;
        };
        let least = cases.iter().map(|c| c.0).min().unwrap_or(0);
        let most = cases.iter().map(|c| c.0).max().unwrap_or(0);
        if most - least >= SPARSE * cases.len() as u64 {
            continue;
        }
        let t = f.type_of(x);
        let start = f.number(t, least as i64);
        let from_start = make(&mut f, Pure::Binary(Binary::Sub, x, start));
        let index = match t {
            Type::I64 => from_start,
            _ => make(&mut f, Pure::Convert(Convert::ZeroExtend, Type::I64, from_start)),
        };
        let of = |n: u64| cases.iter().find(|c| c.0 == n).map_or(&rest, |c| &c.1).clone();
        let ways = (least..=most).map(of).collect();
        inside.iter().for_each(|x| is_done[*x] = true);
        f.blocks[b].end = End::Switch(index, ways, rest);
    }
    f
}
