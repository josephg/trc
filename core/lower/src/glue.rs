//! What a pointer to a value without a size leads to: how large that is, how it is aligned, and its drop. Fns for these
//! are made for each such type, and asked by whoever has a pointer: see `Pass::measured`. They get what comes with the
//! pointer, a length or the table of an object, and the drop gets the address before that.

use crate::calls::CallAs;
use crate::ir::{Body, Node, Op as Out, Ref, Shape, Ty, NONE};
use crate::lower::{Lowerer, Pass, Res};
use crate::places::Way;
use crate::rows::RowId;
use crate::target::{Ends, Target, Unsized};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glue {
    Size,
    Align,
    Drop,
}

impl<S: Shape> Lowerer<S> {
    /// The body of `what` for the type `ty`, which has no size.
    pub fn glue(
        &mut self,
        target: &mut impl Target<Shape = S>,
        what: Glue,
        ty: Ty,
        unwinds: bool,
    ) -> Res<&mut Body<S>> {
        self.alone(target, unwinds, |pass| pass.glue(what, ty))
    }
}

impl<T: Target> Pass<'_, T> {
    fn glue(&mut self, what: Glue, ty: Ty) -> Res<()> {
        let of = self.t.without_size(ty)?;
        let mut param = || {
            let n = self.w.new_local(self.k.usize_, 0);
            self.w.b.params.push(n);
            Ref::local(n)
        };
        let gives = match what {
            Glue::Drop => {
                let (at, tail) = (param(), param());
                self.drop_unsized(&of, at, tail)?;
                None
            }
            Glue::Size | Glue::Align => {
                let tail = param();
                let (size, align) = self.size_and_align(&of, tail, what == Glue::Size)?;
                Some(if what == Glue::Size { size } else { align })
            }
        };
        self.w.b.ret = if gives.is_some() { self.k.usize_ } else { self.k.unit };
        let gives = gives.unwrap_or(Ref::NONE);
        if gives != Ref::NONE {
            self.w.uses(gives);
        }
        self.w.raw(Out::RET, 0, self.k.unit, gives.0, Ref::NONE.0);
        Ok(())
    }
    /// The size is only worked out if it is wanted.
    fn size_and_align(&mut self, of: &Unsized, tail: Ref, with_size: bool) -> Res<(Ref, Ref)> {
        let (word, known) = (self.k.usize_, self.w.number(of.align.into()));
        let last = match &of.ends {
            Ends::Elements { each, before, .. } => {
                let (each, before) = (self.w.number(*each), self.w.number(*before));
                let all = self.w.two(Out::WMUL, word, tail, each);
                let all = self.w.two(Out::WADD, word, all, before);
                return Ok((self.round_up(all, known), known));
            }
            // They stand behind the drop.
            Ends::Object { .. } => {
                let size = self.k.word_size();
                return Ok((self.w.load(word, tail, size), self.w.load(word, tail, 2 * size)));
            }
            Ends::Field(last) => last,
        };
        let row = self.s.rows.of_ty(self.t, last.ty)?;
        let (own, begins) = self.where_it_begins(row, last.offset, last.packed, tail)?;
        let align = self.either(own, known, Out::GE)?;
        if !with_size {
            return Ok((align, align));
        }
        let size = self.measured(row, Way::Two(tail, tail), true)?;
        let end = self.w.two(Out::WADD, word, begins, size);
        Ok((self.round_up(end, align), align))
    }
    /// The alignment that the last field has in its struct, and its offset by that. `offset`: for what is known of it.
    fn where_it_begins(&mut self, row: RowId, offset: u32, packed: Option<u32>, tail: Ref) -> Res<(Ref, Ref)> {
        let mut align = self.measured(row, Way::Two(tail, tail), false)?;
        if let Some(most) = packed {
            let most = self.w.number(most.into());
            align = self.either(align, most, Out::LE)?;
        }
        let offset = self.w.number(offset.into());
        Ok((align, self.round_up(offset, align)))
    }
    /// `a` if it is so to `b`, else `b`.
    fn either(&mut self, a: Ref, b: Ref, so: Out) -> Res<Ref> {
        let (n, end) = (self.w.new_local(self.k.usize_, 0), self.w.new_label());
        self.w.set(n, a);
        let is_so = self.w.two(so, self.k.usize_, a, b);
        self.w.branch(true, is_so, end);
        self.w.set(n, b);
        self.w.bind(end);
        Ok(Ref::local(n))
    }

    fn drop_unsized(&mut self, of: &Unsized, at: Ref, tail: Ref) -> Res<()> {
        let word = self.k.usize_;
        let unit = self.s.rows.of_ty(self.t, self.k.unit)?;
        // Nothing is due by a chain here.
        self.pinned = true;
        match &of.ends {
            Ends::Object { drop } => {
                let (call, end) = (self.w.load(word, tail, 0), self.w.new_label());
                let zero = self.w.number(0);
                let is_there = self.w.two(Out::NE, word, call, zero);
                self.w.branch(false, is_there, end);
                self.s.args.extend([(call, Ty::NONE), (at, Ty::NONE)]);
                let first = self.w.b.gargs.len() as u32;
                self.w.b.gargs.push(*drop);
                let target = self.generic(self.k.call_pointer, first);
                self.emit_to(target, unit, CallAs::TYPED, None)?;
                self.w.bind(end);
            }
            Ends::Elements { of: Some(element), .. } if of.drops => self.drop_elements(*element, at, tail),
            Ends::Elements { .. } => {}
            Ends::Field(last) => {
                // From here on a panic drops these. The last field stays, as nobody could say where it is.
                let mut due = vec![NONE];
                for (offset, ty) in of.parts.iter().rev() {
                    let up = due[due.len() - 1];
                    self.w.b.nodes.push(Node { ty: *ty, at, offset: *offset, x: 0, b: NONE, up });
                    due.push(self.w.b.nodes.len() as u32 - 1);
                }
                if let Some((number, args)) = &of.own {
                    self.now_due(due[due.len() - 1]);
                    self.s.args.extend([(at, Ty::NONE), (tail, Ty::NONE)]);
                    let first = self.w.b.gargs.len() as u32;
                    self.w.b.gargs.extend(args);
                    let target = if args.is_empty() {
                        *number
                    } else {
                        self.generic(*number, first)
                    };
                    self.emit_to(target, unit, CallAs::PLAIN, None)?;
                }
                for (offset, ty) in &of.parts {
                    due.pop();
                    self.now_due(due[due.len() - 1]);
                    self.w.drop_at(*ty, at, *offset, 0, NONE);
                }
                if last.drops {
                    let row = self.s.rows.of_ty(self.t, last.ty)?;
                    let (_, begins) = self.where_it_begins(row, last.offset, last.packed, tail)?;
                    let at = self.w.two(Out::WADD, word, at, begins);
                    self.drop_behind(row, Way::Two(at, tail))?;
                }
            }
        }
        Ok(())
    }
    fn now_due(&mut self, node: u32) {
        if self.w.unwinds {
            self.set_due(node)
        }
    }
    /// One after the other. If one panics the others are dropped all the same.
    fn drop_elements(&mut self, element: Ty, at: Ref, count: Ref) {
        let word = self.k.usize_;
        let (n, inner, end) = (self.w.new_local(word, 0), self.w.new_label(), self.w.new_label());
        let (zero, one) = (self.w.number(0), self.w.number(1));
        self.w.set(n, zero);
        let is_some = self.w.two(Out::NE, word, count, zero);
        self.w.branch(false, is_some, end);
        self.w.begin_loop(inner);
        let here = self.w.two(Out::ELEM, element, at, Ref::local(n));
        if self.w.unwinds {
            let left = self.w.two(Out::WSUB, word, count, Ref::local(n));
            let to = Node { ty: element, at: left, offset: 0, x: Node::TO, b: NONE, up: NONE };
            let nodes = &mut self.w.b.nodes;
            nodes.push(to);
            nodes.push(Node { at: here, x: Node::REST, up: nodes.len() as u32 - 1, ..to });
            let top = nodes.len() as u32 - 1;
            self.set_due(top);
        }
        self.w.drop_at(element, here, 0, 0, NONE);
        self.now_due(NONE);
        let next = self.w.two(Out::WADD, word, Ref::local(n), one);
        self.w.set(n, next);
        let goes_on = self.w.two(Out::LT, word, Ref::local(n), count);
        self.w.branch(true, goes_on, inner);
        self.w.end_loop(inner);
        self.w.bind(end);
    }
}
