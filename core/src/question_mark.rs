//! What rustc tells of a `?` that cannot leave the fn it is in: the fn returns no `Result` or `Option`, or one with an
//! error that the one at hand does not become. The words are those of `FromResidual` in its library, and of
//! `try_conversion_context` (MIT or Apache-2.0). Only for errors.
use super::*;
use crate::around::{fn_around, own_adts};
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark, Unmet};
use crate::lex::odd;
use crate::marks::Extent;

const CONVERSION: &str =
    "the question mark operation (`?`) implicitly performs a conversion on the error value using the `From` trait";

/// Is the token at `tok` such a `?`, and trait `tr` none of those that make it one?
pub fn converts(g: &G, tok: u32, tr: TraitId) -> bool {
    g.tok(tok) == odd::QUEST
        && tr != g.lang_tr(La::TRY)
        && !matches!(g.name(g.traits[tr].name), "FromResidual" | "Residual")
}

/// The first line where `?` at `tok` needs `bound`, an `Error: Trait` that does not hold.
#[cold]
pub fn message(g: &G, site: Written, tr: TraitId, me: &str, bound: &str) -> Option<String> {
    site.token().filter(|tok| converts(g, *tok, tr))?;
    Some(if tr == g.lang_tr(La::CFROM) {
        format!("`?` couldn't convert the error to `{me}`")
    } else {
        format!("`?` couldn't convert the error: `{bound}` is not satisfied")
    })
}

/// What is said beside that: where the type to return is written, and what lacks an impl.
#[cold]
pub fn reasons(g: &G, tok: u32, unmet: &Unmet) -> (Vec<Labelled>, Vec<Remark>) {
    if !converts(g, tok, unmet.tr) {
        return Default::default();
    }
    let args = crate::wording::listed(&unmet.args);
    let bound = format!("{}{args}", unmet.of);
    let is_from = unmet.tr == g.lang_tr(La::CFROM);
    let label = if is_from {
        format!("expected `{}` because of this", unmet.name)
    } else {
        format!("required `{}: {bound}` because of this", unmet.name)
    };
    let result = unless_wrong(|| Around::of(g, tok).result(g)).flatten();
    let beside = result.map(|tok| Labelled { tok, extent: Extent::Type, label });
    let mut remarks = vec![];
    let own = |name: &str| {
        let name = name.split('<').next().unwrap_or("");
        own_adts(g).find(|a| g.name(a.name) == name)
    };
    let from = unmet.args.first().map_or("", |x| x);
    let lacks = own(&unmet.name)
        .map(|a| (a, format!("`{}` needs to implement `{bound}`", unmet.name)))
        .or_else(|| Some((own(from)?, format!("`{from}` needs to implement `Into<{}>`", unmet.name))));
    if let Some((adt, text)) = lacks {
        let tok = crate::attr::head_of(g, adt.tok);
        let place = Labelled { tok, extent: Extent::Definition, label: String::new() };
        remarks.push(Remark { level: "note", text, places: vec![place], ..Remark::default() });
    }
    remarks.push(Remark { level: "note", text: CONVERSION.into(), ..Remark::default() });
    (beside.into_iter().collect(), remarks)
}

/// The fn or closure that a token is in.
enum Around<'g> {
    Fn(&'g Func),
    /// Where that begins.
    Closure(u32),
    Nothing,
}
impl Around<'_> {
    fn of(g: &G, tok: u32) -> Around<'_> {
        let around = fn_around(g, tok);
        let from = around.map_or(0, |f| f.body());
        let is_closure = |start: &u32| {
            matches!(g.tok(*start), k::OR | k::OROR)
                && !crate::spans::ends_operand(g.tok(start - 1))
                && unless_wrong(|| g.skip_expr(*start)).is_some_and(|end| tok < end)
        };
        let closure = (from + 1..tok).rev().find(is_closure);
        let is_moved = |start: u32| g.tok(start - 1) == kw(s::MOVE);
        match (closure.map(|start| start - is_moved(start) as u32), around) {
            (Some(start), _) => Around::Closure(start),
            (_, Some(f)) => Around::Fn(f),
            _ => Around::Nothing,
        }
    }
    /// The type that is written behind its `->`.
    fn result(&self, g: &G) -> Option<u32> {
        let arrow = match *self {
            Around::Fn(f) => g.behind_tree(f.sig),
            Around::Closure(start) => crate::marks::behind(g, start, Extent::Closure, ""),
            Around::Nothing => return None,
        };
        (g.tok(arrow) == k::ARROW).then_some(arrow + 1)
    }
    /// All that is before its body.
    fn head(&self, g: &G, label: &str) -> Option<Labelled> {
        let (tok, extent) = match *self {
            Around::Fn(f) if f.asyn => (f.body(), Extent::Group),
            Around::Fn(f) => (crate::attr::head_of(g, f.sig - 1), Extent::Head),
            Around::Closure(start) => (start, Extent::Closure),
            Around::Nothing => return None,
        };
        Some(Labelled { tok, extent, label: label.into() })
    }
}

/// `f` returns nothing, but could: with that type, and a value at the end.
fn with_result(g: &G, f: &Func) -> Remark {
    let behind = g.behind_tree(f.sig);
    let mut way = vec![Edit::behind(behind - 1, " -> Result<(), Box<dyn std::error::Error>>")];
    let end = f.body() + g.tok(f.body()).payload();
    let has_value = end != f.body() + 1 && g.tok(end - 1) != k::SEMI;
    if !has_value {
        way.push(Edit::before(end, format!("    Ok(())\n{}", super::exh::uncovered::indentation(g, end))));
    }
    Remark {
        level: "help",
        text: "consider adding return type".into(),
        ways: vec![way],
        applicability: Applicability::MaybeIncorrect,
        ..Remark::default()
    }
}

/// A `?` that cannot leave what it is in.
pub(super) struct Wrong<'a> {
    /// The type of what is before it, and that of what it should leave with a value.
    pub value: Ty,
    pub result: Ty,
    /// Which of the types of core these are.
    pub kind_of_value: Option<&'a str>,
    pub kind_of_result: Option<&'a str>,
    /// "a function"
    pub context: &'a str,
}

impl Fx<'_> {
    /// The types that `ty` is given.
    fn arguments_of(&self, ty: Ty) -> Vec<Ty> {
        let ty = self.sh(ty);
        if mods(ty) != 0 || self.is_var(ty) {
            return vec![];
        }
        match self.lk(ty) {
            Lt::App(_, first) => (0..first.len()).map(|i| self.telem(first, i)).collect(),
            _ => vec![],
        }
    }
    /// `e`, that a `?` cannot leave what it is in, with its reasons.
    #[cold]
    pub(super) fn with_labels(
        &self,
        e: CompileError,
        Wrong { value, result, kind_of_value, kind_of_result, context }: Wrong,
    ) -> CompileError {
        let (g, tk) = (self.g, e.tok);
        let own = self.tn(result);
        let args = self.arguments_of(value);
        // What goes on with nothing in it.
        let left = match (kind_of_value, &args[..]) {
            (Some("Result"), [_, error]) => format!("Result<!, {}>", self.tn(*error)),
            (Some("Option"), _) => "Option<!>".into(),
            (Some("ControlFlow"), [value, ..]) => format!("ControlFlow<{}, !>", self.tn(*value)),
            _ => self.tn(value),
        };
        let label = match (kind_of_result, kind_of_value) {
            (Some("Result"), Some("Option")) => {
                format!("use `.ok_or(...)?` to provide an error compatible with `{own}`")
            }
            (Some("Option"), Some("Result")) => {
                format!("use `.ok()?` if you want to discard the `{left}` error information")
            }
            (Some(_), _) => format!("this `?` produces `{left}`, which is incompatible with `{own}`"),
            _ => format!("cannot use the `?` operator in {context} that returns `{own}`"),
        };
        let mut e = e.label(label);
        let of_head = match kind_of_result {
            Some("Option") => "this function returns an `Option`",
            Some("Result") => "this function returns a `Result`",
            Some(_) => "this function returns a `ControlFlow`",
            None => "this function should return `Result` or `Option` to accept `?`",
        };
        // What begins an `async` block or a `try` block is not marked.
        let is_block = context.ends_with(" block");
        let around = unless_wrong(|| Around::of(g, tk)).unwrap_or(Around::Nothing);
        if let Some(head) = around.head(g, of_head).filter(|_| !is_block) {
            e = e.beside(head.tok, head.extent, head.label);
        }
        if (kind_of_result, kind_of_value) == (Some("ControlFlow"), Some("ControlFlow")) {
            let text = "unlike `Result`, there's no `From`-conversion performed for `ControlFlow`";
            e = e.remark(Remark { level: "note", text: text.into(), ..Remark::default() });
        }
        // What an impl of a trait returns is not for it to say.
        if let Around::Fn(f) = around {
            let is_free = f.of_trait().is_none() && f.home.as_impl().is_none();
            let has_none = g.tok(g.behind_tree(f.sig)) != k::ARROW;
            if is_free && has_none && !f.asyn && !is_block && kind_of_value == Some("Result") {
                e = e.remark(with_result(g, f));
            }
        }
        e
    }
    /// `e`, about the error that a `?` cannot convert, with the places where that error comes from: what the calls
    /// before the `?` give, as far as it changes.
    #[cold]
    pub(crate) fn with_origins(&self, mut e: CompileError) -> CompileError {
        let (g, tok) = (self.g, e.tok);
        let Some(unmet) = e.more.as_ref().and_then(|more| more.unmet.clone()) else {
            return e;
        };
        if !converts(g, tok, unmet.tr) {
            return e;
        }
        let is_from = unmet.tr == g.lang_tr(La::CFROM);
        let error = if is_from {
            unmet.args[0].clone()
        } else {
            unmet.name.clone()
        };
        if let (false, [_, wanted]) = (is_from, &self.arguments_of(self.ret)[..]) {
            // `Box<dyn Error>: From<E>` where `E: Error`.
            let text = format!("required for `{}` to implement `From<{error}>`", self.tn(*wanted));
            e = e.remark(Remark { level: "note", text, ..Remark::default() });
        }
        // The error in what a call that ends at `close` gives.
        let given = |close: u32| {
            let ty = self.results.iter().rev().find(|x| x.0 == close)?.1;
            let args = self.arguments_of(ty);
            let is_result = self.adt_of(self.sh(ty)) == Some(self.g.lang_adt(La::RESULT));
            is_result.then(|| self.tn(args[1]))
        };
        let mut chain = vec![];
        let mut end = tok;
        loop {
            let error = if end == tok {
                Some(error.clone())
            } else {
                given(end - 1)
            };
            match method_before(g, end) {
                Some(name) => {
                    chain.push((name, end, error));
                    end = name - 1;
                }
                None => {
                    chain.push((crate::spans::primary_start(g, end), end, error));
                    break;
                }
            }
        }
        let mut before: Option<String> = None;
        for (start, end, error) in chain.into_iter().rev() {
            if let Some(error) = error.as_ref().filter(|error| before.as_ref() != Some(*error)) {
                let label = if is_from && end == tok {
                    format!("this can't be annotated with `?` because it has type `Result<_, {error}>`")
                } else {
                    format!("this has type `Result<_, {error}>`")
                };
                e = e.beside(start, Extent::UpTo(end), label);
            }
            before = error;
        }
        e
    }
}

/// The name of the method in the call that ends before `end`, `.name::<T>(..)`.
fn method_before(g: &G, end: u32) -> Option<u32> {
    if g.tok(end - 1).kind() != k::RP {
        return None;
    }
    let mut name = crate::attr::open_of(g, end - 1) - 1;
    if matches!(g.tok(name), k::GT | k::SHR) {
        name = crate::attr::start_of_arguments(g, name, 0)? - 2;
    }
    (g.tok(name).kind() == k::IDENT && g.tok(name - 1) == k::DOT).then_some(name)
}
