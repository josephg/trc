//! Labels, loops and where locals begin.

use crate::ir::Ref;
use crate::lower::{Pass, Res};
use crate::places::{Home, Value, Way};
use crate::rows::Form;
use crate::target::Target;
use derust_body::code::{By, Code, DropState, Inst, Op, Operand, Proj, View};

const NO_LABEL: u32 = 0;

/// Does only a flag tell whether it is there, or is it partly gone?
fn is_in_parts(state: DropState) -> bool {
    matches!(state, DropState::Flag | DropState::Parts)
}

impl<T: Target> Pass<'_, T> {
    /// Before anything is written, one look at each instruction: which locals have to be in memory, whatever their
    /// type, where jumps lead, and whether something has to be kept track of that may be gone.
    pub fn survey(&mut self) -> Res<()> {
        self.s.homes.clear();
        self.s.held.clear();
        self.s.homes.resize(self.code.locals.len(), Home::default());
        self.s.order.begin(self.fun);
        let (code, fun, homes, order) = (self.code, self.fun, &mut self.s.homes, &mut self.s.order);
        let mut lend = |place: u32| {
            let place = code.places[place as usize];
            let way = &code.projs[place.from as usize..][..place.len as usize];
            if !way.contains(&Proj::Deref) {
                homes[place.local.index()].in_memory = true;
            }
        };
        let mut in_parts = fun.drops.iter().any(|node| is_in_parts(node.state));
        for place in 0..order.run.len() {
            let x = fun.insts[order.run[place] as usize];
            match x.op {
                Op::Borrow => lend(x.a),
                Op::Drop => {
                    lend(x.a);
                    in_parts |= DropState::of_byte(x.flags).is_some_and(is_in_parts);
                }
                Op::Closure => {
                    let captures = &code.fns[x.a as usize].captures;
                    captures.iter().filter(|c| c.by != By::Move).for_each(|c| lend(c.place.0));
                }
                Op::Jump | Op::Exit | Op::Unless | Op::Switch | Op::Yield => order.jump(code, fun, place as u32, x),
                _ => {}
            }
        }
        fun.drops.iter().for_each(|node| lend(node.place.0));
        self.s.owned.active = in_parts;
        self.s.order.finish(code, fun)
    }

    /// Gives labels to the instructions that something jumps to, and finds where something happens between two.
    pub fn place_labels(&mut self) -> Res<()> {
        self.s.open.clear();
        self.s.begins.clear();
        self.s.label_at.clear();
        self.stop = u32::MAX;
        if self.fun.labels.is_empty() && self.s.order.go.is_empty() {
            return Ok(());
        }
        self.s.label_at.resize(self.fun.insts.len() + 1, NO_LABEL);
        let others = self.s.order.go.iter().map(|go| go.1);
        for inst in self.fun.labels.iter().map(|label| label.at).chain(others) {
            let at = &mut self.s.label_at[inst as usize];
            if *at == NO_LABEL {
                *at = self.w.new_label();
            }
        }
        if !self.s.order.loops.is_empty() {
            self.find_begins();
        }
        self.stop = 0;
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
            if first == u32::MAX || !self.is_own(local) || self.s.homes[local].field.is_some() {
                continue;
            }
            let around = self
                .s
                .order
                .loops
                .iter()
                .find(|l| l.from <= first && first < l.to && last >= l.to);
            if let Some(around) = around {
                self.s.begins.push((around.from, local as u32));
            }
        }
        self.s.begins.sort_unstable();
        self.s.begins.reverse();
    }
    /// Tells the local of each place that an instruction names.
    fn each_local(&self, x: Inst, each: &mut impl FnMut(usize)) {
        fn place(code: &Code, id: u32, each: &mut impl FnMut(usize)) {
            let named = code.places[id as usize];
            each(named.local.index());
            for step in &code.projs[named.from as usize..][..named.len as usize] {
                if let Proj::Index(index) = step
                    && let View::Copy(id) | View::Move(id) = index.view()
                {
                    // An index is a variable itself.
                    each(code.places[id.index()].local.index());
                }
            }
        }
        let code = self.code;
        self.each_operand(x, &mut |operand| {
            if let View::Copy(id) | View::Move(id) = operand.view() {
                place(code, id.0, each);
            }
        });
        match x.op {
            Op::Borrow | Op::Variant | Op::Len | Op::Bounds | Op::Store | Op::Drop => place(code, x.a, each),
            Op::Join => place(code, code.joins[x.a as usize].place.0, each),
            Op::Closure => {
                code.fns[x.a as usize]
                    .captures
                    .iter()
                    .for_each(|capture| place(code, capture.place.0, each));
            }
            Op::Exit | Op::Return => {
                // What there is where a coroutine rests is kept, so it has its place from the start.
                let mut chain = derust_body::code::chain_of(if x.op == Op::Exit { x.a } else { x.b });
                while let Some(id) = chain {
                    let node = self.fun.drops[id.index()];
                    place(code, node.place.0, each);
                    chain = node.next;
                }
            }
            _ => {}
        }
    }
    pub fn each_operand(&self, x: Inst, each: &mut impl FnMut(Operand)) {
        let (a, b) = (Operand::of_bits(x.a), Operand::of_bits(x.b));
        match x.op {
            Op::Use
            | Op::Un
            | Op::Cast
            | Op::Coerce
            | Op::Repeat
            | Op::Unless
            | Op::Switch
            | Op::Return
            | Op::Yield => each(a),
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

    /// Before the instruction at a place, if something happens there: ends and begins loops, begins locals, puts the
    /// label. Says when to come back.
    pub fn arrive(&mut self) -> Res<()> {
        let place = self.here;
        self.end_loops(place);
        while let Some((_, local)) = self.s.begins.pop_if(|(from, _)| *from == place) {
            self.begin_local(local as usize)?;
        }
        let label = self.s.label_at[self.inst as usize];
        if label != NO_LABEL {
            self.w.bind(label);
        }
        let mut outermost = None;
        // The outer ones first, each with a label of its own behind the one that others jump to.
        while let Some(span) = self
            .s
            .order
            .loops
            .get(self.next_loop)
            .copied()
            .filter(|span| span.from == place)
        {
            self.next_loop += 1;
            if !self.w.dead {
                let inner = self.w.new_label();
                self.w.begin_loop(inner);
                self.s.open.push((span.to, span.head, inner));
                outermost = outermost.or(Some(span));
            }
        }
        if !self.fun.rests.is_empty()
            && let Some(span) = outermost
        {
            self.at_loop(span)?
        }
        let mut next = self.s.order.run[place as usize + 1..].iter();
        let is_label = |inst: &u32| self.s.label_at[*inst as usize] != NO_LABEL;
        let label = next.position(is_label).map_or(u32::MAX, |n| place + 1 + n as u32);
        self.stop = label.min(self.s.open.last().map_or(u32::MAX, |(to, ..)| *to));
        Ok(())
    }
    /// Those that end before this place.
    pub fn end_loops(&mut self, place: u32) {
        while let Some((_, _, inner)) = self.s.open.pop_if(|(to, ..)| *to <= place) {
            self.w.end_loop(inner);
        }
    }
    /// Behind an instruction: jumps if something else follows than what stands there.
    pub fn go_on(&mut self) {
        if self.s.order.go.is_empty() || self.w.dead {
            return;
        }
        if let Ok(at) = self.s.order.go.binary_search_by_key(&self.here, |go| go.0) {
            let to = self.label_at(self.s.order.go[at].1);
            self.w.jump(to);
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
        let wide = match row.form {
            Form::Wide { .. } => Some(self.halves(value)?),
            _ => None,
        };
        for (n, label) in &self.code.cases[x.b as usize..][..x.n as usize] {
            let is: Ref = if let Way::Variant(r) = value.way {
                self.is_variant(value.row()?, r, *n as u32)?
            } else if let Some((low, high)) = wide {
                let case = Value { way: self.wide_number(*n), ..value };
                {
                    let way = self.binary_wide(crate::ir::Op::EQ, Value { way: Way::Two(low, high), ..value }, case)?;
                    self.one(Value { way, row: None })?
                }
            } else {
                let (r, n) = (self.one(value)?, self.w.number(*n as i64));
                self.operator(crate::ir::Op::EQ, row.ty, row.scalar, r, n)?
            };
            let label = self.label_of(label.0);
            self.w.branch(true, is, label);
        }
        Ok(())
    }
}
