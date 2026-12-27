//! Checks the result of `inline.rs`, in debug builds and with `VERIFY` in the environment (the fuzzers set it; 2:
//! prints the body): every value is made before it is used and on every way there, uses, ranges and labels are right,
//! and types are known; and all that the passes and codegen take for granted: a pass that breaks such a rule makes
//! wrong code without a word, and mostly somewhere else. Who writes one that relies on a new rule adds it here. Locals
//! that are read and never set are no fault: the payload of a value that is always `None` is one.
use crate::inline::{
    each_ref, kept_from_registers,
    select::{IF, UNLESS},
};
use crate::{glob::*, ir::*};

pub static ON: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| cfg!(debug_assertions) || std::env::var_os("VERIFY").is_some());

pub fn verify(g: &G, b: &Ir, sized: bool, what: &str) {
    let mut wrong: Vec<String> = vec![];
    let n = b.insts.len();
    let (mut uses, mut refs, mut made) = (vec![0u32; n], vec![0u32; b.labels.len()], vec![0u32; n]);
    // Blocks, and what is before each on every way (`idom`): jumps back do not matter for it, as nothing jumps into a
    // loop.
    let mut idom = vec![0u32];
    let mut deep = vec![0u32];
    let mut cur = 0u32;
    let mut dead = false;
    let mut to: Vec<Option<u32>> = vec![None; b.labels.len()];
    let mut at = vec![false; b.labels.len()];
    let meet = |idom: &[u32], deep: &[u32], mut x: u32, mut y: u32| {
        while x != y {
            if deep[x as usize] >= deep[y as usize] {
                x = idom[x as usize];
            } else {
                y = idom[y as usize];
            }
        }
        x
    };
    let mut extra = b.extra.to_vec();
    let (mut block, mut call) = (0u32, 0u32);
    let (mut li, mut open) = (1, vec![0u32; 0]);
    let has = |l: usize, p: usize| {
        b.locals
            .get(l)
            .is_some_and(|x| x.flags & (MEM | PAIR) != 0 || x.start as usize <= p && p <= x.end as usize)
    };
    let is = |t: Ty| t == Ty::NONE || !mods(t).is_local() && !t.is_local();
    for (p, &i) in b.insts.iter().enumerate() {
        let mut i = i;
        if !is(i.ty) {
            wrong.push(format!("%{p}: a type that is not known"));
        }
        match i.op {
            op::LABEL => {
                let l = i.a as usize;
                at[l] = true;
                block = p as u32 + 1;
                let from = match (to[l], dead) {
                    (Some(x), true) => x,
                    (Some(x), false) => meet(&idom, &deep, x, cur),
                    (None, false) => cur,
                    (None, true) => {
                        wrong.push(format!("%{p}: nothing gets here"));
                        0
                    }
                };
                idom.push(from);
                deep.push(deep[from as usize] + 1);
                cur = idom.len() as u32 - 1;
                dead = false;
            }
            op::NOP => {}
            _ if dead => wrong.push(format!("%{p}: behind a jump")),
            _ => {}
        }
        // A choice is made of jumps again where the body is taken in: first all for yes, then all for no.
        if i.op == op::SET && i.x != 0 {
            let before = if p == 0 { op::NOP } else { b.insts[p - 1].op };
            let is_first = before == op::WHEN;
            if !is_first && (before != op::SET || b.insts[p - 1].x == 0) {
                wrong.push(format!("%{p}: depends on a test that is not before it"));
            }
            if !is_first && i.x == IF && b.insts[p - 1].x == UNLESS {
                wrong.push(format!("%{p}: is for yes, behind one for no"));
            }
        }
        if i.op == op::CALLG && is(i.ty) {
            let e = &b.extra[i.b as usize..];
            if e[1] != NOREF && rk(e[1]) != ADDR && kept_from_registers(g, e, res(g, b.ltres, i.ty)) {
                wrong.push(format!("%{p}: its result goes from registers to what is no local"));
            }
        }
        made[p] = cur;
        while li < b.loops.len() && b.loops[li].start as usize <= p {
            let l = b.loops[li];
            if l.end as usize > p {
                open.push(li as u32);
            }
            li += 1;
        }
        while open.last().is_some_and(|l| b.loops[*l as usize].end as usize <= p) {
            open.pop();
        }
        // What is there before a loop, and used in it, is there until its end.
        let reach = |l: usize, wrong: &mut Vec<String>| {
            let x = b.locals[l];
            if x.flags & (MEM | PAIR) == 0 {
                if let Some(o) = open.iter().find(|o| b.loops[**o as usize].start >= x.start) {
                    let e = b.loops[*o as usize].end;
                    if x.end < e && b.loops[x.loopid as usize].end < e {
                        wrong.push(format!("%{p}: l{l} does not reach to the end of the loop"));
                    }
                }
            }
        };
        each_ref(&mut i, &mut extra, |r| {
            let r = *r;
            match rk(r) {
                TMP => {
                    let t = ri(r);
                    if t >= p {
                        wrong.push(format!("%{p}: uses %{t}, which comes later"));
                        return;
                    }
                    uses[t] += 1;
                    let y = b.insts[t];
                    if matches!(
                        y.op,
                        op::NOP
                            | op::WHEN
                            | op::LABEL
                            | op::JMP
                            | op::BRT
                            | op::BRF
                            | op::STORE
                            | op::SET
                            | op::COPY
                            | op::FILL
                    ) {
                        wrong.push(format!("%{p}: uses %{t}, which has no value"));
                    }
                    if meet(&idom, &deep, made[t], cur) != made[t] {
                        wrong.push(format!("%{p}: uses %{t}, which is not made on every way"));
                    }
                    if y.x & CROSS != 0 && y.op != op::STORE {
                        let h = y.x & HINT;
                        let l = if h != HINT {
                            Some(h as usize)
                        } else {
                            b.bigcross.iter().find(|c| c.0 as usize == t).map(|c| c.1 as usize)
                        };
                        if !l.is_some_and(|l| has(l, p) && has(l, t)) {
                            wrong.push(format!("%{p}: uses %{t}, whose local does not reach here"));
                        } else {
                            reach(l.unwrap(), &mut wrong);
                        }
                    } else if (t as u32) < block || (t as u32) < call {
                        wrong.push(format!("%{p}: uses %{t} behind a label or call without a local"));
                    }
                }
                LOC => {
                    let l = ri(r);
                    if l >= b.locals.len() {
                        wrong.push(format!("%{p}: no local {l}"));
                        return;
                    }
                    if b.locals[l].flags & MEM != 0 {
                        wrong.push(format!("%{p}: l{l} is in memory"));
                    }
                    if !has(l, p) {
                        wrong.push(format!("%{p}: l{l} does not reach here"));
                    } else {
                        reach(l, &mut wrong);
                    }
                }
                ADDR => {
                    let l = ri(r);
                    if !b
                        .locals
                        .get(l)
                        .is_some_and(|x| x.flags & (MEM | PAIR) != 0 || l > 0 && b.locals[l - 1].flags & PAIR != 0)
                    {
                        wrong.push(format!("%{p}: l{l} has no address"));
                    }
                }
                _ => {}
            }
        });
        match i.op {
            op::SET => {
                let l = i.a as usize;
                if !has(l, p) {
                    wrong.push(format!("%{p}: l{l} does not reach here"));
                }
                if (b.locals[l].last_mod as usize) < p + 1 {
                    wrong.push(format!("%{p}: l{l} is said to change last at {}", b.locals[l].last_mod));
                }
            }
            op::JMP | op::BRT | op::BRF => {
                let l = if i.op == op::JMP { i.a } else { i.b } as usize;
                refs[l] += 1;
                if !at[l] {
                    to[l] = Some(match to[l] {
                        Some(x) => meet(&idom, &deep, x, cur),
                        None => cur,
                    });
                }
                if i.op == op::JMP {
                    dead = true;
                } else {
                    idom.push(cur);
                    deep.push(deep[cur as usize] + 1);
                    cur = idom.len() as u32 - 1;
                }
            }
            op::RET | op::RETG | op::TRAP => dead = true,
            op::CALL | op::CALLG | op::DROP => call = p as u32,
            _ => {}
        }
    }
    taken_for_granted(g, b, sized, &mut wrong);
    if b.at.windows(2).any(|w| w[0].i >= w[1].i) || b.at.last().is_some_and(|a| a.i as usize >= n) {
        wrong.push("the places of panics are not in order".into());
    }
    for a in b.at {
        if let Some(i) = b.insts.get(a.i as usize) {
            if !(matches!(
                i.op,
                op::ADD
                    | op::SUB
                    | op::MUL
                    | op::DIV
                    | op::REM
                    | op::SHL
                    | op::SHR
                    | op::NEG
                    | op::TRAP
                    | op::CALL
                    | op::CALLG
            ) || (op::CHKIDX..=op::CHKNE).contains(&i.op))
            {
                wrong.push(format!("%{}: has a place, but does not panic", a.i));
            }
        }
    }
    for (p, i) in b.insts.iter().enumerate() {
        if i.uses as u32 != uses[p].min(255) {
            wrong.push(format!("%{p}: {} uses, not {}", uses[p], i.uses));
        }
    }
    for (l, n) in refs.iter().enumerate() {
        if *n != b.labels[l].refs {
            wrong.push(format!("L{l}: {n} jumps, not {}", b.labels[l].refs));
        }
        if *n != 0 && !at[l] {
            wrong.push(format!("L{l} is nowhere"));
        }
    }
    if !wrong.is_empty() {
        if std::env::var_os("VERIFY").is_some_and(|x| x == "2") {
            b.dump(g, what);
        }
        wrong.truncate(12);
        fail(0, format!("internal: {what}: {}", wrong.join("; ")));
    }
}

/// What codegen and the passes rely on, each at one place, and never look at.
/// `sized`: nothing is left of branches for values of other sizes, as `transmute` has them.
fn taken_for_granted(g: &G, b: &Ir, sized: bool, wrong: &mut Vec<String>) {
    let known = |t: Ty| t != Ty::NONE && !mods(t).is_local() && !t.is_local();
    let size = |t: Ty| g.layout(res(g, b.ltres, t)).size as u64;
    // How long local `l` is, if it is in memory and has a size of its own.
    let room = |l: usize| {
        let x = b.locals.get(l)?;
        if l > 0 && b.locals[l - 1].flags & PAIR != 0 {
            return Some(g.pw as u64);
        }
        if x.flags & PAIR != 0 {
            return Some(2 * g.pw as u64);
        }
        if x.ty == NONE {
            return None;
        }
        (known(x.ty) && !g.no_size(res(g, b.ltres, x.ty))).then(|| size(x.ty))
    };
    let mut place = vec![0; b.labels.len()];
    for (p, i) in b.insts.iter().enumerate() {
        if i.op == op::LABEL {
            place[i.a as usize] = p as u32;
        }
    }
    for (p, i) in b.insts.iter().enumerate() {
        // `n` bytes at `r` + `off` are copied or filled. Of single loads and stores nothing can be said: `transmute`
        // and the like have branches for values of other sizes, which are never taken. Copies have a mark there.
        let within = |wrong: &mut Vec<String>, r: Ref, off: u32, n: u64| {
            if sized
                && i.b & PAST == 0
                && r != NOREF
                && rk(r) == ADDR
                && room(ri(r)).is_some_and(|m| off as u64 + n > m)
            {
                wrong.push(format!("%{p}: {n} bytes at l{} + {off}, which is not as long", ri(r)));
            }
        };
        match i.op {
            // Codegen looks for it behind the call, in the second register.
            op::RET2 if p == 0 || !matches!(b.insts[p - 1].op, op::CALL | op::CALLG) => {
                wrong.push(format!("%{p}: a second result that is not behind its call"));
            }
            op::COPY if known(i.ty) => {
                let e = &b.extra[i.a as usize..];
                let n = size(i.ty);
                within(wrong, e[0], e[1], n);
                within(wrong, e[2], e[3], n);
                // It goes in any order, but for one that is read before anything is written.
                if i.x & WHOLE == 0 && e[0] == e[2] && e[1] != e[3] && (e[1].abs_diff(e[3]) as u64) < n {
                    wrong.push(format!("%{p}: copies a part over itself"));
                }
            }
            op::FILL if known(i.ty) => {
                let e = &b.extra[i.a as usize..];
                within(wrong, e[0], e[1], size(i.ty) * e[3] as u64);
            }
            op::CALL | op::CALLG => {
                let e = &b.extra[i.b as usize..];
                let n = (e[0] & NARGS) as usize;
                // The callee writes its result while it may still read what it got.
                if e[1] != NOREF
                    && rk(e[1]) == ADDR
                    && known(i.ty)
                    && !kept_from_registers(g, e, res(g, b.ltres, i.ty))
                    && e[2..2 + n].contains(&e[1])
                {
                    wrong.push(format!("%{p}: its result goes to the place of an argument"));
                }
            }
            op::SET if rk(i.b) == TMP && i.b != NOREF => {
                let value = b.insts[ri(i.b)];
                // A comparison has the type of what it compares, an address that of what is there.
                let from = match value.op {
                    op::EQ..=op::GE | op::ISVAR => t::BOOL,
                    op::ELEM | op::FIELD | op::PADD => t::USIZE,
                    _ => value.ty,
                };
                let to = b.locals[i.a as usize].ty;
                let is_float = |t: Ty| known(t) && g.layout(res(g, b.ltres, t)).kind & FL != 0;
                if known(to) && known(from) && is_float(to) != is_float(from) {
                    wrong.push(format!("%{p}: a float and an integer in one local"));
                }
            }
            _ => {}
        }
        // The flags that it sets have to get to the branch.
        let is_test = (op::EQ..=op::GE).contains(&i.op) || i.op == op::ISVAR;
        if is_test && i.x == FUSED {
            let next = b.insts.get(p + 1);
            let is_read =
                next.is_some_and(|n| matches!(n.op, op::BRT | op::BRF | op::WHEN) && n.a == mk(TMP, p as u32));
            if !is_read || i.uses != 1 {
                wrong.push(format!("%{p}: a test that is not before the only branch on it"));
            }
        }
        // Values from before a loop are there in all of it: nothing gets in but at its start.
        if matches!(i.op, op::JMP | op::BRT | op::BRF) {
            let to = place[if i.op == op::JMP { i.a } else { i.b } as usize];
            let is_start = |l: &LoopRange| b.insts[l.start as usize..to as usize].iter().all(|i| i.op == op::NOP);
            let enters =
                |l: &LoopRange| l.start < to && to < l.end && !(l.start..l.end).contains(&(p as u32)) && !is_start(l);
            if b.loops.iter().skip(1).any(enters) {
                wrong.push(format!("%{p}: jumps into a loop"));
            }
        }
    }
    for (k, l) in b.loops.iter().enumerate().skip(1) {
        let apart = |o: &LoopRange| o.end <= l.start || l.end <= o.start;
        let nested = |o: &LoopRange| o.start <= l.start && l.end <= o.end;
        if l.start > l.end || !b.loops[1..k].iter().all(|o| apart(o) || nested(o)) {
            wrong.push(format!("the loop from %{} is neither within another one nor apart", l.start));
        }
    }
    if b.due.windows(2).any(|w| w[0].0 > w[1].0) {
        wrong.push("what is due in a panic is not in order".into());
    }
    let is_node = |k: u32, below: usize| k == NONE || (k as usize) < below;
    if b.due.iter().any(|d| !is_node(d.1, b.nodes.len())) || b.nodes.iter().enumerate().any(|(k, n)| !is_node(n.up, k))
    {
        wrong.push("what is due in a panic leads nowhere".into());
    }
}
