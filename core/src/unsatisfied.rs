//! Methods and other items of a type that are there, but not for its arguments, as these do not have what the impl asks
//! for.
use super::nomethod::Way;
use super::*;
use crate::marks::Extent;
use crate::spans;

/// Of the item in `Fx::asker`: it is a constant.
pub(super) const IN_CONST: u32 = 1 << 31;

/// So many tokens before the end of a call its name is looked for.
const MOST_BEFORE: u32 = 200;

/// `item` of `of`, a `kind_of` type, is there but for the bounds of its impl. `what`: "method" or what else it is.
#[cold]
pub(super) fn exists_but(tok: u32, what: &str, item: &str, kind_of: &str, of: &str) -> CompileError {
    let msg = format!("the {what} `{item}` exists for {kind_of} `{of}`, but its trait bounds were not satisfied");
    CompileError::new(tok, msg)
        .with_code(599)
        .label(format!("{what} cannot be called on `{of}` due to unsatisfied trait bounds"))
}

/// A bound that does not hold.
#[derive(Clone)]
pub(super) struct Need {
    /// `K: Trait`, and `_: Trait` where that is too long.
    pub text: String,
    pub quiet: String,
    /// None if it is about an associated type.
    pub tr: Option<TraitId>,
    /// The name of the type, and that without references.
    pub me: String,
    pub below: String,
    /// The struct, enum or union that it is about, or the trait of an object.
    pub adt: Option<AdtId>,
    pub object: Option<TraitId>,
    pub is_ref: bool,
    pub is_param: bool,
}

/// What asks for a bound, if it is of this program.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum AskedBy {
    /// The `impl` at this token.
    Impl(u32),
    /// What `#[derive(..)]` made for the word at `call`.
    Derived { call: u32, tr: TraitId },
}
impl AskedBy {
    pub fn place(self) -> u32 {
        match self {
            AskedBy::Impl(head) => head,
            AskedBy::Derived { call, .. } => call,
        }
    }
}

/// An impl that is tried for a type.
struct Tried {
    /// Where its arguments are in `ltl`.
    gv: u32,
    /// What it would prove.
    wanted: Option<Need>,
    /// Its `impl`, if it is one of this program, and the `<` of its parameters, or 0.
    head: Option<u32>,
    list: u32,
}

/// Why a type does not have a method.
pub(super) struct Lack {
    pub need: Need,
    /// What would hold then: `K<T>: Clone` for `T: Clone`.
    pub wanted: Option<Need>,
    pub asker: Option<AskedBy>,
    /// Where the bound is written, or the parameter that has none.
    pub bound: Option<u32>,
    /// The parameter that needs a size, unless it says otherwise.
    pub unsized_param: Option<u32>,
    /// The impl says `#[diagnostic::do_not_recommend]`: it is not told.
    pub is_quiet: bool,
}

/// The bound that each parameter has.
const SIZED_TEXT: &str = "Sized";

/// Of an inherent impl: the name of the item, the type of the impl and how many parameters that has.
struct Asker {
    name: u32,
    of: Ty,
    params: usize,
    /// Where the arguments for these are in `ltl`.
    args: usize,
}

/// Where the item `name` is written whose call, or which itself, ends at `tk`.
fn name_before(g: &G, name: u32, tk: u32) -> Option<u32> {
    let word = crate::lex::tok(k::IDENT, name);
    let is_called = |q: u32| {
        let mut open = q + 1;
        if g.tok(open) == k::PATH && g.tok(open + 1) == k::LT {
            open = g.skip_angles(open + 1);
        }
        // Not a call within the arguments.
        g.tok(open).kind() == k::LP && open + g.tok(open).payload() >= tk
    };
    (tk.saturating_sub(MOST_BEFORE)..tk + 1)
        .rev()
        .find(|q| g.tok(*q) == word && (*q == tk || is_called(*q)))
}

impl Fx<'_> {
    /// `tr` for `a` does not hold, which the impl of `asker` asks for: the type does not have that item.
    #[cold]
    pub(super) fn unsatisfied_impl(&self, asker: (u32, u32), (tr, a): (TraitId, Ty), tk: u32) {
        let g = self.g;
        let (item, args) = (asker.0, asker.1 as usize);
        let asker = if item & IN_CONST != 0 {
            let c = &g.consts[ConstId::at(item & !IN_CONST)];
            Asker { name: c.name, of: c.self_ty, params: c.np as usize, args }
        } else {
            let f = &g.fns[FnId::at(item)];
            Asker { name: f.name, of: f.self_ty, params: f.nig as usize, args }
        };
        let Some(at) = name_before(g, asker.name, tk) else {
            return;
        };
        if self.told_later(&asker, at) {
            return;
        }
        let what = if g.tok(at - 1) == k::DOT {
            "method"
        } else {
            "associated function or constant"
        };
        let kind = crate::wording::kind_of(g, asker.of);
        let of = self.type_of(&asker);
        let bound = self.bound_text(tr, a);
        exists_but(at, what, g.name(asker.name), kind, &of)
            .note(format!("the following trait bounds were not satisfied:\n`{bound}`"))
            .raise();
    }
    /// Was an argument of the impl open when the item was looked for? Then what told it later is wrong.
    fn told_later(&self, asker: &Asker, at: u32) -> bool {
        let g = self.g;
        // `Type::name` without arguments, and `Type` is no alias.
        let of = g.tok(at - 2);
        let is_bare = g.tok(at - 1) == k::PATH
            && of.kind() == k::IDENT
            && g.adt(asker.of).is_some_and(|adt| adt.name == of.payload() && adt.gt != 0);
        is_bare || (0..asker.params).any(|i| self.was_open(self.arg_of(asker, i)))
    }
    fn arg_of(&self, asker: &Asker, i: usize) -> Ty {
        self.ltl.get(asker.args + i).copied().unwrap_or(Ty::NONE)
    }
    /// Is `ty` a variable that was made one with another, from either side, when both were open?
    fn was_open(&self, ty: Ty) -> bool {
        let of_var = |ty: Ty| {
            let is_var = ty != Ty::NONE && ty.is_local() && mods(ty) == 0;
            is_var.then(|| self.lt.at(ty.local_number() as usize))
        };
        let is_var = |ty: Ty| matches!(of_var(ty), Some(Lt::Link(_) | Lt::Var));
        let to_other = matches!(of_var(ty), Some(Lt::Link(to)) if is_var(to));
        to_other || is_var(ty) && self.lt.iter().any(|of| matches!(of, Lt::Link(to) if to == ty))
    }
    /// The type of the impl, for the arguments that are known by now.
    fn type_of(&self, asker: &Asker) -> String {
        let g = self.g;
        let Tk::App(adt, first) = g.kind(asker.of) else {
            return crate::wording::replace_params(&g.tyname(asker.of), |i| self.tn(self.arg_of(asker, i)));
        };
        let of_impl = g.list(first);
        let args: Vec<Ty> = of_impl
            .iter()
            .map(|ty| match ty.param_number() {
                i if i < t::NPARAM => self.norm(self.arg_of(asker, i as usize), false),
                _ => *ty,
            })
            .collect();
        let shown = args.len() - g.by_default(adt, &args);
        g.name_of_adt(adt, &args[..shown].iter().map(|ty| self.tn(*ty)).collect::<Vec<_>>())
    }
    /// `Type: Trait<..>`
    pub fn bound_text(&self, tr: TraitId, a: Ty) -> String {
        format!("{}: {}", self.tn(self.trself(tr, a)), self.arguments_text(tr, a))
    }
    /// `Trait<..>`
    fn arguments_text(&self, tr: TraitId, a: Ty) -> String {
        let (g, me) = (self.g, self.trself(tr, a));
        let others: Vec<Ty> = match self.lk_any(self.sh(a)) {
            Lt::Tuple(first) if g.traits[tr].np > 1 => {
                (1..first.len()).map(|i| self.norm(self.telem(first, i), false)).collect()
            }
            _ => vec![],
        };
        let others: Vec<String> = g
            .written_args(tr, self.norm(me, false), &others)
            .iter()
            .map(|ty| self.tn(*ty))
            .collect();
        format!("{}{}", g.trimmed_path(mkdef(d::TRAIT, tr.bits())), crate::wording::listed(&others))
    }
    /// Why no method `name` of one of these types is there: bounds of impls that do not hold.
    #[cold]
    pub(super) fn lacks(&mut self, types: &[Ty], name: u32) -> Vec<Lack> {
        let g = self.g;
        let mut lacks = vec![];
        for ty in types {
            for by in [0, REF, MUTREF] {
                let ways = self.ways(*ty, by).1;
                for &Way { me, by } in &ways {
                    for def in self.inherent_all(me, name) {
                        let f = &g.fns[FnId::of(def)];
                        if self.is_ordinary_method(def, by) && self.usable(def) && self.may_be(f.self_ty, me) {
                            self.lacks_of_type(f, me, &mut lacks);
                        }
                    }
                }
                for &Way { me, by } in &ways {
                    let mut named = self.named_here(name);
                    while let Some((tr, def)) = named.next(g) {
                        if self.is_ordinary_method(def, by)
                            && self.is_in_scope(tr)
                            && !self.applies(tr, me, false)
                            && !self.applies(tr, me, true)
                        {
                            self.lacks_of_trait(tr, me, &mut lacks);
                        }
                    }
                }
            }
        }
        lacks.retain(|lack| !lack.is_quiet);
        lacks
    }
    /// What the impl of `f` asks for and does not hold for the type `me`.
    fn lacks_of_type(&mut self, f: &Func, me: Ty, lacks: &mut Vec<Lack>) {
        let g = self.g;
        let list = f.igt & !GC;
        let head = Some(list.saturating_sub(1)).filter(|head| list != 0 && g.own(*head));
        let first = self.ltl.len();
        self.tried(|fx| {
            let gv = fx.arguments_for(f, me);
            let relaxed = fx.relaxed_by(f.igt);
            let of = Tried { gv, wanted: None, head, list };
            fx.lacks_size_among(f.nig as usize, relaxed, &of, lacks);
            let bounds = g.bounds.slice(f.b0 as usize, f.nib as usize);
            fx.lacks_among(bounds, &of, lacks);
            true
        });
        self.ltl.truncate(first);
        if !self.returns(f, me) {
            self.lacks_of_result(f, me, lacks);
        }
    }
    /// Where in `ltl` the arguments of `f` begin if it is called on a `me`. What is not known of them is open.
    fn arguments_for(&mut self, f: &Func, me: Ty) -> u32 {
        let gv = self.fresh(f.np as u32);
        let of = self.inst(f.self_ty, gv);
        self.unify(of, me);
        gv
    }
    /// The type that `f` returns needs a trait that does not hold.
    fn lacks_of_result(&mut self, f: &Func, me: Ty, lacks: &mut Vec<Lack>) {
        let g = self.g;
        let first = self.ltl.len();
        self.tried(|fx| {
            let gv = fx.arguments_for(f, me);
            let mut parts = vec![f.ret];
            while let Some(part) = parts.pop().filter(|_| lacks.is_empty()) {
                if let Tk::Proj(item, args) = g.kind(part) {
                    let (tr, args) = (g.trait_of(item), fx.own_split(item, args).0);
                    let args = fx.inst(args, gv);
                    if !fx.may(tr.into(), args, 0) {
                        let need = fx.need_of(tr.into(), args);
                        lacks.push(Lack {
                            need,
                            wanted: None,
                            asker: None,
                            bound: None,
                            unsized_param: None,
                            is_quiet: false,
                        });
                    }
                }
                parts.extend(g.parts_of(part.base()));
            }
            true
        });
        self.ltl.truncate(first);
    }
    /// Does no bound keep the only impl of `tr` that could be for `me` from being one?
    pub(super) fn keeps_bounds(&mut self, tr: TraitId, me: Ty) -> bool {
        let mut lacks = vec![];
        self.lacks_of_trait(tr, me, &mut lacks);
        lacks.is_empty()
    }
    /// What the only impl of `tr` that could be for `me` asks for in vain, each with its place.
    pub(crate) fn requirements(&mut self, tr: TraitId, me: Ty) -> Vec<Labelled> {
        let mut lacks = vec![];
        self.lacks_of_trait(tr, me, &mut lacks);
        let place = |lack: &Lack| {
            let label = format!("unsatisfied requirement introduced here: `{}`", lack.need.text);
            let is_token = lack.unsized_param.is_some() || matches!(lack.asker, Some(AskedBy::Derived { .. }));
            let extent = if is_token { Extent::Token } else { Extent::Type };
            Some(Labelled { tok: lack.bound?, extent, label })
        };
        // What a `derive` made is shown at its name.
        let call = lacks.first().and_then(|lack| match lack.asker {
            Some(AskedBy::Derived { call, .. }) => {
                Some(Labelled { tok: call, extent: Extent::Token, label: String::new() })
            }
            _ => None,
        });
        call.into_iter().chain(lacks.iter().filter_map(place)).collect()
    }
    /// Where the only impl of `tr` that could be for `me` is, and its bound that does not hold; `of`: the trait in
    /// words. Nothing if it is one of a library.
    pub(crate) fn place_of_need(&mut self, tr: TraitId, me: Ty, of: &str) -> Option<Remark> {
        let g = self.g;
        let mut lacks = vec![];
        self.lacks_of_trait(tr, me, &mut lacks);
        let lack = lacks.first()?;
        let mut places = vec![];
        let label = match lack.asker? {
            AskedBy::Impl(head) => {
                let of_head = spans::trait_of_impl(g, head).into_iter().chain([spans::type_of_impl(g, head)]);
                places.extend(of_head.map(|tok| Labelled { tok, extent: Extent::Type, label: String::new() }));
                if lack.unsized_param.is_some() {
                    "unsatisfied trait bound implicitly introduced here".to_string()
                } else {
                    "unsatisfied trait bound introduced here".to_string()
                }
            }
            AskedBy::Derived { call, .. } => {
                let adt = self.adt_of(me).map(|a| &g.adts[a])?;
                let name = crate::attr::name_at(g, adt);
                let place = |tok: u32, label: &str| Labelled { tok, extent: Extent::Token, label: label.into() };
                places.push(place(name, ""));
                places.push(place(call, "in this derive macro expansion"));
                format!("type parameter would need to implement `{of}`")
            }
        };
        let primaries = if matches!(lack.asker, Some(AskedBy::Impl(_))) {
            places.len()
        } else {
            1
        };
        places.extend(lack.bound.map(|tok| {
            let is_given = g.tok(tok + 1) == k::EQ;
            let extent = if lack.unsized_param.is_some() || matches!(lack.asker, Some(AskedBy::Derived { .. })) {
                Extent::Token
            } else if is_given {
                Extent::UpTo(spans::end_of_type(g, tok + 2))
            } else {
                Extent::Type
            };
            Labelled { tok, extent, label }
        }));
        Some(Remark { places, primaries, ..Remark::default() })
    }
    /// The same for the only impl of `tr` that could be for `me`.
    fn lacks_of_trait(&mut self, tr: TraitId, me: Ty, lacks: &mut Vec<Lack>) {
        let g = self.g;
        let first = self.ltl.len();
        // What is derived of these two is in no list.
        let adt = self.adt_of(me).filter(|_| mods(me) == 0).map(|a| &g.adts[a]);
        if let Some(adt) = adt.filter(|adt| tr <= CLONE && adt.derive >> tr.bits() & 1 != 0) {
            let Lt::App(_, arguments) = self.lk(me) else {
                return;
            };
            let place = derived_at(g, adt, tr);
            let params = type_params(g, adt.gt & !GC);
            for i in 0..arguments.len() {
                let argument = self.telem(arguments, i);
                if self.applies(tr, argument, false) || self.applies(tr, argument, true) {
                    continue;
                }
                lacks.push(Lack {
                    need: self.need_of(tr.into(), argument),
                    wanted: Some(self.need_of(tr.into(), me)),
                    asker: place,
                    bound: params.get(i as usize).copied().filter(|_| place.is_some()),
                    unsized_param: None,
                    is_quiet: false,
                });
            }
            return;
        }
        self.tried(|fx| {
            let own = fx.fresh_on(me, g.traits[tr].np);
            let args = fx.trref(tr, own);
            let head = fx.head(me);
            let mut fitting = vec![];
            for head in std::iter::once(head).chain((head != ANY).then_some(ANY)) {
                let mut impls = g.impls_for(tr, head, || None);
                while let Some((_, im)) = impls.next(g) {
                    // Impls for all fn pointers count for nothing else.
                    let bounds = g.bounds.slice(im.b0 as usize, im.nb as usize);
                    let of_pointers = bounds.iter().filter_map(|b| b.tr.as_trait()).any(|tr| g.fn_ptr_trait(tr));
                    if !im.neg && !of_pointers && fx.tried(|fx| fx.told_by_head(&im, args).is_some()) {
                        fitting.push(im);
                    }
                }
            }
            let [im] = &fitting[..] else {
                return false;
            };
            let Some(gv) = fx.told_by_head(im, args) else {
                return false;
            };
            let wanted = fx.need_of(tr.into(), args);
            let bounds = g.bounds.slice(im.b0 as usize, im.nb as usize);
            if g.is_made_by_derive(im) {
                let of = g.adt(g.trargs(tr, &im.args)[0]);
                let place = of.and_then(|adt| derived_at(g, adt, tr));
                let from = lacks.len();
                let derived = Tried { gv, wanted: Some(wanted), head: None, list: 0 };
                fx.lacks_among(bounds, &derived, lacks);
                let params = of.map_or(vec![], |adt| type_params(g, adt.gt & !GC));
                for (lack, i) in lacks[from..].iter_mut().zip(0..) {
                    (lack.asker, lack.bound) = (place, params.get(i).copied().filter(|_| place.is_some()));
                }
                return true;
            }
            let word = (1..=im.tok).rev().find(|q| g.tok(*q) == kw(s::IMPL));
            let list = word.filter(|word| g.tok(*word + 1) == k::LT).map_or(0, |word| word + 1);
            let relaxed = im.rlx_said();
            let of = Tried { gv, wanted: Some(wanted), head: word, list };
            fx.lacks_size_among(im.np as usize, relaxed, &of, lacks);
            let from = lacks.len();
            fx.lacks_among(bounds, &of, lacks);
            let is_quiet = g.not_recommended(im);
            lacks[from..].iter_mut().for_each(|lack| lack.is_quiet = is_quiet);
            true
        });
        self.ltl.truncate(first);
    }
    /// Which of the first `count` parameters of an impl have no size, but for those that are `relaxed`. The others are
    /// as for `lacks_among`.
    fn lacks_size_among(&mut self, count: usize, relaxed: u64, of: &Tried, lacks: &mut Vec<Lack>) {
        let g = self.g;
        for i in 0..count {
            let ty = self.ltl[of.gv as usize + i];
            let ty = self.sh(ty);
            let is_unsized = self.unsized_(ty) || self.may_open(ty) && !self.env_asks_size(ty);
            if !is_unsized || i < 64 && relaxed >> i & 1 != 0 {
                continue;
            }
            let param = of.head.and_then(|_| type_params(self.g, of.list).get(i).copied());
            lacks.push(Lack {
                need: self.need(SIZED_TEXT, None, ty),
                wanted: of.wanted.clone(),
                asker: of.head.filter(|head| g.own(*head)).map(AskedBy::Impl),
                bound: param,
                unsized_param: param,
                is_quiet: false,
            });
        }
    }
    /// Which of the `bounds` of an impl do not hold.
    fn lacks_among(&mut self, bounds: &[Bound], of: &Tried, lacks: &mut Vec<Lack>) {
        let Tried { gv, head, list, .. } = *of;
        let g = self.g;
        let variables = self.lt.len();
        for bound in bounds {
            let args = self.inst(bound.args, gv);
            if !bound.tr.is_trait() {
                self.learn_own(bound.tr.expect_item(), args, variables);
            }
            self.fuel = FUEL;
            if self.may(bound.tr, args, 0) {
                continue;
            }
            let of_item = bound.tr.as_item().zip(head).and_then(|(item, head)| {
                let tr = g.trait_of(item);
                let bounds = crate::requires::bounds_of(g, head, g.traits[tr].name);
                let name = g.atys[item].name;
                let is_it = |q: &u32| g.tok(*q) == crate::lex::tok(k::IDENT, name) && g.tok(*q + 1) == k::EQ;
                bounds.into_iter().find_map(|start| (start..g.skip_ty(start)).find(is_it))
            });
            let written = head.and_then(|head| {
                let tr = bound.tr.as_trait()?;
                let me = g.trargs(tr, &bound.args)[0];
                let params = type_params(g, list);
                let param = params.get(me.param_number() as usize).map(|q| g.tok(*q).payload());
                let all = crate::requires::bounds_of(g, head, g.traits[tr].name);
                let of_param = all.iter().find(|q| crate::requires::bounded_name(g, **q) == param);
                of_param.or(all.first()).copied()
            });
            lacks.push(Lack {
                need: self.need_of(bound.tr, args),
                wanted: of.wanted.clone(),
                asker: head.filter(|head| g.own(*head)).map(AskedBy::Impl),
                bound: written.or(of_item),
                unsized_param: None,
                is_quiet: false,
            });
        }
    }
    fn need_of(&self, tr: Asks, args: Ty) -> Need {
        match tr.as_trait() {
            Some(tr) => {
                let me = self.trself(tr, args);
                let of = self.arguments_text(tr, args);
                self.need(&of, Some(tr), me)
            }
            None => {
                let g = self.g;
                let (own, is) = self.pair(args);
                let item = tr.expect_item();
                let trait_name = g.trimmed_path(mkdef(d::TRAIT, g.trait_of(item).bits()));
                let (name, is) = (g.name(g.atys[item].name), self.tn(is));
                let mut need = self.need("", None, self.trself(g.trait_of(item), own));
                need.text = format!("<{} as {trait_name}>::{name} = {is}", need.me);
                need.quiet = format!("<_ as {trait_name}>::{name} = {is}");
                need
            }
        }
    }
    /// `me: of`
    fn need(&self, of: &str, tr: Option<TraitId>, me: Ty) -> Need {
        let g = self.g;
        let me = self.norm(me, false);
        let is_ref = mods(me) != 0 && self.der(me).0 <= MUTREF;
        let below = self.without_references(me);
        let object = match !below.is_local() && mods(below) == 0 {
            true => match g.tys[below] {
                Tk::Dyn(shape, ..) => g.shape(shape).0,
                _ => None,
            },
            false => None,
        };
        let name = self.tn(me);
        Need {
            text: format!("{name}: {of}"),
            quiet: format!("_: {of}"),
            tr,
            me: name,
            below: self.tn(below),
            adt: self.adt_of(below).filter(|_| mods(below) == 0),
            object,
            is_ref,
            is_param: self.is_type_param(me),
        }
    }
}

/// The parameters of a list that are types or constants.
fn type_params(g: &G, list: u32) -> Vec<u32> {
    if list == 0 || g.tok(list) != k::LT {
        return vec![];
    }
    let mut params = crate::spans::list(g, list + 1, g.skip_angles(list) - 1);
    params.retain(|q| g.tok(*q).kind() != k::LIFE);
    params
}

/// Where a type of this program says that it derives `tr`.
fn derived_at(g: &G, adt: &Adt, tr: TraitId) -> Option<AskedBy> {
    let name = crate::attr::name_at(g, adt);
    let call = crate::attr::derive_at(g, name, g.traits[tr].name);
    (g.own(adt.tok) && call != name).then_some(AskedBy::Derived { call, tr })
}
