//! `-Z core=check`: reads each body with `core/body` through the door, beside the reader that makes the program, and
//! says how many it took, what it lacks, what it calls wrong, and what `derust-borrows` finds in the others:
//! `core/borrows/ui.py` compares that with rustc. All types go through the door and back.
use super::*;
use crate::keys::Key;
use derust_body::code::Verdict;
use derust_body::token::{Text, END};
use derust_body::told::Tells;
use derust_body::Worker;
use std::collections::BTreeMap;
use std::fmt::Write;

/// What the checker of borrows asks for its words.
struct Called<'a>(&'a G);
impl derust_borrows::words::Names for Called<'_> {
    fn ty(&self, ty: derust_body::types::Ty) -> String {
        types::Types::new(self.0)
            .of(ty, &mut |ty| ty)
            .map_or("?".into(), |ty| self.0.tyname(ty))
    }
    fn static_(&self, id: derust_body::items::ConstId) -> String {
        G::name(self.0, self.0.consts[crate::door::ConstId::at(id.0)].name).to_string()
    }
}

/// What became of a body.
enum Read {
    Taken,
    Lacks(derust_body::problem::Missing),
    Wrong(derust_body::code::Error),
}

/// Once the bodies of a crate are read; `is_valid`: without an error. A line for each reason, with the number of
/// bodies, and one for each body that is called wrong, which is a mistake here or there.
pub fn report(g: &G, is_valid: bool) -> String {
    let mut out = String::new();
    if !g.has_door() {
        return "core: this crate has no core of ours\n".into();
    }
    let mut borrows = String::new();
    let (mut taken, mut lacking) = (0, BTreeMap::<String, u32>::new());
    let mut worker = Worker::new(g);
    worker.note_nothing();
    worker.tell(Tells::Scopes);
    for f in g.own_fns() {
        let fun = &g.fns[f];
        if !fun.has_body() || fun.derived() {
            continue;
        }
        let mut lacks = |what: String| *lacking.entry(what).or_default() += 1;
        if g.has_items_in_inner_block(f) {
            lacks(format!("{:?}", NotShown::ItemsInInnerBlock));
            continue;
        }
        let body = match g.can_enter(f) {
            Ok(body) => body,
            Err(why) => {
                lacks(format!("{why:?}"));
                continue;
            }
        };
        // The door reads types in declarations, too. If they are wrong, that was told, and is an error here.
        let read = guard(|| match worker.check_text(body, &mut g.text_unexpanded(f, body)).verdict {
            Verdict::Code(code) => {
                for fault in derust_borrows::check(g, body, code) {
                    let (line, code_) = (g.place(fault.at).0, fault.what.code());
                    let words = derust_borrows::words::words(g, &Called(g), code, &fault);
                    _ = writeln!(borrows, "core borrow: line {line}: E{code_:04} {words}");
                }
                Read::Taken
            }
            Verdict::Missing(what, _) => Read::Lacks(what),
            Verdict::Wrong(errors) => Read::Wrong(errors[0]),
        });
        match read {
            Ok(Read::Taken) => taken += 1,
            Ok(Read::Lacks(what)) => lacks(format!("{what:?}")),
            Ok(Read::Wrong(error)) => {
                let line = g.place(error.at).0;
                _ = writeln!(out, "core wrong: line {line}, fn {}: {:?}", G::name(g, fun.name), error.wrong);
            }
            Err(error) => {
                if error.is_internal() {
                    _ = writeln!(out, "core crash: fn {}: {}", G::name(g, fun.name), error.msg);
                } else {
                    lacks("ValidDeclarations".into());
                }
                worker = Worker::new(g);
                worker.note_nothing();
                worker.tell(Tells::Scopes);
            }
        }
    }
    out += &borrows;
    _ = writeln!(out, "core bodies: {taken}");
    for (what, count) in lacking {
        _ = writeln!(out, "core lacks: {count} {what}");
    }
    if is_valid {
        out + &types(g)
    } else {
        out
    }
}

impl G {
    /// The body of `f` and the patterns of its parameters. Macros in it stay calls; if one wrote all of it, its names
    /// have their marks.
    fn text_unexpanded(&self, f: FnId, body: derust_body::items::BodyId) -> Text {
        let (mut text, mut marks) = (Text::default(), tokens::Marks::default());
        for param in &Door::body(self, body).params {
            self.tokens_for_body(&param.pattern, &mut text.params);
            text.params.push(END);
        }
        let open = self.fns[f].body();
        self.tokens_for_body(&(open..self.behind_tree(open)), &mut text.toks);
        for tok in text
            .params
            .iter_mut()
            .chain(&mut text.toks)
            .filter(|tok| tok.at >= crate::load::X0)
        {
            tok.mark = marks.of(self, self.ctx(tok.at), &mut text.expansions, &mut |_| None);
        }
        text
    }
}

/// Each type as a term, and that as a type.
fn types(g: &G) -> String {
    let (mut out, mut count, mut left) = (String::new(), 0, 0);
    let mut back = types::Types::new(g);
    for row in 1..g.tys.len() {
        let ty = Ty::of_row(row);
        // No types: a list without arguments, who has the methods of an `impl dyn Trait`, and marks of lifetimes. And
        // a pointer that another one leads to has a row beside its own form.
        let is_mark = |ty: Ty| matches!(g.tys[ty], Tk::Val(t::U32, _, hi) if hi != 0);
        let is_marks = matches!(g.tys[ty], Tk::Tuple(l) if g.list(l).iter().any(|ty| mods(*ty) == 0 && is_mark(*ty)));
        if ty == g.intern_tuple(&[])
            || matches!(g.tys[ty], Tk::Dyn(_, t::UNIT, _) | Tk::Ptr(_))
            || is_mark(ty)
            || is_marks
        {
            continue;
        }
        if g.hasc(ty) {
            left += 1;
            continue;
        }
        count += 1;
        let again = back.of(g.term(ty), &mut |ty| ty);
        if !again.is_ok_and(|again| g.but_marks(again, ty)) {
            let again = again.map(|ty| g.tyname(ty));
            _ = writeln!(out, "core type: {} came back as {again:?}", g.tyname(ty));
        }
    }
    _ = writeln!(out, "core types: {count}, and {left} with closures");
    out
}
