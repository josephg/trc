//! A call with too few or too many arguments: which are missing, which are too many, and what to change. As
//! `report_arg_errors` of rustc (MIT or Apache-2.0), for calls where the others fit in their order. Only for errors.
use super::*;
use crate::around::{Callee};
use crate::fail::{unless_wrong, Applicability, Edit, Remark};
use crate::marks::Extent;

/// What the call at `open` takes, as far as it is known while its arguments are read.
pub struct Taken {
    pub open: u32,
    pub params: Vec<Ty>,
}

/// An argument that is given: where, and of which type. None for one that is wrong itself.
struct Given {
    from: u32,
    to: u32,
    ty: Option<Ty>,
}

/// An argument that is given for one that is taken, by their numbers from 0.
#[derive(Clone, Copy)]
struct Pair {
    given: usize,
    taken: usize,
}

/// Pairs of what is given and what is taken that fit each other, in their order, and as many as possible.
fn pairs(given: usize, taken: usize, fits: impl Fn(Pair) -> bool) -> Vec<Pair> {
    // How many there are at most from the i-th and the j-th on.
    let mut most = vec![vec![0; taken + 1]; given + 1];
    for i in (0..given).rev() {
        for j in (0..taken).rev() {
            let with = if fits(Pair { given: i, taken: j }) {
                1 + most[i + 1][j + 1]
            } else {
                0
            };
            most[i][j] = with.max(most[i + 1][j]).max(most[i][j + 1]);
        }
    }
    let (mut i, mut j, mut pairs) = (0, 0, vec![]);
    while i < given && j < taken {
        let pair = Pair { given: i, taken: j };
        if fits(pair) && most[i][j] == 1 + most[i + 1][j + 1] {
            pairs.push(pair);
            (i, j) = (i + 1, j + 1);
        } else if most[i][j] == most[i][j + 1] {
            j += 1;
        } else {
            i += 1;
        }
    }
    pairs
}

/// "`A`, `B`, and `C`"
fn listed(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match &quoted[..] {
        [one] => one.clone(),
        [one, other] => format!("{one} and {other}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
        [] => String::new(),
    }
}

impl Fx<'_> {

    /// `e` says that the call at `open` has another number of arguments than it should.
    #[cold]
    pub(super) fn with_arguments(&mut self, e: CompileError, open: u32) -> CompileError {
        let Some(taken) = self.taken.take().filter(|taken| taken.open == open && open < crate::X0) else {
            return e;
        };
        let explained = guard(|| self.explained(&e, open, &taken.params));
        explained.ok().flatten().unwrap_or(e)
    }
    fn explained(&mut self, e: &CompileError, open: u32, params: &[Ty]) -> Option<CompileError> {
        let g = self.g;
        let close = open + g.tok(open).payload();
        let mut given = vec![];
        for from in crate::spans::list(g, open + 1, close) {
            self.p = from;
            let ty = unless_wrong(|| self.expr(Ty::NONE, ND)).map(|value| self.norm(value.ty(), false));
            given.push(Given { from, to: crate::recover::part_end(g, from, close), ty });
        }
        let params: Vec<Ty> = params.iter().map(|ty| self.norm(*ty, false)).collect();
        let fits = |pair: Pair| {
            let wanted = params[pair.taken];
            given[pair.given].ty.is_none_or(|ty| {
                let same = self.same(wanted, ty) != Answer::No;
                same || ty == t::NEVER || crate::conversions::coerces(&self.tn(wanted), &self.tn(ty))
            })
        };
        let pairs = pairs(given.len(), params.len(), fits);
        let missing: Vec<usize> = (0..params.len())
            .filter(|j| pairs.iter().all(|pair| pair.taken != *j))
            .collect();
        let extra: Vec<usize> = (0..given.len()).filter(|i| pairs.iter().all(|pair| pair.given != *i)).collect();
        // Neither: an argument is there that `#[cfg]` takes away.
        if missing.is_empty() == extra.is_empty() {
            return None;
        }
        let mut e = e.clone().unlabelled();
        let plural = if missing.len().max(extra.len()) > 1 { "s" } else { "" };
        let (text, mut way);
        if extra.is_empty() {
            // Before which one they are to stand.
            let next = pairs.iter().find(|pair| pair.taken > missing[0]).map(|pair| &given[pair.given]);
            let names: Vec<String> = missing.iter().map(|j| self.tn(params[*j])).collect();
            let label = match names.len() {
                1 => format!("argument #{} of type `{}` is missing", missing[0] + 1, names[0]),
                2 => format!("two arguments of type {} are missing", listed(&names)),
                3 => format!("three arguments of type {} are missing", listed(&names)),
                _ => "multiple arguments are missing".to_string(),
            };
            e = match next {
                Some(next) => e.beside(next.from, Extent::UpTo(next.to), label),
                None => e.beside(open, Extent::Group, label),
            };
            text = format!("provide the argument{plural}");
            way = missing_ones(&missing, &names, &pairs, &given, open);
        } else {
            for i in &extra {
                let ty = given[*i]
                    .ty
                    .filter(|ty| *ty != t::NEVER)
                    .map_or(String::new(), |ty| format!(" of type `{}`", self.found_name(given[*i].from, ty)));
                let nth = if given.len() == 1 {
                    String::new()
                } else {
                    format!(" #{}", i + 1)
                };
                let label = format!("unexpected argument{nth}{ty}");
                e = e.beside(given[*i].from, Extent::UpTo(given[*i].to), label);
            }
            text = format!("remove the extra argument{plural}");
            let without = |from: u32, to: u32| Edit { from, to, is_behind: false, with: String::new() };
            // The first ones go with the comma behind them, others with the one before them.
            let first_kept = (0..).zip(&extra).take_while(|(i, extra)| i == *extra).count();
            way = vec![];
            if first_kept != 0 {
                // The next token is written again, so that the space before it goes too.
                let kept = given.get(first_kept).map_or(close, |kept| kept.from);
                let (start, end) = crate::marks::stretch(g, kept, Extent::Token, "");
                let with = String::from_utf8_lossy(&g.src[start..end]).to_string();
                way.push(Edit { from: given[0].from, to: kept + 1, is_behind: false, with });
            }
            way.extend(extra[first_kept..].iter().map(|i| without(given[i - 1].to, given[*i].to)));
        }
        if let Some(definition) = Callee::of_call(g, open) {
            e = e.remark(definition.defined_here(g, &missing));
        }
        Some(e.remark(Remark {
            level: "help",
            text,
            ways: vec![way],
            applicability: Applicability::HasPlaceholders,
            ..Remark::default()
        }))
    }
    /// The name of the type of the value at `from`: a literal has a lifetime.
    fn found_name(&self, from: u32, ty: Ty) -> String {
        let name = self.tn(ty);
        if name == "&str" && self.g.tok(from).kind() == k::STR {
            return "&'static str".into();
        }
        name
    }
}

/// The changes that put `/* T */` where arguments are missing.
fn missing_ones(missing: &[usize], names: &[String], pairs: &[Pair], given: &[Given], open: u32) -> Vec<Edit> {
    let mut way: Vec<Edit> = vec![];
    for (j, name) in missing.iter().zip(names) {
        let written = format!("/* {name} */");
        let next = pairs.iter().find(|pair| pair.taken > *j).map(|pair| given[pair.given].from);
        let new = match (next, given.last()) {
            (Some(next), _) => Edit::before(next, format!("{written}, ")),
            (None, Some(last)) => Edit::behind(last.to - 1, format!(", {written}")),
            (None, None) => Edit::behind(open, written.clone()),
        };
        match way.last_mut().filter(|old| (old.from, old.to) == (new.from, new.to)) {
            Some(old) if given.is_empty() => old.with += &format!(", {written}"),
            Some(old) => old.with += &new.with,
            None => way.push(new),
        }
    }
    way
}

/// The type of the value at `from`, which a label calls `found`.
pub fn full_name<'a>(g: &G, from: u32, found: &'a str) -> &'a str {
    match found.trim_matches('`') {
        "integer" => "{integer}",
        "floating-point number" => "{float}",
        "&str" if g.tok(from).kind() == k::STR => "&'static str",
        found => found,
    }
}

