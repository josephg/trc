//! The walk over the tokens of items, which lists what they define. Bodies are skipped, but for the items in them. What
//! it finds counts from the start of a chunk or of an expansion; `enter` gives it numbers.
//!
//! There are two kinds of walks. That of a chunk, on the thread that has lexed it, writes nothing outside of its lists,
//! and leaves each call of a macro as a hole. That of a hole expands the call and reads the items in the expansion.
//!
//! | Module | What is there |
//! |---|---|
//! | found.rs, place.rs | what a walk finds: `Chunk`, made of `Piece`s, with a `Hole` where a call of a macro is;
//! modules without a number |
//! | cursor.rs | moving over tokens |
//! | items.rs | one item after the other, and what stands in front of their names |
//! | modules.rs, fns.rs, types.rs, impls.rs, foreign_items.rs, uses.rs | the items |
//! | linked.rs | what attributes say to the linker; `global_asm!` |
//! | holes.rs, attr_macros.rs | what fills a hole: calls between items, and attributes and derives that are macros |
//! | bodies.rs, waiting.rs | items in bodies, and calls there of macros that are not known yet |
//! | makers.rs, in_order.rs | for a whole crate: which macros make items; the scopes of macros, and filling all holes |
use crate::{attributes::*, collect::*, glob::*, mac::*};
use std::sync::atomic::Ordering::*;

mod attr_macros;
mod bodies;
mod cursor;
mod fns;
mod foreign_items;
mod found;
mod holes;
mod impls;
mod in_order;
mod items;
mod linked;
mod makers;
mod modules;
mod place;
mod types;
mod uses;
mod waiting;
pub use attr_macros::Foreign;
pub use bodies::{Body, Made};
pub use found::*;
pub use holes::{ExportedMacro, Filled};
pub use in_order::{expand, link, passed, scopes, shorten};
pub use items::behind_attributes;
pub use makers::{call_group, called, in_bodies, past_call};
use makers::{late_macros, makes_items, marked, may_make_items};
pub use place::*;
pub use waiting::Rest;

/// Walks item tokens, skipping bodies via bracket partners.
pub struct Collect<'g> {
    pub g: &'g G,
    /// The cursor.
    pub p: u32,
    /// The module that it is in.
    pub m: ModuleRef,
    /// What was found since the last hole, and the pieces before that.
    pub found: Piece,
    pub done: Vec<Piece>,
    /// Those of the item being read that may have items in them.
    pub bodies: Vec<Body>,
    /// `#[link(wasm_import_module)]` of the `extern` block being read.
    imports_from: Option<u32>,
    pub what: Walks<'g>,
}

/// What is being walked, and what is only known there.
pub enum Walks<'g> {
    Chunk(ChunkWalk),
    Hole(Box<HoleWalk<'g>>),
}

/// The walk of a file, or of a part of one.
#[derive(Default)]
pub struct ChunkWalk {
    /// Where it began.
    start: u32,
    /// The chunks that have ended.
    pub ended: Vec<Chunk>,
    /// These are as in `Chunk`, for the one being read.
    pub mods: Vec<Module>,
    pub marks: Vec<Mark>,
    paths: Vec<PathOf>,
    pub calls: Vec<u32>,
    /// Up to so many levels out of the start of the chunk there are blocks.
    blocks: u32,
    /// Calls in bodies that make items, sorted: what has them becomes a hole.
    pub makers: Vec<u32>,
}

/// The walk of what holes become, one after the other.
pub struct HoleWalk<'g> {
    pub x: X<'g>,
    /// Of the hole being filled.
    pub now: Filling,
}

/// What is known of a hole while it is being filled.
#[derive(Default)]
pub struct Filling {
    /// The macros that the cursor sees.
    pub scope: Scope,
    /// `Hole::order`
    pub order: u32,
    /// Something in it must be read once more, when more macros are known.
    pub is_unsure: bool,
    /// Of the expansion being read.
    pub rest: Option<Rest>,
    /// The call that waited before, and its entry in the scope.
    pub again: Option<(u32, TextScope)>,
    pub exports: Vec<ExportedMacro>,
    pub uses: Vec<MacroUses>,
    pub made: Vec<Made>,
}

/// Lists the items in the tokens `p..end`.
pub fn walk(g: &G, p: u32, end: u32, begins: Begins) -> Vec<Chunk> {
    walk_again(g, p, WalkArgs { end, begins }, vec![])
}
/// The same once the calls in bodies that make items are known: `makers`, sorted.
pub fn walk_again(g: &G, p: u32, args: WalkArgs, makers: Vec<u32>) -> Vec<Chunk> {
    let walk = ChunkWalk { start: p, makers, ..Default::default() };
    let mut c = Collect::new(g, p, ModuleRef::START, Walks::Chunk(walk));
    let mut is_bare = false;
    c.found = Piece::with_room((args.end - p) as usize / 128);
    if args.begins != Begins::Middle {
        if args.begins == Begins::Crate {
            g.mac.top.store(p, Relaxed);
        }
        let (start, attributes) = g.with_attributes(p, || inner(g, p));
        c.p = start;
        if attributes.cut_out() {
            let end = ModuleRef::START;
            return vec![Chunk { end, is_off: true, pieces: vec![Piece::default()], ..Default::default() }];
        }
        is_bare = attributes.has(Attribute::NoPrelude);
        if args.begins == Begins::File {
            c.chunk().marks.push(Mark::Start { at: p, macro_use: attributes.uses_macros() });
        }
    }
    c.items(args.end);
    c.end_chunk(None);
    let mut chunks = std::mem::take(&mut c.chunk().ended);
    (chunks[0].args, chunks[0].is_bare) = (Some(args), is_bare);
    chunks
}

impl<'g> Collect<'g> {
    fn new(g: &'g G, p: u32, m: ModuleRef, what: Walks<'g>) -> Self {
        Collect {
            g,
            p,
            m,
            found: Piece::default(),
            done: vec![],
            bodies: vec![],
            imports_from: None,
            what,
        }
    }
    /// One that fills holes, with `x`.
    pub fn of_holes(g: &'g G, x: X<'g>) -> Self {
        let walk = HoleWalk { x, now: Filling::default() };
        Collect::new(g, 0, ModuleRef::default(), Walks::Hole(Box::new(walk)))
    }
    /// Is this the walk of a chunk? Then no macro can be called yet.
    #[inline]
    pub fn in_chunk(&self) -> bool {
        matches!(self.what, Walks::Chunk(_))
    }
    /// What only the walk of a chunk has.
    #[track_caller]
    fn chunk(&mut self) -> &mut ChunkWalk {
        match &mut self.what {
            Walks::Chunk(walk) => walk,
            Walks::Hole(_) => unreachable!("an expansion is no chunk"),
        }
    }
    /// What only the walk of a hole has.
    #[track_caller]
    pub fn hole(&mut self) -> &mut HoleWalk<'g> {
        match &mut self.what {
            Walks::Hole(walk) => walk,
            Walks::Chunk(_) => unreachable!("macros are called in the walk of a chunk"),
        }
    }
    /// The expander, which looks names up as they are seen from the cursor.
    #[track_caller]
    pub fn expander(&mut self) -> &mut X<'g> {
        let module = self.m.settled();
        let HoleWalk { x, now } = self.hole();
        x.look_from(module, now.scope.head, now.order);
        x
    }
    /// Goes to module `m` and the textual scope `scope`, to ask only.
    pub fn go_to(&mut self, m: ModId, scope: TextScope) {
        self.m = ModuleRef::of(m);
        let now = &mut self.hole().now;
        (now.scope, now.order) = (Scope::at(scope), NONE);
    }
    /// Notes that the item being read defines `sym`, which is written at `tok`.
    #[inline]
    fn define(&mut self, sym: u32, ty: Def, val: Def, vis: VisRef, tok: u32) {
        self.found.names.push(Name { module: self.m, sym, ty, val, vis, tok });
    }
}
