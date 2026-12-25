//! Bodies made to be as hard for the solver as possible: everything is alive everywhere and every loan gets everywhere after it, in one loop or without one.
//! No program looks like this; they show what the bound is.
use crate::input::*;

/// `n` blocks with a branch each in a loop, `n` variables that live throughout, a loan for each, and `web` relations a block.
/// Every loan meets a conflict in the last block. With `both` lifetimes are invariant. `around`: there is the loop.
pub fn body(n: u32, web: u32, both: bool, around: bool) -> Body {
    let mut b = Body { name: format!("worst_{n}_web{web}{}{}", if both { "_invariant" } else { "" }, if around { "" } else { "_ahead" }), errors: [2, 2], loans: n, ..Body::default() };
    b.flags = vec![if both { FORWARD | BACKWARD } else { FORWARD }; n as usize];
    b.var_start = (0..=n).collect();
    b.var_regions = (0..n).collect();
    let mut events = vec![];
    // Block 0 makes the variables; n + 1 uses them and goes back to 1, if there is a loop, or on to n + 2.
    let mut place = 0;
    let mut add = |b: &mut Body, len: u32, list: &[(u32, u32, u32, u32)], succ: &[u32]| {
        let (start, succ_start) = (events.len() as u32, b.succ.len() as u32);
        events.extend(list.iter().map(|x| Event { point: place + x.0, kind: x.1, a: x.2, b: x.3 }));
        b.succ.extend(succ);
        b.blocks.push(Block { first: place, start, end: events.len() as u32, succ_start, succ_end: b.succ.len() as u32 });
        place += len;
    };
    let defs: Vec<_> = (0..n).map(|v| (0, DEF, v, 0)).collect();
    add(&mut b, 1, &defs, &[1]);
    for i in 0..n {
        let mut list = vec![(1, LOAN, i, i)];
        for w in 0..web {
            let from = (i + w * 7919) % n;
            let to = (from + 1 + w * w * 31) % n;
            if from != to {
                list.push((2, REL, from, to));
            }
        }
        let next = [i + 2, i + 3];
        add(&mut b, 3, &list, &next[..if i + 1 < n { 2 } else { 1 }]);
    }
    let mut list: Vec<_> = (0..n).map(|l| (0, CONFLICT, l, 0)).collect();
    list.extend((0..n).map(|v| (0, USE, v, 0)));
    add(&mut b, 1, &list, &[1, n + 2][!around as usize..]);
    add(&mut b, 1, &[], &[]);
    b.points = place;
    b.events = events;
    b
}
