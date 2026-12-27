//! Checks the result of `inline.rs`, in debug builds and with `VERIFY` in the environment (the fuzzers set it; 2:
//! prints the body): every value is made before it is used and on every way there, uses, ranges and labels are right,
//! and types are known. Locals that are read and never set are no fault: the payload of a value that is always `None`
//! is one.
use crate::inline::{
    each_ref, kept_from_registers,
    select::{IF, UNLESS},
};
use crate::{glob::*, ir::*};

pub static ON: std::sync::LazyLock<bool> =
    std::sync::LazyLock::new(|| cfg!(debug_assertions) || std::env::var_os("VERIFY").is_some());

pub fn verify(g: &G, b: &Ir, what: &str) {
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
    let is = |t: Ty| t == NONE || mods(t) & LOCAL == 0 && t & LOCAL == 0;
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
