//! Uses of places that are borrowed. For a body in danger (`loans.rs`) this writes the log of its graph: places,
//! variables, loans, conflicts, and the relations of `regions.rs`. `solve` finds the conflicts that are errors in it;
//! here they get their messages.
use super::{
    borrowck::{SHOW, TRAIL},
    graph::*,
    loans::*,
    regions::*,
    solve::{
        log::{Loan, Log, Region, Start, Var, BACKWARD, FORWARD, UNIVERSAL},
        Rules,
    },
    trail::*,
    *,
};

/// A loan of the log: the event that makes it, its place, and whether it is for a change. `begins`: where that change
/// begins, if later.
struct Loaned {
    ev: u32,
    of: u32,
    change: bool,
    begins: u32,
    at: u32,
}
/// What happens at a place of the log: number of the statement, the place that is accessed, how, and the loan whose
/// change begins with it.
struct Hit {
    st: u32,
    at: u32,
    of: u32,
    way: Way,
    by: u32,
}

/// What is written about one graph.
#[derive(Default)]
struct Writer {
    /// Per event its place, or `NONE`.
    of_event: Vec<u32>,
    /// Where all variables are gone that nothing before that ends, see `Graph::lost`, or 0.
    exit: u32,
    /// Per root its number as a variable, or `NONE`.
    var: Vec<u32>,
    /// And one that is used where its drop uses lifetimes.
    drop: Vec<u32>,
    /// The statements where that is, see `dropck.rs`.
    drops: Vec<u32>,
    /// The places that these drop.
    dropped: Vec<bool>,
    /// The places after which a variable has no value, while it may have one further on by another way.
    gone: Vec<(u32, u32)>,
    /// Variables for what was copied from behind a pointer: root of the pointer, variable of the log.
    copies: Vec<(u32, u32)>,
    /// Per root that closures may be in, the variable for these; empty if there is none.
    clos: Vec<u32>,
    loans: Vec<Loaned>,
    /// Per root its first loan, and per loan the next one of the same root.
    first: Vec<u32>,
    next: Vec<u32>,
    /// The same of those for a change alone: what only reads conflicts with no other.
    first_change: Vec<u32>,
    next_change: Vec<u32>,
    /// The regions that a loan may come to, and per root whether one of them is in its type.
    reached: Vec<bool>,
    holds: Vec<bool>,
    hits: Vec<Hit>,
}
impl Writer {
    fn loans_in(&self, root: u32) -> impl Iterator<Item = u32> + '_ {
        let mut i = self.first[root as usize];
        std::iter::from_fn(move || {
            let r = i;
            if r != NONE {
                i = self.next[r as usize];
            }
            (r != NONE).then_some(r)
        })
    }
    /// Those of them that an access may conflict with.
    fn loans_against(&self, root: u32, way: Way) -> impl Iterator<Item = u32> + '_ {
        let (first, next) = if way.against(false) {
            (&self.first, &self.next)
        } else {
            (&self.first_change, &self.next_change)
        };
        let mut i = first[root as usize];
        std::iter::from_fn(move || {
            let r = i;
            if r != NONE {
                i = next[r as usize];
            }
            (r != NONE).then_some(r)
        })
    }
}

impl Maker<'_, '_> {
    /// The errors about borrows.
    pub fn borrowed(&mut self) -> Vec<(u32, String)> {
        let mut out = vec![];
        let f = self.fx.cur;
        let Some(f) = f else { return out };
        for i in 0..self.fx.tl.within.len() {
            out.extend(self.indexed(self.fx.tl.within[i]));
        }
        for i in 0..self.fx.tl.bounded.len() {
            out.extend(self.unbounded(self.fx.tl.bounded[i]));
        }
        for i in 0..self.fx.tl.at_pats.len() {
            self.bound_twice(self.fx.tl.at_pats[i], &mut out);
        }
        let closures = self.fx.tl.clos != 0;
        if !closures {
            let risky = self.risky(None);
            if self.g.bck >= SHOW {
                eprintln!("  {}", if risky { "risky" } else { "no conflicts" });
            }
            if risky && self.g.bck >= SHOW {
                self.why_risky();
            }
            if !risky {
                return out;
            }
            self.read_again();
            if let Some((tk, why)) = self.w.gaps.first() {
                out.push((*tk, format!("the borrow checker does not understand this: {why}")));
                return out;
            }
        }
        let mut lives: Option<Lives> = None;
        for i in 0..self.w.done.len() {
            let gr = std::mem::take(&mut self.w.done[i]);
            self.inner = self.kept_by(&gr);
            let risky = !closures || self.risky(Some(&gr));
            if closures && self.g.bck >= SHOW {
                eprintln!("  {}", if risky { "risky" } else { "no conflicts" });
            }
            if risky {
                if lives.is_none() {
                    lives = self.fx.known_sig(f).map(|s| self.relations(&s));
                }
                if let Some(s) = &mut lives {
                    self.solve(s, &gr, &mut out);
                }
            }
            self.w.done[i] = gr;
        }
        self.inner = None;
        self.w.lives = lives;
        out
    }
    /// An own `Index` borrows its base before the index is read, which the events from .. to do. The place `n` is what
    /// it leads to: if that is changed the base is borrowed for a change.
    fn indexed(&self, (n, from, to): (u32, u32, u32)) -> Option<(u32, String)> {
        let l = &self.fx.tl.l;
        let behind = |mut x: u32| loop {
            if x == n {
                return true;
            }
            if x == NONE {
                return false;
            }
            x = self.nodes[x as usize].par;
        };
        // The next time that it is named: another index of the same base is the same place.
        let change = l[to as usize..]
            .iter()
            .find(|e| {
                matches!(e.k, K::Use | K::Look | K::Test | K::Ref | K::Mut | K::Set | K::Change) && behind(e.node)
            })
            .map(|e| matches!(e.k, K::Mut | K::Set | K::Change))?;
        let of = self.needed(n).0;
        if self.forgotten(of) {
            return None;
        }
        l[from as usize..to as usize].iter().find_map(|e| {
            let way = match e.k {
                K::Use | K::Look => Way::Read,
                K::Ref => Way::Share,
                K::Mut => Way::Lend,
                K::Set | K::Change => Way::Set,
                _ => return None,
            };
            let x = self.needed(e.node);
            let way = match way {
                _ if !x.1 => way,
                Way::Read => Way::Share,
                Way::Set => Way::Lend,
                _ => way,
            };
            (way.against(change) && self.meets(of, x.0, way.depth()))
                .then(|| (e.tk, self.conflict_of(change, x.0, way)))
        })
    }
    /// The place `n` is an element of an array or slice, whose index the events from .. to read. If another index leads
    /// to the array, that was looked for within the bounds of a slice, which these must leave as it is: rustc's shallow
    /// fake borrow of each pointer on the way to the slice.
    fn unbounded(&self, (n, from, to): (u32, u32, u32)) -> Option<(u32, String)> {
        let mut pointers = vec![];
        let (mut i, mut within) = (self.nodes[n as usize].par, false);
        while self.nodes[i as usize].par != NONE {
            let x = &self.nodes[i as usize];
            match x.el {
                El::Over => break,
                El::Index => {
                    let t = self.ty(x.par);
                    within = t != Ty::NONE && mods(t) == 0 && matches!(self.g.tys[t], Tk::Slice(_));
                }
                El::Deref if within => pointers.push(x.par),
                _ => {}
            }
            i = x.par;
        }
        self.fx.tl.l[from as usize..to as usize].iter().find_map(|e| {
            let assigns = matches!(e.k, K::Set | K::Change) && !self.nodes[e.node as usize].over;
            if !assigns && !matches!(e.k, K::Set | K::Change | K::Mut) {
                return None;
            }
            let x = self.needed(e.node).0;
            let hit = |p: &u32| (x == *p || !self.is_in(x, *p)) && self.meets(*p, x, Depth::Shallow);
            pointers.iter().find(|p| hit(p)).map(|_| {
                let what = if assigns { "assign" } else { "mutably borrow" };
                (e.tk, format!("cannot {what} `{}` in indexing expression", self.name_of(x)))
            })
        })
    }
    /// `a @ pattern`, whose pattern begins at the event `from`: rustc's rules for what `a`, bound at the event `own`,
    /// and the names in the pattern may be. It asks no more than the pattern, not how they are used.
    fn bound_twice(&mut self, (from, own): (u32, u32), out: &mut Vec<(u32, String)>) {
        let mode = |e: &Ev| (e.x & !OF_PARAM) as u32;
        let own_at = self.fx.tl.l[own as usize];
        let El::Var(tk) = self.nodes[own_at.node as usize].el else {
            return;
        };
        let (by, moves) = (mode(&own_at), self.moves(own_at.node));
        let (mut lent, mut changed, mut moved) = (false, false, false);
        for i in from..own {
            let e = self.fx.tl.l[i as usize];
            if e.k == K::Bind {
                match mode(&e) {
                    REF => lent = true,
                    MUTREF => changed = true,
                    _ => moved |= self.moves(e.node),
                }
            }
        }
        let mut wrong = |on: bool, msg: &str| {
            if on {
                out.push((tk, msg.to_string()));
            }
        };
        match by {
            REF => wrong(changed, "cannot borrow value as mutable because it is also borrowed as immutable"),
            MUTREF => {
                wrong(changed, "cannot borrow value as mutable more than once at a time");
                wrong(lent, "cannot borrow value as immutable because it is also borrowed as mutable");
            }
            _ => return wrong(moves && (lent || changed), "borrow of moved value"),
        }
        wrong(moved, "cannot move out of value because it is borrowed");
    }
    /// For `-C borrowck=show`: why it is in danger.
    fn why_risky(&self) {
        let l = &self.fx.tl.l;
        let text = |i: u32| {
            let Some(e) = l.get(i as usize) else {
                return "-".to_string();
            };
            let q = self.g.written(e.tk);
            format!(
                "{:?} `{}`",
                e.k,
                (q.max(4) - 4..q + 8)
                    .map(|q| self.word(q))
                    .collect::<Vec<_>>()
                    .join(" ")
                    .replace('\n', " ")
            )
        };
        let Some(look) = &self.w.look else { return };
        for (i, c) in look.danger.iter().zip(&look.cause).take(3) {
            eprintln!(
                "  WHY {} | {} | {} | {}",
                self.g.tyname(self.ty(l[*i as usize].node)),
                text(*i),
                text(c.0),
                text(c.1)
            );
        }
    }
    fn solve(&mut self, s: &mut Lives, gr: &Graph, out: &mut Vec<(u32, String)>) {
        let mut both = std::mem::take(&mut self.fx.tl.solver);
        let mut w = Writer::default();
        let (solver, log) = &mut *both;
        log.clear();
        self.write(s, gr, &mut w, log);
        if self.g.bck >= TRAIL {
            for (a, l) in s.edges.iter().zip(1..) {
                eprintln!("  {l}: '{} : '{} {:?} at event {}", a.long, a.short, a.why, a.ev as i32);
            }
            for (n, l) in s.of.iter().enumerate() {
                if let Some(Some(l)) = l {
                    eprintln!("  place {n} {} {:?}", self.name_of(n as u32), l.l);
                }
            }
        }
        if self.g.bck >= TRAIL {
            eprintln!("  {log:?}");
        }
        if self.g.bck >= SHOW {
            for x in log.broken() {
                eprintln!("  BROKEN: {x}");
            }
        }
        solver.solve(log, if self.g.nll { Rules::Nll } else { Rules::Polonius });
        if self.g.bck >= SHOW {
            eprintln!(
                "  solved {} loans, {} conflicts, {} wrong",
                log.loans.len(),
                log.conflicts.len(),
                solver.guilty.len()
            );
        }
        for (i, at) in &solver.guilty {
            let l = &w.loans[*i as usize];
            if let Some(h) = w.hits.iter().find(|h| {
                h.at == *at && h.by != l.ev && h.way.against(l.change) && self.meets(l.of, h.of, h.way.depth())
            }) {
                out.push(if matches!(h.way, Way::Dead | Way::Drop) {
                    self.outlived(s, gr, l, log.loans[*i as usize].region)
                } else {
                    (self.told_at(l.change, gr.sts[h.st as usize].tk, h.way), self.conflict_of(l.change, h.of, h.way))
                });
            }
        }
        self.fx.tl.solver = both;
    }

    // ------------------------------------------------------------ the log
    fn write(&mut self, s: &mut Lives, gr: &Graph, w: &mut Writer, log: &mut Log) {
        let l = std::mem::take(&mut self.fx.tl.l);
        self.blocks(gr, &l, w, log);
        self.loans_of(s, gr, &l, w, log);
        self.reached(s, w, log);
        self.variables(s, gr, &l, w, log);
        self.conflicts(gr, &l, w, log);
        self.related(s, gr, &l, w, log);
        self.fx.tl.l = l;
    }
    /// Blocks, loops, and the place of each event.
    fn blocks(&mut self, gr: &Graph, l: &[Ev], w: &mut Writer, log: &mut Log) {
        w.of_event.resize(l.len(), NONE);
        let mut number = vec![NONE; gr.blocks.len()];
        let used: Vec<u32> = gr.order.iter().copied().filter(|b| gr.blocks[*b as usize].seen).collect();
        for (i, b) in used.iter().enumerate() {
            number[*b as usize] = i as u32;
        }
        let mut edges: Vec<(u32, u32)> = gr
            .edges
            .iter()
            .map(|e| (number[e.0 as usize], number[e.1 as usize]))
            .filter(|e| e.0 != NONE && e.1 != NONE)
            .collect();
        // Nothing is used in this block: what is still lent there is so for ever. In rustc a panic goes there.
        let exit = used.len() as u32;
        let lost = gr.lost.iter().map(|b| number[*b as usize]).filter(|b| *b != NONE);
        edges.extend(lost.map(|b| (b, exit)));
        let has_exit = edges.last().is_some_and(|e| e.1 == exit);
        edges.sort();
        edges.dedup();
        let (mut at, mut e) = (0, 0);
        for (i, b) in used.iter().enumerate() {
            log.blocks.push(Start { at, succ: log.succ.len() as u32 });
            while let Some(x) = edges.get(e).filter(|x| x.0 == i as u32) {
                log.succ.push(x.1);
                e += 1;
            }
            let b = &gr.blocks[*b as usize];
            for st in b.start..b.end {
                let x = &gr.sts[st as usize];
                if x.what == Do::Note {
                    w.of_event[x.node as usize] = at + st - b.start;
                }
            }
            at += (b.end - b.start).max(1);
        }
        if has_exit {
            w.exit = at;
            log.blocks.push(Start { at, succ: log.succ.len() as u32 });
            at += 1;
        }
        log.blocks.push(Start { at, succ: log.succ.len() as u32 });
        for x in &edges {
            if x.1 <= x.0 {
                log.loops
                    .push((log.blocks[x.1 as usize].at, log.blocks[x.0 as usize + 1].at - 1));
            }
        }
        log.nest();
        self.within_closures(gr.id, l, &mut w.of_event);
    }
    /// What happens in a closure happens where that ends, for what is around it.
    fn within_closures(&self, id: u32, l: &[Ev], of: &mut [u32]) {
        let mut open: Vec<(u32, usize)> = vec![];
        for (i, e) in l.iter().enumerate() {
            match e.k {
                K::Closure => open.push((e.node, i)),
                K::ClosureEnd => {
                    let Some((_, from)) = open.pop() else { return };
                    // The one around it is that of this graph.
                    if open.last().map_or(0, |o| o.0) == id {
                        let at = of[i];
                        of[from..i].fill(at);
                    }
                }
                _ => {}
            }
        }
    }
    /// The places of a graph in the order of the log: statement and place.
    fn places(gr: &Graph) -> impl Iterator<Item = (u32, u32)> + '_ {
        let mut at = 0;
        gr.order
            .iter()
            .map(|b| &gr.blocks[*b as usize])
            .filter(|b| b.seen)
            .flat_map(move |b| {
                let from = at;
                at += (b.end - b.start).max(1);
                (b.start..b.end).map(move |i| (i, from + i - b.start))
            })
    }
    /// The loans in danger, and all accesses.
    fn loans_of(&mut self, s: &mut Lives, gr: &Graph, l: &[Ev], w: &mut Writer, log: &mut Log) {
        // Borrows for a change that has not begun: loan or `NONE`, event, place and pointer.
        let mut wait: Vec<(u32, u32, u32, u32)> = vec![];
        let mut caught: Vec<(u32, bool)> = vec![];
        let mut held = false;
        for (st, at) in Self::places(gr) {
            let x = gr.sts[st as usize];
            if let Some(way) = self.way_of(&x) {
                w.hits.push(Hit { st, at, of: x.node, way, by: NONE });
            }
            if x.clo && matches!(x.what, Do::Ref | Do::Mut) {
                caught.push((x.node, x.what == Do::Mut));
            }
            let was = std::mem::replace(&mut held, x.two);
            if x.what != Do::Note {
                continue;
            }
            let e = &l[x.node as usize];
            self.names(e, &mut |n| {
                let Some(i) = wait.iter().position(|y| y.3 == n) else {
                    return;
                };
                let (i, by, of, _) = wait.swap_remove(i);
                if let Some(l) = w.loans.get_mut(i as usize) {
                    l.begins = at;
                }
                w.hits.push(Hit { st, at, of, way: Way::Lend, by });
            });
            let made = self.made_by(e);
            if let (true, Some((of, to))) = (was, made) {
                wait.push((NONE, x.node, of, to));
            }
            if self.w.look.as_ref().is_none_or(|k| k.danger.binary_search(&x.node).is_err()) {
                caught.clear();
                continue;
            }
            let mut add = |me: &Self, region: u32, of: u32, change: bool, two: bool| {
                if region >= s.n || me.forgotten(of) {
                    return false;
                }
                w.loans
                    .push(Loaned { ev: x.node, of, change, begins: if two { NONE } else { at }, at });
                log.loans
                    .push(Loan { region, place: at, conflict: NONE, kill: NONE, first: NONE });
                true
            };
            if e.k == K::ClosureEnd {
                let all = s.clos.get(&Ty::of_bits(e.ty)).map_or(NONE, |c| c.all);
                for (of, change) in caught.drain(..) {
                    add(self, all, of, change, false);
                    // And what the closure makes of it, which it may give back: the others that it captures have
                    // nothing to do with that.
                    let lent = s.clos.get(&Ty::of_bits(e.ty)).map_or(&[][..], |c| &c.lent);
                    for x in lent.iter().filter(|x| self.is_in(x.0, of) || self.is_in(of, x.0)) {
                        add(self, x.1, of, change, false);
                    }
                }
            } else if let Some((of, to)) = made {
                let region = s.of[to as usize]
                    .as_ref()
                    .and_then(|x| x.as_ref())
                    .and_then(|x| x.l.first().copied())
                    .unwrap_or(NONE);
                if add(self, region, of, self.for_change(to), was) && was {
                    wait.last_mut().unwrap().0 = w.loans.len() as u32 - 1;
                }
            }
        }
    }
    /// To which regions the loans may come; all else has nothing to do with them.
    fn reached(&mut self, s: &Lives, w: &mut Writer, log: &Log) {
        (w.first, w.next) = (vec![NONE; self.nodes.len()], vec![NONE; w.loans.len()]);
        for (i, l) in w.loans.iter().enumerate().rev() {
            w.next[i] = std::mem::replace(&mut w.first[self.root(l.of) as usize], i as u32);
        }
        (w.first_change, w.next_change) = (vec![NONE; self.nodes.len()], vec![NONE; w.loans.len()]);
        for (i, l) in w.loans.iter().enumerate().rev().filter(|x| x.1.change) {
            w.next_change[i] = std::mem::replace(&mut w.first_change[self.root(l.of) as usize], i as u32);
        }
        w.reached = s.reached(log.loans.iter().map(|l| l.region));
        w.holds =
            s.of.iter()
                .map(|x| {
                    x.as_ref()
                        .and_then(|x| x.as_ref())
                        .is_some_and(|x| x.l.iter().any(|r| w.reached.get(*r as usize).is_some_and(|x| *x)))
                })
                .collect();
        // What is in a closure is not in its type.
        if !s.clos.is_empty() {
            for (i, x) in self.nodes.iter().enumerate() {
                w.holds[i] |= x.way & OPENS != 0;
            }
        }
    }
    /// Variables, their lifetimes, and where they are used.
    fn variables(&mut self, s: &mut Lives, gr: &Graph, l: &[Ev], w: &mut Writer, log: &mut Log) {
        log.regions.extend((0..s.n).map(|_| Region {
            rel: NONE,
            vars: [NONE; 2],
            more: NONE,
            flags: (FORWARD | BACKWARD) as u32,
        }));
        for r in 0..s.sig.as_ref().map_or(0, |s| s.n) {
            log.regions[r as usize].flags = (UNIVERSAL | FORWARD) as u32;
        }
        w.var.resize(self.nodes.len(), NONE);
        w.drop.resize(self.nodes.len(), NONE);
        let mut named = vec![];
        let mut caught: Vec<u32> = vec![];
        let (drops, gone) = self.drop_points(gr, &w.holds);
        w.dropped.resize(self.nodes.len(), false);
        for st in &drops {
            w.dropped[gr.sts[*st as usize].node as usize] = true;
        }
        w.drops = drops;
        if !gone.is_empty() {
            for (i, b) in gr.order.iter().filter(|b| gr.blocks[**b as usize].seen).enumerate() {
                for x in gone.iter().filter(|x| x.0 == *b) {
                    w.gone.push((log.blocks[i + 1].at - 1, x.1));
                }
            }
            w.gone.reverse();
        }
        for (st, at) in Self::places(gr) {
            while let Some((p, root)) = w.gone.pop_if(|x| x.0 < at) {
                if w.drop[root as usize] != NONE {
                    log.mention(w.drop[root as usize], p, true);
                }
            }
            let x = gr.sts[st as usize];
            if x.what != Do::Note {
                let root = self.root(x.node);
                if !w.holds[root as usize] {
                    continue;
                }
                if x.clo {
                    caught.push(x.node);
                }
                let new = x.node == root && matches!(x.what, Do::Let | Do::Live | Do::Set | Do::Dead);
                // The value that a pattern takes apart was given to its place before.
                if x.what == Do::Let && self.nodes[root as usize].el == El::Value {
                    continue;
                }
                // Its end is not the first that is seen of a variable.
                if x.what == Do::Dead && w.var[root as usize] == NONE {
                    continue;
                }
                if w.drops.binary_search(&st).is_ok() {
                    if w.var[root as usize] == NONE {
                        self.variable(s, gr, w, log, root, 0);
                    }
                    if w.drop[root as usize] != NONE {
                        log.mention(w.drop[root as usize], at, false);
                    }
                }
                self.mentioned(s, gr, w, log, root, at, new);
                if x.what == Do::Copy && self.pointed(x.node) {
                    self.copied(s, w, log, x.node, at, true);
                }
                continue;
            }
            let e = &l[x.node as usize];
            if e.k == K::Use {
                if self.pointed(e.node) {
                    self.copied(s, w, log, e.node, at, true);
                }
                continue;
            }
            if e.k == K::Set {
                if w.holds[e.node as usize] {
                    self.mentioned(s, gr, w, log, e.node, at, true);
                }
                continue;
            }
            named.clear();
            self.names(e, &mut |n| named.push(n));
            // What a closure captures goes into it where it is made, which is after that has been read.
            if e.k == K::ClosureEnd {
                named.append(&mut caught);
            }
            let to = self.made_in(e);
            for &n in &named {
                if n == NONE {
                    continue;
                }
                let root = self.root(n);
                if !w.holds[root as usize] {
                    continue;
                }
                // What was taken before the place was written, or before the arguments after it.
                let earlier = match e.k {
                    K::Give => {
                        let set = x.node.checked_sub(1).map(|i| l[i as usize]);
                        n == e.ty && set.is_some_and(|b| b.k == K::Set && b.node == e.node)
                    }
                    K::Call => n != to,
                    _ => false,
                };
                if earlier && self.part_taken(s, w, log, n, at) {
                    continue;
                }
                // It was read before; what borrows from there needs the pointer.
                if n != to
                    && !matches!(e.k, K::Lend | K::Bind | K::ClosureEnd | K::Guard)
                    && self.pointed(n)
                    && self.copied(s, w, log, n, at, false)
                {
                    continue;
                }
                // The pointers of a guard are new ones each time.
                let held = e.k == K::Guard && self.fx.tl.holds[e.node as usize].iter().any(|h| h.0 == n);
                let first = w.var[root as usize] == NONE;
                // The parts of a value come one after the other.
                self.mentioned(
                    s,
                    gr,
                    w,
                    log,
                    root,
                    at,
                    held || n == to
                        && !(e.k == K::Item && e.x == HOLDS_TOO)
                        && (n == root || first && !matches!(self.nodes[root as usize].el, El::Var(_))),
                );
            }
        }
        while let Some((p, root)) = w.gone.pop() {
            if w.drop[root as usize] != NONE {
                log.mention(w.drop[root as usize], p, true);
            }
        }
    }
    /// Is `n` a part of something, taken out before the place that gets it was written? From then on only the lifetimes
    /// in that part matter, as in `x.n = f(&mut x).1`. Those of a value without a name have a variable of their own for
    /// it. False if that is not possible.
    fn part_taken(&self, s: &Lives, w: &Writer, log: &mut Log, n: u32, at: u32) -> bool {
        let x = &self.nodes[n as usize];
        let of = w.var[x.root as usize];
        if x.par == NONE || of >= NONE - 1 || self.pointed(n) {
            return false;
        }
        let Some(Some(f)) = &s.of[n as usize] else { return false };
        if matches!(self.nodes[x.root as usize].el, El::Var(_)) {
            return f.l.is_empty() && x.way & OPENS == 0;
        }
        if x.way & OPENS != 0 {
            let mut l = vec![];
            self.closures_in(s, self.ty(n), &mut l);
            if !l.is_empty() {
                return false;
            }
        }
        let v = log.vars.len() as u32;
        let declared = log.vars[of as usize].declared;
        for r in f.l.iter() {
            let more = log.more.len() as u32;
            let Some(r) = log
                .regions
                .get_mut(*r as usize)
                .filter(|r| r.flags & UNIVERSAL as u32 == 0 && r.vars[0] != NONE)
            else {
                continue;
            };
            if r.vars[1] == NONE {
                r.vars[1] = v;
                continue;
            }
            if r.more == NONE {
                r.more = more;
                log.more.push(vec![]);
            }
            log.more[r.more as usize].push(v);
        }
        log.vars.push(Var { mention: NONE, last_use: 0, declared });
        let mut l = vec![];
        let mut i = log.vars[of as usize].mention;
        while i != NONE {
            let m = log.mentions[i as usize];
            l.push(m.what);
            i = m.next;
        }
        for what in l.into_iter().rev() {
            log.mention(v, what / 2, what & 1 != 0);
        }
        log.mention(v, at, false);
        true
    }
    /// Is that behind a pointer?
    fn pointed(&self, mut n: u32) -> bool {
        while self.nodes[n as usize].par != NONE {
            if self.nodes[n as usize].el == El::Deref {
                return true;
            }
            n = self.nodes[n as usize].par;
        }
        false
    }
    /// Can values of type `t` hold a borrow of this body that is not among the lifetimes of the type? A closure can,
    /// and an `impl Trait`, but no type parameter.
    fn holds_more(&self, s: &Lives, t: Ty) -> bool {
        let mut l = vec![];
        self.closures_in(s, t, &mut l);
        !l.is_empty() || self.has_opaque(t)
    }
    fn has_opaque(&self, t: Ty) -> bool {
        matches!(self.g.kind(t), Tk::Proj(it, _) if self.g.is_hidden(it))
            || self.g.opened(t).parts.into_iter().any(|t| self.has_opaque(t))
    }
    /// The value at `n`, behind a pointer, is copied, or that copy is used: only the lifetimes in it matter from then
    /// on, not that of the pointer. They have a variable of their own for it. False if that is not possible.
    fn copied(&mut self, s: &Lives, w: &mut Writer, log: &mut Log, n: u32, at: u32, new: bool) -> bool {
        let t = self.ty(n);
        if t == Ty::NONE || self.nodes[n as usize].way & OPENS != 0 && self.holds_more(s, t) || self.moves(n) {
            return false;
        }
        let Some(Some(x)) = &s.of[n as usize] else { return true };
        let mine = |r: &&u32| log.regions.get(**r as usize).is_some_and(|r| r.flags & UNIVERSAL as u32 == 0);
        let regions: Vec<u32> = x.l.iter().filter(mine).copied().collect();
        if regions.is_empty() {
            return true;
        }
        let root = self.root(n) as usize;
        let old = w.copies.iter().find(|c| c.0 == root as u32).map(|c| c.1);
        if regions.iter().any(|r| {
            let v = log.regions[*r as usize].vars;
            v[0] == NONE || v[1] != NONE && Some(v[1]) != old
        }) {
            return false;
        }
        // Without the copy that it is of there is no beginning.
        if old.is_none() && !new {
            return false;
        }
        let v = old.unwrap_or(log.vars.len() as u32);
        if old.is_none() {
            log.vars.push(Var { mention: NONE, last_use: 0, declared: 0 });
            w.copies.push((root as u32, v));
        }
        if !new && regions.iter().any(|r| log.regions[*r as usize].vars[1] != v) {
            return false;
        }
        for r in regions {
            log.regions[r as usize].vars[1] = v;
        }
        log.mention(v, at, new);
        true
    }
    /// The place that gets a value by the event.
    fn made_in(&self, e: &Ev) -> u32 {
        match e.k {
            K::Call => self.fx.tl.calls[e.node as usize].to,
            K::Told | K::Use | K::Guard | K::GuardEnd => NONE,
            _ => e.node,
        }
    }
    fn mentioned(&mut self, s: &Lives, gr: &Graph, w: &mut Writer, log: &mut Log, root: u32, at: u32, new: bool) {
        // One that is not new here has a value from somewhere, but for one without a name: nobody gives a value to that
        // of `&mut []`.
        if w.var[root as usize] == NONE {
            let here = new || !matches!(self.nodes[root as usize].el, El::Var(_));
            self.variable(s, gr, w, log, root, if here { at } else { 0 });
            // Before that no closure is in it, whichever others there are of its type.
            if here && !new && at > 1 {
                if let Some(v) = w.clos.get(root as usize).filter(|v| **v != NONE) {
                    log.mention(*v, at - 1, true);
                }
            }
        }
        let v = w.var[root as usize];
        if v < NONE - 1 {
            log.mention(v, at, new);
        }
        if new && w.drop[root as usize] != NONE {
            log.mention(w.drop[root as usize], at, true);
        }
        if let Some(v) = w.clos.get(root as usize).filter(|v| **v != NONE) {
            log.mention(*v, at, new);
        }
    }
    /// Adds the closures that those in `l` give back: until they do, what these borrow is in them.
    fn closures_given(&self, s: &Lives, l: &mut Vec<std::rc::Rc<Inner>>) {
        let mut i = 0;
        while let Some(ret) = l.get(i).map(|c| c.ret) {
            let (mut more, ty) = (vec![], if ret == NONE { Ty::NONE } else { self.ty(ret) });
            if ty != Ty::NONE {
                self.closures_in(s, ty, &mut more);
            }
            l.extend(more);
            i += 1;
        }
    }
    /// The first time that a variable is named. `at`: where it comes into being, or 0.
    fn variable(&mut self, s: &Lives, gr: &Graph, w: &mut Writer, log: &mut Log, root: u32, at: u32) {
        w.var[root as usize] = NONE - 1;
        let ty = self.ty(root);
        let outer = self.nodes[root as usize].own != gr.id
            || gr.id != 0 && self.fx.tl.asked_of(gr.id).iter().any(|a| self.root(a.1) == root);
        let dropped = !outer && w.dropped[root as usize];
        if !s.clos.is_empty() && ty != Ty::NONE {
            let uses = dropped && self.fx.drop_reaches_captured(ty);
            let mut l = vec![];
            self.closures_in(s, ty, &mut l);
            self.closures_given(s, &mut l);
            // A closure is used where one of the variables is that it is in; each of these has one of its own for that
            // here.
            let v = log.vars.len() as u32;
            if !l.is_empty() {
                log.vars
                    .push(Var { mention: NONE, last_use: 0, declared: if outer { 0 } else { at } });
                w.clos.resize(self.nodes.len(), NONE);
                w.clos[root as usize] = v;
            }
            for c in l {
                let r = &mut log.regions[c.all as usize];
                let first = r.more == NONE;
                if first {
                    r.more = log.more.len() as u32;
                    log.more.push(vec![]);
                }
                let more = r.more;
                if r.vars[0] == NONE {
                    r.vars[0] = v;
                } else {
                    log.more[more as usize].push(v);
                }
                if uses {
                    self.dropped_with(w, log, c.all, root, at);
                }
                if !first {
                    continue;
                }
                // Those of its parameters and its result are in its type, too.
                let own = self.fx.tl.asked_of(c.own).iter().map(|x| x.1).chain([c.ret]);
                for r in own
                    .filter_map(|n| s.of.get(n as usize)?.as_ref()?.as_ref())
                    .flat_map(|x| x.l.iter())
                {
                    if let Some(r) = log
                        .regions
                        .get_mut(*r as usize)
                        .filter(|r| r.flags & UNIVERSAL as u32 == 0 && r.vars[0] == NONE)
                    {
                        (r.vars[0], r.more) = (v, more);
                    }
                }
            }
        }
        let Some(Some(x)) = &s.of[root as usize] else { return };
        if x.l.is_empty() {
            return;
        }
        let param = gr.id == 0 && self.fx.tl.params.iter().any(|p| self.root(p.1) == root);
        let mut to = vec![];
        self.variances(ty, CO, &mut to);
        let v = log.vars.len() as u32;
        w.var[root as usize] = v;
        log.vars
            .push(Var { mention: NONE, last_use: 0, declared: if outer || param { 0 } else { at } });
        let reached = if dropped { self.fx.drop_reaches(ty) } else { None };
        if reached.is_some() && w.drop[root as usize] == NONE {
            w.drop[root as usize] = v + 1;
            log.vars
                .push(Var { mention: NONE, last_use: 0, declared: if param { 0 } else { at } });
        }
        let dormant = self.dormant(s.sig.as_deref(), ty);
        for (i, r) in x.l.iter().enumerate() {
            let Some(r) = log.regions.get_mut(*r as usize) else {
                continue;
            };
            if r.flags & UNIVERSAL as u32 != 0 || !outer && dormant.iter().any(|l| l.contains(&i)) {
                continue;
            }
            if outer {
                r.flags = (UNIVERSAL | FORWARD) as u32;
                continue;
            }
            r.vars[(r.vars[0] != NONE) as usize] = v;
            if reached.as_ref().is_some_and(|l| l.len() == x.l.len() && l[i]) {
                r.vars[1] = w.drop[root as usize];
            }
            r.flags = to
                .get(i)
                .copied()
                .filter(|v| *v != 0 && x.l.len() == to.len())
                .unwrap_or(FORWARD | BACKWARD) as u32;
        }
    }
    /// The drop of the variable `root` uses the lifetime `all` of what a closure in it has captured.
    fn dropped_with(&self, w: &mut Writer, log: &mut Log, all: u32, root: u32, at: u32) {
        if w.drop[root as usize] == NONE {
            w.drop[root as usize] = log.vars.len() as u32;
            log.vars.push(Var { mention: NONE, last_use: 0, declared: at });
        }
        let (v, r) = (w.drop[root as usize], &mut log.regions[all as usize]);
        if r.vars[1] == NONE {
            r.vars[1] = v;
        } else {
            log.more[r.more as usize].push(v);
        }
    }
    /// Conflicts, and what ends loans.
    fn conflicts(&mut self, gr: &Graph, l: &[Ev], w: &mut Writer, log: &mut Log) {
        let mut hits = std::mem::take(&mut w.hits);
        hits.retain(|h| w.first[self.root(h.of) as usize] != NONE);
        hits.sort_by_key(|h| h.at);
        for h in &hits {
            for i in w.loans_against(self.root(h.of), h.way) {
                let l = &w.loans[i as usize];
                if !h.way.against(l.change) || h.by == l.ev {
                    continue;
                }
                // Before its change begins it is like a `&`.
                if h.at > l.at && h.at < l.begins && l.begins != NONE && !h.way.against(false) {
                    continue;
                }
                if h.at <= l.at && !log.loops.iter().any(|x| x.0 <= h.at && l.at <= x.1) {
                    continue;
                }
                if self.meets(l.of, h.of, h.way.depth()) {
                    log.conflict(i, h.at);
                }
            }
        }
        if w.exit != 0 {
            for (i, l) in w.loans.iter().enumerate() {
                let root = self.root(l.of);
                let mine = self.nodes[root as usize].own == gr.id && !self.fx.tl.kept.contains(&root);
                if mine && self.on_stack(l.of) {
                    hits.push(Hit { st: 0, at: w.exit, of: root, way: Way::Dead, by: NONE });
                    log.conflict(i as u32, w.exit);
                }
            }
        }
        w.hits = hits;
        for (st, at) in Self::places(gr) {
            let x = &gr.sts[st as usize];
            if x.what == Do::Note {
                // A value without a name is a new one each time.
                let to = self.made_in(&l[x.node as usize]);
                if to != NONE && self.nodes[to as usize].el == El::Temp && self.nodes[to as usize].par == NONE {
                    for i in w.loans_in(to) {
                        log.kill(i, at);
                    }
                }
                continue;
            }
            if !matches!(x.what, Do::Let | Do::Live | Do::Set | Do::Dead) {
                continue;
            }
            for i in w.loans_in(self.root(x.node)) {
                if self.nodes[x.node as usize].par == NONE || self.ends_loan(w.loans[i as usize].of, x.node) {
                    log.kill(i, at);
                }
            }
        }
    }
    /// Is a loan of `of` over when the place `n` gets a new value? Two elements by an index may be different ones.
    fn ends_loan(&self, of: u32, n: u32) -> bool {
        let mut i = n;
        while self.nodes[i as usize].par != NONE {
            if matches!(self.nodes[i as usize].el, El::Index | El::Over | El::Rest(_) | El::Tail(_) | El::At(..)) {
                return false;
            }
            i = self.nodes[i as usize].par;
        }
        self.is_in(of, n)
    }
    /// Where the relation holds, if this graph has it: a place or EVERYWHERE. A loan comes to the lifetimes of a
    /// closure's parameters when it is called, but where they lead is known since it was made: that holds everywhere.
    fn place_of(s: &Lives, gr: &Graph, l: &[Ev], w: &Writer, e: &regions::Edge, nodes: &[Place]) -> Option<u32> {
        if e.ev == EVERYWHERE {
            return Some(EVERYWHERE);
        }
        let x = &l[e.ev as usize];
        if x.k == K::Told && nodes[x.node as usize].own == gr.id {
            return Some(EVERYWHERE);
        }
        let at = Some(w.of_event[e.ev as usize]).filter(|at| *at != NONE)?;
        Some(if s.own[e.long as usize] != gr.id {
            EVERYWHERE
        } else {
            at
        })
    }
    fn related(&mut self, s: &Lives, gr: &Graph, l: &[Ev], w: &Writer, log: &mut Log) {
        for e in &s.edges {
            if e.long >= s.n || e.short >= s.n || !w.reached[e.long as usize] {
                continue;
            }
            let Some(at) = Self::place_of(s, gr, l, w, e, &self.nodes) else {
                continue;
            };
            // What a closure gives back is outside of it. One within this one has a higher number: what that gives back
            // stays here.
            if gr.id != 0 && e.why == Why::Return && s.own[e.short as usize] < gr.id && s.own[e.long as usize] == gr.id
            {
                log.regions[e.short as usize].flags = (UNIVERSAL | FORWARD) as u32;
            }
            log.relate(e.long, e.short, at);
            if at == EVERYWHERE {
                log.always.push((e.long, e.short));
            }
        }
        for (_, r) in s.leaving.iter().filter(|x| x.0 == gr.id) {
            if let Some(r) = log.regions.get_mut(*r as usize) {
                r.flags = (UNIVERSAL | FORWARD) as u32;
            }
        }
    }

    // ------------------------------------------------------------ messages
    /// The borrow `l`, whose pointer has the lifetime `region`, is still in use when its variable is gone: where that
    /// is an error, and which.
    fn outlived(&self, s: &Lives, gr: &Graph, l: &Loaned, region: u32) -> (u32, String) {
        let (at, root) = (self.fx.tl.l[l.ev as usize], self.root(l.of));
        let brief = self.nodes[root as usize].way & PASSING != 0;
        let kind = if self.fx.tl.params.iter().any(|p| self.root(p.1) == root) {
            "function parameter"
        } else {
            "local variable"
        };
        if !self.on_stack(l.of) {
            return (at.tk, "borrow may still be in use when destructor runs".into());
        }
        let name = self.name_of(root);
        let whose = if brief {
            "temporary value".to_string()
        } else {
            format!("{kind} `{name}`")
        };
        let way = self.way_out(s, gr, region);
        if at.k == K::ClosureEnd && !way.is_empty() {
            return (
                at.tk,
                format!(
                    "closure may outlive the current function, but it borrows `{name}`, which is owned by the \
                    current function"
                ),
            );
        }
        if let Some(e) = way.iter().find(|e| e.why == Why::Return) {
            // Is the borrow itself what is returned?
            let what = if e.tk == at.tk {
                "reference to"
            } else {
                "value referencing"
            };
            return (e.tk, format!("cannot return {what} {whose}"));
        }
        if brief {
            // A pattern borrows the value that it is for.
            let of_pattern = (at.k == K::Bind)
                .then(|| crate::spans::matched_value(self.fx.g, at.tk))
                .flatten();
            return (of_pattern.unwrap_or(at.tk), "temporary value dropped while borrowed".into());
        }
        (at.tk, format!("`{}` does not live long enough", self.name_of(l.of)))
    }
    /// The relations by which a lifetime has to outlive one from outside.
    fn way_out(&self, s: &Lives, gr: &Graph, region: u32) -> Vec<regions::Edge> {
        let out = |r: u32| {
            if gr.id == 0 {
                r < s.sig.as_ref().map_or(0, |s| s.n)
            } else {
                s.own[r as usize] != gr.id
            }
        };
        let mut by = vec![NONE; s.n as usize];
        let mut todo = std::collections::VecDeque::from([region]);
        while let Some(r) = todo.pop_front() {
            if out(r) {
                let (mut l, mut r) = (vec![], r);
                while r != region {
                    let e = s.edges[by[r as usize] as usize];
                    l.push(e);
                    r = e.long;
                }
                return l;
            }
            for (i, e) in s.edges.iter().enumerate() {
                if e.long == r && e.short < s.n && e.short != region && by[e.short as usize] == NONE {
                    by[e.short as usize] = i as u32;
                    todo.push_back(e.short);
                }
            }
        }
        vec![]
    }
    /// Where the conflict of what is done at `tk` with a borrow, for a `change`?, is told: a pointer that a call is
    /// given to change something may be made while others read that.
    fn told_at(&self, change: bool, tk: u32, way: Way) -> u32 {
        if change || way != Way::Lend {
            return tk;
        }
        self.fx.tl.begun.iter().find(|x| x.0 == tk).map_or(tk, |x| x.1)
    }
    /// What is said when the place `of` is used in this way while it is borrowed, for a change?
    pub(super) fn conflict_of(&self, change: bool, of: u32, way: Way) -> String {
        let n = self.name_of(of);
        match way {
            Way::Dead | Way::Drop => format!("`{n}` does not live long enough"),
            Way::Set | Way::Replace => format!("cannot assign to `{n}` because it is borrowed"),
            Way::Move => format!("cannot move out of `{n}` because it is borrowed"),
            Way::Read | Way::Peek => format!("cannot use `{n}` because it was mutably borrowed"),
            Way::Share => format!("cannot borrow `{n}` as immutable because it is also borrowed as mutable"),
            Way::Lend | Way::Hold if change => format!("cannot borrow `{n}` as mutable more than once at a time"),
            Way::Lend | Way::Hold => format!("cannot borrow `{n}` as mutable because it is also borrowed as immutable"),
        }
    }
}
