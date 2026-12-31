//! `-Z core=check`: reads each body with `core/body` through the door, beside the reader that makes the program, and
//! says how many it took, what it lacks, what it calls wrong, and what `derust-borrows` finds in the others:
//! `core/borrows/ui.py` compares that with rustc. All types go through the door and back.
use super::*;
use derust_body::code::Verdict;
use derust_body::token::{Text, NO_MARK};
use derust_body::told::Tells;
use derust_body::Worker;
use std::collections::BTreeMap;
use std::fmt::Write;

/// What the checker of borrows asks for its words.
pub struct Called<'a> {
    pub g: &'a G,
    /// The parameters of the body's item.
    pub params: &'a [ParamKind],
}
impl derust_borrows::words::Names for Called<'_> {
    fn ty(&self, ty: derust_body::types::Ty) -> String {
        crate::door::erased::Eraser::new(self.g)
            .of(ty, &mut |ty| ty)
            .map_or("?".into(), |ty| self.g.tyname(ty))
    }
    fn static_(&self, id: derust_body::items::ConstId) -> String {
        G::name(self.g, self.g.consts[crate::door::ConstId::at(id.0)].name).to_string()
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
pub fn report(g: &G, of_library: bool) -> String {
    let mut out = String::new();
    if !g.has_door() {
        return "core: this crate has no core of ours\n".into();
    }
    let mut borrows = String::new();
    let (mut taken, mut lacking) = (0, BTreeMap::<String, u32>::new());
    let mut worker = Worker::new(g);
    worker.note_nothing();
    worker.tell(Tells::All);
    let all = if of_library {
        (0..g.base.fns.row()).map(FnId::new)
    } else {
        (g.base.fns.row()..g.fns.len()).map(FnId::new)
    };
    for f in all {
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
        let mut text = g.text_unexpanded(f, body);
        let toks = text.toks.clone();
        let read = guard(|| match worker.check_text(body, &mut text, None).verdict {
            Verdict::Code(code) => {
                let place = |n: u32| toks.at((n as usize).min(toks.len().saturating_sub(1)));
                for fault in derust_borrows::check_at(g, Some(body), code, derust_borrows::Rules::Nll, place) {
                    let (line, code_) = (g.place(fault.at).0, fault.what.code().unwrap_or(0));
                    let params = &Door::body(g, body).generics.kinds;
                    let words = derust_borrows::words::words(g, &Called { g, params }, code, &fault);
                    _ = writeln!(borrows, "core borrow: line {line}: E{code_:04} {words}, fn {}", G::name(g, fun.name));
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
                worker.tell(Tells::All);
            }
        }
    }
    out += &borrows;
    _ = writeln!(out, "core bodies: {taken}");
    for (what, count) in lacking {
        _ = writeln!(out, "core lacks: {count} {what}");
    }
    out
}

impl G {
    /// The body of `f` and the patterns of its parameters. Macros in it stay calls; if one wrote all of it, its names
    /// have their marks.
    fn text_unexpanded(&self, f: FnId, body: derust_body::items::BodyId) -> Text {
        let (mut text, mut marks) = (Text::default(), tokens::Marks::default());
        for param in &Door::body(self, body).params {
            self.tokens_for_body(&param.pattern, &mut text.params);
            text.params.push(k::EOF, 0, NO_MARK);
        }
        let open = self.fns[f].body();
        self.tokens_for_body(&(open..self.behind_tree(open)), &mut text.toks);
        for toks in [&mut text.params, &mut text.toks] {
            let all = std::mem::take(toks);
            for (n, tok) in all.iter().enumerate() {
                let context = (tok.at >= crate::load::X0).then(|| self.ctx(tok.at)).flatten();
                let mark = marks.of(self, context, &mut text.expansions, &mut |_| None);
                toks.push(all.token(n).expect("it is one of them"), tok.at, mark);
            }
        }
        text
    }
}
