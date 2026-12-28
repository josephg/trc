//! Labels, loops and where locals begin.

use crate::ir::Ref;
use crate::lower::{Pass, Res};
use crate::places::{Home, Way};
use crate::target::Target;
use derust_body::code::{By, Inst, Op, Operand, Proj, View};

const NO_LABEL: u32 = 0;

impl<T: Target> Pass<'_, T> {
    /// Before anything is written: which locals have to be in memory, whatever their type.
    pub fn find_homes(&mut self) {
        self.s.homes.clear();
        self.s.homes.resize(self.code.locals.len(), Home::default());
        let (code, homes) = (self.code, &mut self.s.homes);
        let mut lend = |place: u32| {
            let place = code.places[place as usize];
            let way = &code.projs[place.from as usize..][..place.len as usize];
            if !way.contains(&Proj::Deref) {
                homes[place.local.index()].in_memory = true;
            }
        };
        for x in &self.fun.insts {
            match x.op {
                Op::Borrow | Op::Drop => lend(x.a),
                Op::Closure => {
                    let captures = &code.fns[x.a as usize].captures;
                    captures.iter().filter(|c| c.by != By::Move).for_each(|c| lend(c.place.0));
                }
                _ => {}
            }
        }
        self.fun.drops.iter().for_each(|node| lend(node.place.0));
    }

    /// Gives labels to the instructions that something jumps to, and finds where locals begin.
    pub fn place_labels(&mut self) -> Res<()> {
        let count = self.fun.insts.len();
        self.s.open.clear();
        self.s.begins.clear();
        if self.fun.labels.is_empty() && self.s.order.go.is_empty() {
            self.s.label_at.clear();
            return Ok(());
        }
        self.s.label_at.clear();
        self.s.label_at.resize(count + 1, NO_LABEL);
        for label in &self.fun.labels {
            let at = &mut self.s.label_at[label.at as usize];
            if *at == NO_LABEL {
                *at = self.s.w.new_label();
            }
        }
        for (_, to) in &self.s.order.go {
            let at = &mut self.s.label_at[*to as usize];
            if *at == NO_LABEL {
                *at = self.s.w.new_label();
            }
        }
        if !self.s.order.loops.is_empty() {
            self.find_begins();
        }
        Ok(())
    }
    /// A local that is named in a loop and behind it begins before the loop.
    fn find_begins(&mut self) {
        const NOWHERE: (u32, u32) = (u32::MAX, 0);
        let mut spans = vec![NOWHERE; self.code.locals.len()];
        for (place, inst) in self.s.order.run.iter().enumerate() {
            self.each_local(self.fun.insts[*inst as usize], &mut |local| {
                let span: &mut (u32, u32) = &mut spans[local];
                *span = (span.0.min(place as u32), place as u32);
            });
        }
        for (local, (first, last)) in spans.into_iter().enumerate() {
            if first == u32::MAX || !self.is_own(local) {
                continue;
            }
            let around = self.s.order.loops.iter().find(|l| l.from <= first && first < l.to && last >= l.to);
            if let Some(around) = around {
                self.s.begins.push((around.from, local as u32));
            }
        }
        self.s.begins.sort_unstable();
        self.s.begins.reverse();
    }
    /// Tells the local of each place that an instruction names.
    fn each_local(&self, x: Inst, each: &mut dyn FnMut(usize)) {
        fn place(pass: &derust_body::code::Code, id: u32, each: &mut dyn FnMut(usize)) {
            let named = pass.places[id as usize];
            each(named.local.index());
            for step in &pass.projs[named.from as usize..][..named.len as usize] {
                if let Proj::Index(index) = step {
                    operand(pass, *index, each);
                }
            }
        }
        fn operand(pass: &derust_body::code::Code, operand: Operand, each: &mut dyn FnMut(usize)) {
            if let View::Copy(id) | View::Move(id) = operand.view() {
                place(pass, id.0, each);
            }
        }
        let code = self.code;
        self.each_operand(x, &mut |x| operand(code, x, each));
        match x.op {
            Op::Borrow | Op::Variant | Op::Len | Op::Bounds | Op::Store | Op::Drop => place(code, x.a, each),
            Op::Join => place(code, code.joins[x.a as usize].place.0, each),
            Op::Closure => {
                code.fns[x.a as usize].captures.iter().for_each(|capture| place(code, capture.place.0, each));
            }
            Op::Exit | Op::Return => {
                let mut chain = crate::lower::chain_of(if x.op == Op::Exit { x.a } else { x.b });
                while let Some(id) = chain {
                    let node = self.fun.drops[id.index()];
                    place(code, node.place.0, each);
                    chain = node.next;
                }
            }
            _ => {}
        }
    }
    pub fn each_operand(&self, x: Inst, each: &mut dyn FnMut(Operand)) {
        let (a, b) = (Operand::of_bits(x.a), Operand::of_bits(x.b));
        match x.op {
            Op::Use | Op::Un | Op::Cast | Op::Coerce | Op::Repeat | Op::Unless | Op::Switch | Op::Return => each(a),
            Op::Bin => {
                each(a);
                each(b);
            }
            Op::Bounds | Op::Store | Op::Join => each(b),
            Op::Make => self.code.lists[x.a as usize..][..x.b as usize].iter().for_each(|x| each(*x)),
            Op::Call | Op::Format => self.code.lists[x.a as usize..][..x.n as usize].iter().for_each(|x| each(*x)),
            _ => {}
        }
    }

    /// Before the instruction at a place: ends and begins loops, begins locals, puts the label.
    pub fn arrive(&mut self) -> Res<()> {
        if self.s.label_at.is_empty() {
            return Ok(());
        }
        let (place, inst) = (self.here, self.inst);
        self.end_loops(place);
        while let Some((_, local)) = self.s.begins.pop_if(|(from, _)| *from == place) {
            self.begin_local(local as usize)?;
        }
        let label = self.s.label_at[inst as usize];
        if label != NO_LABEL {
            self.s.w.bind(label);
        }
        if self.s.order.loops.is_empty() || self.s.w.dead {
            return Ok(());
        }
        // The outer ones first, each with a label of its own behind the one that others jump to.
        let first = self.s.order.loops.partition_point(|l| l.from < place);
        for n in first..self.s.order.loops.len() {
            let span = self.s.order.loops[n];
            if span.from != place {
                break;
            }
            let inner = self.s.w.new_label();
            self.s.w.begin_loop(inner);
            self.s.open.push((span.to, span.head, inner));
        }
        Ok(())
    }
    /// Those that end before this place.
    pub fn end_loops(&mut self, place: u32) {
        while let Some((_, _, inner)) = self.s.open.pop_if(|(to, ..)| *to <= place) {
            self.s.w.end_loop(inner);
        }
    }
    /// Behind an instruction: jumps if something else follows than what stands there.
    pub fn go_on(&mut self) {
        if self.s.order.go.is_empty() || self.s.w.dead {
            return;
        }
        if let Ok(at) = self.s.order.go.binary_search_by_key(&self.here, |go| go.0) {
            let to = self.label_at(self.s.order.go[at].1);
            self.s.w.jump(to);
        }
    }
    /// The label to jump to from here for one of the reader's.
    pub fn label_of(&self, label: u32) -> u32 {
        self.label_at(self.fun.labels[label as usize].at)
    }
    fn label_at(&self, inst: u32) -> u32 {
        let back = self.s.open.iter().find(|(_, head, _)| *head == inst);
        back.map_or(self.s.label_at[inst as usize], |(.., inner)| *inner)
    }

    pub fn switch(&mut self, x: Inst, a: Operand) -> Res<()> {
        let value = self.operand(a)?;
        let row = *self.s.rows.row(value.row()?);
        for (n, label) in &self.code.cases[x.b as usize..][..x.n as usize] {
            let is: Ref = if let Way::Variant(r) = value.way {
                self.is_variant(value.row()?, r, *n as u32)?
            } else {
                let (r, n) = (self.one(value)?, self.s.w.number(*n as i64));
                self.operator(crate::ir::Op::EQ, row.ty, row.scalar, r, n)?
            };
            let label = self.label_of(label.0);
            self.s.w.branch(true, is, label);
        }
        Ok(())
    }
}
