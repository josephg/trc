//! The points of a function and how they follow each other, as the solver wants them: blocks in the order of the text.
use super::regions::Point;
use crate::steps::Spot;
use derust_body::code::LabelId;
use solve::log::{Log, Start};

#[derive(Default)]
pub struct Graph {
    /// By point: where it stands in the text.
    pub spots: Vec<Spot>,
    /// Where each block begins, and where it goes.
    blocks: Vec<(u32, Vec<To>)>,
    /// By label: its block.
    labels: Vec<Option<u32>>,
    /// The block that goes on at the next point, unless the way has ended.
    before: Option<u32>,
    /// The next point begins a block.
    is_new: bool,
}
#[derive(Clone, Copy)]
enum To {
    Block(u32),
    Label(LabelId),
}

impl Graph {
    pub fn new(labels: usize) -> Graph {
        let mut graph = Graph { labels: vec![None; labels], ..Graph::default() };
        graph.begin(Spot::Token(0));
        graph
    }
    /// A block has a first point at which nothing is done: a loan that a loop comes back to is dead there, if nobody
    /// asks for it. In rustc's MIR the temporary for the loan begins to live there.
    pub fn point(&mut self, spot: Spot) -> Point {
        if self.is_new {
            self.begin(spot);
        }
        self.add(spot)
    }
    /// The first point of a block.
    fn begin(&mut self, spot: Spot) -> Point {
        let at = self.add(spot);
        let block = self.blocks.len() as u32;
        self.goes(To::Block(block));
        self.blocks.push((at.0, vec![]));
        self.before = Some(block);
        self.is_new = false;
        at
    }
    fn add(&mut self, spot: Spot) -> Point {
        self.spots.push(spot);
        Point(self.spots.len() as u32 - 1)
    }
    fn goes(&mut self, to: To) {
        if let Some(before) = self.before {
            self.blocks[before as usize].1.push(to)
        }
    }
    /// The label is at the next point, which this makes.
    pub fn label(&mut self, label: LabelId, spot: Spot) -> Point {
        let at = self.begin(spot);
        self.labels[label.index()] = self.before;
        at
    }
    /// Goes to the label, or on.
    pub fn jump(&mut self, label: LabelId) {
        self.goes(To::Label(label));
        self.is_new = true
    }
    /// The same, but on the way to the label there are points, which `points` makes.
    pub fn open_way(&mut self) -> Way {
        self.is_new = true;
        Way(self.before)
    }
    pub fn close_way(&mut self, Way(before): Way, label: LabelId) {
        self.goes(To::Label(label));
        self.before = before;
        self.is_new = true
    }
    /// The way ends where it is.
    pub fn end_way(&mut self, Way(before): Way) {
        self.before = before;
        self.is_new = true
    }
    /// Whether the label came already, so that a jump there goes back.
    pub fn is_known(&self, label: LabelId) -> bool {
        self.labels[label.index()].is_some()
    }
    pub fn stop(&mut self) {
        self.before = None;
        self.is_new = true
    }

    pub fn write(self, log: &mut Log) -> Vec<Spot> {
        for (n, (at, to)) in self.blocks.iter().enumerate() {
            log.blocks.push(Start { at: *at, succ: log.succ.len() as u32 });
            let last = self.blocks.get(n + 1).map_or(self.spots.len() as u32, |next| next.0) - 1;
            for to in to {
                let to = match to {
                    To::Block(block) => Some(*block),
                    // None: nothing gets there.
                    To::Label(label) => self.labels[label.index()],
                };
                let Some(to) = to else { continue };
                log.succ.push(to);
                let first = self.blocks[to as usize].0;
                if first <= last {
                    log.loops.push((first, last))
                }
            }
        }
        log.blocks
            .push(Start { at: self.spots.len() as u32, succ: log.succ.len() as u32 });
        log.nest();
        self.spots
    }
}
/// The block from which a way of its own has parted.
pub struct Way(Option<u32>);
