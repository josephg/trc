//! What rustc says of a method that a type does not have: whose method it is instead, which bounds keep it away, which
//! trait has one of that name, or what else may have been meant. The choice, the order and the words are those of
//! `rustc_hir_typeck::method::suggest` (MIT or Apache-2.0). Only made when an error is certain and the body is read
//! once more for it; see recover.rs and lenient.rs.
use super::unsatisfied::{AskedBy, Lack, Need};
use super::*;
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::marks::Extent;
use crate::similar::note;
use crate::{around, attr, importable, spans, stability, X0};

/// So deep fields within fields are looked at.
const DEEPEST_FIELD: usize = 4;

/// The traits whose methods nobody means by accident.
const SKIPPABLE: [&str; 5] = ["Clone", "Deref", "DerefMut", "Drop", "AsRef"];
/// The same for a method that a field has.
const NOT_OF_FIELDS: [&str; 7] = ["Clone", "Deref", "DerefMut", "AsRef", "AsMut", "Borrow", "BorrowMut"];

/// A call of a method that is not found.
pub(super) struct Missing {
    /// Where the name of the method is.
    pub tok: u32,
    pub name: u32,
    /// The type that it is called on, and what that leads to with `*`.
    pub ty: Ty,
    pub types: Vec<Ty>,
    /// The name of the type.
    pub of: String,
    /// Else it is `Type::name`.
    pub is_method: bool,
}

/// A call of a method, by the token of its name, and what it is on.
pub(super) struct Called {
    pub name: u32,
    pub on: Ty,
}

/// A type that `Self` may be, and the kind of reference to it that the method takes, or 0.
#[derive(Clone, Copy)]
pub(super) struct Way {
    pub me: Ty,
    pub by: u32,
}

/// A method that a type has.
struct Found {
    def: Def,
    /// How many `*` lead to the type that has it.
    steps: usize,
    /// `REF` or `MUTREF` if a reference to that is taken, else 0.
    by: u32,
    /// What it is called on in the end.
    receiver: Ty,
    /// The traits it may be of, none for one of the type itself.
    traits: Vec<TraitId>,
}

/// Which traits count when a method is looked for.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Here,
    All,
}

/// What is said, and what of the rest is not said for it.
struct Said {
    error: CompileError,
    /// There is something beside the place already.
    is_labelled: bool,
    /// There is a way to mend it.
    is_settled: bool,
}

fn help(text: impl Into<String>, edits: Vec<Edit>, applicability: Applicability) -> Remark {
    Remark {
        level: "help",
        text: text.into(),
        ways: vec![edits],
        applicability,
        ..Remark::default()
    }
}

/// `a, b or c`
fn either(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [before @ .., last] => format!("{} or {last}", before.join(", ")),
    }
}

/// The text of the tokens from `from` on up to `to`.
fn text_between(g: &G, from: u32, to: u32) -> String {
    let end = g.offset(to - 1) + g.text_len(to - 1);
    String::from_utf8_lossy(&g.src[g.offset(from)..end]).to_string()
}

/// The name of `ty`, with the names that its parameters have in these lists, that of an impl and that of its fn.
fn named_in(g: &G, lists: [u32; 2], ty: Ty) -> String {
    let text = g.tyname(ty);
    if !text.contains(crate::wording::PARAM) {
        return text;
    }
    let lists = lists.into_iter().filter(|list| *list & !GC != 0);
    let names: Vec<String> = lists
        .flat_map(|list| crate::wording::param_names(g, list))
        .filter(|name| !name.starts_with('\''))
        .collect();
    let named = |i: usize| names.get(i).cloned().unwrap_or("_".into());
    crate::wording::replace_params(&text, named)
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names.dedup();
    names
}

fn sorted_places(mut places: Vec<u32>) -> Vec<u32> {
    places.sort_unstable();
    places.dedup();
    places
}

/// Is there a trait that is asked for a type and for a reference to it, and another one?
fn is_condensed(needs: &[&Need]) -> bool {
    let of = |is_ref: bool| needs.iter().filter(move |need| need.is_ref == is_ref).map(|need| need.tr);
    let is_twice = of(true).any(|tr| of(false).any(|other| other == tr));
    is_twice && needs.iter().any(|need| need.tr != needs[0].tr)
}

impl Fx<'_> {
    /// The type of the field `f` of a value of type `ty`.
    #[cold]
    pub(super) fn type_of_field(&mut self, ty: Ty, f: u32) -> Ty {
        let (ty, t) = (self.sh(ty), self.g.fields[f as usize].ty);
        if !ty.is_local() {
            if !matches!(self.g.itself(ty), Some(Tk::App(..))) {
                return self.plain_ty(t);
            }
            if self.g.canon(ty) && !self.g.plain(ty) {
                return self.nz(t);
            }
        }
        let gv = self.app_args(ty);
        self.inst(t, gv)
    }
    /// `e` has no method `name`, which is called at `tk`.
    #[cold]
    pub(super) fn no_method(&mut self, e: E, name: u32, tk: u32) -> ! {
        let ty = self.sh(e.ty());
        let of = self.tn(ty);
        // What is not known may be what the type derefs to.
        let is_open = |a| self.derefs(&self.g.adts[a]);
        if of == "_" || crate::wording::names_unknown(&of) && self.adt_of(ty).is_some_and(is_open) {
            fail(tk, "type annotations needed");
        }
        // What is given to a macro is in the text.
        let written = self.g.srcpos(tk);
        let is_given = tk >= X0 && written < X0 && self.g.tok(written) == self.g.tok(tk);
        let tok = if is_given && self.g.tok(written - 1) == k::DOT {
            written
        } else {
            tk
        };
        let mut missing = Missing { tok, name, ty, types: vec![], of, is_method: true };
        missing.types = unless_wrong(|| self.steps(e)).unwrap_or_default();
        if self.explains() {
            missing.of = crate::typenames::telling(|| self.tn(ty));
            let explained = || crate::typenames::telling(|| self.why_missing(&missing));
            if let Some(error) = unless_wrong(explained) {
                error.raise();
            }
        }
        // The code is the same with and without the explanation.
        if let Some(error) = self.of_open_number(&missing) {
            error.raise();
        }
        if let Some(def) = self.private_method(&missing) {
            crate::wording::private_item(self.g, def, name, tk).raise();
        }
        self.not_found_in(&missing, false).raise()
    }
    /// The error with its first line and what stands beside the place. `is_applied`: with the arguments of the type.
    fn not_found_in(&mut self, missing: &Missing, is_applied: bool) -> CompileError {
        let kind = self.kind_in_message(missing.ty);
        let unapplied = (!is_applied).then(|| self.unapplied(missing.ty, missing.name)).flatten();
        let shown = unapplied.as_ref().unwrap_or(&missing.of);
        let name = self.g.name(missing.name);
        let msg = format!("no method named `{name}` found for {kind} `{shown}` in the current scope");
        CompileError::new(missing.tok, msg)
            .with_code(599)
            .label(format!("method not found in `{}`", missing.of))
    }
    pub(super) fn kind_in_message(&self, ty: Ty) -> &'static str {
        let known = self.norm(ty, false);
        if self.is_type_param(known) {
            return "type parameter";
        }
        self.prefix(known)
    }
    /// The error with all that is said of it.
    fn why_missing(&mut self, missing: &Missing) -> CompileError {
        let g = self.g;
        let name = g.name(missing.name);
        if let Some(error) = self.of_open_number(missing) {
            return error;
        }
        if let Some(def) = self.private_method(missing) {
            let error = crate::wording::private_item(g, def, missing.name, missing.tok);
            return self.in_what_it_wraps(missing, error);
        }
        let statics = self.static_methods(missing);
        if !statics.is_empty() {
            let error = self.not_found_in(missing, false);
            let error = self.with_shadowed(missing, error);
            let error = self.with_static(missing, &statics, error);
            let similar = (missing.tok < X0).then(|| self.similar_member(&missing.types, name, true));
            let error = match similar.flatten() {
                Some(meant) => error.remark(self.meant_member(missing.tok, meant, true)),
                None => error,
            };
            return self.marking_type(missing, &[], error);
        }
        let lacks = self.lacks(&missing.types, missing.name);
        let mut said = Said {
            error: self.not_found_in(missing, !lacks.is_empty()),
            is_labelled: false,
            is_settled: false,
        };
        said.error = self.with_shadowed(missing, said.error);
        said.error = self.behind_a_call(missing, said.error);
        said.error = self.behind_pointer(missing, said.error);
        if name == "count" && self.is_slice(missing) {
            said.error = self.with_len(missing, !lacks.is_empty(), said.error);
            said.is_labelled = true;
        } else if let Some(error) = self.on_option_of_value(missing) {
            return error;
        } else if let Some(error) = self.not_yet_iterator(missing, &lacks) {
            return error;
        } else if !lacks.is_empty() && !self.is_type_param(missing.ty) {
            said = self.with_bounds(missing, &lacks, said);
        }
        let similar = if missing.tok < X0 {
            self.similar_member(&missing.types, name, true)
        } else {
            None
        };
        let (is_field, mut error) = self.field_called(missing, said.error);
        let is_shown = !is_field && similar.is_none();
        if is_shown && !said.is_labelled && !lacks.is_empty() {
            let on = if missing.of.len() > 50 {
                String::new()
            } else {
                format!("on `{}` ", missing.of)
            };
            error = error.label(format!("method cannot be called {on}due to unsatisfied trait bounds"));
        } else if !is_shown && !is_field && !said.is_labelled {
            error = error.unlabelled();
        }
        if lacks.is_empty() {
            let elsewhere = is_shown.then(|| self.found_for(missing, "method")).flatten();
            error = match elsewhere {
                Some(text) => error.note(text),
                None => self.along_chain(missing, error),
            };
            error = self.on_field(missing, error);
        }
        if is_shown && lacks.is_empty() && name == "iter" && missing.tok < X0 {
            let below = self.without_references(missing.ty);
            if below == t::STR || self.library_name(below).as_deref() == Some("String") {
                let text = "because of the in-memory representation of `&str`, to obtain an `Iterator` over each of \
                            its codepoint use method `chars`";
                error = error.remark(crate::similar::replaced_for_sure(text, missing.tok, "chars"));
            }
        }
        error = self.in_what_it_wraps(missing, error);
        if !said.is_settled {
            error = self.with_trait(missing, !lacks.is_empty(), error);
        }
        if lacks.is_empty() {
            error = self.with_variant(missing, error);
        }
        let confused = self.confused(missing);
        if let Some(meant) = confused {
            let text = format!("you might have meant to use `{}`", g.name(meant));
            error = error.remark(crate::similar::replaced(&text, missing.tok, g.name(meant)));
        }
        if let Some(meant) = similar.filter(|meant| lacks.is_empty() && confused != Some(meant.name)) {
            error = error.remark(self.meant_member(missing.tok, meant, true));
        }
        let error = self.marking_type(missing, &lacks, error);
        self.at_writer(missing, error)
    }
    /// `error` is about what `write!` writes to: it is told there.
    fn at_writer(&self, missing: &Missing, mut error: CompileError) -> CompileError {
        let g = self.g;
        if g.name(missing.name) != "write_fmt" || missing.tok < X0 {
            return error;
        }
        let call = crate::invocation::call_around(g, g.srcpos(missing.tok));
        let is_write =
            crate::invocation::name_of_call(g, call).is_some_and(|name| matches!(&name[..], "write" | "writeln"));
        let open = (call..call + 8).find(|q| matches!(g.tok(*q).kind(), k::LP | k::LB | k::LC));
        let Some(open) = open.filter(|_| is_write && call < X0) else {
            return error;
        };
        let more = error.more.get_or_insert_default();
        let label = more.label.clone();
        more.beside.push(Labelled { tok: call, extent: Extent::Call, label });
        let text = "must implement `io::Write`, `fmt::Write`, or have a `write_fmt` method";
        let place = Labelled { tok: open + 1, extent: Extent::Expr, label: String::new() };
        more.remarks.insert(0, note(text.into(), vec![place]));
        let has_traits = |remark: &Remark| remark.text.starts_with("the following traits define");
        if !more.remarks.iter().any(has_traits) && error.msg.starts_with("no method named") {
            error.msg = format!("cannot write into `{}`", missing.of);
        }
        error.tok = open + 1;
        error.unlabelled().marking(Extent::Expr)
    }
    pub(super) fn is_type_param(&self, ty: Ty) -> bool {
        mods(ty) == 0 && ty.is_param()
    }
    pub(super) fn without_references(&self, ty: Ty) -> Ty {
        let mut ty = self.sh(ty);
        while mods(ty) != 0 && self.der(ty).0 <= MUTREF {
            ty = self.sh(self.der(ty).1);
        }
        ty
    }
    /// The type and what it leads to with `*`.
    fn types_behind(&mut self, ty: Ty) -> Vec<Ty> {
        let ty = self.sh(ty);
        if self.is_var(ty) || mods(ty) == 0 && self.lacking(ty) {
            return vec![ty];
        }
        let place = self.memlocal(ty);
        unless_wrong(|| self.steps(E::new(ty, L(place.p, 0)))).unwrap_or_default()
    }
    /// What a call of method `name` on something of the first of these types would be of.
    fn method_of(&mut self, types: &[Ty], name: u32, scope: Scope) -> Option<Found> {
        for (steps, ty) in types.iter().enumerate() {
            for by in [0, REF, MUTREF] {
                let (receiver, ways) = self.ways(*ty, by);
                let found = unless_wrong(|| self.method_by(&ways, name, scope)).flatten();
                if let Some((def, traits)) = found {
                    return Some(Found { def, steps, by, receiver, traits });
                }
            }
        }
        None
    }
    /// What a method is called on if `by` is taken of a `ty`, and the types that `Self` may be then, each with the
    /// kind of reference to it that the method takes.
    pub(super) fn ways(&mut self, ty: Ty, by: u32) -> (Ty, Vec<Way>) {
        let receiver = if by == 0 { ty } else { self.ptr_to(ty, by) };
        let mut ways = vec![Way { me: receiver, by: 0 }];
        if by != 0 {
            ways.insert(0, Way { me: ty, by });
        } else if mods(ty) != 0 && self.der(ty).0 <= MUTREF {
            let (kind, below) = self.der(ty);
            ways.push(Way { me: self.sh(below), by: kind });
        }
        (receiver, ways)
    }
    fn method_by(&mut self, ways: &[Way], name: u32, scope: Scope) -> Option<(Def, Vec<TraitId>)> {
        let g = self.g;
        for &Way { me, by } in ways {
            if self.has_inherent(me, name, by) {
                return Some((self.inherent(me, name)?, vec![]));
            }
        }
        let (mut first, mut traits) = (None, vec![]);
        for &Way { me, by } in ways {
            let mut named = self.named_here(name);
            while let Some((tr, def)) = named.next(g) {
                if !self.is_ordinary_method(def, by) || self.unstable(FnId::of(def)) {
                    continue;
                }
                let is_open = scope == Scope::Here && self.is_in_scope(tr)
                    || scope == Scope::All && importable::is_accessible(g, tr, self.module);
                if self.applies(tr, me, true) || is_open && self.has_member(me, def) {
                    first.get_or_insert(def);
                    if !traits.contains(&tr) {
                        traits.push(tr);
                    }
                }
            }
        }
        first.map(|def| (def, traits))
    }
    /// Has `def` a `self` that is `Self`, or a reference to it if `by` says so?
    pub(super) fn is_ordinary_method(&self, def: Def, by: u32) -> bool {
        let g = self.g;
        dk(def) == d::FN && {
            let f = &g.fns[FnId::of(def)];
            f.has_self && !g.odd_self(f) && g.by(f) == by
        }
    }
    /// What the impls of core for a type that is no struct or enum are entered under, if one has `name`.
    fn owner_of_builtin(&self, ty: Ty, name: u32) -> Option<Ty> {
        crate::wording::if_any(self.own_prim(ty, name))
    }
    /// Method `name` of the type itself.
    fn inherent(&mut self, ty: Ty, name: u32) -> Option<Def> {
        let adt = self.adt_of(ty).filter(|_| mods(ty) == 0).map(|a| self.g.adts[a].ty);
        let owner = adt.or_else(|| self.owner_of_builtin(ty, name))?;
        let mut def = self.assoc(owner, name);
        if dk(def) == d::CANDS {
            def = self.pick(def, ty, self.p);
        }
        (dk(def) == d::FN).then_some(def)
    }
    /// The fns `name` of all impls that are for the struct or enum `ty`, whatever its arguments.
    pub(super) fn inherent_all(&mut self, ty: Ty, name: u32) -> Vec<Def> {
        let g = self.g;
        let Some(a) = self.adt_of(ty).filter(|_| mods(ty) == 0) else {
            return self.inherent(ty, name).into_iter().collect();
        };
        let is_of = |def: Def| {
            let f = &g.fns[FnId::of(def)];
            f.home.is_own() && g.adt(f.self_ty).is_some_and(|adt| adt.ty == g.adts[a].ty)
        };
        let named = alike::members(g).iter().filter(|x| x.name == name && dk(x.def) == d::FN);
        named.map(|x| x.def).filter(|def| is_of(*def)).collect()
    }
    /// The name of a type of the library.
    fn library_name(&self, ty: Ty) -> Option<String> {
        let g = self.g;
        let of = &g.adts[self.adt_of(ty).filter(|_| mods(ty) == 0)?];
        g.in_lib(of.module).then(|| g.name(of.name).to_string())
    }
    /// "can't call method `pow` on ambiguous numeric type `{integer}`"
    fn of_open_number(&mut self, missing: &Missing) -> Option<CompileError> {
        let g = self.g;
        if mods(missing.ty) != 0 {
            return None;
        }
        let (like, numbers) = match self.lk_any(missing.ty) {
            Lt::IntVar => ("i32", [t::I32, t::U8]),
            Lt::FloatVar => ("f32", [t::F32, t::F64]),
            _ => return None,
        };
        let is_known = g.named(missing.name).next(g).is_some()
            || numbers
                .into_iter()
                .any(|number| self.owner_of_builtin(number, missing.name).is_some());
        if !is_known {
            return None;
        }
        let name = g.name(missing.name);
        let msg = format!("can't call method `{name}` on ambiguous numeric type `{}`", missing.of);
        let error = CompileError::new(missing.tok, msg).with_code(689).unlabelled();
        let value = missing.tok - 2;
        if missing.tok >= X0 || g.tok(missing.tok - 1) != k::DOT {
            return Some(error);
        }
        let applicability = Applicability::MaybeIncorrect;
        let is_path = matches!(g.tok(value - 1), k::DOT | k::PATH);
        if matches!(g.tok(value).kind(), k::INT | k::FLOAT) && !is_path {
            let text = format!("you must specify a concrete type for this numeric value, like `{like}`");
            let with = format!("{}_{like}", g.tok_text(g.tok(value)).trim_end_matches('.'));
            return Some(error.remark(crate::similar::replaced(&text, value, &with)));
        }
        let binding = (g.tok(value).kind() == k::IDENT && !is_path).then(|| self.binding_of(value));
        let Some(binding) = binding.flatten() else {
            return Some(error);
        };
        let text = format!("you must specify a type for this binding, like `{like}`");
        let before = g.tok(binding - 1);
        if before == kw(s::LET) || before == kw(s::MUT) && g.tok(binding - 2) == kw(s::LET) {
            let edit = if g.tok(binding + 1) == k::COLON {
                let to = (binding..).find(|q| matches!(g.tok(*q), k::EQ | k::SEMI))?;
                Edit { from: binding + 1, to, is_behind: false, with: format!(": {like}") }
            } else {
                Edit::behind(binding, format!(": {like}"))
            };
            return Some(error.remark(help(text, vec![edit], applicability)));
        }
        let is_reference = |q: &u32| matches!(g.tok(*q), k::AND | k::ANDAND);
        let first = (1..binding).rev().find(|q| !is_reference(q)).unwrap_or(binding - 1) + 1;
        if first < binding && matches!(g.tok(first - 1), k::OR | k::COMMA) {
            // `|&v|`
            let signs = text_between(g, first, binding);
            let edit = Edit::behind(binding, format!(": {signs}{like}"));
            let of_list = help("specify the type in the closure argument list", vec![edit], applicability);
            let label = "you must specify a type for this binding";
            return Some(error.beside(binding, Extent::Token, label).remark(of_list));
        }
        Some(error.beside(binding, Extent::Token, text))
    }
    /// Where the variable that is used at `tok` was bound.
    fn binding_of(&self, tok: u32) -> Option<u32> {
        let g = self.g;
        let begin = around::fn_around(g, tok)?.sig;
        let is_binding = |q: &u32| {
            let (before, behind) = (g.tok(*q - 1), g.tok(*q + 1));
            g.tok(*q) == g.tok(tok)
                && (matches!(before, k::OR | k::AND | k::ANDAND | k::COMMA)
                    || before.kind() == k::LP
                    || [kw(s::LET), kw(s::MUT), kw(s::FOR)].contains(&before))
                && (matches!(behind, k::EQ | k::COLON | k::OR | k::COMMA | k::SEMI)
                    || behind.kind() == k::RP
                    || behind == kw(s::IN))
        };
        (begin..tok).rev().find(is_binding)
    }
    /// The method of that name that cannot be seen from here.
    fn private_method(&mut self, missing: &Missing) -> Option<Def> {
        let g = self.g;
        for ty in &missing.types {
            for def in self.inherent_all(*ty, missing.name) {
                let f = &g.fns[FnId::of(def)];
                if f.has_self && !self.usable(def) && self.may_be(f.self_ty, *ty) {
                    return Some(def);
                }
            }
        }
        None
    }
    /// What has the name but no `self`: fns of impls, and those of traits.
    fn static_methods(&mut self, missing: &Missing) -> Vec<Def> {
        let g = self.g;
        let mut all = vec![];
        for ty in &missing.types {
            for def in self.inherent_all(*ty, missing.name) {
                if !g.fns[FnId::of(def)].has_self && !all.contains(&def) {
                    all.push(def);
                }
            }
        }
        let mut named = self.named_here(missing.name);
        while let Some((tr, def)) = named.next(g) {
            if dk(def) == d::FN && !g.fns[FnId::of(def)].has_self && self.is_in_scope(tr) {
                all.push(def);
            }
        }
        // Those of traits first.
        let path = |def: &Def| {
            let home = g.fns[FnId::of(*def)].home.as_trait();
            (home.is_none(), home.map(|tr| g.trimmed_path(mkdef(d::TRAIT, tr.bits()))))
        };
        all.sort_by_cached_key(path);
        all
    }
    /// `error`: what is called has no `self`.
    fn with_static(&mut self, missing: &Missing, all: &[Def], error: CompileError) -> CompileError {
        let g = self.g;
        let mut error = error.label("this is an associated function, not a method").note(
            "found the following associated functions; to be used as methods, functions must have a `self` parameter",
        );
        let origin = |def: Def| {
            let f = &g.fns[FnId::of(def)];
            match f.home.as_trait() {
                Some(tr) => format!("defined in the trait `{}`", g.trimmed_path(mkdef(d::TRAIT, tr.bits()))),
                None => {
                    let of = named_in(g, [f.igt, f.gt], f.self_ty);
                    format!("defined in an impl for the type `{of}`")
                }
            }
        };
        let limit = if all.len() == 5 { 5 } else { 4 };
        for (i, def) in all.iter().take(limit).enumerate() {
            let which = if all.len() == 1 {
                "the candidate".to_string()
            } else {
                format!("candidate #{}", i + 1)
            };
            let is_trait = g.fns[FnId::of(*def)].home.as_trait().is_some();
            let place = importable::place_of(g, *def, String::new());
            let place = place.filter(|place| is_trait || g.own(place.tok));
            error = error.remark(note(format!("{which} is {}", origin(*def)), place.into_iter().collect()));
            let of_trait = g.fns[FnId::of(*def)].home.as_trait().filter(|_| all.len() > 1);
            let edit = of_trait.and_then(|tr| {
                let me = self.tn(self.without_references(missing.ty));
                let path = format!("<{me} as {}>", g.trimmed_path(mkdef(d::TRAIT, tr.bits())));
                self.call_as_path(missing, *def, &path)
            });
            if let Some(edit) = edit {
                let text = format!("disambiguate the associated function for {which}");
                error = error.remark(help(text, vec![edit], Applicability::HasPlaceholders));
            }
        }
        if all.len() > limit {
            error = error.note(format!("and {} others", all.len() - limit));
        }
        let edit = match all {
            [only] => self.as_path(missing, *only),
            _ => None,
        };
        let text = "use associated function syntax instead";
        match edit {
            Some(edit) => error.remark(help(text, vec![edit], Applicability::MachineApplicable)),
            None => error,
        }
    }
    /// `x.f(a)` as `T::f(a)`, or `T::f(&x, a)` if the first parameter is a `&T`.
    fn as_path(&mut self, missing: &Missing, def: Def) -> Option<Edit> {
        let g = self.g;
        let f = &g.fns[FnId::of(def)];
        let of = if f.home.as_trait().is_some() {
            self.without_references(missing.ty)
        } else {
            let mut all = missing.types.iter().copied();
            all.find(|ty| mods(*ty) == 0 && self.may_be(f.self_ty, *ty))?
        };
        let name = self.tn(of);
        let path = match name.split_once('<') {
            Some((name, arguments)) if self.adt_of(of).is_some() => format!("{name}::<{arguments}"),
            _ if name.starts_with(['[', '(', '&', '*']) => format!("<{name}>"),
            _ => name,
        };
        self.call_as_path(missing, def, &path)
    }
    /// `x.f(a)` as the call of `path::f`.
    fn call_as_path(&self, missing: &Missing, def: Def, path: &str) -> Option<Edit> {
        let g = self.g;
        let f = &g.fns[FnId::of(def)];
        let open = spans::bracket_behind_path(g, missing.tok);
        if missing.tok >= X0 || g.tok(open).kind() != k::LP {
            return None;
        }
        let first = (f.params.len() != 0).then(|| g.list(f.params)[0]);
        let sign = first.and_then(|ty| {
            let (by, of) = if mods(ty) != 0 { g.deref(ty) } else { (0, ty) };
            let own = if f.home.as_trait().is_some() {
                t::PARAM0
            } else {
                f.self_ty
            };
            let sign = match by {
                REF => "&",
                MUTREF => "&mut ",
                _ => "",
            };
            (of == own).then_some(sign)
        });
        let (start, close) = (spans::primary_start(g, missing.tok - 1), open + g.tok(open).payload());
        let mut given = vec![];
        if let Some(sign) = sign {
            given.push(format!("{sign}{}", text_between(g, start, missing.tok - 1)));
        }
        if close > open + 1 {
            given.push(text_between(g, open + 1, close));
        }
        let with = format!("{path}::{}({})", g.name(missing.name), given.join(", "));
        Some(Edit { from: start, to: close + 1, is_behind: false, with })
    }
    fn is_slice(&self, missing: &Missing) -> bool {
        missing
            .types
            .iter()
            .any(|ty| mods(*ty) == 0 && matches!(self.lk_any(*ty), Lt::Slice(_) | Lt::Array(..)))
    }
    /// `error`: a slice has no `count`.
    fn with_len(&self, missing: &Missing, lacks: bool, error: CompileError) -> CompileError {
        let error = if lacks {
            error.label(format!("method cannot be called on `{}` due to unsatisfied trait bounds", missing.of))
        } else {
            error
        };
        error
            .beside(missing.tok, Extent::Token, "help: consider using `len` instead")
            .note(format!("`count` is defined on `Iterator`, which `{}` does not implement", missing.of))
    }
    /// `cloned` or `copied` of an `Option` that has no reference in it.
    fn on_option_of_value(&mut self, missing: &Missing) -> Option<CompileError> {
        let g = self.g;
        let name = g.name(missing.name);
        if !matches!(name, "cloned" | "copied") || self.library_name(missing.ty)? != "Option" {
            return None;
        }
        let within = self.within_option(missing.ty)?;
        let within = self.sh(within);
        if mods(within) != 0 && self.der(within).0 <= MUTREF || within.is_local() || self.is_type_param(within) {
            return None;
        }
        let error = self
            .not_found_in(missing, false)
            .label("this method is only available on `Option<&_>`");
        let open = spans::bracket_behind_path(g, missing.tok);
        if missing.tok >= X0 || g.tok(open).kind() != k::LP {
            return Some(error);
        }
        let end = open + g.tok(open).payload() + 1;
        let text = format!("help: consider removing the `.{name}()` call");
        Some(error.beside(missing.tok - 1, Extent::UpTo(end), text))
    }
    /// The type becomes an iterator with `into_iter`, and the method is one of iterators.
    fn not_yet_iterator(&mut self, missing: &Missing, lacks: &[Lack]) -> Option<CompileError> {
        let g = self.g;
        let is_iterator = |need: &Need| need.tr.is_some_and(|tr| g.name(g.traits[tr].name) == "Iterator");
        if !lacks.iter().any(|lack| is_iterator(&lack.need) && lack.need.me == missing.of) {
            return None;
        }
        let below = self.without_references(missing.ty);
        let is_kind = self.adt_of(below).is_some()
            || self.is_type_param(below)
            || matches!(self.lk_any(below), Lt::Slice(_) | Lt::Opq(..));
        if !is_kind || !self.applies(self.lang_tr(La::INTO_ITER), missing.ty, false) {
            return None;
        }
        let error = self
            .not_found_in(missing, true)
            .label(format!("`{}` is not an iterator", missing.of));
        if missing.tok >= X0 {
            return Some(error);
        }
        let Some(way) = self.way_to_iterate(missing) else {
            return Some(error);
        };
        let edit = Edit::before(missing.tok, format!("{way}()."));
        Some(error.remark(help(format!("call `.{way}()` first"), vec![edit], Applicability::MaybeIncorrect)))
    }
    /// The method that makes an iterator of the value: what is behind a reference cannot be moved out of it.
    fn way_to_iterate(&mut self, missing: &Missing) -> Option<&'static str> {
        let g = self.g;
        let end = missing.tok - 2;
        let start = spans::primary_start(g, missing.tok - 1);
        let is_word = |q: u32| g.tok(q).kind() == k::IDENT || g.tok(q) == kw(s::SELF);
        // `(*x)`, or `x.y` where `x` is a reference.
        let is_star = g.tok(start).kind() == k::LP && g.tok(start + 1) == k::STAR && g.tok(end).kind() == k::RP;
        let base = start + 2 * is_star as u32;
        let is_field = end > start && (start..end).all(|q| is_word(q) || g.tok(q) == k::DOT);
        if !is_word(base) || !(is_star || is_field) {
            return Some("into_iter");
        }
        let variable = self.scope[g.tok(base).payload() as usize];
        let ty = self
            .vars
            .get((variable as usize).checked_sub(1)?)
            .map(|value| self.sh(value.ty()))?;
        if mods(ty) == 0 {
            return Some("into_iter");
        }
        let ways: &[&'static str] = match self.der(ty).0 {
            REF => &["iter"],
            MUTREF => &["iter_mut", "iter"],
            _ => return None,
        };
        ways.iter().copied().find(|way| {
            let name = g.syms.find(way);
            name.is_some_and(|name| self.method_of(&missing.types, name, Scope::Here).is_some())
        })
    }
    /// The bounds that do not hold, and where they are asked for.
    fn with_bounds(&mut self, missing: &Missing, lacks: &[Lack], said: Said) -> Said {
        let g = self.g;
        let Said { mut error, mut is_labelled, mut is_settled } = said;
        // Those that impls of this program ask for are shown there, all of an impl together.
        let mut askers: Vec<AskedBy> = vec![];
        for lack in lacks {
            if let Some(asker) = lack.asker.filter(|asker| !askers.contains(asker)) {
                askers.push(asker);
            }
            if let Some(AskedBy::Impl(_)) = lack.asker {
                error = match lack.unsized_param {
                    Some(param) => error.remark(relaxed(g, param)),
                    None => error,
                };
            }
        }
        askers.sort_by_key(|asker| asker.place());
        for asker in &askers {
            let of_asker: Vec<&Lack> = lacks.iter().filter(|lack| lack.asker == Some(*asker)).collect();
            error = error.remark(self.asked_here(missing, *asker, &of_asker));
        }
        // The others are listed.
        let mut listed: Vec<String> = vec![];
        for lack in lacks.iter().filter(|lack| lack.asker.is_none()) {
            let text = match &lack.wanted {
                Some(wanted) => format!("`{}`\nwhich is required by `{}`", lack.need.text, wanted.text),
                None => format!("`{}`", lack.need.text),
            };
            if !listed.contains(&text) {
                listed.push(text);
            }
        }
        if let Some(remark) = self.restricted_params(missing, lacks) {
            is_settled = true;
            error = error.remark(remark);
        }
        let own: Vec<TraitId> = lacks
            .iter()
            .filter(|lack| lack.need.me == missing.of)
            .filter_map(|lack| lack.need.tr)
            .collect();
        let is_only = own.first().is_some_and(|first| {
            own.iter().all(|tr| tr == first) && lacks.iter().all(|lack| lack.need.tr == Some(*first))
        });
        let words = is_only.then(|| g.own_words_for(own[0], &missing.of)).flatten();
        let (kind, name) = (self.kind_in_message(missing.ty), g.name(missing.name));
        error.msg = match &words {
            Some((message, _)) => message.clone(),
            None => format!(
                "the method `{name}` exists for {kind} `{}`, but its trait bounds were not satisfied",
                missing.of
            ),
        };
        if let Some((_, label)) = words.filter(|words| !words.1.is_empty()) {
            error = error.label(label);
            is_labelled = true;
        }
        if !listed.is_empty() {
            error = error.note(format!("the following trait bounds were not satisfied:\n{}", listed.join("\n")));
        }
        let (remarks, is_derived) = self.derivable(lacks);
        for remark in remarks {
            error = error.remark(remark);
        }
        if askers.iter().any(|asker| matches!(asker, AskedBy::Derived { .. })) {
            error = error.help("consider manually implementing the trait to avoid undesired bounds");
        }
        Said { error, is_labelled, is_settled: is_settled || is_derived }
    }
    /// The note that shows the bounds of one impl that do not hold.
    fn asked_here(&self, missing: &Missing, asker: AskedBy, lacks: &[&Lack]) -> Remark {
        let g = self.g;
        let needs: Vec<&Need> = lacks.iter().map(|lack| &lack.need).collect();
        let texts = sorted(needs.iter().map(|need| format!("`{}`", need.text)).collect());
        let is_of_type = needs.iter().all(|need| need.below == missing.of && need.tr.is_some());
        let text = if is_of_type && is_condensed(&needs) && self.adt_of(missing.ty).is_some() {
            let traits: Vec<String> = needs.iter().filter_map(|need| need.tr).map(|tr| self.quoted_path(tr)).collect();
            let traits = match &sorted(traits)[..] {
                [first, second] => format!("{first} and {second}"),
                [before @ .., last] => format!("{}, and {last}", before.join(", ")),
                [] => String::new(),
            };
            format!("for `{}` to be available, `{}` must implement {traits}", g.name(missing.name), missing.of)
        } else if let [only] = &texts[..] {
            format!("trait bound {only} was not satisfied")
        } else {
            format!("the following trait bounds were not satisfied:\n{}", texts.join("\n"))
        };
        let bounds = sorted_places(lacks.iter().filter_map(|lack| lack.bound).collect());
        let primaries = bounds.len();
        let (extent, label) = match asker {
            AskedBy::Derived { tr, .. } => {
                (Extent::Token, format!("type parameter would need to implement `{}`", g.name(g.traits[tr].name)))
            }
            AskedBy::Impl(_) => (Extent::Type, "unsatisfied trait bound introduced here".to_string()),
        };
        // `Item = u8` within a bound.
        let extent_of = |tok: u32| {
            if g.tok(tok + 1) == k::EQ {
                Extent::UpTo(g.skip_ty(tok + 2))
            } else {
                extent
            }
        };
        let mut places: Vec<Labelled> = bounds
            .into_iter()
            .map(|tok| Labelled { tok, extent: extent_of(tok), label: label.clone() })
            .collect();
        match asker {
            AskedBy::Derived { call, .. } => places.push(Labelled {
                tok: call,
                extent: Extent::Token,
                label: "in this derive macro expansion".into(),
            }),
            AskedBy::Impl(head) => {
                let of_head = spans::trait_of_impl(g, head).into_iter().chain([spans::type_of_impl(g, head)]);
                places.extend(of_head.map(|tok| Labelled { tok, extent: Extent::Type, label: String::new() }));
            }
        }
        Remark { primaries, ..note(text, places) }
    }
    fn quoted_path(&self, tr: TraitId) -> String {
        format!("`{}`", self.g.trimmed_path(mkdef(d::TRAIT, tr.bits())))
    }
    /// Which of the traits could be derived, or where those are that could not; and whether there is one that can.
    fn derivable(&self, lacks: &[Lack]) -> (Vec<Remark>, bool) {
        let g = self.g;
        let (mut derives, mut others): (Vec<(String, u32, Vec<&str>)>, Vec<TraitId>) = (vec![], vec![]);
        for lack in lacks {
            let need = &lack.need;
            let (Some(tr), Some(adt)) = (need.tr, need.adt.map(|a| &g.adts[a])) else {
                continue;
            };
            if !g.own(adt.tok) || need.is_ref {
                continue;
            }
            let derived = attr::derived_with(g, tr);
            let is_union = adt.repr & attr::UNION != 0 && tr > CLONE;
            if derived.is_empty() || is_union || g.is_implemented(tr, adt) {
                others.push(tr);
                continue;
            }
            match derives.iter_mut().find(|of| of.0 == need.me) {
                Some(of) => of.2.extend(derived),
                None => derives.push((need.me.clone(), adt.tok, derived)),
            }
        }
        let mut remarks = vec![];
        others.sort_by_key(|tr| self.quoted_path(*tr));
        others.dedup();
        if !others.is_empty() {
            let mut names = String::new();
            for (i, tr) in others.iter().enumerate() {
                if i > 0 && others.len() > 2 {
                    names.push_str(", ");
                }
                if i > 0 && i == others.len() - 1 {
                    names.push_str(" and ");
                }
                names.push_str(&self.quoted_path(*tr));
            }
            let plural = if others.len() == 1 { "" } else { "s" };
            let place = |tr: &TraitId| importable::place_of(g, mkdef(d::TRAIT, tr.bits()), String::new());
            remarks.push(Remark {
                all_primary: true,
                ..note(
                    format!("the trait{plural} {names} must be implemented"),
                    others.iter().filter_map(place).collect(),
                )
            });
        }
        derives.sort();
        let is_derived = !derives.is_empty();
        for (me, tok, mut names) in derives {
            names.sort_unstable();
            names.dedup();
            let names = names.join(", ");
            let edit = Edit::before(attr::head_of(g, tok - 1), format!("#[derive({names})]\n"));
            let text = format!("consider annotating `{me}` with `#[derive({names})]`");
            remarks.push(help(text, vec![edit], Applicability::MaybeIncorrect));
        }
        (remarks, is_derived)
    }
    /// The bounds that parameters of the fn around would need.
    fn restricted_params(&self, missing: &Missing, lacks: &[Lack]) -> Option<Remark> {
        let g = self.g;
        if self.is_type_param(self.without_references(missing.ty)) || missing.tok >= X0 {
            return None;
        }
        let of_params: Vec<&Lack> = lacks.iter().filter(|lack| lack.need.is_param).collect();
        let bounds: Vec<String> = of_params
            .iter()
            .map(|lack| crate::wording::with_names(g, &lack.need.text, missing.tok))
            .collect();
        // Those of a fn that is no method, or else of the type that needs them.
        let f = around::fn_around(g, missing.tok).filter(|f| f.has_no_type() && f.gt != 0);
        let item = f.and_then(|f| around::name_of(g, f)).or_else(|| {
            let adt = of_params.first()?.wanted.as_ref()?.adt.map(|a| &g.adts[a])?;
            g.own(adt.tok).then(|| attr::name_at(g, adt))
        })?;
        if bounds.is_empty() {
            return None;
        }
        let bounds = sorted(bounds);
        let plural = if bounds.len() == 1 { "" } else { "s" };
        let text = format!("consider restricting the type parameter{plural} to satisfy the trait bound{plural}");
        let edit = crate::helps::with_where(g, item, &bounds.join(", "));
        Some(help(text, vec![edit], Applicability::MaybeIncorrect))
    }
    /// Is it a field that is called? Then what is said of that.
    fn field_called(&mut self, missing: &Missing, error: CompileError) -> (bool, CompileError) {
        let g = self.g;
        let found = missing.types.iter().find_map(|ty| {
            let of = self.adt_of(*ty).filter(|_| mods(*ty) == 0)?;
            let of = Some(&g.adts[of]).filter(|of| !of.is_enum())?;
            let mut fields = of.fields..of.fields + of.nfields;
            let field = fields.find(|i| g.fields[*i as usize].name == missing.name)?;
            Some((*ty, field))
        });
        let Some((ty, field)) = found else {
            return (false, error);
        };
        if !g.sees(g.fields[field as usize].vis & !LEAK, self.module) {
            return (true, error.label("private field, not a method"));
        }
        let error = error.label("field, not a method");
        let of_field = self.type_of_field(ty, field);
        let what = self.kind_of_callable(of_field);
        if missing.tok >= X0 {
            return (true, error);
        }
        if let Some(what) = what {
            let text = format!(
                "to call the {what} stored in `{}`, surround the field access with parentheses",
                g.name(missing.name)
            );
            let start = spans::primary_start(g, missing.tok - 1);
            let edits = vec![Edit::before(start, "("), Edit::behind(missing.tok, ")")];
            return (true, error.remark(help(text, edits, Applicability::MachineApplicable)));
        }
        let open = spans::bracket_behind_path(g, missing.tok);
        (
            true,
            error.beside(missing.tok + 1, Extent::UpTo(open + g.tok(open).payload() + 1), "help: remove the arguments"),
        )
    }
    /// What it is that can be called, if something of this type or what it derefs to can.
    fn kind_of_callable(&mut self, ty: Ty) -> Option<&'static str> {
        let types = self.types_behind(ty);
        types
            .into_iter()
            .filter(|ty| mods(*ty) == 0 && self.adt_of(*ty).is_none())
            .collect::<Vec<_>>()
            .into_iter()
            .find_map(|ty| {
                self.callable(ty)?;
                Some(match self.lk_any(ty) {
                    _ if self.is_type_param(ty) => "type parameter",
                    Lt::FnDef(..) => "function",
                    Lt::FnPtr(..) => "function pointer",
                    Lt::Dyn(..) => "trait object",
                    Lt::Opq(..) => "opaque type",
                    _ if !ty.is_local() => match self.g.tys[ty] {
                        Tk::FnPtr(..) => "function pointer",
                        Tk::FnDef(..) => "function",
                        Tk::Dyn(..) => "trait object",
                        Tk::Proj(..) => "opaque type",
                        _ => "closure",
                    },
                    _ => "closure",
                })
            })
    }
    /// Other arguments of the type have that method.
    pub(super) fn found_for(&mut self, missing: &Missing, kind: &str) -> Option<String> {
        let g = self.g;
        let own = self.norm(missing.ty, false);
        let mut all = vec![];
        for def in self.inherent_all(missing.ty, missing.name) {
            let f = &g.fns[FnId::of(def)];
            if f.has_self == missing.is_method && f.self_ty != own {
                all.push(named_in(g, [f.igt, f.gt], f.self_ty));
            }
        }
        let adt = self.adt_of(missing.ty).filter(|_| mods(missing.ty) == 0);
        let adt = adt.map(|a| g.adts[a].ty).filter(|_| !missing.is_method);
        let named = alike::members(g)
            .iter()
            .filter(|x| x.name == missing.name && dk(x.def) == d::CONST);
        for c in named.map(|x| &g.consts[ConstId::of(x.def)]) {
            if adt.is_some() && c.home.is_own() && g.adt(c.self_ty).map(|of| of.ty) == adt {
                all.push(named_in(g, [c.igt, 0], c.self_ty));
            }
        }
        let all = sorted(all);
        if let [only] = &all[..] {
            return Some(format!("the {kind} was found for `{only}`"));
        }
        if all.is_empty() {
            return None;
        }
        let limit = if all.len() == 5 { 5 } else { 4 };
        let shown: Vec<String> = all.iter().take(limit).map(|of| format!("- `{of}`")).collect();
        let more = if all.len() > limit {
            format!("\nand {} more types", all.len() - limit)
        } else {
            String::new()
        };
        Some(format!("the {kind} was found for\n{}{more}", shown.join("\n")))
    }
    /// The value is what other methods gave: what one of them was called on may have the method.
    fn along_chain(&mut self, missing: &Missing, mut error: CompileError) -> CompileError {
        let g = self.g;
        if missing.tok >= X0 {
            return error;
        }
        let name = g.name(missing.name);
        let mut having: Vec<String> = vec![];
        // The value ends before this `.`.
        let mut dot = missing.tok - 1;
        while let Some(call) = method_before(g, dot) {
            if let Some(of) = having.pop() {
                error = error.beside(call, Extent::UpTo(dot), format!("method `{name}` is available on `{of}`"));
            }
            let Some(receiver) = self.received(call) else {
                return error;
            };
            let count = self.candidates_on(receiver, missing.name);
            having.extend((0..count).map(|_| self.tn(receiver)));
            dot = call - 1;
        }
        match having.pop() {
            Some(of) => {
                let label = format!("method `{name}` is available on `{of}`");
                error.beside(spans::primary_start(g, dot), Extent::UpTo(dot), label)
            }
            None => error,
        }
    }
    /// What the method whose name is at `call` was called on, with the references that were taken for it.
    fn received(&mut self, call: u32) -> Option<Ty> {
        let ty = self.calls_told.iter().rev().find(|known| known.name == call)?.on;
        let types = self.types_behind(ty);
        let found = self.method_of(&types, self.g.tok(call).payload(), Scope::Here)?;
        Some(found.receiver)
    }
    /// How many impls have a method `name`, of all that are looked at for a value of type `ty`: whether they are for
    /// its arguments is not asked.
    fn candidates_on(&mut self, ty: Ty, name: u32) -> usize {
        let g = self.g;
        let mut count = 0;
        for ty in self.types_behind(ty) {
            let own = self.inherent_all(ty, name);
            count += own
                .iter()
                .filter(|def| g.fns[FnId::of(**def)].has_self && self.usable(**def))
                .count();
            if own.is_empty() && self.adt_of(ty).is_none() && self.owner_of_builtin(ty, name).is_some() {
                count += 1;
            }
        }
        count
    }
    /// The proposals to call the method on a field.
    fn on_field(&mut self, missing: &Missing, mut error: CompileError) -> CompileError {
        if missing.tok >= X0 {
            return error;
        }
        for ty in &missing.types {
            let Some(fields) = unless_wrong(|| self.open_fields(*ty)).flatten() else {
                continue;
            };
            let mut ways = vec![];
            for (field, ty) in fields.into_iter().take(100) {
                ways.extend(self.way_to_method(ty, &field, missing.name, 1));
            }
            ways.sort();
            if ways.is_empty() {
                continue;
            }
            let (some, have) = if ways.len() > 1 {
                ("some", "have")
            } else {
                ("one", "has")
            };
            let edit = |way: &String| vec![Edit::before(missing.tok, format!("{way}."))];
            error = error.remark(Remark {
                level: "help",
                text: format!("{some} of the expressions' fields {have} a method of the same name"),
                ways: ways.iter().map(edit).collect(),
                applicability: Applicability::MaybeIncorrect,
                ..Remark::default()
            });
        }
        error
    }
    /// `field`, which is of type `ty`, or the way from there to one within it that has method `name`.
    fn way_to_method(&mut self, ty: Ty, field: &str, name: u32, depth: usize) -> Option<String> {
        let g = self.g;
        let types = self.types_behind(ty);
        if let Some(found) = self.method_of(&types, name, Scope::Here) {
            let is_meant = |tr: &TraitId| !NOT_OF_FIELDS.contains(&g.name(g.traits[*tr].name));
            if found.traits.len() < 2 && found.traits.iter().all(is_meant) {
                return Some(field.to_string());
            }
        }
        if depth == DEEPEST_FIELD {
            return None;
        }
        for ty in types {
            let fields = unless_wrong(|| self.open_fields(ty)).flatten().unwrap_or_default();
            for (inner, ty) in fields.into_iter().take(100) {
                if let Some(way) = self.way_to_method(ty, &inner, name, depth + 1) {
                    return Some(format!("{field}.{way}"));
                }
            }
        }
        None
    }
    /// The type is an enum with a value of a type that has the method, or something like a `RefCell` around it.
    fn in_what_it_wraps(&mut self, missing: &Missing, error: CompileError) -> CompileError {
        let g = self.g;
        let Some(of) = self.adt_of(missing.ty).filter(|_| mods(missing.ty) == 0) else {
            return error;
        };
        let (of, library) = (&g.adts[of], self.library_name(missing.ty));
        let library = library.as_deref().unwrap_or("");
        let behind = |with: &str| vec![Edit::behind(missing.tok - 2, with)];
        let exists = |found: &Found, on: &str| {
            let text = format!("the method `{}` exists on the type `{on}`", g.name(missing.name));
            note(text, importable::place_of(g, found.def, String::new()).into_iter().collect())
        };
        if of.is_enum() {
            let mut having = vec![];
            for variant in &g.variants.slice(of.variants as usize, of.nvariants as usize).to_vec() {
                if variant.nfields != 1 {
                    continue;
                }
                let ty = self.type_of_field(missing.ty, variant.fields);
                let types = self.types_behind(ty);
                having.extend(self.method_of(&types, missing.name, Scope::Here).map(|found| (ty, found)));
            }
            let [(ty, found)] = &having[..] else {
                return error;
            };
            let on = self.tn(*ty);
            let error = error.remark(exists(found, &on));
            let (value, other) = match library {
                "Result" if !self.cmode => ("Result", "a `Result::Err`"),
                "Option" => ("Option", "an `Option::None`"),
                _ => return error,
            };
            if missing.tok >= X0 {
                return error;
            }
            let returned = crate::wording::if_any(self.sh(self.ret));
            let is_returned = returned.and_then(|ty| self.library_name(ty)).as_deref() == Some(value);
            return error.remark(if is_returned {
                let text = format!(
                    "use the `?` operator to extract the `{on}` value, propagating {other} value to the caller"
                );
                help(text, behind("?"), Applicability::MachineApplicable)
            } else {
                let text = format!(
                    "consider using `{value}::expect` to unwrap the `{on}` value, panicking if the value is {other}"
                );
                help(text, behind(".expect(\"REASON\")"), Applicability::HasPlaceholders)
            });
        }
        if !["LocalKey", "MaybeUninit", "RefCell", "Mutex", "RwLock"].contains(&library) {
            return error;
        }
        let Lt::App(_, arguments) = self.lk(missing.ty) else {
            return error;
        };
        let ty = self.telem(arguments, 0);
        let types = self.types_behind(ty);
        let Some(found) = self.method_of(&types, missing.name, Scope::Here) else {
            return error;
        };
        let on = self.tn(ty);
        let waits = "blocking the current thread until it can be acquired";
        let (with, does, what) = match (library, found.by) {
            ("LocalKey", _) => {
                return error
                    .help("use `with` or `try_with` to access thread local storage")
                    .remark(exists(&found, &on));
            }
            ("MaybeUninit", _) => {
                let text = format!(
                    "if this `{}` has been initialized, use one of the `assume_init` methods to access the inner value",
                    missing.of
                );
                return error.help(text).remark(exists(&found, &on));
            }
            ("Mutex", _) => (".lock().unwrap()", "borrow", waits),
            ("RefCell", REF) => (".borrow()", "borrow", "panicking if a mutable borrow exists"),
            ("RefCell", MUTREF) => (".borrow_mut()", "mutably borrow", "panicking if any borrows exist"),
            ("RwLock", REF) => (".read().unwrap()", "borrow", waits),
            ("RwLock", MUTREF) => (".write().unwrap()", "mutably borrow", waits),
            _ => return error,
        };
        let error = error.remark(exists(&found, &on));
        if missing.tok >= X0 {
            return error;
        }
        let text = format!("use `{with}` to {does} the `{on}`, {what}");
        error.remark(help(text, behind(with), Applicability::MaybeIncorrect))
    }
    /// The method would be there for a reference, where there is a raw pointer.
    fn behind_pointer(&mut self, missing: &Missing, error: CompileError) -> CompileError {
        let g = self.g;
        if mods(missing.ty) == 0 || self.der(missing.ty).0 <= MUTREF {
            return error;
        }
        let (kind, below) = self.der(missing.ty);
        let is_mutable = kind == MPTR;
        let reference = self.ptr_to(below, if is_mutable { MUTREF } else { REF });
        let types = self.types_behind(reference);
        let Some(found) = self.method_of(&types, missing.name, Scope::Here) else {
            return error;
        };
        if mods(found.receiver) == 0 {
            return error;
        }
        let method = match self.der(found.receiver).0 {
            REF => "as_ref",
            MUTREF if is_mutable => "as_mut",
            _ => return error,
        };
        let anchor = if is_mutable && method == "as_ref" {
            "as_ref-1"
        } else {
            method
        };
        let pointer = if is_mutable { "*mut" } else { "*const" };
        let text = format!("the method `{}` exists on the type `{}`", g.name(missing.name), self.tn(found.receiver));
        let place = importable::place_of(g, found.def, String::new());
        error
            .remark(note(text, place.into_iter().collect()))
            .note(format!(
                "you might want to use the unsafe method `<{pointer} T>::{method}` to get an optional reference to the \
                 value behind the pointer"
            ))
            .note(format!(
                "read the documentation for `<{pointer} T>::{method}` and ensure you satisfy its safety preconditions \
                 before calling it to avoid undefined behavior: \
                 https://doc.rust-lang.org/std/primitive.pointer.html#method.{anchor}"
            ))
    }
    /// A trait has that method: one that is not in scope, or one that the type could implement.
    pub(super) fn with_trait(&mut self, missing: &Missing, lacks: bool, mut error: CompileError) -> CompileError {
        let g = self.g;
        let mut is_wrapped = false;
        if missing.is_method && !lacks {
            (is_wrapped, error) = self.available_for(missing, error);
        }
        let outside = self.method_of(&missing.types, missing.name, Scope::All);
        let outside = outside.map_or(vec![], |found| found.traits);
        if !outside.is_empty() && missing.is_method {
            error = error.help("items from traits can only be used if the trait is in scope");
            for remark in importable::to_import(g, &outside, g.name(missing.name), missing.tok) {
                error = error.remark(remark);
            }
            return error;
        }
        let (candidates, odd) = self.traits_with(missing);
        for tok in odd {
            let label = "the method might not be found because of this arbitrary self type";
            error = error.beside(tok, Extent::Type, label);
        }
        if is_wrapped || candidates.is_empty() {
            return error;
        }
        let below = if mods(missing.ty) != 0 && self.der(missing.ty).0 <= MUTREF {
            self.sh(self.der(missing.ty).1)
        } else {
            missing.ty
        };
        let param = self
            .is_type_param(below)
            .then(|| crate::wording::with_names(g, &self.tn(below), missing.tok));
        error = error.help(if param.is_some() {
            "items from traits can only be used if the type parameter is bounded by the trait"
        } else {
            "items from traits can only be used if the trait is implemented and in scope"
        });
        let name = g.name(missing.name);
        let message = |action: &str| {
            let (define, one) = if candidates.len() == 1 {
                ("trait defines", "it")
            } else {
                ("traits define", "one of them")
            };
            format!("the following {define} an item `{name}`, perhaps you need to {action} {one}:")
        };
        if candidates.len() > 1 {
            let below = self.without_references(missing.ty);
            let kind = match self.kind_in_message(below) {
                kind @ ("type parameter" | "struct" | "enum" | "union") => kind,
                _ => "type",
            };
            error.msg = format!("no method named `{name}` found for {kind} `{}` in the current scope", missing.of);
        }
        if let Some(param) = &param {
            if candidates.iter().any(|tr| self.says((*tr).into(), below)) {
                return error;
            }
            let bounds: Vec<String> = candidates.iter().map(|tr| self.bound_with_holes(*tr)).collect();
            let found = if missing.tok < X0 {
                crate::helps::ways_to_bound(g, missing.tok, param, &bounds)
            } else {
                None
            };
            if let Some((action, ways)) = found {
                let has_holes = bounds.iter().any(|bound| bound.contains("/*"));
                return error.remark(Remark {
                    level: "help",
                    text: message(&action),
                    ways,
                    applicability: if has_holes {
                        Applicability::HasPlaceholders
                    } else {
                        Applicability::MaybeIncorrect
                    },
                    ..Remark::default()
                });
            }
        }
        let action = match &param {
            Some(param) => format!("restrict type parameter `{param}` with"),
            None => "implement".into(),
        };
        if let [only] = &candidates[..] {
            let of = &g.traits[*only];
            if g.own(of.tok) && param.is_none() && missing.types.iter().any(|ty| self.applies_anywhere(*only, *ty)) {
                for remark in importable::to_import(g, &candidates, name, missing.tok) {
                    error = error.remark(remark);
                }
                return error;
            }
            if g.own(of.tok) {
                let text =
                    format!("{} defines an item `{name}`, perhaps you need to {action} it", self.quoted_path(*only));
                let mut places: Vec<Labelled> = importable::place_of(g, mkdef(d::TRAIT, only.bits()), String::new())
                    .into_iter()
                    .collect();
                if let Some(def) = self.item_of_trait(*only, missing.name) {
                    let item = importable::place_of(g, def, String::new());
                    places.extend(item.map(|item| Labelled { extent: Extent::Line, ..item }));
                }
                return error.remark(note(text, places));
            }
        }
        let mut text = message(&action);
        for (i, tr) in candidates.iter().enumerate() {
            text += &format!("\ncandidate #{}: {}", i + 1, self.quoted_path(*tr));
        }
        error.note(text)
    }
    /// Does `ty` implement `tr`, in scope or not?
    pub(super) fn applies_anywhere(&mut self, tr: TraitId, ty: Ty) -> bool {
        if self.dynamic(ty) && mods(ty) == 0 && self.of_its_trait(tr, ty) || self.applies(tr, ty, true) {
            return true;
        }
        (self.implements_any(tr, ty) || self.has_blanket(tr, ty)) && self.has_impl(tr, ty) && self.keeps_bounds(tr, ty)
    }
    /// `Tr</* A */>` if the trait has parameters without a default.
    fn bound_with_holes(&self, tr: TraitId) -> String {
        let g = self.g;
        let path = g.trimmed_path(mkdef(d::TRAIT, tr.bits()));
        let gt = g.traits[tr].gt & !GC;
        if gt == 0 {
            return path;
        }
        let (needed, _) = crate::wording::takes(g, g.traits[tr].gt);
        let names = crate::wording::param_names(g, gt);
        let names: Vec<String> = names.into_iter().take(needed as usize).collect();
        if names.is_empty() {
            path
        } else {
            format!("{path}</* {} */>", names.join(", "))
        }
    }
    fn item_of_trait(&self, tr: TraitId, name: u32) -> Option<Def> {
        let g = self.g;
        let is_it = |x: &&alike::Member| {
            x.name == name
                && match dk(x.def) {
                    d::FN => g.fns[FnId::of(x.def)].home.as_trait() == Some(tr),
                    _ => g.consts[ConstId::of(x.def)].home.as_trait() == Some(tr),
                }
        };
        alike::members(g).iter().find(is_it).map(|x| x.def)
    }
    /// The traits with an item of that name which the type could implement, those of this crate first; and where such
    /// a method has a `self` of another type.
    fn traits_with(&mut self, missing: &Missing) -> (Vec<TraitId>, Vec<u32>) {
        let g = self.g;
        let is_own = |fx: &Self, ty: Ty| {
            fx.is_type_param(ty)
                || mods(ty) == 0
                    && (fx.adt_of(ty).is_some_and(|a| g.own(g.adts[a].tok))
                        || !ty.is_local()
                            && matches!(g.itself(ty), Some(Tk::Dyn(d, ..))
                                if g.shape(d).0.is_some_and(|tr| g.own(g.traits[tr].tok))))
        };
        let is_local = if missing.is_method {
            missing.types.iter().any(|ty| is_own(self, *ty))
        } else {
            is_own(self, missing.ty)
        };
        let (mut traits, mut odd): (Vec<TraitId>, Vec<u32>) = (vec![], vec![]);
        let named = alike::members(g).iter().filter(|x| x.name == missing.name);
        for alike::Member { def, .. } in named {
            let home = match dk(*def) {
                d::FN => g.fns[FnId::of(*def)].home,
                _ => g.consts[ConstId::of(*def)].home,
            };
            let Some(tr) = home.as_trait().filter(|tr| !traits.contains(tr)) else {
                continue;
            };
            let is_own = g.own(g.traits[tr].tok);
            let trait_def = mkdef(d::TRAIT, tr.bits());
            if !is_local && !is_own || g.is_auto(tr) || !is_own && stability::unstable_item(g, trait_def, missing.tok) {
                continue;
            }
            if is_own && dk(*def) == d::FN && g.fns[FnId::of(*def)].has_self && g.odd_self(&g.fns[FnId::of(*def)]) {
                odd.push(spans::sig_type(g, g.fns[FnId::of(*def)].sig, 0));
                continue;
            }
            if !is_own && importable::visible_path(g, trait_def, g.traits[tr].name).is_none() {
                continue;
            }
            traits.push(tr);
        }
        traits.sort_by_key(|tr| (!g.own(g.traits[*tr].tok), self.quoted_path(*tr)));
        (traits, odd)
    }
    /// The method is there for the type as it is, for a reference to it, or for a box around it. Is it the last?
    fn available_for(&mut self, missing: &Missing, error: CompileError) -> (bool, CompileError) {
        let g = self.g;
        let label = |of: &str| format!("the method is available for `{of}` here");
        for (by, sign) in [(0, ""), (MUTREF, "&mut "), (REF, "&")] {
            let ty = if by == 0 {
                missing.ty
            } else {
                self.ptr_to(missing.ty, by)
            };
            let types = self.types_behind(ty);
            if let Some(found) = self.method_of(&types, missing.name, Scope::All) {
                if found.traits.len() > 1 {
                    break;
                }
                let of = found.traits.first().map_or("", |tr| g.name(g.traits[*tr].name));
                if SKIPPABLE.contains(&of) {
                    continue;
                }
                let at = around::name_of(g, &g.fns[FnId::of(found.def)]).filter(|_| found.steps == 0);
                return match at {
                    Some(at) => (false, error.beside(at, Extent::Token, label(&self.tn(ty)))),
                    None => (false, error),
                };
            }
            // `fn f(self: Box<Self>)`
            let named = alike::members(g).iter().filter(|x| x.name == missing.name);
            for def in named.map(|x| x.def).filter(|def| dk(*def) == d::FN) {
                let f = &g.fns[FnId::of(def)];
                let is_wrapped = f.has_self && g.odd_self(f) && f.home.as_trait().is_some();
                let own = is_wrapped.then(|| g.list(f.params)[0]);
                let Some(Tk::App(adt, first)) = own.filter(|ty| mods(*ty) == 0).map(|ty| g.tys[ty]) else {
                    continue;
                };
                let within = g.list(first)[0];
                let (kind, within) = if mods(within) != 0 {
                    g.deref(within)
                } else {
                    (0, within)
                };
                let of = g.name(g.adts[adt].name);
                let is_known = ["Box", "Pin", "Arc", "Rc"].contains(&of) && g.in_lib(g.adts[adt].module);
                let given = alike::arguments(g, missing.tok).map_or(0, |count| count + 1);
                if !is_known || within != t::PARAM0 || kind != by || f.params.len() as usize != given {
                    continue;
                }
                if !self.has_member(missing.ty, def) || missing.tok >= X0 {
                    continue;
                }
                let Some(at) = around::name_of(g, f) else {
                    continue;
                };
                if of == "Pin" && !self.may(self.lang_tr(La::UNPIN).into(), missing.ty, 0) {
                    return (true, error.remark(self.pin_first(missing, by)));
                }
                let edits = vec![
                    Edit::before(spans::primary_start(g, missing.tok - 1), format!("{of}::new({sign}")),
                    Edit::behind(missing.tok - 2, ")"),
                ];
                let text = "consider wrapping the receiver expression with the appropriate type";
                let error = error
                    .beside(at, Extent::Token, label(&format!("{of}<{}>", self.tn(ty))))
                    .remark(help(text, edits, Applicability::MaybeIncorrect));
                return (true, error);
            }
        }
        (false, error)
    }
    /// An earlier variable of that name has the method.
    fn with_shadowed(&mut self, missing: &Missing, error: CompileError) -> CompileError {
        let g = self.g;
        if missing.tok >= X0 || g.tok(missing.tok - 1) != k::DOT {
            return error;
        }
        let value = missing.tok - 2;
        let is_variable = g.tok(value).kind() == k::IDENT && !matches!(g.tok(value - 1), k::DOT | k::PATH);
        let binding = is_variable.then(|| self.binding_of(value)).flatten();
        let (Some(binding), Some(around)) = (binding, around::fn_around(g, missing.tok)) else {
            return error;
        };
        let word = g.tok(value);
        let is_let = |q: &u32| {
            g.tok(*q) == word
                && (g.tok(*q - 1) == kw(s::LET) || g.tok(*q - 1) == kw(s::MUT) && g.tok(*q - 2) == kw(s::LET))
                && matches!(g.tok(*q + 1), k::EQ | k::COLON)
        };
        let is_around = |q: &u32| {
            let open = around::opener(g, *q);
            open + g.tok(open).payload() > missing.tok
        };
        let earlier: Vec<u32> = (around.body()..binding).filter(is_let).filter(is_around).collect();
        // The variables that this one hides, in the order in which they were bound.
        let hidden = self.undo.iter().filter(|known| known.0 == word.payload());
        let mut hidden: Vec<usize> = hidden.filter_map(|known| (known.1 as usize).checked_sub(1)).collect();
        hidden.dedup();
        let types: Vec<Ty> = hidden.into_iter().map(|variable| self.vars[variable].ty()).collect();
        if types.len() != earlier.len() {
            return error;
        }
        let name = g.name(missing.name);
        for (tok, ty) in earlier.into_iter().zip(types) {
            let behind = self.types_behind(ty);
            if self.method_of(&behind, missing.name, Scope::Here).is_none() {
                continue;
            }
            let (variable, of) = (g.name(word.payload()), self.tn(ty));
            let tok = tok - (g.tok(tok - 1) == kw(s::MUT)) as u32;
            let first = Labelled {
                tok,
                extent: Extent::Pattern,
                label: format!("`{variable}` of type `{of}` that has method `{name}` defined earlier here"),
            };
            let is_mutable = g.tok(binding - 1) == kw(s::MUT);
            let second = Labelled {
                tok: binding - is_mutable as u32,
                extent: Extent::Pattern,
                label: format!("earlier `{variable}` shadowed here with type `{}`", missing.of),
            };
            let text = format!(
                "there's an earlier shadowed binding `{variable}` of type `{of}` that has method `{name}` available"
            );
            return error.remark(note(text, vec![first, second]));
        }
        error
    }
    /// What the value gives has the method: if it is called, or once a future is done.
    fn behind_a_call(&mut self, missing: &Missing, error: CompileError) -> CompileError {
        let g = self.g;
        if missing.tok >= X0 || g.tok(missing.tok - 1) != k::DOT {
            return error;
        }
        let start = spans::primary_start(g, missing.tok - 1);
        if let (Some(what), Some(of)) = (self.kind_of_callable(missing.ty), self.callable(missing.ty)) {
            let types = self.types_behind(of.2);
            if self.method_of(&types, missing.name, Scope::Here).is_some() {
                let what = match self.kind_in_message(missing.ty) {
                    "struct constructor" => "construct this tuple struct".to_string(),
                    "enum constructor" => "construct this tuple variant".to_string(),
                    _ => format!("call this {what}"),
                };
                let inputs: Vec<String> = match self.lk_any(of.1) {
                    Lt::Tuple(first) => (0..first.len())
                        .map(|i| format!("/* {} */", self.tn(self.telem(first, i))))
                        .collect(),
                    _ => vec![],
                };
                let given = if inputs.len() > 4 {
                    "/* ... */".to_string()
                } else {
                    inputs.join(", ")
                };
                let is_field = g.tok(missing.tok - 2).kind() == k::IDENT && g.tok(missing.tok - 3) == k::DOT;
                let edits = if is_field {
                    vec![Edit::before(start, "("), Edit::behind(missing.tok - 2, format!(")({given})"))]
                } else {
                    vec![Edit::behind(missing.tok - 2, format!("({given})"))]
                };
                let applicability = if inputs.is_empty() {
                    Applicability::MachineApplicable
                } else {
                    Applicability::HasPlaceholders
                };
                return error.remark(help(format!("use parentheses to {what}"), edits, applicability));
            }
        }
        if !self.applies_anywhere(self.lang_tr(La::FUTURE), missing.ty) {
            return error;
        }
        let output = g.traits[self.lang_tr(La::FUTURE)].t0;
        let Some(output) = self.try_proj(output, missing.ty, missing.tok) else {
            return error;
        };
        let types = self.types_behind(output);
        if self.method_of(&types, missing.name, Scope::Here).is_none() {
            return error;
        }
        let text = "consider `await`ing on the `Future` and calling the method on its `Output`";
        error.remark(help(text, vec![Edit::before(missing.tok, "await.")], Applicability::MaybeIncorrect))
    }
    /// The proposal to pin the value of the call, for a method that takes `Pin<&mut Self>`, or `Pin<&Self>`.
    fn pin_first(&self, missing: &Missing, by: u32) -> Remark {
        let g = self.g;
        let start = spans::primary_start(g, missing.tok - 1);
        let taken = if by == MUTREF { "as_mut" } else { "as_ref" };
        let offset = g.offset(start);
        let line = g.src[..offset].iter().rposition(|c| *c == b'\n').map_or(0, |at| at + 1);
        let indent: String = g.src[line..offset]
            .iter()
            .take_while(|c| c.is_ascii_whitespace())
            .map(|c| *c as char)
            .collect();
        let applicability = Applicability::MaybeIncorrect;
        let text = "consider pinning the expression";
        if g.tok(start - 1) == k::EQ {
            let is_let = |q: &u32| g.tok(*q) == kw(s::LET);
            let word = (1..start)
                .rev()
                .take_while(|q| !matches!(g.tok(*q).kind(), k::SEMI | k::LC | k::RC))
                .find(is_let);
            if let Some(word) = word {
                let value = text_between(g, start, missing.tok - 1);
                let edits = vec![
                    Edit::before(word, format!("let mut pinned = std::pin::pin!({value});\n{indent}")),
                    Edit {
                        from: start,
                        to: missing.tok - 1,
                        is_behind: false,
                        with: format!("pinned.{taken}()"),
                    },
                ];
                return help(text, edits, applicability);
            }
        } else if matches!(g.tok(start - 1).kind(), k::SEMI | k::LC | k::RC) {
            let edits = vec![
                Edit::before(start, "let mut pinned = std::pin::pin!("),
                Edit::behind(missing.tok - 2, format!(");\n{indent}pinned.{taken}()")),
            ];
            return help(text, edits, applicability);
        }
        let place = Labelled { tok: start, extent: Extent::UpTo(missing.tok - 1), label: String::new() };
        let text = "consider pinning the expression with `std::pin::pin!()` and assigning that to a new binding";
        Remark { level: "help", ..note(text.into(), vec![place]) }
    }
    /// An enum has a variant with a name like that.
    fn with_variant(&self, missing: &Missing, error: CompileError) -> CompileError {
        let g = self.g;
        let of = self.adt_of(missing.ty).filter(|_| mods(missing.ty) == 0).map(|a| &g.adts[a]);
        let Some(of) = of.filter(|of| of.is_enum() && missing.tok < X0) else {
            return error;
        };
        let variants = g.variants.slice(of.variants as usize, of.nvariants as usize);
        let names: Vec<&str> = variants.iter().map(|variant| g.name(variant.name)).collect();
        match crate::distance::best_match(&names, g.name(missing.name), None)
            .filter(|best| *best != g.name(missing.name))
        {
            Some(best) => {
                let remark = crate::similar::replaced("there is a variant with a similar name", missing.tok, best);
                error.remark(Remark { applicability: Applicability::HasPlaceholders, ..remark })
            }
            None => error,
        }
    }
    /// The method that the library says is often looked for under this name, if it takes as many arguments.
    fn confused(&mut self, missing: &Missing) -> Option<u32> {
        let g = self.g;
        let a = self.adt_of(missing.ty).filter(|_| mods(missing.ty) == 0)?;
        let given = alike::arguments(g, missing.tok).filter(|_| missing.tok < X0)?;
        let mut all = alike::other_names(g).get(g.name(missing.name))?.iter();
        let found = all.find(|x| {
            let f = &g.fns[FnId::of(x.def)];
            x.is_confusable
                && f.home.is_own()
                && f.has_self
                && g.adt(f.self_ty).is_some_and(|adt| adt.ty == g.adts[a].ty)
                && f.params.len() as usize == given + 1
        })?;
        Some(g.fns[FnId::of(found.def)].name)
    }
    /// `error` with a mark at the type, and at each of those that do not satisfy a bound.
    fn marking_type(&mut self, missing: &Missing, lacks: &[Lack], mut error: CompileError) -> CompileError {
        let g = self.g;
        let name = g.name(missing.name);
        let kind = self.kind_in_message(missing.ty);
        let own = if self.is_type_param(missing.ty) {
            around::declared_param(g, missing.tok, &crate::wording::with_names(g, &missing.of, missing.tok))
        } else {
            let adt = self.adt_of(missing.ty).filter(|_| mods(missing.ty) == 0);
            let place = adt.and_then(|a| importable::place_of(g, g.adts[a].ty.def(), String::new()));
            place.filter(|place| g.own(place.tok))
        };
        let own = own.map(|place| {
            if self.is_type_param(missing.ty) {
                place
            } else {
                Labelled { extent: Extent::Definition, ..place }
            }
        });
        let mut own_tok = own.as_ref().map(|place| place.tok);
        let mut marked: Vec<(Labelled, Vec<String>)> = vec![];
        let needs = |lack: &'_ Lack| {
            [Some(lack.need.clone()), lack.wanted.clone()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
        };
        if !self.is_type_param(missing.ty) {
            for need in lacks.iter().flat_map(needs) {
                let def = match (need.adt, need.object) {
                    (Some(a), _) => g.adts[a].ty.def(),
                    (None, Some(tr)) => mkdef(d::TRAIT, tr.bits()),
                    _ => continue,
                };
                if need.is_ref {
                    continue;
                }
                let Some(place) = importable::place_of(g, def, String::new()) else {
                    continue;
                };
                let text = format!("`{}`", if need.text.len() > 50 { &need.quiet } else { &need.text });
                match marked.iter_mut().find(|x| x.0.tok == place.tok) {
                    Some(x) => x.1.push(text),
                    None => marked.push((Labelled { extent: Extent::Definition, ..place }, vec![text])),
                }
            }
        }
        let of_type: Vec<&Need> = lacks
            .iter()
            .map(|lack| &lack.need)
            .filter(|need| need.below == missing.of && need.tr.is_some())
            .collect();
        for (place, texts) in marked {
            let texts = sorted(texts);
            let is_own = own_tok == Some(place.tok);
            let label = if is_own && is_condensed(&of_type) {
                let traits = sorted(
                    of_type
                        .iter()
                        .filter_map(|need| need.tr)
                        .map(|tr| self.quoted_path(tr))
                        .collect(),
                );
                format!(
                    "method `{name}` not found for this {kind} because `{}` doesn't implement {}",
                    missing.of,
                    either(&traits)
                )
            } else if texts.len() > 4 {
                format!("doesn't satisfy {} bounds", texts.len())
            } else if is_own {
                format!("method `{name}` not found for this {kind} because it doesn't satisfy {}", either(&texts))
            } else {
                format!("doesn't satisfy {}", either(&texts))
            };
            if is_own {
                own_tok = None;
            }
            error = error.beside(place.tok, place.extent, label);
        }
        match own.filter(|_| own_tok.is_some()) {
            Some(place) => {
                let label = format!("method `{name}` not found for this {kind}");
                error.beside(place.tok, place.extent, label)
            }
            None => error,
        }
    }
    /// `error`: a value that is an `is` should be a `want`. It comes from `.clone()` of a reference to a type that has
    /// no `Clone`: the reference was cloned.
    pub(super) fn with_cloned_reference(&self, want: Ty, is: Ty, error: CompileError) -> CompileError {
        let g = self.g;
        let behind = self.p;
        if !self.telling || !(4..X0).contains(&behind) || mods(is) == 0 || self.der(is).0 != REF {
            return error;
        }
        let word = behind - 3;
        let is_clone = g.tok(behind - 1).kind() == k::RP
            && g.tok(behind - 2).kind() == k::LP
            && g.tok(word).kind() == k::IDENT
            && g.name(g.tok(word).payload()) == "clone"
            && g.tok(word - 1) == k::DOT;
        let receiver = self
            .calls_told
            .iter()
            .rev()
            .find(|known| known.name == word)
            .map(|known| known.on);
        let is_same = |ty: Ty| self.norm(ty, false) == is;
        // The rest of a struct is compared with it otherwise, and nothing is said of that.
        let is_rest = || matches!(g.tok(spans::primary_start(g, word - 1) - 1), k::DOT2);
        if !is_clone || self.norm(self.der(is).1, false) != want || !receiver.is_some_and(is_same) || is_rest() {
            return error;
        }
        let (of, found) = (self.tn(want), self.tn(is));
        let place = Labelled {
            tok: spans::primary_start(g, word - 1),
            extent: Extent::UpTo(word - 1),
            label: String::new(),
        };
        let text = format!("`{of}` does not implement `Clone`, so `{found}` was cloned instead");
        let error = error.remark(note(text, vec![place]));
        if self.is_type_param(want) {
            return match crate::helps::restricting(g, word, &of, "Clone", "Clone") {
                Some(remark) => error.remark(remark),
                None => error,
            };
        }
        let adt = self.adt_of(want).map(|a| &g.adts[a]);
        match adt.filter(|adt| g.own(adt.tok) && !g.is_implemented(CLONE, adt)) {
            Some(adt) => {
                let edit = Edit::before(attr::head_of(g, adt.tok - 1), "#[derive(Clone)]\n");
                let text = format!("consider annotating `{of}` with `#[derive(Clone)]`");
                error.remark(help(text, vec![edit], Applicability::MaybeIncorrect))
            }
            None => error,
        }
    }
    /// `error`: `ty` has no fn with the name at `tok`, which is called. With those that make such a value.
    pub(super) fn with_makers(&mut self, ty: Ty, error: CompileError) -> CompileError {
        let g = self.g;
        let Some(a) = self.adt_of(ty).filter(|_| mods(ty) == 0) else {
            return error;
        };
        let own = g.adts[a].ty;
        let mut makers = vec![];
        for def in g.all(&g.fns).map(|i| i.def()) {
            let f = &g.fns[FnId::of(def)];
            // That of a tuple struct's constructor has no text and is no associated function.
            let is_fn = f.home.is_own() && !f.derived() && !f.has_self && !f.has_no_type();
            if !is_fn || g.adt(f.self_ty).is_none_or(|adt| adt.ty != own) || !self.usable(def) {
                continue;
            }
            let is_own = |of: Ty| mods(of) == 0 && g.adt(of).is_some_and(|adt| adt.ty == own);
            let within = match g.kind(f.ret) {
                Tk::App(adt, first) if mods(f.ret) == 0 && g.in_lib(g.adts[adt].module) => {
                    let name = g.name(g.adts[adt].name);
                    ["Option", "Result"].contains(&name).then(|| g.list(first)[0])
                }
                _ => None,
            };
            let is_maker = is_own(f.ret) || within.is_some_and(is_own);
            if is_maker && self.may_be(f.self_ty, ty) {
                makers.push(def);
            }
        }
        let name = |def: &Def| {
            let f = &g.fns[FnId::of(*def)];
            let of = named_in(g, [f.igt, f.gt], f.self_ty);
            let of = match of.split_once('<') {
                Some((name, arguments)) => format!("{name}::<{arguments}"),
                None => of,
            };
            format!("{of}::{}", g.name(f.name))
        };
        let count = makers.len();
        if count > 5 {
            makers.truncate(4);
        }
        let of = self.tn(ty);
        let text = match &makers[..] {
            [] => return error,
            [only] => {
                let f = &g.fns[FnId::of(*only)];
                let gives = named_in(g, [f.igt, f.gt], f.ret);
                let path = name(only);
                format!("if you're trying to build a new `{of}`, consider using `{path}` which returns `{gives}`")
            }
            _ => {
                let names: Vec<String> = makers.iter().map(name).collect();
                let more = if count > 5 {
                    format!("\nand {} others", count - 4)
                } else {
                    String::new()
                };
                format!(
                    "if you're trying to build a new `{of}` consider using one of the following associated \
                     functions:\n{}{more}",
                    names.join("\n")
                )
            }
        };
        let place = |def: &Def| importable::place_of(g, *def, String::new());
        let places = makers.iter().filter_map(place).collect();
        error.remark(Remark { all_primary: true, ..note(text, places) })
    }
}

/// `?Sized` for the parameter at `param`.
fn relaxed(g: &G, param: u32) -> Remark {
    let edit = if g.tok(param + 1) == k::COLON {
        Edit::behind(param + 1, " ?Sized +")
    } else {
        Edit::behind(param, ": ?Sized")
    };
    let text = "consider relaxing the type parameter's implicit `Sized` bound";
    help(text, vec![edit], Applicability::MachineApplicable)
}

/// The name of the method whose call ends before `dot`.
fn method_before(g: &G, dot: u32) -> Option<u32> {
    let close = dot.checked_sub(1).filter(|q| g.tok(*q).kind() == k::RP)?;
    let mut name = attr::open_of(g, close) - 1;
    if matches!(g.tok(name), k::GT | k::SHR) {
        name = spans::open_angle(g, name) - 2;
    }
    (g.tok(name).kind() == k::IDENT && g.tok(name - 1) == k::DOT).then_some(name)
}
