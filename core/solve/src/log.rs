//! The log of a body as a compiler writes it while it compiles: each event once, in order, and linked to the one before
//! of the same variable, region or loan. The links cost a store or two an event, and with them the solver only ever
//! touches what it asks for.

pub const NONE: u32 = u32::MAX;
pub const EVERYWHERE: u32 = u32::MAX;

/// Of a region: loans in it go on to what it flows into, or the other way too.
pub const FORWARD: u8 = 1;
pub const BACKWARD: u8 = 2;
/// Alive everywhere: the caller chose this region, or it belongs to the hidden type of an `impl Trait`.
pub const UNIVERSAL: u8 = 4;
/// Its variable lives without it: the type is `impl Iterator + 'a`, say, and this is another lifetime in it.
pub const UNASKED: u8 = 8;

/// Places are numbers that grow through the body. At one place first conflicts are looked at, then variables are used,
/// then loans are made and regions related, then variables get a new value.
#[derive(Clone, Copy, Debug)]
pub struct Rel {
    pub to: u32,
    /// The place, or EVERYWHERE.
    pub at: u32,
    pub next: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Region {
    /// The last relation out of it.
    pub rel: u32,
    /// The variable that has it in its type, or NONE for a region of a temporary. There is a second one where a drop
    /// keeps fewer regions alive than a use: its mentions are the drops.
    pub vars: [u32; 2],
    /// More variables, a list in `Log::more`, or NONE: a closure has one set of lifetimes, whichever variables it is
    /// in.
    pub more: u32,
    pub flags: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Var {
    pub mention: u32,
    pub last_use: u32,
    /// Where it comes into being. It has no value there, so it is not alive around a loop that this place is in. 0 if
    /// that is not known.
    pub declared: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Mention {
    /// place * 2, and 1 if the variable loses its value there
    pub what: u32,
    pub next: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Loan {
    pub region: u32,
    pub place: u32,
    /// The last conflict and the last place that kills it.
    pub conflict: u32,
    pub kill: u32,
    /// The first conflict after it.
    pub first: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub place: u32,
    pub next: u32,
}

/// Where a block begins. One more stands after the last.
#[derive(Clone, Copy, Debug, Default)]
pub struct Start {
    pub at: u32,
    pub succ: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Log {
    pub regions: Vec<Region>,
    pub vars: Vec<Var>,
    pub more: Vec<Vec<u32>>,
    pub rels: Vec<Rel>,
    /// The relations that hold everywhere once more, from and to. They are few.
    pub always: Vec<(u32, u32)>,
    pub mentions: Vec<Mention>,
    pub loans: Vec<Loan>,
    pub conflicts: Vec<Link>,
    pub kills: Vec<Link>,
    pub blocks: Vec<Start>,
    pub succ: Vec<u32>,
    /// First and last place of each loop: outer ones first, then in order. Two are apart or one is in the other.
    pub loops: Vec<(u32, u32)>,
    /// Of each loop: the next one around it, or NONE.
    pub outer: Vec<u32>,
}

impl Log {
    /// Empties it and keeps the memory.
    pub fn clear(&mut self) {
        self.regions.clear();
        self.vars.clear();
        self.more.clear();
        self.rels.clear();
        self.always.clear();
        self.mentions.clear();
        self.loans.clear();
        self.conflicts.clear();
        self.kills.clear();
        self.blocks.clear();
        self.succ.clear();
        self.loops.clear();
        self.outer.clear();
    }

    /// A new region, with loans that go both ways. `universal`: see `UNIVERSAL`; there they only go on: what is given
    /// back at one place was not lent for the caller before that.
    pub fn add_region(&mut self, universal: bool) -> u32 {
        let flags = if universal {
            FORWARD | UNIVERSAL
        } else {
            FORWARD | BACKWARD
        };
        self.regions
            .push(Region { rel: NONE, vars: [NONE; 2], more: NONE, flags: flags.into() });
        self.regions.len() as u32 - 1
    }
    pub fn is_universal(&self, region: u32) -> bool {
        self.regions[region as usize].flags & u32::from(UNIVERSAL) != 0
    }
    pub fn make_universal(&mut self, region: u32) {
        self.regions[region as usize].flags = u32::from(FORWARD | UNIVERSAL)
    }
    /// The type of a variable has this region, and yet it is not alive because of that variable.
    pub fn is_unasked(&mut self, region: u32) {
        self.regions[region as usize].flags |= u32::from(UNASKED)
    }
    /// A new variable, which is there from this place on.
    pub fn add_var(&mut self, declared: u32) -> u32 {
        self.vars.push(Var { mention: NONE, last_use: 0, declared });
        self.vars.len() as u32 - 1
    }
    /// The type of the variable has this region, which is alive while the variable is.
    pub fn belongs(&mut self, region: u32, var: u32) {
        let row = &mut self.regions[region as usize];
        if row.flags & u32::from(UNIVERSAL) != 0 || row.vars.contains(&var) {
            return;
        }
        if let Some(free) = row.vars.iter_mut().find(|v| **v == NONE) {
            *free = var;
            return;
        }
        if row.more == NONE {
            row.more = self.more.len() as u32;
            self.more.push(vec![])
        }
        self.more[row.more as usize].push(var)
    }
    pub fn add_loan(&mut self, region: u32, place: u32) {
        self.loans.push(Loan { region, place, conflict: NONE, kill: NONE, first: NONE })
    }
    /// Region `from` flows into `to` wherever it is.
    pub fn relate_always(&mut self, from: u32, to: u32) {
        self.relate(from, to, EVERYWHERE);
        self.always.push((from, to))
    }

    /// Region `from` flows into `to` at a place, or EVERYWHERE; say that also in `always`.
    #[inline]
    pub fn relate(&mut self, from: u32, to: u32, at: u32) {
        let next = std::mem::replace(&mut self.regions[from as usize].rel, self.rels.len() as u32);
        self.rels.push(Rel { to, at, next });
    }

    /// The variables of `region` beside its two.
    #[inline]
    pub fn more_of(&self, region: &Region) -> &[u32] {
        self.more.get(region.more as usize).map_or(&[], |l| l)
    }

    /// Variable `v` is used, or its value is gone after this place. In the order of places, as conflicts and kills.
    #[inline]
    pub fn mention(&mut self, v: u32, at: u32, gone: bool) {
        let v = &mut self.vars[v as usize];
        let next = std::mem::replace(&mut v.mention, self.mentions.len() as u32);
        if !gone {
            v.last_use = at;
        }
        self.mentions.push(Mention { what: at * 2 + gone as u32, next });
    }

    /// The value of `v` is gone after these places, too, which are in order, but may lie before others that are known.
    pub fn gone_too(&mut self, v: u32, places: &[u32]) {
        if places.is_empty() {
            return;
        }
        let mut all: Vec<u32> = places.iter().map(|at| at * 2 + 1).collect();
        let mut at = std::mem::replace(&mut self.vars[v as usize].mention, NONE);
        while at != NONE {
            let mention = &self.mentions[at as usize];
            all.push(mention.what);
            at = mention.next
        }
        all.sort_unstable();
        all.dedup();
        for what in all {
            self.mention(v, what / 2, what % 2 != 0)
        }
    }

    /// Something conflicts with the loan here.
    #[inline]
    pub fn conflict(&mut self, loan: u32, at: u32) {
        let l = &mut self.loans[loan as usize];
        if l.first == NONE && l.place != NONE && at > l.place {
            l.first = at;
        }
        let next = std::mem::replace(&mut l.conflict, self.conflicts.len() as u32);
        self.conflicts.push(Link { place: at, next });
    }

    /// The loan ends here.
    #[inline]
    pub fn kill(&mut self, loan: u32, at: u32) {
        let next = std::mem::replace(&mut self.loans[loan as usize].kill, self.kills.len() as u32);
        self.kills.push(Link { place: at, next });
    }

    /// `loops` has the ways back, first and last place, in any order: sorts them, and finds out which is in which.
    pub fn nest(&mut self) {
        self.loops.sort_by_key(|l| (l.0, std::cmp::Reverse(l.1)));
        // Loops of another making than the `loop` and `while` of a program may overlap: the first then takes in the
        // second.
        let mut open: Vec<usize> = vec![];
        for i in 0..self.loops.len() {
            while open.last().is_some_and(|o| self.loops[*o].1 < self.loops[i].0) {
                open.pop();
            }
            for o in &open {
                self.loops[*o].1 = self.loops[*o].1.max(self.loops[i].1);
            }
            open.push(i);
        }
        self.loops.sort_by_key(|l| (l.0, std::cmp::Reverse(l.1)));
        self.loops.dedup();
        self.outer.clear();
        let mut open: Vec<usize> = vec![];
        for (i, l) in self.loops.iter().enumerate() {
            while open.last().is_some_and(|o| self.loops[*o].1 < l.0) {
                open.pop();
            }
            self.outer.push(open.last().map_or(NONE, |o| *o as u32));
            open.push(i);
        }
    }

    /// What the solver relies on and does not look at again. A compiler can call this in debug builds: each entry is a
    /// demand not met. All that is asked here is about form; whether every use, relation and conflict was written down
    /// only tests can tell.
    pub fn broken(&self) -> Vec<&'static str> {
        let mut found = vec![];
        let mut must = |ok: bool, what: &'static str| {
            if !ok && !found.contains(&what) {
                found.push(what)
            }
        };
        let places = self.blocks.last().unwrap().at;
        must(self.blocks.windows(2).all(|w| w[0].at < w[1].at), "blocks have places, one after the other");
        for b in 0..self.blocks.len() as u32 - 1 {
            for y in self.succ_of(b) {
                let (from, to) = (self.places(b).1, self.places(*y).0);
                must(to > from || self.loops.iter().any(|l| l.0 <= to && from <= l.1), "a way back is in a loop");
            }
        }
        for (i, l) in self.loops.iter().enumerate() {
            must(self.blocks.binary_search_by_key(&l.0, |b| b.at).is_ok(), "a loop begins with a block");
            must(self.blocks.binary_search_by_key(&(l.1 + 1), |b| b.at).is_ok(), "a loop ends with a block");
            let around = (0..i).rev().find(|o| self.loops[*o].1 >= l.0);
            must(self.outer[i] == around.map_or(NONE, |o| o as u32), "outer is the next loop around");
            must(
                self.loops[..i].iter().all(|o| o.1 < l.0 || o.0 <= l.0 && l.1 <= o.1),
                "loops are apart or one in the other, the outer first",
            );
        }
        for r in &self.regions {
            must(r.flags as u8 & (FORWARD | BACKWARD) != 0, "a region has a direction, both if it is not known");
            must(r.vars[0] != NONE || r.vars[1] == NONE && r.more == NONE, "the first variable comes first");
        }
        // Between two places a loan stays only in what is alive. A region of a temporary that no variable has must be
        // left where it is entered, unless it is said that nobody asks for it.
        let mut entered: Vec<Vec<u32>> = vec![vec![]; self.regions.len()];
        for r in &self.rels {
            entered[r.to as usize].push(r.at);
        }
        for l in &self.loans {
            entered[l.region as usize].push(l.place);
        }
        for (r, places) in self
            .regions
            .iter()
            .zip(&entered)
            .filter(|x| x.0.vars[0] == NONE && x.0.flags & u32::from(UNIVERSAL | UNASKED) == 0)
        {
            let mut at = r.rel;
            while at != NONE {
                let x = self.rels[at as usize];
                must(
                    x.at == EVERYWHERE || places.iter().all(|p| *p == EVERYWHERE || *p == x.at),
                    "a region without a variable is left where it is entered",
                );
                at = x.next;
            }
        }
        let mut live = super::live::Live::default();
        live.begin(self);
        for (i, v) in self.vars.iter().enumerate() {
            let mut at = v.mention;
            let mut last = u32::MAX;
            let mut last_use = 0;
            while at != NONE {
                let m = self.mentions[at as usize];
                must(m.what <= last, "mentions of a variable are in the order of places");
                must(m.what / 2 < places, "a mention has a place in the body");
                if m.what & 1 == 0 {
                    last_use = last_use.max(m.what / 2);
                }
                last = m.what;
                at = m.next;
            }
            must(v.last_use == last_use, "last_use is the last use");
            for l in self
                .loops
                .iter()
                .filter(|l| v.declared != 0 && l.0 <= v.declared && v.declared <= l.1)
            {
                must(
                    !live.var_at(self, i as u32, self.block_of(l.0), l.0),
                    "a variable declared in a loop does not live where the loop begins",
                );
            }
        }
        for l in self.loans.iter().filter(|l| l.conflict != NONE || l.kill != NONE) {
            must(l.place < places && (l.region as usize) < self.regions.len(), "a loan has a place and a region");
            for (links, first) in [(&self.conflicts, l.conflict), (&self.kills, l.kill)] {
                let list: Vec<u32> = super::list(links, first).collect();
                must(list.windows(2).all(|w| w[0] >= w[1]), "conflicts and kills are in the order of places");
            }
            let first = super::list(&self.conflicts, l.conflict)
                .filter(|c| *c > l.place)
                .min()
                .unwrap_or(NONE);
            must(l.first == first, "first is the first conflict after the loan");
        }
        found
    }

    #[inline]
    pub fn succ_of(&self, b: u32) -> &[u32] {
        &self.succ[self.blocks[b as usize].succ as usize..self.blocks[b as usize + 1].succ as usize]
    }

    /// First and last place of a block.
    #[inline]
    pub fn places(&self, b: u32) -> (u32, u32) {
        (self.blocks[b as usize].at, self.blocks[b as usize + 1].at - 1)
    }

    pub fn block_of(&self, place: u32) -> u32 {
        self.blocks.partition_point(|b| b.at <= place) as u32 - 1
    }

    /// The innermost loop around a place. There is none if the last one that begins before it and all around that one
    /// are over.
    #[inline]
    pub fn innermost_loop(&self, place: u32) -> Option<usize> {
        let mut at = self.loops.partition_point(|l| l.0 <= place).wrapping_sub(1);
        while let Some(l) = self.loops.get(at) {
            if place <= l.1 {
                return Some(at);
            }
            at = self.outer[at] as usize;
        }
        None
    }

    /// The outermost loop around a place that satisfies `which`. If a loop does not, those around it must not either.
    #[inline]
    pub fn loop_around(&self, place: u32, which: impl Fn((u32, u32)) -> bool) -> Option<(u32, u32)> {
        if self.loops.is_empty() {
            return None;
        }
        let mut found = None;
        let mut at = self.innermost_loop(place)?;
        while let Some(l) = self.loops.get(at).filter(|l| which(**l)) {
            found = Some(*l);
            at = self.outer[at] as usize;
        }
        found
    }
}
