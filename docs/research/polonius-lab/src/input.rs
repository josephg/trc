//! Bodies in files.
pub use crate::body::*;
use std::fs;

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
