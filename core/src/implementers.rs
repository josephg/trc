//! Which types implement a trait: what rustc shows below the error that one does not. The choice, the
//! order and the words are those of rustc's `report_similar_impl_candidates` (MIT or Apache-2.0). Only for errors.
use crate::attr;
use crate::fail::{unless_wrong, Labelled, Remark, Unmet};
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::wording::{replace_params, with_names, PARAM};

/// Of so many impls each is shown where it is.
const SHOWN: usize = 4;
/// So many types are listed, and of more all but the last of these.
const LISTED: usize = 9;

/// So many tokens the head of an impl has at most before its trait.
const MOST: u32 = 1000;

/// How much the type of an impl is like the one that should implement the trait, but for references.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Likeness {
    Same,
    SameSort,
    Other,
}

/// An impl of the trait.
#[derive(PartialEq)]
struct Implementer {
    likeness: Likeness,
    /// The number of elements if it is an array.
    length: u64,
    me: String,
    /// `Trait<A>`
    of: String,
    /// All that the trait is given, also what it would be without that.
    args: Vec<String>,
    /// The first token, unless a `derive` has made it.
    head: Option<u32>,
}

/// Which types implement the trait instead.
#[cold]
pub fn remark(g: &G, unmet: &Unmet) -> Option<Remark> {
    let of = &g.traits[unmet.tr];
    if of.tok == 0 || of.auto || of.spec & 3 == 3 {
        return None;
    }
    if unmet.name.contains(PARAM) || unmet.args.iter().any(|arg| arg.contains(PARAM)) {
        return None;
    }
    let ids: Vec<TImplId> = g
        .all(&g.timpls)
        .filter(|i| g.timpls[*i].tr == unmet.tr && !g.timpls[*i].neg)
        .collect();
    if ids.is_empty() {
        let text = "this trait has no implementations, consider adding one".into();
        let mut head = of.tok;
        while g.tok(head) != kw(s::TRAIT) {
            head -= 1;
        }
        let place = Labelled { tok: attr::head_of(g, head), extent: Extent::Definition, label: String::new() };
        return Some(Remark { level: "help", text, places: vec![place], ..Remark::default() });
    }
    let wanted = Kind::of(g, unmet)?;
    let mut all: Vec<Implementer> = ids
        .iter()
        .filter_map(|i| unless_wrong(|| implementer(g, &g.timpls[*i], &wanted))?)
        .collect();
    let nearest = all.iter().map(|x| x.likeness).min()?;
    all.retain(|x| x.likeness == nearest);
    if nearest == Likeness::Other && is_well_known(g, of) {
        return None;
    }
    if nearest == Likeness::Other {
        all.iter_mut().for_each(|x| x.length = 0);
    }
    all.sort_by_cached_key(|x| (x.length, format!("<{} as {}>", x.me, x.of)));
    let is_reference = unmet.name.starts_with('&');
    if all.len() == 1 && nearest == Likeness::Same && is_reference {
        // What is meant is the type behind the reference.
        return None;
    }
    if !unmet.args.is_empty() && all.iter().any(|x| x.args == unmet.args) {
        all.retain(|x| x.args == unmet.args);
    }
    match all.len() {
        0 => None,
        1 => Some(with_requirements(g, unmet, of_one(g, unmet.tr, &all[0]))),
        _ => Some(of_several(g, unmet.tr, &all)),
    }
}

/// `remark` tells of the only impl for a type like that: if it asks for something that the type lacks, that is shown.
fn with_requirements(g: &G, unmet: &Unmet, mut remark: Remark) -> Remark {
    let Some(me) = unmet.me.filter(|me| !me.is_local()) else {
        return remark;
    };
    let ask = || crate::fx::with_kept(g, false, |fx| fx.requirements(unmet.tr, me));
    let lacking = unless_wrong(ask).unwrap_or_default();
    if !lacking.is_empty() {
        remark.text = remark
            .text
            .replacen("` is implemented for ", "` is conditionally implemented for ", 1);
        remark.places.extend(lacking);
    }
    remark
}

/// Where an impl that a macro of the library makes is written.
struct Made {
    /// The `impl` in the definition of the macro.
    head: u32,
    /// The call that is no part of another macro.
    call: u32,
}

impl Made {
    /// None if `head` is where that impl is.
    fn of(g: &G, head: u32) -> Option<Made> {
        let call = g.srcpos(head);
        (!g.own(head) && call != head).then(|| Made { head: g.text_of_any(head), call })
    }
}

/// Which macro has made the first of the impls that `remark` shows, where rustc shows their places.
#[cold]
pub fn origin(g: &G, remark: &Remark) -> Option<Remark> {
    let is_call = |place: &&Labelled| place.extent == Extent::Call;
    let call = remark.places.iter().find(is_call)?.tok;
    let name = crate::invocation::name_of_call(g, call)?;
    let hint = "in Nightly builds, run with -Z macro-backtrace for more info";
    let text = format!("this error originates in the macro `{name}` ({hint})");
    Some(Remark { level: "note", text, ..Remark::default() })
}

/// The same places, but of what a macro of the library has made that in its definition, and where it is called.
fn places_of(g: &G, tr: TraitId, mut places: Vec<Labelled>) -> Vec<Labelled> {
    let mut calls: Vec<u32> = vec![];
    for place in &mut places {
        if let Some(made) = Made::of(g, place.tok) {
            place.tok = made.head;
            // The call within another macro is not shown.
            if crate::invocation::is_written_in(g, made.head, made.call) && !calls.contains(&made.call) {
                calls.push(made.call);
            }
        }
    }
    // rustc shows the files in the order in which it has read them: that of the trait comes first.
    let file_of = |tok: u32| g.cut(tok).map(|cut| cut.file.s);
    let of_trait = file_of(g.traits[tr].tok);
    places.sort_by_key(|place| file_of(place.tok) != of_trait);
    places.extend(calls.into_iter().map(|tok| Labelled {
        tok,
        extent: Extent::Call,
        label: "in this macro invocation".into(),
    }));
    places
}

fn of_one(g: &G, tr: TraitId, one: &Implementer) -> Remark {
    let pointer = if one.me.starts_with("fn(") { "fn pointer " } else { "" };
    Remark {
        level: "help",
        text: format!("the trait `{}` is implemented for {pointer}`{}`", one.of, one.me),
        places: places_of(
            g,
            tr,
            one.head
                .map(|tok| Labelled { tok, extent: Extent::Definition, label: String::new() })
                .into_iter()
                .collect(),
        ),
        ..Remark::default()
    }
}

fn of_several(g: &G, tr: TraitId, all: &[Implementer]) -> Remark {
    let is_same = |name: fn(&Implementer) -> &str| all.iter().all(|x| name(x) == name(&all[0]));
    let (same_trait, same_type) = (is_same(|x| &x.of), is_same(|x| &x.me));
    let whole = whole_trait(g, tr);
    let mut text = if same_type {
        format!("`{}` implements trait `{whole}`", all[0].me)
    } else {
        format!("the following other types implement trait `{whole}`")
    };
    let told = |x: &Implementer, quote: &str| {
        if same_trait {
            format!("{quote}{}{quote}", x.me)
        } else if same_type {
            format!("{quote}{}{quote}", x.of)
        } else {
            format!("`{}` implements `{}`", x.me, x.of)
        }
    };
    if all.len() <= SHOWN {
        let place = |x: &Implementer| {
            let label = told(x, "`");
            x.head.map(|tok| Labelled { tok, extent: Extent::Definition, label })
        };
        let places = places_of(g, tr, all.iter().filter_map(place).collect());
        return Remark { level: "help", text, places, all_primary: true, ..Remark::default() };
    }
    text.push(':');
    let shown = if all.len() <= LISTED { all.len() } else { LISTED - 1 };
    for x in &all[..shown] {
        text += &format!("\n  {}", told(x, ""));
    }
    if shown < all.len() {
        text += &format!("\nand {} others", all.len() - shown);
    }
    Remark { level: "help", text, ..Remark::default() }
}

/// The trait with the names of its own parameters.
fn whole_trait(g: &G, tr: TraitId) -> String {
    let of = &g.traits[tr];
    let list = if of.gt != 0 { of.gt } else { of.lt } & !GC;
    let mut names = vec![];
    if list != 0 {
        for q in crate::spans::list(g, list + 1, g.skip_angles(list) - 1) {
            let q = if g.tok(q) == kw(s::CONST) { q + 1 } else { q };
            names.push(g.tok_text(g.tok(q)));
        }
    }
    format!("{}{}", g.name(of.name), crate::wording::listed(&names))
}

/// The names of the type and constant parameters of the `impl` at `head`.
fn params_of_impl(g: &G, head: u32) -> Vec<String> {
    if g.tok(head + 1) != k::LT {
        return vec![];
    }
    let params = crate::spans::list(g, head + 2, g.skip_angles(head + 1) - 1);
    let is_const = |q: u32| (g.tok(q) == kw(s::CONST)) as u32;
    let names = params.into_iter().map(|q| q + is_const(q));
    names
        .filter(|q| g.tok(*q).kind() == k::IDENT)
        .map(|q| g.tok_text(g.tok(q)).to_string())
        .collect()
}

/// Does rustc know trait `of` of its library by a name of its own? Then it is one that everybody knows.
fn is_well_known(g: &G, of: &Trait) -> bool {
    let word = (1..of.tok).rev().find(|q| g.tok(*q) == kw(s::TRAIT));
    let has = |name: &str| word.is_some_and(|word| attr::attr_of(g, word, name) != attr::head_of(g, word));
    !g.own(of.tok) && (has("lang") || has("rustc_diagnostic_item"))
}

impl G {
    /// An image of a library does not say it, but the place does: that is where the head of the type ends.
    pub fn is_made_by_derive(&self, im: &TImpl) -> bool {
        im.is_derived() || matches!(self.tok(im.tok).kind(), k::LC | k::LP | k::SEMI)
    }
}

fn implementer(g: &G, im: &TImpl, wanted: &Kind) -> Option<Implementer> {
    let args = g.trargs(im.tr, &im.args).to_vec();
    let me = args[0];
    let kind = Kind { ty: me, of: Sort::of(g, me) };
    if kind.of == Sort::Param || g.not_recommended(im) {
        return None;
    }
    let likeness = wanted.likeness(g, &kind);
    // A type that this program cannot name is not mentioned, but where it is like the one that is asked for.
    if likeness == Likeness::Other {
        let behind = kind.behind_pointers(g).0;
        if let Some(adt) = g.adt(behind).filter(|adt| !g.own(adt.tok)) {
            crate::importable::visible_path(g, adt.ty.def(), adt.name)?;
        }
    }
    let is_derived = g.is_made_by_derive(im);
    // One that a `derive` has made has none.
    let head = (im.tok.saturating_sub(MOST)..=im.tok)
        .rev()
        .find(|q| g.tok(*q) == kw(s::IMPL))
        .filter(|_| !is_derived);
    let params = head.map_or(vec![], |head| params_of_impl(g, head));
    let named = |ty: Ty| {
        let name = crate::typenames::telling(|| g.tyname(ty));
        if is_derived {
            return with_names(g, &name, im.tok);
        }
        replace_params(&name, |i| params.get(i).cloned().unwrap_or_else(|| "impl Trait".into()))
    };
    // rustc compares like types without their lifetimes, and names others as they are written.
    let written = (likeness == Likeness::Other && !is_derived).then(|| {
        let ty = crate::spans::self_type(g, im.tok);
        ty..g.skip_ty(ty)
    });
    let written = written.filter(|ty| ty.clone().any(|q| g.tok(q).kind() == k::LIFE));
    let name = written.map_or_else(|| named(me), |ty| crate::requires::as_written(g, ty.start, ty.end));
    let given = args[1..].iter().map(|arg| named(*arg)).collect();
    let others: Vec<String> = g.written_args(im.tr, me, &args[1..]).iter().map(|arg| named(*arg)).collect();
    let length = match name
        .strip_prefix('[')
        .and_then(|name| name.strip_suffix(']'))
        .and_then(|x| x.rsplit_once("; "))
    {
        Some((_, count)) => count.parse().unwrap_or(u64::MAX),
        None => 0,
    };
    let of = format!("{}{}", g.name(g.traits[im.tr].name), crate::wording::listed(&others));
    Some(Implementer {
        likeness,
        length,
        me: name,
        of,
        args: given,
        head: head.map(|head| attr::head_of(g, head)),
    })
}

/// A type as rustc compares it with others.
struct Kind {
    /// `NONE` if it is not known.
    ty: Ty,
    of: Sort,
}

#[derive(PartialEq, Clone, Copy)]
enum Sort {
    Bool,
    Char,
    Text,
    Number,
    Pointer,
    List,
    Fn,
    Dyn,
    Closure,
    Tuple,
    Param,
    Projection,
    Never,
    Adt(AdtId),
}

impl Sort {
    fn of(g: &G, ty: Ty) -> Sort {
        if mods(ty) != 0 {
            return Sort::Pointer;
        }
        match g.tys[ty] {
            Tk::Prim => match ty {
                t::BOOL => Sort::Bool,
                t::CHAR => Sort::Char,
                t::STR => Sort::Text,
                t::NEVER => Sort::Never,
                t::UNIT => Sort::Tuple,
                _ => Sort::Number,
            },
            Tk::Struct(adt) | Tk::Enum(adt) | Tk::App(adt, ..) => {
                if g.name(g.adts[adt].name) == "String" && adt < g.base.adts {
                    Sort::Text
                } else {
                    Sort::Adt(adt)
                }
            }
            Tk::Tuple(..) => Sort::Tuple,
            Tk::Array(..) | Tk::Slice(_) => Sort::List,
            Tk::Ptr(_) => Sort::Pointer,
            Tk::Param(_) | Tk::Val(..) => Sort::Param,
            Tk::Proj(..) => Sort::Projection,
            Tk::FnDef(..) | Tk::FnPtr(..) => Sort::Fn,
            Tk::Closure(..) => Sort::Closure,
            Tk::Dyn(..) => Sort::Dyn,
        }
    }
}

impl Kind {
    /// That of the type which should implement the trait. None if too little is known of it.
    fn of(g: &G, unmet: &Unmet) -> Option<Kind> {
        if let Some(ty) = unmet.me {
            return Some(Kind { ty, of: Sort::of(g, ty) });
        }
        let of = match unmet.name.as_str() {
            "{integer}" | "{float}" => Sort::Number,
            _ => return None,
        };
        Some(Kind { ty: Ty::NONE, of })
    }
    fn likeness(&self, g: &G, other: &Kind) -> Likeness {
        let ((a, sort), (b, other_sort)) = (self.behind_pointers(g), other.behind_pointers(g));
        if sort == Sort::Param || other_sort == Sort::Param {
            Likeness::Other
        } else if a != Ty::NONE && a == b {
            Likeness::Same
        } else if sort == other_sort {
            Likeness::SameSort
        } else {
            Likeness::Other
        }
    }
    fn behind_pointers(&self, g: &G) -> (Ty, Sort) {
        let mut ty = self.ty;
        while ty != Ty::NONE {
            ty = match g.kind(ty) {
                Tk::Ptr(of) => of,
                _ if mods(ty) != 0 => ty.base(),
                _ => return (ty, Sort::of(g, ty)),
            }
        }
        (Ty::NONE, self.of)
    }
}
