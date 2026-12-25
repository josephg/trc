// With `-O`, `take` of a struct is inlined up to a call of `replace` that writes to a field, by an address and not into a variable of its own: that was an internal error.
#![allow(dead_code)]
const NONE: u32 = u32::MAX;
mod loans { pub struct Look(pub Vec<u32>, pub u32); }
mod straight { #[derive(Default)] pub struct Ways { a: Vec<u32>, b: Vec<(u32, u32)>, c: Vec<u8>, d: u32 } }
pub enum Do {
}
pub struct St {
}
pub struct Block {
}
#[derive(Default)]
pub struct Graph {
}
#[derive(Default)]
pub struct Flows {
    pub next: Vec<u32>,
    pub states: Vec<u64>,
    pub seen: Vec<bool>,
    pub todo: Vec<bool>,
    pub now: Vec<u64>,
    pub of: Vec<u32>,
}
struct Frame {
}
struct Out {
}
struct Cond {
}
#[derive(Default)]
pub struct Work {
    pub gr: Graph,
    frames: Vec<Frame>,
    bound: Vec<u32>,
    pub done: Vec<Graph>,
    pub flow: Flows,
    pub look: Option<Box<loans::Look>>,
    pub ways: straight::Ways,
    met: u32,
}
impl Work {
    fn clear(&mut self) {
        let gr = self.done.pop().unwrap_or_default();
        *self = Work { gr: gr.anew(), met: NONE, done: std::mem::take(&mut self.done), frames: std::mem::take(&mut self.frames), bound: std::mem::take(&mut self.bound), flow: std::mem::take(&mut self.flow), look: self.look.take(), ways: std::mem::take(&mut self.ways), ..Default::default() };
        self.frames.clear();
    }
}
impl Graph {
    fn anew(mut self) -> Self {
        self
    }
}
fn main() { let mut w = Work::default(); w.clear(); println!("{}", w.met); }
