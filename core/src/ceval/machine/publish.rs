//! What is left when an initialiser has run: its value, and all that this points to, become objects of the program.
use super::{memory::Allocated, value::Leads, *};

impl Machine<'_> {
    /// The object with the value of the initialiser, which is its first local.
    pub fn publish_result(&mut self) -> u32 {
        self.publish(0, self.start.into)
    }
    fn publish(&mut self, i: usize, into: Destination) -> u32 {
        let g = self.g;
        // The locals of fns that were called are not even in the list any more.
        let Some(allocated) = self.memory.get(i).map(|m| m.allocated) else {
            self.dangles()
        };
        match allocated {
            Allocated::Yes => {
                self.bad("encountered `const_allocate` pointer in the final value that was not made global")
            }
            Allocated::Gone => self.dangles(),
            // The names of the initialiser itself are gone too, unless the value was built in place.
            Allocated::No if i != 0 && self.gone[i] => self.dangles(),
            Allocated::No | Allocated::Global => {}
        }
        if let Some(o) = self.memory[i].published {
            return o;
        }
        if self.memory[i].has_pieces() {
            fail(self.start.tk, "encountered partial pointer in final value");
        }
        let pointers = self.memory[i].take_pointers();
        let mut relocs: Vec<(u32, u32, u32)> = pointers
            .into_iter()
            .map(|(at, p)| {
                let to = match p.to.get() {
                    Leads::Object(o) => o,
                    Leads::Own(i) => self.publish(i, Destination::Fresh),
                };
                (at, to, p.at as u32)
            })
            .collect();
        for r in &mut relocs {
            if let Some(own) = g.ob(r.1 as usize).own.and_then(|c| g.meant_static(c)) {
                r.1 = g.consts[own].obj.peek();
            }
        }
        relocs.sort_unstable();
        if relocs.iter().any(|r| r.0 % g.pw != 0) {
            crate::fail::unsupported(0, "unsupported: address in a packed field of a constant or static");
        }
        let m = &mut self.memory[i];
        let bytes = std::mem::take(&mut m.bytes);
        let unset = runs_of_unset(&m.unset);
        // In a static, too, what has no size is nowhere: see `Obj::nowhere`.
        let is_nowhere = !matches!(into, Destination::Static(_)) && bytes.is_empty();
        let is_of_static = matches!(self.start.into, Destination::Static(_)) && !is_nowhere;
        let new = Obj {
            bytes,
            unset,
            relocs,
            align: m.align.max(1),
            cst: into == Destination::Constant || allocated == Allocated::Global,
            own: None,
            var: is_of_static,
            val: !is_of_static,
        };
        let o = match into {
            Destination::Static(o) => {
                g.fill_obj(o, Obj { own: g.ob(o as usize).own, ..new });
                o
            }
            Destination::Fresh | Destination::Constant => g.obj(new),
        };
        self.memory[i].published = Some(o);
        o
    }
    fn dangles(&self) -> ! {
        // `&x` as the value of a block: rustc's borrow checker names that reference, not of a raw pointer.
        let (g, tk, q) = (self.g, self.start.tk, self.tok());
        let is_raw = (tk..tk + 2).any(|q| g.tok(q) == k::COLON && g.tok(q + 1) == k::STAR);
        let is_named = !is_raw && g.tok(q) == k::AND && g.tok(q + 2) == k::RC && g.tok(q - 1) != k::COLON;
        if is_raw {
            fail(tk, "encountered dangling pointer in final value of constant");
        }
        let msg = "constructing invalid value: encountered a dangling reference (use-after-free)";
        CompileError::new(if is_named { q } else { tk }, msg).with_code(80).raise()
    }
}
/// The stretches of bytes that are not set: from, to.
fn runs_of_unset(unset: &[bool]) -> Vec<(u32, u32)> {
    let mut at = 0;
    let mut runs = vec![];
    for run in unset.chunk_by(|a, b| a == b) {
        let end = at + run.len() as u32;
        if run[0] {
            runs.push((at, end));
        }
        at = end;
    }
    runs
}
