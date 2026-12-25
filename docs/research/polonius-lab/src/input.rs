//! What a solver gets: the log of one body, in the order in which a compiler meets things, and what rustc said about it.
//! Nothing is indexed: whoever wants the uses of a variable or the relations of a region makes the index, and that is counted.
use std::fs;

pub const USE: u32 = 0; // variable
pub const DEF: u32 = 1; // variable: its value before is gone
pub const REL: u32 = 2; // region a flows into region b here
pub const LOAN: u32 = 3; // loan, region
pub const CONFLICT: u32 = 4; // loan: this place would be an error if the loan were alive
pub const KILL: u32 = 5; // loan: what it was made through is assigned to
/// As REL, but only by the rules of Polonius: where a check `T: 'a` held, the lifetimes in T that outlive 'a flow into it. NLL has no use for it.
pub const TEST: u32 = 6;

/// Events of one point stand in the order CONFLICT, USE, LOAN, REL, KILL, DEF.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub point: u32,
    pub kind: u32,
    pub a: u32,
    pub b: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Block {
    /// Its first point; the solvers do not need it.
    pub first: u32,
    /// Its events: `events[start..end]`.
    pub start: u32,
    pub end: u32,
    /// Its successors: `succ[succ_start..succ_end]`.
    pub succ_start: u32,
    pub succ_end: u32,
}

pub use crate::log::{BACKWARD, FORWARD, UNIVERSAL};

#[derive(Clone, Default, Debug)]
pub struct Body {
    pub name: String,
    pub points: u32,
    pub blocks: Vec<Block>,
    pub succ: Vec<u32>,
    pub events: Vec<Event>,
    /// Region of variable v: `var_regions[var_start[v]..var_start[v + 1]]`.
    pub var_start: Vec<u32>,
    pub var_regions: Vec<u32>,
    /// FORWARD, BACKWARD, UNIVERSAL of each region.
    pub flags: Vec<u8>,
    /// Relations that hold everywhere.
    pub always: Vec<(u32, u32)>,
    pub loans: u32,
    /// What rustc's own data say: (loan, point) of each conflict with a loan that is alive.
    pub nll: Vec<(u32, u32)>,
    pub alpha: Vec<(u32, u32)>,
    /// rustc reports an error about a loan in this body: with NLL, with Polonius; 2: not known.
    pub errors: [u32; 2],
}

impl Body {
    pub fn vars(&self) -> usize {
        self.var_start.len() - 1
    }
    pub fn regions(&self) -> usize {
        self.flags.len()
    }
    pub fn regions_of(&self, var: u32) -> &[u32] {
        &self.var_regions[self.var_start[var as usize] as usize..self.var_start[var as usize + 1] as usize]
    }
    pub fn succ_of(&self, block: u32) -> &[u32] {
        let b = &self.blocks[block as usize];
        &self.succ[b.succ_start as usize..b.succ_end as usize]
    }
    /// Points of a block.
    pub fn points_of(&self, block: usize) -> std::ops::Range<u32> {
        self.blocks[block].first..self.blocks.get(block + 1).map_or(self.points, |b| b.first)
    }
    /// The body as it is written down for the rules of NLL: without what only Polonius asks.
    pub fn for_nll(&self) -> Body {
        let mut b = self.clone();
        b.events.retain(|e| e.kind != TEST);
        for (i, block) in b.blocks.iter_mut().enumerate() {
            let places = self.points_of(i);
            let first = |p: u32| b.events.partition_point(|e| e.point < p) as u32;
            (block.start, block.end) = (first(places.start), first(places.end));
        }
        b
    }
    pub fn has_conflict(&self) -> bool {
        self.events.iter().any(|e| e.kind == CONFLICT)
    }
}

struct Writer(Vec<u8>);
impl Writer {
    fn word(&mut self, x: u32) {
        self.0.extend(x.to_le_bytes());
    }
    fn list(&mut self, l: &[u32]) {
        self.word(l.len() as u32);
        l.iter().for_each(|x| self.word(*x));
    }
    fn pairs(&mut self, l: &[(u32, u32)]) {
        self.word(l.len() as u32);
        l.iter().for_each(|x| {
            self.word(x.0);
            self.word(x.1);
        });
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn word(&mut self) -> u32 {
        let (x, rest) = self.0.split_at(4);
        self.0 = rest;
        u32::from_le_bytes(x.try_into().unwrap())
    }
    fn list(&mut self) -> Vec<u32> {
        (0..self.word()).map(|_| self.word()).collect()
    }
    fn pairs(&mut self) -> Vec<(u32, u32)> {
        (0..self.word()).map(|_| (self.word(), self.word())).collect()
    }
}

pub fn save(path: &str, bodies: &[Body]) {
    let mut w = Writer(vec![]);
    for b in bodies {
        w.word(b.name.len() as u32);
        w.0.extend(b.name.as_bytes());
        w.word(b.points);
        w.word(b.loans);
        w.word(b.blocks.len() as u32);
        for x in &b.blocks {
            [x.first, x.start, x.end, x.succ_start, x.succ_end].iter().for_each(|x| w.word(*x));
        }
        w.list(&b.succ);
        w.word(b.events.len() as u32);
        for e in &b.events {
            [e.point, e.kind, e.a, e.b].iter().for_each(|x| w.word(*x));
        }
        w.list(&b.var_start);
        w.list(&b.var_regions);
        w.list(&b.flags.iter().map(|f| *f as u32).collect::<Vec<_>>());
        w.pairs(&b.always);
        w.pairs(&b.nll);
        w.pairs(&b.alpha);
        w.word(b.errors[0]);
        w.word(b.errors[1]);
    }
    fs::write(path, w.0).unwrap();
}

pub fn load(path: &str) -> Vec<Body> {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut r = Reader(&bytes);
    let mut out = vec![];
    while !r.0.is_empty() {
        let n = r.word() as usize;
        let (name, rest) = r.0.split_at(n);
        let name = String::from_utf8(name.to_vec()).unwrap();
        r.0 = rest;
        let points = r.word();
        let loans = r.word();
        let blocks = (0..r.word()).map(|_| Block { first: r.word(), start: r.word(), end: r.word(), succ_start: r.word(), succ_end: r.word() }).collect();
        let succ = r.list();
        let events = (0..r.word()).map(|_| Event { point: r.word(), kind: r.word(), a: r.word(), b: r.word() }).collect();
        let var_start = r.list();
        let var_regions = r.list();
        let flags = r.list().iter().map(|f| *f as u8).collect();
        let (always, nll, alpha) = (r.pairs(), r.pairs(), r.pairs());
        let errors = [r.word(), r.word()];
        out.push(Body { name, points, blocks, succ, events, var_start, var_regions, flags, always, loans, nll, alpha, errors });
    }
    out
}
