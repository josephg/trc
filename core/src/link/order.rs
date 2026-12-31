//! Which code and data get into the program, and in which order.
use super::*;
use crate::unwind::part;
use std::sync::atomic::Ordering::Relaxed;

/// What is in the program, in the order in which it gets there.
pub struct Order {
    /// Objects that stand for code, and that code: those of the program, and those of the image that something refers
    /// to.
    pub code_objects: Vec<(u32, CodeRef)>,
    /// Those with the fns of the program, and after them the instances that are reachable, one batch each.
    pub batches: Vec<Batch>,
    /// The instances that are reachable.
    pub batch_of: BatchOf,
    /// The reachable ones of the objects that were made for bodies or are of an image.
    pub literals: Vec<usize>,
    pub(super) ext: Ext,
    /// On wasm: fns of an image that code names as themselves, see `Walk::add_of_image`.
    pub fns_of_image: Vec<FnId>,
    /// There too: what the linker calls, or what code calls by its number.
    pub helpers: Vec<FnId>,
    /// `routines::REPORT`, if anything panics.
    pub report: Option<CodeRef>,
    /// Has the program tables for the unwinder? Only if there is anything to do when something panics.
    pub unwinds: bool,
    /// Only the tables with which the stack can be walked.
    pub walks: bool,
    /// Does it call `intrinsics_::attempt`?
    pub tries: bool,
    /// Do panics go to the core, for the hook and what is caught? Else the program ends without a word.
    pub core_panics: bool,
    /// The object files of static libraries, if `order` had to look into them.
    pub c_files: Vec<crate::objs::File>,
}

impl Order {
    /// The instances of `G::unwind_fns` that such a program needs.
    pub(super) fn unwind_parts<'a>(&self, g: &'a G) -> impl Iterator<Item = CodeRef> + 'a {
        let for_panics: &[usize] = if self.core_panics {
            &[part::START, part::MESSAGE]
        } else {
            &[]
        };
        let for_unwinding: &[usize] = if self.unwinds {
            &[part::MAIN, part::PERSONALITY]
        } else {
            &[]
        };
        for_panics
            .iter()
            .chain(for_unwinding)
            .map(|&i| g.unwind_fns[i].load(Relaxed))
            .filter(|x| *x != NONE)
            .map(CodeRef::of_instance)
    }
}

/// Generic instances and string literals were numbered in whatever order the workers met them.
/// Walks references breadth-first from the ordinary functions: that order is reproducible.
///  `missing`: instances that have no code yet and are to be compiled here: those of an image that do not fit this
/// program, see `pre::ALL`, and fns that `uncalled::find` was wrong about. If there are any the result is of no use,
/// and `compile.rs` calls this again when they are made.
pub fn order<C: Gen>(
    g: &G,
    cgs: &[C],
    batches: &[Batch],
    fnpos: &VArr<FnPlace, FnId>,
    instances: &VArr<Batch>,
    missing: &mut Vec<u32>,
    roots: &[CodeRef],
) -> Order {
    let mut w = Walk::new(g, cgs.len(), batches, fnpos, instances, missing);

    // What is in the program anyway.
    for r in roots {
        w.add(*r);
    }
    w.add_lates();
    w.add_code_of_constants();
    w.add_sections();
    w.add_pointers_to_image();
    w.add_statics_of_assembly();
    if w.wasm {
        w.add_helpers(crate::wasmlink::roots(g, None));
    }

    // What the code of each batch refers to. `add` puts instances behind the last one, so this ends when none is new.
    let mut next = 0;
    loop {
        while let Some(b) = w.o.batches.get(next).copied() {
            next += 1;
            w.follow_batch(cgs, &b);
        }
        w.add_exports_asked_for();
        if next == w.o.batches.len() {
            break;
        }
    }

    // Panics that end the program say how they came about too.
    w.o.walks = w.o.core_panics && g.unwinds && !g.unwind && g.loud;
    w.o.c_files = w.asked.map_or(vec![], |asked| asked.files);
    w.o
}

/// The state of `order`.
struct Walk<'g> {
    g: &'g G,
    fnpos: &'g VArr<FnPlace, FnId>,
    instances: &'g VArr<Batch>,
    /// How many buffers with code this walk knows.
    buffers: usize,
    missing: &'g mut Vec<u32>,
    /// Objects below it are of an image, those from `first_made` on were made for bodies. What is in between is in the
    /// program anyway.
    first_own: usize,
    first_made: usize,
    /// So many of `Order::literals` are done, see `follow_objects`.
    followed: usize,
    wasm: bool,
    /// There, as bits: which routines are there with what they call.
    helped: u32,
    /// `Order::core_panics` and `Order::unwinds` when `Order::unwind_parts` were added last.
    parts_for: (bool, bool),
    /// Exports of other crates that no static library has asked for yet.
    exports: Vec<LinkedBits>,
    /// What the static libraries ask for: only read if there are such exports.
    asked: Option<crate::objs::Asked>,
    code_of: crate::HashMap<u32, CodeRef, Bh>,
    /// By object. Other programs of a project go on making some, see `is_seen`.
    seen: Vec<bool>,
    /// `batch_of` has a place for each instance that there was when the walk began. An object that was there may lead
    /// to one that another program has made since: that is for the next walk, as all in `missing`.
    o: Order,
}

impl<'g> Walk<'g> {
    fn new(
        g: &'g G,
        buffers: usize,
        batches: &[Batch],
        fnpos: &'g VArr<FnPlace, FnId>,
        instances: &'g VArr<Batch>,
        missing: &'g mut Vec<u32>,
    ) -> Self {
        let code_objects = g.fnobjs.lock().unwrap().0.clone();
        Walk {
            g,
            fnpos,
            instances,
            buffers,
            missing,
            first_own: g.base.objs as usize,
            first_made: g.nstr1.peek() as usize,
            followed: 0,
            wasm: g.target.arch == crate::target::Arch::Wasm32,
            helped: 0,
            parts_for: (false, false),
            exports: if g.has_static.peek() { g.far_exports() } else { vec![] },
            asked: None,
            // In a project others come while this goes on, see `G::code_of_object`.
            code_of: if g.win.no == 0 {
                code_objects.iter().copied().collect()
            } else {
                Default::default()
            },
            seen: vec![false; g.objs.len()],
            o: Order {
                // The list of a project has those of all programs: here come the ones that this one reaches.
                code_objects: if g.win.no == 0 { code_objects } else { vec![] },
                batches: batches.to_vec(),
                batch_of: BatchOf::new(g.insts.len()),
                literals: vec![],
                ext: Ext::new(g),
                fns_of_image: vec![],
                helpers: vec![],
                report: None,
                unwinds: false,
                walks: false,
                tries: false,
                core_panics: false,
                c_files: vec![],
            },
        }
    }

    /// Fns that `made_late` has had made, but for those that wait until a static library asks for them.
    fn add_lates(&mut self) {
        let mut lates = self.g.lates.lock().unwrap().clone();
        lates.sort_unstable();
        for f in lates {
            if let Where::Instance(i) = self.fnpos[f].get() {
                if !self.exports.contains(&f.into()) {
                    self.add(CodeRef::of_instance(i));
                }
            }
        }
    }

    /// Code that the values of constants point to.
    fn add_code_of_constants(&mut self) {
        // In a project there is none yet. Those that this adds itself are not looked at.
        for i in 0..self.o.code_objects.len() {
            let (object, code) = self.o.code_objects[i];
            if (object as usize) < self.first_made {
                self.add(code);
            }
        }
    }

    fn add_sections(&mut self) {
        for s in sections(self.g) {
            for c in s.members {
                self.reach(self.g.consts[c].obj.peek() as usize);
            }
            self.follow_objects();
        }
    }

    /// What objects of the source point to in an image.
    fn add_pointers_to_image(&mut self) {
        // Without an image `first_own` is 1: object 0 is none.
        if self.first_own <= 1 {
            return;
        }
        let g = self.g;
        for o in self.first_own..self.first_made {
            for r in &g.ob(o).relocs {
                if (r.1 as usize) < self.first_own {
                    self.reach(r.1 as usize);
                }
            }
        }
        self.follow_objects();
    }

    /// What assembly defines: only the slots point to it, see `connect_statics`. In a project the table is for all
    /// crates, also those that this program does not stand on, and has what has been read by now; there the walk comes
    /// to the slots.
    fn add_statics_of_assembly(&mut self) {
        let g = self.g;
        if g.win.no == 0 {
            for object in g.asm_statics.lock().unwrap().values() {
                self.reach(*object as usize);
            }
        }
    }

    /// Of the exports of other crates those that a static library asks for, by the imports that are known by now.
    fn add_exports_asked_for(&mut self) {
        if self.exports.is_empty() {
            return;
        }
        let g = self.g;
        let asked = self
            .asked
            .get_or_insert_with(|| crate::objs::Asked::new(g, &native_libs(g, &|_| Some(String::new())).archives));
        for f in externs(g, &self.o, false) {
            asked.add(g, g.link_name(&g.fns[f]));
        }
        for (_, c) in g.cells_here().lock().unwrap().iter() {
            asked.add(g, g.link_name_of(&g.consts[*c]));
        }
        let exports = std::mem::take(&mut self.exports);
        let (now, later) = exports.into_iter().partition(|f| asked.names.contains(g.exported_name(*f)));
        self.exports = later;
        for f in now {
            match f.get() {
                Linked::Static(c) => {
                    self.reach(g.consts[c].obj.peek() as usize);
                    self.follow_objects();
                }
                Linked::Fn(f) => match self.fnpos[f].get() {
                    Where::Instance(i) => self.add(CodeRef::of_instance(i)),
                    // Of another crate of the project, and nothing else in this program names it.
                    _ if g.win.no != 0 => self.add(CodeRef::of_fn(f)),
                    _ => {}
                },
            }
        }
    }

    /// Adds what the code of this batch refers to.
    fn follow_batch<C: Gen>(&mut self, cgs: &[C], b: &Batch) {
        let g = self.g;
        if g.unwind {
            let u = cgs[b.worker as usize].unw();
            self.o.unwinds |= u.any(b);
            for code in u.refs(b) {
                self.add(code);
            }
        }
        for r in b.relocs(cgs) {
            match r.refers_to() {
                RelocTarget::Code(code) | RelocTarget::Address(code) => self.add(code),
                RelocTarget::Object(o) => {
                    if !self.is_seen(o) {
                        self.reach(o);
                        self.follow_objects();
                    }
                }
                RelocTarget::Routine(k) => self.add_routine(k),
            }
        }
        self.o.core_panics |= self.o.unwinds;
        if self.parts_for != (self.o.core_panics, self.o.unwinds) {
            self.parts_for = (self.o.core_panics, self.o.unwinds);
            for code in self.o.unwind_parts(g) {
                self.add(code);
            }
        }
    }

    /// Code calls routine `k` of the linker.
    fn add_routine(&mut self, k: u32) {
        let g = self.g;
        if self.wasm {
            if k < 32 && self.helped >> k & 1 == 0 {
                self.helped |= 1 << k;
                self.add_helpers(crate::wasmlink::roots(g, Some(k as usize)));
            }
        } else if k == ROUTINE_TRY && g.unwinds {
            self.o.tries = true;
            self.o.unwinds |= g.unwind;
        } else if self.o.report.is_none() {
            let report = g.report.load(Relaxed);
            if report != NONE {
                let report = CodeRef::of_instance(report);
                self.o.report = Some(report);
                self.add(report);
                self.o.core_panics = true;
            }
        }
    }

    fn add_helpers(&mut self, fns: Vec<FnId>) {
        for f in fns {
            self.add(CodeRef::of_fn(f));
            self.o.helpers.push(f);
        }
    }

    /// Something refers to this code. Most are known by now, or are ordinary fns of the program.
    #[inline]
    fn add(&mut self, code: CodeRef) {
        if let Some(i) = code.as_instance() {
            if !self.o.batch_of.has_room_for(i) || self.o.batch_of.get(i).is_none() {
                self.add_instance(i);
            }
            return;
        }
        let f = FnId::at(code.bits());
        if self.g.win.no != 0 {
            return self.add_named(f);
        }
        if f >= self.g.base.fns {
            if f.row() < self.fnpos.len() && self.fnpos[f] == FnPlace::UNMADE {
                self.made_late(f);
            }
            self.o.ext.note(self.g, f);
        } else {
            self.add_fn_of_image(f);
        }
    }

    /// In a project: something names fn `f`, which is only declared, or one that the linker calls.
    fn add_named(&mut self, mut f: FnId) {
        let g = self.g;
        if !g.fns[f].has_body() {
            if let Some(own) = g.meant(f) {
                if g.target.arch == crate::target::Arch::Wasm32 && g.fns[f].cabi {
                    crate::wasm::same_types(g, f, own);
                }
                f = own;
            }
        }
        if !g.fns[f].has_body() {
            return self.o.ext.note(g, f);
        }
        let i = g.instance(f.into(), t::UNIT, 0);
        // As in `add_of_image`.
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.o.fns_of_image.push(f);
        }
        self.fnpos.set(f, FnPlace::instance(i));
        self.add_instance(i);
    }

    #[inline(never)]
    fn add_instance(&mut self, id: u32) {
        let g = self.g;
        // One of an image may not fit this program, for example as it was made without checks that this one wants. Then
        // there is another one in its place.
        let i = if id < g.base.insts && g.unfit(id) {
            match g.again_of(id) {
                Some(i) => i,
                None => return self.missing.push(id),
            }
        } else {
            id
        };
        // Made during this walk, by `add_of_image`: the next one has room for it.
        if !self.o.batch_of.has_room_for(i) {
            return self.missing.push(i);
        }
        let batch = match self.o.batch_of.get(i) {
            Some(batch) => batch,
            None => {
                let code = if g.win.no != 0 {
                    // Code in a buffer that came after `cgs` is for the next walk.
                    crate::instances::finished(g, i).filter(|b| (b.worker as usize) < self.buffers)
                } else {
                    // Not only those that `len` counts: some are made behind it while this goes on.
                    Some(*self.instances.row(i as usize))
                };
                let Some(code) = code else {
                    return self.missing.push(i);
                };
                self.o.batches.push(code);
                BatchId::at(self.o.batches.len() as u32 - 1)
            }
        };
        self.o.batch_of.put(i, batch);
        self.o.batch_of.put(id, batch);
    }

    #[inline(never)]
    fn add_fn_of_image(&mut self, f: FnId) {
        let g = self.g;
        // What the image declares may be in this program, or in another image.
        let f = g.meant(f).filter(|_| !g.fns[f].has_body()).unwrap_or(f);
        if f < g.base.fns && g.fns[f].has_body() {
            self.add_of_image(f)
        } else {
            self.o.ext.note(g, f);
        }
    }

    /// Fn `f` of the program, which `uncalled::find` took for one that nobody calls.
    #[cold]
    fn made_late(&mut self, f: FnId) {
        let i = self.g.instance(f.into(), t::UNIT, 0);
        self.fnpos.set(f, FnPlace::instance(i));
        self.g.lates.lock().unwrap().push(f);
        self.missing.push(i);
    }

    /// Fn `f` of an image, which code there names as itself: when that was made it was only declared.
    #[cold]
    fn add_of_image(&mut self, f: FnId) {
        let g = self.g;
        let i = g.plain_fn(f.into()).as_instance().expect("a fn of an image has an instance");
        if !self.o.batch_of.has_room_for(i) {
            self.missing.push(i);
            return;
        }
        // `wasmlink` numbers fns in advance.
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.o.fns_of_image.push(f);
        }
        self.fnpos.set(f, FnPlace::instance(i));
        self.add(CodeRef::of_instance(i));
    }

    #[inline]
    fn is_seen(&self, o: usize) -> bool {
        self.seen.get(o).is_some_and(|seen| *seen)
    }
    /// Lists object `o` and all that it points to, but not what is in the program anyway.
    fn reach(&mut self, o: usize) {
        if (self.first_own..self.first_made).contains(&o) || self.is_seen(o) {
            return;
        }
        if o >= self.seen.len() {
            self.seen.resize(self.g.objs.len().max(o + 1), false);
        }
        self.seen[o] = true;
        self.o.literals.push(o);
        let g = self.g;
        for r in &g.ob(o).relocs {
            self.reach(r.1 as usize);
        }
    }

    /// Goes on with the objects that are new in `literals`: adds the code that they stand for, and makes those of an
    /// image fit this program.
    fn follow_objects(&mut self) {
        let g = self.g;
        while self.followed < self.o.literals.len() {
            let o = self.o.literals[self.followed];
            self.followed += 1;
            if o >= self.first_own {
                if let Some(code) = g.code_of_object(o as u32) {
                    self.o.code_objects.push((o as u32, code));
                    self.add(code);
                } else if let Some(&code) = self.code_of.get(&(o as u32)) {
                    self.add(code);
                }
                continue;
            }

            let code = g.old_code(o);
            if code != CodeRef::NONE {
                self.o.code_objects.push((o as u32, code));
                self.add(code);
            }
            if g.ob(o).relocs.iter().any(|r| self.own_static(r.1 as usize).is_some()) {
                let to_own = |r: &(u32, u32, u32)| (r.0, self.own_static(r.1 as usize).unwrap_or(r.1), r.2);
                let relocs = g.ob(o).relocs.iter().map(to_own).collect();
                replace(g, o, g.ob(o).bytes.clone(), relocs);
            }
            // The image was made when the static was only declared: its code reads the address from this object, which
            // so becomes a pointer.
            if let Some(to) = self.own_static(o) {
                replace(g, o, vec![0; g.pw as usize], vec![(0, to, 0)]);
                continue;
            }
            // Else it may be a static of a C library.
            let declared =
                |c: &ConstId| g.consts[*c].import.is_some() && g.consts[*c].val.peek() != crate::linknames::AT_BOUND;
            if let Some(c) = g.ob(o).own.filter(|c| declared(c) && g.ob(o).relocs.is_empty()) {
                g.cells_here().lock().unwrap().push((o as u32, c));
            }
        }
    }

    /// The static of this program that object `o` of the image stands for.
    fn own_static(&self, o: usize) -> Option<u32> {
        let g = self.g;
        let c = g.ob(o).own?;
        let to = g.consts[g.meant_static(c)?].obj.peek();
        if (to as usize) < self.first_own {
            crate::fail::unsupported(g.consts[c].tok, "unsupported: a static that the library declares and has");
        }
        Some(to)
    }
}

/// Gives object `o` of an image other contents.
fn replace(g: &G, o: usize, bytes: Vec<u8>, relocs: Vec<(u32, u32, u32)>) {
    let old = g.ob(o);
    let new = Obj {
        bytes,
        relocs,
        unset: old.unset.clone(),
        align: old.align,
        cst: old.cst,
        var: old.var,
        own: old.own,
        val: old.val,
    };
    g.change_object(o, new);
}
