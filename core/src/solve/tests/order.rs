//! Puts the blocks of a body in the order that a compiler gives them which writes its log while it goes through the
//! source: ahead, except for the edges back to the start of a loop, and each loop in one piece. rustc numbers its
//! blocks in another way. It is the "weak topological order" of Bourdoncle (1993).
use super::body::*;

struct Search<'a> {
    b: &'a Body,
    number: Vec<u32>, // 0: not seen; MAX: done
    count: u32,
    stack: Vec<u32>,
}

impl Search<'_> {
    /// Adds what is reached from `v`, last things first, to `out`; returns the head of the component of `v`.
    fn visit(&mut self, v: u32, out: &mut Vec<u32>) -> u32 {
        self.stack.push(v);
        self.count += 1;
        self.number[v as usize] = self.count;
        let mut head = self.count;
        let mut in_loop = false;
        for w in self.b.succ_of(v) {
            let n = self.number[*w as usize];
            let m = if n == 0 { self.visit(*w, out) } else { n };
            if m <= head {
                head = m;
                in_loop = true;
            }
        }
        if head == self.number[v as usize] {
            self.number[v as usize] = u32::MAX;
            let mut x = self.stack.pop().unwrap();
            if in_loop {
                while x != v {
                    self.number[x as usize] = 0;
                    x = self.stack.pop().unwrap();
                }
                self.component(v, out);
            }
            out.push(v);
        }
        head
    }

    fn component(&mut self, v: u32, out: &mut Vec<u32>) {
        for w in self.b.succ_of(v) {
            if self.number[*w as usize] == 0 {
                self.visit(*w, out);
            }
        }
    }
}

/// Blocks in the new order. Those that cannot be reached come last.
fn order(b: &Body) -> Vec<u32> {
    let n = b.blocks.len();
    let mut s = Search { b, number: vec![0; n], count: 0, stack: vec![] };
    let mut out = vec![];
    s.visit(0, &mut out);
    out.reverse();
    let mut have = vec![false; n];
    out.iter().for_each(|x| have[*x as usize] = true);
    out.extend((0..n as u32).filter(|x| !have[*x as usize]));
    assert_eq!(out.len(), n);
    out
}

pub fn reorder(b: &Body) -> Body {
    let old = order(b);
    let mut place = vec![0; old.len()];
    old.iter().enumerate().for_each(|(i, x)| place[*x as usize] = i as u32);
    let mut new = Body { blocks: vec![], succ: vec![], events: vec![], ..b.clone() };
    let mut point = vec![0; b.points as usize];
    let mut next = 0;
    for x in &old {
        let block = &b.blocks[*x as usize];
        let (first, start, succ_start) = (next, new.events.len() as u32, new.succ.len() as u32);
        for p in b.points_of(*x as usize) {
            point[p as usize] = next;
            next += 1;
        }
        new.events.extend(
            b.events[block.start as usize..block.end as usize]
                .iter()
                .map(|e| Event { point: point[e.point as usize], ..*e }),
        );
        new.succ.extend(b.succ_of(*x).iter().map(|y| place[*y as usize]));
        new.blocks.push(Block {
            first,
            start,
            end: new.events.len() as u32,
            succ_start,
            succ_end: new.succ.len() as u32,
        });
    }
    for l in [&mut new.nll, &mut new.alpha] {
        l.iter_mut().for_each(|x| x.1 = point[x.1 as usize]);
        l.sort();
    }
    new
}
