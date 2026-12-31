//! What code and data get to, looked at fn by fn: which imports nobody needs, and which code is certain to be there.
use super::*;

/// Leaves only those of the imported fns `externs` and of `G::cells` that something refers to that `main` gets to. A
/// program does not start if an import does not exist, and to a linker that throws away what nothing uses the others
/// would not matter. The search ends when all are found: mostly at once.
pub fn drop_dead_imports<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<FnPlace, FnId>,
    code_objects: &[(u32, CodeRef)],
    externs: &mut Vec<FnId>,
) {
    use std::collections::{HashMap, HashSet};
    // Whether these are used does not matter, as they exist.
    if g.cells_here().lock().unwrap().iter().all(|x| static_exists(g, x.1)) && externs.iter().all(|f| fn_exists(g, *f))
    {
        return;
    }

    let cells: HashMap<u32, ConstId, Bh> = g.cells_here().lock().unwrap().iter().copied().collect();
    let to_extern = |f: FnId| RelocTarget::Code(CodeRef::of_fn(f));
    let to_cell = |c: u32| RelocTarget::Object(c as usize);
    let mut left: HashSet<RelocTarget, Bh> = externs
        .iter()
        .map(|f| to_extern(*f))
        .chain(cells.keys().map(|c| to_cell(*c)))
        .collect();
    let mut todo: Vec<RelocTarget> = g.roots().into_iter().map(to_extern).collect();
    todo.extend(o.helpers.iter().map(|f| to_extern(*f)));
    todo.extend(o.unwind_parts(g).map(RelocTarget::Code));
    visit(g, cgs, o, fnpos, code_objects, todo, &mut |t| {
        let is_cell = match t {
            RelocTarget::Object(x) if cells.contains_key(&(x as u32)) => true,
            RelocTarget::Object(_) => return Seen::Follow,
            RelocTarget::Code(x) if x.as_instance().is_some() => return Seen::Follow,
            _ => false,
        };
        left.remove(&t);
        if left.is_empty() {
            Seen::Stop
        } else if is_cell {
            Seen::NotItsCode
        } else {
            Seen::Follow
        }
    });

    // Code that never runs calls whatever comes first.
    externs.retain(|&f| !left.contains(&to_extern(f)));
    g.cells_here().lock().unwrap().retain(|c| !left.contains(&to_cell(c.0)));
}

/// The first of the instances and fns in `want` that `main`, a static or an exported fn gets to.
#[cold]
pub fn first_reached<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<FnPlace, FnId>,
    want: &[CodeRef],
) -> Option<CodeRef> {
    let mut todo: Vec<RelocTarget> = g.roots().into_iter().map(|f| RelocTarget::Code(CodeRef::of_fn(f))).collect();
    todo.extend(
        g.own_consts()
            .map(|i| &g.consts[i])
            .filter(|k| k.kind.is_static() && k.obj.peek() != 0)
            .map(|k| RelocTarget::Object(k.obj.peek() as usize)),
    );
    let mut found = None;
    visit(g, cgs, o, fnpos, &o.code_objects, todo, &mut |t| match t {
        RelocTarget::Code(code) if want.contains(&code) => {
            found = Some(code);
            Seen::Stop
        }
        _ => Seen::Follow,
    });
    found
}

/// How `visit` goes on.
enum Seen {
    /// That is enough.
    Stop,
    Follow,
    /// An object that stands for code does not count as that code here.
    NotItsCode,
}

/// Goes through all that is reached from `todo`. `see` gets each object, instance and fn, once; code as
/// `RelocTarget::Code`, however it is referred to. Batches are too coarse for this: a batch has many fns, and only one
/// of them may be reached. So this looks at the part of its relocations that lies within the fn.
fn visit<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<FnPlace, FnId>,
    code_objects: &[(u32, CodeRef)],
    mut todo: Vec<RelocTarget>,
    see: &mut dyn FnMut(RelocTarget) -> Seen,
) {
    let code_of: crate::HashMap<u32, CodeRef, Bh> = code_objects.iter().copied().collect();
    let mut seen_fns = vec![false; g.fns.len()];
    let mut seen_instances = vec![false; g.insts.len()];
    let mut seen_objects = vec![false; g.objs.len()];
    let is_new = |seen: &mut bool| !std::mem::replace(seen, true);

    while let Some(t) = todo.pop() {
        let code = match t {
            RelocTarget::Routine(_) => continue,
            RelocTarget::Object(x) => {
                if !is_new(&mut seen_objects[x]) {
                    continue;
                }
                let next = see(t);
                if matches!(next, Seen::Stop) {
                    return;
                }
                if let Some(c) = code_of.get(&(x as u32)).filter(|_| matches!(next, Seen::Follow)) {
                    todo.push(RelocTarget::Code(*c));
                }
                todo.extend(g.ob(x).relocs.iter().map(|r| RelocTarget::Object(r.1 as usize)));
                continue;
            }
            RelocTarget::Code(x) | RelocTarget::Address(x) => x,
        };

        // Its batch, and the part of the worker's code that is its own.
        let (b, from, to) = if let Some(i) = code.as_instance() {
            if !is_new(&mut seen_instances[i as usize]) {
                continue;
            }
            if matches!(see(RelocTarget::Code(code)), Seen::Stop) {
                return;
            }
            let batch = o.batch_of.get(i).expect("only what the program has is reached");
            (&o.batches[batch.row()], 0, u32::MAX)
        } else {
            let number = code.as_fn().unwrap();
            if !is_new(&mut seen_fns[number.row()]) {
                continue;
            }
            if let Some(own) = g.meant(number).filter(|_| !g.fns[number].has_body()) {
                // Declared here, and in the program under its own name.
                todo.push(RelocTarget::Code(CodeRef::of_fn(own)));
                continue;
            }
            if matches!(see(RelocTarget::Code(code)), Seen::Stop) {
                return;
            }
            if !g.fns[number].has_body() {
                continue;
            }
            match fnpos[number].get() {
                Where::Unmade => continue,
                // Exported by another crate, and no static library asks for it: `order` has left it out.
                Where::Instance(i) if o.batch_of.get(i).is_none() => continue,
                Where::Instance(i) => {
                    todo.push(RelocTarget::Code(CodeRef::of_instance(i)));
                    continue;
                }
                Where::Batch { batch, at } => {
                    let b = &o.batches[batch.row()];
                    // Up to the next one that has its code there.
                    let end = number
                        .nth(1)
                        .run(b.end_fn.behind(number) - 1)
                        .filter(|&f| g.fns[f].has_body() && !g.fns[f].is_generic())
                        .find_map(|f| fnpos[f].batch())
                        .map_or(u32::MAX, |x| x.1);
                    (b, at, end)
                }
            }
        };
        let relocs = b.relocs(cgs);
        let relocs = &relocs[relocs.partition_point(|r| r.at < from)..];
        todo.extend(relocs.iter().take_while(|r| r.at < to).map(|r| r.refers_to()));
        if o.unwinds {
            let for_unwinder = cgs[b.worker as usize].unw().refs_in(from.max(b.start), to.min(b.end));
            todo.extend(for_unwinder.map(RelocTarget::Code));
        }
    }
}
