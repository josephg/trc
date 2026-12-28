//! The interpreter: it runs the IR of an initialiser, and of the fns that this calls. What an instruction means stands
//! in `op.rs`.
//!
//! | | |
//! |---|---|
//! | `value.rs` | what a register holds: a number or a pointer |
//! | `memory.rs` | what pointers lead to |
//! | `code.rs` | bodies, ready to be run |
//! | `frame.rs` | a running body: its registers, and what each instruction does |
//! | `compute.rs` | operators, also on pointers |
//! | `calls.rs`, `drops.rs` | instructions that run other bodies |
//! | `builtin.rs` | fns that have no body for this: allocations, routines of the runtime |
//! | `panics.rs` | how it fails |
//! | `publish.rs` | what is left at the end becomes objects of the program |
use super::*;
use code::Code;
use frame::Frame;
use memory::Block;
use value::{Pointer, Target, Value};

mod builtin;
mod calls;
mod code;
mod compute;
mod drops;
mod frame;
mod memory;
mod panics;
mod publish;
mod value;

pub use panics::{LIMIT, TINY};

thread_local! { static IS_RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// Does this thread run a constant?
pub fn busy() -> bool {
    IS_RUNNING.get()
}

/// What becomes of the value.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// A new object.
    Fresh,
    /// The same, for a `const`: see `Obj::cst`.
    Constant,
    /// It goes into this object, of a static.
    Static(u32),
}
/// How an initialiser is run.
pub struct Start<'a> {
    /// Where it is written, for errors.
    pub tk: u32,
    /// Where its statements are, see `Fx::marks`.
    pub marks: &'a [(u32, u32)],
    pub into: Destination,
    /// It is a promoted constant: its place panics if an operator in it overflows, and nothing is wrong if that is
    /// never reached.
    pub is_promoted: bool,
}
pub struct Done {
    pub obj: u32,
    /// An operator of a promoted constant overflows.
    pub overflows: bool,
}
/// Runs a constant's initialiser, whose local 0 holds the result.
pub fn run(g: &G, b: &Ir, start: Start) -> Done {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            IS_RUNNING.set(self.0);
        }
    }
    let _back = Back(IS_RUNNING.replace(true));
    let _shown = Shown::set(b.late || crate::glob::shown());
    let is_gone = |l: &Local| {
        if l.flags & BRIEF == 0 {
            return l.flags & NAMED != 0;
        }
        let ty = res(g, b.ltres, l.ty);
        g.layout(ty).size != 0 && (l.flags & NAMED != 0 || g.cells(ty))
    };
    let mut machine = Machine {
        g,
        gone: b.locals.iter().map(is_gone).collect(),
        start,
        at: 0,
        overflows: false,
        memory: vec![],
        allocations: 0,
        steps: 0,
        caller: 0,
        depth: 0,
        codes: Default::default(),
    };
    machine.exec(&Code::new(g, *b), &[], Value::default());
    Done { obj: machine.publish_result(), overflows: machine.overflows }
}

struct Machine<'g> {
    g: &'g G,
    start: Start<'g>,
    /// Of each local of the initialiser: is it gone when that ends?
    gone: Vec<bool>,
    /// The instruction of the initialiser itself that is running, for errors.
    at: u32,
    overflows: bool,
    /// The locals of all frames, those of the innermost last, and what constants allocate.
    memory: Vec<Block>,
    /// How many of these live.
    allocations: u32,
    /// Calls and jumps back so far.
    steps: u32,
    /// Where the innermost fn with `#[track_caller]` was called.
    caller: u32,
    /// How many fns are running, besides the initialiser.
    depth: u32,
    codes: std::collections::HashMap<(CallableBits, Ty), std::rc::Rc<Code<'static>>>,
}
