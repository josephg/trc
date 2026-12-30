//! What rustc tells of a `?` that cannot leave the fn it is in: the fn returns no `Result` or `Option`, or one with an
//! error that the one at hand does not become. The words are those of `FromResidual` in its library, and of
//! `try_conversion_context` (MIT or Apache-2.0). Only for errors.
use super::*;
use crate::around::{fn_around, own_adts};
use crate::fail::{unless_wrong, Labelled, Remark, Unmet};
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
}
