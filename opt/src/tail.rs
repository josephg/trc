//! A body that calls itself as the last thing it does goes back to its beginning instead.
use crate::{func::*, graph::Graph, known::shared, values::make};
use std::cmp::Ordering;

/// What `b` returns if it does nothing more after its steps, but for going to a block that only returns.
fn returned(f: &Func, b: Block) -> Option<Vec<Value>> {
    match &f.blocks[b].end {
        End::Return(l) => Some(l.clone()),
        End::Jump(e) if f.blocks[e.to].steps.is_empty() => {
            let End::Return(l) = &f.blocks[e.to].end else {
                return None;
            };
            let parameters = &f.blocks[e.to].parameters;
            let passed = |v: &Value| match parameters.iter().position(|p| p == v) {
                Some(n) => Some(e.arguments[n]),
                // Computed from what is passed: not the result itself.
                None => f.constant(*v).map(|_| *v),
            };
            l.iter().map(passed).collect()
        }
        _ => None,
    }
}
/// What the call at the end of `b` passes, if it is one of `own` and its result is what `b` returns.
fn last_call(f: &Func, b: Block, own: Symbol, room: Option<Value>) -> Option<Vec<Value>> {
    let step = f.blocks[b].steps.last()?;
    let Effect::Call { callee: Callee::Symbol(s), arguments, room: to, note: None, seen, .. } = &step.effect else {
        return None;
    };
    let is_last = *s == own && *to == room && seen.is_empty() && returned(f, b)? == step.results;
    is_last.then(|| arguments.iter().copied().chain(room).collect())
}
pub fn to_loops(old: &Func) -> Option<Func> {
    let own = old.own?;
    let g = Graph::of(old);
    let entry = old.entry();
    let parameters = old.blocks[entry].parameters.clone();
    let room = parameters.last().copied().filter(|_| old.has_room);
    let calls: Vec<(Block, Vec<Value>)> = g
        .order
        .iter()
        .filter_map(|b| Some((*b, last_call(old, *b, own, room)?)))
        .collect();
    // Of another size it may be as passed in a register, but not a float for a number.
    let fits = |l: &[Value]| {
        let kinds = |v: Value| (old.type_of(v), old.type_of(v).is_general());
        l.len() == parameters.len()
            && l.iter().zip(&parameters).all(|(v, p)| {
                let ((a, x), (b, y)) = (kinds(*v), kinds(*p));
                a == b || x && y
            })
    };
    // Somebody may have been given an address in the frame, and one round would write over what the last one had there.
    let is_safe = shared(old, &g).iter().all(|s| !*s.1) && calls.iter().all(|c| fits(&c.1));
    if calls.is_empty() || !is_safe {
        return None;
    }
    let mut f = old.clone();
    // The entry stays where nobody comes back to, and all that it did is done in a block behind it.
    let start = f.block();
    for (b, l) in calls {
        f.blocks[b].steps.pop();
        let arguments = l
            .into_iter()
            .zip(&parameters)
            .map(|(v, p)| {
                let (from, to) = (old.type_of(v), old.type_of(*p));
                match from.bits().cmp(&to.bits()) {
                    Ordering::Equal => v,
                    Ordering::Greater => make(&mut f, Pure::Convert(Convert::Truncate, to, v)),
                    Ordering::Less => make(&mut f, Pure::Convert(Convert::ZeroExtend, to, v)),
                }
            })
            .collect();
        f.blocks[b].end = End::Jump(Edge { to: start, arguments });
    }
    let data = f.blocks[entry].clone();
    for v in &data.parameters {
        f.values[*v].def = Def::Parameter(start);
    }
    for v in data.steps.iter().flat_map(|s| &s.results) {
        f.values[*v].def = Def::Result(start);
    }
    f.blocks[start] = data;
    f.blocks[entry] = BlockData { parameters: vec![], steps: vec![], end: End::Unreachable };
    let arguments = parameters.iter().map(|p| f.parameter(entry, old.type_of(*p))).collect();
    f.blocks[entry].end = End::Jump(Edge { to: start, arguments });
    Some(f)
}
