//! What rustc says of a method that a type does not have: whose method it is instead, which bounds keep it away, which
//! trait has one of that name, or what else may have been meant. The choice, the order and the words are those of
//! `rustc_hir_typeck::method::suggest` (MIT or Apache-2.0). Only made when an error is certain and the body is read
//! once more for it; see recover.rs and lenient.rs.
use super::*;
use crate::fail::{unless_wrong, Applicability, Edit, Labelled, Remark};
use crate::marks::Extent;
use crate::similar::note;
use crate::{around, attr, importable, spans, stability, X0};

/// The traits whose methods nobody means by accident.
const SKIPPABLE: [&str; 5] = ["Clone", "Deref", "DerefMut", "Drop", "AsRef"];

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

fn help(text: impl Into<String>, edits: Vec<Edit>, applicability: Applicability) -> Remark {
    Remark {
        level: "help",
        text: text.into(),
        ways: vec![edits],
        applicability,
        ..Remark::default()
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

impl Fx<'_> {
    pub(super) fn kind_in_message(&self, ty: Ty) -> &'static str {
        let known = self.norm(ty, false);
        if self.is_type_param(known) {
            return "type parameter";
        }
        self.prefix(known)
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
    fn quoted_path(&self, tr: TraitId) -> String {
        format!("`{}`", self.g.trimmed_path(mkdef(d::TRAIT, tr.bits())))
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

