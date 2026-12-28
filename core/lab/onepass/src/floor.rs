//! Build (c): the floor. Reads all tokens of a body into the trees of build (b), with its macros and patterns, and writes
//! one instruction for each node that gives a value. No variables, no types of expressions, no obligations, no drops: what
//! the other builds need beyond this is what the meaning costs. Its result is of no use, so it is right nowhere.
//! It is a little above the least: patterns ask whether a name is an item, and types that are written are made.

use crate::check::{Check, Counts};
use crate::emit::{FnCx, NONE};
use crate::tree::{Node, Part};
use common::code::{Checked, Inst, Op, Operand};
use common::facts::Facts;
use common::lab::Lab;
use common::token::Kind;
use common::world::{BodyId, Owner, World};

pub struct Floor;

impl Lab for Floor {
    type Worker = crate::Worker;
    fn name(&self) -> &'static str { "one-pass-floor" }
    fn worker(&self, world: &World) -> Self::Worker { crate::OnePass { tree: true }.worker(world) }
    fn check(&self, worker: &mut Self::Worker, world: &World, body: BodyId, _: Option<&mut Facts>) -> Checked {
        Check::new(world, &worker.prepared, &mut worker.kept, body, None, true).run_floor()
    }
    fn notes(&self, worker: &mut Self::Worker) -> Vec<(String, f64)> { std::mem::take::<Counts>(&mut worker.counts).list() }
}

fn world_owner(check: &Check<'_, '_>) -> Owner { check.world.body(check.body).owner }

impl Check<'_, '_> {
    fn run_floor(mut self) -> Checked {
        if let Owner::Fn(id) = world_owner(&self) { self.take_params(self.world.func(id)) }
        if self.peek() == Kind::OpenBrace { self.floor_block(0) } else { self.floor_expr() }
        let FnCx { code, .. } = std::mem::take(&mut self.s.f);
        let mut out = std::mem::take(&mut self.s.out);
        out.fns.push(code);
        out.types = std::mem::take(&mut self.sol.ty.s.own);
        Checked { code: Some(out), errors: Vec::new(), deps: self.sol.s.asked.list() }
    }

    fn floor_block(&mut self, open: u32) {
        let close = self.s.tape.close(open);
        self.jump(open + 1);
        self.floor_statements(close);
        self.jump(close + 1);
    }
    fn floor_statements(&mut self, close: u32) {
        while self.at < close {
            if self.eat(Kind::Semi) || self.skip_item(close) { continue }
            if self.eat(Kind::Let) {
                self.read_pattern();
                if self.eat(Kind::Colon) { self.read_ty(); }
                if self.eat(Kind::Eq) { self.floor_expr() }
                if self.eat(Kind::Else) { self.floor_block(self.at) }
                continue;
            }
            self.floor_expr();
        }
    }
    fn floor_expr(&mut self) {
        let from = self.tree_size();
        self.read_tree();
        let end = self.at;
        for n in from.0..self.tree_size().0 {
            let (node, first) = self.tree_node(n);
            if self.floor_value(node) {
                let ty = self.sol.ty.plain.unit;
                let value = Operand::value(self.s.f.code.insts.len()).bits();
                self.s.f.code.insts.push(Inst { op: Op::Use, flags: 0, n: 0, ty, a: value, b: 0 });
                self.s.f.code.at.push(first);
            }
            match node.part() {
                Part::Block(NONE) => self.floor_block(first),
                Part::Block(open) => self.floor_block(open),
                Part::Macro => {
                    self.jump(first);
                    if let Some(back) = self.enter_macro() {
                        let end = self.s.tape.toks.len() as u32 - 1;
                        self.floor_statements(end);
                        self.leave_macro(back);
                    }
                }
                Part::None => {}
            }
        }
        self.tree_forget(from);
        self.jump(end);
    }
    fn floor_value(&self, node: Node) -> bool { !matches!(node, Node::Block | Node::Group(_) | Node::Macro | Node::Lit | Node::Path | Node::SelfValue | Node::Unit) }
}
