//! Modules, in braces and in files, and where a chunk ends.
use super::{items::Head, *};
use crate::lex::*;

/// How much a walk of a chunk had listed: nothing in that of a hole.
#[derive(Clone, Copy, Default)]
pub(super) struct ChunkLengths {
    pub ended: usize,
    mods: usize,
    marks: usize,
}

impl Collect<'_> {
    /// `mod name {`: goes into it, see `items`. Or `mod name;`.
    pub(super) fn module(&mut self, h: &Head) {
        let g = self.g;
        let name = self.ident();
        if matches!(g.name(name), "rustfmt" | "clippy" | "diagnostic" | "miri" | "rust_analyzer")
            || g.feat(Feature::RegisterTool)
        {
            crate::attrform::hidden_tool(g, h.at);
        }
        if self.t().kind() != k::LC {
            return self.module_in_file(h, name);
        }
        let open = self.p;
        let (start, inside) = inner(g, open + 1);
        if inside.cut_out() {
            if self.t().payload() == 0 {
                fail(self.p, "unclosed bracket");
            }
            return self.skip_group();
        }
        self.p = start;
        let path = h.attributes.path().or(inside.path());
        let bare = h.attributes.has(Attribute::NoPrelude) || inside.has(Attribute::NoPrelude);
        let (id, ty) = self.new_module(Module { name, parent: self.m.in_row(), bare, tok: h.at, ..Default::default() });
        self.define(name, ty, Def::NONE, h.vis, h.at);
        self.m = id;
        if let Some(path) = path {
            match (&mut self.what, id.get()) {
                (Walks::Chunk(walk), Near::Own(module)) => walk.paths.push(PathOf { module, path }),
                _ => g.note_path(id.settled(), path),
            }
        }
        self.enter_module(h.attributes.uses_macros() || inside.uses_macros());
    }
    /// A new module of this chunk, or for an expansion one of the crate.
    pub fn new_module(&mut self, module: Module) -> (ModuleRef, Def) {
        let number = match &mut self.what {
            Walks::Chunk(walk) => {
                walk.mods.push(module);
                walk.mods.len() as u32 - 1
            }
            Walks::Hole(_) => self.g.modules.extend(&[module]).bits(),
        };
        (ModuleRef::own(number), ModId::at(number).def())
    }
    /// The textual scope of macros at the start of a module or block.
    pub fn enter_module(&mut self, macro_use: bool) {
        match &mut self.what {
            Walks::Chunk(walk) => walk.marks.push(Mark::Open { macro_use }),
            Walks::Hole(walk) => walk.now.scope.enter(macro_use),
        }
    }
    /// And at its end, in front of `p`.
    pub fn leave_module(&mut self, p: u32) {
        match &mut self.what {
            Walks::Chunk(walk) => walk.marks.push(Mark::Close(p)),
            Walks::Hole(walk) => walk.now.scope.leave(p),
        }
    }
    /// At the `}` of a module.
    pub(super) fn end_module(&mut self) {
        self.p += 1;
        self.m = self.outer(self.m);
        self.leave_module(self.p);
    }
    /// The module around `m`.
    pub fn outer(&self, m: ModuleRef) -> ModuleRef {
        match (m.get(), &self.what) {
            (Near::Out(levels), _) => ModuleRef::out(levels + 1),
            (Near::Own(number), Walks::Chunk(walk)) => ModuleRef::of_row(walk.mods[number as usize].parent),
            (Near::Own(_), Walks::Hole(_)) => ModuleRef::of(self.g.modules[m.settled()].parent),
            (Near::Final(module), _) => ModuleRef::of(self.g.modules[module].parent),
        }
    }
    /// The module around the cursor that is not a block.
    pub(super) fn module_around(&self) -> ModuleRef {
        let Walks::Chunk(walk) = &self.what else {
            return ModuleRef::of(self.g.real(self.m.settled()));
        };
        let (m, _) = walk.out_of_blocks(self.m);
        match m.get() {
            Near::Out(levels) if (1..=walk.blocks).contains(&levels) => ModuleRef::out(walk.blocks + 1),
            _ => m,
        }
    }

    /// `mod name;`, with the cursor behind the name.
    #[cold]
    fn module_in_file(&mut self, h: &Head, name: u32) {
        self.want(k::SEMI, "`;` or `{`");
        let kid = Kid { tok: h.at, name, path: h.attributes.path() };
        let bare = h.attributes.has(Attribute::NoPrelude);
        let new = Module { name, parent: self.m.in_row(), bare, tok: h.at, ..Default::default() };
        let macro_use = h.attributes.uses_macros();
        if !self.in_chunk() {
            return self.late_file(kid, new, h.vis, macro_use);
        }
        let (id, ty) = self.new_module(new);
        self.define(name, ty, Def::NONE, h.vis, h.at);
        // `module_around` is wanted for what follows in the bodies around it.
        let m = self.m;
        let walk = self.chunk();
        let (outside, mut blocks) = walk.out_of_blocks(m);
        if let Near::Out(levels @ 1..) = outside.get() {
            if levels <= walk.blocks {
                blocks += walk.blocks + 1 - levels;
            }
        }
        walk.blocks = blocks;
        walk.marks.push(Mark::Open { macro_use });
        self.m = id;
        self.end_chunk(Some(kid));
        // As if there were a `}`.
        self.m = self.outer(self.m);
        self.leave_module(self.p);
    }
    /// The same if a macro made it: the file is read now.
    #[cold]
    fn late_file(&mut self, kid: Kid, new: Module, vis: VisRef, macro_use: bool) {
        let g = self.g;
        let (up, after) = (self.m, self.p);
        let (id, start, end) = self.load(kid, new);
        let (first, inside) = inner(g, start);
        if inside.cut_out() {
            return;
        }
        if inside.has(Attribute::NoPrelude) {
            g.modules.at(id).bare = true;
        }
        self.define(kid.name, id.def(), Def::NONE, vis, kid.tok);
        self.enter_module(macro_use || inside.uses_macros());
        self.log_scope(start);
        // A file is no expansion.
        let depth = std::mem::take(&mut self.hole().x.depth);
        (self.m, self.p) = (ModuleRef::of(id), first);
        self.within(end, |c| c.items(end));
        self.hole().x.depth = depth;
        (self.m, self.p) = (up, after);
        self.leave_module(after);
        self.log_scope(after);
    }
    /// Enters module `new`, and reads its file: the number of the module, and where the tokens of the file are.
    fn load(&mut self, kid: Kid, new: Module) -> (ModId, u32, u32) {
        let g = self.g;
        // The expansion is made again if a call in it must wait. Its file is not: answers of macros belong to places in
        // it.
        let place = g
            .mac
            .procs
            .peek()
            .then(|| self.hole().x.place(kid.tok))
            .filter(|place| *place != 0);
        let old = place.and_then(|place| g.files.placed.lock().unwrap().get(&place).copied());
        if let Some((id, start, end)) = old {
            g.files.reused.lock().unwrap().push((start, end));
            return (id, start, end);
        }
        let id = g.modules.extend(&[new]);
        let (start, end) = g.load_late(id, self.m.settled(), kid);
        late_macros(g, start, end);
        if let Some(place) = place {
            g.files.placed.lock().unwrap().insert(place, (id, start, end));
        }
        (id, start, end)
    }
    /// From token `p` on the macros of now are in scope.
    pub fn log_scope(&mut self, p: u32) {
        self.hole().now.scope.log(p);
    }

    /// Ends the chunk here, with the `mod x;` `kid`, and starts another one within the same module.
    pub(super) fn end_chunk(&mut self, kid: Option<Kid>) {
        self.done.push(std::mem::take(&mut self.found));
        let (end, pieces) = (self.m, std::mem::take(&mut self.done));
        let walk = self.chunk();
        let chunk = Chunk {
            mods: std::mem::take(&mut walk.mods),
            end,
            marks: std::mem::take(&mut walk.marks),
            pieces,
            kid,
            paths: std::mem::take(&mut walk.paths),
            walk_from: walk.start,
            nth: walk.ended.len(),
            calls: std::mem::take(&mut walk.calls),
            ..Default::default()
        };
        walk.ended.push(chunk);
        self.m = ModuleRef::START;
    }
    pub(super) fn chunk_lengths(&self) -> ChunkLengths {
        match &self.what {
            Walks::Chunk(walk) => {
                ChunkLengths { ended: walk.ended.len(), mods: walk.mods.len(), marks: walk.marks.len() }
            }
            Walks::Hole(_) => ChunkLengths::default(),
        }
    }
    /// Takes back what the chunk being read has got since then.
    pub(super) fn cut_chunk_to(&mut self, lengths: ChunkLengths) {
        if let Walks::Chunk(walk) = &mut self.what {
            walk.mods.truncate(lengths.mods);
            walk.marks.truncate(lengths.marks);
        }
    }
}

impl ChunkWalk {
    /// The first module around `m`, or that itself, that is no block of this chunk, and how many blocks are between.
    fn out_of_blocks(&self, mut m: ModuleRef) -> (ModuleRef, u32) {
        let mut blocks = 0;
        while let Near::Own(number) = m.get() {
            let module = &self.mods[number as usize];
            if !module.block {
                break;
            }
            m = ModuleRef::of_row(module.parent);
            blocks += 1;
        }
        (m, blocks)
    }
}
