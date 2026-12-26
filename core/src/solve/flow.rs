//! Question 4 in one pass: at which places does a region that is alive hold a loan?
//!  Loans move through a graph, and it is the same for all loans. A region that is alive in part of the body is cut
//! into runs: places one after the other in one block at which it is alive. If loans move forwards and backwards in it,
//! all runs that touch are one node. If only forwards, a node is what remains of a run from the place where loans come
//! in. Regions are cut up when the first loan comes by.
//!  Regions that are equal everywhere, as a lifetime that the caller chose and that of the variable for the argument,
//! are one region here (`Same`). Otherwise each loan would move between them at each place of the body.
//!  The graph is made from the loans on, by the search of Tarjan, which gives its strongly connected components, last
//! ones first. What is in one component holds the same loans, so each 64 loans take one look at each edge between
//! components, and no more.
use super::{live::*, log::*};

/// With fewer blocks it costs more to find regions that are the same than to walk through each of them.
const MANY_BLOCKS: usize = 30;

/// A run of a region.
#[derive(Clone, Copy)]
struct Piece {
    span: Span,
    block: u32,
    /// The node of loans that come in where it begins; in a region with both directions, that of loans that come in
    /// anywhere. NONE: not made yet.
    node: u32,
    /// The next piece of the same node. If loans only move forwards: where in `onward` the pieces are that they move on
    /// to.
    next: u32,
}

/// A region that was cut up: its pieces, in order, and its relations.
#[derive(Clone, Copy, Default)]
struct Region {
    made: u32,
    pieces: (u32, u32),
    rels: (u32, u32),
    /// Of the relations, those from here on hold everywhere.
    always: u32,
    /// Where loans move backwards though the region as a whole only leads forwards: a part of `backs`, in order. See
    /// `Graph::expand_forward`.
    backs: (u32, u32),
    flags: u8,
}

/// Regions with relations everywhere in both directions, so that a loan in one is in all, stand for one region.
#[derive(Clone, Copy, Default)]
struct Same {
    made: u32,
    /// The one that stands for all.
    first: u32,
    /// The next one, or NONE.
    next: u32,
}

#[derive(Clone, Copy)]
struct Node {
    region: u32,
    /// The first of its pieces, or NONE: the region is alive nowhere in `asked`.
    piece: u32,
    /// Where loans come in; not used if they move both ways and it has a piece.
    asked: Span,
    /// Its relations, if they move both ways: a list in `links`.
    links: u32,
    /// Order in which the search came here, from 1; 0: it did not yet.
    number: u32,
    low: u32,
    /// Its component, or NONE as long as that is not known.
    comp: u32,
    /// The next node with the same hash.
    next: u32,
}

/// A node that the search is at.
struct Call {
    node: u32,
    /// Its edges that are left: `edges[first..edge]`, taken from the end.
    first: u32,
    edge: u32,
    /// `cross[from..]` is of this node and of what was reached from it.
    cross: u32,
}

/// Where a region of a component is alive in a block.
struct Alive {
    span: Span,
    comp: u32,
    next: u32,
}

/// The relations and pieces of the regions, and the nodes made from them.
#[derive(Default)]
struct Graph {
    regions: Vec<Region>,
    now: u32,
    same: Vec<Same>,
    backs: Vec<Run>,
    /// To find regions that are the same.
    pairs: Vec<(u32, u32, bool)>,
    group: Vec<(u32, u8, u32)>,
    pieces: Vec<Piece>,
    rels: Vec<(u32, u32)>,  // place, region it flows into
    links: Vec<(u32, u32)>, // relation, next link
    /// Lists of pieces, each with NONE at the end.
    onward: Vec<u32>,
    nodes: Vec<Node>,
    table: Vec<u32>,
    /// The edges of the nodes that the search is at.
    edges: Vec<u32>,
    /// No list may get longer: each region is cut up once, each node is made and visited once.
    limit: usize,
    runs: [Vec<Run>; 2],
    /// While a region is cut up: its piece where a block begins and where it ends. What is not of this region is old.
    begins: Vec<u32>,
    stops: Vec<u32>,
}

#[derive(Default)]
pub struct Flow {
    /// Tests set it, so that equal regions are looked for in small bodies as well.
    pub always_find_same: bool,
    graph: Graph,
    calls: Vec<Call>,
    stack: Vec<u32>,
    count: u32,
    /// Components that were reached from components that are not done.
    cross: Vec<u32>,
    /// Of each component: the end of its edges in `out`; they go to components with smaller numbers.
    ends: Vec<u32>,
    out: Vec<u32>,
    /// Of each component: the last one with an edge to it.
    entered: Vec<u32>,
    held: Vec<u64>,
    /// Of each block: its first item in `alive`.
    first: Vec<u32>,
    alive: Vec<Alive>,
    /// Of each block: the loans that are alive in all of it, and for which run that was worked out.
    whole: Vec<(u32, u64)>,
    run: u32,
}

impl Flow {
    pub fn begin(&mut self, log: &Log) {
        self.graph.begin(log);
        if log.blocks.len() > MANY_BLOCKS || self.always_find_same {
            self.graph.find_same(log);
        }
        self.count = 0;
        self.ends.clear();
        self.out.clear();
        self.entered.clear();
        self.alive.clear();
        self.first.clear();
        self.first.resize(log.blocks.len(), NONE);
        self.whole.clear();
        self.whole.resize(log.blocks.len(), (0, 0));
        self.run = 0;
    }

    /// How large the graph of the last body became: pieces, nodes, components, edges between them. These do not depend
    /// on the machine.
    pub fn sizes(&self) -> [usize; 4] {
        [self.graph.pieces.len(), self.graph.nodes.len(), self.ends.len(), self.out.len()]
    }

    /// The component that a loan starts in.
    pub fn start(&mut self, log: &Log, live: &mut Live, loan: &Loan) -> u32 {
        self.graph.edges.clear();
        let region = self.graph.first_of(loan.region);
        self.graph.enter(log, live, region, (loan.place, loan.place));
        // At one place there is one node.
        let n = self.graph.edges.pop().unwrap();
        if self.graph.nodes[n as usize].number == 0 {
            self.search(log, live, n);
        }
        self.graph.nodes[n as usize].comp
    }

    /// Where are the loans that start in these components? After it `alive_until` answers for them by their position in
    /// the list.
    pub fn pass(&mut self, starts: impl Iterator<Item = u32>) {
        self.run += 1;
        self.held.clear();
        self.held.resize(self.ends.len(), 0);
        for (i, c) in starts.enumerate() {
            self.held[c as usize] |= 1 << i;
        }
        for c in (0..self.ends.len()).rev() {
            let held = self.held[c];
            if held != 0 {
                let first = if c == 0 { 0 } else { self.ends[c - 1] };
                for to in &self.out[first as usize..self.ends[c] as usize] {
                    self.held[*to as usize] |= held;
                }
            }
        }
    }

    /// The first place in block `b` from `p` on where loan `i` of the list is not alive.
    pub fn alive_until(&mut self, log: &Log, i: u32, b: u32, mut p: u32) -> u32 {
        let past = log.places(b).1 + 1;
        if self.whole(log, b) >> i & 1 != 0 {
            return past;
        }
        loop {
            let old = p;
            let mut at = self.first[b as usize];
            while at != NONE {
                let x = &self.alive[at as usize];
                if x.span.0 <= p && p <= x.span.1 && self.held[x.comp as usize] >> i & 1 != 0 {
                    p = x.span.1 + 1;
                }
                at = x.next;
            }
            if p == old || p >= past {
                return p;
            }
        }
    }

    fn whole(&mut self, log: &Log, b: u32) -> u64 {
        let (run, loans) = self.whole[b as usize];
        if run == self.run {
            return loans;
        }
        let places = log.places(b);
        let mut loans = 0;
        let mut at = self.first[b as usize];
        while at != NONE {
            let x = &self.alive[at as usize];
            if x.span == places {
                loans |= self.held[x.comp as usize];
            }
            at = x.next;
        }
        self.whole[b as usize] = (self.run, loans);
        loans
    }

    /// Finds the components of all that is reached from node `n`.
    fn search(&mut self, log: &Log, live: &mut Live, n: u32) {
        self.visit(log, live, n);
        while let Some(call) = self.calls.last_mut() {
            let n = call.node as usize;
            let nodes = &mut self.graph.nodes;
            if call.edge > call.first {
                call.edge -= 1;
                let to = self.graph.edges.pop().unwrap();
                let x = &nodes[to as usize];
                if x.number == 0 {
                    self.visit(log, live, to);
                } else if x.comp != NONE {
                    self.cross.push(x.comp);
                } else {
                    let number = x.number;
                    nodes[n].low = nodes[n].low.min(number);
                }
                continue;
            }
            let cross = call.cross;
            self.calls.pop();
            let low = nodes[n].low;
            if low == nodes[n].number {
                self.component(n as u32, cross);
            }
            if let Some(parent) = self.calls.last() {
                let comp = self.graph.nodes[n].comp;
                let parent = &mut self.graph.nodes[parent.node as usize];
                parent.low = parent.low.min(low);
                if comp != NONE {
                    self.cross.push(comp);
                }
            }
        }
    }

    fn visit(&mut self, log: &Log, live: &mut Live, n: u32) {
        self.count += 1;
        debug_assert!(self.count as usize <= self.graph.nodes.len(), "a node is visited twice");
        let x = &mut self.graph.nodes[n as usize];
        (x.number, x.low) = (self.count, self.count);
        self.stack.push(n);
        let first = self.graph.edges.len() as u32;
        self.graph.expand(log, live, n);
        assert!(self.graph.edges.len() <= 8 * self.graph.limit, "too many edges");
        self.calls.push(Call {
            node: n,
            first,
            edge: self.graph.edges.len() as u32,
            cross: self.cross.len() as u32,
        });
    }

    /// The nodes from `root` on in the stack are a component; `cross[from..]` is where it leads.
    fn component(&mut self, root: u32, from: u32) {
        let comp = self.ends.len() as u32;
        self.entered.push(NONE);
        for to in self.cross.drain(from as usize..) {
            if std::mem::replace(&mut self.entered[to as usize], comp) != comp {
                self.out.push(to);
            }
        }
        self.ends.push(self.out.len() as u32);
        loop {
            let n = self.stack.pop().unwrap();
            self.graph.nodes[n as usize].comp = comp;
            self.alive_in(n, comp);
            if n == root {
                break;
            }
        }
    }

    /// Notes where the region of node `n` is alive in it.
    fn alive_in(&mut self, n: u32, comp: u32) {
        let node = &self.graph.nodes[n as usize];
        if node.piece == NONE {
            return;
        }
        let way = self.graph.regions[node.region as usize].flags & (FORWARD | BACKWARD);
        let mut at = node.piece;
        while at != NONE {
            let piece = &self.graph.pieces[at as usize];
            let span = match way {
                FORWARD => (node.asked.0, piece.span.1),
                BACKWARD => (piece.span.0, node.asked.1),
                _ => piece.span,
            };
            // Many regions of one component may be alive in all of a block: once is enough.
            let first = &mut self.first[piece.block as usize];
            if !self
                .alive
                .get(*first as usize)
                .is_some_and(|a| a.comp == comp && a.span == span)
            {
                self.alive.push(Alive { span, comp, next: *first });
                *first = self.alive.len() as u32 - 1;
            }
            at = if way == FORWARD | BACKWARD { piece.next } else { NONE };
        }
    }
}

impl Graph {
    fn begin(&mut self, log: &Log) {
        self.now += 1;
        if self.regions.len() < log.regions.len() || self.now == u32::MAX {
            self.regions.clear();
            self.regions.resize(log.regions.len(), Region::default());
            self.same.clear();
            self.same.resize(log.regions.len(), Same::default());
            self.now = 1;
        }
        self.backs.clear();
        if self.begins.len() < log.blocks.len() {
            self.begins.resize(log.blocks.len(), 0);
            self.stops.resize(log.blocks.len(), 0);
        }
        // A region has at most one piece more in a block than it gets new values there, and nodes begin at those, at
        // relations and at loans.
        self.limit =
            8 * (log.regions.len() * log.blocks.len() + 2 * log.mentions.len() + log.rels.len() + log.loans.len());
        self.pieces.clear();
        self.rels.clear();
        self.links.clear();
        self.onward.clear();
        self.nodes.clear();
        if self.table.len() > 256 && self.table.len() > log.rels.len() * 64 {
            self.table.clear();
        }
        let n = self.table.len().max(64);
        self.table.clear();
        self.table.resize(n, NONE);
    }

    /// The region that stands for `r`.
    fn first_of(&self, r: u32) -> u32 {
        let x = &self.same[r as usize];
        if x.made == self.now {
            x.first
        } else {
            r
        }
    }

    /// The region that stands for the same as `r` after `r`, or NONE.
    fn next_of(&self, r: u32) -> u32 {
        let x = &self.same[r as usize];
        if x.made == self.now {
            x.next
        } else {
            NONE
        }
    }

    /// While `find_same` runs: `first` leads to the one that stands for all.
    fn root_of_same(&mut self, mut r: u32) -> u32 {
        while self.first_of(r) != r {
            r = self.first_of(r);
        }
        r
    }

    fn find_same(&mut self, log: &Log) {
        self.pairs.clear();
        self.pairs.extend(
            log.always
                .iter()
                .filter(|x| x.0 != x.1)
                .map(|(a, b)| (*a.min(b), *a.max(b), a < b)),
        );
        self.pairs.sort_unstable();
        self.pairs.dedup();
        self.group.clear();
        for i in 1..self.pairs.len() {
            let ((a, b, _), (c, d, _)) = (self.pairs[i - 1], self.pairs[i]);
            if (a, b) != (c, d) {
                continue;
            }
            for r in [a, b] {
                if self.same[r as usize].made != self.now {
                    self.same[r as usize] = Same { made: self.now, first: r, next: NONE };
                    self.group.push((0, 0, r));
                }
            }
            let (a, b) = (self.root_of_same(a), self.root_of_same(b));
            self.same[a as usize].first = b;
        }
        for i in 0..self.group.len() {
            let r = self.group[i].2;
            self.group[i] = (self.root_of_same(r), log.regions[r as usize].flags as u8 & (FORWARD | BACKWARD), r);
        }
        self.group.sort_unstable();
        let mut from = 0;
        while from < self.group.len() {
            let len = self.group[from..].iter().take_while(|x| x.0 == self.group[from].0).count();
            self.set_same(log, from, from + len);
            from += len;
        }
    }

    /// `group[from..to]` are all the same. If one of them leads forwards everywhere, one region can stand for all;
    /// otherwise one for each way in which loans move in them.
    fn set_same(&mut self, log: &Log, from: usize, to: usize) {
        let everywhere = FORWARD | UNIVERSAL;
        let one = self.group[from..to]
            .iter()
            .any(|x| log.regions[x.2 as usize].flags as u8 & everywhere == everywhere);
        let mut first = from;
        for i in from..to {
            if !one && self.group[i].1 != self.group[first].1 {
                first = i;
            }
            let next = self.group[..to]
                .get(i + 1)
                .filter(|x| one || x.1 == self.group[i].1)
                .map_or(NONE, |x| x.2);
            self.same[self.group[i].2 as usize] = Same { made: self.now, first: self.group[first].2, next };
        }
    }

    /// Cuts region `r` up, which stands for itself, if that was not done yet.
    fn region(&mut self, log: &Log, live: &mut Live, r: u32) -> Region {
        if self.regions[r as usize].made == self.now {
            return self.regions[r as usize];
        }
        let first_rel = self.rels.len() as u32;
        let flags = self.flags_of(log, r);
        self.add_rels(log, r);
        let rels = &self.rels[first_rel as usize..];
        let always = first_rel + rels.partition_point(|x| x.0 != EVERYWHERE) as u32;
        let first = self.pieces.len() as u32;
        let backs = self.backs.len() as u32;
        self.runs_of(log, live, r, flags);
        assert!(first as usize + self.runs[0].len() <= self.limit, "a region has too many pieces");
        self.pieces.extend(
            self.runs[0]
                .iter()
                .map(|x| Piece { span: x.span, block: x.block, node: NONE, next: NONE }),
        );
        let region = Region {
            made: self.now,
            pieces: (first, self.pieces.len() as u32),
            rels: (first_rel, self.rels.len() as u32),
            always,
            backs: (backs, self.backs.len() as u32),
            flags,
        };
        self.regions[r as usize] = region;
        if flags & FORWARD != 0 && flags & BACKWARD != 0 {
            self.join(log, live, region);
            self.nodes_of_joined(r, region);
            self.link_rels(log, region);
        } else if flags & FORWARD != 0 {
            self.lead_on(log, region);
        }
        region
    }

    /// The flags of a region that stands for several.
    fn flags_of(&self, log: &Log, r: u32) -> u8 {
        let flags = log.regions[r as usize].flags as u8;
        if self.next_of(r) == NONE {
            return flags;
        }
        let list = std::iter::successors(Some(r), |r| Some(self.next_of(*r)).filter(|r| *r != NONE))
            .map(|r| log.regions[r as usize].flags as u8);
        // What only leads backwards in some places is in `backs`.
        let everywhere = list.clone().filter(|f| f & UNIVERSAL != 0).fold(0, |all, f| all | f);
        if everywhere & FORWARD != 0 {
            everywhere
        } else {
            list.fold(0, |all, f| all | f)
        }
    }

    /// Where region `r` is alive, in `runs[0]`; adds to `backs`.
    fn runs_of(&mut self, log: &Log, live: &mut Live, r: u32, flags: u8) {
        live.runs(log, r, &mut self.runs);
        let mut x = self.next_of(r);
        if x == NONE {
            return;
        }
        if flags & UNIVERSAL == 0 {
            while x != NONE {
                let all = std::mem::take(&mut self.runs[0]);
                live.runs(log, x, &mut self.runs);
                self.runs[1].clear();
                self.runs[1].extend_from_slice(&all);
                merge_runs(&mut self.runs);
                x = self.next_of(x);
            }
            return;
        }
        if flags & BACKWARD == 0 {
            self.add_backs(log, live, r);
        }
        self.runs[0].clear();
        self.runs[0].extend((0..log.blocks.len() as u32 - 1).map(|b| Run { span: log.places(b), block: b }));
    }

    /// Notes where those of the same regions as `r` are alive in which loans move backwards.
    fn add_backs(&mut self, log: &Log, live: &mut Live, r: u32) {
        let from = self.backs.len();
        let mut x = r;
        while x != NONE {
            if log.regions[x as usize].flags as u8 & BACKWARD != 0 {
                live.runs(log, x, &mut self.runs);
                self.backs.extend_from_slice(&self.runs[0]);
            }
            x = self.next_of(x);
        }
        self.backs[from..].sort_unstable_by_key(|x| x.span);
        // Those that touch are one.
        let mut kept = from;
        for i in from..self.backs.len() {
            let x = self.backs[i];
            if kept > from && self.backs[kept - 1].block == x.block && self.backs[kept - 1].span.1 + 1 >= x.span.0 {
                self.backs[kept - 1].span.1 = self.backs[kept - 1].span.1.max(x.span.1);
            } else {
                self.backs[kept] = x;
                kept += 1;
            }
        }
        self.backs.truncate(kept);
    }

    fn add_rels(&mut self, log: &Log, r: u32) {
        let from = self.rels.len();
        let mut region = r;
        while region != NONE {
            let mut at = log.regions[region as usize].rel;
            while at != NONE {
                let x = &log.rels[at as usize];
                let to = self.first_of(x.to);
                if to != r {
                    self.rels.push((x.at, to));
                }
                at = x.next;
            }
            region = self.next_of(region);
        }
        // Written in order, but for those without a place, which come after the others or before.
        self.rels[from..].reverse();
        self.rels[from..].sort_by_key(|x| x.0);
    }

    /// For loans that move forwards: which pieces come after each.
    fn lead_on(&mut self, log: &Log, region: Region) {
        let (first, end) = region.pieces;
        for i in first..end {
            let x = &self.pieces[i as usize];
            if x.span.0 == log.places(x.block).0 {
                self.begins[x.block as usize] = i;
            }
        }
        for i in first..end {
            let x = self.pieces[i as usize];
            self.pieces[i as usize].next = self.onward.len() as u32;
            if x.span.1 == log.places(x.block).1 {
                for y in log.succ_of(x.block) {
                    if let Some(to) = self.beginning(log, region, *y) {
                        self.onward.push(to);
                    }
                }
            }
            self.onward.push(NONE);
        }
    }

    /// Finds which pieces touch, by way of the blocks: until `nodes_of_joined`, `next` is a piece of the same node with
    /// a smaller number.
    fn join(&mut self, log: &Log, live: &mut Live, region: Region) {
        let (first, end) = region.pieces;
        for i in first..end {
            let x = &mut self.pieces[i as usize];
            x.next = i;
            let places = log.places(x.block);
            if x.span.0 == places.0 {
                self.begins[x.block as usize] = i;
            }
            if x.span.1 == places.1 {
                self.stops[x.block as usize] = i;
            }
        }
        for i in first..end {
            let x = self.pieces[i as usize];
            if x.span.0 != log.blocks[x.block as usize].at {
                continue;
            }
            for y in live.pred_of(log, x.block) {
                if let Some(before) = self
                    .of_block(&self.stops, region, *y)
                    .filter(|p| self.pieces[*p as usize].span.1 == log.places(*y).1)
                {
                    self.unite(i, before);
                } else {
                    // Not alive at the end of the block before, but a loan that is there moves on to all blocks after
                    // it.
                    let other = log.succ_of(*y).iter().find_map(|z| self.beginning(log, region, *z)).unwrap();
                    self.unite(i, other);
                }
            }
        }
    }

    /// The piece noted for block `b`, if it is of this region.
    fn of_block(&self, list: &[u32], region: Region, b: u32) -> Option<u32> {
        let i = list[b as usize];
        (region.pieces.0 <= i && i < region.pieces.1 && self.pieces[i as usize].block == b).then_some(i)
    }

    /// While the region is cut up: its piece where block `b` begins.
    fn beginning(&self, log: &Log, region: Region, b: u32) -> Option<u32> {
        self.of_block(&self.begins, region, b)
            .filter(|p| self.pieces[*p as usize].span.0 == log.blocks[b as usize].at)
    }

    fn root(&mut self, mut i: u32) -> u32 {
        loop {
            let up = self.pieces[i as usize].next;
            if up == i {
                return i;
            }
            let next = self.pieces[up as usize].next;
            self.pieces[i as usize].next = next;
            i = next;
        }
    }

    fn unite(&mut self, i: u32, j: u32) {
        let (i, j) = (self.root(i), self.root(j));
        self.pieces[i.max(j) as usize].next = i.min(j);
    }

    /// Makes a node for each set of pieces that touch, with a list of them.
    fn nodes_of_joined(&mut self, r: u32, region: Region) {
        for i in region.pieces.0..region.pieces.1 {
            let root = self.root(i);
            if root == i {
                self.pieces[i as usize].node = self.add_node(r, NONE, self.pieces[i as usize].span);
            } else {
                self.pieces[i as usize].node = self.pieces[root as usize].node;
            }
        }
        for i in region.pieces.0..region.pieces.1 {
            let node = &mut self.nodes[self.pieces[i as usize].node as usize];
            self.pieces[i as usize].next = std::mem::replace(&mut node.piece, i);
        }
    }

    /// Gives the relations of a region with both directions to its nodes. They count one place before a piece as well.
    fn link_rels(&mut self, log: &Log, region: Region) {
        for i in region.rels.0..region.always {
            let at = self.rels[i as usize].0;
            if let Some(p) = self.piece_near(log, region, at) {
                let node = &mut self.nodes[self.pieces[p as usize].node as usize];
                self.links
                    .push((i, std::mem::replace(&mut node.links, self.links.len() as u32)));
            }
        }
    }

    /// The piece that place `at` is in, or that begins after it. If several blocks come after it, their pieces are of
    /// one node.
    fn piece_near(&self, log: &Log, region: Region, at: u32) -> Option<u32> {
        let i = self.piece_from(region, at);
        if i < region.pieces.1 {
            let x = &self.pieces[i as usize];
            if x.span.0 <= at || x.span.0 == at + 1 && x.block == log.block_of(at) {
                return Some(i);
            }
        }
        let b = log.block_of(at);
        if at != log.places(b).1 {
            return None;
        }
        log.succ_of(b)
            .iter()
            .find_map(|y| self.piece_at(region, log.blocks[*y as usize].at))
    }

    /// The first piece that ends at `at` or later.
    fn piece_from(&self, region: Region, at: u32) -> u32 {
        let list = &self.pieces[region.pieces.0 as usize..region.pieces.1 as usize];
        region.pieces.0 + list.partition_point(|x| x.span.1 < at) as u32
    }

    fn piece_at(&self, region: Region, at: u32) -> Option<u32> {
        let i = self.piece_from(region, at);
        (i < region.pieces.1 && self.pieces[i as usize].span.0 <= at).then_some(i)
    }

    fn add_node(&mut self, region: u32, piece: u32, asked: Span) -> u32 {
        assert!(self.nodes.len() < self.limit, "too many nodes");
        self.nodes
            .push(Node { region, piece, asked, links: NONE, number: 0, low: 0, comp: NONE, next: NONE });
        self.nodes.len() as u32 - 1
    }

    /// Adds the nodes for loans that are in region `r` everywhere in `asked`, which is in one block, to `edges`.
    fn enter(&mut self, log: &Log, live: &mut Live, r: u32, asked: Span) {
        debug_assert!(self.first_of(r) == r);
        let region = self.region(log, live, r);
        let mut i = self.piece_from(region, asked.0);
        let mut at = asked.0;
        // `at` grows with each step.
        while at <= asked.1 {
            let piece = if i < region.pieces.1 {
                self.pieces[i as usize].span
            } else {
                (NONE, NONE)
            };
            if at < piece.0 {
                // It is not alive in between.
                let to = asked.1.min(piece.0 - 1);
                let n = self.find(r, NONE, (at, to));
                self.edges.push(n);
                at = to + 1;
            } else {
                self.enter_piece(r, region, i, (at, asked.1.min(piece.1)));
                at = piece.1 + 1;
                i += 1;
            }
        }
    }

    /// Loans come in at each place in `asked`, all in piece `i`.
    fn enter_piece(&mut self, r: u32, region: Region, i: u32, asked: Span) {
        let piece = self.pieces[i as usize];
        let way = region.flags & (FORWARD | BACKWARD);
        let n = match way {
            FORWARD if asked.0 == piece.span.0 => self.node_at_start(r, i),
            FORWARD => self.find(r, i, (asked.0, asked.0)),
            BACKWARD => self.find(r, i, (asked.1, asked.1)),
            _ => piece.node,
        };
        self.edges.push(n);
    }

    fn node_at_start(&mut self, r: u32, i: u32) -> u32 {
        let piece = self.pieces[i as usize];
        if piece.node != NONE {
            return piece.node;
        }
        let n = self.add_node(r, i, (piece.span.0, piece.span.0));
        self.pieces[i as usize].node = n;
        n
    }

    fn slot(&self, r: u32, asked: Span) -> usize {
        let hash = ((r as u64) << 32 | asked.0 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32;
        hash as usize & (self.table.len() - 1)
    }

    fn find(&mut self, r: u32, piece: u32, asked: Span) -> u32 {
        let slot = self.slot(r, asked);
        let mut at = self.table[slot];
        while at != NONE {
            let n = &self.nodes[at as usize];
            if n.region == r && n.asked == asked {
                return at;
            }
            at = n.next;
        }
        let id = self.add_node(r, piece, asked);
        self.nodes[id as usize].next = self.table[slot];
        self.table[slot] = id;
        if self.nodes.len() > self.table.len() * 2 {
            self.grow();
        }
        id
    }

    fn grow(&mut self) {
        let old = std::mem::take(&mut self.table);
        self.table.resize(old.len() * 4, NONE);
        for mut at in old {
            while at != NONE {
                let x = self.nodes[at as usize];
                let slot = self.slot(x.region, x.asked);
                self.nodes[at as usize].next = std::mem::replace(&mut self.table[slot], at);
                at = x.next;
            }
        }
    }

    /// Adds the nodes that `n` leads to to `edges`.
    fn expand(&mut self, log: &Log, live: &mut Live, n: u32) {
        let node = self.nodes[n as usize];
        let region = self.regions[node.region as usize];
        if node.piece == NONE {
            return self.expand_gap(log, live, node, region);
        }
        match region.flags & (FORWARD | BACKWARD) {
            FORWARD => self.expand_forward(log, live, node, region),
            BACKWARD => self.expand_backward(log, live, node, region),
            _ => self.expand_joined(log, live, node, region),
        }
    }

    /// Relations of the region with a place in `span`.
    fn follow_rels(&mut self, log: &Log, live: &mut Live, region: Region, span: Span) {
        let from = self.rel_from(region, span.0);
        for i in from..region.always {
            let (at, to) = self.rels[i as usize];
            if at > span.1 {
                break;
            }
            self.enter(log, live, to, (at, at));
        }
    }

    fn follow_always(&mut self, log: &Log, live: &mut Live, region: Region, span: Span) {
        for i in region.always..region.rels.1 {
            self.enter(log, live, self.rels[i as usize].1, span);
        }
    }

    fn rel_from(&self, region: Region, at: u32) -> u32 {
        let list = &self.rels[region.rels.0 as usize..region.always as usize];
        region.rels.0 + list.partition_point(|x| x.0 < at) as u32
    }

    /// Loans in a region that is not alive there go nowhere but by its relations, and on to the place after.
    fn expand_gap(&mut self, log: &Log, live: &mut Live, node: Node, region: Region) {
        self.follow_rels(log, live, region, node.asked);
        self.follow_always(log, live, region, node.asked);
        if region.flags & FORWARD != 0 && region.pieces.0 != region.pieces.1 {
            self.go_on(log, node.region, region, log.block_of(node.asked.1), node.asked.1);
        }
    }

    /// From place `at` to the next one, if the region is alive there.
    fn go_on(&mut self, log: &Log, r: u32, region: Region, b: u32, at: u32) {
        if at < log.places(b).1 {
            self.enter_start(r, region, at + 1);
            return;
        }
        for y in log.succ_of(b) {
            self.enter_start(r, region, log.blocks[*y as usize].at);
        }
    }

    /// Loans come to `at`; if a piece is there it begins there.
    fn enter_start(&mut self, r: u32, region: Region, at: u32) {
        if let Some(i) = self.piece_at(region, at) {
            self.enter_piece(r, region, i, (at, at));
        }
    }

    /// Up to the next relation, so that all who come in before it share what follows.
    fn expand_forward(&mut self, log: &Log, live: &mut Live, node: Node, region: Region) {
        let piece = self.pieces[node.piece as usize];
        let from = node.asked.0;
        if region.backs.0 != region.backs.1 {
            self.go_back(log, live, node.region, region, piece.block, from);
        }
        self.follow_always(log, live, region, (from, piece.span.1));
        let i = self.rel_from(region, from);
        let next = |g: &Graph, i: u32| {
            if i < region.always {
                Some(g.rels[i as usize].0).filter(|at| *at <= piece.span.1)
            } else {
                None
            }
        };
        if let Some(at) = next(self, i) {
            self.follow_rels(log, live, region, (at, at));
            if next(self, self.rel_from(region, at + 1)).is_some() {
                self.enter_piece(node.region, region, node.piece, (at + 1, at + 1));
                return;
            }
        }
        let mut at = piece.next as usize;
        while self.onward[at] != NONE {
            let to = self.node_at_start(node.region, self.onward[at]);
            self.edges.push(to);
            at += 1;
        }
    }

    /// A loan at `from` that is in one of `backs` gets to the place before that. From there it leads forwards again, so
    /// that is enough; what begins after `from` leads back to no other place than those to which the loan comes anyway.
    fn go_back(&mut self, log: &Log, live: &mut Live, r: u32, region: Region, b: u32, from: u32) {
        let list = &self.backs[region.backs.0 as usize..region.backs.1 as usize];
        let Some(run) = list
            .get(list.partition_point(|x| x.span.1 < from))
            .copied()
            .filter(|x| x.span.0 <= from)
        else {
            return;
        };
        if run.span.0 > log.places(b).0 {
            return self.enter(log, live, r, (run.span.0 - 1, run.span.0 - 1));
        }
        for i in 0..live.pred_of(log, b).len() {
            let x = live.pred_of(log, b)[i];
            let at = log.places(x).1;
            self.enter(log, live, r, (at, at));
        }
    }

    /// Back to where it begins and to the place before that.
    fn expand_backward(&mut self, log: &Log, live: &mut Live, node: Node, region: Region) {
        let piece = self.pieces[node.piece as usize];
        let b = piece.block;
        let span = (piece.span.0, node.asked.1);
        self.follow_rels(log, live, region, span);
        self.follow_always(log, live, region, span);
        if span.0 > log.places(b).0 {
            self.enter(log, live, node.region, (span.0 - 1, span.0 - 1));
            return;
        }
        for i in 0..live.pred_of(log, b).len() {
            let x = live.pred_of(log, b)[i];
            let at = log.places(x).1;
            self.enter(log, live, node.region, (at, at));
        }
    }

    fn expand_joined(&mut self, log: &Log, live: &mut Live, node: Node, region: Region) {
        let mut at = node.links;
        while at != NONE {
            let (rel, next) = self.links[at as usize];
            let (place, to) = self.rels[rel as usize];
            self.enter(log, live, to, (place, place));
            at = next;
        }
        if region.always == region.rels.1 {
            return;
        }
        let mut at = node.piece;
        while at != NONE {
            let piece = self.pieces[at as usize];
            self.follow_always(log, live, region, piece.span);
            self.always_before(log, live, region, piece);
            at = piece.next;
        }
    }

    /// Relations that hold everywhere, at the place before a piece.
    fn always_before(&mut self, log: &Log, live: &mut Live, region: Region, piece: Piece) {
        if piece.span.0 > log.places(piece.block).0 {
            self.follow_always(log, live, region, (piece.span.0 - 1, piece.span.0 - 1));
            return;
        }
        for i in 0..live.pred_of(log, piece.block).len() {
            let x = live.pred_of(log, piece.block)[i];
            let at = log.places(x).1;
            self.follow_always(log, live, region, (at, at));
        }
    }
}
